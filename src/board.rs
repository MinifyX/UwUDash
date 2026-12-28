//! The board: groups of tiles and widgets, and how the dashboard looks. Kept as one JSON
//! document, read and written whole: the web app edits it, the server checks it.
//!
//! Also the pictures the board uses — icons and wallpapers uploaded or imported from Homarr.

use crate::auth::Owner;
use crate::{ApiError, ApiResult, AppState, is_web_url};
use axum::extract::{Multipart, Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

pub const KEY: &str = "board";

/// What a tile can be.
pub const KINDS: &[&str] =
    &["app", "clock", "weather", "rss", "immich", "kuma", "docker", "proxmox", "loki", "prometheus", "note"];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Board {
    #[serde(default)]
    pub groups: Vec<Group>,
    /// Theme, wallpaper and the like: the web app's business, kept here so every device shows
    /// the same.
    #[serde(default)]
    pub appearance: Value,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Group {
    pub id: String,
    /// Without one, the group has no header: the row at the top.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub kind: String,
    /// Columns and rows it takes.
    #[serde(default = "one")]
    pub w: u8,
    #[serde(default = "one")]
    pub h: u8,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub description: String,
    /// What the ping asks, if not `url`.
    #[serde(default)]
    pub ping_url: String,
    #[serde(default = "yes")]
    pub ping: bool,
    /// The integration a widget reads from.
    #[serde(default)]
    pub integration: Option<String>,
    #[serde(default)]
    pub options: Value,
}

fn one() -> u8 {
    1
}

fn yes() -> bool {
    true
}

impl Item {
    pub fn new(id: impl Into<String>, kind: &str) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            w: 1,
            h: 1,
            name: String::new(),
            url: String::new(),
            icon: String::new(),
            description: String::new(),
            ping_url: String::new(),
            ping: true,
            integration: None,
            options: Value::Null,
        }
    }

    /// What a ping asks for this tile, if anything.
    pub fn ping_target(&self) -> Option<&str> {
        if self.kind != "app" || !self.ping {
            return None;
        }
        let target = if self.ping_url.is_empty() { &self.url } else { &self.ping_url };
        is_web_url(target).then_some(target.as_str())
    }
}

impl Board {
    /// What a new dashboard starts with.
    pub fn starter() -> Self {
        let mut clock = Item::new("clock", "clock");
        clock.w = 2;
        Board {
            groups: vec![
                Group { id: "top".into(), items: vec![clock], ..Default::default() },
                Group { id: "apps".into(), title: "Apps".into(), ..Default::default() },
            ],
            appearance: Value::Null,
        }
    }

    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.groups.iter().flat_map(|group| group.items.iter())
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items().find(|item| item.id == id)
    }

    /// Whether this is a board the dashboard can show; if not, what is wrong.
    pub fn check(&self) -> Result<(), String> {
        if self.groups.len() > 100 {
            return Err("zu viele Gruppen".into());
        }
        let mut ids = HashSet::new();
        let text = |what: &str, value: &str, max: usize| {
            if value.len() > max { Err(format!("{what} ist zu lang")) } else { Ok(()) }
        };
        let id = |value: &str| {
            !value.is_empty()
                && value.len() <= 64
                && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        };
        for group in &self.groups {
            if !id(&group.id) || !ids.insert(group.id.as_str()) {
                return Err(format!("die Gruppen-ID {:?} ist nicht verwendbar", group.id));
            }
            text("ein Gruppenname", &group.title, 200)?;
            if group.items.len() > 500 {
                return Err("zu viele Kacheln in einer Gruppe".into());
            }
            for item in &group.items {
                if !id(&item.id) || !ids.insert(item.id.as_str()) {
                    return Err(format!("die Kachel-ID {:?} ist nicht verwendbar", item.id));
                }
                if !KINDS.contains(&item.kind.as_str()) {
                    return Err(format!("Kacheln der Art {:?} gibt es nicht", item.kind));
                }
                if !(1..=12).contains(&item.w) || !(1..=12).contains(&item.h) {
                    return Err(format!("{} hat eine unpassende Größe", item.id));
                }
                text("ein Name", &item.name, 200)?;
                text("eine Beschreibung", &item.description, 2000)?;
                for (what, url) in [("Die Adresse", &item.url), ("Die Prüfadresse", &item.ping_url)] {
                    text(what, url, 2048)?;
                    if !url.is_empty() && !is_web_url(url) {
                        return Err(format!("{what} von {} ist keine http(s)-Adresse", display(item)));
                    }
                }
                text("ein Bild", &item.icon, 2048)?;
                if !item.icon.is_empty() && !is_web_url(&item.icon) && !item.icon.starts_with("/api/media/") {
                    return Err(format!("das Bild von {} ist keine http(s)-Adresse", display(item)));
                }
            }
        }
        Ok(())
    }
}

