//! Reusable Blueprint-backed alert dialog window.
//!
//! This module owns a generic modal GTK window with a Blueprint-defined body
//! host and footer button row. Callers can provide plain-text message content,
//! explicit trusted Pango markup, or a custom body widget, then add, remove,
//! or reassign cancel, primary, and secondary footer buttons as needed.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, gdk, glib, prelude::*, subclass::prelude::*};

const DEFAULT_TITLE: &str = "Alert";
const DEFAULT_WINDOW_WIDTH: i32 = 520;
const DEFAULT_WINDOW_HEIGHT: i32 = 240;

/// Internal button roles managed by the reusable alert dialog.
#[derive(Clone, Copy)]
enum AlertButtonRole {
    /// The optional cancel button.
    Cancel,
    /// The optional primary button.
    Primary,
    /// One of the optional secondary buttons.
    Secondary,
}

/// Stores one dialog button and the callback tied to it.
struct AlertDialogButtonState {
    /// The GTK button displayed in the dialog.
    button: gtk::Button,
    /// The callback invoked when the button is clicked.
    callback: Rc<RefCell<Option<Box<dyn Fn()>>>>,
    /// Weak reference to the dialog window for closing after callback.
    window: Option<gtk::Window>,
}

impl AlertDialogButtonState {
    /// Creates one GTK button and wires it to the supplied callback cell.
    fn new(label: &str, style_class: Option<&str>, window: gtk::Window) -> Self {
        let button = gtk::Button::with_label(label);
        if let Some(style_class) = style_class {
            button.add_css_class(style_class);
        }

        let callback: Rc<RefCell<Option<Box<dyn Fn()>>>> = Rc::new(RefCell::new(None));
        {
            let callback = callback.clone();
            let window = window.clone();
            button.connect_clicked(move |_| {
                if let Some(callback) = callback.borrow().as_ref() {
                    callback();
                }
                window.close();
            });
        }

        Self {
            button,
            callback,
            window: Some(window),
        }
    }

    /// Creates a button without a window reference (for tests).
    fn new_without_window(label: &str, style_class: Option<&str>) -> Self {
        let button = gtk::Button::with_label(label);
        if let Some(style_class) = style_class {
            button.add_css_class(style_class);
        }

        let callback: Rc<RefCell<Option<Box<dyn Fn()>>>> = Rc::new(RefCell::new(None));
        {
            let callback = callback.clone();
            button.connect_clicked(move |_| {
                if let Some(callback) = callback.borrow().as_ref() {
                    callback();
                }
            });
        }

        Self {
            button,
            callback,
            window: None,
        }
    }

    /// Returns the GTK button for external access.
    fn button(&self) -> gtk::Button {
        self.button.clone()
    }

    /// Replaces the stored callback with a new one.
    fn set_callback<F: Fn() + 'static>(&self, callback: F) {
        self.callback.replace(Some(Box::new(callback)));
    }

    /// Clears the stored callback so removed buttons no longer dispatch.
    fn clear_callback(&self) {
        self.callback.replace(None);
    }
}

/// Returns true when the dialog should treat a key press as unmodified Escape.
fn is_unmodified_escape(key: gdk::Key, modifiers: gdk::ModifierType) -> bool {
    key == gdk::Key::Escape && modifiers.is_empty()
}

/// Runs the shared Escape action for the alert dialog.
fn handle_alert_escape_keypress(
    window: &gtk::Window,
    content: &AkhAlertDialogContent,
    esc_closable: &Rc<RefCell<bool>>,
) {
    if *esc_closable.borrow() {
        if let Some(cancel_btn) = content.cancel_button() {
            cancel_btn.emit_clicked();
        } else {
            window.close();
        }
    }
}

mod imp {
    use super::*;

