//! Makes every Akhsia window draw its own title bar and window buttons.
//!
//! The app asks GTK for host title bars (`GTK_CSD=0`), so any window that does not
//! supply its own header bar gets the operating system's controls, which neither the
//! theme nor the rest of the UI can style. Most windows already add a header bar;
//! this catches the rest (alert and confirmation dialogs, wizards, and so on) so the
//! look is consistent without touching each window's construction code.

use relm4::adw;
use relm4::gtk::{self, prelude::*};

/// GTK window classes that must never receive a header bar (transient popups).
const SKIPPED_CLASSES: &[&str] = &["GtkTooltipWindow", "GtkInspector", "GtkInspectorWindow"];

/// Watches for new top-level windows and gives title-bar-less ones a header bar.
pub(crate) fn install() {
    let toplevels = gtk::Window::toplevels();
    toplevels.connect_items_changed(|model, position, _removed, added| {
        for index in position..position + added {
            if let Some(window) = model.item(index).and_downcast::<gtk::Window>() {
                watch(&window);
            }
        }
    });
    // Windows that exist before the hook is installed.
    for index in 0..toplevels.n_items() {
        if let Some(window) = toplevels.item(index).and_downcast::<gtk::Window>() {
            watch(&window);
        }
    }
}

/// Adds the header bar just before the window is first shown.
///
/// The check runs on `visible`, not at construction, because the window's final type
/// is not known while it is still being built.
fn watch(window: &gtk::Window) {
    window.connect_visible_notify(ensure_header_bar);
    if window.is_visible() {
        ensure_header_bar(window);
    }
}

/// Supplies a header bar when the window would otherwise use the host's title bar.
pub(crate) fn ensure_header_bar(window: &gtk::Window) {
    if !window.is_visible()
        || !window.is_decorated()
        || window.titlebar().is_some()
        || window.is::<adw::Window>()
        || window.is::<adw::ApplicationWindow>()
        || window.is::<adw::PreferencesWindow>()
        || window.is::<adw::MessageDialog>()
        || window.is::<gtk::Dialog>()
        || SKIPPED_CLASSES.contains(&window.type_().name())
    {
        return;
    }
    window.set_titlebar(Some(&gtk::HeaderBar::new()));
}


