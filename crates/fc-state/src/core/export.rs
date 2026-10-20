//! Exporting a variant (§6.9, §9.3): its plan, which the export dialog
//! shows, and what a frame's file name is made from.
//!
//! Whether the destination can be written to is the shell's to find out: it
//! checks the folder [`Core::needs`] names before the command, as it loads
//! the scans a command needs, and reports [`Fact::DestinationChecked`].

use std::path::PathBuf;

use fc_core::model::{Destination, FilmType, FrameId, FrameState, ScanId, VariantId};

use super::{not_found, Core, Result};
use crate::contract::*;
use crate::export::{self, ExportBlock, ExportPlan, ExportScope};
use crate::template::{self, Naming, Template};

impl Core {
    /// What a frame's file name is made from (FR-EXP-04): its roll, its
    /// scan's number in the roll, the variant and the frame; `n` is its
    /// place in the export.
    pub(super) fn naming(&self, scan: &ScanId, variant: &VariantId, frame: &FrameId, n: u32) -> Option<Naming> {
        let (roll, number) = self.rolls.iter().find_map(|r| r.scans.iter().position(|s| &s.id == scan).map(|i| (r, i as u32 + 1)))?;
        let docs = self.docs.get(scan)?;
        let v = docs.variants.iter().find(|v| &v.meta.id == variant)?;
        let f = docs.file.scan.frames.iter().find(|f| &f.id == frame)?;
        Some(Naming {
            roll: roll.meta.name.clone(),
            stock: roll.meta.stock.as_ref().map(|s| s.name.clone()),
            scan: number,
            variant: v.meta.name.clone(),
            frame: f.index,
            n,
            shot_date: roll.meta.shot.start,
            scan_date: docs.file.scan.scan_date,
            file: f.file.clone(),
        })
    }

    /// Where a scan's export goes (FR-EXP-10): a folder `export` in the
    /// scan's folder, or the folder chosen; none while none is chosen.
    pub(super) fn export_destination(&self, scan: &ScanId) -> Option<PathBuf> {
        let export = &self.prefs.export;
        match export.destination {
            Destination::Beside => self.folder(scan).map(|f| f.join("export")),
            Destination::Folder => export.folder.as_ref().map(PathBuf::from),
        }
    }

    /// The frames of a loaded variant and their states, in order.
    fn states(&self, scan: &ScanId, variant: &VariantId) -> Result<Vec<(FrameId, FrameState)>> {
        let docs = self.docs(scan)?;
        let v = docs.variants.iter().find(|v| &v.meta.id == variant).ok_or_else(|| not_found(Thing::Variant, variant))?;
        Ok(docs.file.scan.frames.iter().map(|f| (f.id.clone(), v.frame(&f.id).expect("conformed").state)).collect())
    }

    /// The file names of these frames, by the template, in order (folders
    /// and extension included); clashes numbered.
    pub(super) fn file_names(&self, scan: &ScanId, variant: &VariantId, frames: &[FrameId]) -> std::result::Result<Vec<String>, template::TemplateError> {
        let export = &self.prefs.export;
        let template = Template::parse(&export.template)?;
        let names = frames
            .iter()
            .enumerate()
            .map(|(i, frame)| {
                let naming = self.naming(scan, variant, frame, i as u32 + 1).expect("a frame of a loaded variant");
                template.render(&naming)
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(template::without_clashes(names).into_iter().map(|n| format!("{n}.{}", export.format.extension())).collect())
    }

    /// What exporting the whole roll, or one frame, would do (`plan_export`):
    /// the guard's offers (FR-LAB-12), the destination and the file names,
    /// or what stops it.
    pub(super) fn plan_export(&self, scan: &ScanId, variant: &VariantId, scope: &ExportScope) -> Result<ExportPlan> {
        let roll = self.roll_of(scan)?;
        // Offline, and never read: there's nothing to plan from.
        if self.offline.contains(scan) && !self.docs.contains_key(scan) {
            return Err(CommandError::Offline { scan: scan.clone() });
        }
        let entry = &self.rolls[self.roll_index(&roll)?];
        let scan_number = entry.scans.iter().position(|s| &s.id == scan).map_or(1, |i| i as u32 + 1);
        let states = self.states(scan, variant)?;
        if let ExportScope::Frame { frame } = scope {
            if !states.iter().any(|(f, _)| f == frame) {
                return Err(not_found(Thing::Frame, frame));
            }
        }
        let docs = self.docs(scan)?;
        let v = docs.variants.iter().find(|v| &v.meta.id == variant).expect("found above");
        let numbers = |want: FrameState| -> Vec<u32> {
            docs.file.scan.frames.iter().zip(&states).filter(|(_, (_, s))| *s == want).map(|(f, _)| f.index).collect()
        };
        let (offers, note) = export::offers(&states, scope);
        let destination = self.export_destination(scan);
        let look = v.look();
        let names = match offers.first() {
            Some(main) => self.file_names(scan, variant, &export::frames_of(&main.offer, &states)),
            None => Template::parse(&self.prefs.export.template).map(|_| Vec::new()),
        };
        let blocked = if self.offline.contains(scan) {
            Some(ExportBlock::Offline)
        } else if look.base.rgb.is_none() || (look.levels.mode == fc_core::model::LevelsMode::Roll && look.levels.roll.is_none()) {
            Some(ExportBlock::NotAnalysed)
        } else if let Err(error) = &names {
            Some(ExportBlock::Template { error: error.clone() })
        } else {
            match &destination {
                None => Some(ExportBlock::NoFolder),
                Some(folder) if self.writable.get(folder) == Some(&false) => Some(ExportBlock::NotWritable { folder: folder.clone() }),
                Some(_) => None,
            }
        };
        Ok(ExportPlan {
            roll,
            scan: scan.clone(),
            scan_number,
            variant: variant.clone(),
            variant_name: v.meta.name.clone(),
            pick: entry.pick.as_ref().is_some_and(|p| &p.scan == scan && &p.variant == variant),
            accepted: numbers(FrameState::Accepted),
            corrected: numbers(FrameState::Corrected),
            auto: numbers(FrameState::Auto),
            skipped: numbers(FrameState::Skipped),
            offers,
            note,
            settings: self.prefs.export.clone(),
            greyscale: v.meta.film_type == FilmType::Bw,
            destination,
            names: names.unwrap_or_default(),
            blocked,
        })
    }
}
