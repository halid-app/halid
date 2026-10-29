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

use std::borrow::Cow;
use std::sync::mpsc;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use halid_engine::{BeforeShows, ClipEnd, Crop, FrameKey, Previews, Size, View};
use tauri::http::{Request, Response, StatusCode};

/// How long a request waits for a render, or an embedded preview being made.
const WAIT: Duration = Duration::from_secs(5);

/// A frame of a scan's variant, as a request names it.
#[derive(Clone, Debug, PartialEq)]
struct Frame<'a> {
    scan: Cow<'a, str>,
    variant: Cow<'a, str>,
    frame: Cow<'a, str>,
}

impl Frame<'_> {
    fn key(&self) -> FrameKey {
        (self.scan.as_ref().into(), self.variant.as_ref().into(), self.frame.as_ref().into())
    }
}

/// What a request asks for, as its path and query say.
#[derive(Debug, PartialEq)]
enum Route<'a> {
    Preview { frame: Frame<'a>, size: Size, rev: u64, before: Option<BeforeShows>, view: View },
    Region { frame: Frame<'a>, rect: Crop, scale: f32, before: Option<BeforeShows>, rev: Option<u64> },
    /// Stage 5 at detail size; with `sharp`, fit's sharp density at a key
    /// and a scale, and whether it's the next frame's (`ahead`).
    Density { frame: Frame<'a>, sharp: Option<(Cow<'a, str>, f32, bool)> },
    Look { frame: Frame<'a>, before: Option<BeforeShows> },
    Clip { frame: Frame<'a>, end: ClipEnd },
    Thumb { scan: Cow<'a, str>, frame: Cow<'a, str>, look: Cow<'a, str> },
    Embedded { scan: Cow<'a, str>, frame: Cow<'a, str> },
}

impl Route<'_> {
    /// Whether answering it waits: for something being made (a tile's
    /// render, a thumbnail, an embedded preview), or, a region and fit's
    /// sharp density, for the views to be answered and the renders done
    /// first (§9.4). The rest are worked out now.
    fn waits(&self) -> bool {
        match self {
            Route::Preview { size, before, view, .. } => *size == Size::Tile && before.is_none() && *view == View::Final,
            Route::Density { sharp, .. } => sharp.is_some(),
            Route::Region { .. } | Route::Thumb { .. } | Route::Embedded { .. } => true,
            Route::Look { .. } | Route::Clip { .. } => false,
        }
    }
}

/// A path's part or a query's value, percent-decoded as the UI encodes it
/// (`encodeURIComponent`): `None` when it isn't valid.
fn decode(s: &str) -> Option<Cow<'_, str>> {
    if !s.contains('%') {
        return Some(Cow::Borrowed(s));
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = bytes.get(i + 1..i + 3).filter(|h| h.iter().all(u8::is_ascii_hexdigit))?;
            out.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok().map(Cow::Owned)
}

/// Read a request's path and query. `None` for anything else.
fn route<'a>(path: &'a str, query: Option<&'a str>) -> Option<Route<'a>> {
    let parts: Vec<Cow<str>> = path.trim_start_matches('/').split('/').map(decode).collect::<Option<_>>()?;
    let names: Vec<&str> = parts.iter().map(|p| p.as_ref()).collect();
    let part = |i: usize| parts[i].clone();
    let query = |name: &str| -> Option<Cow<'a, str>> { query.unwrap_or("").split('&').find_map(|kv| decode(kv.strip_prefix(name)?.strip_prefix('=')?)) };
    // What a before shows (FR-VIEW-01).
    let before = match query("before").as_deref() {
        Some("auto") => Some(BeforeShows::Auto),
        Some("uncorrected") => Some(BeforeShows::Uncorrected),
        _ => None,
    };
    let frame = || Frame { scan: part(1), variant: part(2), frame: part(3) };
    Some(match names.as_slice() {
        ["preview", _, _, _] => Route::Preview {
            frame: frame(),
            size: if query("size").as_deref() == Some("detail") { Size::Detail } else { Size::Tile },
            rev: query("rev").and_then(|r| r.parse().ok()).unwrap_or(0),
            before,
            // §9.4's views: the frame uncropped, or the whole capture as the
            // negative or converted.
            view: match query("view").as_deref() {
                Some("frame") => View::Frame,
                Some("negative") => View::CaptureNegative,
                Some("capture") => View::CaptureConverted,
                _ => View::Final,
            },
        },
        ["region", _, _, _] => {
            let rect: Vec<f32> = query("rect")?.split(',').map(|v| v.parse().ok()).collect::<Option<_>>()?;
            let &[x, y, w, h] = rect.as_slice() else { return None };
            Route::Region {
                frame: frame(),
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
        ["density", _, _, _] => Route::Density {
            frame: frame(),
            sharp: match (query("key"), query("scale").and_then(|v| v.parse().ok())) {
                (Some(key), Some(scale)) => Some((key, scale, query("ahead").as_deref() == Some("1"))),
                _ => None,
            },
        },
        ["look", _, _, _] => Route::Look { frame: frame(), before },
        ["clip", _, _, _] => Route::Clip { frame: frame(), end: if query("end").as_deref() == Some("shadows") { ClipEnd::Shadows } else { ClipEnd::Highlights } },
        ["thumb", _, _, _] => Route::Thumb { scan: part(1), frame: part(2), look: part(3) },
        ["embedded", _, _] => Route::Embedded { scan: part(1), frame: part(2) },
        _ => return None,
    })
}

/// A few threads that answer requests, each one queued until one is free.
struct Pool(Mutex<mpsc::Sender<Box<dyn FnOnce() + Send>>>);

impl Pool {
    fn new(name: &str, threads: usize) -> Self {
        let (tx, rx) = mpsc::channel::<Box<dyn FnOnce() + Send>>();
        let rx = Arc::new(Mutex::new(rx));
        for i in 0..threads {
            let rx = rx.clone();
            std::thread::Builder::new()
                .name(format!("{name}-{i}"))
                .spawn(move || loop {
                    // The queue's lock goes before the job runs: held by a
                    // `while let`, it would run the pool's jobs one at a time.
                    let job = rx.lock().expect("not poisoned").recv();
                    let Ok(job) = job else { return };
                    job();
                })
                .expect("can spawn a protocol thread");
        }
        Self(Mutex::new(tx))
    }

    fn run(&self, job: impl FnOnce() + Send + 'static) {
        let _ = self.0.lock().expect("not poisoned").send(Box::new(job));
    }
}

/// The requests that wait: mostly asleep, so many; a grid's worth of tiles
/// at once.
static WAITS: LazyLock<Pool> = LazyLock::new(|| Pool::new("fc-wait", 32));
/// The ones worked out now (a detail, the GPU's density and look, a mask),
/// which take the cores: a few, never held up by a wait.
static WORK: LazyLock<Pool> = LazyLock::new(|| Pool::new("fc-work", 6));

/// Answer a request on the pool for its kind, off the protocol's thread
/// (§9.4): the waits on one, the work on the other.
pub fn answer(previews: Arc<Previews>, request: Request<Vec<u8>>, respond: impl FnOnce(Response<Vec<u8>>) + Send + 'static) {
    let waits = route(request.uri().path(), request.uri().query()).is_some_and(|r| r.waits());
    let pool = if waits { &*WAITS } else { &*WORK };
    pool.run(move || respond(serve(&previews, &request)));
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
                Some((digest, scale, ahead)) => previews.sharp_density(&frame.key(), &digest, scale, ahead),
                None => previews.density(&frame.key()),
            };
            (density, "application/octet-stream", "no-store")
        }
        Some(Route::Look { frame, before }) => (previews.look(&frame.key(), before), "application/octet-stream", "no-store"),
        Some(Route::Clip { frame, end }) => (previews.clip_mask(&frame.key(), end), "image/png", "no-store"),
        Some(Route::Thumb { scan, frame, look }) => (previews.thumb(&scan, &frame, &look, WAIT), "image/jpeg", "max-age=31536000, immutable"),
        Some(Route::Embedded { scan, frame }) => (previews.embedded(&scan.as_ref().into(), &frame.as_ref().into(), WAIT), "image/jpeg", "no-store"),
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

    const FRAME: Frame<'static> = Frame { scan: Cow::Borrowed("s-0123456789ab"), variant: Cow::Borrowed("default"), frame: Cow::Borrowed("f012") };

    #[test]
    fn a_pool_runs_its_jobs_side_by_side() {
        let pool = Pool::new("fc-test", 2);
        let (started, starts) = mpsc::channel();
        let (go, gone) = mpsc::channel::<()>();
        let gone = Arc::new(Mutex::new(gone));
        for _ in 0..2 {
            let (started, gone) = (started.clone(), gone.clone());
            pool.run(move || {
                started.send(()).unwrap();
                // The first job waits here: the second must start meanwhile.
                let _ = gone.lock().unwrap().recv_timeout(Duration::from_secs(5));
            });
        }
        for _ in 0..2 {
            starts.recv_timeout(Duration::from_secs(2)).expect("both jobs start at once");
        }
        drop(go);
    }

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
            Some(Route::Density { frame: FRAME, sharp: Some(("ab12".into(), 0.25, true)) })
        );
        assert_eq!(route("/look/s-0123456789ab/default/f012", Some("rev=9&before=auto")), Some(Route::Look { frame: FRAME, before: Some(BeforeShows::Auto) }));
        assert_eq!(route("/clip/s-0123456789ab/default/f012", Some("rev=1&end=shadows")), Some(Route::Clip { frame: FRAME, end: ClipEnd::Shadows }));
        assert_eq!(route("/thumb/s-0123456789ab/f012/0f1e2d", None), Some(Route::Thumb { scan: "s-0123456789ab".into(), frame: "f012".into(), look: "0f1e2d".into() }));
        assert_eq!(route("/embedded/s-0123456789ab/f012", None), Some(Route::Embedded { scan: "s-0123456789ab".into(), frame: "f012".into() }));
    }

    #[test]
    fn parts_and_values_are_percent_decoded() {
        let frame = Frame { scan: "s-1 2".into(), variant: "warm/copy".into(), frame: "f012".into() };
        assert_eq!(route("/look/s-1%202/warm%2Fcopy/f012", Some("before=auto")), Some(Route::Look { frame, before: Some(BeforeShows::Auto) }));
        assert_eq!(
            route("/density/s-1/default/f001", Some("key=a%26b&scale=0.5")),
            Some(Route::Density { frame: Frame { scan: "s-1".into(), variant: "default".into(), frame: "f001".into() }, sharp: Some(("a&b".into(), 0.5, false)) }),
            "a value's & doesn't end it"
        );
        assert_eq!(decode("%E2%86%92"), Some("→".into()));
        assert_eq!(decode("100%"), None, "a % with nothing after it");
        assert_eq!(decode("%+1"), None);
        assert_eq!(decode("%FF"), None, "not UTF-8");
    }

    #[test]
    fn what_waits_is_kept_from_what_works() {
        let waits = |path: &str, query: &str| route(path, Some(query)).unwrap().waits();
        assert!(waits("/preview/s-1/default/f001", "rev=1"), "a tile waits for its render");
        assert!(waits("/thumb/s-1/f001/ab", ""));
        assert!(waits("/embedded/s-1/f001", ""));
        assert!(waits("/region/s-1/default/f001", "rect=0,0,1,1&scale=1"), "a region waits for the views first");
        assert!(waits("/density/s-1/default/f001", "key=k&scale=0.5"), "and so does fit's sharp density");
        assert!(!waits("/preview/s-1/default/f001", "size=detail&rev=1"), "a detail is rendered now");
        assert!(!waits("/preview/s-1/default/f001", "rev=1&before=auto"));
        assert!(!waits("/density/s-1/default/f001", "key=k"), "the detail density, at once");
        assert!(!waits("/look/s-1/default/f001", "rev=1"));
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