    /// Private Blueprint-backed widget that renders the reusable alert dialog body and footer.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/alert_dialog/alert_dialog.blp")]
    pub struct AkhAlertDialogContent {
        #[template_child]
        pub body_host: TemplateChild<gtk::Box>,
        #[template_child]
        pub button_bar: TemplateChild<gtk::Box>,
        #[template_child]
        pub cancel_host: TemplateChild<gtk::Box>,
        #[template_child]
        pub secondary_host: TemplateChild<gtk::Box>,
        #[template_child]
        pub primary_host: TemplateChild<gtk::Box>,
        /// Stored cancel button state, if one has been installed.
        pub cancel_button: RefCell<Option<AlertDialogButtonState>>,
        /// Stored primary button state, if one has been installed.
        pub primary_button: RefCell<Option<AlertDialogButtonState>>,
        /// Stored secondary button states in render order.
        pub secondary_buttons: RefCell<Vec<AlertDialogButtonState>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhAlertDialogContent {
        const NAME: &'static str = "AkhAlertDialogContent";
        type Type = super::AkhAlertDialogContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhAlertDialogContent {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhAlertDialogContent {}
    impl BoxImpl for AkhAlertDialogContent {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed alert dialog content widget.
    pub struct AkhAlertDialogContent(ObjectSubclass<imp::AkhAlertDialogContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhAlertDialogContent {
    /// Creates a new alert dialog content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }

    /// Returns the body host container for tests and internal swapping.
    pub(crate) fn body_host(&self) -> &gtk::Box {
        &self.imp().body_host
    }

    /// Returns the button bar container for tests.
    pub(crate) fn button_bar(&self) -> &gtk::Box {
        &self.imp().button_bar
    }

    /// Returns the cancel button host container for tests.
    pub(crate) fn cancel_host(&self) -> &gtk::Box {
        &self.imp().cancel_host
    }

    /// Returns the secondary button host container for tests.
    pub(crate) fn secondary_host(&self) -> &gtk::Box {
        &self.imp().secondary_host
    }

    /// Returns the primary button host container for tests.
    pub(crate) fn primary_host(&self) -> &gtk::Box {
        &self.imp().primary_host
    }

    /// Clears the current body widget from the dialog.
    fn clear_body(&self) {
        let body_host = self.body_host().upcast_ref::<gtk::Widget>();
        while let Some(child) = body_host.first_child() {
            child.unparent();
        }
    }

    /// Replaces the current body widget with a plain-text message label.
    pub(crate) fn set_message_body(&self, message: &str) {
        self.clear_body();

        let label = gtk::Label::new(None);
        label.set_use_markup(false);
        label.set_label(message);
        label.set_wrap(true);
        label.set_xalign(0.0);
        label.set_halign(gtk::Align::Fill);
        label.set_selectable(false);
        self.imp().body_host.append(&label);
    }

    /// Replaces the current body widget with a trusted Pango-markup message label.
    pub(crate) fn set_markup_message_body(&self, markup: &str) {
        self.clear_body();

        let label = gtk::Label::new(None);
        label.set_use_markup(true);
        label.set_markup(markup);
        label.set_wrap(true);
        label.set_xalign(0.0);
        label.set_halign(gtk::Align::Fill);
        label.set_selectable(false);
        self.imp().body_host.append(&label);
    }

    /// Replaces the current body widget with a caller-supplied widget.
    pub(crate) fn set_custom_body<W: IsA<gtk::Widget>>(&self, widget: &W) {
        self.clear_body();
        self.imp().body_host.append(widget);
    }

    /// Returns the cancel button, if it exists.
    pub(crate) fn cancel_button(&self) -> Option<gtk::Button> {
        self.imp()
            .cancel_button
            .borrow()
            .as_ref()
            .map(AlertDialogButtonState::button)
    }

    /// Returns the primary button, if it exists.
    pub(crate) fn primary_button(&self) -> Option<gtk::Button> {
        self.imp()
            .primary_button
            .borrow()
            .as_ref()
            .map(AlertDialogButtonState::button)
    }

    /// Returns the secondary buttons in render order.
    pub(crate) fn secondary_buttons(&self) -> Vec<gtk::Button> {
        self.imp()
            .secondary_buttons
            .borrow()
            .iter()
            .map(AlertDialogButtonState::button)
            .collect()
    }

    /// Returns the button host for the requested single-button role.
    fn single_button_host(&self, role: AlertButtonRole) -> &gtk::Box {
        match role {
            AlertButtonRole::Cancel => self.cancel_host(),
            AlertButtonRole::Primary => self.primary_host(),
            AlertButtonRole::Secondary => self.secondary_host(),
        }
    }

    /// Returns the stored button slot for the requested single-button role.
    fn single_button_slot(
        &self,
        role: AlertButtonRole,
    ) -> &RefCell<Option<AlertDialogButtonState>> {
        match role {
            AlertButtonRole::Cancel => &self.imp().cancel_button,
            AlertButtonRole::Primary => &self.imp().primary_button,
            AlertButtonRole::Secondary => {
                unreachable!("secondary buttons do not have a single slot")
            }
        }
    }

    /// Clears the stored single-button state for the requested role.
    fn remove_single_button(&self, role: AlertButtonRole) {
        let Some(state) = self.single_button_slot(role).borrow_mut().take() else {
            return;
        };

        state.clear_callback();
        state.button().unparent();
    }

    /// Installs or replaces one single-role button.
    fn set_single_button<F: Fn() + 'static>(
        &self,
        role: AlertButtonRole,
        label: &str,
        style_class: Option<&str>,
        callback: F,
        window: &gtk::Window,
    ) {
        self.remove_single_button(role);

        let state = AlertDialogButtonState::new(label, style_class, window.clone());
        state.set_callback(callback);
        self.single_button_host(role).append(&state.button());
        self.single_button_slot(role).replace(Some(state));
    }

    /// Installs or replaces the cancel button.
    pub(crate) fn set_cancel_button<F: Fn() + 'static>(
        &self,
        label: &str,
        callback: F,
        window: &gtk::Window,
    ) {
        self.set_single_button(AlertButtonRole::Cancel, label, None, callback, window);
    }

    /// Installs or replaces the primary button.
    pub(crate) fn set_primary_button<F: Fn() + 'static>(
        &self,
        label: &str,
        callback: F,
        window: &gtk::Window,
    ) {
        self.set_single_button(
            AlertButtonRole::Primary,
            label,
            Some("suggested-action"),
            callback,
            window,
        );
    }

    /// Installs or replaces the primary button with destructive styling.
    pub(crate) fn set_primary_button_destructive<F: Fn() + 'static>(
        &self,
        label: &str,
        callback: F,
        window: &gtk::Window,
    ) {
        self.set_single_button(
            AlertButtonRole::Primary,
            label,
            Some("destructive-action"),
            callback,
            window,
        );
    }

    /// Appends one secondary button in reverse-add visual order.
    pub(crate) fn add_secondary_button<F: Fn() + 'static>(
        &self,
        label: &str,
        callback: F,
        window: &gtk::Window,
    ) {
        let state = AlertDialogButtonState::new(label, None, window.clone());
        state.set_callback(callback);
        self.secondary_host().prepend(&state.button());
        self.imp().secondary_buttons.borrow_mut().insert(0, state);
    }

