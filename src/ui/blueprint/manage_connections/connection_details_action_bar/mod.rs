//! Blueprint-backed manage-connections details action bar widget.
//!
//! This module provides the reusable export/clone/edit/delete button row used
//! beneath the selected connection summary in the manage-connections dialog.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::state::ConnectionProfile;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint connection details action bar widget.
    #[allow(dead_code)]
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/manage_connections/connection_details_action_bar/connection_details_action_bar.blp"
    )]
    pub struct AkhConnectionDetailsActionBar {
        #[template_child]
        pub export_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub clone_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub test_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub edit_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub delete_button: TemplateChild<gtk::Button>,
        /// Connection profile associated with the currently visible details pane.
        pub(super) profile: RefCell<Option<ConnectionProfile>>,
        /// Callback for the export button.
        pub(super) on_export_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
        /// Callback for the clone button.
        pub(super) on_clone_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
        /// Callback for edit requests from the edit button.
        pub(super) on_edit_requested: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
        /// Callback for the delete button.
        pub(super) on_delete_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhConnectionDetailsActionBar {
        const NAME: &'static str = "AkhConnectionDetailsActionBar";
        type Type = super::AkhConnectionDetailsActionBar;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhConnectionDetailsActionBar {}
    impl WidgetImpl for AkhConnectionDetailsActionBar {}
    impl BoxImpl for AkhConnectionDetailsActionBar {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed manage-connections details action bar.
    pub struct AkhConnectionDetailsActionBar(ObjectSubclass<imp::AkhConnectionDetailsActionBar>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhConnectionDetailsActionBar {
    /// Creates a new details action bar widget backed by the Blueprint template.
    pub(crate) fn new(profile: &ConnectionProfile) -> Self {
        let obj: AkhConnectionDetailsActionBar = glib::Object::new();
        obj.imp().profile.replace(Some(profile.clone()));
        obj.configure_button_callbacks();
        obj
    }

    /// Connects the export button to the supplied callback.
    pub(crate) fn connect_export_clicked<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.imp()
            .on_export_clicked
            .replace(Some(Box::new(callback)));
    }

    /// Connects the clone button to the supplied callback.
    pub(crate) fn connect_clone_clicked<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.imp()
            .on_clone_clicked
            .replace(Some(Box::new(callback)));
    }

    /// Connects edit requests from the edit button to the supplied callback.
    pub(crate) fn connect_edit_requested<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.imp()
            .on_edit_requested
            .replace(Some(Box::new(callback)));
    }

    /// Connects the delete button to the supplied callback.
    pub(crate) fn connect_delete_clicked<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.imp()
            .on_delete_clicked
            .replace(Some(Box::new(callback)));
    }

    #[cfg(test)]
    /// Returns the export button for testing.
    pub(crate) fn export_button(&self) -> &gtk::Button {
        &self.imp().export_button
    }

    #[cfg(test)]
    /// Returns the clone button for testing.
    pub(crate) fn clone_button(&self) -> &gtk::Button {
        &self.imp().clone_button
    }

    #[cfg(test)]
    /// Returns the edit button for testing.
    pub(crate) fn edit_button(&self) -> &gtk::Button {
        &self.imp().edit_button
    }

    #[cfg(test)]
    /// Returns the delete button for testing.
    pub(crate) fn delete_button(&self) -> &gtk::Button {
        &self.imp().delete_button
    }

    /// Wires the template buttons to the stored callbacks and visible profile.
    fn configure_button_callbacks(&self) {
        let profile = self.imp().profile.clone();
        {
            let profile = profile.clone();
            self.imp().test_button.connect_clicked(move |button| {
                let parent = button.root().and_then(|root| root.downcast::<gtk::Window>().ok());
                if let (Some(parent), Some(profile)) = (parent, profile.borrow().clone()) {
                    crate::ui::connection_test::start(&parent, profile, button);
                }
            });
        }
        let export_button = self.imp().export_button.clone();
        let clone_button = self.imp().clone_button.clone();
        let edit_button = self.imp().edit_button.clone();
        let delete_button = self.imp().delete_button.clone();

        {
            let on_export_clicked = self.imp().on_export_clicked.clone();
            let profile = profile.clone();
            export_button.connect_clicked(move |_| {
                if let Some(callback) = on_export_clicked.borrow().as_ref() {
                    if let Some(profile) = profile.borrow().as_ref().cloned() {
                        callback(profile);
                    }
                }
            });
        }

        {
            let on_clone_clicked = self.imp().on_clone_clicked.clone();
            let profile = profile.clone();
            clone_button.connect_clicked(move |_| {
                if let Some(callback) = on_clone_clicked.borrow().as_ref() {
                    if let Some(profile) = profile.borrow().as_ref().cloned() {
                        callback(profile);
                    }
                }
            });
        }

        {
            let on_edit_requested = self.imp().on_edit_requested.clone();
            let profile = profile.clone();
            edit_button.connect_clicked(move |_| {
                if let Some(callback) = on_edit_requested.borrow().as_ref() {
                    if let Some(profile) = profile.borrow().as_ref().cloned() {
                        callback(profile);
                    }
                }
            });
        }

        {
            let on_delete_clicked = self.imp().on_delete_clicked.clone();
            let profile = profile.clone();
            delete_button.connect_clicked(move |_| {
                if let Some(callback) = on_delete_clicked.borrow().as_ref() {
                    if let Some(profile) = profile.borrow().as_ref().cloned() {
                        callback(profile);
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn sample_profile() -> ConnectionProfile {
        ConnectionProfile {
            id: 42,
            name: String::from("Warehouse"),
            description: Some(String::from("Profile used to verify the footer widget")),
            connection_type: crate::state::ConnectionType::Sqlite,
            driver_name: String::from("SQLite"),
            fields: Vec::new(),
            allow_writes: false,
            supports_schemas: false,
            schemas: Vec::new(),
            schemas_fetched: false,
        }
    }

    /// Verifies the details action bar renders the expected buttons and forwards clicks.
    #[gtk::test]
    fn constructs_connection_details_action_bar_with_export_clone_edit_and_delete_buttons() {
        let profile = sample_profile();
        let action_bar = AkhConnectionDetailsActionBar::new(&profile);
        let export_clicked = Rc::new(Cell::new(0));
        let clone_clicked = Rc::new(Cell::new(0));
        let edit_requested = Rc::new(Cell::new(0));
        let delete_clicked = Rc::new(Cell::new(0));

        action_bar.connect_export_clicked({
            let export_clicked = export_clicked.clone();
            move |_| export_clicked.set(export_clicked.get() + 1)
        });
        action_bar.connect_clone_clicked({
            let clone_clicked = clone_clicked.clone();
            move |_| clone_clicked.set(clone_clicked.get() + 1)
        });
        action_bar.connect_edit_requested({
            let edit_requested = edit_requested.clone();
            move |_| edit_requested.set(edit_requested.get() + 1)
        });
        action_bar.connect_delete_clicked({
            let delete_clicked = delete_clicked.clone();
            move |_| delete_clicked.set(delete_clicked.get() + 1)
        });

        assert!(
            action_bar.export_button().has_css_class("flat"),
            "The export button should remain icon-only and flat."
        );
        assert_eq!(action_bar.imp().test_button.label().as_deref(), Some("Test Connection"));
        assert_eq!(action_bar.imp().test_button.next_sibling().unwrap(),
            action_bar.edit_button().clone().upcast::<gtk::Widget>(),
            "The connection test belongs in the bottom action row immediately before Edit.");
        assert!(
            action_bar.clone_button().has_css_class("flat"),
            "The clone button should remain icon-only and flat."
        );
        assert!(
            action_bar.edit_button().has_css_class("flat"),
            "The edit button should remain icon-only and flat."
        );
        assert!(
            action_bar
                .delete_button()
                .has_css_class("destructive-action"),
            "The delete button should use the destructive action style class."
        );
        let delete_content = action_bar
            .delete_button()
            .child()
            .expect("The delete button should contain an icon-and-label content box.");
        let delete_content = delete_content
            .downcast::<gtk::Box>()
            .expect("The delete button content should be a GTK box.");
        let delete_icon = delete_content
            .first_child()
            .expect("The delete button should place the icon before the label.");
        let delete_label = delete_icon
            .next_sibling()
            .expect("The delete button should include a visible Delete label.");
        let delete_label = delete_label
            .downcast::<gtk::Label>()
            .expect("The delete button label should be a GTK label.");
        assert_eq!(delete_label.label().as_str(), "Delete");
        assert!(delete_icon.is::<gtk::Image>());

        action_bar.export_button().emit_clicked();
        action_bar.clone_button().emit_clicked();
        action_bar.edit_button().emit_clicked();
        action_bar.delete_button().emit_clicked();

        assert_eq!(export_clicked.get(), 1);
        assert_eq!(clone_clicked.get(), 1);
        assert_eq!(edit_requested.get(), 1);
        assert_eq!(delete_clicked.get(), 1);
    }
}
