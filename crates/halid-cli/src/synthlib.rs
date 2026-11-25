//! A large library for trying the app at scale (NFR-PERF-08): `library.json`
//! with hundreds of rolls, as the app keeps it once they're converted. Each
//! scan's summary is the core's own, and each frame's thumbnail is in the
//! cache under its look, so the library opens on cached thumbnails.
//!
//! Every roll is a few days older than the last, now and then two on a day.
//! Most scans' folders are under `scans/`, on a few "drives", each with its
//! state (`.halid`) and its RAW files: links to one synthetic roll, so
//! any of them opens. One in eight is on a drive that isn't there: offline.

use std::path::{Path, PathBuf};

use anyhow::Result;
use halid_core::geometry::ScanOptics;
use halid_core::model::{
    Date, Format, FrameState, LibraryFile, Pick, Preferences, Process, RollEntry, RollId, RollMeta,
    Scan, ScanEntry, ScanFile, ScanId, ScanSummary, ShotDates, Stock, Variant, VariantId,
    VariantMeta,
};
use halid_core::BwSource;
use halid_engine::{Cache, Dirs};
use halid_io::{library_store, ScanStore};

use crate::synthroll::{self, SynthSpec};

/// How many frames the synthetic roll has: a 35mm roll's.
const SOURCE_FRAMES: usize = 36;
/// Thumbnails' size, as the engine makes them.
const THUMB: (usize, usize) = (256, 171);

const STOCKS: [(&str, &str, Process); 6] = [
    ("kodak-portra-400", "Kodak Portra 400", Process::C41),
    ("kodak-gold-200", "Kodak Gold 200", Process::C41),
    ("fujifilm-c200", "Fujifilm C200", Process::C41),
    ("cinestill-400d", "CineStill 400D", Process::C41),
    ("kodak-tri-x-400", "Kodak Tri-X 400", Process::Bw),
    ("ilford-hp5-plus", "Ilford HP5 Plus", Process::Bw),
];

/// A camera, its lens, the format it shoots and a roll's frames.
const KITS: [(&str, &str, Format, usize); 5] = [
    ("Nikon FM2", "Nikkor 50mm f/1.8", Format::Mm35, 36),
    ("Leica M6", "Summicron 35mm f/2", Format::Mm35, 36),
    ("Olympus Pen F", "Zuiko 38mm f/1.8", Format::HalfFrame, 72),
    ("Hasselblad 500C/M", "Planar 80mm f/2.8", Format::M66, 12),
    ("Mamiya 7", "N 80mm f/4", Format::M67, 10),
];

