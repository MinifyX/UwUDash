//! Moving over from Homarr: its SQLite database becomes the board.
//!
//! Homarr keeps apps, widgets and their places per layout. The board with the most tiles is
//! taken, in its base (widest) layout. Its sections become groups; tiles that sit in the board's
//! root under a section's header row — that is how a board built with headers looks — join the
//! nearest header above them, everything above the first header is the top row. Pictures Homarr
//! keeps itself come along, integrations come along without their tokens (Homarr's are sealed
//! with its own key): those are entered again here.

use crate::auth::Owner;
use crate::board::{self, Board, Group, Item};
use crate::store::Integration;
use crate::{ApiError, ApiResult, AppState};
use axum::extract::{DefaultBodyLimit, Multipart, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/import", get(info))
        .route("/api/import/homarr", post(upload).layer(DefaultBodyLimit::max(256 << 20)))
        .route("/api/import/homarr/configured", post(configured))
}

/// What a Homarr database holds, as UwUDash sees it.
#[derive(Debug, Default)]
pub struct Imported {
    pub board: Board,
    /// Pictures: id, name, content type, bytes.
    pub media: Vec<(String, String, String, Vec<u8>)>,
    /// Integrations by Homarr's id.
    pub integrations: Vec<(String, Integration)>,
    pub skipped: Vec<String>,
}

fn superjson(text: Option<String>) -> Value {
    let value: Value = text.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null);
    match value.get("json") {
        Some(inner) => inner.clone(),
        None => value,
    }
}

fn size(value: i64) -> u8 {
    value.clamp(1, 12) as u8
}

/// Read a Homarr database.
pub fn read(path: &Path) -> Result<Imported, String> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(|error| format!("die Datenbank lässt sich nicht öffnen: {error}"))?;
    read_from(&conn).map_err(|error| format!("this does not look like a Homarr database: {error}"))
}

