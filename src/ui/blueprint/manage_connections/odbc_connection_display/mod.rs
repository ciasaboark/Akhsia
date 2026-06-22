//! Blueprint-backed ODBC connection display widget for connection management.
//!
//! This module provides a reusable read-only widget that renders the ODBC
//! connection summary using a Blueprint template. The widget mirrors the
//! existing manage-connections detail pane layout so the sidebar/content shell
//! can later reuse the same summary without exposing edit controls.

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::state::{ConnectionFieldValue, ConnectionProfile};
use crate::ui::manage_connections::schemas;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint ODBC connection display widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/manage_connections/odbc_connection_display/odbc_connection_display.blp")]
    pub struct AkhOdbcConnectionDisplay {
        #[template_child]
        pub details_grid: TemplateChild<gtk::Grid>,
        #[template_child]
        pub schema_summary_host: TemplateChild<gtk::Box>,
        #[template_child]
        pub name_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub description_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub driver_value: TemplateChild<gtk::Label>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhOdbcConnectionDisplay {
        const NAME: &'static str = "AkhOdbcConnectionDisplay";
        type Type = super::AkhOdbcConnectionDisplay;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhOdbcConnectionDisplay {
        fn dispose(&self) {
            let obj = self.obj();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhOdbcConnectionDisplay {}
    impl BoxImpl for AkhOdbcConnectionDisplay {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed ODBC connection display widget.
    pub struct AkhOdbcConnectionDisplay(ObjectSubclass<imp::AkhOdbcConnectionDisplay>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhOdbcConnectionDisplay {
    /// Creates a new ODBC connection display widget backed by the Blueprint template.
    ///
    /// The widget renders the read-only connection summary used by the manage
    /// connections shell without exposing edit controls.
    pub(crate) fn new(profile: &ConnectionProfile) -> Self {
        let obj: AkhOdbcConnectionDisplay = glib::Object::new();
        obj.set_profile(profile);
        obj
    }

    /// Updates the display with the supplied ODBC connection profile.
    pub(crate) fn set_profile(&self, profile: &ConnectionProfile) {
        let imp = self.imp();
        clear_grid(imp.details_grid.upcast_ref());

        imp.name_value.set_text(&profile.name);
        attach_detail_value_row(imp.details_grid.upcast_ref(), 0, "Name", &profile.name, false);

        let description = profile.description.as_deref().unwrap_or("No description");
        imp.description_value.set_text(description);
        attach_detail_value_row(
            imp.details_grid.upcast_ref(),
            1,
            "Description",
            description,
            false,
        );

        imp.driver_value.set_text(&profile.driver_name);
        attach_detail_value_row(
            imp.details_grid.upcast_ref(),
            2,
            "Driver",
            &profile.driver_name,
            false,
        );

        for (index, field) in profile.fields.iter().enumerate() {
            attach_detail_value_row(
                imp.details_grid.upcast_ref(),
                (index + 3) as i32,
                &field.label,
                &field.value,
                field_is_secret(field),
            );
        }

        clear_container(imp.schema_summary_host.upcast_ref());
        imp.schema_summary_host.append(&schemas::build_detail_section(profile));
    }

    /// Returns the detail grid for testing.
    pub(crate) fn details_grid(&self) -> &gtk::Grid {
        &self.imp().details_grid
    }

    /// Returns the schema summary host for testing.
    pub(crate) fn schema_summary_host(&self) -> &gtk::Box {
        &self.imp().schema_summary_host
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

/// Clears all children from a container widget.
fn clear_container(container: &gtk::Widget) {
    while let Some(child) = container.first_child() {
        child.unparent();
    }
}

/// Clears all rows from a detail grid before rebuilding the summary.
fn clear_grid(grid: &gtk::Widget) {
    clear_container(grid);
}

/// Appends one read-only label/value row to the ODBC detail grid.
fn attach_detail_value_row(
    grid: &gtk::Grid,
    row: i32,
    label_text: &str,
    value: &str,
    is_secret: bool,
) {
    let label = gtk::Label::new(Some(label_text));
    label.set_xalign(0.0);
    label.add_css_class("dim-label");

    let value_label = gtk::Label::new(None);
    value_label.set_xalign(0.0);
    value_label.set_wrap(true);
    value_label.set_selectable(true);

    if is_secret && !value.trim().is_empty() {
        value_label.set_markup("<i>Value set</i>");
    } else if value.trim().is_empty() {
        value_label.set_text("Not set");
        value_label.add_css_class("dim-label");
    } else {
        value_label.set_text(value);
    }

    grid.attach(&label, 0, row, 1, 1);
    grid.attach(&value_label, 1, row, 1, 1);
}

/// Returns whether an ODBC field should be masked in the read-only summary.
fn field_is_secret(field: &ConnectionFieldValue) -> bool {
    let key = field.key.to_ascii_lowercase();
    field.mask_in_ui
        || key.contains("password")
        || key.contains("secret")
        || key.contains("token")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionSchema, ConnectionSchemaSource, ConnectionType};

    fn sample_odbc_profile() -> ConnectionProfile {
        ConnectionProfile {
            id: 77,
            name: String::from("Warehouse ODBC"),
            description: Some(String::from("Profile used to verify the display widget")),
            connection_type: ConnectionType::Odbc,
            driver_name: String::from("PostgreSQL Unicode"),
            fields: vec![
                ConnectionFieldValue {
                    key: String::from("server"),
                    label: String::from("Server"),
                    value: String::from("db.example.com"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: false,
                },
                ConnectionFieldValue {
                    key: String::from("password"),
                    label: String::from("Password"),
                    value: String::from("super-secret"),
                    required: true,
                    mask_in_ui: true,
                    exclude_from_export: true,
                },
            ],
            supports_schemas: true,
            schemas: vec![
                ConnectionSchema {
                    name: String::from("public"),
                    enabled: true,
                    source: ConnectionSchemaSource::User,
                },
                ConnectionSchema {
                    name: String::from("audit"),
                    enabled: true,
                    source: ConnectionSchemaSource::Found,
                },
            ],
            schemas_fetched: true,
        }
    }

    fn collect_label_texts(widget: &gtk::Widget, texts: &mut Vec<String>) {
        if let Ok(label) = widget.clone().downcast::<gtk::Label>() {
            texts.push(label.text().to_string());
        }

        let mut child = widget.first_child();
        while let Some(next) = child {
            collect_label_texts(&next, texts);
            child = next.next_sibling();
        }
    }

    fn widget_contains_edit_control(widget: &gtk::Widget) -> bool {
        if widget.is::<gtk::Entry>()
            || widget.is::<gtk::Button>()
            || widget.is::<gtk::ComboBox>()
            || widget.is::<gtk::ComboBoxText>()
        {
            return true;
        }

        let mut child = widget.first_child();
        while let Some(next) = child {
            if widget_contains_edit_control(&next) {
                return true;
            }
            child = next.next_sibling();
        }

        false
    }

    /// Verifies the display widget renders the read-only summary rows and no edit controls.
    #[gtk::test]
    fn constructs_odbc_connection_display_with_field_and_schema_summary_rows() {
        let profile = sample_odbc_profile();
        let widget = AkhOdbcConnectionDisplay::new(&profile);

        assert_eq!(
            widget.name_value().text().to_string(),
            profile.name.as_str(),
            "The name row should show the profile name."
        );
        assert_eq!(
            widget.description_value().text().to_string(),
            profile.description.as_deref().unwrap_or("No description"),
            "The description row should show the profile description."
        );
        assert_eq!(
            widget.driver_value().text().to_string(),
            profile.driver_name.as_str(),
            "The driver row should show the selected ODBC driver."
        );

        let mut label_texts = Vec::new();
        collect_label_texts(widget.upcast_ref(), &mut label_texts);
        assert!(
            label_texts.iter().any(|text| text == "Server"),
            "The field list should include the server label."
        );
        assert!(
            label_texts.iter().any(|text| text == "db.example.com"),
            "The field list should include the server value."
        );
        assert!(
            label_texts.iter().any(|text| text == "Password"),
            "The field list should include the password label."
        );
        assert!(
            label_texts.iter().any(|text| text == "Value set"),
            "The field list should mask secret values as Value set."
        );
        assert!(
            label_texts.iter().any(|text| text == "Schemas"),
            "The schema summary section should be present."
        );
        assert!(
            label_texts.iter().any(|text| text.contains("public")),
            "The schema summary should include the enabled schema names."
        );
        assert!(
            !widget_contains_edit_control(widget.upcast_ref()),
            "The display widget should not contain editable entry or button controls."
        );
    }
}
