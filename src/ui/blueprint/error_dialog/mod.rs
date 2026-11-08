//! Reusable Blueprint-backed error dialog window.
//!
//! This module owns the dialog wrapper that creates a modal or non-modal GTK
//! window around a Blueprint-defined content widget. The wrapper stays small so
//! later dialog conversions can reuse the same entry point without rebuilding
//! the window layout by hand.

use relm4::gtk::{self, TemplateChild, gdk, glib, prelude::*, subclass::prelude::*};

use crate::ui::{ERROR_DIALOG_STYLE_CLASS, install_error_dialog_css};

const DEFAULT_TITLE: &str = "Error";
const DEFAULT_BUTTON_LABEL: &str = "OK";
const DEFAULT_WINDOW_WIDTH: i32 = 460;
const DEFAULT_WINDOW_HEIGHT: i32 = 200;

/// Returns true when the dialog should treat a key press as unmodified Escape.
fn is_unmodified_escape(key: gdk::Key, modifiers: gdk::ModifierType) -> bool {
    key == gdk::Key::Escape && modifiers.is_empty()
}

/// Runs the shared Escape action for the error dialog.
fn handle_error_escape_keypress(
    window: &gtk::Window,
    esc_closable: &std::rc::Rc<std::cell::RefCell<bool>>,
    close_callback: &std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
) {
    if *esc_closable.borrow() {
        if let Some(callback) = close_callback.take() {
            callback();
        }
        window.close();
    }
}

mod imp {
    use super::*;

