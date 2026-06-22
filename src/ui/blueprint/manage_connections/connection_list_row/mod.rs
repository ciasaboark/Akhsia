//! Blueprint-backed manage-connections list row widget.
//!
//! This module provides the clickable row shell used by the manage-connections
//! sidebar. The row preserves the current name/description/driver summary and
//! the selected styling that the imperative sidebar code applied directly.

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::state::ConnectionProfile;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint connection list row widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/manage_connections/connection_list_row/connection_list_row.blp")]
    pub struct AkhConnectionListRow {
        #[template_child]
        pub row_content: TemplateChild<gtk::Box>,
        #[template_child]
        pub name_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub description_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub driver_value: TemplateChild<gtk::Label>,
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
        obj
    }

    /// Updates the row labels from the supplied connection profile.
    pub(crate) fn set_profile(&self, profile: &ConnectionProfile) {
        let imp = self.imp();
        imp.name_value.set_text(&profile.name);
        imp.description_value
            .set_text(profile.description.as_deref().unwrap_or("No description"));
        imp.driver_value.set_text(&profile.driver_name);
    }

    /// Applies or removes the selected-row styling.
    pub(crate) fn set_selected(&self, selected: bool) {
        if selected {
            self.add_css_class("selected-connection-row");
        } else {
            self.remove_css_class("selected-connection-row");
        }
    }

    /// Returns the row content container for testing.
    pub(crate) fn row_content(&self) -> &gtk::Box {
        &self.imp().row_content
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionSchema, ConnectionSchemaSource, ConnectionType};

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

    /// Verifies the row renders the summary labels and selected styling.
    #[gtk::test]
    fn constructs_connection_list_row_with_selected_state_and_labels() {
        let profile = sample_connection_profile();
        let row = AkhConnectionListRow::new(&profile, true);

        assert_eq!(
            row.name_value().text().to_string(),
            profile.name.as_str(),
            "The name label should show the profile name."
        );
        assert_eq!(
            row.description_value().text().to_string(),
            profile.description.as_deref().unwrap_or("No description"),
            "The description label should show the profile description."
        );
        assert_eq!(
            row.driver_value().text().to_string(),
            profile.driver_name.as_str(),
            "The driver label should show the selected driver."
        );
        assert!(
            row.has_css_class("selected-connection-row"),
            "The row should apply the selected styling when requested."
        );
    }
}
