//! Migrating a scan folder's files from schema v2 (M1) to v3 (M2, §9.6).
//!
//! Unlike v1→v2, each file migrates on its own, as raw JSON, through
//! [`crate::scan_store::SCAN_MIGRATIONS`] and
//! [`crate::scan_store::parse_variant`].
//!
//! * `scan.json` only gains fields with defaults: the scan's copy of its
//!   setup is filled in by the core when it loads the scan, from the
//!   library's setup of the same ID (a migration sees one file).
//! * In a variant file, each frame's geometry changes shape. `quad` becomes
//!   corners placed by hand, and `fineRotate` becomes `straighten`. `k1`
//!   leaves the frame for the scan's setup, and `adjust` goes (FR-ADJ-01,
//!   -02 and -04 were retired). M1 has no way to set `k1` or `adjust`, so
//!   nothing is lost in practice. A v2 crop could have any aspect; from v3
//!   on, the crop inside the corners keeps the format's (FR-GEO-02).
//! * A frame's flip comes after its quarter turns, mirroring the output as
//!   shown; M1 flipped first. A flipped frame turned an odd number of
//!   times gains a half turn, which looks the same.
//! * A frame's Lab steps change unit. M1's were negative density, so what
//!   they did on the print grew as a channel's levels narrowed; v3's are
//!   print density at mid-grey (§5.2). They are converted through the
//!   levels the frame rendered with, so it keeps its look, to the nearest
//!   step.

use halid_core::lab::{LabConfig, LabControl};
use halid_core::print::PrintCurve;
use serde_json::{json, Map, Value};

/// M1's step sizes, in negative density: per D step and per C/M/Y step
/// (§5.2 then). A file doesn't say whether its user had changed them.
const M1_STEP_DENSITY: f64 = 0.05;
const M1_STEP_COLOR: f64 = 0.025;

/// `variants/<id>.json`, v2 → v3.
pub(crate) fn variant_v2_to_v3(mut file: Value) -> Result<Value, String> {
    let bw = file.pointer("/variant/filmType").and_then(Value::as_str) == Some("bw");
    let roll_span = file.pointer("/levels/roll").and_then(span);
    if let Some(frames) = file.get_mut("frames").and_then(Value::as_object_mut) {
        for frame in frames.values_mut() {
            let Some(frame) = frame.as_object_mut() else {
                return Err("a frame is not an object".into());
            };
            frame.remove("adjust");
            if let Some(geometry) = frame.get_mut("geometry").and_then(Value::as_object_mut) {
                migrate_geometry(geometry);
            }
            // The levels it rendered with: its own when locked, else the roll's.
            let levels = frame.get("levels").and_then(span).or(roll_span);
            if let (Some(lab), Some(levels)) =
                (frame.get_mut("lab").and_then(Value::as_object_mut), levels)
            {
                migrate_steps(lab, levels, bw);
            }
        }
    }
    Ok(file)
}

/// Each channel's levels span, `hi − lo`.
fn span(levels: &Value) -> Option<[f64; 3]> {
    let channel = |key: &str, c: usize| levels.get(key)?.get(c)?.as_f64();
    let spans: Option<Vec<f64>> = (0..3)
        .map(|c| Some(channel("hi", c)? - channel("lo", c)?))
        .collect();
    spans?
        .try_into()
        .ok()
        .filter(|s: &[f64; 3]| s.iter().all(|v| *v > 0.0))
}

/// A frame's D, C, M and Y steps from M1's unit to v3's. Each channel's
/// shift of `N`, `Δ/span`, is what the print sees as `Δ/span·g` at
/// mid-grey: the neutral part of that becomes D steps, the rest C, M and Y.
fn migrate_steps(lab: &mut Map<String, Value>, span: [f64; 3], bw: bool) {
    let step = |key: &str| lab.get(key).and_then(Value::as_i64).unwrap_or(0) as f64;
    let (d, color) = (
        step("d"),
        if bw {
            [0.0; 3]
        } else {
            [step("c"), step("m"), step("y")]
        },
    );
    let gain = PrintCurve::default().mid_grey_gain();
    let print: [f64; 3] =
        std::array::from_fn(|c| (M1_STEP_DENSITY * d + M1_STEP_COLOR * color[c]) / span[c] * gain);
    let cfg = LabConfig::default();
    let whole = |v: f64, control: LabControl| {
        v.round()
            .clamp(-control.limit() as f64, control.limit() as f64) as i64
    };
    let d = whole(
        print.iter().sum::<f64>() / 3.0 / cfg.step_density as f64,
        LabControl::D,
    );
    lab.insert("d".into(), d.into());
    if !bw {
        for (c, (key, control)) in [
            ("c", LabControl::C),
            ("m", LabControl::M),
            ("y", LabControl::Y),
        ]
        .into_iter()
        .enumerate()
        {
            let rest = print[c] - cfg.step_density as f64 * d as f64;
            lab.insert(
                key.into(),
                whole(rest / cfg.step_color as f64, control).into(),
            );
        }
    }
}

