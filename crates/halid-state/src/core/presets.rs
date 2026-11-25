//! Export presets (FR-EXP-08).

use halid_core::model::{ExportPreset, Preferences};

use super::{not_found, Core, Result, Tx};
use crate::contract::*;
use crate::names;

impl Core {
    pub(super) fn presets_event(&self) -> Event {
        let changed = self
            .chosen_preset()
            .is_some_and(|p| p.settings != self.prefs.export);
        Event::ExportPresets {
            presets: self.export_presets.clone(),
            changed,
        }
    }

    fn chosen_preset(&self) -> Option<&ExportPreset> {
        let name = self.prefs.export_preset.as_deref()?;
        self.export_presets.iter().find(|p| p.name == name)
    }

    fn preset_index(&self, name: &str) -> Result<usize> {
        self.export_presets
            .iter()
            .position(|p| p.name == name)
            .ok_or_else(|| not_found(Thing::ExportPreset, name))
    }

    fn presets_changed(&mut self, tx: &mut Tx) {
        tx.dirty.insert(DocRef::ExportPresets);
        tx.presets = true;
    }

    fn mark_chosen(&mut self, name: Option<String>, tx: &mut Tx) {
        let preferences = Preferences {
            export_preset: name,
            ..self.prefs.clone()
        };
        self.set_preferences(preferences, tx);
    }

    pub(super) fn create_preset(&mut self, name: &str, tx: &mut Tx) -> Result<Reply> {
        let base = names::given(name)?;
        let name = names::numbered(&base, |n| self.export_presets.iter().any(|p| p.name == n));
        let preset = ExportPreset {
            name: name.clone(),
            settings: self.prefs.export.clone(),
        };
        self.export_presets.push(preset.clone());
        self.presets_changed(tx);
        self.mark_chosen(Some(name), tx);
        Ok(Reply::ExportPreset { preset })
    }

    pub(super) fn rename_preset(&mut self, name: &str, to: &str, tx: &mut Tx) -> Result<Reply> {
        let i = self.preset_index(name)?;
        let to = names::given(to)?;
        if to == name {
            return Ok(Reply::Done);
        }
        if self.export_presets.iter().any(|p| p.name == to) {
            return Err(CommandError::NameTaken { name: to });
        }
        self.export_presets[i].name.clone_from(&to);
        self.presets_changed(tx);
        if self.prefs.export_preset.as_deref() == Some(name) {
            self.mark_chosen(Some(to), tx);
        }
        Ok(Reply::Done)
    }

    pub(super) fn save_preset(&mut self, name: &str, tx: &mut Tx) -> Result<Reply> {
        let i = self.preset_index(name)?;
        if self.export_presets[i].settings != self.prefs.export {
            self.export_presets[i].settings = self.prefs.export.clone();
            self.presets_changed(tx);
        }
        self.mark_chosen(Some(name.to_owned()), tx);
        Ok(Reply::Done)
    }

    pub(super) fn delete_preset(&mut self, name: &str, tx: &mut Tx) -> Result<Reply> {
        let i = self.preset_index(name)?;
        self.export_presets.remove(i);
        self.presets_changed(tx);
        if self.prefs.export_preset.as_deref() == Some(name) {
            self.mark_chosen(None, tx);
        }
        Ok(Reply::Done)
    }

    pub(super) fn choose_preset(&mut self, name: Option<&str>, tx: &mut Tx) -> Result<Reply> {
        let preferences = match name {
            Some(n) => {
                let preset = &self.export_presets[self.preset_index(n)?];
                Preferences {
                    export: preset.settings.clone(),
                    export_preset: Some(preset.name.clone()),
                    ..self.prefs.clone()
                }
            }
            None => Preferences {
                export_preset: None,
                ..self.prefs.clone()
            },
        };
        self.set_preferences(preferences, tx);
        Ok(Reply::Done)
    }
}