fn display(item: &Item) -> &str {
    if item.name.is_empty() { &item.id } else { &item.name }
}

pub fn load(state: &AppState) -> ApiResult<Board> {
    match state.store.get(KEY)? {
        Some(json) => serde_json::from_str(&json).map_err(|error| anyhow::anyhow!("the stored board: {error}").into()),
        None => Ok(Board::starter()),
    }
}

pub fn save(state: &AppState, board: &Board) -> ApiResult<()> {
    board.check().map_err(ApiError::bad)?;
    state.store.set(KEY, &serde_json::to_string(board).map_err(anyhow::Error::from)?)?;
    state.widgets.clear();
    state.board_changed.notify_one();
    Ok(())
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/board", get(get_board).put(put_board))
        .route("/api/media", post(upload))
        .route("/api/media/{id}", get(media).delete(delete_media))
}

async fn get_board(State(state): State<AppState>, _: Owner) -> ApiResult<Json<Board>> {
    Ok(Json(load(&state)?))
}

async fn put_board(State(state): State<AppState>, _: Owner, Json(board): Json<Board>) -> ApiResult<Json<Value>> {
    save(&state, &board)?;
    Ok(Json(json!({ "ok": true })))
}

/// Pictures the browser shows as they are: SVG is fine, as an image it runs no script, and opened
/// on its own the policy below keeps it from doing so.
pub const IMAGE_TYPES: &[&str] =
    &["image/png", "image/jpeg", "image/webp", "image/gif", "image/svg+xml", "image/avif", "image/x-icon"];
const MAX_MEDIA: usize = 12 << 20;

async fn upload(State(state): State<AppState>, _: Owner, mut form: Multipart) -> ApiResult<Json<Value>> {
    let field = form.next_field().await.map_err(|error| ApiError::bad(error.body_text()))?;
    let field = field.ok_or_else(|| ApiError::bad("keine Datei"))?;
    let name = field.file_name().unwrap_or("image").chars().take(200).collect::<String>();
    let content_type = field.content_type().unwrap_or_default().to_string();
    if !IMAGE_TYPES.contains(&content_type.as_str()) {
        return Err(ApiError::bad("nur Bilder (PNG, JPEG, WebP, GIF, SVG, AVIF)"));
    }
    let bytes = field.bytes().await.map_err(|error| ApiError::bad(error.body_text()))?;
    if bytes.len() > MAX_MEDIA {
        return Err(ApiError::bad("das Bild ist zu groß"));
    }
    let id = crate::crypto::random_token(12);
    state.store.put_media(&id, &name, &content_type, &bytes)?;
    Ok(Json(json!({ "id": id, "url": format!("/api/media/{id}") })))
}

async fn media(State(state): State<AppState>, _: Owner, Path(id): Path<String>) -> ApiResult<Response> {
    let media = state.store.media(&id)?.ok_or_else(ApiError::not_found)?;
    let mut response = (StatusCode::OK, media.bytes).into_response();
    let headers = response.headers_mut();
    let content_type = HeaderValue::from_str(&media.content_type).unwrap_or(HeaderValue::from_static("image/png"));
    headers.insert(header::CONTENT_TYPE, content_type);
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=604800, immutable"));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; sandbox"),
    );
    Ok(response)
}

async fn delete_media(State(state): State<AppState>, _: Owner, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    if !state.store.delete_media(&id)? {
        return Err(ApiError::not_found());
    }
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_starter_board_is_fine() {
        assert_eq!(Board::starter().check(), Ok(()));
    }

    #[test]
    fn links_go_only_to_web_addresses() {
        let mut board = Board::starter();
        let mut app = Item::new("a", "app");
        app.url = "javascript:alert(1)".into();
        board.groups[1].items.push(app);
        assert!(board.check().unwrap_err().contains("keine http(s)-Adresse"));
        board.groups[1].items[0].url = "https://app.example.com".into();
        assert_eq!(board.check(), Ok(()));
        board.groups[1].items[0].icon = "/api/media/abc".into();
        assert_eq!(board.check(), Ok(()));
    }

    #[test]
    fn ids_are_unique() {
        let mut board = Board::starter();
        board.groups[1].items.push(Item::new("clock", "clock"));
        assert!(board.check().is_err());
    }

    #[test]
    fn apps_ping_their_ping_address_or_their_link() {
        let mut app = Item::new("a", "app");
        assert_eq!(app.ping_target(), None);
        app.url = "https://app.example.com".into();
        assert_eq!(app.ping_target(), Some("https://app.example.com"));
        app.ping_url = "http://192.0.2.10:8080".into();
        assert_eq!(app.ping_target(), Some("http://192.0.2.10:8080"));
        app.ping = false;
        assert_eq!(app.ping_target(), None);
    }
}
