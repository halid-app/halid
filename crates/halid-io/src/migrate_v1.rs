//! Migrating an M0 folder (schema v1) to schema v2 (§9.6), and on to the
//! current version.
//!
//! v1 kept one `roll.json` per folder. v2 splits it into `scan.json` (the
//! scan and a copy of its roll's metadata) and `variants/default.json` (the
//! corrections). One file becomes several, so this runs on the folder
//! ([`crate::scan_store::ScanStore::load_scan`]) rather than through a
//! per-file migration chain. M0's types are kept here, privately, so the
//! mapping is checked by the compiler. A frame's geometry and adjustments
//! are kept as M0 wrote them, the v2 shape, and the variant then goes
//! through the per-file migrations from v2 like any other.

use halid_core::levels::Levels;
use halid_core::model::stock::find_by_name;
use halid_core::model::{
    BaseSettings, FilmType, FrameId, FrameState, IdSource, LevelsSettings, Process, RollId,
    RollMeta, Scan, ScanFile, ScanFrame, ScanId, Stock, Variant, VariantFile, VariantId,
    SCHEMA_VERSION,
};
use halid_core::LabCorrection;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::scan_store::with_variant_migrations;
use crate::versioned;

/// The v1 file: `{ "schemaVersion": 1, "roll": {...}, "base": ..., ... }`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RollFileV1 {
    pub schema_version: u32,
    #[serde(rename = "roll")]
    info: RollInfoV1,
    #[serde(default)]
    base: BaseSettings,
    #[serde(default)]
    levels: LevelsSettings,
    #[serde(default)]
    grid: GridStateV1,
    #[serde(default)]
    frames: Vec<FrameV1>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RollInfoV1 {
    name: String,
    #[serde(default)]
    film_type: FilmType,
    #[serde(default)]
    stock: Option<String>,
    #[serde(default)]
    scan_setup_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GridStateV1 {
    /// Dropped: the strip length now comes from the format.
    #[serde(rename = "pageSize")]
    _page_size: u32,
    active_frame: u32,
}

impl Default for GridStateV1 {
    fn default() -> Self {
        Self {
            _page_size: 6,
            active_frame: 1,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FrameV1 {
    id: FrameId,
    file: String,
    index: u32,
    #[serde(default)]
    state: FrameState,
    #[serde(default)]
    lab: LabCorrection,
    #[serde(default)]
    levels: Option<Levels>,
    /// As v2 has it: `rotate90`, `flip`, `fineRotate`, `k1` and `quad`.
    #[serde(default)]
    geometry: Option<Value>,
    /// v2's `adjust`, which v3 drops.
    #[serde(default)]
    adjust: Option<Value>,
}

/// The state of a v1 folder: its `scan.json` and its one variant,
/// `default`, at the current schema version. The roll and scan get new IDs;
/// importing the folder into the library creates its roll.
pub(crate) fn split(v1: RollFileV1, ids: &mut dyn IdSource) -> (ScanFile, Variant) {
    let RollFileV1 {
        info,
        base,
        levels,
        grid,
        frames,
        ..
    } = v1;
    let scan = Scan {
        id: ScanId::generate(ids),
        scan_date: None,
        scan_setup_id: info.scan_setup_id,
        setup: None,
        frames: frames
            .iter()
            .map(|f| ScanFrame {
                id: f.id.clone(),
                file: f.file.clone(),
                index: f.index,
                identity: None,
            })
            .collect(),
    };
    let mut roll = RollMeta::new(RollId::generate(ids), info.name);
    // The v1 stock was free text: match it against the catalog by name, and
    // keep it as a custom stock otherwise (§9.6).
    roll.stock = info
        .stock
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|name| match find_by_name(name) {
            Some(entry) => entry.stock(),
            None => Stock::custom(
                name,
                match info.film_type {
                    FilmType::C41 => Process::C41,
                    FilmType::Bw => Process::Bw,
                },
                None,
            ),
        });
    let frames: Map<String, Value> = frames
        .into_iter()
        .map(|f| {
            let mut frame = json!({ "state": f.state, "lab": f.lab, "levels": f.levels });
            for (key, value) in [("geometry", f.geometry), ("adjust", f.adjust)] {
                if let Some(v) = value.filter(|v| !v.is_null()) {
                    frame[key] = v;
                }
            }
            (f.id.to_string(), frame)
        })
        .collect();
    let v2 = json!({
        "schemaVersion": 2,
        "variant": { "id": VariantId::first(), "name": "default", "filmType": info.film_type },
        "base": base,
        "levels": levels,
        "strip": { "activeFrame": grid.active_frame },
        "frames": frames,
    });
    // M0 scans had no setup, so none is mirrored.
    let current = with_variant_migrations(&|| Ok(false), |steps| {
        versioned::migrate(v2, steps, SCHEMA_VERSION)
    })
    .expect("a split v1 folder is a valid v2 variant");
    let variant = serde_json::from_value::<VariantFile>(current)
        .expect("the migrations produce the current shape")
        .variant;
    (ScanFile::new(scan, roll), variant)
}

#[cfg(test)]
pub(crate) mod tests {
    use halid_core::model::{CountingIds, Format, LevelsMode};

    use super::*;

    /// SPEC §9.6's v1 example (as in M0's model tests), plus a second frame.
    pub(crate) const V1_EXAMPLE: &str = r#"{
      "schemaVersion": 1,
      "roll": {
        "name": "2026-09 Portra 400",
        "filmType": "c41",
        "stock": "Kodak Portra 400",
        "scanSetupId": "macro100-1to1-panel"
      },
      "base": { "mode": "auto", "rgb": [0.842, 0.463, 0.271] },
      "levels": {
        "mode": "frame",
        "clipLow": 0.002,
        "clipHigh": 0.001,
        "roll": { "lo": [0.02, 0.03, 0.05], "hi": [1.21, 1.38, 1.52] }
      },
      "grid": { "pageSize": 6, "activeFrame": 14 },
      "frames": [
        {
          "id": "f012",
          "file": "DSC_0012.NEF",
          "index": 12,
          "state": "accepted",
          "lab": { "d": 2, "c": 0, "m": -1, "y": 1, "k": 0 },
          "levels": null,
          "geometry": { "rotate90": 1, "flip": true, "fineRotate": -0.4, "k1": 0.0, "quad": [[112, 96], [5890, 101], [5886, 3930], [108, 3925]] },
          "adjust": { "exposure": 0.3, "temp": 0, "tint": 0, "saturation": 0, "look": "neutral" }
        },
        {
          "id": "f013",
          "file": "DSC_0013.NEF",
          "index": 13,
          "state": "skipped",
          "levels": { "lo": [0.1, 0.1, 0.1], "hi": [1.0, 1.0, 1.0] }
        }
      ]
    }"#;

    #[test]
    fn splits_a_v1_roll_without_losing_state() {
        let v1: RollFileV1 = serde_json::from_str(V1_EXAMPLE).unwrap();
        let (scan_file, v) = split(v1, &mut CountingIds::default());
        let (scan, roll) = (&scan_file.scan, &scan_file.roll);
        assert_eq!(scan_file.schema_version, SCHEMA_VERSION);
        assert_eq!(
            (scan.id.as_str(), roll.id.as_str()),
            ("s-000000000001", "r-000000000002")
        );
        assert_eq!(scan.scan_setup_id.as_deref(), Some("macro100-1to1-panel"));
        assert_eq!(
            scan.frames
                .iter()
                .map(|f| (f.id.as_str(), f.file.as_str(), f.index))
                .collect::<Vec<_>>(),
            [("f012", "DSC_0012.NEF", 12), ("f013", "DSC_0013.NEF", 13)]
        );
        assert_eq!(roll.name, "2026-09 Portra 400");
        assert_eq!(
            roll.stock.as_ref().unwrap().id,
            "kodak-portra-400",
            "matched against the catalog"
        );
        assert_eq!(roll.format, Format::Mm35);

        assert_eq!(
            (v.meta.id.as_str(), v.meta.name.as_str(), v.meta.film_type),
            ("default", "default", FilmType::C41)
        );
        assert_eq!(v.base.rgb, Some([0.842, 0.463, 0.271]));
        assert_eq!(
            (v.levels.mode, v.levels.clip_low),
            (LevelsMode::Frame, 0.002)
        );
        assert_eq!(v.levels.roll.unwrap().hi, [1.21, 1.38, 1.52]);
        assert_eq!(v.strip.active_frame, 14);
        let f12 = v.frame(&"f012".into()).unwrap();
        // D+2 M−1 Y+1 in M0's steps, which v3 converts through the roll's levels.
        assert_eq!(
            (f12.state, f12.lab),
            (
                FrameState::Accepted,
                LabCorrection {
                    d: 5,
                    c: 1,
                    m: -4,
                    y: 1,
                    k: 0,
                    s: 0
                }
            )
        );
        // Flipped then turned once in M0; v3 turns, then flips: three turns look the same.
        // −0.4° as shown is 0.4° before the flip (v4).
        assert_eq!(
            (
                f12.geometry.rotate90,
                f12.geometry.flip,
                f12.geometry.straighten
            ),
            (3, true, 0.4)
        );
        assert_eq!(
            f12.geometry.quad().unwrap()[2],
            [5886.0, 3930.0],
            "through v2 to v3: placed corners"
        );
        let f13 = v.frame(&"f013".into()).unwrap();
        assert_eq!(f13.state, FrameState::Skipped);
        assert_eq!(f13.levels.unwrap().lo, [0.1; 3], "locked per-frame levels");
    }

    #[test]
    fn unknown_stocks_become_custom_stocks() {
        let json = V1_EXAMPLE
            .replace(
                r#""stock": "Kodak Portra 400""#,
                r#""stock": "Rollei Retro 80S""#,
            )
            .replace(r#""filmType": "c41""#, r#""filmType": "bw""#);
        let (scan_file, v) = split(
            serde_json::from_str(&json).unwrap(),
            &mut CountingIds::default(),
        );
        let stock = scan_file.roll.stock.unwrap();
        assert_eq!(
            (stock.id.as_str(), stock.name.as_str(), stock.process),
            ("custom-rollei-retro-80s", "Rollei Retro 80S", Process::Bw)
        );
        assert_eq!(v.meta.film_type, FilmType::Bw);
    }

    #[test]
    fn minimal_v1_files_migrate_with_defaults() {
        let (scan_file, v) = split(
            serde_json::from_str(r#"{"schemaVersion": 1, "roll": {"name": "r"}}"#).unwrap(),
            &mut CountingIds::default(),
        );
        assert!(scan_file.scan.frames.is_empty() && scan_file.roll.stock.is_none());
        assert_eq!(v.strip.active_frame, 1);
    }
}