    /// Removes the cancel button, if present.
    pub(crate) fn remove_cancel_button(&self) {
        self.remove_single_button(AlertButtonRole::Cancel);
    }

    /// Removes the primary button, if present.
    pub(crate) fn remove_primary_button(&self) {
        self.remove_single_button(AlertButtonRole::Primary);
    }

    /// Removes the first secondary button whose label matches the supplied text.
    pub(crate) fn remove_secondary_button(&self, label_text: &str) {
        let mut secondary_buttons = self.imp().secondary_buttons.borrow_mut();
        let Some(index) = secondary_buttons.iter().position(|state| {
            state
                .button()
                .label()
                .as_deref()
                .map(|label| label == label_text)
                .unwrap_or(false)
        }) else {
            return;
        };

        let state = secondary_buttons.remove(index);
        state.clear_callback();
        state.button().unparent();
    }
}

/// Reusable generic alert dialog wrapper that owns the window and the Blueprint content.
pub(crate) struct AkhAlertDialog {
    window: gtk::Window,
    content: AkhAlertDialogContent,
    /// Whether Escape closing is enabled (opt-in, defaults to false)
    esc_closable: Rc<RefCell<bool>>,
    /// Escape key controller installed on the dialog window (always installed)
    escape_key_ctl_opt: gtk::EventControllerKey,
}

impl AkhAlertDialog {
    /// Creates a new generic alert dialog with a default title and window size.
    /// Escape closing is disabled by default; callers must explicitly enable it.
    pub(crate) fn new() -> Self {
        let window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title(DEFAULT_TITLE)
            .default_width(DEFAULT_WINDOW_WIDTH)
            .default_height(DEFAULT_WINDOW_HEIGHT)
            .modal(true)
            .build();

        let content = AkhAlertDialogContent::new();
        window.set_child(Some(&content));

        let esc_closable = Rc::new(RefCell::new(false));
        let key_controller = gtk::EventControllerKey::new();
        {
            let window = window.clone();
            let content = content.clone();
            let esc_closable = esc_closable.clone();
            key_controller.connect_key_pressed(move |_, key, _, modifiers| {
                if !is_unmodified_escape(key, modifiers) {
                    return glib::Propagation::Proceed;
                }
                handle_alert_escape_keypress(&window, &content, &esc_closable);
                glib::Propagation::Stop
            });
        }
        window.add_controller(key_controller.clone());

        Self {
            window,
            content,
            esc_closable,
            escape_key_ctl_opt: key_controller,
        }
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
        handle_alert_escape_keypress(&self.window, &self.content, &self.esc_closable);
    }

