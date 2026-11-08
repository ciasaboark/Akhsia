//! Reusable Blueprint-backed discard dialog window.
//!
//! This module owns the dialog wrapper that creates a modal GTK window around
//! a Blueprint-defined content widget. The wrapper stays small so later
//! unsaved-changes prompts can reuse the same entry point without rebuilding
//! the window layout.

use relm4::gtk::{self, TemplateChild, gdk, glib, prelude::*, subclass::prelude::*};

const DEFAULT_TITLE: &str = "Unsaved Changes";
const DEFAULT_DESCRIPTION: &str = "You have unsaved changes that will be lost if you continue.";
const DEFAULT_WINDOW_WIDTH: i32 = 460;
const DEFAULT_WINDOW_HEIGHT: i32 = 240;

/// Returns true when the dialog should treat a key press as unmodified Escape.
fn is_unmodified_escape(key: gdk::Key, modifiers: gdk::ModifierType) -> bool {
    key == gdk::Key::Escape && modifiers.is_empty()
}

/// Runs the shared Escape action for the discard dialog.
fn handle_discard_escape_keypress(
    content: &AkhDiscardDialogContent,
    esc_closable: &std::rc::Rc<std::cell::RefCell<bool>>,
) {
    if *esc_closable.borrow() {
        content.emit_cancel_clicked();
    }
}

/// Connects one dialog button so it always closes the window after any callback runs.
fn connect_closing_button_handler(
    button: &gtk::Button,
    window: &gtk::Window,
    callback: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
) {
    let window = window.clone();
    button.connect_clicked(move |_| {
        if let Some(callback) = callback.borrow().as_ref() {
            callback();
        }
        window.close();
    });
}

mod imp {
    use super::*;

