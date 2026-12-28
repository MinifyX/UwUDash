//! UwUDash: a homelab dashboard for one person. One binary: the API, the web app, the pings and
//! the widgets' data.

pub mod assets;
pub mod auth;
pub mod board;
pub mod crypto;
pub mod homarr;
pub mod integrations;
pub mod net;
pub mod status;
pub mod store;
pub mod web;
pub mod webauthn;
pub mod widgets;

use axum::Router;
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use parking_lot::Mutex;
use serde_json::json;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::set_header::SetResponseHeaderLayer;

/// How the server runs.
#[derive(Debug, Clone)]
pub struct Config {
    /// Where the database and the key live.
    pub data: PathBuf,
    pub listen: SocketAddr,
    /// The address the dashboard is opened at, like `https://dash.example.com`. Passkeys are
    /// bound to it, and requests that change something must come from it.
    pub origin: String,
    /// A Homarr database to import from on the first start.
    pub homarr_db: Option<PathBuf>,
    pub hash_cost: crypto::HashCost,
    /// Whether the pings and their loop run.
    pub ping: bool,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

pub struct Inner {
    pub config: Config,
    pub store: store::Store,
    pub sealer: crypto::Sealer,
    pub party: webauthn::Party,
    pub challenges: webauthn::Challenges,
    pub net: net::Net,
    pub status: status::Statuses,
    pub widgets: widgets::Cache,
    pub logins: Mutex<auth::Backoff>,
    /// Woken when the board changes, so the pings follow at once.
    pub board_changed: tokio::sync::Notify,
    /// Wanted for the first password, until there is one.
    pub setup_code: Mutex<Option<String>>,
}

impl std::ops::Deref for AppState {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl AppState {
    pub fn new(config: Config) -> anyhow::Result<Self> {
        std::fs::create_dir_all(&config.data)?;
        let store = store::Store::open(&config.data.join("uwudash.db"))?;
        let sealer = crypto::Sealer::load(&config.data.join("secret.key")).map_err(anyhow::Error::msg)?;
        let party = webauthn::Party::from_public(&config.origin);
        let state = Self(Arc::new(Inner {
            store,
            sealer,
            party,
            challenges: Default::default(),
            net: net::Net::new()?,
            status: Default::default(),
            widgets: Default::default(),
            logins: Default::default(),
            board_changed: Default::default(),
            setup_code: Default::default(),
            config,
        }));
        auth::prepare_setup(&state)?;
        if state.store.get(board::KEY)?.is_none()
            && let Some(path) = state.config.homarr_db.clone()
        {
            if path.exists() {
                match homarr::import_into(&state, &path) {
                    Ok(summary) => tracing::info!(%summary, "imported the Homarr board"),
                    Err(error) => tracing::warn!(%error, "could not import the Homarr board"),
                }
            } else {
                tracing::warn!(path = %path.display(), "the Homarr database is not there");
            }
        }
        Ok(state)
    }

    /// Whether the dashboard is opened over HTTPS, so cookies are marked secure.
    pub fn secure(&self) -> bool {
        self.config.origin.starts_with("https://")
    }
}

/// The whole app.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(|| async { axum::Json(json!({ "ok": true })) }))
        .merge(auth::routes())
        .merge(board::routes())
        .merge(integrations::routes())
        .merge(widgets::routes())
        .merge(status::routes())
        .merge(homarr::routes())
        .merge(web::routes())
        .fallback(web::fallback)
        .layer(middleware::from_fn_with_state(state.clone(), same_origin))
        .layer(DefaultBodyLimit::max(2 << 20))
        .layer(SetResponseHeaderLayer::overriding(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY")))
        .layer(SetResponseHeaderLayer::overriding(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")))
        .layer(SetResponseHeaderLayer::overriding(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer")))
        .with_state(state)
}

/// A request that changes something must come from the dashboard's own pages: with the session
/// cookie `SameSite=Strict` that is already so, this says it a second time.
async fn same_origin(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let safe = matches!(*request.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if !safe {
        let origin = request.headers().get(header::ORIGIN).and_then(|value| value.to_str().ok());
        if origin != Some(state.party.origin.as_str()) {
            return error(StatusCode::FORBIDDEN, "diese Anfrage kommt nicht vom Dashboard");
        }
    }
    next.run(request).await
}

/// Run until stopped.
pub async fn serve(config: Config) -> anyhow::Result<()> {
    let listen = config.listen;
    let state = AppState::new(config)?;
    if state.config.ping {
        tokio::spawn(status::run(state.clone()));
    }
    let listener = tokio::net::TcpListener::bind(listen).await?;
    tracing::info!(%listen, origin = %state.config.origin, "UwUDash is listening");
    axum::serve(listener, router(state)).with_graceful_shutdown(shutdown()).await?;
    Ok(())
}

async fn shutdown() {
    let interrupt = tokio::signal::ctrl_c();
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = interrupt => {}
        _ = terminate => {}
    }
}

// ── Errors ──

/// An error as the API answers it: `{"error": "…"}`.
pub fn error(status: StatusCode, message: impl Into<String>) -> Response {
    (status, axum::Json(json!({ "error": message.into() }))).into_response()
}

/// What a handler fails with.
pub struct ApiError(pub StatusCode, pub String);

pub type ApiResult<T> = Result<T, ApiError>;

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        error(self.0, self.1)
    }
}

impl ApiError {
    pub fn bad(message: impl Into<String>) -> Self {
        Self(StatusCode::BAD_REQUEST, message.into())
    }
    pub fn not_found() -> Self {
        Self(StatusCode::NOT_FOUND, "not found".into())
    }
}

impl From<store::Error> for ApiError {
    fn from(error: store::Error) -> Self {
        tracing::error!(%error, "die Datenbank hat einen Fehler gemeldet");
        Self(StatusCode::INTERNAL_SERVER_ERROR, "die Datenbank hat einen Fehler gemeldet".into())
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        tracing::error!(%error, "etwas ist schiefgegangen");
        Self(StatusCode::INTERNAL_SERVER_ERROR, "etwas ist schiefgegangen".into())
    }
}

/// Whether `url` is an http(s) address: links and pings go nowhere else, a `javascript:` link
/// would run in the dashboard.
pub fn is_web_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| matches!(parsed.scheme(), "http" | "https") && parsed.has_host())
}
