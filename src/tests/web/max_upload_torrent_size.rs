//! Crate tests for the configurable torrent upload body limit
//! (`[api] max_upload_torrent_size`).
//!
//! ## Test index
//!
//! | Test | What it proves |
//! |------|----------------|
//! | [`configured_limit_is_enforced_on_the_upload_route`] | The configured value reaches the upload route's body limit. |
//! | [`default_limit_allows_bodies_larger_than_axum_default`] | The 10 MiB default still allows uploads above axum's 2 MiB default. |
//! | [`other_api_routes_keep_the_default_body_limit`] | Changing the upload limit does not change other API routes' limit. |

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use bytes::Bytes;
use futures_util::stream;
use tempfile::NamedTempFile;
use tower::ServiceExt as _;

use super::require_permission::{register_and_sign, test_app_data};
use crate::config::DEFAULT_MAX_UPLOAD_TORRENT_SIZE;
use crate::web::api::server::v1::routes::router;

const BOUNDARY: &str = "torrust-upload-limit-test-boundary";

/// Create a temporary `SQLite` database below `target/tmp` and return a path
/// relative to the current directory, which is what the `sqlite://` URL needs
/// on Windows (an absolute path would make the drive letter look like a port).
fn temp_db_path(prefix: &str) -> (NamedTempFile, String) {
    let cwd = std::env::current_dir().unwrap();
    let dir = cwd.join("target/tmp");
    std::fs::create_dir_all(&dir).unwrap();
    let tmp = tempfile::Builder::new()
        .prefix(prefix)
        .suffix(".db")
        .tempfile_in(&dir)
        .unwrap();
    let relative = tmp.path().strip_prefix(&cwd).unwrap().to_string_lossy().replace('\\', "/");
    (tmp, relative)
}

/// Build a chunked multipart body with a single torrent file field.
///
/// The stream yields one chunk per poll (with a short yield between chunks) so
/// the multipart parser reads the field incrementally, as it would over a
/// network connection. An always-ready in-memory stream would let the parser
/// drain the whole body during header parsing, before the handler can map the
/// body-limit error.
#[allow(clippy::needless_collect)] // Copied chunks are owned so the body stream is `'static`.
fn multipart_torrent_body(payload_len: usize, chunk_len: usize) -> Body {
    let header = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"torrent\"; filename=\"test.torrent\"\r\nContent-Type: application/x-bittorrent\r\n\r\n"
    );
    let footer = format!("\r\n--{BOUNDARY}--\r\n");

    let mut bytes = Vec::with_capacity(header.len() + payload_len + footer.len());
    bytes.extend_from_slice(header.as_bytes());
    bytes.extend(std::iter::repeat_n(b'x', payload_len));
    bytes.extend_from_slice(footer.as_bytes());

    let chunks = bytes.chunks(chunk_len).map(Bytes::copy_from_slice).collect::<Vec<_>>();
    let body_stream = stream::unfold(chunks.into_iter(), |mut chunks| async move {
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        chunks.next().map(|chunk| (Ok::<Bytes, std::io::Error>(chunk), chunks))
    });

    Body::from_stream(body_stream)
}

fn upload_request(token: &str, body: Body) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/v1/torrent/upload")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={BOUNDARY}"))
        .body(body)
        .unwrap()
}

#[tokio::test]
async fn configured_limit_is_enforced_on_the_upload_route() {
    let (_tmp, db_path) = temp_db_path("upload-limit-enforced-");
    let app_data = test_app_data(&db_path).await;
    app_data.cfg.settings.write().await.api.max_upload_torrent_size = 1_024;
    let router = router(app_data.clone()).await;
    let (_user_id, token) = register_and_sign(&app_data, "upload_limit_user", "registered").await;

    let response = router
        .oneshot(upload_request(&token, multipart_torrent_body(4_096, 512)))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = String::from_utf8(body.to_vec()).unwrap();
    assert!(
        body.contains("Review the request body size limit"),
        "unexpected response body: {body}"
    );
}

#[tokio::test]
async fn default_limit_allows_bodies_larger_than_axum_default() {
    let (_tmp, db_path) = temp_db_path("upload-limit-default-");
    let app_data = test_app_data(&db_path).await;
    app_data.cfg.settings.write().await.api.max_upload_torrent_size = DEFAULT_MAX_UPLOAD_TORRENT_SIZE;
    let router = router(app_data.clone()).await;
    let (_user_id, token) = register_and_sign(&app_data, "upload_default_limit_user", "registered").await;

    // Above axum's 2 MiB default and below the 10 MiB upload default. An
    // invalid torrent that passes the limit is answered with a 400.
    let body = multipart_torrent_body(3 * 1024 * 1024, 64 * 1024);
    let response = router.oneshot(upload_request(&token, body)).await.unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn other_api_routes_keep_the_default_body_limit() {
    let (_tmp, db_path) = temp_db_path("upload-limit-other-routes-");
    let app_data = test_app_data(&db_path).await;
    app_data.cfg.settings.write().await.api.max_upload_torrent_size = 1_024;
    let router = router(app_data).await;

    // A 3 MiB JSON body to a non-upload route must still reach the JSON
    // extractor (which rejects it with 400) instead of the 1 KiB upload limit
    // (which would reject it with 413).
    let chunks = vec![b'x'; 3 * 1024 * 1024]
        .chunks(64 * 1024)
        .map(|chunk| Ok::<Bytes, std::io::Error>(Bytes::copy_from_slice(chunk)))
        .collect::<Vec<_>>();
    let request = Request::builder()
        .method("POST")
        .uri("/v1/user/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from_stream(stream::iter(chunks)))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}
