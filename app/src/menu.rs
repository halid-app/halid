//! The native menu. Only macOS has one; Windows and Linux get no menu
//! bar, so every key reaches the UI's key map.
//!
//! What the menu holds is data, in `app/menu.json`. The UI's key-map tests
//! read the same file and check that none of the menu's shortcuts is bound
//! in the key map outside text fields, so a key never means one thing to the
//! menu and another to the app. The items are native ones (Cut, Copy, Paste
//! and Select All are what make those keys work in text fields; the Window
//! menu's are macOS's own), except Quit: the app's own, so quitting while an
//! export runs asks first (§10.6). Help's items are the UI's (FR-HELP-03),
//! and so is Check for Updates… in the application menu, where macOS apps
//! keep it (NFR-DIST-02): the app sends the UI their names, as [`UI`].

use serde::{Deserialize, Serialize};
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Runtime};

const MENU_JSON: &str = include_str!("../menu.json");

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
    Minimize,
    /// macOS's Zoom: the window to its best size.
    Zoom,
    Fullscreen,
    CloseWindow,
    /// The UI's Check for updates… (NFR-DIST-02).
    CheckUpdates,
    /// The UI's Help, the flat-field guide, the shortcut sheet, the welcome,
    /// what's new and Report a problem.
    Help,
    Guide,
    Shortcuts,
    Welcome,
    WhatsNew,
    Report,
}

/// The app's own Quit, by its menu event's id.
pub const QUIT: &str = "quit";

/// The event that tells the UI a menu item of its own was chosen, with its name.
pub const UI: &str = "menu";

impl Item {
    fn build<R: Runtime>(self, app: &AppHandle<R>) -> tauri::Result<Box<dyn IsMenuItem<R>>> {
        let native = |item: tauri::Result<PredefinedMenuItem<R>>| {
            item.map(|i| Box::new(i) as Box<dyn IsMenuItem<R>>)
        };
        if let Some(label) = self.ui_label(&app.package_info().name) {
            return MenuItem::with_id(app, self.name(), label, true, None::<&str>)
                .map(|i| Box::new(i) as Box<dyn IsMenuItem<R>>);
        }
        match self {
            Item::About => native(PredefinedMenuItem::about(app, None, None)),
            Item::Separator => native(PredefinedMenuItem::separator(app)),
            Item::Hide => native(PredefinedMenuItem::hide(app, None)),
            Item::HideOthers => native(PredefinedMenuItem::hide_others(app, None)),
            Item::ShowAll => native(PredefinedMenuItem::show_all(app, None)),
            Item::Quit => {
                let label = format!("Quit {}", app.package_info().name);
                MenuItem::with_id(app, QUIT, label, true, Some("CmdOrCtrl+Q"))
                    .map(|i| Box::new(i) as Box<dyn IsMenuItem<R>>)
            }
            Item::Cut => native(PredefinedMenuItem::cut(app, None)),
            Item::Copy => native(PredefinedMenuItem::copy(app, None)),
            Item::Paste => native(PredefinedMenuItem::paste(app, None)),
            Item::SelectAll => native(PredefinedMenuItem::select_all(app, None)),
            Item::Minimize => native(PredefinedMenuItem::minimize(app, None)),
            Item::Zoom => native(PredefinedMenuItem::maximize(app, Some("Zoom"))),
            Item::Fullscreen => native(PredefinedMenuItem::fullscreen(app, None)),
            Item::CloseWindow => native(PredefinedMenuItem::close_window(app, None)),
            _ => unreachable!("the UI's items are built above"),
        }
    }

    /// Its label, when it's one of the UI's items: the UI runs it, not
    /// macOS or the app.
    fn ui_label(self, app_name: &str) -> Option<String> {
        Some(match self {
            Item::CheckUpdates => "Check for Updates…".into(),
            Item::Help => format!("{app_name} Help"),
            Item::Guide => "Flat-Field Guide".into(),
            Item::Shortcuts => "Keyboard Shortcuts".into(),
            Item::Welcome => "Welcome".into(),
            Item::WhatsNew => format!("What’s New in {app_name}"),
            Item::Report => "Report a Problem…".into(),
            _ => return None,
        })
    }

