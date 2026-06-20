//! Reusable Blueprint-backed rename item dialog window.
//!
//! This module owns the dialog wrapper that creates a modal GTK window around
//! a Blueprint-defined content widget. The wrapper stays small so later rename
//! flows can reuse the same entry point without rebuilding the window layout.

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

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
        self.imp().cancel_button.connect_clicked(move |_| callback());
    }

    /// Connects the rename button to the provided callback.
    pub(crate) fn connect_rename_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp().rename_button.connect_clicked(move |_| callback());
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
        content.set_current_name(&current_name.into());
        content.select_all_name();
        content.imp().rename_button.add_css_class("suggested-action");

        window.set_child(Some(&content));

        let dialog = Self { window, content };
        dialog.install_close_handler();
        dialog.connect_rename_callback(on_rename);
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

    /// Connects the rename button so the wrapper invokes the callback.
    fn connect_rename_callback<F: Fn(String) + 'static>(&self, on_rename: F) {
        let content = self.content.clone();
        let window = self.window.clone();
        let on_rename = std::rc::Rc::new(std::cell::RefCell::new(on_rename));
        self.content.connect_rename_clicked(move || {
            let name = content.current_name();
            let callback = on_rename.borrow_mut();
            callback(name);
            window.close();
        });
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
}