const DRIVES: [&str; 3] = ["photos", "archive-01", "archive-03"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub struct SynthLibrary {
    /// What `HALID_DIR` names: `data/`, `config/` and `cache/`.
    pub app_dir: PathBuf,
    pub rolls: usize,
    pub offline: usize,
    pub frames: usize,
}

/// A small, fixed random source: the same library every time.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

pub fn write_library(out: &Path, rolls: usize) -> Result<SynthLibrary> {
    let app_dir = out.join("app");
    let dirs = Dirs::under(&app_dir);
    let source = synthroll::write_roll(
        &out.join("source"),
        &SynthSpec::c41(SOURCE_FRAMES, 600, 400),
    )?;
    // Written once, then linked under each frame's look.
    let thumbs = out.join("thumbs");
    std::fs::create_dir_all(&thumbs)?;
    let thumbs: Vec<PathBuf> = thumbnails()?
        .into_iter()
        .enumerate()
        .map(|(t, jpeg)| {
            let path = thumbs.join(format!("{t}.jpg"));
            std::fs::write(&path, jpeg).map(|_| path)
        })
        .collect::<std::io::Result<_>>()?;
    let cache = Cache::new(dirs.cache.clone());
    let lab = Preferences::default().lab;

    let mut draw = Draw(0x9e37_79b9_7f4a_7c15);
    // 28 May 2026, in days since 1970.
    let mut days = 20_601;
    let (mut entries, mut offline, mut frames) = (Vec::with_capacity(rolls), 0, 0);
    for i in 0..rolls {
        if draw.below(100) > 15 {
            days -= 2 + draw.below(5) as i64;
        }
        let day = Date::from_unix_days(days).expect("a day after 1970");
        let (stock_id, stock_name, process) = STOCKS[draw.below(STOCKS.len())];
        let (camera, lens, format, n) = KITS[draw.below(KITS.len())];
        let short = stock_name
            .trim_start_matches("Kodak ")
            .trim_start_matches("Fujifilm ")
            .trim_start_matches("Ilford ");
        let mut meta = RollMeta::new(
            RollId::from(format!("r-{i:08x}").as_str()),
            format!(
                "{short} · {} {}",
                MONTHS[day.month() as usize - 1],
                day.year()
            ),
        );
        meta.stock = Some(Stock {
            id: stock_id.into(),
            name: stock_name.into(),
            process,
            iso: Some(400),
        });
        meta.format = format;
        meta.shot = ShotDates::new(Some(day), None);
        meta.camera = camera.into();
        meta.lens = lens.into();
        if i % 5 == 0 {
            meta.notes = "From the archive.".into();
        }

        let id = ScanId::from(format!("s-{i:08x}").as_str());
        let files: Vec<String> = (1..=n).map(|k| format!("DSC_{k:04}.dng")).collect();
        let mut scan = Scan::new(id.clone(), &files);
        scan.scan_date = Date::from_unix_days(days + 10);
        let film_type = process.film_type();
        let mut variant = Variant::new(
            VariantMeta {
                id: VariantId::first(),
                name: "default".into(),
                film_type,
                bw_source: BwSource::default(),
            },
            &scan,
        );
        let accepted = draw.below(n + 1);
        for f in scan.frames.iter().take(accepted) {
            variant.frame_mut(&f.id).expect("every frame").state = FrameState::Accepted;
        }

        let away = i % 8 == 7;
        let drive = if away {
            out.join("drives/ARCHIVE-02")
        } else {
            out.join("scans").join(DRIVES[i % DRIVES.len()])
        };
        let folder = drive
            .join(day.year().to_string())
            .join(format!("roll-{i:03}"));
        if away {
            offline += 1;
        } else {
            std::fs::create_dir_all(&folder)?;
            for (k, file) in files.iter().enumerate() {
                link(&source.files[k % SOURCE_FRAMES], &folder.join(file))?;
            }
            let store = ScanStore::new(&folder, Some(&dirs.data));
            store.save_scan(&ScanFile::new(scan.clone(), meta.clone()))?;
            store.save_variant(&scan.id, &variant)?;
        }

        // The summary the core would keep, and the thumbnails its looks name.
        let optics = ScanOptics {
            aspect: format.aspect(),
            ..Default::default()
        };
        let summary = ScanSummary::of(&scan, std::slice::from_ref(&variant), &lab, None, &optics);
        for (k, (frame, look)) in scan
            .frames
            .iter()
            .zip(&summary.variants[0].looks)
            .enumerate()
        {
            let path = cache
                .thumb_path(id.as_str(), frame.id.as_str(), look)
                .expect("plain names");
            std::fs::create_dir_all(path.parent().expect("in the cache"))?;
            link(&thumbs[k % thumbs.len()], &path)?;
        }
        frames += n;
        let pick = Pick {
            scan: id.clone(),
            variant: VariantId::first(),
        };
        entries.push(RollEntry {
            meta,
            scans: vec![ScanEntry {
                id,
                path: folder,
                summary: Some(summary),
            }],
            pick: Some(pick),
        });
    }
    library_store::save(&dirs.data, &LibraryFile::new(entries))?;
    Ok(SynthLibrary {
        app_dir,
        rolls,
        offline,
        frames,
    })
}

/// A hard link where the file system has them, else a copy.
fn link(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() {
        return Ok(());
    }
    std::fs::hard_link(from, to).or_else(|_| std::fs::copy(from, to).map(|_| ()))
}

/// Thumbnails as the engine saves them (256 px JPEGs), each a different
/// soft gradient: the library's frames take them in turn.
fn thumbnails() -> Result<Vec<Vec<u8>>> {
    let (w, h) = THUMB;
    (0..12)
        .map(|t| {
            let hue = t as f32 / 12.0 * std::f32::consts::TAU;
            let tint = [
                0.5 + 0.3 * hue.cos(),
                0.5 + 0.3 * (hue + 2.1).cos(),
                0.5 + 0.3 * (hue + 4.2).cos(),
            ];
            let mut rgb = Vec::with_capacity(w * h * 3);
            for y in 0..h {
                for x in 0..w {
                    let light =
                        0.35 + 0.5 * (x as f32 / w as f32) * (1.0 - 0.6 * y as f32 / h as f32);
                    rgb.extend(tint.map(|c| (255.0 * (c * light).clamp(0.0, 1.0)) as u8));
                }
            }
            Ok(halid_io::encode_jpeg(
                halid_io::Layout::rgb(w as u32, h as u32),
                &rgb,
                90,
                &halid_io::Embedded::NONE,
            )?)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_opens_on_its_summaries_and_thumbnails() {
        let out = tempfile::tempdir().unwrap();
        let lib = write_library(out.path(), 9).unwrap();
        assert_eq!((lib.rolls, lib.offline), (9, 1));
        let dirs = Dirs::under(&lib.app_dir);
        let file = library_store::load::<LibraryFile>(&dirs.data)
            .unwrap()
            .value;
        assert_eq!(file.rolls.len(), 9);
        let cache = Cache::new(dirs.cache);
        for roll in &file.rolls {
            let entry = &roll.scans[0];
            let summary = entry.summary.as_ref().expect("a summary");
            let look = &summary.variants[0].looks[0];
            assert!(
                cache.has_thumb(entry.id.as_str(), summary.frames[0].as_str(), look),
                "{}",
                roll.meta.name
            );
        }
        // Online scans carry their state and their frames; the offline one isn't there.
        let online = &file.rolls[0].scans[0];
        assert!(online.path.join(".halid/scan.json").is_file());
        assert!(online.path.join("DSC_0001.dng").is_file());
        assert!(!file.rolls[7].scans[0].path.exists());
    }
}