    fn is_ui(self) -> bool {
        self.ui_label("").is_some()
    }

    /// Its name in `app/menu.json`, and its menu event's id.
    fn name(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    }
}

/// Whether a menu event's id is one of the UI's items, to send it on.
pub fn is_ui(id: &str) -> bool {
    let spec = spec();
    spec.app
        .iter()
        .chain(&spec.help)
        .any(|&item| item.is_ui() && item.name() == id)
}

/// `app/menu.json`. Its `$comment` and `keys` are for people and for the
/// UI's tests; the tests below keep `keys` in step with the items.
#[derive(Debug, Deserialize)]
struct MenuSpec {
    /// The application menu (the one named after the app).
    app: Vec<Item>,
    edit: Vec<Item>,
    window: Vec<Item>,
    help: Vec<Item>,
}

fn spec() -> MenuSpec {
    serde_json::from_str(MENU_JSON).expect("app/menu.json is valid (checked by the tests below)")
}

/// The macOS menu bar: the application menu, Edit, Window and Help.
#[cfg_attr(
    not(target_os = "macos"),
    expect(dead_code, reason = "only macOS has a menu bar")
)]
pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let spec = spec();
    let submenu = |title: &str, items: &[Item]| -> tauri::Result<Submenu<R>> {
        let built = items
            .iter()
            .map(|item| item.build(app))
            .collect::<tauri::Result<Vec<_>>>()?;
        let refs: Vec<&dyn IsMenuItem<R>> = built.iter().map(|item| item.as_ref()).collect();
        Submenu::with_items(app, title, true, &refs)
    };
    let app_menu = submenu(&app.package_info().name, &spec.app)?;
    let edit_menu = submenu("Edit", &spec.edit)?;
    let window_menu = submenu("Window", &spec.window)?;
    let help_menu = submenu("Help", &spec.help)?;
    // macOS adds its window list to the one, and its search field to the other.
    #[cfg(target_os = "macos")]
    {
        window_menu.set_as_windows_menu_for_nsapp()?;
        help_menu.set_as_help_menu_for_nsapp()?;
    }
    Menu::with_items(app, &[&app_menu, &edit_menu, &window_menu, &help_menu])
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
            Item::Minimize => Some("Ctrl+M"),
            Item::CloseWindow => Some("Ctrl+W"),
            // Full screen is ⌃⌘F, which the notation can't write: its Ctrl is ⌘.
            Item::About | Item::Separator | Item::ShowAll | Item::Zoom | Item::Fullscreen => None,
            Item::CheckUpdates
            | Item::Help
            | Item::Guide
            | Item::Shortcuts
            | Item::Welcome
            | Item::WhatsNew
            | Item::Report => None,
        }
    }

    #[test]
    fn menu_json_parses() {
        let spec = spec();
        assert!(spec.app.contains(&Item::Quit));
        assert_eq!(
            spec.edit,
            [Item::Cut, Item::Copy, Item::Paste, Item::SelectAll]
        );
        assert!(spec.window.contains(&Item::CloseWindow) && spec.window.contains(&Item::Minimize));
        assert!(
            is_ui("help")
                && is_ui("report")
                && is_ui("checkUpdates")
                && !is_ui("quit")
                && !is_ui("separator")
        );
    }

    /// `keys` lists exactly the shortcuts of the items in the menu, so the
    /// UI's test checks the keys the menu really takes.
    #[test]
    fn keys_match_the_items_shortcuts() {
        let spec = spec();
        let json: serde_json::Value = serde_json::from_str(MENU_JSON).unwrap();
        let listed: BTreeMap<String, String> =
            serde_json::from_value(json["keys"].clone()).unwrap();
        let expected: BTreeMap<String, String> = spec
            .app
            .iter()
            .chain(&spec.edit)
            .chain(&spec.window)
            .chain(&spec.help)
            .filter_map(|&item| macos_shortcut(item).map(|keys| (item.name(), keys.to_owned())))
            .collect();
        assert_eq!(listed, expected);
    }
}
