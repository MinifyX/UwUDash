//! Signing in: one owner, a password and any number of passkeys.
//!
//! The first password needs the setup code the server writes into its log and into
//! `setup-code` in the data directory: whoever finds a fresh dashboard on the network first does
//! not get to claim it. A session is a random token in an `HttpOnly`, `SameSite=Strict` cookie;
//! the database keeps only its hash. Wrong passwords make the next try wait longer and longer.
//!
//! Other programs (Mello, say) read the service status with an API token instead: made and
//! revoked by the owner, sent as `Authorization: Bearer …`, kept only as its hash, and good for
//! nothing but [`StatusReader`] routes.

use crate::crypto::{self, b64, constant_time_eq, random_token, sha256, unb64};
use crate::webauthn::{self, Assertion, Attestation};
use crate::{ApiError, ApiResult, AppState};
use axum::extract::{FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// How long a session lasts: a year, it is one person's dashboard on their own devices.
pub const SESSION_SECONDS: i64 = 365 * 24 * 3600;
const PASSWORD_KEY: &str = "password";
const MIN_PASSWORD: usize = 8;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/auth/state", get(auth_state))
        .route("/api/auth/setup", post(setup))
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .route("/api/auth/password", post(change_password))
        .route("/api/auth/passkey/options", post(passkey_options))
        .route("/api/auth/passkey/login", post(passkey_login))
        .route("/api/auth/passkeys", get(passkeys).post(add_passkey))
        .route("/api/auth/passkeys/options", post(new_passkey_options))
        .route("/api/auth/passkeys/{id}", delete(delete_passkey))
        .route("/api/auth/tokens", get(tokens).post(add_token))
        .route("/api/auth/tokens/{id}", delete(delete_token))
}

/// Without a password yet, make the setup code and say where it is.
pub fn prepare_setup(state: &AppState) -> anyhow::Result<()> {
    if state.store.get(PASSWORD_KEY)?.is_some() {
        return Ok(());
    }
    let path = state.config.data.join("setup-code");
    let code = match std::fs::read_to_string(&path) {
        Ok(code) if code.trim().len() >= 8 => code.trim().to_string(),
        _ => {
            let code = random_token(9);
            write_private(&path, &code)?;
            code
        }
    };
    tracing::warn!(code = %code, "no password yet: open the dashboard and set one up with this setup code");
    *state.setup_code.lock() = Some(code);
    Ok(())
}

fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}

// ── The session ──

fn cookie_name(state: &AppState) -> &'static str {
    // `__Host-` cookies are only ever set over HTTPS, for this host, for every path.
    if state.secure() { "__Host-uwudash" } else { "uwudash" }
}

fn session_token(state: &AppState, headers: &HeaderMap) -> Option<String> {
    let name = cookie_name(state);
    headers.get_all(header::COOKIE).iter().filter_map(|value| value.to_str().ok()).find_map(|cookies| {
        cookies.split(';').find_map(|pair| {
            let (key, value) = pair.trim().split_once('=')?;
            (key == name && !value.is_empty()).then(|| value.to_string())
        })
    })
}

fn set_cookie(state: &AppState, token: &str, max_age: i64) -> HeaderValue {
    let secure = if state.secure() { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}{secure}",
        cookie_name(state)
    ))
    .expect("a cookie of url-safe characters")
}

/// A request by the signed-in owner. Handlers that take it refuse everybody else.
pub struct Owner {
    /// The session's hash.
    pub session: Vec<u8>,
}

impl FromRequestParts<AppState> for Owner {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let unauthorized = || ApiError(StatusCode::UNAUTHORIZED, "nicht angemeldet".into());
        let token = session_token(state, &parts.headers).ok_or_else(unauthorized)?;
        let hash = sha256(token.as_bytes());
        if state.store.touch_session(&hash, SESSION_SECONDS)? {
            Ok(Owner { session: hash })
        } else {
            Err(unauthorized())
        }
    }
}

/// A request that may read the service status: the owner, or a program with an API token.
pub struct StatusReader;

/// What an API token starts with, so it is recognizable in a keychain or a leak scanner.
pub const TOKEN_PREFIX: &str = "uwudash_";
const MAX_TOKENS: usize = 50;

fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && token.starts_with(TOKEN_PREFIX) && token.len() <= 128).then_some(token)
}

impl FromRequestParts<AppState> for StatusReader {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        if let Some(token) = bearer(&parts.headers) {
            return if state.store.touch_token(&sha256(token.as_bytes()))? {
                Ok(StatusReader)
            } else {
                Err(ApiError(StatusCode::UNAUTHORIZED, "der Token gilt nicht".into()))
            };
        }
        Owner::from_request_parts(parts, state).await.map(|_| StatusReader)
    }
}

/// Start a session: the answer that sets its cookie.
fn signed_in(state: &AppState, headers: &HeaderMap) -> ApiResult<Response> {
    let token = random_token(32);
    let agent = headers.get(header::USER_AGENT).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let agent: String = agent.chars().take(200).collect();
    state.store.add_session(&sha256(token.as_bytes()), &agent)?;
    let mut response = Json(json!({ "ok": true })).into_response();
    response.headers_mut().insert(header::SET_COOKIE, set_cookie(state, &token, SESSION_SECONDS));
    Ok(response)
}

// ── Wrong passwords ──

/// After a few wrong passwords, every further one makes the next try wait twice as long, up to
/// five minutes. There is one account, so this counts for everybody: a passkey still works.
#[derive(Default)]
pub struct Backoff {
    failures: u32,
    until: Option<Instant>,
}

impl Backoff {
    const FREE: u32 = 5;

    fn wait(&self) -> Option<Duration> {
        self.until.and_then(|until| until.checked_duration_since(Instant::now()))
    }

    fn failed(&mut self) {
        self.failures += 1;
        if self.failures >= Self::FREE {
            let seconds = 1u64 << (self.failures - Self::FREE).min(9);
            self.until = Some(Instant::now() + Duration::from_secs(seconds.min(300)));
        }
    }

    fn succeeded(&mut self) {
        *self = Self::default();
    }
}

fn too_many(wait: Duration) -> ApiError {
    ApiError(
        StatusCode::TOO_MANY_REQUESTS,
        format!("zu viele falsche Passwörter, bitte {} s warten", wait.as_secs().max(1)),
    )
}

// ── Handlers ──

async fn auth_state(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let has_password = state.store.get(PASSWORD_KEY)?.is_some();
    let signed_in = match session_token(&state, &headers) {
        Some(token) => state.store.touch_session(&sha256(token.as_bytes()), SESSION_SECONDS)?,
        None => false,
    };
    let passkeys = state.store.passkeys()?.len();
    Ok(Json(json!({ "setup": !has_password, "signed_in": signed_in, "passkeys": passkeys })))
}

#[derive(Deserialize)]
struct Setup {
    code: String,
    password: String,
}

async fn setup(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Setup>) -> ApiResult<Response> {
    if state.store.get(PASSWORD_KEY)?.is_some() {
        return Err(ApiError(StatusCode::CONFLICT, "es gibt schon ein Passwort".into()));
    }
    if let Some(wait) = state.logins.lock().wait() {
        return Err(too_many(wait));
    }
    let expected = state.setup_code.lock().clone().unwrap_or_default();
    if expected.is_empty() || !constant_time_eq(body.code.trim().as_bytes(), expected.as_bytes()) {
        state.logins.lock().failed();
        return Err(ApiError(StatusCode::FORBIDDEN, "der Einrichtungscode stimmt nicht".into()));
    }
    check_new_password(&body.password)?;
    let hash = crypto::hash_password(state.config.hash_cost, &body.password).await.map_err(anyhow::Error::msg)?;
    state.store.set(PASSWORD_KEY, &hash)?;
    *state.setup_code.lock() = None;
    let _ = std::fs::remove_file(state.config.data.join("setup-code"));
    state.logins.lock().succeeded();
    tracing::info!("the password is set up");
    signed_in(&state, &headers)
}

fn check_new_password(password: &str) -> ApiResult<()> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(ApiError::bad(format!("das Passwort braucht mindestens {MIN_PASSWORD} Zeichen")));
    }
    if password.len() > 1024 {
        return Err(ApiError::bad("das Passwort ist zu lang"));
    }
    Ok(())
}

#[derive(Deserialize)]
struct Login {
    password: String,
}

