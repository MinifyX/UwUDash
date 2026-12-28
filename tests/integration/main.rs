//! The API from the outside: the whole router, in memory, no network.

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

const ORIGIN: &str = "http://dash.localhost";

struct Server {
    _dir: tempfile::TempDir,
    data: std::path::PathBuf,
    app: axum::Router,
    state: uwudash::AppState,
    cookie: Option<String>,
}

struct Answer {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: Value,
}

impl Server {
    fn new() -> Self {
        Self::with_homarr(None)
    }

    fn with_homarr(homarr_db: Option<std::path::PathBuf>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let config = uwudash::Config {
            data: data.clone(),
            listen: "127.0.0.1:0".parse().unwrap(),
            origin: ORIGIN.into(),
            homarr_db,
            hash_cost: uwudash::crypto::HashCost::cheap(),
            ping: false,
        };
        let state = uwudash::AppState::new(config).unwrap();
        Self { _dir: dir, data, app: uwudash::router(state.clone()), state, cookie: None }
    }

    async fn send(&mut self, method: &str, path: &str, body: Option<Value>) -> Answer {
        let mut request = Request::builder().method(method).uri(path).header(header::ORIGIN, ORIGIN);
        if let Some(cookie) = &self.cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let request = match body {
            Some(body) => request.header(header::CONTENT_TYPE, "application/json").body(Body::from(body.to_string())),
            None => request.body(Body::empty()),
        }
        .unwrap();
        self.answer(request).await
    }

    async fn answer(&mut self, request: Request<Body>) -> Answer {
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        if let Some(set) = headers.get(header::SET_COOKIE) {
            let pair = set.to_str().unwrap().split(';').next().unwrap().to_string();
            self.cookie = if pair.ends_with('=') { None } else { Some(pair) };
        }
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Answer { status, headers, body }
    }

    async fn get(&mut self, path: &str) -> Answer {
        self.send("GET", path, None).await
    }

    fn setup_code(&self) -> String {
        std::fs::read_to_string(self.data.join("setup-code")).unwrap()
    }

    /// Set the password up and stay signed in.
    async fn signed_in() -> Self {
        let mut server = Self::new();
        let code = server.setup_code();
        let answer =
            server.send("POST", "/api/auth/setup", Some(json!({ "code": code, "password": "correct horse" }))).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        server
    }
}

