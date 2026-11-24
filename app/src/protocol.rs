//! `fc://` (SPEC §9.4): the frames' previews, from the engine. Windows serves
//! the same paths as `http://fc.localhost/…`.
//!
//! ```text
//! /preview/{scan}/{variant}/{frame}?size=tile|detail|WxH&rev=n[&before=auto|uncorrected][&view=frame|negative|capture]
//! /ahead/{scan}/{variant}/{frame}?rev=n&size=WxH     the next frame at a view's own size, before it's shown
//! /region/{scan}/{variant}/{frame}?rev=n&rect=x,y,w,h&size=WxH[&before=…][&view=negative|capture]  from full resolution, zoomed
//! /clip/{scan}/{variant}/{frame}?rev=n&end=shadows|highlights               a PNG mask
//! /density/{scan}/{variant}/{frame}?key=k[&size=WxH[&ahead=1]]   stage 5 at detail size, or fit's sharp one, for GPU previews
//! /look/{scan}/{variant}/{frame}?rev=n[&before=…]   its look, for GPU previews
//! /thumb/{scan}/{frame}/{look}        named by its look, so it never changes
//! /embedded/{scan}/{frame}            the RAW's own preview, before conversion
//! /listed/{folder}/{file}             its thumbnail, in the folder listed for import
//! /flat/{path}                        a flat-field file's picture, as its check made it
//! ```

use std::borrow::Cow;
use std::sync::mpsc;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use halid_engine::{
    Ask, BeforeShows, ClipEnd, Crop, FrameKey, PixelSize, PreviewSize, Previews, Proxy, View,
};
use tauri::http::{Request, Response, StatusCode};

/// How long a request waits for a render, or an embedded preview being made.
const WAIT: Duration = Duration::from_secs(5);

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
            let hex = bytes
                .get(i + 1..i + 3)
                .filter(|h| h.iter().all(u8::is_ascii_hexdigit))?;
            out.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok().map(Cow::Owned)
}