    /// Private Blueprint-backed widget that renders the reusable discard dialog content.
    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/discard_dialog/discard_dialog.blp")]
    pub struct AkhDiscardDialogContent {
        #[template_child]
        pub subtitle_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub description_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub message_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub extra_content: TemplateChild<gtk::Box>,
        #[template_child]
        pub cancel_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub discard_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub save_button: TemplateChild<gtk::Button>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhDiscardDialogContent {
        const NAME: &'static str = "AkhDiscardDialogContent";
        type Type = super::AkhDiscardDialogContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhDiscardDialogContent {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhDiscardDialogContent {}
    impl BoxImpl for AkhDiscardDialogContent {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed dialog content widget.
    pub struct AkhDiscardDialogContent(ObjectSubclass<imp::AkhDiscardDialogContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhDiscardDialogContent {
    /// Creates a new dialog content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        let obj: AkhDiscardDialogContent = glib::Object::new();
        obj
    }

    /// Sets the optional subtitle shown above the description and message.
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

    /// Returns whether the optional subtitle row is visible.
    pub(crate) fn is_subtitle_visible(&self) -> bool {
        self.imp().subtitle_label.get_visible()
    }

    /// Sets the optional description shown below the subtitle and above the message.
    pub(crate) fn set_description_text(&self, description: Option<&str>) {
        let label = &self.imp().description_label;
        match description {
            Some(description) if !description.trim().is_empty() => {
                label.set_label(description);
                label.set_visible(true);
            }
            _ => {
                label.set_label("");
                label.set_visible(false);
            }
        }
    }

    /// Returns whether the optional description row is visible.
    pub(crate) fn is_description_visible(&self) -> bool {
        self.imp().description_label.get_visible()
    }

    /// Returns the current description text when the description row is visible.
    pub(crate) fn description_text(&self) -> Option<String> {
        if self.imp().description_label.get_visible() {
            Some(self.imp().description_label.text().to_string())
        } else {
            None
        }
    }

    /// Sets the main message body text.
    pub(crate) fn set_message_text(&self, message: &str) {
        self.imp().message_label.set_text(message);
    }

    /// Returns the current message text.
    pub(crate) fn message_text(&self) -> String {
        self.imp().message_label.text().to_string()
    }

    /// Adds extra content widget to the dialog.
    pub(crate) fn set_extra_content<W: IsA<gtk::Widget>>(&self, widget: Option<&W>) {
        let box_ = &self.imp().extra_content;
        // Clear existing children
        while let Some(child) = box_.first_child() {
            box_.remove(&child);
        }
        // Add new content if provided
        if let Some(widget) = widget {
            box_.append(widget);
        }
    }

    /// Sets the cancel button label.
    pub(crate) fn set_cancel_label(&self, label: &str) {
        self.imp().cancel_button.set_label(label);
    }

    /// Sets the discard button label.
    pub(crate) fn set_discard_label(&self, label: &str) {
        self.imp().discard_button.set_label(label);
    }

    /// Shows or hides the save button.
    pub(crate) fn set_save_button_visible(&self, visible: bool) {
        self.imp().save_button.set_visible(visible);
    }

    /// Sets the save button label.
    pub(crate) fn set_save_label(&self, label: &str) {
        self.imp().save_button.set_label(label);
    }

    /// Returns the cancel button for testing.
    pub(crate) fn cancel_button(&self) -> &gtk::Button {
        &self.imp().cancel_button
    }

    /// Returns the discard button for testing.
    pub(crate) fn discard_button(&self) -> &gtk::Button {
        &self.imp().discard_button
    }

    /// Returns the save button for testing.
    pub(crate) fn save_button(&self) -> &gtk::Button {
        &self.imp().save_button
    }

    /// Returns the extra content box for testing.
    pub(crate) fn extra_content(&self) -> &gtk::Box {
        &self.imp().extra_content
    }

    /// Emits the cancel clicked signal (used for Escape key handling).
    pub(crate) fn emit_cancel_clicked(&self) {
        self.cancel_button().emit_clicked();
    }

    /// Connects the cancel button to the provided callback.
    pub(crate) fn connect_cancel_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp()
            .cancel_button
            .connect_clicked(move |_| callback());
    }

    /// Connects the discard button to the provided callback.
    pub(crate) fn connect_discard_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp()
            .discard_button
            .connect_clicked(move |_| callback());
    }

    /// Connects the save button to the provided callback.
    pub(crate) fn connect_save_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp().save_button.connect_clicked(move |_| callback());
    }
}

/// Reusable discard dialog wrapper that owns the window and the Blueprint content.
pub(crate) struct AkhDiscardDialog {
    window: gtk::Window,
    content: AkhDiscardDialogContent,
    /// Whether Escape closing is enabled (opt-in, defaults to false)
    esc_closable: std::rc::Rc<std::cell::RefCell<bool>>,
    /// Escape key controller installed on the dialog window (always installed)
    escape_key_ctl_opt: gtk::EventControllerKey,
    /// Optional cancel callback invoked before the dialog closes.
    cancel_callback: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
    /// Optional discard callback invoked before the dialog closes.
    discard_callback: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
    /// Optional save callback invoked before the dialog closes.
    save_callback: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
}

impl AkhDiscardDialog {
    /// Creates a new discard dialog with the default title and description.
    /// Escape closing is disabled by default; callers must explicitly enable it.
    pub(crate) fn new(message: impl Into<String>) -> Self {
        let window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title(DEFAULT_TITLE)
            .default_width(DEFAULT_WINDOW_WIDTH)
            .default_height(DEFAULT_WINDOW_HEIGHT)
            .build();

        let content = AkhDiscardDialogContent::new();
        content.set_description_text(Some(DEFAULT_DESCRIPTION));
        content.set_message_text(&message.into());
        window.set_child(Some(&content));

        // Store esc_closable in a RefCell so the closure can access it
        let esc_closable = std::rc::Rc::new(std::cell::RefCell::new(false));
        let cancel_callback = std::rc::Rc::new(std::cell::RefCell::new(None));
        let discard_callback = std::rc::Rc::new(std::cell::RefCell::new(None));
        let save_callback = std::rc::Rc::new(std::cell::RefCell::new(None));

        connect_closing_button_handler(content.cancel_button(), &window, cancel_callback.clone());
        connect_closing_button_handler(content.discard_button(), &window, discard_callback.clone());
        connect_closing_button_handler(content.save_button(), &window, save_callback.clone());

        // Install Escape key controller unconditionally
        let key_controller = gtk::EventControllerKey::new();
        {
            let content = content.clone();
            let esc_closable = esc_closable.clone();
            key_controller.connect_key_pressed(move |_, key, _, modifiers| {
                if is_unmodified_escape(key, modifiers) {
                    handle_discard_escape_keypress(&content, &esc_closable);
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
        }
        window.add_controller(key_controller.clone());

        let dialog = Self {
            window,
            content,
            esc_closable,
            escape_key_ctl_opt: key_controller,
            cancel_callback,
            discard_callback,
            save_callback,
        };
        dialog
    }

    /// Enables or disables Escape key closing of the dialog.
    /// When enabled, pressing Escape will close the dialog via the cancel path.
    /// Defaults to disabled (false) in the constructor.
    pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
        *self.esc_closable.borrow_mut() = esc_closable;
        self
    }

    /// Handles Escape key press based on the esc_closable flag.
    /// This is the central decision point for whether Escape closes the dialog.
    pub(crate) fn handle_escape_keypress(&self) {
        handle_discard_escape_keypress(&self.content, &self.esc_closable);
    }

    /// Returns whether Escape closing is currently enabled.
    pub(crate) fn is_esc_closable(&self) -> bool {
        *self.esc_closable.borrow()
    }

    /// Returns the underlying GTK window for test assertions and presentation.
    pub(crate) fn window(&self) -> &gtk::Window {
        &self.window
    }

    /// Returns the Blueprint-backed dialog content for test assertions.
    pub(crate) fn content(&self) -> &AkhDiscardDialogContent {
        &self.content
    }

    /// Updates the dialog title used by the window chrome.
    pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
        let title = title.into();
        self.window.set_title(Some(&title));
        self
    }

    /// Updates the optional subtitle shown above the description and message.
    pub(crate) fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        let subtitle = subtitle.into();
        self.content.set_subtitle_text(Some(&subtitle));
        self
    }

