//! Exporting a variant (§6.9, §9.3): its plan, which the export dialog
//! shows, and what a frame's file name is made from.
//!
//! Whether the destination can be written to is the shell's to find out: it
//! checks the folder [`Core::needs`] names before the command, as it loads
//! the scans a command needs, and reports [`Fact::DestinationChecked`].

use std::path::PathBuf;

use halid_core::model::{Destination, FilmType, FrameId, FrameState, ScanId, VariantId};

use super::{not_found, Core, Rendering, Result, Tx};
use crate::contract::*;
use crate::export::{self, ExportBlock, ExportOffer, ExportPlan, ExportScope};
use crate::jobs::{ExportFrame, ExportJob, JobTitle, Next};
use crate::template::{self, NamePreview, Naming, Template};

impl Core {
    /// What a frame's file name is made from (FR-EXP-04): its roll, its
    /// scan's number in the roll, the variant and the frame; `n` is its
    /// place in the export.
    pub(super) fn naming(
        &self,
        scan: &ScanId,
        variant: &VariantId,
        frame: &FrameId,
        n: u32,
    ) -> Option<Naming> {
        let (roll, number) = self.rolls.iter().find_map(|r| {
            r.scans
                .iter()
                .position(|s| &s.id == scan)
                .map(|i| (r, i as u32 + 1))
        })?;
        let docs = self.docs.get(scan)?;
        let v = docs.variant(variant)?;
        let f = docs.file.scan.frame(frame)?;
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

    /// A frame's file name, as the file name field shows it, with where it
    /// goes.
    pub(super) fn name_preview(
        &self,
        scan: &ScanId,
        variant: &VariantId,
        frame: &FrameId,
    ) -> Option<NamePreview> {
        let naming = self.naming(scan, variant, frame, 1)?;
        let export = &self.prefs.export;
        let mut preview = template::preview(&export.template, &naming, export.format.extension());
        preview.destination = self.export_destination(scan);
        preview.writable = preview
            .destination
            .as_ref()
            .and_then(|d| self.writable.get(d).copied());
        Some(preview)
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
        let v = docs
            .variant(variant)
            .ok_or_else(|| not_found(Thing::Variant, variant))?;
        Ok(docs
            .edits(v)
            .map(|(f, edit)| (f.id.clone(), edit.state))
            .collect())
    }

    /// The file names of these frames, by the template, in order (folders
    /// and extension included); clashes numbered.
    pub(super) fn file_names(
        &self,
        scan: &ScanId,
        variant: &VariantId,
        frames: &[FrameId],
    ) -> std::result::Result<Vec<String>, template::TemplateError> {
        let export = &self.prefs.export;
        let template = Template::parse(&export.template)?;
        let names = frames
            .iter()
            .enumerate()
            .map(|(i, frame)| {
                let naming = self
                    .naming(scan, variant, frame, i as u32 + 1)
                    .expect("a frame of a loaded variant");
                template.render(&naming)
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(template::without_clashes(names)
            .into_iter()
            .map(|n| format!("{n}.{}", export.format.extension()))
            .collect())
    }

    /// What exporting the whole roll, or some of its frames, would do (`plan_export`):
    /// the guard's offers (FR-LAB-12), the destination and the file names,
    /// or what stops it.
    pub(super) fn plan_export(
        &self,
        scan: &ScanId,
        variant: &VariantId,
        scope: &ExportScope,
    ) -> Result<ExportPlan> {
        let roll = self.roll_of(scan)?;
        // Offline, and never read: there's nothing to plan from.
        if self.offline.contains(scan) && !self.docs.contains_key(scan) {
            return Err(CommandError::Offline { scan: scan.clone() });
        }
        let entry = &self.rolls[self.roll_index(&roll)?];
        let scan_number = entry
            .scans
            .iter()
            .position(|s| &s.id == scan)
            .map_or(1, |i| i as u32 + 1);
        let states = self.states(scan, variant)?;
        if let ExportScope::Frame { frame } = scope {
            if !states.iter().any(|(f, _)| f == frame) {
                return Err(not_found(Thing::Frame, frame));
            }
        }
        let docs = self.docs(scan)?;
        let v = docs.variant(variant).expect("found above");
        let numbers = |want: FrameState| -> Vec<u32> {
            docs.file
                .scan
                .frames
                .iter()
                .zip(&states)
                .filter(|(_, (_, s))| *s == want)
                .map(|(f, _)| f.index)
                .collect()
        };
        let (offers, note) = export::offers(&states, scope);
        let destination = self.export_destination(scan);
        let look = v.look();
        let frames = offers
            .first()
            .map(|main| export::frames_of(&main.offer, &states))
            .unwrap_or_default();
        let names = match offers.first() {
            Some(_) => self.file_names(scan, variant, &frames),
            None => Template::parse(&self.prefs.export.template).map(|_| Vec::new()),
        };
        // Nothing to export: the roll's first frame shows the name.
        let preview = frames
            .first()
            .or(states.first().map(|(f, _)| f))
            .and_then(|f| self.name_preview(scan, variant, f));
        let blocked = if self.offline.contains(scan) {
            Some(ExportBlock::Offline)
        } else if look.base.rgb.is_none()
            || (look.levels.mode == halid_core::model::LevelsMode::Roll
                && look.levels.roll.is_none())
        {
            Some(ExportBlock::NotAnalysed)
        } else if let Err(error) = &names {
            Some(ExportBlock::Template {
                error: error.clone(),
            })
        } else {
            match &destination {
                None => Some(ExportBlock::NoFolder),
                Some(folder) if self.writable.get(folder) == Some(&false) => {
                    Some(ExportBlock::NotWritable {
                        folder: folder.clone(),
                    })
                }
                Some(_) => None,
            }
        };
        Ok(ExportPlan {
            roll,
            scan: scan.clone(),
            scan_number,
            variant: variant.clone(),
            variant_name: v.meta.name.clone(),
            pick: entry
                .pick
                .as_ref()
                .is_some_and(|p| &p.scan == scan && &p.variant == variant),
            scope: scope.clone(),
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
            preview,
            blocked,
        })
    }

    /// Export an offer of a variant's plan (FR-EXP-05): the job takes its
    /// frames, their names, what renders each and the settings now, and
    /// waits its turn.
    pub(super) fn export(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        offer: ExportOffer,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let scope = match &offer {
            ExportOffer::Frame { frame } => ExportScope::Frame {
                frame: frame.clone(),
            },
            ExportOffer::Frames { frames } => ExportScope::Frames {
                frames: frames.clone(),
            },
            ExportOffer::Accepted | ExportOffer::All => ExportScope::Roll,
        };
        let plan = self.plan_export(scan, variant, &scope)?;
        if let Some(block) = plan.blocked {
            return Err(CommandError::ExportBlocked { block });
        }
        if !plan.offers.iter().any(|o| o.offer == offer) {
            return Err(CommandError::NothingToExport);
        }
        let ids = export::frames_of(&offer, &self.states(scan, variant)?);
        let names =
            self.file_names(scan, variant, &ids)
                .map_err(|error| CommandError::ExportBlocked {
                    block: ExportBlock::Template { error },
                })?;
        let Some(Rendering {
            source,
            look,
            lab,
            frames,
        }) = self.rendering(scan, variant, &ids.iter().cloned().collect())
        else {
            return Err(not_found(Thing::Variant, variant));
        };
        // Both in frame order.
        let frames: Vec<ExportFrame> = frames
            .into_iter()
            .zip(names)
            .map(|(render, name)| ExportFrame { render, name })
            .collect();
        let destination = plan
            .destination
            .expect("an export that isn't blocked has a destination");
        let entry = &self.rolls[self.roll_index(&plan.roll)?];
        let title = JobTitle {
            roll: plan.roll.clone(),
            roll_name: entry.meta.name.clone(),
            scan_number: plan.scan_number,
            variant_name: plan.variant_name.clone(),
            destination: destination.clone(),
            settings: plan.settings.clone(),
            greyscale: plan.greyscale,
        };
        let effect = ExportJob {
            job: 0,
            source,
            look,
            lab,
            destination,
            output: plan.settings.output(),
            if_exists: plan.settings.if_exists,
            roll: plan.settings.metadata.then(|| entry.meta.clone()),
            frames,
        };
        let (job, next) = self.exports.add(title, effect);
        self.queue_changed(next, tx);
        Ok(Reply::ExportStarted { job })
    }

    /// Carry out what the queue decided, and show it.
    pub(super) fn queue_changed(&mut self, next: Next, tx: &mut Tx) {
        tx.effects.extend(
            next.cancel
                .into_iter()
                .map(|job| Effect::CancelExport { job }),
        );
        tx.effects
            .extend(next.start.map(|job| Effect::Export { job: Box::new(job) }));
        tx.events.push(Event::Exports {
            jobs: self.exports.views(),
        });
    }
}
