//! Film stocks (FR-LIB-03).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::format::FilmSize;
use super::FilmType;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Process {
    C41,
    Bw,
    /// Slide film: can be recorded, but isn't converted yet.
    E6,
    /// Motion-picture negative: converted as C-41 for now.
    Ecn2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessNotice {
    NotSupportedYet,
    ConvertsAsC41,
}

impl Process {
    /// The film type a new variant starts with (FR-IMP-05).
    pub fn film_type(self) -> FilmType {
        match self {
            Process::Bw => FilmType::Bw,
            Process::C41 | Process::E6 | Process::Ecn2 => FilmType::C41,
        }
    }

    pub fn notice(self) -> Option<ProcessNotice> {
        match self {
            Process::C41 | Process::Bw => None,
            Process::E6 => Some(ProcessNotice::NotSupportedYet),
            Process::Ecn2 => Some(ProcessNotice::ConvertsAsC41),
        }
    }
}

/// A roll's copy, so its scan folders still describe themselves in another library (§9.6).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Stock {
    /// A catalog ID (`kodak-portra-400`), or `custom-` and a slug of the name.
    pub id: String,
    pub name: String,
    pub process: Process,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub iso: Option<u32>,
}

impl Stock {
    /// Its ID comes from the name, so the same name always gives the same stock.
    pub fn custom(name: &str, process: Process, iso: Option<u32>) -> Self {
        let name = super::tidy_name(name);
        Self {
            id: format!("custom-{}", super::slug(&name)),
            name,
            process,
            iso,
        }
    }

    pub fn is_custom(&self) -> bool {
        self.id.starts_with("custom-")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CatalogStock {
    pub id: String,
    pub manufacturer: String,
    /// The full name, manufacturer included: "Kodak Portra 400".
    pub name: String,
    pub process: Process,
    pub iso: u32,
    pub formats: Vec<FilmSize>,
}

impl CatalogStock {
    pub fn stock(&self) -> Stock {
        Stock {
            id: self.id.clone(),
            name: self.name.clone(),
            process: self.process,
            iso: Some(self.iso),
        }
    }

    fn model(&self) -> &str {
        self.name
            .strip_prefix(&self.manufacturer)
            .map(str::trim_start)
            .unwrap_or(&self.name)
    }

    /// Without the manufacturer, unless that leaves no word, only a code: "CineStill 800T".
    pub fn short_name(&self) -> &str {
        let model = self.model();
        let chars = || model.chars();
        let has_word = chars()
            .zip(chars().skip(1))
            .any(|(a, b)| a.is_alphabetic() && b.is_alphabetic());
        if has_word {
            model
        } else {
            &self.name
        }
    }
}

#[derive(Deserialize)]
struct CatalogFile {
    stocks: Vec<CatalogStock>,
}

pub fn catalog() -> &'static [CatalogStock] {
    static CATALOG: OnceLock<Vec<CatalogStock>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let file: CatalogFile = serde_json::from_str(include_str!("../../data/stocks.json"))
            .expect("data/stocks.json is valid (tested)");
        file.stocks
    })
}

/// For migrating M0 rolls, whose stock was a free-text name (§9.6).
pub fn find_by_name(name: &str) -> Option<&'static CatalogStock> {
    let norm = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let wanted = norm(name);
    if wanted.is_empty() {
        return None;
    }
    catalog()
        .iter()
        .find(|c| norm(&c.name) == wanted || norm(c.model()) == wanted)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn catalog_is_well_formed() {
        let cat = catalog();
        assert!(cat.len() >= 30, "{}", cat.len());
        let ids: HashSet<&str> = cat.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids.len(), cat.len(), "IDs are unique");
        let names: HashSet<String> = cat.iter().map(|c| c.name.to_lowercase()).collect();
        assert_eq!(names.len(), cat.len(), "names are unique");
        for c in cat {
            assert!(
                c.name.starts_with(&c.manufacturer),
                "{} names its manufacturer",
                c.id
            );
            assert!(!c.formats.is_empty() && c.iso > 0, "{}", c.id);
            assert!(!c.id.starts_with("custom-"), "{}", c.id);
        }
        // Every process is represented, so each notice can be exercised.
        for p in [Process::C41, Process::Bw, Process::E6, Process::Ecn2] {
            assert!(cat.iter().any(|c| c.process == p), "{p:?}");
        }
    }

    #[test]
    fn finds_by_full_or_short_name() {
        assert_eq!(
            find_by_name("Kodak Portra 400").unwrap().id,
            "kodak-portra-400"
        );
        assert_eq!(
            find_by_name("  portra   400 ").unwrap().id,
            "kodak-portra-400"
        );
        assert_eq!(find_by_name("HP5 Plus").unwrap().id, "ilford-hp5-plus");
        assert_eq!(find_by_name("CineStill 400D").unwrap().id, "cinestill-400d");
        assert_eq!(find_by_name("800t").unwrap().id, "cinestill-800t");
        assert!(find_by_name("Portra").is_none(), "no partial matches");
        assert!(find_by_name("").is_none());
    }

    #[test]
    fn short_names_leave_the_manufacturer_out_unless_only_a_code_is_left() {
        let whole: Vec<&str> = catalog()
            .iter()
            .filter(|c| c.short_name() == c.name)
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(whole, ["CineStill 400D", "CineStill 800T", "CineStill 50D"]);
        let portra = catalog().iter().find(|c| c.id == "kodak-portra-400");
        assert_eq!(portra.unwrap().short_name(), "Portra 400");
    }

    #[test]
    fn film_type_and_notices_follow_the_process() {
        assert_eq!(Process::Bw.film_type(), FilmType::Bw);
        assert_eq!(Process::Ecn2.film_type(), FilmType::C41);
        assert_eq!(Process::E6.notice(), Some(ProcessNotice::NotSupportedYet));
        assert_eq!(Process::Ecn2.notice(), Some(ProcessNotice::ConvertsAsC41));
        assert_eq!(Process::C41.notice(), None);
    }

    #[test]
    fn custom_stocks_get_ids_from_their_names() {
        let s = Stock::custom("  Rollei  Retro 80S ", Process::Bw, Some(80));
        assert_eq!(
            (s.id.as_str(), s.name.as_str()),
            ("custom-rollei-retro-80s", "Rollei Retro 80S")
        );
        assert!(s.is_custom());
        assert_eq!(
            Stock::custom("Rollei Retro 80S", Process::Bw, None).id,
            s.id
        );
        assert!(!catalog()[0].stock().is_custom());
        assert_eq!(
            serde_json::to_string(&catalog()[1].stock()).unwrap(),
            r#"{"id":"kodak-portra-400","name":"Kodak Portra 400","process":"c41","iso":400}"#
        );
    }
}
