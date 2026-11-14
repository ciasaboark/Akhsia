//! Shared error notification windows using libadwaita's standard text-only alert pattern.
//! Keep MessageDialog rather than AlertDialog because these notifications are standalone windows.
#![allow(deprecated)]

use adw::prelude::*;
use relm4::gtk::{self, prelude::*};

/// Owns a standard error alert. The operation or action becomes its heading, while the original
/// error details remain literal body text. Close is both the default and dismissal response.
pub(crate) struct AkhErrorDialog {
    window: adw::MessageDialog,
}

impl AkhErrorDialog {
    /// Creates a text-only error window with one neutral Close action.
    pub(crate) fn new(message_text: impl Into<String>) -> Self {
        let message = message_text.into();
        let window = adw::MessageDialog::new(None::<&gtk::Window>, Some("Error"), Some(&message));
        window.set_title(Some("Error"));
        window.set_modal(true);
        window.add_responses(&[("close", "Close")]);
        window.set_default_response(Some("close"));
        window.set_close_response("close");
        Self { window }
    }

    /// Returns the standalone GTK window for presentation and parent/visibility checks.
    pub(crate) fn window(&self) -> &gtk::Window {
        self.window.upcast_ref()
    }

    /// Exposes the standard alert for assertions about its displayed text and responses.
    #[cfg(test)]
    pub(crate) fn alert(&self) -> &adw::MessageDialog {
        &self.window
    }

    /// Uses the operation's name as both the alert heading and window title.
    pub(crate) fn with_title(self, title: impl Into<String>) -> Self {
        let title = title.into();
        self.window.set_title(Some(&title));
        self.window.set_heading(Some(&title));
        self
    }

    /// Promotes an action-specific explanation to the heading instead of duplicating it in a
    /// separate subtitle row. Libadwaita also uses this heading as the window title.
    pub(crate) fn with_subtitle(self, subtitle: impl Into<String>) -> Self {
        self.window.set_heading(Some(&subtitle.into()));
        self
    }

    /// Sets the localized Close label without changing its neutral response or keyboard behavior.
    pub(crate) fn with_button_label(self, label: impl Into<String>) -> Self {
        self.window.set_response_label("close", &label.into());
        self
    }

    /// Presents the alert modally relative to the window where the error occurred.
    pub(crate) fn show_modal<W: IsA<gtk::Window>>(&self, parent: &W) {
        self.window.set_transient_for(Some(parent));
        self.window.present();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Locate the actual response button so dismissal is exercised through GTK's click handling,
    /// rather than merely emitting a response signal that does not itself close a window.
    fn close_button(widget: &gtk::Widget) -> Option<gtk::Button> {
        if let Some(button) = widget.downcast_ref::<gtk::Button>()
            && button.label().as_deref() == Some("Close")
        {
            return Some(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(button) = close_button(&current) {
                return Some(button);
            }
            child = current.next_sibling();
        }
        None
    }

    /// Every shared error notification should preserve literal technical details and use the
    /// same neutral acknowledgment, with Enter and Escape both assigned to Close.
    #[gtk::test]
    fn standard_error_alert_preserves_text_and_close_defaults() {
        adw::init().expect("libadwaita initializes");
        let dialog = AkhErrorDialog::new("Error: <file> & details").with_title("Open Report");
        assert_eq!(dialog.alert().heading().as_deref(), Some("Open Report"));
        assert_eq!(dialog.alert().body(), "Error: <file> & details");
        assert!(!dialog.alert().is_body_use_markup());
        assert_eq!(dialog.alert().response_label("close"), "Close");
        assert_eq!(dialog.alert().default_response().as_deref(), Some("close"));
        assert_eq!(dialog.alert().close_response(), "close");
        assert_eq!(dialog.alert().response_appearance("close"), adw::ResponseAppearance::Default);
        assert!(dialog.alert().extra_child().is_none(), "Errors use the standard text-only body.");
    }

    /// Action-specific headings must survive conversion, and Close must dismiss a modal window
    /// without destroying its parent, which may contain work the user needs to correct.
    #[gtk::test]
    fn standard_error_alert_keeps_parent_and_uses_action_heading() {
        adw::init().expect("libadwaita initializes");
        let parent = gtk::Window::new();
        parent.present();
        let dialog = AkhErrorDialog::new("A query named 'Query 1' already exists.")
            .with_title("Error").with_subtitle("Unable to rename query");
        dialog.show_modal(&parent);
        assert_eq!(dialog.alert().heading().as_deref(), Some("Unable to rename query"));
        assert_eq!(dialog.window().title().as_deref(), Some("Unable to rename query"));
        assert!(dialog.window().is_modal());
        assert_eq!(dialog.window().transient_for().as_ref(), Some(&parent));
        close_button(dialog.window().upcast_ref()).expect("Close is visible").emit_clicked();
        assert!(!dialog.window().is_visible());
        assert!(parent.is_visible(), "Acknowledging an error must retain the parent window.");
        parent.close();
    }
}