fn read_from(conn: &Connection) -> rusqlite::Result<Imported> {
    let mut imported = Imported::default();

    let board_id: Option<String> = conn
        .query_row(
            "select b.id from board b left join item i on i.board_id = b.id group by b.id order by count(i.id) desc limit 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let Some(board_id) = board_id else { return Ok(imported) };
    let layout_id: String = conn.query_row(
        "select id from layout where board_id = ?1 order by (role = 'base') desc, column_count desc limit 1",
        [&board_id],
        |row| row.get(0),
    )?;

    // Sections that are containers, with where their header sits.
    let mut query = conn.prepare(
        "select s.id, s.options, coalesce(sl.y_offset, s.y_offset, 0), coalesce(sl.x_offset, s.x_offset, 0)
         from section s left join section_layout sl on sl.section_id = s.id and sl.layout_id = ?2
         where s.board_id = ?1 and s.kind in ('container', 'category')",
    )?;
    let mut containers: Vec<(String, String, i64, i64)> = query
        .query_map([&board_id, &layout_id], |row| {
            let options = superjson(row.get(1)?);
            let title = options["title"].as_str().or(options["name"].as_str()).unwrap_or_default().to_string();
            Ok((row.get(0)?, title, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    containers.sort_by_key(|(_, _, y, x)| (*y, *x));

    // Apps, integrations and which item uses which.
    let mut query = conn.prepare("select id, name, description, icon_url, href, ping_url from app")?;
    let apps: HashMap<String, [String; 5]> = query
        .query_map([], |row| {
            let text = |index: usize| row.get::<_, Option<String>>(index).map(Option::unwrap_or_default);
            Ok((row.get(0)?, [text(1)?, text(2)?, text(3)?, text(4)?, text(5)?]))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut query = conn.prepare("select id, name, url, kind from integration")?;
    let integrations: Vec<(String, String, String, String)> = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut query = conn.prepare("select item_id, integration_id from integration_item")?;
    let uses: HashMap<String, String> =
        query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<rusqlite::Result<_>>()?;

    for (id, name, url, kind) in &integrations {
        let kind = match kind.as_str() {
            "immich" => "immich",
            "proxmox" => "proxmox",
            _ => continue,
        };
        imported.integrations.push((
            id.clone(),
            Integration {
                id: format!("homarr-{id}"),
                kind: kind.into(),
                name: name.clone(),
                url: url.trim_end_matches('/').to_string(),
                secret: None,
                insecure_tls: false,
            },
        ));
    }

    // The items, where they are.
    let mut query = conn.prepare(
        "select i.id, i.kind, i.options, i.advanced_options, l.section_id, l.x_offset, l.y_offset, l.width, l.height
         from item i join item_layout l on l.item_id = i.id
         where i.board_id = ?1 and l.layout_id = ?2",
    )?;
    let mut rows: Vec<(Item, String, i64, i64)> = Vec::new();
    let mut wanted_media: Vec<String> = Vec::new();
    let found = query.query_map([&board_id, &layout_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            superjson(row.get(2)?),
            superjson(row.get(3)?),
            row.get::<_, String>(4)?,
            row.get::<_, i64>(5)?,
            row.get::<_, i64>(6)?,
            row.get::<_, i64>(7)?,
            row.get::<_, i64>(8)?,
        ))
    })?;
    for found in found {
        let (id, kind, options, advanced, section, x, y, w, h) = found?;
        let mut item = Item::new(id.clone(), "app");
        item.w = size(w);
        item.h = size(h);
        item.name = advanced["title"].as_str().unwrap_or_default().to_string();
        match kind.as_str() {
            "app" => {
                let Some([name, description, icon, href, ping]) =
                    options["appId"].as_str().and_then(|app| apps.get(app))
                else {
                    imported.skipped.push(format!("an app tile without its app ({id})"));
                    continue;
                };
                item.name = name.clone();
                item.description = description.clone();
                item.url = if crate::is_web_url(href) { href.clone() } else { String::new() };
                item.ping_url = if crate::is_web_url(ping) { ping.clone() } else { String::new() };
                item.icon = match icon.strip_prefix("/api/user-medias/") {
                    Some(media) => {
                        wanted_media.push(media.to_string());
                        format!("/api/media/{media}")
                    }
                    None if crate::is_web_url(icon) => icon.clone(),
                    None => String::new(),
                };
            }
            "clock" => {
                item.kind = "clock".into();
                item.options = json!({
                    "seconds": options["showSeconds"].as_bool().unwrap_or(false),
                    "date": options["showDate"].as_bool().unwrap_or(true),
                });
            }
            "weather" => {
                item.kind = "weather".into();
                item.options = json!({
                    "latitude": options["location"]["latitude"],
                    "longitude": options["location"]["longitude"],
                    "place": options["location"]["name"],
                    "fahrenheit": options["isFormatFahrenheit"].as_bool().unwrap_or(false),
                    "forecast": options["hasForecast"].as_bool().unwrap_or(false),
                    "days": options["forecastDayCount"].as_u64().unwrap_or(5),
                });
            }
            "rssFeed" => {
                item.kind = "rss".into();
                item.options = json!({
                    "feeds": options["feedUrls"],
                    "max": options["maximumAmountPosts"].as_u64().unwrap_or(10),
                    "lines": options["textLinesClamp"].as_u64().unwrap_or(3),
                    "hide_summary": options["hideDescription"].as_bool().unwrap_or(false),
                });
            }
            "immich-serverStats" => {
                item.kind = "immich".into();
                item.options = json!({
                    "users": options["showUsers"].as_bool().unwrap_or(true),
                    "photos": options["showPhotos"].as_bool().unwrap_or(true),
                    "videos": options["showVideos"].as_bool().unwrap_or(true),
                    "storage": options["showStorage"].as_bool().unwrap_or(true),
                });
                item.integration = uses
                    .get(&id)
                    .and_then(|homarr| imported.integrations.iter().find(|(known, _)| known == homarr))
                    .map(|(_, integration)| integration.id.clone());
            }
            other => {
                imported.skipped.push(format!("a {other} widget"));
                continue;
            }
        }
        rows.push((item, section, x, y));
    }

    // Into groups: a container's own items, or the items under its header row.
    let mut groups: Vec<Group> = std::iter::once(Group { id: "top".into(), ..Default::default() })
        .chain(containers.iter().map(|(id, title, _, _)| Group {
            id: id.clone(),
            title: title.clone(),
            ..Default::default()
        }))
        .collect();
    rows.sort_by_key(|(_, _, x, y)| (*y, *x));
    for (item, section, _, y) in rows {
        let index = match containers.iter().position(|(id, ..)| *id == section) {
            Some(index) => index + 1,
            None => containers.iter().rposition(|(_, _, header, _)| *header <= y).map_or(0, |index| index + 1),
        };
        groups[index].items.push(item);
    }
    if groups[0].items.is_empty() {
        groups.remove(0);
    }
    imported.board.groups = groups;

    // Pictures.
    wanted_media.sort();
    wanted_media.dedup();
    for id in wanted_media {
        let media: Option<(String, String, Vec<u8>)> = conn
            .query_row("select name, content_type, content from media where id = ?", [&id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .optional()?;
        match media {
            Some((name, content_type, bytes)) if board::IMAGE_TYPES.contains(&content_type.as_str()) => {
                imported.media.push((id, name, content_type, bytes));
            }
            _ => imported.skipped.push(format!("the picture {id}")),
        }
    }
    Ok(imported)
}

/// Replace the board with the one in the Homarr database at `path`; the look stays.
pub fn import_into(state: &AppState, path: &Path) -> Result<String, String> {
    let imported = read(path)?;
    if imported.board.groups.is_empty() {
        return Err("die Datenbank hat kein Board".into());
    }
    let fail = |error: crate::store::Error| error.to_string();
    for (id, name, content_type, bytes) in &imported.media {
        state.store.put_media(id, name, content_type, bytes).map_err(fail)?;
    }
    let known = state.store.integrations().map_err(fail)?;
    for (_, integration) in &imported.integrations {
        // Importing again keeps the token entered since.
        if !known.iter().any(|it| it.id == integration.id) {
            state.store.put_integration(integration).map_err(fail)?;
        }
    }
    let mut board = imported.board;
    board.appearance = board::load(state).map(|current| current.appearance).unwrap_or_default();
    board::save(state, &board).map_err(|ApiError(_, message)| message)?;
    let tiles = board.items().count();
    let mut summary = format!(
        "{tiles} tiles in {} groups, {} pictures, {} integrations",
        board.groups.len(),
        imported.media.len(),
        imported.integrations.len()
    );
    if !imported.skipped.is_empty() {
        summary.push_str(&format!("; left out: {}", imported.skipped.join(", ")));
    }
    Ok(summary)
}

async fn info(State(state): State<AppState>, _: Owner) -> Json<Value> {
    let configured = state.config.homarr_db.as_ref().is_some_and(|path| path.exists());
    Json(json!({ "homarr_configured": configured }))
}

async fn configured(State(state): State<AppState>, _: Owner) -> ApiResult<Json<Value>> {
    let path =
        state.config.homarr_db.clone().ok_or_else(|| ApiError::bad("es ist keine Homarr-Datenbank eingebunden"))?;
    let summary = tokio::task::spawn_blocking({
        let state = state.clone();
        move || import_into(&state, &path)
    })
    .await
    .map_err(anyhow::Error::from)?
    .map_err(ApiError::bad)?;
    Ok(Json(json!({ "ok": true, "summary": summary })))
}

async fn upload(State(state): State<AppState>, _: Owner, mut form: Multipart) -> ApiResult<Json<Value>> {
    let field = form.next_field().await.map_err(|error| ApiError::bad(error.body_text()))?;
    let field = field.ok_or_else(|| ApiError::bad("keine Datei"))?;
    let bytes = field.bytes().await.map_err(|error| ApiError::bad(error.body_text()))?;
    if !bytes.starts_with(b"SQLite format 3\0") {
        return Err(ApiError::bad("das ist keine SQLite-Datenbank (Homarrs liegt unter appdata/db/db.sqlite)"));
    }
    let path = state.config.data.join(format!("homarr-import-{}.sqlite", crate::crypto::random_token(6)));
    tokio::fs::write(&path, &bytes).await.map_err(anyhow::Error::from)?;
    let summary = tokio::task::spawn_blocking({
        let state = state.clone();
        let path = path.clone();
        move || import_into(&state, &path)
    })
    .await
    .map_err(anyhow::Error::from);
    let _ = tokio::fs::remove_file(&path).await;
    let summary = summary?.map_err(ApiError::bad)?;
    Ok(Json(json!({ "ok": true, "summary": summary })))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A small Homarr database shaped like a real one: headers as empty containers, the tiles
    /// in the root section under them.
    pub(crate) fn fixture(path: &Path) {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(
            r#"
            create table board (id text, name text);
            create table layout (id text, name text, board_id text, column_count integer, breakpoint integer, role text);
            create table section (id text, board_id text, kind text, x_offset integer, y_offset integer, name text, options text);
            create table section_layout (section_id text, layout_id text, parent_section_id text, x_offset integer, y_offset integer, width integer, height integer);
            create table item (id text, board_id text, kind text, options text, advanced_options text);
            create table item_layout (item_id text, section_id text, layout_id text, x_offset integer, y_offset integer, width integer, height integer);
            create table app (id text, name text, description text, icon_url text, href text, ping_url text);
            create table integration (id text, name text, url text, kind text, app_id text);
            create table integration_item (item_id text, integration_id text);
            create table media (id text, name text, content blob, content_type text, size integer, created_at integer, creator_id text);

            insert into board values ('b1', 'Home');
            insert into layout values ('base', 'Base', 'b1', 14, 768, 'base'), ('mobile', 'Mobile', 'b1', 3, 0, 'mobile');
            insert into section values ('root', 'b1', 'empty', 0, 0, null, '{"json":{}}'),
                ('infra', 'b1', 'container', null, null, null, '{"json":{"title":"Infrastruktur"}}'),
                ('media', 'b1', 'container', null, null, null, '{"json":{"title":"Medien"}}');
            insert into section_layout values ('infra', 'base', 'root', 0, 2, 14, 1), ('media', 'base', 'root', 0, 4, 14, 1);
            insert into app values ('a1', 'NAS', 'Storage', '/api/user-medias/m1', 'https://nas.example.com', 'http://192.0.2.4:5000'),
                ('a2', 'Jellyfin', null, 'https://cdn.example.com/jellyfin.svg', 'https://tv.example.com', null),
                ('a3', 'Bad', null, null, 'javascript:alert(1)', null);
            insert into item values
                ('clock1', 'b1', 'clock', '{"json":{}}', '{"json":{"title":null}}'),
                ('weather1', 'b1', 'weather', '{"json":{"location":{"name":"Home","latitude":51.2,"longitude":6.5},"isFormatFahrenheit":false}}', '{"json":{}}'),
                ('immich1', 'b1', 'immich-serverStats', '{"json":{"showUsers":true}}', '{"json":{}}'),
                ('nas1', 'b1', 'app', '{"json":{"appId":"a1"}}', '{"json":{}}'),
                ('tv1', 'b1', 'app', '{"json":{"appId":"a2"}}', '{"json":{}}'),
                ('bad1', 'b1', 'app', '{"json":{"appId":"a3"}}', '{"json":{}}'),
                ('cal1', 'b1', 'calendar', '{"json":{}}', '{"json":{}}');
            insert into item_layout values
                ('clock1', 'root', 'base', 0, 0, 2, 1), ('weather1', 'root', 'base', 2, 0, 3, 2),
                ('immich1', 'root', 'base', 5, 0, 4, 3), ('nas1', 'root', 'base', 1, 3, 1, 1),
                ('tv1', 'root', 'base', 0, 5, 1, 1), ('bad1', 'root', 'base', 1, 5, 1, 1),
                ('cal1', 'root', 'base', 0, 1, 1, 1), ('nas1', 'root', 'mobile', 0, 9, 1, 1);
            insert into integration values ('i1', 'Immich', 'http://192.0.2.7:2283/', 'immich', null), ('i2', 'Unifi', 'https://192.0.2.1', 'unifiController', null);
            insert into integration_item values ('immich1', 'i1');
            insert into media values ('m1', 'nas.svg', X'3c7376672f3e', 'image/svg+xml', 6, 0, 'u');
            "#,
        )
        .unwrap();
    }

    #[test]
    fn a_homarr_board_becomes_groups() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db.sqlite");
        fixture(&path);
        let imported = read(&path).unwrap();
        let groups = &imported.board.groups;
        let titles: Vec<&str> = groups.iter().map(|group| group.title.as_str()).collect();
        assert_eq!(titles, ["", "Infrastruktur", "Medien"]);
        let ids = |index: usize| groups[index].items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids(0), ["clock1", "weather1", "immich1"]);
        assert_eq!(ids(1), ["nas1"]);
        assert_eq!(ids(2), ["tv1", "bad1"]);

        let nas = &groups[1].items[0];
        assert_eq!((nas.name.as_str(), nas.icon.as_str()), ("NAS", "/api/media/m1"));
        assert_eq!(nas.ping_url, "http://192.0.2.4:5000");
        assert_eq!(groups[2].items[1].url, "", "a javascript: link is dropped");
        let weather = &groups[0].items[1];
        assert_eq!((weather.w, weather.h), (3, 2));
        assert_eq!(weather.options["latitude"], 51.2);
        assert_eq!(groups[0].items[2].integration.as_deref(), Some("homarr-i1"));

        assert_eq!(imported.integrations.len(), 1);
        assert_eq!(imported.integrations[0].1.url, "http://192.0.2.7:2283");
        assert_eq!(imported.media.len(), 1);
        assert_eq!(imported.skipped, ["a calendar widget"]);
        assert_eq!(imported.board.check(), Ok(()));
    }
}