#[tokio::test]
async fn the_first_password_needs_the_setup_code() {
    let mut server = Server::new();
    assert_eq!(server.get("/api/auth/state").await.body["setup"], true);
    let wrong =
        server.send("POST", "/api/auth/setup", Some(json!({ "code": "nope", "password": "correct horse" }))).await;
    assert_eq!(wrong.status, StatusCode::FORBIDDEN);
    let code = server.setup_code();
    let short = server.send("POST", "/api/auth/setup", Some(json!({ "code": code, "password": "short" }))).await;
    assert_eq!(short.status, StatusCode::BAD_REQUEST);
    let fine = server.send("POST", "/api/auth/setup", Some(json!({ "code": code, "password": "correct horse" }))).await;
    assert_eq!(fine.status, StatusCode::OK);
    let cookie = fine.headers[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"), "{cookie}");
    assert!(!server.data.join("setup-code").exists());

    let state = server.get("/api/auth/state").await.body;
    assert_eq!((state["setup"].clone(), state["signed_in"].clone()), (json!(false), json!(true)));
    let again = server.send("POST", "/api/auth/setup", Some(json!({ "code": code, "password": "another one" }))).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn signing_in_and_out() {
    let mut server = Server::signed_in().await;
    server.send("POST", "/api/auth/logout", None).await;
    assert_eq!(server.cookie, None);
    assert_eq!(server.get("/api/board").await.status, StatusCode::UNAUTHORIZED);
    let wrong = server.send("POST", "/api/auth/login", Some(json!({ "password": "wrong horse" }))).await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    let right = server.send("POST", "/api/auth/login", Some(json!({ "password": "correct horse" }))).await;
    assert_eq!(right.status, StatusCode::OK);
    assert_eq!(server.get("/api/board").await.status, StatusCode::OK);
}

#[tokio::test]
async fn a_new_password_ends_the_other_sessions() {
    let mut server = Server::signed_in().await;
    let first = server.cookie.clone();
    server.send("POST", "/api/auth/login", Some(json!({ "password": "correct horse" }))).await;
    let change = server
        .send("POST", "/api/auth/password", Some(json!({ "current": "correct horse", "new": "battery staple" })))
        .await;
    assert_eq!(change.status, StatusCode::OK);
    assert_eq!(server.get("/api/board").await.status, StatusCode::OK);
    server.cookie = first;
    assert_eq!(server.get("/api/board").await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn changes_from_another_origin_are_refused() {
    let mut server = Server::signed_in().await;
    let request = Request::builder()
        .method("PUT")
        .uri("/api/board")
        .header(header::ORIGIN, "https://evil.example.com")
        .header(header::COOKIE, server.cookie.clone().unwrap())
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .unwrap();
    assert_eq!(server.answer(request).await.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_board_is_kept_and_checked() {
    let mut server = Server::signed_in().await;
    let mut board = server.get("/api/board").await.body;
    assert_eq!(board["groups"][0]["items"][0]["kind"], "clock");
    board["groups"][1]["items"] =
        json!([{ "id": "nas", "kind": "app", "name": "NAS", "url": "https://nas.example.com" }]);
    board["appearance"] = json!({ "theme": "glass" });
    assert_eq!(server.send("PUT", "/api/board", Some(board.clone())).await.status, StatusCode::OK);
    let kept = server.get("/api/board").await.body;
    assert_eq!(kept["groups"][1]["items"][0]["name"], "NAS");
    assert_eq!(kept["groups"][1]["items"][0]["ping"], true);
    assert_eq!(kept["appearance"]["theme"], "glass");

    board["groups"][1]["items"][0]["url"] = json!("javascript:alert(1)");
    let refused = server.send("PUT", "/api/board", Some(board)).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn tokens_never_come_back() {
    let mut server = Server::signed_in().await;
    let created = server
        .send(
            "POST",
            "/api/integrations",
            Some(json!({ "kind": "immich", "name": "Immich", "url": "http://192.0.2.7:2283/", "secret": "abc123" })),
        )
        .await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.body);
    assert_eq!(created.body["url"], "http://192.0.2.7:2283");
    assert_eq!(created.body["has_secret"], true);
    let id = created.body["id"].as_str().unwrap().to_string();
    let list = server.get("/api/integrations").await.body;
    assert!(!list.to_string().contains("abc123"));

    // Left out, the token stays; empty, it is gone.
    let path = format!("/api/integrations/{id}");
    let kept = server
        .send("PUT", &path, Some(json!({ "kind": "immich", "name": "Fotos", "url": "http://192.0.2.7:2283" })))
        .await;
    assert_eq!((kept.body["name"].clone(), kept.body["has_secret"].clone()), (json!("Fotos"), json!(true)));
    let cleared = server
        .send(
            "PUT",
            &path,
            Some(json!({ "kind": "immich", "name": "Fotos", "url": "http://192.0.2.7:2283", "secret": "" })),
        )
        .await;
    assert_eq!(cleared.body["has_secret"], false);

    let bad = server
        .send("POST", "/api/integrations", Some(json!({ "kind": "nope", "name": "x", "url": "http://192.0.2.7" })))
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    assert_eq!(server.send("DELETE", &path, None).await.status, StatusCode::OK);
}

#[tokio::test]
async fn api_tokens_read_the_service_status_and_nothing_else() {
    let mut server = Server::signed_in().await;
    let mut board = server.get("/api/board").await.body;
    board["groups"][0]["items"] = json!([
        { "id": "a", "kind": "app", "name": "Mail", "url": "https://mail.example.com" },
        { "id": "b", "kind": "app", "name": "", "url": "https://wiki.example.com" },
    ]);
    assert_eq!(server.send("PUT", "/api/board", Some(board)).await.status, StatusCode::OK);
    let status =
        |up| uwudash::status::Status { up, ms: 3, code: None, error: Some("https://secret.test".into()), at: 1 };
    server.state.status.set("a", status(false));
    server.state.status.set("b", status(true));

    let made = server.send("POST", "/api/auth/tokens", Some(json!({ "name": " Mello\n" }))).await;
    assert_eq!(made.status, StatusCode::OK, "{}", made.body);
    assert_eq!(made.body["name"], "Mello");
    let token = made.body["token"].as_str().unwrap().to_string();
    assert!(token.starts_with("uwudash_"));
    let list = server.get("/api/auth/tokens").await.body;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert!(list[0].get("token").is_none() && list[0].get("hash").is_none(), "{list}");

    let cookie = server.cookie.take();
    let bearer = |path: &str, token: &str| {
        Request::get(path).header(header::AUTHORIZATION, format!("Bearer {token}")).body(Body::empty()).unwrap()
    };
    let services = server.answer(bearer("/api/services", &token)).await;
    assert_eq!(services.status, StatusCode::OK);
    assert_eq!(services.body, json!([{ "name": "Mail", "up": false, "at": 1 }, { "name": "b", "up": true, "at": 1 }]));
    for path in ["/api/status", "/api/board", "/api/auth/tokens", "/api/integrations"] {
        assert_eq!(server.answer(bearer(path, &token)).await.status, StatusCode::UNAUTHORIZED, "{path}");
    }
    let made_by_token = Request::post("/api/auth/tokens")
        .header(header::ORIGIN, ORIGIN)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .unwrap();
    assert_eq!(server.answer(made_by_token).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(server.get("/api/services").await.status, StatusCode::UNAUTHORIZED);
    let wrong = format!("{token}x");
    assert_eq!(server.answer(bearer("/api/services", &wrong)).await.status, StatusCode::UNAUTHORIZED);

    server.cookie = cookie;
    assert_eq!(server.get("/api/services").await.status, StatusCode::OK);
    let id = list[0]["id"].as_str().unwrap();
    assert_eq!(server.send("DELETE", &format!("/api/auth/tokens/{id}"), None).await.status, StatusCode::OK);
    assert_eq!(server.answer(bearer("/api/services", &token)).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(server.send("DELETE", &format!("/api/auth/tokens/{id}"), None).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_widget_without_an_integration_says_so() {
    let mut server = Server::signed_in().await;
    let mut board = server.get("/api/board").await.body;
    board["groups"][1]["items"] = json!([{ "id": "pics", "kind": "immich" }]);
    server.send("PUT", "/api/board", Some(board)).await;
    let answer = server.get("/api/widgets/pics").await.body;
    assert_eq!(answer, json!({ "ok": false, "error": "keine Integration gewählt" }));
    assert_eq!(server.get("/api/widgets/nope").await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn pictures_are_uploaded_and_served_sandboxed() {
    let mut server = Server::signed_in().await;
    let boundary = "XyZ";
    let body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"icon.svg\"\r\nContent-Type: image/svg+xml\r\n\r\n<svg/>\r\n--{boundary}--\r\n"
    );
    let request = Request::builder()
        .method("POST")
        .uri("/api/media")
        .header(header::ORIGIN, ORIGIN)
        .header(header::COOKIE, server.cookie.clone().unwrap())
        .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
        .body(Body::from(body))
        .unwrap();
    let uploaded = server.answer(request).await;
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
    let url = uploaded.body["url"].as_str().unwrap().to_string();
    let served = server.get(&url).await;
    assert_eq!(served.headers[header::CONTENT_TYPE], "image/svg+xml");
    assert!(served.headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap().contains("sandbox"));
}

#[tokio::test]
async fn the_homarr_board_comes_over_on_the_first_start() {
    let dir = tempfile::tempdir().unwrap();
    let homarr = dir.path().join("db.sqlite");
    homarr_fixture(&homarr);
    let mut server = Server::with_homarr(Some(homarr));
    let code = server.setup_code();
    server.send("POST", "/api/auth/setup", Some(json!({ "code": code, "password": "correct horse" }))).await;
    let board = server.get("/api/board").await.body;
    let titles: Vec<&str> =
        board["groups"].as_array().unwrap().iter().map(|group| group["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["", "Infrastruktur"]);
    assert_eq!(board["groups"][1]["items"][0]["icon"], "/api/media/m1");
    assert_eq!(server.get("/api/media/m1").await.status, StatusCode::OK);
    let integrations = server.get("/api/integrations").await.body;
    assert_eq!(integrations[0]["kind"], "immich");
    assert_eq!(server.get("/api/import").await.body["homarr_configured"], true);
}

#[tokio::test]
async fn the_api_is_never_the_web_app() {
    let mut server = Server::new();
    assert_eq!(server.get("/api/nope").await.status, StatusCode::NOT_FOUND);
    let root = server.get("/").await;
    assert_eq!(root.status, StatusCode::OK);
    assert_eq!(root.headers[header::X_FRAME_OPTIONS], "DENY");
    assert_eq!(server.get("/settings").await.status, StatusCode::OK);
    assert_eq!(server.get("/api/health").await.body["ok"], true);
}

fn homarr_fixture(path: &std::path::Path) {
    let conn = rusqlite::Connection::open(path).unwrap();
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
        insert into layout values ('base', 'Base', 'b1', 14, 768, 'base');
        insert into section values ('root', 'b1', 'empty', 0, 0, null, '{"json":{}}'),
            ('infra', 'b1', 'container', null, null, null, '{"json":{"title":"Infrastruktur"}}');
        insert into section_layout values ('infra', 'base', 'root', 0, 2, 14, 1);
        insert into app values ('a1', 'NAS', null, '/api/user-medias/m1', 'https://nas.example.com', null);
        insert into item values ('clock1', 'b1', 'clock', '{"json":{}}', '{"json":{}}'),
            ('nas1', 'b1', 'app', '{"json":{"appId":"a1"}}', '{"json":{}}');
        insert into item_layout values ('clock1', 'root', 'base', 0, 0, 2, 1), ('nas1', 'root', 'base', 0, 3, 1, 1);
        insert into integration values ('i1', 'Immich', 'http://192.0.2.7:2283', 'immich', null);
        insert into integration_item values ('x', 'i1');
        insert into media values ('m1', 'nas.png', X'89504e47', 'image/png', 4, 0, 'u');
        "#,
    )
    .unwrap();
}