    /// Private Blueprint-backed widget that renders the reusable error dialog content.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/error_dialog/error_dialog.blp")]
    pub struct AkhErrorDialogContent {
        #[template_child]
        pub subtitle_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub icon_image: TemplateChild<gtk::Image>,
        #[template_child]
        pub message_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub action_button: TemplateChild<gtk::Button>,
        pub esc_closable: std::cell::Cell<bool>,
        pub close_callback: std::cell::RefCell<Option<Box<dyn Fn()>>>,
        pub escape_controller: std::cell::RefCell<Option<gtk::EventControllerKey>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhErrorDialogContent {
        const NAME: &'static str = "AkhErrorDialogContent";
        type Type = super::AkhErrorDialogContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhErrorDialogContent {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhErrorDialogContent {}
    impl BoxImpl for AkhErrorDialogContent {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed dialog content widget.
    pub struct AkhErrorDialogContent(ObjectSubclass<imp::AkhErrorDialogContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhErrorDialogContent {
    /// Creates a new dialog content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }

    /// Sets the optional subtitle shown above the error message.
    pub(crate) fn set_subtitle_text(&self, subtitle: Option<&str>) {
        let label = &self.imp().subtitle_label;
        match subtitle {
            Some(subtitle) if !subtitle.trim().is_empty() => {
                label.set_label(subtitle);
                label.set_visible(true);
            }
            _ => {
                label.set_label("");
                label.set_visible(false);
            }
        }
    }

    /// Returns the current subtitle text when the subtitle row is visible.
    pub(crate) fn subtitle_text(&self) -> Option<String> {
        if self.imp().subtitle_label.get_visible() {
            Some(self.imp().subtitle_label.text().to_string())
        } else {
            None
        }
    }

    /// Returns whether the optional subtitle row is visible.
    pub(crate) fn is_subtitle_visible(&self) -> bool {
        self.imp().subtitle_label.get_visible()
    }

    /// Writes plain text into the message body.
    pub(crate) fn set_message_plain(&self, message: &str) {
        let label = &self.imp().message_label;
        label.set_use_markup(false);
        label.set_label(message);
    }

    /// Writes Pango markup into the message body.
    pub(crate) fn set_message_markup(&self, markup: &str) {
        let label = &self.imp().message_label;
        label.set_use_markup(true);
        label.set_markup(markup);
    }

    /// Returns the visible message text after the label has rendered it.
    pub(crate) fn message_text(&self) -> String {
        self.imp().message_label.text().to_string()
    }

    /// Returns whether the message label is currently interpreting markup.
    pub(crate) fn message_uses_markup(&self) -> bool {
        self.imp().message_label.uses_markup()
    }

    /// Sets the action button label.
    pub(crate) fn set_button_label(&self, label: &str) {
        self.imp().action_button.set_label(label);
    }

    /// Returns the current action button label.
    pub(crate) fn button_label(&self) -> String {
        self.imp()
            .action_button
            .label()
            .map(|label| label.to_string())
            .unwrap_or_default()
    }

    /// Returns the action button for testing.
    pub(crate) fn action_button(&self) -> &gtk::Button {
        &self.imp().action_button
    }

    /// Sets the optional icon name and toggles the icon visibility accordingly.
    pub(crate) fn set_icon_name(&self, icon_name: Option<&str>) {
        let image = &self.imp().icon_image;
        image.set_icon_name(icon_name);
        image.set_visible(icon_name.is_some());
    }

    /// Returns the current icon name, if one is set.
    pub(crate) fn icon_name(&self) -> Option<String> {
        self.imp()
            .icon_image
            .icon_name()
            .map(|icon_name| icon_name.to_string())
    }

    /// Returns whether the icon is currently visible.
    pub(crate) fn is_icon_visible(&self) -> bool {
        self.imp().icon_image.get_visible()
    }

    /// Connects the primary action button to the provided callback.
    pub(crate) fn connect_action_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp()
            .action_button
            .connect_clicked(move |_| callback());
    }

    /// Sets whether pressing Escape closes the dialog.
    pub(crate) fn set_esc_closable(&self, esc_closable: bool) {
        self.imp().esc_closable.set(esc_closable);
    }

    /// Returns whether pressing Escape closes the dialog.
    pub(crate) fn is_esc_closable(&self) -> bool {
        self.imp().esc_closable.get()
    }
}

/// Reusable error dialog wrapper that owns the window and the Blueprint content.
pub(crate) struct AkhErrorDialog {
    window: gtk::Window,
    content: AkhErrorDialogContent,
    esc_closable: std::rc::Rc<std::cell::RefCell<bool>>,
    close_callback: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
}

impl AkhErrorDialog {
    /// Creates a new error dialog with the default title and OK button.
    pub(crate) fn new(message_text: impl Into<String>) -> Self {
        let window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title(DEFAULT_TITLE)
            .default_width(DEFAULT_WINDOW_WIDTH)
            .default_height(DEFAULT_WINDOW_HEIGHT)
            .build();

        let content = AkhErrorDialogContent::new();
        content.add_css_class(ERROR_DIALOG_STYLE_CLASS);
        content.imp().subtitle_label.add_css_class("heading");
        content.set_esc_closable(true);
        content.set_subtitle_text(None);
        content.set_message_plain(&message_text.into());
        content.set_button_label(DEFAULT_BUTTON_LABEL);
        content.set_icon_name(None);

        window.set_child(Some(&content));

        let esc_closable = std::rc::Rc::new(std::cell::RefCell::new(content.is_esc_closable()));
        let dialog = Self {
            window,
            content,
            esc_closable,
            close_callback: std::rc::Rc::new(std::cell::RefCell::new(None)),
        };
        dialog.install_close_handler();
        dialog.install_escape_handler();
        dialog
    }

    /// Returns the underlying GTK window for test assertions and presentation.
    pub(crate) fn window(&self) -> &gtk::Window {
        &self.window
    }

    /// Returns the Blueprint-backed dialog content for test assertions.
    pub(crate) fn content(&self) -> &AkhErrorDialogContent {
        &self.content
    }

    /// Returns the escape controller for testing.
    pub(crate) fn escape_controller(&self) -> Option<gtk::EventControllerKey> {
        self.content.imp().escape_controller.borrow().clone()
    }

    /// Updates the dialog title used by the window chrome.
    pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
        let title = title.into();
        self.window.set_title(Some(&title));
        self
    }

    /// Updates the optional subtitle shown above the body text.
    pub(crate) fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        let subtitle = subtitle.into();
        self.content.set_subtitle_text(Some(&subtitle));
        self
    }

    /// Updates the action button label.
    pub(crate) fn with_button_label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.content.set_button_label(&label);
        self
    }

    /// Shows the optional icon using a built-in GTK icon name.
    pub(crate) fn with_icon_name(mut self, icon_name: impl Into<String>) -> Self {
        let icon_name = icon_name.into();
        self.content.set_icon_name(Some(&icon_name));
        self
    }

    /// Replaces the message body with formatted Pango markup.
    pub(crate) fn with_markup_message(mut self, markup: impl Into<String>) -> Self {
        let markup = markup.into();
        self.content.set_message_markup(&markup);
        self
    }

    /// Presents the dialog without making it transient or modal.
    pub(crate) fn show(&self) {
        install_error_dialog_css(&gtk::prelude::WidgetExt::display(&self.window));
        self.window.present();
    }

    /// Presents the dialog modally relative to the supplied parent window.
    pub(crate) fn show_modal<W: IsA<gtk::Window>>(&self, parent: &W) {
        install_error_dialog_css(&gtk::prelude::WidgetExt::display(parent.as_ref()));
        self.window.set_modal(true);
        self.window.set_transient_for(Some(parent));
        self.window.present();
    }

    /// Sets whether pressing Escape closes the dialog.
    pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
        *self.esc_closable.borrow_mut() = esc_closable;
        self.content.set_esc_closable(esc_closable);
        self
    }

