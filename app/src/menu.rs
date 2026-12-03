//! The native menu (macOS only), built from `app/menu.json`, whose `$comment` says why.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Runtime};

const MENU_JSON: &str = include_str!("../menu.json");

/// Quit is the app's own, not macOS's, so quitting while an export runs asks first (§10.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Item {
    Quit,
    #[serde(untagged)]
    Native(Native),
    #[serde(untagged)]
    Ui(UiItem),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Native {
    About,
    Separator,
    Hide,
    HideOthers,
    ShowAll,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Minimize,
    /// macOS's Zoom: the window to its best size.
    Zoom,
    Fullscreen,
    CloseWindow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum UiItem {
    CheckUpdates,
    Settings,
    Help,
    Guide,
    Shortcuts,
    Welcome,
    WhatsNew,
    Report,
}

pub const QUIT: &str = "quit";

/// The event that tells the UI a menu item of its own was chosen, with its name.
pub const UI: &str = "menu";

impl Item {
    fn build<R: Runtime>(
        self,
        app: &AppHandle<R>,
        labels: &BTreeMap<String, String>,
    ) -> tauri::Result<Box<dyn IsMenuItem<R>>> {
        let name = &app.package_info().name;
        match self {
            Item::Quit => {
                MenuItem::with_id(app, QUIT, format!("Quit {name}"), true, Some("CmdOrCtrl+Q"))
                    .map(|i| Box::new(i) as Box<dyn IsMenuItem<R>>)
            }
            Item::Native(native) => native
                .build(app)
                .map(|i| Box::new(i) as Box<dyn IsMenuItem<R>>),
            Item::Ui(ui) => {
                let label = labels.get(&self.name()).map_or("", String::as_str);
                let label = label.replace("{app}", name);
                MenuItem::with_id(app, self.name(), label, true, ui.accelerator())
                    .map(|i| Box::new(i) as Box<dyn IsMenuItem<R>>)
            }
        }
    }

    fn is_ui(self) -> bool {
        match self {
            Item::Ui(_) => true,
            Item::Quit | Item::Native(_) => false,
        }
    }

    /// Its name in `app/menu.json`, and its menu event's id.
    fn name(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    }
}

impl Native {
    fn build<R: Runtime>(self, app: &AppHandle<R>) -> tauri::Result<PredefinedMenuItem<R>> {
        match self {
            Native::About => PredefinedMenuItem::about(app, None, None),
            Native::Separator => PredefinedMenuItem::separator(app),
            Native::Hide => PredefinedMenuItem::hide(app, None),
            Native::HideOthers => PredefinedMenuItem::hide_others(app, None),
            Native::ShowAll => PredefinedMenuItem::show_all(app, None),
            Native::Cut => PredefinedMenuItem::cut(app, None),
            Native::Copy => PredefinedMenuItem::copy(app, None),
            Native::Paste => PredefinedMenuItem::paste(app, None),
            Native::SelectAll => PredefinedMenuItem::select_all(app, None),
            Native::Minimize => PredefinedMenuItem::minimize(app, None),
            Native::Zoom => PredefinedMenuItem::maximize(app, Some("Zoom")),
            Native::Fullscreen => PredefinedMenuItem::fullscreen(app, None),
            Native::CloseWindow => PredefinedMenuItem::close_window(app, None),
        }
    }
}

impl UiItem {
    fn accelerator(self) -> Option<&'static str> {
        match self {
            UiItem::Settings => Some("CmdOrCtrl+,"),
            // ⌘?: Tauri's accelerators name keys, not characters, so the menu writes it ⇧⌘/.
            UiItem::Help => Some("CmdOrCtrl+Shift+/"),
            UiItem::CheckUpdates
            | UiItem::Guide
            | UiItem::Shortcuts
            | UiItem::Welcome
            | UiItem::WhatsNew
            | UiItem::Report => None,
        }
    }
}

pub fn is_ui(id: &str) -> bool {
    let spec = spec();
    spec.app
        .iter()
        .chain(&spec.help)
        .any(|&item| item.is_ui() && item.name() == id)
}

/// `$comment` and `keys` are for people and the UI's tests; the tests below keep `keys` in step.
#[derive(Debug, Deserialize)]
struct MenuSpec {
    /// The application menu (the one named after the app).
    app: Vec<Item>,
    edit: Vec<Item>,
    window: Vec<Item>,
    help: Vec<Item>,
    /// The UI's items' names; `{app}` is the app's.
    labels: BTreeMap<String, String>,
}

fn spec() -> MenuSpec {
    serde_json::from_str(MENU_JSON).expect("app/menu.json is valid (checked by the tests below)")
}

#[cfg_attr(
    not(target_os = "macos"),
    expect(dead_code, reason = "only macOS has a menu bar")
)]
pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let spec = spec();
    let submenu = |title: &str, items: &[Item]| -> tauri::Result<Submenu<R>> {
        let built = items
            .iter()
            .map(|item| item.build(app, &spec.labels))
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
    use super::*;

    /// muda's predefined accelerators, and Quit's and Preferences…'s, in the key map's notation (Ctrl means Cmd).
    fn macos_shortcut(item: Item) -> Option<&'static str> {
        match item {
            Item::Quit => Some("Ctrl+Q"),
            Item::Native(native) => match native {
                Native::Hide => Some("Ctrl+H"),
                Native::HideOthers => Some("Alt+Ctrl+H"),
                Native::Cut => Some("Ctrl+X"),
                Native::Copy => Some("Ctrl+C"),
                Native::Paste => Some("Ctrl+V"),
                Native::SelectAll => Some("Ctrl+A"),
                Native::Minimize => Some("Ctrl+M"),
                Native::CloseWindow => Some("Ctrl+W"),
                // Full screen is ⌃⌘F, which the notation can't write: its Ctrl is ⌘.
                Native::About
                | Native::Separator
                | Native::ShowAll
                | Native::Zoom
                | Native::Fullscreen => None,
            },
            Item::Ui(UiItem::Settings) => Some("Ctrl+,"),
            Item::Ui(UiItem::Help) => Some("Ctrl+?"),
            Item::Ui(_) => None,
        }
    }

    #[test]
    fn menu_json_parses() {
        let spec = spec();
        assert!(spec.app.contains(&Item::Quit));
        assert_eq!(
            spec.edit,
            [Native::Cut, Native::Copy, Native::Paste, Native::SelectAll].map(Item::Native)
        );
        assert!(
            spec.window.contains(&Item::Native(Native::CloseWindow))
                && spec.window.contains(&Item::Native(Native::Minimize))
        );
        assert_eq!(
            spec.help.first(),
            Some(&Item::Ui(UiItem::Help)),
            "a UI item by its name"
        );
        let mut ui: Vec<String> = spec
            .app
            .iter()
            .chain(&spec.help)
            .filter(|item| item.is_ui())
            .map(|item| item.name())
            .collect();
        ui.sort();
        assert_eq!(
            spec.labels.keys().cloned().collect::<Vec<_>>(),
            ui,
            "a label for each of the UI's items, and only for them"
        );
        assert!(
            is_ui("help")
                && is_ui("report")
                && is_ui("checkUpdates")
                && is_ui("settings")
                && !is_ui("quit")
                && !is_ui("separator")
        );
    }

    /// So the UI's test checks the keys the menu really takes.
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
