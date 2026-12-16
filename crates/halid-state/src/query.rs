//! The library query (FR-LIB-09, -10): what each filter matches; how it's labelled is the UI's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use halid_core::model::{Date, FilmSize, Process, RollEntry, RollId, ScanId};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::names;

#[cfg(feature = "ts")]
use ts_rs::TS;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase", default)]
pub struct LibraryQuery {
    /// Every word must appear in the name, stock, camera, lens or notes, case and accents aside.
    pub search: String,
    pub filters: Filters,
    pub sort: Sort,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase", default)]
pub struct Filters {
    pub process: Option<Process>,
    pub format: Option<FilmSize>,
    pub status: Option<Status>,
    /// A stock ID.
    pub stock: Option<String>,
    /// As the library's rolls name it, whatever the case, accents or spaces at the ends.
    pub camera: Option<String>,
    /// The year of the first shot date.
    pub year: Option<u16>,
}

/// Three questions, not one: an offline roll is also in progress or done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// Its pick has frames that are neither accepted nor skipped.
    InProgress,
    Done,
    /// One of its scans is offline.
    Offline,
}

/// Ties go by shot date, newest first, then by the order within the day, latest first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    /// Newest first.
    #[default]
    Shot,
    /// Latest scan first.
    Scan,
    Stock,
    Name,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct LibraryView {
    pub query: LibraryQuery,
    pub rolls: Vec<RollId>,
    /// The months the rolls fall under (FR-LIB-14); none for the sorts not by a date.
    pub months: Option<Vec<LibraryMonth>>,
    /// Rolls whose name says their stock already: their rows leave it out (FR-LIB-01).
    pub stock_named: Vec<RollId>,
    /// Rolls shot the same day as one from another camera: their rows name the camera (FR-LIB-01).
    pub camera_shown: Vec<RollId>,
    /// Rolls shot the same day as another, with their place among that day's rolls of the whole library (FR-LIB-08).
    pub day_place: BTreeMap<RollId, DayPlace>,
    /// Of the whole library, as a page may show a roll filtered out (FR-LIB-11).
    pub offline: Vec<RollId>,
    /// Rolls in progress, of the whole library: the header counts them, whatever the filters (FR-LIB-10).
    pub in_progress: u32,
    /// Offline rolls said once, by the place they went with: a drive not connected, or a folder gone with more than one roll (FR-LIB-11).
    pub gone: Vec<GonePlace>,
    pub values: FilterValues,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct GonePlace {
    /// The topmost folder of their scans' paths that's gone.
    pub path: PathBuf,
    /// The drive's name ("ARCHIVE-02", "E:") when it's a drive's own folder.
    pub drive: Option<String>,
    /// In the library's order.
    pub rolls: Vec<RollId>,
}

/// "2 of 2" (FR-LIB-08).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
pub struct DayPlace {
    pub place: u32,
    pub of: u32,
}

/// The next `rolls` of the view fall in this month (FR-LIB-14).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct LibraryMonth {
    /// None for the rolls without the date, which come last.
    pub month: Option<YearMonth>,
    pub rolls: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
pub struct YearMonth {
    pub year: u16,
    /// 1 to 12.
    pub month: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FilterValues {
    pub stocks: Vec<StockValue>,
    pub cameras: Vec<String>,
    /// Newest first.
    pub years: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct StockValue {
    pub id: String,
    pub name: String,
}

/// Its scans offline, each with the topmost folder of its path that's gone, when its folder isn't there (FR-LIB-11).
pub type Offline = BTreeMap<ScanId, Option<PathBuf>>;

/// One of its scans' folders isn't found (FR-LIB-11).
fn is_offline(roll: &RollEntry, offline: &Offline) -> bool {
    roll.scans.iter().any(|s| offline.contains_key(&s.id))
}

/// Where systems mount drives, and how many folders down (a user's): macOS, then Linux's.
const MOUNTS: [(&str, usize); 5] = [
    ("/Volumes", 0),
    ("/media", 0),
    ("/media", 1),
    ("/run/media", 1),
    ("/mnt", 0),
];

/// A gone folder that is a drive's own: where drives mount, or a root (Windows' `E:\`).
fn drive(gone: &Path) -> Option<String> {
    let Some(parent) = gone.parent() else {
        let root = gone.to_string_lossy();
        return Some(root.trim_end_matches(['\\', '/']).to_owned()).filter(|r| !r.is_empty());
    };
    MOUNTS
        .iter()
        .any(|&(mount, down)| parent.ancestors().nth(down) == Some(Path::new(mount)))
        .then(|| gone.file_name())
        .flatten()
        .map(|name| name.to_string_lossy().into_owned())
}

fn gone_places(rolls: &[RollEntry], offline: &Offline) -> Vec<GonePlace> {
    let mut places: BTreeMap<&Path, Vec<RollId>> = BTreeMap::new();
    for roll in rolls {
        let gone: BTreeSet<&Path> = roll
            .scans
            .iter()
            .filter_map(|s| offline.get(&s.id)?.as_deref())
            .collect();
        for path in gone {
            places.entry(path).or_default().push(roll.meta.id.clone());
        }
    }
    places
        .into_iter()
        .filter_map(|(path, rolls)| {
            let drive = drive(path);
            (drive.is_some() || rolls.len() > 1).then(|| GonePlace {
                path: path.to_owned(),
                drive,
                rolls,
            })
        })
        .collect()
}

/// Shot the same day as another of `rolls` from a different camera, whatever its case or accents.
fn camera_shown(rolls: &[&RollEntry]) -> Vec<RollId> {
    let mut cameras: BTreeMap<Date, BTreeSet<String>> = BTreeMap::new();
    for r in rolls {
        if let Some(day) = r.meta.shot.start {
            cameras
                .entry(day)
                .or_default()
                .insert(fold(r.meta.camera.trim()));
        }
    }
    rolls
        .iter()
        .filter(|r| r.meta.shot.start.is_some_and(|day| cameras[&day].len() > 1))
        .map(|r| r.meta.id.clone())
        .collect()
}

/// By their order within the day, ties in the library's order.
fn day_place(rolls: &[RollEntry]) -> BTreeMap<RollId, DayPlace> {
    let mut days: BTreeMap<Date, Vec<&RollEntry>> = BTreeMap::new();
    for r in rolls {
        if let Some(day) = r.meta.shot.start {
            days.entry(day).or_default().push(r);
        }
    }
    days.into_values()
        .filter(|day| day.len() > 1)
        .flat_map(|mut day| {
            day.sort_by_key(|r| r.meta.seq.unwrap_or(0));
            let of = day.len() as u32;
            day.into_iter()
                .zip(1..)
                .map(move |(r, place)| (r.meta.id.clone(), DayPlace { place, of }))
        })
        .collect()
}

/// Every frame of its pick accepted or skipped.
pub fn is_done(roll: &RollEntry) -> bool {
    pick_counts(roll).is_some_and(|c| c.auto == 0 && c.corrected == 0)
}

fn pick_counts(roll: &RollEntry) -> Option<halid_core::model::StateCounts> {
    let pick = roll.pick.as_ref()?;
    let scan = roll.scans.iter().find(|s| s.id == pick.scan)?;
    scan.summary
        .as_ref()?
        .variants
        .iter()
        .find(|v| v.id == pick.variant)
        .map(|v| v.counts())
}

pub fn view(rolls: &[RollEntry], offline: &Offline, query: &LibraryQuery) -> LibraryView {
    let words: Vec<String> = fold(&query.search)
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let f = &query.filters;
    let mut hits: Vec<&RollEntry> = rolls
        .iter()
        .filter(|r| {
            f.process
                .is_none_or(|p| r.meta.stock.as_ref().is_some_and(|s| s.process == p))
        })
        .filter(|r| {
            f.format
                .is_none_or(|size| r.meta.format.film_size() == Some(size))
        })
        .filter(|r| match f.status {
            None => true,
            Some(Status::Done) => is_done(r),
            Some(Status::InProgress) => !is_done(r),
            Some(Status::Offline) => is_offline(r, offline),
        })
        .filter(|r| {
            f.stock
                .as_ref()
                .is_none_or(|id| r.meta.stock.as_ref().is_some_and(|s| &s.id == id))
        })
        .filter(|r| {
            f.camera
                .as_ref()
                .is_none_or(|c| fold(r.meta.camera.trim()) == fold(c.trim()))
        })
        .filter(|r| {
            f.year
                .is_none_or(|y| r.meta.shot.start.is_some_and(|d| d.year() == y))
        })
        .filter(|r| {
            let fields = [
                r.meta.name.as_str(),
                r.meta.stock.as_ref().map_or("", |s| s.name.as_str()),
                &r.meta.camera,
                &r.meta.lens,
                &r.meta.notes,
            ];
            let haystack: Vec<String> = fields.iter().map(|s| fold(s)).collect();
            words
                .iter()
                .all(|w| haystack.iter().any(|h| h.contains(w.as_str())))
        })
        .collect();
    hits.sort_by(|a, b| compare(a, b, query.sort));
    LibraryView {
        query: query.clone(),
        rolls: hits.iter().map(|r| r.meta.id.clone()).collect(),
        months: dated_by(query.sort).map(|date| months(&hits, date)),
        stock_named: hits
            .iter()
            .filter(|r| names::says_stock(&r.meta))
            .map(|r| r.meta.id.clone())
            .collect(),
        camera_shown: camera_shown(&hits),
        day_place: day_place(rolls),
        offline: rolls
            .iter()
            .filter(|r| is_offline(r, offline))
            .map(|r| r.meta.id.clone())
            .collect(),
        in_progress: rolls.iter().filter(|r| !is_done(r)).count() as u32,
        gone: gone_places(rolls, offline),
        values: values(rolls),
    }
}

fn dated_by(sort: Sort) -> Option<fn(&RollEntry) -> Option<Date>> {
    match sort {
        Sort::Shot => Some(|r| r.meta.shot.start),
        Sort::Scan => Some(last_scan),
        Sort::Stock | Sort::Name => None,
    }
}

fn last_scan(r: &RollEntry) -> Option<Date> {
    r.scans
        .iter()
        .filter_map(|s| s.summary.as_ref()?.scan_date)
        .max()
}

fn months(rolls: &[&RollEntry], date: fn(&RollEntry) -> Option<Date>) -> Vec<LibraryMonth> {
    let mut months: Vec<LibraryMonth> = Vec::new();
    for r in rolls {
        let month = date(r).map(|d| YearMonth {
            year: d.year(),
            month: d.month(),
        });
        match months.last_mut() {
            Some(last) if last.month == month => last.rolls += 1,
            _ => months.push(LibraryMonth { month, rolls: 1 }),
        }
    }
    months
}

fn compare(a: &RollEntry, b: &RollEntry, sort: Sort) -> std::cmp::Ordering {
    let newest_shot = || {
        b.meta
            .shot
            .start
            .cmp(&a.meta.shot.start)
            .then(b.meta.seq.unwrap_or(0).cmp(&a.meta.seq.unwrap_or(0)))
    };
    let text = |s: &str| s.to_lowercase();
    match sort {
        Sort::Shot => newest_shot(),
        Sort::Scan => last_scan(b).cmp(&last_scan(a)).then_with(newest_shot),
        Sort::Stock => {
            let name = |r: &RollEntry| {
                r.meta
                    .stock
                    .as_ref()
                    .map(|s| text(&s.name))
                    .unwrap_or_default()
            };
            name(a).cmp(&name(b)).then_with(newest_shot)
        }
        Sort::Name => text(&a.meta.name)
            .cmp(&text(&b.meta.name))
            .then_with(newest_shot),
    }
}

fn values(rolls: &[RollEntry]) -> FilterValues {
    let mut stocks: Vec<StockValue> = rolls
        .iter()
        .filter_map(|r| r.meta.stock.as_ref())
        .map(|s| StockValue {
            id: s.id.clone(),
            name: s.name.clone(),
        })
        .collect();
    stocks.sort_by_key(|s| (s.name.to_lowercase(), s.id.clone()));
    stocks.dedup_by(|a, b| a.id == b.id);
    // "Leica M6" and "leica m6 " are one camera, by its first spelling in the library.
    let mut cameras: Vec<String> = rolls
        .iter()
        .map(|r| r.meta.camera.trim().to_owned())
        .filter(|c| !c.is_empty())
        .collect();
    cameras.sort_by_cached_key(|c| fold(c));
    cameras.dedup_by(|a, b| fold(a) == fold(b));
    let mut years: Vec<u16> = rolls
        .iter()
        .filter_map(|r| r.meta.shot.start)
        .map(|d| d.year())
        .collect();
    years.sort_unstable_by(|a, b| b.cmp(a));
    years.dedup();
    FilterValues {
        stocks,
        cameras,
        years,
    }
}

pub(crate) fn fold(s: &str) -> String {
    s.nfd()
        .filter(|c| !matches!(*c as u32, 0x300..=0x36F))
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use halid_core::model::{
        Date, Format, FrameId, FrameState, Pick, RollMeta, ScanEntry, ScanSummary, ShotDates,
        Stock, VariantSummary,
    };
    use halid_core::FilmType;

    use super::*;

    fn roll(
        id: &str,
        name: &str,
        stock: (&str, &str, Process),
        format: Format,
        shot: Option<&str>,
        camera: &str,
    ) -> RollEntry {
        let mut meta = RollMeta::new(id.into(), name);
        meta.stock = Some(Stock {
            id: stock.0.into(),
            name: stock.1.into(),
            process: stock.2,
            iso: None,
        });
        meta.format = format;
        meta.shot = ShotDates {
            start: shot.map(|s| s.parse::<Date>().unwrap()),
            end: None,
        };
        meta.camera = camera.into();
        RollEntry {
            meta,
            scans: Vec::new(),
            pick: None,
        }
    }

    fn with_progress(mut r: RollEntry, accepted: u32, of: u32, scan_date: &str) -> RollEntry {
        let scan = ScanEntry {
            id: format!("s-{}", r.meta.id).as_str().into(),
            path: "/x".into(),
            summary: Some(ScanSummary {
                scan_date: Some(scan_date.parse().unwrap()),
                scan_setup_id: None,
                setup: None,
                frames: (1..=of).map(FrameId::for_index).collect(),
                variants: vec![VariantSummary {
                    id: "default".into(),
                    name: "default".into(),
                    film_type: FilmType::C41,
                    states: (0..of)
                        .map(|i| {
                            if i < accepted {
                                FrameState::Accepted
                            } else {
                                FrameState::Auto
                            }
                        })
                        .collect(),
                    looks: Vec::new(),
                    neutral_axis: None,
                }],
            }),
        };
        r.pick = Some(Pick {
            scan: scan.id.clone(),
            variant: "default".into(),
        });
        r.scans.push(scan);
        r
    }

    fn library() -> Vec<RollEntry> {
        vec![
            with_progress(
                roll(
                    "pt",
                    "Portra 400 · Aug 2026",
                    ("kodak-portra-400", "Kodak Portra 400", Process::C41),
                    Format::Mm35,
                    Some("2026-08-12"),
                    "Nikon FM2",
                ),
                36,
                36,
                "2026-09-02",
            ),
            with_progress(
                roll(
                    "hp",
                    "HP5 · 3 Jul 2026",
                    ("ilford-hp5-plus", "Ilford HP5 Plus", Process::Bw),
                    Format::M66,
                    Some("2026-07-03"),
                    "Hasselblad",
                ),
                12,
                12,
                "2026-07-08",
            ),
            with_progress(
                roll(
                    "hp2",
                    "Harbour",
                    ("ilford-hp5-plus", "Ilford HP5 Plus", Process::Bw),
                    Format::M66,
                    Some("2026-07-03"),
                    "Rolleiflex",
                ),
                8,
                12,
                "2026-07-09",
            ),
            with_progress(
                roll(
                    "cs",
                    "CineStill 400D · Sep 2026",
                    ("cinestill-400d", "CineStill 400D", Process::C41),
                    Format::Mm35,
                    Some("2026-09-05"),
                    "Leica M6",
                ),
                14,
                36,
                "2026-09-24",
            ),
        ]
    }

    fn ids(v: &LibraryView) -> Vec<&str> {
        v.rolls.iter().map(|r| r.as_str()).collect()
    }

    fn run(lib: &[RollEntry], q: LibraryQuery) -> LibraryView {
        view(lib, &Offline::from([("s-hp2".into(), None)]), &q)
    }

    #[test]
    fn sorts_newest_shot_first_and_by_seq_within_a_day() {
        let mut lib = library();
        lib[1].meta.seq = Some(1);
        lib[2].meta.seq = Some(2);
        assert_eq!(
            ids(&run(&lib, LibraryQuery::default())),
            ["cs", "pt", "hp2", "hp"]
        );
        let q = |sort| LibraryQuery {
            sort,
            ..Default::default()
        };
        assert_eq!(ids(&run(&lib, q(Sort::Scan))), ["cs", "pt", "hp2", "hp"]);
        assert_eq!(ids(&run(&lib, q(Sort::Stock))), ["cs", "hp2", "hp", "pt"]);
        assert_eq!(ids(&run(&lib, q(Sort::Name))), ["cs", "hp2", "hp", "pt"]);
    }

    #[test]
    fn undated_rolls_sort_last() {
        let mut lib = library();
        lib.push(roll(
            "nd",
            "No date",
            ("x", "X", Process::C41),
            Format::Mm35,
            None,
            "",
        ));
        assert_eq!(ids(&run(&lib, LibraryQuery::default())).last(), Some(&"nd"));
    }

    #[test]
    fn filters() {
        let lib = library();
        let q = |filters| LibraryQuery {
            filters,
            ..Default::default()
        };
        assert_eq!(
            ids(&run(
                &lib,
                q(Filters {
                    process: Some(Process::Bw),
                    ..Default::default()
                })
            )),
            ["hp", "hp2"]
        );
        assert_eq!(
            ids(&run(
                &lib,
                q(Filters {
                    format: Some(FilmSize::Mm120),
                    ..Default::default()
                })
            )),
            ["hp", "hp2"]
        );
        assert_eq!(
            ids(&run(
                &lib,
                q(Filters {
                    status: Some(Status::Done),
                    ..Default::default()
                })
            )),
            ["pt", "hp"]
        );
        assert_eq!(
            ids(&run(
                &lib,
                q(Filters {
                    status: Some(Status::InProgress),
                    ..Default::default()
                })
            )),
            ["cs", "hp2"]
        );
        // Counted over the whole library, whatever the filter.
        let done = run(
            &lib,
            q(Filters {
                status: Some(Status::Done),
                ..Default::default()
            }),
        );
        assert_eq!(done.in_progress, 2);
        assert_eq!(
            ids(&run(
                &lib,
                q(Filters {
                    status: Some(Status::Offline),
                    ..Default::default()
                })
            )),
            ["hp2"]
        );
        assert_eq!(
            ids(&run(
                &lib,
                q(Filters {
                    stock: Some("ilford-hp5-plus".into()),
                    ..Default::default()
                })
            )),
            ["hp", "hp2"]
        );
        assert_eq!(
            ids(&run(
                &lib,
                q(Filters {
                    camera: Some("Leica M6".into()),
                    ..Default::default()
                })
            )),
            ["cs"]
        );
        assert_eq!(
            ids(&run(
                &lib,
                q(Filters {
                    year: Some(2026),
                    process: Some(Process::C41),
                    ..Default::default()
                })
            )),
            ["cs", "pt"]
        );
        assert!(run(
            &lib,
            q(Filters {
                year: Some(2025),
                ..Default::default()
            })
        )
        .rolls
        .is_empty());
    }

    #[test]
    fn every_search_word_must_match_a_field() {
        let mut lib = library();
        lib[2].meta.notes = "Après-midi at the harbour, orange filter".into();
        let q = |s: &str| LibraryQuery {
            search: s.into(),
            ..Default::default()
        };
        assert_eq!(ids(&run(&lib, q("hp5"))), ["hp", "hp2"]);
        assert_eq!(
            ids(&run(&lib, q("hp5 rollei"))),
            ["hp2"],
            "stock and camera"
        );
        assert_eq!(
            ids(&run(&lib, q("APRES orange"))),
            ["hp2"],
            "notes, ignoring case and accents"
        );
        assert!(run(&lib, q("hp5 leica")).rolls.is_empty());
        assert_eq!(run(&lib, q("   ")).rolls.len(), 4);
    }

    #[test]
    fn a_camera_is_one_whatever_its_case_or_spaces() {
        let mut lib = library();
        lib[1].meta.camera = "nikon fm2 ".into();
        let v = run(&lib, LibraryQuery::default()).values;
        assert_eq!(
            v.cameras
                .iter()
                .filter(|c| c.to_lowercase() == "nikon fm2")
                .count(),
            1
        );
        let only = |camera: &str| LibraryQuery {
            filters: Filters {
                camera: Some(camera.into()),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(
            run(&lib, only("Nikon FM2")).rolls.len(),
            run(&lib, only("NIKON FM2")).rolls.len()
        );
        assert!(run(&lib, only("Nikon FM2")).rolls.len() >= 2);
    }

    #[test]
    fn a_date_sort_has_months_of_the_date_it_sorts_by() {
        let mut lib = library();
        lib.push(roll(
            "nd",
            "No date",
            ("x", "X", Process::C41),
            Format::Mm35,
            None,
            "",
        ));
        let months = |sort| {
            let q = LibraryQuery {
                sort,
                ..Default::default()
            };
            run(&lib, q).months.map(|ms| {
                ms.iter()
                    .map(|m| (m.month.map(|m| (m.year, m.month)), m.rolls))
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(
            months(Sort::Shot),
            Some(vec![
                (Some((2026, 9)), 1),
                (Some((2026, 8)), 1),
                (Some((2026, 7)), 2),
                (None, 1)
            ])
        );
        assert_eq!(
            months(Sort::Scan),
            Some(vec![(Some((2026, 9)), 2), (Some((2026, 7)), 2), (None, 1)]),
            "by the latest scan's day"
        );
        assert_eq!(months(Sort::Stock), None);
        assert_eq!(months(Sort::Name), None);
    }

    #[test]
    fn a_row_leaves_out_the_stock_its_name_says() {
        let view = run(&library(), LibraryQuery::default());
        assert!(view.stock_named.iter().any(|r| r.as_str() == "pt"));
        assert!(!view.stock_named.iter().any(|r| r.as_str() == "hp2"));
    }

    #[test]
    fn a_row_names_its_camera_when_another_roll_that_day_had_another() {
        let mut lib = library();
        let shown = |lib: &[RollEntry], q| {
            let v = run(lib, q);
            v.camera_shown
                .iter()
                .map(|r| r.as_str().to_owned())
                .collect::<Vec<_>>()
        };
        // Harbour (Rolleiflex) and HP5 (Hasselblad), both on 3 Jul.
        assert_eq!(shown(&lib, LibraryQuery::default()), ["hp", "hp2"]);
        lib[2].meta.camera = " hasselblad".into();
        assert!(
            shown(&lib, LibraryQuery::default()).is_empty(),
            "one camera, however it's spelt"
        );
        lib[2].meta.camera = "Rolleiflex".into();
        let search = LibraryQuery {
            search: "harbour".into(),
            ..Default::default()
        };
        assert!(shown(&lib, search).is_empty(), "among the rolls on show");
    }

    #[test]
    fn a_roll_has_its_place_among_the_days_rolls_of_the_whole_library() {
        let mut lib = library();
        let places = |lib: &[RollEntry], q| {
            run(lib, q)
                .day_place
                .into_iter()
                .map(|(r, p)| (r.0, p.place, p.of))
                .collect::<Vec<_>>()
        };
        // HP5 and Harbour, both on 3 Jul, neither with an order: the library's.
        let both = places(&lib, LibraryQuery::default());
        assert_eq!(both, [("hp".into(), 1, 2), ("hp2".into(), 2, 2)]);
        lib[1].meta.seq = Some(2);
        lib[2].meta.seq = Some(1);
        let search = LibraryQuery {
            search: "harbour".into(),
            ..Default::default()
        };
        assert_eq!(
            places(&lib, search),
            [("hp".into(), 2, 2), ("hp2".into(), 1, 2)],
            "by their order, whatever the search leaves out"
        );
    }

    #[test]
    fn a_roll_is_offline_when_any_of_its_scans_is_of_the_whole_library() {
        let lib = library();
        let search = LibraryQuery {
            search: "portra".into(),
            ..Default::default()
        };
        let v = run(&lib, search);
        assert_eq!(ids(&v), ["pt"]);
        assert_eq!(
            v.offline.iter().map(|r| r.as_str()).collect::<Vec<_>>(),
            ["hp2"]
        );
    }

    #[test]
    fn a_drive_not_connected_or_a_folder_gone_with_more_than_one_roll_is_said_once() {
        let gone = |p: &str| Some(PathBuf::from(p));
        let offline = Offline::from([
            ("s-pt".into(), gone("/Volumes/ARCHIVE-02")),
            ("s-hp".into(), gone("/Volumes/ARCHIVE-02")),
            ("s-hp2".into(), gone("/data/film/2026")),
            ("s-cs".into(), gone("/data/film/2026")),
        ]);
        let places = |offline: &Offline| {
            view(&library(), offline, &LibraryQuery::default())
                .gone
                .into_iter()
                .map(|p| (p.path, p.drive, p.rolls.len()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            places(&offline),
            [
                ("/Volumes/ARCHIVE-02".into(), Some("ARCHIVE-02".into()), 2),
                ("/data/film/2026".into(), None, 2)
            ]
        );
        // A folder gone alone, or there but not its scan's, is its roll's own: its row says so.
        let alone = Offline::from([
            ("s-pt".into(), gone("/data/film/2026")),
            ("s-hp".into(), None),
            ("s-cs".into(), gone("/Volumes/ARCHIVE-02")),
        ]);
        assert_eq!(
            places(&alone),
            [("/Volumes/ARCHIVE-02".into(), Some("ARCHIVE-02".into()), 1)]
        );
    }

    #[test]
    fn a_gone_folder_is_a_drive_where_systems_mount_them() {
        let named = |p: &str| drive(Path::new(p));
        assert_eq!(named("/Volumes/ARCHIVE-02").as_deref(), Some("ARCHIVE-02"));
        assert_eq!(named("/media/ana/ARCHIVE").as_deref(), Some("ARCHIVE"));
        assert_eq!(named("/run/media/ana/ARCHIVE").as_deref(), Some("ARCHIVE"));
        assert_eq!(named("/media/ARCHIVE").as_deref(), Some("ARCHIVE"));
        assert_eq!(named("/mnt/nas").as_deref(), Some("nas"));
        assert_eq!(named("/Volumes/ARCHIVE-02/2026"), None);
        assert_eq!(named("/Users/ana/Film"), None);
        assert_eq!(named("/"), None);
        #[cfg(windows)]
        assert_eq!(named("E:\\").as_deref(), Some("E:"));
    }

    #[test]
    fn values_come_from_the_library() {
        let v = run(&library(), LibraryQuery::default()).values;
        assert_eq!(
            v.stocks.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["cinestill-400d", "ilford-hp5-plus", "kodak-portra-400"]
        );
        assert_eq!(
            v.cameras,
            ["Hasselblad", "Leica M6", "Nikon FM2", "Rolleiflex"]
        );
        assert_eq!(v.years, [2026]);
    }
}
