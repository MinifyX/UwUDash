//! The web app, built into the binary: every path that is not the API is a file of it, or the
//! app itself, which finds its way from there.
//!
//! Files come compressed already (brotli or gzip, whichever the browser takes), those with a
//! content hash in their name are cached for good. Icons come from wherever the board says, so
//! images may come from any HTTPS address; scripts only from here.

use crate::AppState;
use crate::assets::{self, Asset};
use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;

const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self'; \
     style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self'; connect-src 'self'; \
     manifest-src 'self'; worker-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; \
     frame-ancestors 'none'";

pub fn routes() -> Router<AppState> {
    Router::new().route("/", get(app))
}

async fn app(headers: HeaderMap) -> Response {
    match assets::find("/index.html") {
        Some(index) => respond(index, &headers),
        None => Html(format!(
            "<!doctype html><meta charset=\"utf-8\"><title>UwUDash</title>\
             <p style=\"font-family:sans-serif\">UwUDash {} is running. This build has no web app.</p>",
            env!("CARGO_PKG_VERSION")
        ))
        .into_response(),
    }
}

/// Everything no route took: a file of the app, the app for a path of its own, or a 404.
pub async fn fallback(request: Request) -> Response {
    let path = request.uri().path();
    if path.starts_with("/api/") {
        return crate::error(StatusCode::NOT_FOUND, "not found");
    }
    if let Some(asset) = assets::find(path) {
        return respond(asset, request.headers());
    }
    // A path without a file extension is one of the app's own pages.
    let last = path.rsplit('/').next().unwrap_or_default();
    if !last.contains('.') {
        return app(request.headers().clone()).await;
    }
    crate::error(StatusCode::NOT_FOUND, "not found")
}

fn respond(asset: &'static Asset, request: &HeaderMap) -> Response {
    let accepts = request.get(header::ACCEPT_ENCODING).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let takes =
        |coding: &str| accepts.split(',').any(|part| part.split(';').next().is_some_and(|name| name.trim() == coding));
    let (bytes, encoding) = match (asset.brotli, asset.gzip) {
        (Some(brotli), _) if takes("br") => (brotli, Some("br")),
        (_, Some(gzip)) if takes("gzip") => (gzip, Some("gzip")),
        _ => (asset.bytes, None),
    };
    let cache = if asset.path.starts_with("/assets/") {
        "public, max-age=31536000, immutable"
    } else if asset.path.ends_with(".html") || asset.path == "/sw.js" || asset.path.ends_with(".webmanifest") {
        "no-cache"
    } else {
        "public, max-age=86400"
    };
    let mut response = (StatusCode::OK, bytes).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(asset.content_type));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    if asset.brotli.is_some() || asset.gzip.is_some() {
        headers.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    }
    if let Some(encoding) = encoding {
        headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static(encoding));
    }
    if asset.content_type.starts_with("text/html") {
        headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(CONTENT_SECURITY_POLICY));
    }
    response
}