fn migrate_geometry(g: &mut Map<String, Value>) {
    g.remove("k1");
    // Flipped then turned by r is turned by r + 2, then flipped, when r is odd.
    let flipped = g.get("flip").and_then(Value::as_bool) == Some(true);
    if let Some(r) = g
        .get("rotate90")
        .and_then(Value::as_i64)
        .filter(|r| flipped && r.rem_euclid(2) == 1)
    {
        g.insert("rotate90".into(), (r + 2).rem_euclid(4).into());
    }
    if let Some(quad) = g.remove("quad").filter(|q| !q.is_null()) {
        g.insert(
            "corners".into(),
            json!({ "points": quad, "origin": "placed" }),
        );
    }
    if let Some(angle) = g.remove("fineRotate") {
        g.insert("straighten".into(), angle);
    }
}

#[cfg(test)]
mod tests {
    use halid_core::geometry::CornerOrigin;
    use halid_core::lab::LabConfig;
    use halid_core::model::{FrameId, FrameState, ScanFile, VariantFile, SCHEMA_VERSION};
    use halid_core::print::PrintCurve;
    use halid_core::LabCorrection;

    use crate::scan_store::{parse_variant, SCAN_MIGRATIONS};
    use crate::versioned;

    /// A variant file as M1 wrote it.
    const V2_VARIANT: &str = r#"{
      "schemaVersion": 2,
      "variant": { "id": "v-neutral", "name": "neutral", "filmType": "c41" },
      "base": { "mode": "auto", "rgb": [0.842, 0.463, 0.271] },
      "levels": { "mode": "roll", "clipLow": 0.001, "clipHigh": 0.001, "roll": { "lo": [0.02, 0.03, 0.05], "hi": [1.21, 1.38, 1.52] } },
      "strip": { "activeFrame": 14 },
      "frames": {
        "f012": {
          "state": "accepted",
          "lab": { "d": 2, "c": 0, "m": -1, "y": 1, "k": 0 },
          "levels": null,
          "geometry": { "rotate90": 1, "flip": true, "fineRotate": -0.4, "k1": 0.0, "quad": [[112, 96], [5890, 101], [5886, 3930], [108, 3925]] },
          "adjust": { "exposure": 0.0, "temp": 0, "tint": 0, "saturation": 0, "look": "neutral" }
        },
        "f013": {
          "state": "corrected",
          "lab": { "d": -1, "c": 0, "m": 0, "y": 0, "k": 2 },
          "levels": { "lo": [0.1, 0.1, 0.1], "hi": [1.0, 1.0, 1.0] },
          "geometry": { "rotate90": 0, "flip": false, "fineRotate": 0.0, "k1": 0.0, "quad": null },
          "adjust": { "exposure": 0.0, "temp": 0, "tint": 0, "saturation": 0, "look": "neutral" }
        }
      }
    }"#;

    const V2_SCAN: &str = r#"{
      "schemaVersion": 2,
      "scan": { "id": "s-a41b77", "scanDate": "2026-09-02", "scanSetupId": "macro100", "frames": [{ "id": "f012", "file": "DSC_0012.NEF", "index": 12 }] },
      "roll": { "id": "r-81d0e4", "name": "Portra 400 · Aug 2026" }
    }"#;

    #[test]
    fn an_m1_variant_keeps_its_steps_states_levels_and_geometry() {
        let file: VariantFile =
            parse_variant(V2_VARIANT.as_bytes(), "v.json".as_ref(), &|| Ok(false)).unwrap();
        assert_eq!(file.schema_version, SCHEMA_VERSION);
        let v = &file.variant;
        assert_eq!(
            (v.strip.active_frame, v.levels.roll.unwrap().hi[1]),
            (14, 1.38)
        );
        let f12 = v.frame(&FrameId::for_index(12)).unwrap();
        // D+2 M−1 Y+1 in M1's steps, through the roll's levels (below).
        assert_eq!(
            (f12.state, f12.lab),
            (
                FrameState::Accepted,
                LabCorrection {
                    d: 5,
                    c: 1,
                    m: -4,
                    y: 1,
                    ..Default::default()
                }
            )
        );
        let g = &f12.geometry;
        // Flipped, then turned once, in M1: turned three times, then flipped,
        // now; and −0.4° as shown is 0.4° before the flip (v4).
        assert_eq!((g.rotate90, g.flip, g.straighten), (3, true, 0.4));
        let corners = g.corners.unwrap();
        assert_eq!(
            (corners.origin, corners.points[2]),
            (CornerOrigin::Placed, [5886.0, 3930.0])
        );
        assert_eq!(g.crop, None);
        let f13 = v.frame(&FrameId::for_index(13)).unwrap();
        assert_eq!(
            f13.levels.unwrap().lo,
            [0.1; 3],
            "locked levels stay locked"
        );
        assert_eq!(f13.geometry.corners, None, "no quad, no corners");
        assert!(f13.fine_tune.is_zero());
    }

    /// What a frame's D, C, M and Y steps do to mid-grey on the print, per
    /// channel: M1's through its levels' spans, v3's as they are (§5.2).
    fn m1_print(lab: [i64; 4], span: [f64; 3]) -> [f64; 3] {
        let gain = PrintCurve::default().mid_grey_gain();
        std::array::from_fn(|c| (0.05 * lab[0] as f64 + 0.025 * lab[1 + c] as f64) / span[c] * gain)
    }

    fn v3_print(lab: LabCorrection) -> [f64; 3] {
        let cfg = LabConfig::default();
        [lab.c, lab.m, lab.y]
            .map(|k| (cfg.step_density * lab.d as f32 + cfg.step_color * k as f32) as f64)
    }

    #[test]
    fn m1_steps_become_v3_steps_that_look_the_same_to_half_a_step() {
        let file: VariantFile =
            parse_variant(V2_VARIANT.as_bytes(), "v.json".as_ref(), &|| Ok(false)).unwrap();
        let v = &file.variant;
        // f012 rendered with the roll's levels; f013 with its own, locked.
        let roll = [1.21 - 0.02, 1.38 - 0.03, 1.52 - 0.05];
        for (index, m1, span) in [(12, [2, 0, -1, 1], roll), (13, [-1, 0, 0, 0], [0.9; 3])] {
            let lab = v.frame(&FrameId::for_index(index)).unwrap().lab;
            let (before, after) = (m1_print(m1, span), v3_print(lab));
            for c in 0..3 {
                assert!(
                    (before[c] - after[c]).abs()
                        <= 0.5 * LabConfig::default().step_color as f64 + 1e-6,
                    "f{index:03}, channel {c}: {before:?} → {after:?} ({lab:?})"
                );
            }
        }
        assert_eq!(
            v.frame(&FrameId::for_index(13)).unwrap().lab.k,
            2,
            "K keeps its unit"
        );
    }

    #[test]
    fn a_bw_roll_converts_d_only_and_steps_without_levels_stay() {
        // The user's test roll as M1 saved it: holder in its levels, so a wide span.
        let v2 = r#"{
          "schemaVersion": 2,
          "variant": { "id": "default", "name": "default", "filmType": "bw" },
          "base": { "mode": "auto", "rgb": [0.104, 0.15, 0.06] },
          "levels": { "mode": "roll", "clipLow": 0.001, "clipHigh": 0.001, "roll": { "lo": [-0.0097, -0.0097, -0.0097], "hi": [2.4157, 2.4157, 2.4157] } },
          "frames": {
            "f001": { "state": "corrected", "lab": { "d": -13, "c": 0, "m": 0, "y": 0, "k": 0 }, "levels": null },
            "f002": { "state": "corrected", "lab": { "d": -6, "c": 0, "m": 0, "y": 0, "k": 0 }, "levels": null }
          }
        }"#;
        let file: VariantFile =
            parse_variant(v2.as_bytes(), "v.json".as_ref(), &|| Ok(false)).unwrap();
        let d = |i| file.variant.frame(&FrameId::for_index(i)).unwrap().lab.d;
        assert_eq!((d(1), d(2)), (-17, -8));
        // No levels saved: nothing to convert through.
        let mut v: serde_json::Value = serde_json::from_str(v2).unwrap();
        v["levels"]["roll"] = serde_json::Value::Null;
        let out = super::variant_v2_to_v3(v).unwrap();
        assert_eq!(out["frames"]["f001"]["lab"]["d"], -13);
    }

    #[test]
    fn an_m1_scan_file_reads_with_no_setup_copy() {
        let file: ScanFile = versioned::parse(
            V2_SCAN.as_bytes(),
            "scan.json".as_ref(),
            SCAN_MIGRATIONS,
            SCHEMA_VERSION,
        )
        .unwrap();
        assert_eq!(
            (
                file.schema_version,
                file.scan.scan_setup_id.as_deref(),
                file.scan.setup.as_ref()
            ),
            (SCHEMA_VERSION, Some("macro100"), None)
        );
    }

    #[test]
    fn a_flipped_frame_turned_an_odd_number_of_times_gains_a_half_turn() {
        for (r, flip, want) in [
            (0, true, 0),
            (1, true, 3),
            (2, true, 2),
            (3, true, 1),
            (1, false, 1),
            (3, false, 3),
        ] {
            let mut g = serde_json::json!({ "rotate90": r, "flip": flip })
                .as_object()
                .unwrap()
                .clone();
            super::migrate_geometry(&mut g);
            assert_eq!(g["rotate90"], want, "rotate90 {r}, flip {flip}");
        }
    }

    #[test]
    fn the_migration_drops_what_v3_doesnt_have() {
        let v: serde_json::Value = serde_json::from_str(V2_VARIANT).unwrap();
        let out = super::variant_v2_to_v3(v).unwrap();
        let f12 = &out["frames"]["f012"];
        assert!(f12.get("adjust").is_none());
        for gone in ["quad", "fineRotate", "k1"] {
            assert!(f12["geometry"].get(gone).is_none(), "{gone}");
        }
    }
}