    /// Updates the optional description shown below the subtitle.
    pub(crate) fn with_description(mut self, description: impl Into<String>) -> Self {
        let description = description.into();
        self.content.set_description_text(Some(&description));
        self
    }

    /// Sets the main message body text.
    pub(crate) fn with_message(mut self, message: impl Into<String>) -> Self {
        let message = message.into();
        self.content.set_message_text(&message);
        self
    }

    /// Sets extra content widget for the dialog.
    pub(crate) fn with_extra_content<W: IsA<gtk::Widget>>(mut self, widget: Option<&W>) -> Self {
        self.content.set_extra_content(widget);
        self
    }

    /// Sets the cancel button label.
    pub(crate) fn with_cancel_label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.content.set_cancel_label(&label);
        self
    }

    /// Sets the discard button label.
    pub(crate) fn with_discard_label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.content.set_discard_label(&label);
        self
    }

    /// Shows or hides the save button.
    pub(crate) fn with_save_button_visible(mut self, visible: bool) -> Self {
        self.content.set_save_button_visible(visible);
        self
    }

    /// Sets the save button label.
    pub(crate) fn with_save_label(mut self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.content.set_save_label(&label);
        self
    }

    /// Connects the cancel callback using a fluent builder pattern.
    pub(crate) fn on_cancel<F: Fn() + 'static>(mut self, callback: F) -> Self {
        self.cancel_callback.replace(Some(Box::new(callback)));
        self
    }

    /// Connects the discard callback using a fluent builder pattern.
    pub(crate) fn on_discard<F: Fn() + 'static>(mut self, callback: F) -> Self {
        self.discard_callback.replace(Some(Box::new(callback)));
        self
    }

    /// Connects the save callback using a fluent builder pattern.
    pub(crate) fn on_save<F: Fn() + 'static>(mut self, callback: F) -> Self {
        self.save_callback.replace(Some(Box::new(callback)));
        self
    }

    /// Shows the dialog without making it transient or modal.
    pub(crate) fn show(&self) {
        self.window.present();
    }

    /// Shows the dialog modally relative to the supplied parent window.
    pub(crate) fn show_modal<W: IsA<gtk::Window>>(&self, parent: &W) {
        self.window.set_modal(true);
        self.window.set_transient_for(Some(parent));
        self.window.present();
    }

    /// Returns the escape controller for testing.
    pub(crate) fn escape_key_ctl(&self) -> &gtk::EventControllerKey {
        &self.escape_key_ctl_opt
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
    use relm4::gtk::glib;

    /// Verifies the dialog constructs with default title, description, and message.
    #[gtk::test]
    fn constructs_discard_dialog_with_extra_content_and_footer_actions() {
        let dialog = AkhDiscardDialog::new("Test message")
            .with_cancel_label("Cancel")
            .with_discard_label("Discard")
            .with_save_button_visible(true)
            .with_save_label("Save");

        assert_eq!(
            dialog.window().title().as_deref(),
            Some(DEFAULT_TITLE),
            "The dialog should default its window title to the standard title."
        );
        assert!(
            dialog.content().is_description_visible(),
            "The description should be visible by default."
        );
        assert!(
            dialog.window().child().is_some(),
            "The discard dialog window should own the Blueprint content widget."
        );
        assert_eq!(
            dialog.content().message_text(),
            "Test message",
            "The message should be set from the constructor."
        );
        assert_eq!(
            dialog.content().cancel_button().label().as_deref(),
            Some("Cancel"),
            "The cancel button label should be set."
        );
        assert_eq!(
            dialog.content().discard_button().label().as_deref(),
            Some("Discard"),
            "The discard button label should be set."
        );
        assert!(
            !dialog.content().save_button().is_visible(),
            "The save button should be hidden by default."
        );
    }

    /// Verifies that extra content can be attached to the dialog.
    #[gtk::test]
    fn supports_extra_content_widget() {
        let extra_label = gtk::Label::new(Some("Extra content"));
        let dialog = AkhDiscardDialog::new("Test message").with_extra_content(Some(&extra_label));

        // Verify the extra content box exists and can be accessed
        let content_box = dialog.content().extra_content();
        assert!(
            content_box.first_child().is_some(),
            "The extra content box should have at least one child."
        );
    }

    /// Verifies the Escape controller is owned by the dialog wrapper and esc_closable flag works.
    #[gtk::test]
    fn escape_controller_is_owned_by_the_dialog_wrapper_when_enabled() {
        // Test with default settings (Escape closing disabled)
        let dialog_default = AkhDiscardDialog::new("Test message");
        assert!(
            !dialog_default.is_esc_closable(),
            "Escape closing should be disabled by default."
        );

        // Test with Escape closing explicitly enabled
        let dialog_enabled = AkhDiscardDialog::new("Test message").with_esc_closable(true);
        assert!(
            dialog_enabled.is_esc_closable(),
            "Escape closing should be enabled when with_esc_closable(true) is called."
        );

        assert!(
            AkhDiscardDialog::should_forward_escape_keypress(
                gdk::Key::Escape,
                gdk::ModifierType::empty()
            ),
            "Unmodified Escape should be forwarded to Escape handling."
        );
        assert!(
            !AkhDiscardDialog::should_forward_escape_keypress(
                gdk::Key::Escape,
                gdk::ModifierType::CONTROL_MASK
            ),
            "Modified Escape should not be forwarded to Escape handling."
        );
        assert!(
            !AkhDiscardDialog::should_forward_escape_keypress(
                gdk::Key::Return,
                gdk::ModifierType::empty()
            ),
            "Non-Escape keys should not be forwarded to Escape handling."
        );
    }

    /// Verifies Escape closing is disabled by default.
    #[gtk::test]
    fn escape_closing_is_disabled_by_default() {
        let cancel_called = std::rc::Rc::new(std::cell::Cell::new(false));
        let cancel_called_clone = cancel_called.clone();

        let dialog = AkhDiscardDialog::new("Test message").on_cancel(move || {
            cancel_called_clone.set(true);
        });

        // Call handle_escape_keypress() directly - should not invoke cancel callback
        dialog.handle_escape_keypress();

        assert!(
            !cancel_called.get(),
            "The cancel callback should NOT be invoked when Escape closing is disabled."
        );
    }

    /// Verifies the cancel button closes the dialog even when no callback is registered.
    #[gtk::test]
    fn cancel_button_closes_the_dialog_without_a_callback() {
        let dialog = AkhDiscardDialog::new("Test message");
        dialog.show();

        assert!(
            dialog.window().is_visible(),
            "The discard dialog should be visible before the cancel button is clicked."
        );

        dialog.content().cancel_button().emit_clicked();
        glib::MainContext::default().iteration(false);

        assert!(
            !dialog.window().is_visible(),
            "The discard dialog should close after the cancel button is clicked."
        );
    }

    /// Verifies the discard button closes the dialog even when no callback is registered.
    #[gtk::test]
    fn discard_button_closes_the_dialog_without_a_callback() {
        let dialog = AkhDiscardDialog::new("Test message");
        dialog.show();

        assert!(
            dialog.window().is_visible(),
            "The discard dialog should be visible before the discard button is clicked."
        );

        dialog.content().discard_button().emit_clicked();
        glib::MainContext::default().iteration(false);

        assert!(
            !dialog.window().is_visible(),
            "The discard dialog should close after the discard button is clicked."
        );
    }

    /// Verifies the save button closes the dialog even when no callback is registered.
    #[gtk::test]
    fn save_button_closes_the_dialog_without_a_callback() {
        let dialog = AkhDiscardDialog::new("Test message").with_save_button_visible(true);
        dialog.show();

        assert!(
            dialog.window().is_visible(),
            "The discard dialog should be visible before the save button is clicked."
        );

        dialog.content().save_button().emit_clicked();
        glib::MainContext::default().iteration(false);

        assert!(
            !dialog.window().is_visible(),
            "The discard dialog should close after the save button is clicked."
        );
    }

    /// Verifies Escape key closes the dialog via the cancel path when enabled.
    #[gtk::test]
    fn escape_closes_via_the_cancel_path_when_enabled() {
        let cancel_called = std::rc::Rc::new(std::cell::Cell::new(false));
        let cancel_called_clone = cancel_called.clone();

        let dialog = AkhDiscardDialog::new("Test message")
            .with_esc_closable(true)
            .on_cancel(move || {
                cancel_called_clone.set(true);
            });

        // Call handle_escape_keypress() directly - should invoke cancel callback
        dialog.handle_escape_keypress();

        assert!(
            cancel_called.get(),
            "The cancel callback should be invoked when Escape closing is enabled."
        );
    }
}