async fn login(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Login>) -> ApiResult<Response> {
    if let Some(wait) = state.logins.lock().wait() {
        return Err(too_many(wait));
    }
    let hash = state.store.get(PASSWORD_KEY)?;
    let password = body.password.chars().take(1024).collect::<String>();
    if crypto::verify_password(state.config.hash_cost, hash.as_deref(), &password).await {
        state.logins.lock().succeeded();
        signed_in(&state, &headers)
    } else {
        state.logins.lock().failed();
        Err(ApiError(StatusCode::UNAUTHORIZED, "das Passwort stimmt nicht".into()))
    }
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(token) = session_token(&state, &headers) {
        state.store.delete_session(&sha256(token.as_bytes()))?;
    }
    let mut response = Json(json!({ "ok": true })).into_response();
    response.headers_mut().insert(header::SET_COOKIE, set_cookie(&state, "", 0));
    Ok(response)
}

#[derive(Deserialize)]
struct ChangePassword {
    current: String,
    new: String,
}

/// A new password ends every other session.
async fn change_password(
    State(state): State<AppState>,
    owner: Owner,
    Json(body): Json<ChangePassword>,
) -> ApiResult<Json<Value>> {
    if let Some(wait) = state.logins.lock().wait() {
        return Err(too_many(wait));
    }
    let hash = state.store.get(PASSWORD_KEY)?;
    if !crypto::verify_password(state.config.hash_cost, hash.as_deref(), &body.current).await {
        state.logins.lock().failed();
        return Err(ApiError(StatusCode::FORBIDDEN, "das aktuelle Passwort stimmt nicht".into()));
    }
    check_new_password(&body.new)?;
    let hash = crypto::hash_password(state.config.hash_cost, &body.new).await.map_err(anyhow::Error::msg)?;
    state.store.set(PASSWORD_KEY, &hash)?;
    state.store.delete_other_sessions(&owner.session)?;
    Ok(Json(json!({ "ok": true })))
}

// ── Passkeys ──

/// A challenge to sign in with a passkey: the browser picks which.
async fn passkey_options(State(state): State<AppState>) -> Json<Value> {
    let key = random_token(16);
    let challenge = webauthn::challenge();
    let options = webauthn::request_options(&state.party, &challenge, &[]);
    state.challenges.put(format!("login:{key}"), challenge);
    Json(json!({ "key": key, "options": options }))
}

#[derive(Deserialize)]
struct PasskeyLogin {
    key: String,
    credential: Assertion,
}

async fn passkey_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<PasskeyLogin>,
) -> ApiResult<Response> {
    let refused = |why: &str| {
        tracing::info!(why, "a passkey sign-in was refused");
        ApiError(StatusCode::UNAUTHORIZED, "der Passkey wurde nicht angenommen".into())
    };
    let challenge = state.challenges.take(&format!("login:{}", body.key)).ok_or_else(|| refused("no challenge"))?;
    let id = body.credential.credential_id().ok_or_else(|| refused("no credential id"))?;
    let passkey = state
        .store
        .passkeys()?
        .into_iter()
        .find(|passkey| passkey.id == id)
        .ok_or_else(|| refused("unknown passkey"))?;
    if let Some(handle) = body.credential.response.user_handle.as_deref().filter(|handle| !handle.is_empty())
        && unb64(handle).as_deref() != Some(webauthn::USER_HANDLE)
    {
        return Err(refused("another user handle"));
    }
    let counter =
        webauthn::assert(&body.credential, &challenge, &state.party, &passkey.public_key, passkey.counter, true)
            .map_err(|why| refused(&why))?;
    state.store.used_passkey(&passkey.id, counter)?;
    signed_in(&state, &headers)
}

async fn passkeys(State(state): State<AppState>, _: Owner) -> ApiResult<Json<Value>> {
    let list: Vec<Value> = state
        .store
        .passkeys()?
        .into_iter()
        .map(|passkey| json!({ "id": b64(&passkey.id), "name": passkey.name, "created": passkey.created, "used": passkey.used }))
        .collect();
    Ok(Json(json!(list)))
}

