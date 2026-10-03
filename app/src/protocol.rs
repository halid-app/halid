//! `fc://` (SPEC §9.4): the frames' previews, from the engine. Windows serves
//! the same paths as `http://fc.localhost/…`.
//!
//! ```text
//! /preview/{scan}/{variant}/{frame}?size=tile|detail&rev=n[&before=1][&view=frame|negative|capture]
//! /thumb/{scan}/{frame}/{look}        named by its look, so it never changes
//! /embedded/{scan}/{frame}            the RAW's own preview, before conversion
//! ```

use std::time::Duration;

use fc_engine::{Previews, Size, View};
use tauri::http::{Request, Response, StatusCode};

/// How long a request waits for a render, or an embedded preview being made.
const WAIT: Duration = Duration::from_secs(5);

pub fn serve(previews: &Previews, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = request.uri();
    let path: Vec<&str> = uri.path().trim_start_matches('/').split('/').collect();
    let query = |name: &str| uri.query().unwrap_or("").split('&').find_map(|kv| kv.strip_prefix(name)?.strip_prefix('='));
    let (jpeg, cache) = match path.as_slice() {
        ["preview", scan, variant, frame] => {
            let size = match query("size") {
                Some("detail") => Size::Detail,
                _ => Size::Tile,
            };
            let rev = query("rev").and_then(|r| r.parse().ok()).unwrap_or(0);
            // §9.4's views: the frame uncropped, or the whole capture as the
            // negative or converted.
            let view = match query("view") {
                Some("frame") => View::Frame,
                Some("negative") => View::CaptureNegative,
                Some("capture") => View::CaptureConverted,
                _ => View::Final,
            };
            let key = ((*scan).into(), (*variant).into(), (*frame).into());
            let jpeg = previews.frame(&key, size, rev, query("before") == Some("1"), view, WAIT).map(|j| j.as_ref().clone());
            (jpeg, "no-store")
        }
        ["thumb", scan, frame, look] => (previews.thumb(scan, frame, look, WAIT), "max-age=31536000, immutable"),
        ["embedded", scan, frame] => (previews.embedded(&(*scan).into(), &(*frame).into(), WAIT), "no-store"),
        _ => (None, "no-store"),
    };
    let response = Response::builder().header("Cache-Control", cache).header("Access-Control-Allow-Origin", "*");
    match jpeg {
        Some(bytes) => response.status(StatusCode::OK).header("Content-Type", "image/jpeg").body(bytes),
        None => response.status(StatusCode::NOT_FOUND).body(Vec::new()),
    }
    .expect("a valid response")
}
