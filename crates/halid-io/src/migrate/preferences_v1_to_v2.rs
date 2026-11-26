use serde_json::Value;

/// v1's step sizes were negative density, with no roll to convert through: they go (§9.6).
pub(crate) fn preferences_v1_to_v2(mut file: Value) -> Result<Value, String> {
    if let Some(lab) = file
        .get_mut("preferences")
        .and_then(|p| p.get_mut("lab"))
        .and_then(Value::as_object_mut)
    {
        lab.remove("stepDensity");
        lab.remove("stepColor");
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use halid_core::model::PreferencesFile;

    use crate::library_store::{load, AppFile};

    #[test]
    fn version_1_step_sizes_take_the_new_defaults_and_the_rest_stays() {
        let dir = tempfile::tempdir().unwrap();
        let v1 = r#"{ "schemaVersion": 1, "preferences": { "lab": { "stepDensity": 0.04, "stepColor": 0.005, "stepContrast": 1.1 }, "keys": "numpad" } }"#;
        std::fs::write(dir.path().join(PreferencesFile::NAME), v1).unwrap();
        let p = load::<PreferencesFile>(dir.path())
            .unwrap()
            .value
            .preferences;
        assert_eq!(
            (p.lab.step_density, p.lab.step_color),
            (0.05, 0.02),
            "negative density meant something else"
        );
        assert_eq!(
            (p.lab.step_contrast, p.keys),
            (1.1, halid_core::model::KeyPreset::Numpad)
        );
    }
}
