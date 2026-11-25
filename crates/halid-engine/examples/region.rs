//! Zoomed views at full resolution (FR-VIEW-03, NFR-MEM-01): the time to
//! decode a frame at full resolution and render a region of it, cold and
//! warm, and the memory it takes. Run it under `/usr/bin/time -l` (macOS)
//! or `/usr/bin/time -v` (Linux) for the peak resident memory.
//!
//! ```text
//! cargo run --release -p halid-engine --example region -- [megapixels | RAW file]
//! ```
//!
//! Without a RAW file it writes a synthetic 14-bit DNG of that many
//! megapixels (60 by default). Writing one takes memory of its own, so
//! for the peak alone, write it first and measure with the file:
//!
//! ```text
//! region --write 60 /tmp/60mp.dng && /usr/bin/time -l region /tmp/60mp.dng
//! ```

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use halid_core::model::{BaseMode, BaseSettings, FrameId, LevelsSettings, VariantLook};
use halid_core::synth::{textured_scene, SyntheticFilm};
use halid_core::{FilmType, FrameEdit, Geometry, LabConfig};
use halid_engine::previews::{PixelSize, Previews, Proxy, View};
use halid_engine::Crop;
use halid_io::dng::{Cfa, Synthetic};
use halid_state::{AnalyseFrame, Fact, RenderFrame, Source};

/// A synthetic negative as a 14-bit RGGB DNG, `mp` megapixels at 3:2.
fn synthetic_raw(path: &Path, mp: f64) {
    let w = ((mp * 1e6 * 1.5).sqrt() as usize) & !1;
    let h = (w * 2 / 3) & !1;
    let img = SyntheticFilm::c41().expose(&textured_scene(w, h, 3, 0.5, 0.5), w, h, 0.9, 0.3);
    halid_io::dng::write_linear(
        path,
        &img,
        &Synthetic {
            cfa: Cfa::Bayer,
            make: "Halid",
            model: "synthetic",
            captured: None,
            exposure: None,
        },
    )
    .unwrap();
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--write") {
        let mp = args
            .get(2)
            .and_then(|a| a.parse().ok())
            .expect("--write <megapixels> <path>");
        synthetic_raw(
            Path::new(args.get(3).expect("--write <megapixels> <path>")),
            mp,
        );
        return;
    }
    let arg = args.get(1).cloned();
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("roll");
    std::fs::create_dir_all(&folder).unwrap();
    let raw: PathBuf = match arg.as_deref().map(|a| (a, a.parse::<f64>())) {
        Some((a, Err(_))) => a.into(),
        other => {
            let mp = other.and_then(|(_, n)| n.ok()).unwrap_or(60.0);
            let p = folder.join("synthetic.dng");
            let t = Instant::now();
            synthetic_raw(&p, mp);
            println!("wrote a synthetic {mp} MP DNG in {:.0} ms", ms(t.elapsed()));
            p
        }
    };
    let file = raw.file_name().unwrap().to_string_lossy().into_owned();
    if raw.parent() != Some(folder.as_path()) {
        std::fs::copy(&raw, folder.join(&file)).unwrap();
    }

    let (tx, rx) = mpsc::channel();
    let previews = Previews::start(tmp.path().join("cache"), 1, move |f| {
        let _ = tx.send(f);
    });
    let source = Source {
        folder: folder.clone(),
        flat: None,
        optics: Default::default(),
    };
    let none = VariantLook {
        film_type: FilmType::C41,
        bw_source: Default::default(),
        base: BaseSettings {
            mode: BaseMode::Auto,
            rgb: None,
            frame: None,
            ..Default::default()
        },
        levels: LevelsSettings::default(),
        recipe: None,
    };
    let frame = AnalyseFrame {
        frame: FrameId::for_index(1),
        file: file.clone(),
        geometry: Geometry::default(),
        skipped: false,
        find_blank: false,
    };
    let t = Instant::now();
    previews.analyse(
        "s-1".into(),
        "default".into(),
        1,
        source.clone(),
        none.clone(),
        vec![frame],
    );
    let (base, roll) = loop {
        if let Fact::Analysed { base, roll, .. } = rx
            .recv_timeout(Duration::from_secs(300))
            .expect("the analysis")
        {
            break (base, roll);
        }
    };
    println!("import: proxies and analysis {:>8.0} ms", ms(t.elapsed()));
    let look = VariantLook {
        base: BaseSettings {
            mode: BaseMode::Manual,
            rgb: base,
            frame: None,
            ..Default::default()
        },
        levels: LevelsSettings {
            roll,
            ..Default::default()
        },
        ..none.clone()
    };
    let job = RenderFrame {
        frame: FrameId::for_index(1),
        index: 1,
        file,
        rev: 1,
        edit: FrameEdit::default(),
        look: "look".into(),
    };
    previews.render(
        "s-1".into(),
        "default".into(),
        source,
        look,
        LabConfig::default(),
        vec![job],
    );
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    previews
        .frame(
            &key,
            Proxy::Detail,
            1,
            None,
            View::Final,
            Duration::from_secs(60),
        )
        .expect("the detail");

    // A 1440 × 900 window at 100%: the region of the frame it shows.
    // Its pixels as the view shows them, 1060 × 780 at 100% of a 24 MP frame.
    let region = |rect: Crop, px: PixelSize| {
        let t = Instant::now();
        let png = previews
            .region(&key, rect, px, None, View::Final, None)
            .expect("a region");
        (ms(t.elapsed()), png.len())
    };
    let (w, h) = (1060.0 / 6000.0, 780.0 / 4000.0);
    let (cold, bytes) = region(
        Crop {
            x: 0.4,
            y: 0.4,
            w,
            h,
        },
        PixelSize::new(1060, 780),
    );
    println!(
        "region, cold (full decode)   {cold:>8.0} ms  ({} KB PNG)",
        bytes / 1000
    );
    let mut warm = Vec::new();
    for i in 0..10 {
        warm.push(
            region(
                Crop {
                    x: 0.1 + 0.05 * i as f32,
                    y: 0.3,
                    w,
                    h,
                },
                PixelSize::new(1060, 780),
            )
            .0,
        );
    }
    warm.sort_by(f64::total_cmp);
    println!("region, warm (median of 10)  {:>8.0} ms", warm[5]);
    // One of four bands of that view, as the UI asks for them.
    let band = region(
        Crop {
            x: 0.4,
            y: 0.4,
            w,
            h: h / 4.0,
        },
        PixelSize::new(1060, 195),
    )
    .0;
    println!("a quarter band, warm         {band:>8.0} ms");
    previews.stop();
}
