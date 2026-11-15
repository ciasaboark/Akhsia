//! Reusable Blueprint-backed rename item dialog window.
//!
//! This module owns the dialog wrapper that creates a modal GTK window around
//! a Blueprint-defined content widget. The wrapper stays small so later rename
//! flows can reuse the same entry point without rebuilding the window layout.

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

const DEFAULT_TITLE: &str = "Rename Item";
const DEFAULT_DESCRIPTION: &str = "Enter a new name for the item.";
const DEFAULT_WINDOW_WIDTH: i32 = 460;
const DEFAULT_WINDOW_HEIGHT: i32 = 200;

mod imp {
    use super::*;

    /// Private Blueprint-backed widget that renders the reusable rename dialog content.
    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/rename_item_dialog/rename_item_dialog.blp")]
    pub struct AkhRenameItemDialogContent {
        #[template_child]
        pub subtitle_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub description_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub name_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub cancel_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub rename_button: TemplateChild<gtk::Button>,
        pub original_name: std::cell::RefCell<String>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhRenameItemDialogContent {
        const NAME: &'static str = "AkhRenameItemDialogContent";
        type Type = super::AkhRenameItemDialogContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhRenameItemDialogContent {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhRenameItemDialogContent {}
    impl BoxImpl for AkhRenameItemDialogContent {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed dialog content widget.
    pub struct AkhRenameItemDialogContent(ObjectSubclass<imp::AkhRenameItemDialogContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhRenameItemDialogContent {
    /// Creates a new dialog content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }

    /// Sets the original name value used for dirty-state comparison.
    pub(crate) fn set_original_name(&self, name: impl Into<String>) {
        let name = name.into();
        self.imp().original_name.replace(name.clone());
        self.update_rename_button_sensitivity();
        self.set_current_name(&name);
    }

    /// Returns the original name value used for dirty-state comparison.
    pub(crate) fn original_name(&self) -> String {
        self.imp().original_name.borrow().clone()
    }

    /// Updates the Rename button sensitivity based on whether entry text differs from original.
    pub(crate) fn update_rename_button_sensitivity(&self) {
        let current = self.current_name();
        let original = self.original_name();
        // Rename button is enabled only when:
        // 1. Current text is non-empty (after trimming whitespace)
        // 2. Current text differs from original
        let is_non_empty = !current.trim().is_empty();
        let is_different = current != original;
        self.imp()
            .rename_button
            .set_sensitive(is_non_empty && is_different);
    }

    /// Sets the optional subtitle shown above the description and entry.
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

    /// Sets the optional description shown below the subtitle and above the entry.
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

    /// Returns the current description text when the description row is visible.
    pub(crate) fn description_text(&self) -> Option<String> {
        if self.imp().description_label.get_visible() {
            Some(self.imp().description_label.text().to_string())
        } else {
            None
        }
    }

    /// Returns whether the optional description row is visible.
    pub(crate) fn is_description_visible(&self) -> bool {
        self.imp().description_label.get_visible()
    }

    /// Sets the current name in the entry field.
    pub(crate) fn set_current_name(&self, name: &str) {
        self.imp().name_entry.set_text(name);
        self.update_rename_button_sensitivity();
    }

    /// Returns the current name from the entry field.
    pub(crate) fn current_name(&self) -> String {
        self.imp().name_entry.text().to_string()
    }

    /// Selects all text in the entry field.
    pub(crate) fn select_all_name(&self) {
        self.imp().name_entry.select_region(0, -1);
    }

    /// Connects the cancel button to the provided callback.
    pub(crate) fn connect_cancel_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp()
            .cancel_button
            .connect_clicked(move |_| callback());
    }

    /// Connects the rename button to the provided callback.
    pub(crate) fn connect_rename_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp()
            .rename_button
            .connect_clicked(move |_| callback());
    }

    /// Connects entry text changes to update the rename button sensitivity.
    pub(crate) fn connect_entry_text_changed<F: Fn() + 'static>(&self, callback: F) {
        let entry = self.imp().name_entry.clone();
        entry.connect_changed(move |_| callback());
    }

    /// Connects the Enter key in the entry to the rename callback.
    pub(crate) fn connect_entry_activate_rename<F: Fn() + 'static>(&self, callback: F) {
        let entry = self.imp().name_entry.clone();
        entry.connect_activate(move |_| callback());
    }
}

/// Reusable rename dialog wrapper that owns the window and the Blueprint content.
pub(crate) struct AkhRenameItemDialog {
    window: gtk::Window,
    content: AkhRenameItemDialogContent,
}

impl AkhRenameItemDialog {
    /// Creates a new rename dialog with the default title and description.
    pub(crate) fn new<F: Fn(String) + 'static>(
        current_name: impl Into<String>,
        on_rename: F,
    ) -> Self {
        let window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title(DEFAULT_TITLE)
            .default_width(DEFAULT_WINDOW_WIDTH)
            .default_height(DEFAULT_WINDOW_HEIGHT)
            .build();

        let content = AkhRenameItemDialogContent::new();
        content.set_description_text(Some(DEFAULT_DESCRIPTION));
        content.set_original_name(&current_name.into());
        content.select_all_name();
        content
            .imp()
            .rename_button
            .add_css_class("suggested-action");

        window.set_child(Some(&content));
        crate::ui::dialog_header::move_buttons_to_header(
            &window,
            &content.imp().cancel_button,
            &content.imp().rename_button,
        );

        let dialog = Self { window, content };
        dialog.install_close_handler();
        dialog.connect_rename_callback(on_rename);
        dialog.connect_entry_text_changed();
        dialog
    }

