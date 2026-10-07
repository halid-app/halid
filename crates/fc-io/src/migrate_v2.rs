//! Migrating a scan folder's files from schema v2 (M1) to v3 (M2, §9.6).
//!
//! Unlike v1→v2, each file migrates on its own, as raw JSON, through
//! [`crate::scan_store::SCAN_MIGRATIONS`] and
//! [`crate::scan_store::VARIANT_MIGRATIONS`].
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

use serde_json::{json, Map, Value};

/// `scan.json`, v2 → v3.
pub(crate) fn scan_v2_to_v3(mut file: Value) -> Result<Value, String> {
    set_version(&mut file, 3)?;
    Ok(file)
}

/// `variants/<id>.json`, v2 → v3.
pub(crate) fn variant_v2_to_v3(mut file: Value) -> Result<Value, String> {
    if let Some(frames) = file.get_mut("frames").and_then(Value::as_object_mut) {
        for frame in frames.values_mut() {
            let Some(frame) = frame.as_object_mut() else { return Err("a frame is not an object".into()) };
            frame.remove("adjust");
            if let Some(geometry) = frame.get_mut("geometry").and_then(Value::as_object_mut) {
                migrate_geometry(geometry);
            }
        }
    }
    set_version(&mut file, 3)?;
    Ok(file)
}

fn migrate_geometry(g: &mut Map<String, Value>) {
    g.remove("k1");
    if let Some(quad) = g.remove("quad").filter(|q| !q.is_null()) {
        g.insert("corners".into(), json!({ "points": quad, "origin": "placed" }));
    }
    if let Some(angle) = g.remove("fineRotate") {
        g.insert("straighten".into(), angle);
    }
}

fn set_version(file: &mut Value, version: u64) -> Result<(), String> {
    let Some(obj) = file.as_object_mut() else { return Err("not a JSON object".into()) };
    obj.insert("schemaVersion".into(), version.into());
    Ok(())
}

#[cfg(test)]
mod tests {
    use fc_core::geometry::CornerOrigin;
    use fc_core::model::{FrameId, FrameState, ScanFile, VariantFile, SCHEMA_VERSION};
    use fc_core::LabCorrection;

    use crate::scan_store::{SCAN_MIGRATIONS, VARIANT_MIGRATIONS};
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
        let file: VariantFile = versioned::parse(V2_VARIANT.as_bytes(), "v.json".as_ref(), VARIANT_MIGRATIONS, SCHEMA_VERSION).unwrap();
        assert_eq!(file.schema_version, 3);
        let v = &file.variant;
        assert_eq!((v.strip.active_frame, v.levels.roll.unwrap().hi[1]), (14, 1.38));
        let f12 = v.frame(&FrameId::for_index(12)).unwrap();
        assert_eq!((f12.state, f12.lab), (FrameState::Accepted, LabCorrection { d: 2, m: -1, y: 1, ..Default::default() }));
        let g = &f12.geometry;
        assert_eq!((g.rotate90, g.flip, g.straighten), (1, true, -0.4));
        let corners = g.corners.unwrap();
        assert_eq!((corners.origin, corners.points[2]), (CornerOrigin::Placed, [5886.0, 3930.0]));
        assert_eq!((g.crop, g.orientation), (None, None));
        let f13 = v.frame(&FrameId::for_index(13)).unwrap();
        assert_eq!(f13.levels.unwrap().lo, [0.1; 3], "locked levels stay locked");
        assert_eq!(f13.geometry.corners, None, "no quad, no corners");
        assert!(f13.fine_tune.is_zero());
    }

    #[test]
    fn an_m1_scan_file_reads_with_no_setup_copy() {
        let file: ScanFile = versioned::parse(V2_SCAN.as_bytes(), "scan.json".as_ref(), SCAN_MIGRATIONS, SCHEMA_VERSION).unwrap();
        assert_eq!((file.schema_version, file.scan.scan_setup_id.as_deref(), file.scan.setup.as_ref()), (3, Some("macro100"), None));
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