/// What a request's path and query ask for. `None` for anything else.
fn route(path: &str, query: Option<&str>) -> Option<Ask> {
    let parts: Vec<Cow<str>> = path
        .trim_start_matches('/')
        .split('/')
        .map(decode)
        .collect::<Option<_>>()?;
    let names: Vec<&str> = parts.iter().map(|p| p.as_ref()).collect();
    let part = |i: usize| names[i];
    let query = |name: &str| {
        query
            .unwrap_or("")
            .split('&')
            .find_map(|kv| decode(kv.strip_prefix(name)?.strip_prefix('=')?))
    };
    // What a before shows (FR-VIEW-01).
    let before = match query("before").as_deref() {
        Some("auto") => Some(BeforeShows::Auto),
        Some("uncorrected") => Some(BeforeShows::Uncorrected),
        _ => None,
    };
    let key = || -> FrameKey { (part(1).into(), part(2).into(), part(3).into()) };
    // §9.4's views: the frame uncropped, or the whole capture as the
    // negative or converted.
    let view = || match query("view").as_deref() {
        Some("frame") => View::Frame,
        Some("negative") => View::CaptureNegative,
        Some("capture") => View::CaptureConverted,
        _ => View::Final,
    };
    // A size in pixels, as a view shows it: `WxH`.
    let pixels = || -> Option<PixelSize> {
        let size = query("size")?;
        let (w, h) = size.split_once('x')?;
        Some(PixelSize::new(w.parse().ok()?, h.parse().ok()?))
            .filter(|px| px.across > 0 && px.down > 0)
    };
    Some(match names.as_slice() {
        ["preview", _, _, _] => Ask::Preview {
            key: key(),
            size: match query("size").as_deref() {
                Some("detail") => PreviewSize::Proxy(Proxy::Detail),
                Some(px) if px.contains('x') => PreviewSize::Pixels(pixels()?),
                _ => PreviewSize::Proxy(Proxy::Tile),
            },
            rev: query("rev").and_then(|r| r.parse().ok()).unwrap_or(0),
            before,
            view: view(),
        },
        // The next frame at a view's own size, made before it's shown.
        ["ahead", _, _, _] => Ask::Ahead {
            key: key(),
            px: pixels()?,
            rev: query("rev").and_then(|r| r.parse().ok()).unwrap_or(0),
        },
        ["region", _, _, _] => {
            let rect: Vec<f32> = query("rect")?
                .split(',')
                .map(|v| v.parse().ok())
                .collect::<Option<_>>()?;
            let &[x, y, w, h] = rect.as_slice() else {
                return None;
            };
            Ask::Region {
                key: key(),
                rect: Crop { x, y, w, h },
                px: pixels()?,
                before,
                view: view(),
                rev: query("rev").and_then(|v| v.parse().ok()),
            }
        }
        // GPU previews (§9.4): `halid_core::gpu`'s formats. The key and the
        // revision only name what the UI has; the engine has the latest. A
        // density at a `size` is fit's sharp one, out of date at a key the
        // frame has moved on from; `ahead`, the next frame's.
        ["density", _, _, _] => Ask::Density {
            key: key(),
            sharp: match (query("key"), pixels()) {
                (Some(digest), Some(px)) => Some((
                    digest.into_owned(),
                    px,
                    query("ahead").as_deref() == Some("1"),
                )),
                _ => None,
            },
        },
        ["look", _, _, _] => Ask::Look { key: key(), before },
        ["clip", _, _, _] => Ask::Clip {
            key: key(),
            end: if query("end").as_deref() == Some("shadows") {
                ClipEnd::Shadows
            } else {
                ClipEnd::Highlights
            },
        },
        ["thumb", _, _, _] => Ask::Thumb {
            scan: part(1).into(),
            frame: part(2).into(),
            look: part(3).into(),
        },
        ["embedded", _, _] => Ask::Embedded {
            scan: part(1).into(),
            frame: part(2).into(),
        },
        // The folder is a path, encoded as one part.
        ["listed", _, _] => Ask::Listed {
            folder: part(1).into(),
            file: part(2).into(),
        },
        ["flat", _] => Ask::Flat {
            path: part(1).into(),
        },
        _ => return None,
    })
}

