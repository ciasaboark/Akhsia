//! Custom symbolic icons bundled into the application.

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::gtk::{gio, glib};

/// GResource data holding the icons, compiled by `build.rs`.
const ICON_RESOURCE: &[u8] = include_bytes!(env!("AKHSIA_GRESOURCE"));

/// Where the icons live inside the resource bundle.
const ICON_RESOURCE_PATH: &str = "/io/phobotic/akhsia/icons";

/// Makes the bundled icons available by name, like `widget-text-symbolic`, to every widget.
///
/// Call once after GTK is initialized.
pub(crate) fn register() {
    let resource = match gio::Resource::from_data(&glib::Bytes::from_static(ICON_RESOURCE)) {
        Ok(resource) => resource,
        Err(error) => {
            log::error!("The bundled icons could not be loaded: {error}");
            crate::crash_reporting::report("startup.icons", "unreadable");
            return;
        }
    };
    gio::resources_register(&resource);
    let Some(display) = gtk::gdk::Display::default() else {
        log::error!("The bundled icons were not added: there is no display.");
        return;
    };
    gtk::IconTheme::for_display(&display).add_resource_path(ICON_RESOURCE_PATH);
    // Every window without an icon of its own (title bar, taskbar, Alt+Tab) shows the
    // application icon instead of the generic GTK one.
    gtk::Window::set_default_icon_name(APP_ICON_NAME);
}

/// The paper airplane that sends a message to it.
pub(crate) const AI_SEND_ICON_NAME: &str = "ai-send-symbolic";

/// The icon of the AI assistant.
pub(crate) const AI_ICON_NAME: &str = "ai-sparkles-symbolic";

/// A window with a prompt arrow and a speech tail: shows a report's prompt.
pub(crate) const PROMPT_ICON_NAME: &str = "prompt-symbolic";

/// The same window with a plus that cuts into it: puts a prompt into a query. Drawn for [`EDITOR_ICON_SIZE`].
pub(crate) const PROMPT_INSERT_ICON_NAME: &str = "prompt-insert-symbolic";

/// Angle brackets in a square: lays out the SQL of a query. Drawn for [`EDITOR_ICON_SIZE`].
pub(crate) const FORMAT_SQL_ICON_NAME: &str = "format-sql-symbolic";

/// The size at which the edges of the SQL editor's icons are on whole pixels.
pub(crate) const EDITOR_ICON_SIZE: i32 = 24;

/// Name of the application icon bundled at several sizes under `icons/<size>/apps/`.
const APP_ICON_NAME: &str = "com.akhsia.desktop";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_and_editor_icons_are_bundled() {
        let resource = gio::Resource::from_data(&glib::Bytes::from_static(ICON_RESOURCE)).unwrap();
        for (name, size) in [(PROMPT_ICON_NAME, 16), (PROMPT_INSERT_ICON_NAME, EDITOR_ICON_SIZE), (FORMAT_SQL_ICON_NAME, EDITOR_ICON_SIZE)] {
            let path = format!("{ICON_RESOURCE_PATH}/scalable/actions/{name}.svg");
            let svg = resource.lookup_data(&path, gio::ResourceLookupFlags::NONE).unwrap();
            assert!(std::str::from_utf8(&svg).unwrap().contains(&format!(r#"viewBox="0 0 {size} {size}""#)), "{name}");
        }
    }
}
