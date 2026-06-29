//! Blueprint-backed manage-connections list row widget.
//!
//! This module provides the clickable row shell used by the manage-connections
//! sidebar. The row preserves the current name/description/driver summary and
//! the selected styling that the imperative sidebar code applied directly.

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};
use std::cell::RefCell;
use std::rc::Rc;

use crate::state::ConnectionProfile;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint connection list row widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/manage_connections/connection_list_row/connection_list_row.blp"
    )]
    pub struct AkhConnectionListRow {
        #[template_child]
        pub row_padding: TemplateChild<gtk::Box>,
        #[template_child]
        pub row_content: TemplateChild<gtk::Box>,
        #[template_child]
        pub name_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub description_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub driver_value: TemplateChild<gtk::Label>,
        /// Callback invoked when the row receives a primary-button double-click.
        pub on_double_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhConnectionListRow {
        const NAME: &'static str = "AkhConnectionListRow";
        type Type = super::AkhConnectionListRow;
        type ParentType = gtk::Button;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhConnectionListRow {}
    impl WidgetImpl for AkhConnectionListRow {}
    impl ButtonImpl for AkhConnectionListRow {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed connection list row widget.
    pub struct AkhConnectionListRow(ObjectSubclass<imp::AkhConnectionListRow>)
        @extends gtk::Widget, gtk::Button,
        @implements gtk::Accessible, gtk::Actionable, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhConnectionListRow {
    /// Creates a new connection list row backed by the Blueprint template.
    ///
    /// The row renders the manage-connections sidebar summary and applies the
    /// selected-row styling when the sidebar marks it active.
    pub(crate) fn new(profile: &ConnectionProfile, selected: bool) -> Self {
        let obj: AkhConnectionListRow = glib::Object::new();
        obj.set_profile(profile);
        obj.set_selected(selected);
        obj.install_double_click_handler();
        obj
    }

    /// Updates the row labels from the supplied connection profile.
    pub(crate) fn set_profile(&self, profile: &ConnectionProfile) {
        let (name, description, driver) = connection_profile_row_texts(profile);
        let imp = self.imp();
        imp.name_value.set_text(&name);
        imp.description_value.set_text(&description);
        imp.driver_value.set_text(&driver);
    }

    /// Applies or removes the selected-row styling.
    pub(crate) fn set_selected(&self, selected: bool) {
        if selected {
            self.add_css_class(selected_connection_row_css_class());
        } else {
            self.remove_css_class(selected_connection_row_css_class());
        }
    }

    /// Returns the row content container for testing.
    pub(crate) fn row_content(&self) -> &gtk::Box {
        &self.imp().row_content
    }

    /// Returns the row padding container for testing.
    pub(crate) fn row_padding(&self) -> &gtk::Box {
        &self.imp().row_padding
    }

    /// Returns the name label for testing.
    pub(crate) fn name_value(&self) -> &gtk::Label {
        &self.imp().name_value
    }

    /// Returns the description label for testing.
    pub(crate) fn description_value(&self) -> &gtk::Label {
        &self.imp().description_value
    }

    /// Returns the driver label for testing.
    pub(crate) fn driver_value(&self) -> &gtk::Label {
        &self.imp().driver_value
    }

    /// Connects the row's double-click activation to the supplied callback.
    pub(crate) fn connect_double_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp()
            .on_double_clicked
            .replace(Some(Box::new(callback)));
    }

    /// Triggers the row's double-click activation path for tests.
    pub(crate) fn emit_double_clicked_for_test(&self) {
        self.emit_double_click_activation();
    }

    /// Installs the primary-button gesture used to detect double-click activation.
    fn install_double_click_handler(&self) {
        let gesture = gtk::GestureClick::new();
        gesture.set_button(gtk::gdk::BUTTON_PRIMARY);
        gesture.set_propagation_phase(gtk::PropagationPhase::Capture);
        let row = self.clone();
        gesture.connect_pressed(move |_, n_press, _, _| {
            if n_press == 2 {
                row.emit_double_click_activation();
            }
        });
        self.add_controller(gesture);
    }

    /// Emits the stored double-click callback if one has been connected.
    fn emit_double_click_activation(&self) {
        if let Some(callback) = self.imp().on_double_clicked.borrow().as_ref() {
            callback();
        }
    }
}

/// Returns the text values shown by a connection list row for the supplied profile.
fn connection_profile_row_texts(profile: &ConnectionProfile) -> (String, String, String) {
    let description = profile
        .description
        .as_deref()
        .unwrap_or("No description")
        .to_string();
    (
        profile.name.clone(),
        description,
        profile.driver_name.clone(),
    )
}

/// Returns the CSS class used to mark the selected connection row.
fn selected_connection_row_css_class() -> &'static str {
    "selected-connection-row"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{
        ConnectionFieldValue, ConnectionProfile, ConnectionSchema, ConnectionSchemaSource,
        ConnectionType,
    };
    use std::cell::Cell;

    fn sample_connection_profile() -> ConnectionProfile {
        ConnectionProfile {
            id: 11,
            name: String::from("Warehouse"),
            description: Some(String::from("Primary reporting warehouse")),
            connection_type: ConnectionType::Odbc,
            driver_name: String::from("PostgreSQL Unicode"),
            fields: vec![ConnectionFieldValue {
                key: String::from("server"),
                label: String::from("Server"),
                value: String::from("db.example.com"),
                required: true,
                mask_in_ui: false,
                exclude_from_export: false,
            }],
            supports_schemas: true,
            schemas: vec![ConnectionSchema {
                name: String::from("public"),
                enabled: true,
                source: ConnectionSchemaSource::User,
            }],
            schemas_fetched: true,
        }
    }

    /// Verifies the row template keeps the inset on the padding container and the summary text helper stays stable.
    #[test]
    fn constructs_connection_list_row_with_selected_state_and_labels() {
        let template = include_str!("connection_list_row.blp");
        let row_padding_start = template
            .find("Box row_padding {")
            .expect("The row template should define a row_padding container.");
        let row_content_start = template
            .find("Box row_content {")
            .expect("The row template should keep the row_content container.");
        let row_padding_block = &template[row_padding_start..row_content_start];
        assert!(
            row_padding_block.contains("margin-start: 12;"),
            "The row padding container should own the horizontal inset."
        );
        assert!(
            row_padding_block.contains("margin-end: 12;"),
            "The row padding container should own the horizontal inset."
        );
        assert!(
            row_padding_block.contains("hexpand: true;"),
            "The row padding container should expand with the full row width."
        );
        assert!(
            row_padding_block.contains("halign: fill;"),
            "The row padding container should fill the available row width."
        );
        assert_eq!(
            selected_connection_row_css_class(),
            "selected-connection-row",
            "The row should keep using the same selected-state CSS class."
        );

        let profile = sample_connection_profile();
        let (name, description, driver) = connection_profile_row_texts(&profile);
        assert_eq!(
            name,
            profile.name.as_str(),
            "The name label should show the profile name."
        );
        assert_eq!(
            description,
            profile.description.as_deref().unwrap_or("No description"),
            "The description label should show the profile description."
        );
        assert_eq!(
            driver,
            profile.driver_name.as_str(),
            "The driver label should show the selected driver."
        );
    }

    /// Verifies the row double-click path triggers the activation callback without changing row styling.
    #[gtk::test]
    fn forwards_double_click_activation_to_the_row_callback() {
        let profile = sample_connection_profile();
        let row = AkhConnectionListRow::new(&profile, true);
        let activation_count = Rc::new(Cell::new(0));

        row.connect_double_clicked({
            let activation_count = activation_count.clone();
            move || activation_count.set(activation_count.get() + 1)
        });

        row.emit_double_clicked_for_test();

        assert_eq!(
            activation_count.get(),
            1,
            "The row double-click callback should run exactly once when the activation path is triggered."
        );
        assert!(
            row.has_css_class(selected_connection_row_css_class()),
            "Triggering the double-click path should not remove the selected-row styling."
        );
    }
}
