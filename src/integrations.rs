//! The services widgets read from, with their API tokens. A token is sealed before it is
//! stored and never leaves the server again: the web app only learns whether there is one.

use crate::auth::Owner;
use crate::store::Integration;
use crate::{ApiError, ApiResult, AppState, is_web_url};
use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

/// What an integration can be, and whether it needs a token.
pub const KINDS: &[(&str, bool)] =
    &[("immich", true), ("kuma", true), ("docker", false), ("proxmox", true), ("loki", false), ("prometheus", false)];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/integrations", get(list).post(create))
        .route("/api/integrations/{id}", put(update).delete(remove))
        .route("/api/integrations/{id}/test", post(test))
}

fn public(it: &Integration) -> Value {
    json!({
        "id": it.id,
        "kind": it.kind,
        "name": it.name,
        "url": it.url,
        "insecure_tls": it.insecure_tls,
        "has_secret": it.secret.is_some(),
    })
}

/// The token, unsealed.
pub fn secret(state: &AppState, it: &Integration) -> Option<String> {
    let sealed = it.secret.as_deref()?;
    state.sealer.open(sealed).and_then(|plain| String::from_utf8(plain).ok())
}

async fn list(State(state): State<AppState>, _: Owner) -> ApiResult<Json<Value>> {
    Ok(Json(Value::Array(state.store.integrations()?.iter().map(public).collect())))
}

#[derive(Deserialize)]
struct Change {
    kind: String,
    name: String,
    url: String,
    /// Left out: the token stays as it is. Empty: there is none any more.
    #[serde(default)]
    secret: Option<String>,
    #[serde(default)]
    insecure_tls: bool,
}

fn apply(state: &AppState, it: &mut Integration, change: Change) -> ApiResult<()> {
    if !KINDS.iter().any(|(kind, _)| *kind == change.kind) {
        return Err(ApiError::bad(format!("Integrationen der Art {:?} gibt es nicht", change.kind)));
    }
    let url = change.url.trim().trim_end_matches('/').to_string();
    if !is_web_url(&url) || url.len() > 2048 {
        return Err(ApiError::bad("die Adresse muss mit http:// oder https:// beginnen"));
    }
    let name = change.name.trim().chars().take(100).collect::<String>();
    if name.is_empty() {
        return Err(ApiError::bad("die Integration braucht einen Namen"));
    }
    it.kind = change.kind;
    it.name = name;
    it.url = url;
    it.insecure_tls = change.insecure_tls;
    match change.secret.map(|secret| secret.trim().to_string()) {
        Some(secret) if secret.is_empty() => it.secret = None,
        Some(secret) if secret.len() > 4096 => return Err(ApiError::bad("das Token ist zu lang")),
        Some(secret) => it.secret = Some(state.sealer.seal(secret.as_bytes())),
        None => {}
    }
    Ok(())
}

async fn create(State(state): State<AppState>, _: Owner, Json(change): Json<Change>) -> ApiResult<Json<Value>> {
    let mut it = Integration {
        id: crate::crypto::random_token(9),
        kind: String::new(),
        name: String::new(),
        url: String::new(),
        secret: None,
        insecure_tls: false,
    };
    apply(&state, &mut it, change)?;
    state.store.put_integration(&it)?;
    Ok(Json(public(&it)))
}

async fn update(
    State(state): State<AppState>,
    _: Owner,
    Path(id): Path<String>,
    Json(change): Json<Change>,
) -> ApiResult<Json<Value>> {
    let mut it = state.store.integration(&id)?.ok_or_else(ApiError::not_found)?;
    apply(&state, &mut it, change)?;
    state.store.put_integration(&it)?;
    state.widgets.clear();
    Ok(Json(public(&it)))
}

async fn remove(State(state): State<AppState>, _: Owner, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    if !state.store.delete_integration(&id)? {
        return Err(ApiError::not_found());
    }
    state.widgets.clear();
    Ok(Json(json!({ "ok": true })))
}

/// Ask the service once, as a widget would.
async fn test(State(state): State<AppState>, _: Owner, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let it = state.store.integration(&id)?.ok_or_else(ApiError::not_found)?;
    Ok(Json(match crate::widgets::read_integration(&state, &it, &Value::Null).await {
        Ok(_) => json!({ "ok": true }),
        Err(error) => json!({ "ok": false, "error": error }),
    }))
}