    /// Sets a callback that runs when the dialog closes.
    pub(crate) fn with_close_callback<F: Fn() + 'static>(mut self, callback: F) -> Self {
        self.close_callback.replace(Some(Box::new(callback)));
        self
    }

    /// Connects the action button so the wrapper closes its owned window.
    fn install_close_handler(&self) {
        let window = self.window.clone();
        let close_callback = self.close_callback.clone();
        self.content.connect_action_clicked(move || {
            if let Some(callback) = close_callback.take() {
                callback();
            }
            window.close();
        });
    }

    /// Installs the Escape key handler unconditionally.
    fn install_escape_handler(&self) {
        let window = self.window.clone();
        let esc_closable = self.esc_closable.clone();
        let close_callback = self.close_callback.clone();
        let key_controller = gtk::EventControllerKey::new();
        key_controller.connect_key_pressed(move |_, key, _, modifiers| {
            if is_unmodified_escape(key, modifiers) {
                handle_error_escape_keypress(&window, &esc_closable, &close_callback);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        self.window.add_controller(key_controller.clone());
        self.content
            .imp()
            .escape_controller
            .replace(Some(key_controller));
    }

    /// Handles Escape key press based on the esc_closable flag.
    /// This is the central decision point for whether Escape closes the dialog.
    pub(crate) fn handle_escape_keypress(&self) {
        handle_error_escape_keypress(&self.window, &self.esc_closable, &self.close_callback);
    }

    /// Returns true when the supplied key press should be forwarded to Escape handling.
    pub(crate) fn should_forward_escape_keypress(
        key: gdk::Key,
        modifiers: gdk::ModifierType,
    ) -> bool {
        is_unmodified_escape(key, modifiers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use relm4::gtk::prelude::{GtkWindowExt, WidgetExt};

    /// Verifies the dialog keeps the default title, button label, and plain message path.
    #[gtk::test]
    fn constructs_with_default_title_button_and_plain_message() {
        let dialog = AkhErrorDialog::new("Plain message");

        assert_eq!(
            dialog.window().title().as_deref(),
            Some(DEFAULT_TITLE),
            "The dialog should default its window title to the standard error title."
        );
        assert_eq!(
            dialog.content().message_text(),
            "Plain message",
            "The dialog should render the plain message text without markup."
        );
        assert!(
            !dialog.content().message_uses_markup(),
            "Plain text should leave the message label in non-markup mode."
        );
        assert_eq!(
            dialog.content().button_label(),
            DEFAULT_BUTTON_LABEL,
            "The action button should default to the expected OK copy."
        );
        assert!(
            dialog.content().icon_name().is_none(),
            "The dialog should not show an icon unless the caller opts in."
        );
        assert!(
            !dialog.content().is_icon_visible(),
            "The icon widget should remain hidden until an icon name is supplied."
        );
        assert!(
            !dialog.content().is_subtitle_visible(),
            "The optional subtitle should be hidden unless the caller supplies one."
        );
        assert!(
            dialog.content().subtitle_text().is_none(),
            "The dialog body should not render the window title as a subtitle."
        );
    }

    /// Verifies custom titles, subtitles, button labels, icons, and markup messages all flow into the dialog.
    #[gtk::test]
    fn supports_custom_title_button_icon_and_markup_message() {
        let dialog = AkhErrorDialog::new("Plain fallback")
            .with_title("Rename Query")
            .with_subtitle("Unable to rename query")
            .with_button_label("Revert")
            .with_icon_name("dialog-warning-symbolic")
            .with_markup_message("<b>Important:</b> <span foreground=\"red\">check this</span>");

        assert_eq!(
            dialog.window().title().as_deref(),
            Some("Rename Query"),
            "The custom title should be applied to the visible window chrome."
        );
        assert_eq!(
            dialog.content().subtitle_text().as_deref(),
            Some("Unable to rename query"),
            "The subtitle should be rendered separately from the window title."
        );
        assert!(
            dialog.content().is_subtitle_visible(),
            "The subtitle row should become visible once the caller supplies text."
        );
        assert_eq!(
            dialog.content().button_label(),
            "Revert",
            "The custom action button copy should be applied."
        );
        assert_eq!(
            dialog.content().icon_name().as_deref(),
            Some("dialog-warning-symbolic"),
            "The icon image should use the requested built-in GTK icon name."
        );
        assert!(
            dialog.content().is_icon_visible(),
            "The icon should become visible once the caller supplies one."
        );
        assert!(
            dialog.content().message_uses_markup(),
            "Markup messages should switch the message label into markup mode."
        );
        assert!(
            dialog.content().message_text().contains("Important"),
            "The rendered label text should still contain the formatted message content."
        );
    }

    /// Verifies Escape-to-close can be enabled and pressed to close the dialog.
    #[gtk::test]
    fn escape_closing_invokes_close_callback_when_enabled() {
        let callback_called = std::rc::Rc::new(std::cell::Cell::new(false));
        let callback_called_clone = callback_called.clone();

        let dialog = AkhErrorDialog::new("Test message")
            .with_esc_closable(true)
            .with_close_callback(move || {
                callback_called_clone.set(true);
            });

        // Verify Escape closing is enabled
        assert!(
            dialog.content().is_esc_closable(),
            "Escape closing should be enabled when with_esc_closable(true) is called."
        );

        assert!(
            AkhErrorDialog::should_forward_escape_keypress(
                gdk::Key::Escape,
                gdk::ModifierType::empty()
            ),
            "Unmodified Escape should be forwarded to Escape handling."
        );
        assert!(
            !AkhErrorDialog::should_forward_escape_keypress(
                gdk::Key::Escape,
                gdk::ModifierType::CONTROL_MASK
            ),
            "Modified Escape should not be forwarded to Escape handling."
        );
        assert!(
            !AkhErrorDialog::should_forward_escape_keypress(
                gdk::Key::Return,
                gdk::ModifierType::empty()
            ),
            "Non-Escape keys should not be forwarded to Escape handling."
        );

        dialog.handle_escape_keypress();
        assert!(
            callback_called.get(),
            "The close callback should be invoked when Escape closing is enabled."
        );
    }

    /// Verifies escape closing is enabled by default when with_esc_closable() is not called.
    #[gtk::test]
    fn escape_closing_is_enabled_by_default() {
        let dialog = AkhErrorDialog::new("Test message");

        assert!(
            dialog.content().is_esc_closable(),
            "Escape closing should be enabled by default."
        );
    }

    /// Verifies escape closing can be disabled and ignores Escape keypresses.
    #[gtk::test]
    fn escape_closing_can_be_disabled() {
        let callback_called = std::rc::Rc::new(std::cell::Cell::new(false));
        let callback_called_clone = callback_called.clone();

        let dialog = AkhErrorDialog::new("Test message")
            .with_esc_closable(false)
            .with_close_callback(move || {
                callback_called_clone.set(true);
            });

        // Verify Escape closing is disabled
        assert!(
            !dialog.content().is_esc_closable(),
            "Escape closing should be disabled when with_esc_closable(false) is called."
        );

        assert!(
            AkhErrorDialog::should_forward_escape_keypress(
                gdk::Key::Escape,
                gdk::ModifierType::empty()
            ),
            "Unmodified Escape should still be recognized by the key filter."
        );
        assert!(
            !AkhErrorDialog::should_forward_escape_keypress(
                gdk::Key::Escape,
                gdk::ModifierType::CONTROL_MASK
            ),
            "Modified Escape should still be rejected by the key filter."
        );
        assert!(
            !AkhErrorDialog::should_forward_escape_keypress(
                gdk::Key::Return,
                gdk::ModifierType::empty()
            ),
            "Non-Escape keys should still be rejected by the key filter."
        );

        dialog.handle_escape_keypress();
        assert!(
            !callback_called.get(),
            "The close callback should not be invoked when Escape closing is disabled."
        );
    }

    /// Verifies the close callback runs when the dialog closes.
    #[gtk::test]
    fn close_callback_runs_on_close() {
        let callback_called = std::rc::Rc::new(std::cell::Cell::new(false));
        let callback_called_clone = callback_called.clone();
        {
            let dialog = AkhErrorDialog::new("Test message").with_close_callback(move || {
                callback_called_clone.set(true);
            });

            dialog.show();
            assert!(
                dialog.window().is_visible(),
                "The error dialog should be visible before the action button is clicked."
            );

            dialog.content().action_button().emit_clicked();
            glib::MainContext::default().iteration(false);
            assert!(
                !dialog.window().is_visible(),
                "The error dialog should close after the action button is clicked."
            );
        }

        // The close callback should have been called when the action button was clicked
        assert!(
            callback_called.get(),
            "The close callback should have run when the dialog was closed."
        );
    }

    /// Verifies the action button still closes the dialog when no close callback is registered.
    #[gtk::test]
    fn action_button_closes_without_a_close_callback() {
        let dialog = AkhErrorDialog::new("Test message");
        dialog.show();
        assert!(
            dialog.window().is_visible(),
            "The error dialog should be visible before the action button is clicked."
        );

        dialog.content().action_button().emit_clicked();
        glib::MainContext::default().iteration(false);
        assert!(
            !dialog.window().is_visible(),
            "The error dialog should close even when no close callback is registered."
        );
    }
}