    /// Returns true when the supplied key press should be forwarded to Escape handling.
    pub(crate) fn should_forward_escape_keypress(
        key: gdk::Key,
        modifiers: gdk::ModifierType,
    ) -> bool {
        is_unmodified_escape(key, modifiers)
    }

    /// Returns whether Escape closing is currently enabled.
    pub(crate) fn is_esc_closable(&self) -> bool {
        *self.esc_closable.borrow()
    }

    /// Returns the escape controller for testing.
    pub(crate) fn escape_key_ctl(&self) -> &gtk::EventControllerKey {
        &self.escape_key_ctl_opt
    }

    /// Updates the dialog title used by the window chrome.
    pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
        self.window.set_title(Some(&title.into()));
        self
    }

    /// Replaces the body with a plain-text message string.
    pub(crate) fn with_message(mut self, message: impl AsRef<str>) -> Self {
        self.content.set_message_body(message.as_ref());
        self
    }

    /// Replaces the body with a trusted Pango-markup message string.
    pub(crate) fn with_markup_message(mut self, markup: impl AsRef<str>) -> Self {
        self.content.set_markup_message_body(markup.as_ref());
        self
    }

    /// Replaces the body with a caller-supplied widget.
    pub(crate) fn with_body<W: IsA<gtk::Widget>>(mut self, widget: &W) -> Self {
        self.content.set_custom_body(widget);
        self
    }

