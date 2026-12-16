//! The built web app (`OC_WEB_DIST`): its files, and `index.html` for every other path (client-side routes).

use axum::http::{header, HeaderValue};
use axum::Router;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

/// Serves `dist`. Its `assets/` are named by their content's hash, so browsers keep them for good; everything else
/// (`index.html`, which names the current assets) is revalidated on every load.
pub fn router(dist: &str) -> Router {
    let assets = Router::new()
        .fallback_service(ServeDir::new(format!("{dist}/assets")))
        .layer(SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable")));
    Router::new()
        .nest("/assets", assets)
        .fallback_service(ServeDir::new(dist).fallback(ServeFile::new(format!("{dist}/index.html"))))
        .layer(SetResponseHeaderLayer::if_not_present(header::CACHE_CONTROL, HeaderValue::from_static("no-cache")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{header, Request, StatusCode};
    use tower_service::Service;

    async fn get(dist: &str, path: &str) -> (StatusCode, String, String) {
        let res = router(dist).call(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
        let cache = res.headers().get(header::CACHE_CONTROL).map(|v| v.to_str().unwrap().to_string()).unwrap_or_default();
        let status = res.status();
        let body = http_body_util::BodyExt::collect(res.into_body()).await.unwrap().to_bytes();
        (status, cache, String::from_utf8_lossy(&body).into_owned())
    }

    /// Built assets carry their content's hash in their name, so browsers keep them; `index.html` names the current
    /// ones, so it is checked every time.
    #[tokio::test]
    async fn hashed_assets_are_cached_for_good_and_the_page_is_revalidated() {
        let dir = std::env::temp_dir().join(format!("oc-spa-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::write(dir.join("assets/index-abc123.js"), "console.log(1)").unwrap();
        std::fs::write(dir.join("index.html"), "<html>app</html>").unwrap();
        let dist = dir.to_str().unwrap();
        assert_eq!(get(dist, "/assets/index-abc123.js").await, (StatusCode::OK, "public, max-age=31536000, immutable".into(), "console.log(1)".into()));
        assert_eq!(get(dist, "/security/cloud").await, (StatusCode::OK, "no-cache".into(), "<html>app</html>".into()));
        assert_eq!(get(dist, "/").await.1, "no-cache");
        // A missing asset (an old build's) is a 404, not the page served as JavaScript.
        assert_eq!(get(dist, "/assets/index-old.js").await.0, StatusCode::NOT_FOUND);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
