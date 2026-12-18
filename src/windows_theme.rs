//! Optional Windows-style visual themes layered over libadwaita.
//!
//! GTK4 has no native Windows theme engine and libadwaita ignores the system GTK
//! theme, so each theme is a CSS provider added above libadwaita's stylesheet.
//! The CSS files are original work written to evoke each Windows generation's
//! controls; they are not copies of any third-party theme.

use std::cell::{Cell, RefCell};

use relm4::adw;
use relm4::gtk::{self, gdk};

/// One selectable theme: a stable identifier and a label for the settings dropdown.
pub(crate) struct ThemeInfo {
    /// Identifier persisted in preferences.
    pub(crate) id: &'static str,
    /// User-facing name.
    pub(crate) label: &'static str,
}

/// Themes in the order they appear in the Appearance dropdown.
pub(crate) const THEMES: &[ThemeInfo] = &[
    ThemeInfo { id: "default", label: "Default (GNOME style)" },
    ThemeInfo { id: "windows11", label: "Windows 11" },
    ThemeInfo { id: "windows10", label: "Windows 10" },
    ThemeInfo { id: "windows98", label: "Windows 95 / 98" },
];

/// Above application CSS (600) so a theme wins ties, below user CSS (800).
const THEME_PRIORITY: u32 = 700;

thread_local! {
    /// The provider currently installed on the display, kept so it can be replaced.
    static ACTIVE_PROVIDER: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
    /// The identifier of the theme currently in effect.
    static ACTIVE_ID: RefCell<String> = RefCell::new(String::from("default"));
}

/// Returns the identifier of the theme currently in effect.
pub(crate) fn current_id() -> String {
    ACTIVE_ID.with(|id| id.borrow().clone())
}

/// Returns the position of a theme identifier in [`THEMES`], defaulting to the first entry.
pub(crate) fn theme_index(id: &str) -> usize {
    THEMES.iter().position(|theme| theme.id == id).unwrap_or(0)
}

/// Returns the theme to use at startup: `AKHSIA_THEME` (a development aid for
/// screenshots) wins over the saved preference.
pub(crate) fn startup_id(saved: &str) -> String {
    std::env::var("AKHSIA_THEME").unwrap_or_else(|_| saved.to_string())
}

/// Returns the CSS for a theme identifier, or `None` for the default look.
///
/// Setting `AKHSIA_THEME_DIR` makes the CSS load from `<dir>/<id>.css` at run time,
/// so a theme can be tweaked without rebuilding. It is a development aid only.
fn stylesheet(id: &str) -> Option<String> {
    if !matches!(id, "windows11" | "windows10" | "windows98") {
        return None;
    }
    if let Ok(directory) = std::env::var("AKHSIA_THEME_DIR") {
        match std::fs::read_to_string(std::path::Path::new(&directory).join(format!("{id}.css"))) {
            Ok(css) => return Some(css),
            Err(error) => eprintln!("AKHSIA_THEME_DIR: cannot read {id}.css: {error}"),
        }
    }
    Some(match id {
        "windows11" => include_str!("themes/windows11.css"),
        "windows10" => include_str!("themes/windows10.css"),
        _ => include_str!("themes/windows98.css"),
    }
    .to_string())
}

/// Installs the named theme on the default display, replacing any previous one.
///
/// Unknown identifiers fall back to the default look. All three Windows themes are
/// light-only for now, so they pin the libadwaita color scheme to light.
pub(crate) fn apply(id: &str) {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    ACTIVE_ID.with(|active_id| *active_id.borrow_mut() = id.to_string());
    apply_scrollbar_style(id == "windows98");
    ACTIVE_PROVIDER.with(|active| {
        if let Some(previous) = active.borrow_mut().take() {
            gtk::style_context_remove_provider_for_display(&display, &previous);
        }
        let manager = adw::StyleManager::default();
        match stylesheet(id) {
            Some(css) => {
                let provider = gtk::CssProvider::new();
                provider.connect_parsing_error(|_, section, error| {
                    eprintln!("Theme CSS problem at {section}: {error}");
                });
                provider.load_from_string(&css);
                gtk::style_context_add_provider_for_display(&display, &provider, THEME_PRIORITY);
                manager.set_color_scheme(adw::ColorScheme::ForceLight);
                *active.borrow_mut() = Some(provider);
            }
            None => manager.set_color_scheme(adw::ColorScheme::Default),
        }
    });
}

/// Switches between thin overlay scrollbars and always-visible classic ones.
///
/// Windows 95/98 drew permanent scrollbars, which GTK only does when overlay
/// scrolling is off. The user's original setting is remembered and restored.
fn apply_scrollbar_style(classic: bool) {
    thread_local! {
        static ORIGINAL_OVERLAY: Cell<Option<bool>> = const { Cell::new(None) };
    }
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    let original = ORIGINAL_OVERLAY.with(|saved| {
        if saved.get().is_none() {
            saved.set(Some(settings.is_gtk_overlay_scrolling()));
        }
        saved.get().unwrap_or(true)
    });
    settings.set_gtk_overlay_scrolling(if classic { false } else { original });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Unknown or empty identifiers must fall back to the default entry.
    #[test]
    fn theme_index_falls_back_to_default() {
        assert_eq!(theme_index("default"), 0);
        assert_eq!(theme_index("windows98"), THEMES.len() - 1);
        assert_eq!(theme_index("nonsense"), 0);
        assert_eq!(theme_index(""), 0);
    }

    /// Identifiers are persisted, so they must be unique and the default must come first.
    #[test]
    fn theme_ids_are_unique_with_default_first() {
        assert_eq!(THEMES[0].id, "default");
        let mut ids: Vec<_> = THEMES.iter().map(|theme| theme.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), THEMES.len());
    }

    /// GTK silently drops CSS it cannot parse, so a typo would only show as a
    /// half-styled window. Parsing every bundled theme must report no problems.
    #[gtk4::test]
    fn bundled_stylesheets_parse_cleanly() {
        for theme in THEMES.iter().filter(|theme| theme.id != "default") {
            let css = stylesheet(theme.id).expect("every non-default theme has a stylesheet");
            let problems = Rc::new(RefCell::new(Vec::new()));
            let provider = gtk::CssProvider::new();
            let sink = problems.clone();
            provider.connect_parsing_error(move |_, section, error| {
                sink.borrow_mut().push(format!("{section}: {error}"));
            });
            provider.load_from_string(&css);
            assert!(problems.borrow().is_empty(), "{} CSS problems: {:?}", theme.id, problems.borrow());
        }
    }
}
