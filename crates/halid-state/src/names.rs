//! Default roll names (FR-LIB-06), and the names given to setups, recipes, presets and variants.

use halid_core::model::stock::catalog;
use halid_core::model::{Date, RollEntry, RollMeta, ShotDates, Stock};

use crate::contract::CommandError;

fn day(d: Date) -> String {
    format!("{} {}", d.day(), d.month_and_year())
}

fn short_stock(stock: &Stock) -> &str {
    catalog()
        .iter()
        .find(|c| c.id == stock.id)
        .map(|c| c.short_name())
        .unwrap_or(&stock.name)
}

pub fn says_stock(roll: &RollMeta) -> bool {
    roll.stock.as_ref().is_some_and(|s| {
        roll.name
            .to_lowercase()
            .contains(&short_stock(s).to_lowercase())
    })
}

pub fn tidy(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn given(name: &str) -> Result<String, CommandError> {
    Some(tidy(name))
        .filter(|n| !n.is_empty())
        .ok_or(CommandError::EmptyName)
}

pub fn numbered(base: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|n| {
            if n == 1 {
                base.to_owned()
            } else {
                format!("{base} {n}")
            }
        })
        .find(|n| !taken(n))
        .expect("unbounded")
}

/// Stands in for the stock in a new roll's name; with no shot date either, it's the whole name.
pub const UNNAMED: &str = "Roll";

pub fn suggest(
    stock: Option<&Stock>,
    shot: &ShotDates,
    library: &[RollEntry],
) -> (String, Option<u32>) {
    let stock = stock.map(short_stock).unwrap_or(UNNAMED);
    let Some(start) = shot.start else {
        return (stock.to_owned(), None);
    };
    let same_day = library
        .iter()
        .filter(|r| r.meta.shot.start == Some(start))
        .count() as u32;
    if same_day == 0 {
        (format!("{stock} · {}", start.month_and_year()), None)
    } else {
        (
            format!("{stock} · {} · {}", day(start), same_day + 1),
            Some(same_day + 1),
        )
    }
}

#[cfg(test)]
mod tests {
    use halid_core::model::{Process, RollMeta};

    use super::*;

    fn stock(id: &str) -> Stock {
        catalog().iter().find(|c| c.id == id).unwrap().stock()
    }

    fn shot(s: &str) -> ShotDates {
        ShotDates {
            start: Some(s.parse().unwrap()),
            end: None,
        }
    }

    fn rolled(on: &str) -> RollEntry {
        let mut meta = RollMeta::new("r-1".into(), "x");
        meta.shot = shot(on);
        RollEntry {
            meta,
            scans: Vec::new(),
            pick: None,
        }
    }

    #[test]
    fn stock_and_month() {
        assert_eq!(
            suggest(Some(&stock("kodak-portra-400")), &shot("2026-08-12"), &[]),
            ("Portra 400 · Aug 2026".into(), None)
        );
        let custom = Stock::custom("Rollei Retro 80S", Process::Bw, None);
        assert_eq!(
            suggest(Some(&custom), &shot("2026-01-02"), &[]).0,
            "Rollei Retro 80S · Jan 2026"
        );
    }

    #[test]
    fn a_stock_whose_name_is_a_code_keeps_its_maker() {
        // #723: "800T · Sep 2026" was hard to place in a library of many stocks.
        assert_eq!(
            suggest(Some(&stock("cinestill-800t")), &shot("2026-09-12"), &[]).0,
            "CineStill 800T · Sep 2026"
        );
        let mut meta = RollMeta::new("r-1".into(), "800T · Sep 2026");
        meta.stock = Some(stock("cinestill-800t"));
        assert!(
            !says_stock(&meta),
            "an older default name leaves the stock to its row"
        );
    }

    #[test]
    fn nothing_to_name_it_by() {
        let none = ShotDates::default();
        assert_eq!(suggest(None, &none, &[]), (UNNAMED.into(), None));
        assert_eq!(suggest(None, &shot("2026-08-12"), &[]).0, "Roll · Aug 2026");
    }

    #[test]
    fn same_day_rolls_get_the_day_and_their_order() {
        let lib = [rolled("2026-07-03"), rolled("2026-07-04")];
        assert_eq!(
            suggest(Some(&stock("ilford-hp5-plus")), &shot("2026-07-03"), &lib),
            ("HP5 Plus · 3 Jul 2026 · 2".into(), Some(2))
        );
        let lib = [rolled("2026-07-03"), rolled("2026-07-03")];
        assert_eq!(
            suggest(Some(&stock("ilford-hp5-plus")), &shot("2026-07-03"), &lib).1,
            Some(3)
        );
    }

    #[test]
    fn a_name_says_its_stock_without_the_maker() {
        let mut meta = RollMeta::new("r-1".into(), "portra 400 · Aug 2026");
        assert!(!says_stock(&meta), "no stock to say");
        meta.stock = Some(stock("kodak-portra-400"));
        assert!(says_stock(&meta));
        meta.name = "Harbour".into();
        assert!(!says_stock(&meta));
        meta.stock = Some(Stock::custom("Rollei Retro 80S", Process::Bw, None));
        meta.name = "Rollei Retro 80S · Jan 2026".into();
        assert!(says_stock(&meta), "a custom stock by its whole name");
        meta.name = "Retro 80S · Jan 2026".into();
        assert!(!says_stock(&meta));
    }

    #[test]
    fn without_a_date_or_a_stock() {
        assert_eq!(
            suggest(Some(&stock("kodak-ektar-100")), &ShotDates::default(), &[]),
            ("Ektar 100".into(), None)
        );
        assert_eq!(suggest(None, &shot("2026-09-20"), &[]).0, "Roll · Sep 2026");
    }
}