async fn new_passkey_options(State(state): State<AppState>, _: Owner) -> ApiResult<Json<Value>> {
    let key = random_token(16);
    let challenge = webauthn::challenge();
    let exclude: Vec<Vec<u8>> = state.store.passkeys()?.into_iter().map(|passkey| passkey.id).collect();
    let options = webauthn::creation_options(&state.party, "owner", "UwUDash", &challenge, &exclude, true);
    state.challenges.put(format!("register:{key}"), challenge);
    Ok(Json(json!({ "key": key, "options": options })))
}

#[derive(Deserialize)]
struct NewPasskey {
    key: String,
    #[serde(default)]
    name: String,
    credential: Attestation,
}

async fn add_passkey(State(state): State<AppState>, _: Owner, Json(body): Json<NewPasskey>) -> ApiResult<Json<Value>> {
    let challenge = state
        .challenges
        .take(&format!("register:{}", body.key))
        .ok_or_else(|| ApiError::bad("die Passkey-Anfrage ist abgelaufen, bitte nochmal"))?;
    let registered = webauthn::register(&body.credential, &challenge, &state.party, true).map_err(ApiError::bad)?;
    let name = body.name.trim().chars().take(80).collect::<String>();
    let name = if name.is_empty() { "Passkey".to_string() } else { name };
    state.store.add_passkey(&registered.credential_id, &name, &registered.public_key, registered.counter)?;
    Ok(Json(json!({ "id": b64(&registered.credential_id), "name": name })))
}

async fn delete_passkey(State(state): State<AppState>, _: Owner, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let id = unb64(&id).ok_or_else(ApiError::not_found)?;
    if !state.store.delete_passkey(&id)? {
        return Err(ApiError::not_found());
    }
    Ok(Json(json!({ "ok": true })))
}

// ── API tokens ──

async fn tokens(State(state): State<AppState>, _: Owner) -> ApiResult<Json<Value>> {
    let list: Vec<Value> = state
        .store
        .tokens()?
        .into_iter()
        .map(|token| json!({ "id": token.id, "name": token.name, "created": token.created, "used": token.used }))
        .collect();
    Ok(Json(json!(list)))
}

#[derive(Deserialize)]
struct NewToken {
    #[serde(default)]
    name: String,
}

/// A new token: the only time it is shown, the database keeps its hash.
async fn add_token(State(state): State<AppState>, _: Owner, Json(body): Json<NewToken>) -> ApiResult<Json<Value>> {
    if state.store.tokens()?.len() >= MAX_TOKENS {
        return Err(ApiError::bad(format!("mehr als {MAX_TOKENS} Tokens gehen nicht")));
    }
    let name = body.name.trim().chars().filter(|c| !c.is_control()).take(80).collect::<String>();
    let name = if name.is_empty() { "API-Token".to_string() } else { name };
    let id = random_token(9);
    let token = format!("{TOKEN_PREFIX}{}", random_token(32));
    state.store.add_token(&id, &name, &sha256(token.as_bytes()))?;
    Ok(Json(json!({ "id": id, "name": name, "token": token })))
}

async fn delete_token(State(state): State<AppState>, _: Owner, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    if !state.store.delete_token(&id)? {
        return Err(ApiError::not_found());
    }
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_grows_after_the_free_tries() {
        let mut backoff = Backoff::default();
        for _ in 0..Backoff::FREE - 1 {
            backoff.failed();
        }
        assert!(backoff.wait().is_none());
        backoff.failed();
        assert!(backoff.wait().is_some());
        backoff.succeeded();
        assert!(backoff.wait().is_none());
    }

    #[test]
    fn only_bearer_tokens_of_ours_are_taken() {
        let with = |value: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::AUTHORIZATION, HeaderValue::from_str(value).unwrap());
            headers
        };
        assert_eq!(bearer(&with("Bearer uwudash_abc")), Some("uwudash_abc"));
        assert_eq!(bearer(&with("bearer  uwudash_abc ")), Some("uwudash_abc"));
        assert_eq!(bearer(&with("Basic uwudash_abc")), None);
        assert_eq!(bearer(&with("Bearer abc")), None);
        assert_eq!(bearer(&with(&format!("Bearer uwudash_{}", "a".repeat(200)))), None);
        assert_eq!(bearer(&HeaderMap::new()), None);
    }
}
