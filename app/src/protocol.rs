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

use halid_engine::{BeforeShows, ClipEnd, Crop, FrameKey, Previews, Size, View};
use tauri::http::{Request, Response, StatusCode};

/// How long a request waits for a render, or an embedded preview being made.
const WAIT: Duration = Duration::from_secs(5);

/// A frame of a scan's variant, as a request names it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame<'a> {
    scan: &'a str,
    variant: &'a str,
    frame: &'a str,
}

impl Frame<'_> {
    fn key(&self) -> FrameKey {
        (self.scan.into(), self.variant.into(), self.frame.into())
    }
}

/// What a request asks for, as its path and query say.
#[derive(Debug, PartialEq)]
enum Route<'a> {
    Preview { frame: Frame<'a>, size: Size, rev: u64, before: Option<BeforeShows>, view: View },
    Region { frame: Frame<'a>, rect: Crop, scale: f32, before: Option<BeforeShows>, rev: Option<u64> },
    /// Stage 5 at detail size; with `sharp`, fit's sharp density at a key
    /// and a scale, and whether it's the next frame's (`ahead`).
    Density { frame: Frame<'a>, sharp: Option<(&'a str, f32, bool)> },
    Look { frame: Frame<'a>, before: Option<BeforeShows> },
    Clip { frame: Frame<'a>, end: ClipEnd },
    Thumb { scan: &'a str, frame: &'a str, look: &'a str },
    Embedded { scan: &'a str, frame: &'a str },
}

/// Read a request's path and query. `None` for anything else.
fn route<'a>(path: &'a str, query: Option<&'a str>) -> Option<Route<'a>> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let query = |name: &str| query.unwrap_or("").split('&').find_map(|kv| kv.strip_prefix(name)?.strip_prefix('='));
    // What a before shows (FR-VIEW-01).
    let before = match query("before") {
        Some("auto") => Some(BeforeShows::Auto),
        Some("uncorrected") => Some(BeforeShows::Uncorrected),
        _ => None,
    };
    let frame = |scan, variant, frame| Frame { scan, variant, frame };
    Some(match parts.as_slice() {
        ["preview", s, v, f] => Route::Preview {
            frame: frame(s, v, f),
            size: if query("size") == Some("detail") { Size::Detail } else { Size::Tile },
            rev: query("rev").and_then(|r| r.parse().ok()).unwrap_or(0),
            before,
            // §9.4's views: the frame uncropped, or the whole capture as the
            // negative or converted.
            view: match query("view") {
                Some("frame") => View::Frame,
                Some("negative") => View::CaptureNegative,
                Some("capture") => View::CaptureConverted,
                _ => View::Final,
            },
        },
        ["region", s, v, f] => {
            let rect: Vec<f32> = query("rect")?.split(',').map(|v| v.parse().ok()).collect::<Option<_>>()?;
            let &[x, y, w, h] = rect.as_slice() else { return None };
            Route::Region {
                frame: frame(s, v, f),
                rect: Crop { x, y, w, h },
                scale: query("scale").and_then(|v| v.parse().ok()).unwrap_or(1.0),
                before,
                rev: query("rev").and_then(|v| v.parse().ok()),
            }
        }
        // GPU previews (§9.4): `halid_core::gpu`'s formats. The key and the
        // revision only name what the UI has; the engine has the latest. A
        // density at a `scale` is fit's sharp one, out of date at a key the
        // frame has moved on from; `ahead`, the next frame's.
        ["density", s, v, f] => Route::Density {
            frame: frame(s, v, f),
            sharp: match (query("key"), query("scale").and_then(|v| v.parse().ok())) {
                (Some(key), Some(scale)) => Some((key, scale, query("ahead") == Some("1"))),
                _ => None,
            },
        },
        ["look", s, v, f] => Route::Look { frame: frame(s, v, f), before },
        ["clip", s, v, f] => Route::Clip { frame: frame(s, v, f), end: if query("end") == Some("shadows") { ClipEnd::Shadows } else { ClipEnd::Highlights } },
        ["thumb", scan, frame, look] => Route::Thumb { scan, frame, look },
        ["embedded", scan, frame] => Route::Embedded { scan, frame },
        _ => return None,
    })
}

pub fn serve(previews: &Previews, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = request.uri();
    let (bytes, kind, cache) = match route(uri.path(), uri.query()) {
        Some(Route::Preview { frame, size, rev, before, view }) => {
            (previews.frame(&frame.key(), size, rev, before, view, WAIT).map(|j| j.as_ref().clone()), "image/jpeg", "no-store")
        }
        Some(Route::Region { frame, rect, scale, before, rev }) => (previews.region(&frame.key(), rect, scale, before, rev), "image/jpeg", "no-store"),
        Some(Route::Density { frame, sharp }) => {
            let density = match sharp {
                Some((digest, scale, ahead)) => previews.sharp_density(&frame.key(), digest, scale, ahead),
                None => previews.density(&frame.key()),
            };
            (density, "application/octet-stream", "no-store")
        }
        Some(Route::Look { frame, before }) => (previews.look(&frame.key(), before), "application/octet-stream", "no-store"),
        Some(Route::Clip { frame, end }) => (previews.clip_mask(&frame.key(), end), "image/png", "no-store"),
        Some(Route::Thumb { scan, frame, look }) => (previews.thumb(scan, frame, look, WAIT), "image/jpeg", "max-age=31536000, immutable"),
        Some(Route::Embedded { scan, frame }) => (previews.embedded(&scan.into(), &frame.into(), WAIT), "image/jpeg", "no-store"),
        None => (None, "image/jpeg", "no-store"),
    };
    let response = Response::builder().header("Cache-Control", cache).header("Access-Control-Allow-Origin", "*");
    match bytes {
        Some(bytes) => response.status(StatusCode::OK).header("Content-Type", kind).body(bytes),
        None => response.status(StatusCode::NOT_FOUND).body(Vec::new()),
    }
    .expect("a valid response")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Frame<'static> = Frame { scan: "s-0123456789ab", variant: "default", frame: "f012" };

    #[test]
    fn every_route_reads_as_the_ui_writes_it() {
        assert_eq!(
            route("/preview/s-0123456789ab/default/f012", Some("size=detail&rev=7&before=uncorrected&view=negative")),
            Some(Route::Preview { frame: FRAME, size: Size::Detail, rev: 7, before: Some(BeforeShows::Uncorrected), view: View::CaptureNegative })
        );
        assert_eq!(
            route("/preview/s-0123456789ab/default/f012", Some("rev=3")),
            Some(Route::Preview { frame: FRAME, size: Size::Tile, rev: 3, before: None, view: View::Final }),
            "a tile of the final view by default"
        );
        assert_eq!(
            route("/region/s-0123456789ab/default/f012", Some("rev=2&rect=0.25,0.5,0.25,0.125&scale=0.5&before=auto")),
            Some(Route::Region { frame: FRAME, rect: Crop { x: 0.25, y: 0.5, w: 0.25, h: 0.125 }, scale: 0.5, before: Some(BeforeShows::Auto), rev: Some(2) })
        );
        assert_eq!(route("/density/s-0123456789ab/default/f012", Some("key=ab12")), Some(Route::Density { frame: FRAME, sharp: None }));
        assert_eq!(
            route("/density/s-0123456789ab/default/f012", Some("key=ab12&scale=0.25&ahead=1")),
            Some(Route::Density { frame: FRAME, sharp: Some(("ab12", 0.25, true)) })
        );
        assert_eq!(route("/look/s-0123456789ab/default/f012", Some("rev=9&before=auto")), Some(Route::Look { frame: FRAME, before: Some(BeforeShows::Auto) }));
        assert_eq!(route("/clip/s-0123456789ab/default/f012", Some("rev=1&end=shadows")), Some(Route::Clip { frame: FRAME, end: ClipEnd::Shadows }));
        assert_eq!(route("/thumb/s-0123456789ab/f012/0f1e2d", None), Some(Route::Thumb { scan: "s-0123456789ab", frame: "f012", look: "0f1e2d" }));
        assert_eq!(route("/embedded/s-0123456789ab/f012", None), Some(Route::Embedded { scan: "s-0123456789ab", frame: "f012" }));
    }

    #[test]
    fn anything_else_is_not_found() {
        assert_eq!(route("/preview/s-1/default", Some("rev=1")), None, "a part missing");
        assert_eq!(route("/nothing/here", None), None);
        assert_eq!(route("/region/s-1/default/f001", Some("rect=0.1,0.2,0.3")), None, "a rect needs four numbers");
        assert_eq!(route("/region/s-1/default/f001", Some("rect=a,b,c,d")), None);
        assert_eq!(route("/region/s-1/default/f001", None), None);
    }
}
