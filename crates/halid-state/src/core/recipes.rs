//! The recipe library (FR-ADJ-06): named offsets of the Lab steps, carried
//! from roll to roll.
//!
//! A recipe in the library is a template, as a setup is: each variant keeps
//! its own copy of the one it uses, so renaming, changing or deleting a
//! recipe never changes a variant. The library remembers the recipe last
//! used with each stock, which an import of that stock starts with.

use halid_core::model::{Recipe, ScanId, Stock, VariantId, VariantLook};
use halid_core::LabCorrection;

use super::{not_found, Core, Result, Tx};
use crate::contract::*;
use crate::names;

fn in_range(steps: LabCorrection) -> LabCorrection {
    let mut out = steps;
    for c in halid_core::LabControl::ALL {
        out.set(c, steps.get(c));
    }
    out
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

    /// The recipes changed: saved, and the UI told.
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

    /// A new recipe, last, its name made unique.
    pub(super) fn create_recipe(
        &mut self,
        name: &str,
        steps: LabCorrection,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let base = names::given(name)?;
        let name = names::numbered(&base, |n| self.name_free(n, None).is_err());
        let recipe = Recipe {
            name,
            steps: in_range(steps),
        };
        self.recipes.push(recipe.clone());
        self.recipes_changed(tx);
        Ok(Reply::Recipe { recipe })
    }

    /// A recipe's name or steps. The variants that use it keep their copies;
    /// the stocks it was last used with keep it under its new name.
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
        if let Some(steps) = patch.steps {
            r.steps = in_range(steps);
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

    /// A recipe gone from the library, and from the stocks it was last used
    /// with; its variants keep their copies.
    pub(super) fn delete_recipe(&mut self, name: &str, tx: &mut Tx) -> Result<Reply> {
        let i = self.recipe_index(name)?;
        self.recipes.remove(i);
        self.recipe_by_stock.retain(|_, used| used != name);
        self.recipes_changed(tx);
        Ok(Reply::Done)
    }

    /// The library's recipe of this name, or none, for a variant to copy.
    pub(super) fn recipe(&self, name: Option<&str>) -> Result<Option<Recipe>> {
        name.map(|n| self.recipe_index(n).map(|i| self.recipes[i].clone()))
            .transpose()
    }

    /// A variant's recipe chosen (on the roll page): a change to its own
    /// settings, as its controls make, so every frame renders again and
    /// keeps its state. It becomes the recipe last used with the roll's stock.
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
        let stock = self
            .scan_entry(scan)
            .and_then(|(r, _)| r.meta.stock.clone());
        self.change_variant(scan, variant, look, false, tx);
        self.recipe_used(stock.as_ref(), name, tx);
        self.variant_view(scan, variant)
            .map(|variant| Reply::Variant {
                variant: Box::new(variant),
            })
    }

    /// The recipe chosen with a stock, or none: what the next import of it
    /// starts with.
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
