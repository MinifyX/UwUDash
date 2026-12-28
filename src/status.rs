//! Whether each app answers, and how fast: every minute, and at once when the board changes.
//!
//! Any answer below 500 counts as up — a login page, a redirect, a 401 all say the service is
//! there. A 5xx usually comes from a proxy whose service is gone, so that counts as down.

use crate::auth::{Owner, StatusReader};
use crate::{ApiResult, AppState};
use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use futures_util::StreamExt;
use parking_lot::RwLock;
use serde::Serialize;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const EVERY: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub up: bool,
    /// How long the answer took.
    pub ms: u32,
    pub code: Option<u16>,
    pub error: Option<String>,
    /// When it was asked, in seconds since 1970.
    pub at: i64,
}

#[derive(Default)]
pub struct Statuses {
    by_item: RwLock<HashMap<String, Status>>,
}

impl Statuses {
    pub fn snapshot(&self) -> HashMap<String, Status> {
        self.by_item.read().clone()
    }

    /// Sets one app's status by hand, as tests do.
    pub fn set(&self, id: &str, status: Status) {
        self.by_item.write().insert(id.to_string(), status);
    }
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/status", get(statuses)).route("/api/services", get(services))
}

async fn statuses(State(state): State<AppState>, _: Owner) -> ApiResult<Json<HashMap<String, Status>>> {
    Ok(Json(state.status.snapshot()))
}

/// One checked service, as an API token sees it: no addresses, no error texts.
#[derive(Debug, Serialize)]
pub struct Service {
    pub name: String,
    pub up: bool,
    pub at: i64,
}

/// Every checked app by name, for the owner or an API token.
async fn services(State(state): State<AppState>, _: StatusReader) -> ApiResult<Json<Vec<Service>>> {
    let board = crate::board::load(&state)?;
    let statuses = state.status.snapshot();
    let mut list: Vec<Service> = board
        .items()
        .filter_map(|item| {
            let status = statuses.get(&item.id)?;
            let name = if item.name.is_empty() { item.id.clone() } else { item.name.clone() };
            Some(Service { name, up: status.up, at: status.at })
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Json(list))
}

/// The loop: ask everything, wait a minute or until the board changes, again.
pub async fn run(state: AppState) {
    loop {
        round(&state).await;
        tokio::select! {
            _ = tokio::time::sleep(EVERY) => {}
            _ = state.board_changed.notified() => {}
        }
    }
}

/// Ask every app once, sixteen at a time.
pub async fn round(state: &AppState) {
    let Ok(board) = crate::board::load(state) else { return };
    let targets: Vec<(String, String)> =
        board.items().filter_map(|item| Some((item.id.clone(), item.ping_target()?.to_string()))).collect();
    let results: Vec<(String, Status)> = futures_util::stream::iter(targets)
        .map(|(id, url)| async move { (id, ping(state, &url).await) })
        .buffer_unordered(16)
        .collect()
        .await;
    *state.status.by_item.write() = results.into_iter().collect();
}

pub async fn ping(state: &AppState, url: &str) -> Status {
    let started = Instant::now();
    let answer = state.net.ping.get(url).send().await;
    let ms = started.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
    let at = crate::store::now();
    match answer {
        Ok(response) => {
            let code = response.status().as_u16();
            Status { up: code < 500, ms, code: Some(code), error: None, at }
        }
        Err(error) => Status { up: false, ms, code: None, error: Some(crate::net::describe(error)), at },
    }
}