/// A few threads that answer requests, each one queued until one is free.
struct Pool(mpsc::Sender<Box<dyn FnOnce() + Send>>);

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
        Self(tx)
    }

    fn run(&self, job: impl FnOnce() + Send + 'static) {
        let _ = self.0.send(Box::new(job));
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
pub fn answer(
    previews: Arc<Previews>,
    request: Request<Vec<u8>>,
    respond: impl FnOnce(Response<Vec<u8>>) + Send + 'static,
) {
    let ask = route(request.uri().path(), request.uri().query());
    let pool = if ask.as_ref().is_some_and(Ask::waits) {
        &*WAITS
    } else {
        &*WORK
    };
    pool.run(move || respond(serve(&previews, ask)));
}

/// What a request asked for, with its headers, or Not Found.
fn serve(previews: &Previews, ask: Option<Ask>) -> Response<Vec<u8>> {
    let (kind, cache) = match &ask {
        Some(Ask::Density { .. } | Ask::Look { .. }) => ("application/octet-stream", "no-store"),
        Some(Ask::Preview { .. } | Ask::Ahead { .. } | Ask::Region { .. } | Ask::Clip { .. }) => {
            ("image/png", "no-store")
        }
        // Named by its look, a thumbnail never changes.
        Some(Ask::Thumb { .. }) => ("image/jpeg", "max-age=31536000, immutable"),
        Some(Ask::Embedded { .. } | Ask::Listed { .. } | Ask::Flat { .. }) | None => {
            ("image/jpeg", "no-store")
        }
    };
    let bytes = ask.and_then(|ask| previews.answer(ask, WAIT));
    let response = Response::builder()
        .header("Cache-Control", cache)
        .header("Access-Control-Allow-Origin", "*");
    match bytes {
        Some(bytes) => response
            .status(StatusCode::OK)
            .header("Content-Type", kind)
            .body(bytes),
        None => response.status(StatusCode::NOT_FOUND).body(Vec::new()),
    }
    .expect("a valid response")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> FrameKey {
        ("s-0123456789ab".into(), "default".into(), "f012".into())
    }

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
            starts
                .recv_timeout(Duration::from_secs(2))
                .expect("both jobs start at once");
        }
        drop(go);
    }

    #[test]
    fn every_route_reads_as_the_ui_writes_it() {
        assert_eq!(
            route(
                "/preview/s-0123456789ab/default/f012",
                Some("size=detail&rev=7&before=uncorrected&view=negative")
            ),
            Some(Ask::Preview {
                key: key(),
                size: PreviewSize::Proxy(Proxy::Detail),
                rev: 7,
                before: Some(BeforeShows::Uncorrected),
                view: View::CaptureNegative
            })
        );
        assert_eq!(
            route("/preview/s-0123456789ab/default/f012", Some("rev=3")),
            Some(Ask::Preview {
                key: key(),
                size: PreviewSize::Proxy(Proxy::Tile),
                rev: 3,
                before: None,
                view: View::Final
            }),
            "a tile of the final view by default"
        );
        assert_eq!(
            route(
                "/preview/s-0123456789ab/default/f012",
                Some("size=1808x1206&rev=4&view=frame")
            ),
            Some(Ask::Preview {
                key: key(),
                size: PreviewSize::Pixels(PixelSize::new(1808, 1206)),
                rev: 4,
                before: None,
                view: View::Frame
            }),
            "a view's own pixels"
        );
        assert_eq!(
            route(
                "/ahead/s-0123456789ab/default/f012",
                Some("rev=5&size=2100x1400")
            ),
            Some(Ask::Ahead {
                key: key(),
                px: PixelSize::new(2100, 1400),
                rev: 5
            })
        );
        assert_eq!(
            route(
                "/region/s-0123456789ab/default/f012",
                Some("rev=2&rect=0.25,0.5,0.25,0.125&size=512x381&before=auto")
            ),
            Some(Ask::Region {
                key: key(),
                rect: Crop {
                    x: 0.25,
                    y: 0.5,
                    w: 0.25,
                    h: 0.125
                },
                px: PixelSize::new(512, 381),
                before: Some(BeforeShows::Auto),
                view: View::Final,
                rev: Some(2)
            })
        );
        assert_eq!(
            route(
                "/region/s-0123456789ab/default/f012",
                Some("rev=2&rect=0.5,0.25,0.125,0.25&size=240x240&view=negative")
            ),
            Some(Ask::Region {
                key: key(),
                rect: Crop {
                    x: 0.5,
                    y: 0.25,
                    w: 0.125,
                    h: 0.25
                },
                px: PixelSize::new(240, 240),
                before: None,
                view: View::CaptureNegative,
                rev: Some(2)
            }),
            "of the capture, under the corners' loupe"
        );
        assert_eq!(
            route("/density/s-0123456789ab/default/f012", Some("key=ab12")),
            Some(Ask::Density {
                key: key(),
                sharp: None
            })
        );
        assert_eq!(
            route(
                "/density/s-0123456789ab/default/f012",
                Some("key=ab12&size=2108x1406&ahead=1")
            ),
            Some(Ask::Density {
                key: key(),
                sharp: Some(("ab12".into(), PixelSize::new(2108, 1406), true))
            })
        );
        assert_eq!(
            route(
                "/look/s-0123456789ab/default/f012",
                Some("rev=9&before=auto")
            ),
            Some(Ask::Look {
                key: key(),
                before: Some(BeforeShows::Auto)
            })
        );
        assert_eq!(
            route(
                "/clip/s-0123456789ab/default/f012",
                Some("rev=1&end=shadows")
            ),
            Some(Ask::Clip {
                key: key(),
                end: ClipEnd::Shadows
            })
        );
        assert_eq!(
            route("/thumb/s-0123456789ab/f012/0f1e2d", None),
            Some(Ask::Thumb {
                scan: "s-0123456789ab".into(),
                frame: "f012".into(),
                look: "0f1e2d".into()
            })
        );
        assert_eq!(
            route("/embedded/s-0123456789ab/f012", None),
            Some(Ask::Embedded {
                scan: "s-0123456789ab".into(),
                frame: "f012".into()
            })
        );
        assert_eq!(
            route("/listed/%2FVolumes%2FSCANS%2Froll%2012/DSC_0001.NEF", None),
            Some(Ask::Listed {
                folder: "/Volumes/SCANS/roll 12".into(),
                file: "DSC_0001.NEF".into()
            })
        );
        assert_eq!(
            route("/listed/D%3A%5CScans%5Croll%2012/_1122907.RW2", None),
            Some(Ask::Listed {
                folder: r"D:\Scans\roll 12".into(),
                file: "_1122907.RW2".into()
            }),
            "a Windows path"
        );
        assert_eq!(
            route("/flat/%2FVolumes%2FSCANS%2Fflats%2FDSC_0100.NEF", None),
            Some(Ask::Flat {
                path: "/Volumes/SCANS/flats/DSC_0100.NEF".into()
            })
        );
        assert_eq!(
            route("/flat/D%3A%5CScans%5Croll%2012%5C_1122241.RW2", None),
            Some(Ask::Flat {
                path: r"D:\Scans\roll 12\_1122241.RW2".into()
            }),
            "a Windows path"
        );
    }

    #[test]
    fn parts_and_values_are_percent_decoded() {
        let key = ("s-1 2".into(), "warm/copy".into(), "f012".into());
        assert_eq!(
            route("/look/s-1%202/warm%2Fcopy/f012", Some("before=auto")),
            Some(Ask::Look {
                key,
                before: Some(BeforeShows::Auto)
            })
        );
        assert_eq!(
            route("/density/s-1/default/f001", Some("key=a%26b&size=96x64")),
            Some(Ask::Density {
                key: ("s-1".into(), "default".into(), "f001".into()),
                sharp: Some(("a&b".into(), PixelSize::new(96, 64), false))
            }),
            "a value's & doesn't end it"
        );
        assert_eq!(decode("%E2%86%92"), Some("→".into()));
        assert_eq!(decode("100%"), None, "a % with nothing after it");
        assert_eq!(decode("%+1"), None);
        assert_eq!(decode("%FF"), None, "not UTF-8");
    }

    #[test]
    fn anything_else_is_not_found() {
        assert_eq!(
            route("/preview/s-1/default", Some("rev=1")),
            None,
            "a part missing"
        );
        assert_eq!(route("/nothing/here", None), None);
        assert_eq!(
            route("/region/s-1/default/f001", Some("rect=0.1,0.2,0.3")),
            None,
            "a rect needs four numbers"
        );
        assert_eq!(
            route("/region/s-1/default/f001", Some("rect=a,b,c,d")),
            None
        );
        assert_eq!(route("/region/s-1/default/f001", None), None);
        assert_eq!(
            route("/region/s-1/default/f001", Some("rect=0,0,1,1")),
            None,
            "a region needs its pixels"
        );
        assert_eq!(
            route("/preview/s-1/default/f001", Some("size=0x10&rev=1")),
            None,
            "a size of no pixels"
        );
        assert_eq!(
            route("/preview/s-1/default/f001", Some("size=12xabc&rev=1")),
            None
        );
        assert_eq!(
            route("/ahead/s-1/default/f001", Some("rev=1&size=detail")),
            None,
            "the next frame ahead is at a view's own pixels"
        );
    }
}
