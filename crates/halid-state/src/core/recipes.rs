//! The recipe library (FR-ADJ-06): each variant keeps its own copy, so a change here changes none.

use halid_core::model::{
    FilmType, FrameEdit, FrameId, FrameState, Recipe, ScanId, Stock, Variant, VariantId,
    VariantLook,
};
use halid_core::{LabControl, LabCorrection};

use super::{not_found, Core, Record, Result, Tx};
use crate::contract::*;
use crate::names;

/// Frames with the recipe's steps as their own, as the one it was saved from, cleared: it gives them.
fn given_twice(v: &Variant, recipe: LabCorrection, film: FilmType) -> Vec<(FrameId, FrameEdit)> {
    let active = || LabControl::ALL.into_iter().filter(|c| c.is_active(film));
    if active().all(|c| recipe.get(c) == 0) {
        return Vec::new();
    }
    v.frames
        .iter()
        .filter(|(_, f)| active().all(|c| f.lab.get(c) == recipe.get(c)))
        .map(|(id, f)| {
            let mut f = f.clone();
            for c in active() {
                f.lab.set(c, 0);
            }
            if matches!(f.state, FrameState::Auto | FrameState::Corrected) {
                f.state = f.open_state();
            }
            (id.clone(), f)
        })
        .collect()
}

impl Core {
    pub(super) fn recipes_event(&self) -> Event {
        Event::Recipes {
            recipes: self.recipes.clone(),
            by_stock: self.recipe_by_stock.clone(),
        }
    }

    fn recipe_index(&self, name: &str) -> Result<usize> {
        self.recipes
            .iter()
            .position(|r| r.name == name)
            .ok_or_else(|| not_found(Thing::Recipe, name))
    }

    fn recipes_changed(&mut self, tx: &mut Tx) {
        tx.dirty.insert(DocRef::Recipes);
    }

    fn name_free(&self, name: &str, but: Option<usize>) -> Result<()> {
        match self.recipes.iter().position(|r| r.name == name) {
            Some(i) if Some(i) != but => Err(CommandError::NameTaken {
                name: name.to_owned(),
            }),
            _ => Ok(()),
        }
    }

    /// A B&W frame keeps the C, M, Y and S it had on C-41 (FR-LAB-13), unseen: a recipe takes none.
    fn steps_of(&self, frame: &FrameId) -> Result<LabCorrection> {
        let (_, _, v) = self.opened()?;
        let lab = v
            .frame(frame)
            .ok_or_else(|| not_found(Thing::Frame, frame))?
            .lab;
        let mut steps = LabCorrection::default();
        for c in LabControl::ALL {
            if c.is_active(v.meta.film_type) {
                steps.set(c, lab.get(c));
            }
        }
        Ok(steps)
    }

    pub(super) fn create_recipe(
        &mut self,
        name: &str,
        from: &FrameId,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let base = names::given(name)?;
        let steps = self.steps_of(from)?;
        let name = names::numbered(&base, |n| self.name_free(n, None).is_err());
        let recipe = Recipe { name, steps };
        self.recipes.push(recipe.clone());
        self.recipes_changed(tx);
        Ok(Reply::Recipe { recipe })
    }

    pub(super) fn update_recipe(
        &mut self,
        name: &str,
        patch: RecipePatch,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let i = self.recipe_index(name)?;
        let mut r = self.recipes[i].clone();
        if let Some(new) = patch.name {
            let new = names::given(&new)?;
            self.name_free(&new, Some(i))?;
            r.name = new;
        }
        if let Some(frame) = patch.from {
            r.steps = self.steps_of(&frame)?;
        }
        if r == self.recipes[i] {
            return Ok(Reply::Done);
        }
        for used in self
            .recipe_by_stock
            .values_mut()
            .filter(|used| used.as_str() == name)
        {
            used.clone_from(&r.name);
        }
        self.recipes[i] = r;
        self.recipes_changed(tx);
        Ok(Reply::Done)
    }

    pub(super) fn delete_recipe(&mut self, name: &str, tx: &mut Tx) -> Result<Reply> {
        let i = self.recipe_index(name)?;
        self.recipes.remove(i);
        self.recipe_by_stock.retain(|_, used| used != name);
        self.recipes_changed(tx);
        Ok(Reply::Done)
    }

    pub(super) fn recipe(&self, name: Option<&str>) -> Result<Option<Recipe>> {
        name.map(|n| self.recipe_index(n).map(|i| self.recipes[i].clone()))
            .transpose()
    }

    pub(super) fn set_variant_recipe(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        name: Option<&str>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        self.ensure_online(scan)?;
        let recipe = self.recipe(name)?;
        let v = self
            .docs(scan)?
            .variant(variant)
            .ok_or_else(|| not_found(Thing::Variant, variant))?;
        let look = VariantLook { recipe, ..v.look() };
        let twice = match &look.recipe {
            Some(r) if look != v.look() => given_twice(v, r.steps, look.film_type),
            _ => Vec::new(),
        };
        let stock = self
            .scan_entry(scan)
            .and_then(|(r, _)| r.meta.stock.clone());
        self.change_variant(scan, variant, look, None, tx);
        self.change_frames(scan, variant, twice, Record::WithLatest, tx);
        self.recipe_used(stock.as_ref(), name, tx);
        self.variant_view(scan, variant)
            .map(|variant| Reply::Variant {
                variant: Box::new(variant),
            })
    }

    /// What the next import of this stock starts with.
    pub(super) fn recipe_used(&mut self, stock: Option<&Stock>, name: Option<&str>, tx: &mut Tx) {
        let Some(stock) = stock else { return };
        let was = match name {
            Some(n) => self.recipe_by_stock.insert(stock.id.clone(), n.to_owned()),
            None => self.recipe_by_stock.remove(&stock.id),
        };
        if was.as_deref() != name {
            self.recipes_changed(tx);
        }
    }
}
