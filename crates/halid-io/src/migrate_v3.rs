//! Migrating a scan folder's files from schema v3 (M2) to v4 (M3, §9.6).
//!
//! * `scan.json` doesn't change.
//! * A frame's straighten is kept in its own orientation, before the flip,
//!   like its quarter turns, so a flip (the frame's, or its scan's mirror)
//!   mirrors the frame and never tilts it. v3 kept it as shown: a frame
//!   whose output was flipped has it negated. Whether its scan is mirrored
//!   is in the scan's `scan.json`, so this step takes it from there
//!   ([`crate::scan_store::parse_variant`]).

use serde_json::Value;

/// `variants/<id>.json`, v3 → v4, for a scan whose copy of its setup is
/// `mirrored` or not.
pub(crate) fn variant_v3_to_v4(mut file: Value, mirrored: bool) -> Result<Value, String> {
    if let Some(frames) = file.get_mut("frames").and_then(Value::as_object_mut) {
        for frame in frames.values_mut() {
            let Some(g) = frame.get_mut("geometry").and_then(Value::as_object_mut) else {
                continue;
            };
            let flipped = (g.get("flip").and_then(Value::as_bool) == Some(true)) != mirrored;
            if let Some(degrees) = g
                .get("straighten")
                .and_then(Value::as_f64)
                .filter(|d| flipped && *d != 0.0)
            {
                g.insert("straighten".into(), (-degrees).into());
            }
        }
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use halid_core::model::{FrameId, VariantId, SCHEMA_VERSION};

    use crate::scan_store::{parse_variant, ScanStore};

    /// A variant file as M2 wrote it: one frame flipped, one not, both
    /// straightened.
    const V3_VARIANT: &str = r#"{
      "schemaVersion": 3,
      "variant": { "id": "default", "name": "default", "filmType": "c41" },
      "base": { "mode": "auto" },
      "levels": { "mode": "roll", "clipLow": 0.001, "clipHigh": 0.001 },
      "strip": { "activeFrame": 1 },
      "frames": {
        "f001": { "state": "corrected", "geometry": { "straighten": 1.5, "rotate90": 1, "flip": true } },
        "f002": { "state": "corrected", "geometry": { "straighten": -0.4, "rotate90": 0, "flip": false } },
        "f003": { "state": "auto" }
      }
    }"#;

    fn straightens(mirrored: bool) -> [f32; 3] {
        let file = parse_variant(V3_VARIANT.as_bytes(), Path::new("default.json"), &|| {
            Ok(mirrored)
        })
        .unwrap();
        assert_eq!(file.schema_version, SCHEMA_VERSION);
        ["f001", "f002", "f003"].map(|id| {
            file.variant
                .frame(&FrameId::from(id))
                .unwrap()
                .geometry
                .straighten
        })
    }

    #[test]
    fn a_flipped_frame_keeps_its_straighten_before_the_flip() {
        // As shown, f001 turned 1.5° clockwise: before its flip, −1.5°.
        assert_eq!(straightens(false), [-1.5, -0.4, 0.0]);
        // On a mirrored scan the output of f002 was flipped, not f001's.
        assert_eq!(straightens(true), [1.5, 0.4, 0.0]);
    }

    #[test]
    fn a_variant_takes_its_scans_mirror_from_scan_json() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join(".halid");
        std::fs::create_dir_all(state.join("variants")).unwrap();
        std::fs::write(
            state.join("scan.json"),
            r#"{ "schemaVersion": 3, "scan": { "setup": { "mirrored": true } } }"#,
        )
        .unwrap();
        std::fs::write(state.join("variants/default.json"), V3_VARIANT).unwrap();
        let v = ScanStore::new(dir.path(), None)
            .load_variant(&VariantId::first())
            .unwrap()
            .unwrap();
        assert_eq!(
            v.frame(&FrameId::from("f002")).unwrap().geometry.straighten,
            0.4
        );
    }

    #[test]
    fn the_scan_is_read_only_when_a_variant_needs_it() {
        let v4 = V3_VARIANT.replace(r#""schemaVersion": 3"#, r#""schemaVersion": 4"#);
        parse_variant(v4.as_bytes(), Path::new("default.json"), &|| {
            panic!("not needed")
        })
        .unwrap();
    }
}
