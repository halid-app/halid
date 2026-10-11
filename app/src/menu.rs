//! The native menu (#9). Only macOS has one; Windows and Linux get no menu
//! bar, so every key reaches the UI's key map.
//!
//! What the menu holds is data, in `app/menu.json`. The UI's key-map tests
//! read the same file and check that none of the menu's shortcuts is bound
//! in the key map outside text fields, so a key never means one thing to the
//! menu and another to the app. The items are native ones (Cut, Copy, Paste
//! and Select All are what make those keys work in text fields), except
//! Quit: the app's own, so quitting while an export runs asks first (§10.6).

use serde::{Deserialize, Serialize};
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Runtime};

const MENU_JSON: &str = include_str!("../menu.json");

/// An item the menu may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Item {
    About,
    Separator,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

/// The app's own Quit, by its menu event's id.
pub const QUIT: &str = "quit";

impl Item {
    fn build<R: Runtime>(self, app: &AppHandle<R>) -> tauri::Result<Box<dyn IsMenuItem<R>>> {
        let native = |item: tauri::Result<PredefinedMenuItem<R>>| item.map(|i| Box::new(i) as Box<dyn IsMenuItem<R>>);
        match self {
            Item::About => native(PredefinedMenuItem::about(app, None, None)),
            Item::Separator => native(PredefinedMenuItem::separator(app)),
            Item::Hide => native(PredefinedMenuItem::hide(app, None)),
            Item::HideOthers => native(PredefinedMenuItem::hide_others(app, None)),
            Item::ShowAll => native(PredefinedMenuItem::show_all(app, None)),
            Item::Quit => {
                let label = format!("Quit {}", app.package_info().name);
                MenuItem::with_id(app, QUIT, label, true, Some("CmdOrCtrl+Q")).map(|i| Box::new(i) as Box<dyn IsMenuItem<R>>)
            }
            Item::Cut => native(PredefinedMenuItem::cut(app, None)),
            Item::Copy => native(PredefinedMenuItem::copy(app, None)),
            Item::Paste => native(PredefinedMenuItem::paste(app, None)),
            Item::SelectAll => native(PredefinedMenuItem::select_all(app, None)),
        }
    }
}

/// `app/menu.json`. Its `$comment` and `keys` are for people and for the
/// UI's tests; the tests below keep `keys` in step with the items.
#[derive(Debug, Deserialize)]
struct MenuSpec {
    /// The application menu (the one named after the app).
    app: Vec<Item>,
    edit: Vec<Item>,
}

fn spec() -> MenuSpec {
    serde_json::from_str(MENU_JSON).expect("app/menu.json is valid (checked by the tests below)")
}

/// The macOS menu bar: the application menu and Edit.
#[cfg_attr(not(target_os = "macos"), expect(dead_code, reason = "only macOS has a menu bar"))]
pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let spec = spec();
    let submenu = |title: &str, items: &[Item]| -> tauri::Result<Submenu<R>> {
        let built = items.iter().map(|item| item.build(app)).collect::<tauri::Result<Vec<_>>>()?;
        let refs: Vec<&dyn IsMenuItem<R>> = built.iter().map(|item| item.as_ref()).collect();
        Submenu::with_items(app, title, true, &refs)
    };
    let app_menu = submenu(&app.package_info().name, &spec.app)?;
    let edit_menu = submenu("Edit", &spec.edit)?;
    Menu::with_items(app, &[&app_menu, &edit_menu])
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// The shortcut macOS gives each item: muda's predefined accelerators
    /// (`muda::PredefinedMenuItemType::accelerator`), and Quit's own, in
    /// the key map's notation, where Ctrl means Cmd.
    fn macos_shortcut(item: Item) -> Option<&'static str> {
        match item {
            Item::Hide => Some("Ctrl+H"),
            Item::HideOthers => Some("Alt+Ctrl+H"),
            Item::Quit => Some("Ctrl+Q"),
            Item::Cut => Some("Ctrl+X"),
            Item::Copy => Some("Ctrl+C"),
            Item::Paste => Some("Ctrl+V"),
            Item::SelectAll => Some("Ctrl+A"),
            Item::About | Item::Separator | Item::ShowAll => None,
        }
    }

    fn name(item: Item) -> String {
        serde_json::to_value(item).unwrap().as_str().unwrap().to_owned()
    }

    #[test]
    fn menu_json_parses() {
        let spec = spec();
        assert!(spec.app.contains(&Item::Quit));
        assert_eq!(spec.edit, [Item::Cut, Item::Copy, Item::Paste, Item::SelectAll]);
    }

    /// `keys` lists exactly the shortcuts of the items in the menu, so the
    /// UI's test checks the keys the menu really takes.
    #[test]
    fn keys_match_the_items_shortcuts() {
        let spec = spec();
        let json: serde_json::Value = serde_json::from_str(MENU_JSON).unwrap();
        let listed: BTreeMap<String, String> = serde_json::from_value(json["keys"].clone()).unwrap();
        let expected: BTreeMap<String, String> = spec
            .app
            .iter()
            .chain(&spec.edit)
            .filter_map(|&item| macos_shortcut(item).map(|keys| (name(item), keys.to_owned())))
            .collect();
        assert_eq!(listed, expected);
    }
}