    /// Adds or replaces the cancel button.
    pub(crate) fn with_cancel_button<F: Fn() + 'static>(
        mut self,
        label: impl AsRef<str>,
        callback: F,
    ) -> Self {
        self.content
            .set_cancel_button(label.as_ref(), callback, &self.window);
        self
    }

    /// Adds or replaces the primary button.
    pub(crate) fn with_primary_button<F: Fn() + 'static>(
        mut self,
        label: impl AsRef<str>,
        callback: F,
    ) -> Self {
        self.content
            .set_primary_button(label.as_ref(), callback, &self.window);
        self
    }

    /// Adds or replaces the primary button with destructive styling.
    pub(crate) fn with_primary_button_destructive<F: Fn() + 'static>(
        mut self,
        label: impl AsRef<str>,
        callback: F,
    ) -> Self {
        self.content
            .set_primary_button_destructive(label.as_ref(), callback, &self.window);
        self
    }

    /// Appends one secondary button.
    pub(crate) fn add_secondary_button<F: Fn() + 'static>(
        mut self,
        label: impl AsRef<str>,
        callback: F,
    ) -> Self {
        self.content
            .add_secondary_button(label.as_ref(), callback, &self.window);
        self
    }

    /// Returns the underlying GTK window for test assertions and presentation.
    pub(crate) fn window(&self) -> &gtk::Window {
        &self.window
    }

    /// Returns the Blueprint-backed alert dialog content for test assertions.
    pub(crate) fn content(&self) -> &AkhAlertDialogContent {
        &self.content
    }

    /// Removes the cancel button if it exists.
    pub(crate) fn remove_cancel_button(&self) {
        self.content.remove_cancel_button();
    }

    /// Removes the primary button if it exists.
    pub(crate) fn remove_primary_button(&self) {
        self.content.remove_primary_button();
    }

    /// Removes the first secondary button matching the supplied label text.
    pub(crate) fn remove_secondary_button(&self, label_text: &str) {
        self.content.remove_secondary_button(label_text);
    }

    /// Presents the dialog window.
    pub(crate) fn present(&self) {
        self.window.present();
    }

    /// Presents the dialog modally relative to the supplied parent window.
    pub(crate) fn show_modal<W: IsA<gtk::Window>>(&self, parent: &W) {
        self.window.set_modal(true);
        self.window.set_transient_for(Some(parent));
        self.window.present();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// Verifies the alert dialog template provides the body host and footer button row.
    #[gtk::test]
    fn constructs_alert_dialog_with_body_host_and_button_row() {
        let dialog = AkhAlertDialog::new()
            .with_title("Alert Title")
            .with_markup_message("<b>Alert</b>\nLine 2")
            .with_cancel_button("Cancel", || {})
            .add_secondary_button("Secondary 1", || {})
            .add_secondary_button("Secondary 2", || {})
            .add_secondary_button("Secondary 3", || {})
            .with_primary_button("Primary", || {});

        assert_eq!(
            dialog.window().title().as_deref(),
            Some("Alert Title"),
            "The alert dialog should apply the provided window title."
        );
        assert!(
            dialog.content().body_host().first_child().is_some(),
            "The alert dialog should create a body widget for the message body."
        );
        assert!(
            dialog.content().button_bar().first_child().is_some(),
            "The alert dialog should create a footer button bar."
        );
        let cancel_host = dialog.content().cancel_host();
        let secondary_host = dialog.content().secondary_host();
        let primary_host = dialog.content().primary_host();
        let button_bar = dialog.content().button_bar();
        let first = button_bar
            .first_child()
            .expect("The button bar should start with the cancel host.");
        let second = first
            .next_sibling()
            .expect("The button bar should contain a spacer after the cancel host.");
        let third = second
            .next_sibling()
            .expect("The button bar should place the secondary host after the spacer.");
        let fourth = third
            .next_sibling()
            .expect("The button bar should place the primary host last.");
        assert!(
            (first.as_ptr() as usize) == (cancel_host.as_ptr() as usize),
            "The cancel host should be the first footer child."
        );
        assert!(
            (third.as_ptr() as usize) == (secondary_host.as_ptr() as usize),
            "The secondary host should follow the spacer."
        );
        assert!(
            (fourth.as_ptr() as usize) == (primary_host.as_ptr() as usize),
            "The primary host should be the final footer child."
        );
        assert!(
            fourth.next_sibling().is_none(),
            "The primary host should be the last footer child."
        );
        assert!(
            cancel_host.first_child().is_some(),
            "The cancel host should contain the cancel button."
        );
        assert!(
            dialog
                .content()
                .primary_button()
                .expect("The primary button should exist.")
                .has_css_class("suggested-action"),
            "The primary button should use GTK's suggested-action styling."
        );
        assert_eq!(
            dialog
                .content()
                .secondary_buttons()
                .iter()
                .map(|button| button.label().unwrap_or_default().to_string())
                .collect::<Vec<_>>(),
            vec!["Secondary 3", "Secondary 2", "Secondary 1"],
            "Secondary buttons should render in reverse add order."
        );
    }

    /// Verifies plain-text alert messages keep markup characters literal.
    #[gtk::test]
    fn renders_plain_text_messages_without_interpreting_markup() {
        let message = "<b>Danger</b> & more";
        let dialog = AkhAlertDialog::new().with_message(message);

        let body = dialog
            .content()
            .body_host()
            .first_child()
            .expect("The alert dialog should contain a message label.");
        let label = body
            .downcast::<gtk::Label>()
            .expect("The alert dialog body should be a label for plain-text messages.");

        assert_eq!(
            label.text().as_str(),
            message,
            "Plain-text alert messages should render literally, including markup characters."
        );
        assert!(
            !label.uses_markup(),
            "Plain-text alert messages should not enable markup mode."
        );
    }

    /// Verifies the primary action can be styled as destructive when the caller needs it.
    #[gtk::test]
    fn styles_the_primary_button_as_destructive_when_requested() {
        let dialog = AkhAlertDialog::new().with_primary_button_destructive("Overwrite", || {});

        assert!(
            dialog
                .content()
                .primary_button()
                .expect("The destructive primary button should exist.")
                .has_css_class("destructive-action"),
            "The destructive primary button should carry GTK's destructive-action styling."
        );
    }

    /// Verifies the message body can be replaced with a custom body widget.
    #[gtk::test]
    fn replaces_message_body_with_a_custom_body_widget() {
        let dialog = AkhAlertDialog::new().with_message("<b>Alert</b>\nLine 2");
        let custom_body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        custom_body.append(&gtk::Label::new(Some("Custom body")));
        let dialog = dialog.with_body(&custom_body);

        let first_child = dialog
            .content()
            .body_host()
            .first_child()
            .expect("The alert dialog should contain the custom body widget.");
        assert!(
            first_child.is::<gtk::Box>(),
            "The alert dialog should host the caller-supplied body widget."
        );
    }

    /// Verifies button removal, reassignment, and callback cleanup work as expected.
    #[gtk::test]
    fn removes_and_reassigns_buttons_without_leaking_callbacks() {
        let cancel_clicked = Rc::new(Cell::new(0));
        let primary_clicked = Rc::new(Cell::new(0));
        let secondary_clicked = Rc::new(Cell::new(0));
        let replacement_clicked = Rc::new(Cell::new(0));

        let dialog = AkhAlertDialog::new()
            .with_cancel_button("Cancel", {
                let cancel_clicked = cancel_clicked.clone();
                move || cancel_clicked.set(cancel_clicked.get() + 1)
            })
            .with_primary_button("Save", {
                let primary_clicked = primary_clicked.clone();
                move || primary_clicked.set(primary_clicked.get() + 1)
            })
            .add_secondary_button("Explain", {
                let secondary_clicked = secondary_clicked.clone();
                move || secondary_clicked.set(secondary_clicked.get() + 1)
            });

        assert!(dialog.content().cancel_button().is_some());
        assert!(dialog.content().primary_button().is_some());
        assert_eq!(dialog.content().secondary_buttons().len(), 1);

        let cancel_button = dialog
            .content()
            .cancel_button()
            .expect("The cancel button should exist.");
        let primary_button = dialog
            .content()
            .primary_button()
            .expect("The primary button should exist.");
        let secondary_button = dialog
            .content()
            .secondary_buttons()
            .first()
            .cloned()
            .expect("The secondary button should exist.");

        dialog.remove_cancel_button();
        dialog.remove_primary_button();
        dialog.remove_secondary_button("Explain");
        assert!(dialog.content().cancel_button().is_none());
        assert!(dialog.content().primary_button().is_none());
        assert!(dialog.content().secondary_buttons().is_empty());

        cancel_button.emit_clicked();
        primary_button.emit_clicked();
        secondary_button.emit_clicked();
        assert_eq!(cancel_clicked.get(), 0);
        assert_eq!(primary_clicked.get(), 0);
        assert_eq!(secondary_clicked.get(), 0);

        let dialog = dialog
            .with_cancel_button("Cancel", {
                let cancel_clicked = cancel_clicked.clone();
                move || cancel_clicked.set(cancel_clicked.get() + 10)
            })
            .with_primary_button("Save", {
                let primary_clicked = primary_clicked.clone();
                move || primary_clicked.set(primary_clicked.get() + 10)
            })
            .add_secondary_button("Explain", {
                let replacement_clicked = replacement_clicked.clone();
                move || replacement_clicked.set(replacement_clicked.get() + 1)
            });

        dialog
            .content()
            .cancel_button()
            .expect("The cancel button should exist after reassignment.")
            .emit_clicked();
        dialog
            .content()
            .primary_button()
            .expect("The primary button should exist after reassignment.")
            .emit_clicked();
        dialog
            .content()
            .secondary_buttons()
            .first()
            .expect("The secondary button should exist after reassignment.")
            .emit_clicked();

        assert_eq!(cancel_clicked.get(), 10);
        assert_eq!(primary_clicked.get(), 10);
        assert_eq!(replacement_clicked.get(), 1);
    }

    /// Verifies that clicking any action button closes the dialog window.
    #[gtk::test]
    fn button_clicks_close_the_dialog_window() {
        // Test cancel button
        let dialog = AkhAlertDialog::new()
            .with_cancel_button("Cancel", || {})
            .with_primary_button("Primary", || {})
            .add_secondary_button("Secondary", || {});

        // Verify buttons exist
        assert!(dialog.content().cancel_button().is_some());
        assert!(dialog.content().primary_button().is_some());
        assert_eq!(dialog.content().secondary_buttons().len(), 1);

        // Present the dialog before clicking
        dialog.present();
        assert!(
            dialog.window().is_visible(),
            "Dialog should be visible before click"
        );

        // Click cancel button and verify dialog closes
        let cancel_button = dialog.content().cancel_button().unwrap();
        cancel_button.emit_clicked();
        glib::MainContext::default().iteration(false);
        assert!(
            !dialog.window().is_visible(),
            "Cancel button click should close the dialog"
        );

        // Test primary button
        let dialog = AkhAlertDialog::new()
            .with_cancel_button("Cancel", || {})
            .with_primary_button("Primary", || {})
            .add_secondary_button("Secondary", || {});

        dialog.present();
        assert!(
            dialog.window().is_visible(),
            "Dialog should be visible before click"
        );

        let primary_button = dialog.content().primary_button().unwrap();
        primary_button.emit_clicked();
        glib::MainContext::default().iteration(false);
        assert!(
            !dialog.window().is_visible(),
            "Primary button click should close the dialog"
        );

        // Test secondary button
        let dialog = AkhAlertDialog::new()
            .with_cancel_button("Cancel", || {})
            .with_primary_button("Primary", || {})
            .add_secondary_button("Secondary", || {});

        dialog.present();
        assert!(
            dialog.window().is_visible(),
            "Dialog should be visible before click"
        );

        let secondary_button = dialog
            .content()
            .secondary_buttons()
            .first()
            .unwrap()
            .clone();
        secondary_button.emit_clicked();
        glib::MainContext::default().iteration(false);
        assert!(
            !dialog.window().is_visible(),
            "Secondary button click should close the dialog"
        );
    }

    /// Verifies the Escape controller forwards only unmodified Escape and esc_closable flag works.
    #[gtk::test]
    fn escape_controller_is_installed_and_esc_closable_flag_works() {
        assert!(
            AkhAlertDialog::should_forward_escape_keypress(
                gdk::Key::Escape,
                gdk::ModifierType::empty()
            ),
            "Unmodified Escape should be forwarded to Escape handling."
        );
        assert!(
            !AkhAlertDialog::should_forward_escape_keypress(
                gdk::Key::Escape,
                gdk::ModifierType::CONTROL_MASK
            ),
            "Modified Escape should not be forwarded to Escape handling."
        );
        assert!(
            !AkhAlertDialog::should_forward_escape_keypress(
                gdk::Key::Return,
                gdk::ModifierType::empty()
            ),
            "Non-Escape keys should not be forwarded to Escape handling."
        );

        // Test with default settings (Escape closing disabled)
        let dialog_default = AkhAlertDialog::new();
        assert!(
            !dialog_default.is_esc_closable(),
            "Escape closing should be disabled by default."
        );

        // Test with Escape closing explicitly enabled
        let dialog_enabled = AkhAlertDialog::new().with_esc_closable(true);
        assert!(
            dialog_enabled.is_esc_closable(),
            "Escape closing should be enabled when with_esc_closable(true) is called."
        );

        // Verify that handle_escape_keypress() only acts when esc_closable is true
        let cancel_clicked = Rc::new(Cell::new(0));
        let cancel_clicked_clone = cancel_clicked.clone();

        let dialog = AkhAlertDialog::new()
            .with_esc_closable(false)
            .with_cancel_button("Cancel", move || {
                cancel_clicked_clone.set(cancel_clicked_clone.get() + 1);
            });

        // Call handle_escape_keypress() when disabled - should not invoke callback
        dialog.handle_escape_keypress();
        assert_eq!(
            cancel_clicked.get(),
            0,
            "The cancel callback should NOT be invoked when Escape closing is disabled."
        );

        // Enable Escape closing and verify it works
        let dialog = dialog.with_esc_closable(true);
        dialog.handle_escape_keypress();
        assert_eq!(
            cancel_clicked.get(),
            1,
            "The cancel callback should be invoked when Escape closing is enabled."
        );
    }

    /// Verifies Escape closing is disabled by default.
    #[gtk::test]
    fn escape_closing_is_disabled_by_default() {
        let cancel_clicked = Rc::new(Cell::new(0));
        let cancel_clicked_clone = cancel_clicked.clone();

        let dialog = AkhAlertDialog::new().with_cancel_button("Cancel", move || {
            cancel_clicked_clone.set(cancel_clicked_clone.get() + 1);
        });

        // Call handle_escape_keypress() directly - should not invoke cancel callback
        dialog.handle_escape_keypress();

        assert_eq!(
            cancel_clicked.get(),
            0,
            "The cancel callback should NOT be invoked when Escape closing is disabled."
        );
    }

    /// Verifies Escape closing invokes cancel callback when enabled.
    #[gtk::test]
    fn escape_closing_invokes_cancel_callback_when_enabled() {
        let cancel_clicked = Rc::new(Cell::new(0));
        let cancel_clicked_clone = cancel_clicked.clone();

        let dialog = AkhAlertDialog::new()
            .with_esc_closable(true)
            .with_cancel_button("Cancel", move || {
                cancel_clicked_clone.set(cancel_clicked_clone.get() + 1);
            });

        // Call handle_escape_keypress() directly - should invoke cancel callback
        dialog.handle_escape_keypress();

        assert_eq!(
            cancel_clicked.get(),
            1,
            "The cancel callback should be invoked when Escape closing is enabled."
        );
    }
}
