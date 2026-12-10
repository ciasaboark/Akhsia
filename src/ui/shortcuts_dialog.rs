//! The keyboard shortcuts dialog. One dialog covers the whole app, grouped by what the shortcuts are for.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::gtk::glib;

/// Shows the keyboard shortcuts of the whole app, over `parent`.
pub(crate) fn present(parent: &gtk::ApplicationWindow) {
    let dialog = adw::ShortcutsDialog::new();
    for (title, items) in SECTIONS {
        let section = adw::ShortcutsSection::new(Some(title));
        for (name, accelerator) in items.iter() {
            section.add(adw::ShortcutsItem::new(name, accelerator));
        }
        dialog.add(section);
    }
    dialog.present(Some(parent));
}

/// The shortcuts, by section. Each is a name and an accelerator in GTK's form.
const SECTIONS: &[(&str, &[(&str, &str)])] = &[
    (
        "Reports",
        &[
            ("New Report", "<Primary>n"),
            ("Open Report", "<Primary>o"),
            ("Close Report", "<Primary>w"),
            ("Save", "<Primary>s"),
            ("Save As", "<Primary><Shift>s"),
            ("Next Report", "<Primary>Tab"),
            ("Refresh Data", "F5"),
            ("Edit Query", "<Primary><Shift>e"),
            ("Show Prompt", "<Primary><Shift>p"),
        ],
    ),
    (
        "Editing",
        &[
            ("Undo", "<Primary>z"),
            ("Redo", "<Primary><Shift>z"),
            ("Cut", "<Primary>x"),
            ("Copy", "<Primary>c"),
            ("Copy with Formatting", "<Primary><Shift>c"),
            ("Paste", "<Primary>v"),
            ("Find", "<Primary>f"),
        ],
    ),
    (
        "Views and Output",
        &[
            ("Table Layout", "<Alt>1"),
            ("Page Layout", "<Alt>2"),
            ("Export", "<Primary>e"),
            ("Print", "<Primary>p"),
            ("Preferences", "<Primary>comma"),
        ],
    ),
    (
        "Assistant",
        &[
            ("Send Message", "Return"),
            ("New Line", "<Shift>Return"),
            ("Stop the Response", "Escape"),
            ("Stop the Response from Any Window", "F12"),
            ("Accept a Suggestion", "Tab"),
            ("Paste a Picture or File", "<Primary>v"),
        ],
    ),
    ("App", &[("About Akhsia", "F1")]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[gtk::test]
    fn every_shortcut_is_an_accelerator_gtk_can_read() {
        for (section, items) in SECTIONS {
            assert!(!items.is_empty(), "{section} lists a shortcut");
            for (name, accelerator) in items.iter() {
                assert!(gtk::ShortcutTrigger::parse_string(accelerator).is_some(), "{name} has the accelerator {accelerator}");
            }
        }
    }

    #[gtk::test]
    fn the_dialog_opens_over_its_window_without_error() {
        adw::init().unwrap();
        let window = gtk::ApplicationWindow::builder().application(&relm4::main_application()).default_width(900).default_height(700).build();
        window.set_child(Some(&gtk::Label::new(Some("Akhsia"))));
        window.present();
        for _ in 0..50 {
            glib::MainContext::default().iteration(false);
        }
        present(&window);
        for _ in 0..50 {
            glib::MainContext::default().iteration(false);
        }
        window.destroy();
    }
}