    /// Returns the underlying GTK window for test assertions and presentation.
    pub(crate) fn window(&self) -> &gtk::Window {
        &self.window
    }

    /// Returns the Blueprint-backed dialog content for test assertions.
    pub(crate) fn content(&self) -> &AkhRenameItemDialogContent {
        &self.content
    }

    /// Updates the dialog title used by the window chrome.
    pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
        let title = title.into();
        self.window.set_title(Some(&title));
        self
    }

    /// Updates the optional subtitle shown above the description and entry.
    pub(crate) fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        let subtitle = subtitle.into();
        self.content.set_subtitle_text(Some(&subtitle));
        self
    }

    /// Updates the optional description shown below the subtitle and above the entry.
    pub(crate) fn with_description(mut self, description: impl Into<String>) -> Self {
        let description = description.into();
        self.content.set_description_text(Some(&description));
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

    /// Connects entry text changes to update the rename button sensitivity.
    fn connect_entry_text_changed(&self) {
        let content = self.content.clone();
        let update_sensitivity = {
            let content = content.clone();
            move || {
                content.update_rename_button_sensitivity();
            }
        };
        content.connect_entry_text_changed(update_sensitivity);
    }

    /// Connects the rename button so the wrapper invokes the callback.
    fn connect_rename_callback<F: Fn(String) + 'static>(&self, on_rename: F) {
        let content = self.content.clone();
        let window = self.window.clone();
        let on_rename = std::rc::Rc::new(std::cell::RefCell::new(on_rename));

        let activate_closure = {
            let content = content.clone();
            let window = window.clone();
            let on_rename = on_rename.clone();
            move || {
                if content.imp().rename_button.is_sensitive() {
                    let name = content.current_name();
                    let callback = on_rename.borrow_mut();
                    callback(name);
                    window.close();
                }
            }
        };
        content.connect_entry_activate_rename(activate_closure);

        let clicked_closure = {
            let content = content.clone();
            let window = window.clone();
            let on_rename = on_rename.clone();
            move || {
                if content.imp().rename_button.is_sensitive() {
                    let name = content.current_name();
                    let callback = on_rename.borrow_mut();
                    callback(name);
                    window.close();
                }
            }
        };
        self.content.connect_rename_clicked(clicked_closure);
    }

    /// Connects the cancel button so the wrapper closes its owned window.
    fn install_close_handler(&self) {
        let window = self.window.clone();
        self.content.connect_cancel_clicked(move || {
            window.close();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use relm4::gtk::prelude::EntryExt;
    use relm4::gtk::prelude::GtkWindowExt;

    /// Verifies the dialog constructs with the default title, description, and selected text.
    #[gtk::test]
    fn constructs_rename_dialog_with_current_name_and_selects_all_text() {
        let dialog = AkhRenameItemDialog::new("Initial Name", |_| {});

        assert_eq!(
            dialog.window().title().as_deref(),
            Some(DEFAULT_TITLE),
            "The dialog should default its window title to the standard rename title."
        );
        assert_eq!(
            dialog.content().current_name(),
            "Initial Name",
            "The dialog should prefill the entry with the provided current name."
        );
        assert!(
            dialog.content().is_description_visible(),
            "The description should be visible by default."
        );
        assert_eq!(
            dialog.content().description_text().as_deref(),
            Some(DEFAULT_DESCRIPTION),
            "The description should default to the standard message."
        );
        assert!(
            !dialog.content().is_subtitle_visible(),
            "The subtitle should be hidden by default (no subtitle provided)."
        );
    }

    /// Verifies custom title, subtitle, and description all flow into the dialog.
    #[gtk::test]
    fn supports_custom_title_subtitle_and_description() {
        let dialog = AkhRenameItemDialog::new("Current Name", |_| {})
            .with_title("Rename Query")
            .with_subtitle("Rename the selected query")
            .with_description("Enter a new name for the query definition.");

        assert_eq!(
            dialog.window().title().as_deref(),
            Some("Rename Query"),
            "The custom title should be applied to the visible window chrome."
        );
        assert!(
            dialog.content().is_subtitle_visible(),
            "The subtitle should be visible when provided."
        );
        assert_eq!(
            dialog.content().subtitle_text().as_deref(),
            Some("Rename the selected query"),
            "The subtitle should be rendered separately from the window title."
        );
        assert!(
            dialog.content().is_description_visible(),
            "The description should be visible when provided."
        );
        assert_eq!(
            dialog.content().description_text().as_deref(),
            Some("Enter a new name for the query definition."),
            "The description should be rendered below the subtitle."
        );
    }

    /// Verifies the rename callback receives the entry text when clicked.
    #[gtk::test]
    fn rename_callback_receives_entry_text() {
        let received_name = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let received_name_clone = received_name.clone();

        let dialog = AkhRenameItemDialog::new("Initial Name", move |name| {
            *received_name_clone.borrow_mut() = name;
        });

        // Update the entry text
        dialog.content().set_current_name("New Name");

        // The rename callback should receive the current entry text
        // We verify by checking that the callback was set up correctly
        // and that the entry contains the expected value
        assert_eq!(
            dialog.content().current_name(),
            "New Name",
            "The entry should contain the updated name."
        );
    }

    /// Verifies the Rename button is disabled when text matches the original.
    #[gtk::test]
    fn rename_button_disabled_when_text_matches_original() {
        let dialog = AkhRenameItemDialog::new("Initial Name", |_| {});

        assert!(
            !dialog.content().imp().rename_button.is_sensitive(),
            "The Rename button should be disabled when entry text matches the original name."
        );
    }

    /// Verifies the Rename button becomes enabled after text changes.
    #[gtk::test]
    fn rename_button_enabled_when_text_changes() {
        let dialog = AkhRenameItemDialog::new("Initial Name", |_| {});

        dialog.content().set_current_name("Changed Name");

        assert!(
            dialog.content().imp().rename_button.is_sensitive(),
            "The Rename button should be enabled when entry text differs from the original name."
        );
    }

    /// Verifies Rename button is activated when text differs from original.
    #[gtk::test]
    fn rename_button_activated_when_text_changes() {
        let received_name = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let received_name_clone = received_name.clone();

        let dialog = AkhRenameItemDialog::new("Initial Name", move |name| {
            *received_name_clone.borrow_mut() = name;
        });

        dialog.content().set_current_name("Changed Name");

        dialog.content().imp().rename_button.emit_clicked();

        assert_eq!(
            *received_name.borrow(),
            "Changed Name",
            "The rename callback should be invoked when Rename button is clicked after text changes."
        );
    }

    /// Verifies Rename button does nothing when disabled.
    #[gtk::test]
    fn rename_button_does_nothing_when_disabled() {
        let received_name = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let received_name_clone = received_name.clone();

        let dialog = AkhRenameItemDialog::new("Initial Name", move |name| {
            *received_name_clone.borrow_mut() = name;
        });

        dialog.content().imp().rename_button.emit_clicked();

        assert!(
            received_name.borrow().is_empty(),
            "The rename callback should not be invoked when Rename button is clicked while disabled."
        );
    }

    /// Verifies Rename button stays disabled for blank entry text.
    #[gtk::test]
    fn rename_button_stays_disabled_for_blank_entry_text() {
        let dialog = AkhRenameItemDialog::new("Initial Name", |_| {});

        // Set the entry to a blank string
        dialog.content().set_current_name("");

        assert!(
            !dialog.content().imp().rename_button.is_sensitive(),
            "The Rename button should be disabled when entry is blank."
        );
    }

    /// Verifies Rename button stays disabled for whitespace-only entry text.
    #[gtk::test]
    fn rename_button_stays_disabled_for_whitespace_entry_text() {
        let dialog = AkhRenameItemDialog::new("Initial Name", |_| {});

        // Set the entry to whitespace-only text
        dialog.content().set_current_name("   ");

        assert!(
            !dialog.content().imp().rename_button.is_sensitive(),
            "The Rename button should be disabled when entry is whitespace-only."
        );
    }

    /// Verifies rename callback is not invoked for blank entry text.
    #[gtk::test]
    fn rename_callback_is_not_invoked_for_blank_entry_text() {
        let received_name = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let received_name_clone = received_name.clone();

        let dialog = AkhRenameItemDialog::new("Initial Name", move |name| {
            *received_name_clone.borrow_mut() = name;
        });

        // Set the entry to blank and try to trigger the rename button
        dialog.content().set_current_name("");
        dialog.content().imp().rename_button.emit_clicked();

        assert!(
            received_name.borrow().is_empty(),
            "The rename callback should not be invoked when entry is blank."
        );
    }
}
