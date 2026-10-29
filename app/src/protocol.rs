//! `fc://` (SPEC §9.4): the frames' previews, from the engine. Windows serves
//! the same paths as `http://fc.localhost/…`.
//!
//! ```text
//! /preview/{scan}/{variant}/{frame}?size=tile|detail&rev=n[&before=auto|uncorrected][&view=frame|negative|capture]
//! /region/{scan}/{variant}/{frame}?rev=n&rect=x,y,w,h&scale=s[&before=…]   full resolution, zoomed
//! /clip/{scan}/{variant}/{frame}?rev=n&end=shadows|highlights               a PNG mask
//! /density/{scan}/{variant}/{frame}?key=k     stage 5 at detail size, for GPU previews
//! /look/{scan}/{variant}/{frame}?rev=n[&before=…]   its look, for GPU previews
//! /thumb/{scan}/{frame}/{look}        named by its look, so it never changes
//! /embedded/{scan}/{frame}            the RAW's own preview, before conversion
//! ```

use std::time::Duration;

use halid_engine::{BeforeShows, ClipEnd, Crop, Previews, Size, View};
use tauri::http::{Request, Response, StatusCode};

/// How long a request waits for a render, or an embedded preview being made.
const WAIT: Duration = Duration::from_secs(5);

pub fn serve(previews: &Previews, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = request.uri();
    let path: Vec<&str> = uri.path().trim_start_matches('/').split('/').collect();
    let query = |name: &str| uri.query().unwrap_or("").split('&').find_map(|kv| kv.strip_prefix(name)?.strip_prefix('='));
    // What a before shows (FR-VIEW-01).
    let before = match query("before") {
        Some("auto") => Some(BeforeShows::Auto),
        Some("uncorrected") => Some(BeforeShows::Uncorrected),
        _ => None,
    };
    let mut kind = "image/jpeg";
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
            let jpeg = previews.frame(&key, size, rev, before, view, WAIT).map(|j| j.as_ref().clone());
            (jpeg, "no-store")
        }
        ["region", scan, variant, frame] => {
            let rect = query("rect").map(|r| r.split(',').filter_map(|v| v.parse::<f32>().ok()).collect::<Vec<_>>());
            let scale = query("scale").and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
            let rev = query("rev").and_then(|v| v.parse::<u64>().ok());
            let key = ((*scan).into(), (*variant).into(), (*frame).into());
            let jpeg = match rect.as_deref() {
                Some(&[x, y, w, h]) => previews.region(&key, Crop { x, y, w, h }, scale, before, rev),
                _ => None,
            };
            (jpeg, "no-store")
        }
        // GPU previews (§9.4): `halid_core::gpu`'s formats. The key and the
        // revision only name what the UI has; the engine has the latest. A
        // density at a `scale` is fit's sharp one, out of date at a key the
        // frame has moved on from; `ahead`, the next frame's.
        ["density", scan, variant, frame] => {
            kind = "application/octet-stream";
            let key = ((*scan).into(), (*variant).into(), (*frame).into());
            let density = match (query("scale").and_then(|v| v.parse::<f32>().ok()), query("key")) {
                (Some(scale), Some(digest)) => previews.sharp_density(&key, digest, scale, query("ahead") == Some("1")),
                _ => previews.density(&key),
            };
            (density, "no-store")
        }
        ["look", scan, variant, frame] => {
            kind = "application/octet-stream";
            (previews.look(&((*scan).into(), (*variant).into(), (*frame).into()), before), "no-store")
        }
        ["clip", scan, variant, frame] => {
            let end = if query("end") == Some("shadows") { ClipEnd::Shadows } else { ClipEnd::Highlights };
            kind = "image/png";
            (previews.clip_mask(&((*scan).into(), (*variant).into(), (*frame).into()), end), "no-store")
        }
        ["thumb", scan, frame, look] => (previews.thumb(scan, frame, look, WAIT), "max-age=31536000, immutable"),
        ["embedded", scan, frame] => (previews.embedded(&(*scan).into(), &(*frame).into(), WAIT), "no-store"),
        _ => (None, "no-store"),
    };
    let response = Response::builder().header("Cache-Control", cache).header("Access-Control-Allow-Origin", "*");
    match jpeg {
        Some(bytes) => response.status(StatusCode::OK).header("Content-Type", kind).body(bytes),
        None => response.status(StatusCode::NOT_FOUND).body(Vec::new()),
    }
    .expect("a valid response")
}
