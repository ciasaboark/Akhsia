//! Blueprint-backed ODBC connection display widget for connection management.
//!
//! This module provides a reusable read-only widget that renders the ODBC
//! connection summary using a Blueprint template. The widget mirrors the
//! existing manage-connections detail pane layout so the sidebar/content shell
//! can later reuse the same summary without exposing edit controls.

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::state::{ConnectionFieldValue, ConnectionProfile};
use crate::ui::manage_connections::schemas;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint ODBC connection display widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/manage_connections/odbc_connection_display/odbc_connection_display.blp"
    )]
    pub struct AkhOdbcConnectionDisplay {
        #[template_child]
        pub summary_list: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub schema_summary_host: TemplateChild<gtk::Box>,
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
        clear_container(imp.summary_list.upcast_ref());

        append_detail_value_row(imp.summary_list.upcast_ref(), "Name", &profile.name, false);

        let description = profile.description.as_deref().unwrap_or("No description");
        append_detail_value_row(
            imp.summary_list.upcast_ref(),
            "Description",
            description,
            false,
        );

        append_detail_value_row(
            imp.summary_list.upcast_ref(),
            "Driver",
            &profile.driver_name,
            false,
        );

        let access_mode_value = append_detail_value_row(
            imp.summary_list.upcast_ref(), "Access Mode", profile.access_mode_label(), false,
        );
        crate::ui::manage_connections::set_access_mode_label(&access_mode_value, profile);

        for field in &profile.fields {
            append_detail_value_row(
                imp.summary_list.upcast_ref(),
                &field.label,
                &field.value,
                field_is_secret(field),
            );
        }

        clear_container(imp.schema_summary_host.upcast_ref());
        imp.schema_summary_host
            .append(&schemas::build_detail_section(profile));
    }

    #[cfg(test)]
    #[cfg(test)]
    /// Returns the summary list for testing.
    pub(crate) fn summary_list(&self) -> &gtk::ListBox {
        &self.imp().summary_list
    }
}

/// Clears all children from a container widget.
fn clear_container(container: &gtk::Widget) {
    while let Some(child) = container.first_child() {
        // Use each container's removal API so its internal row/child bookkeeping is updated
        // before a changed profile (including its access mode) is rendered again.
        if let Some(list) = container.downcast_ref::<gtk::ListBox>() {
            list.remove(&child);
        } else if let Some(box_) = container.downcast_ref::<gtk::Box>() {
            box_.remove(&child);
        } else {
            child.unparent();
        }
    }
}

/// Appends one read-only label/value row to the ODBC summary list.
fn append_detail_value_row(list: &gtk::ListBox, label_text: &str, value: &str, is_secret: bool) -> gtk::Label {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_margin_top(8);
    row.set_margin_bottom(8);
    row.set_margin_start(12);
    row.set_margin_end(12);
    row.set_hexpand(true);
    row.set_halign(gtk::Align::Fill);

    let label = gtk::Label::new(Some(label_text));
    label.set_xalign(0.0);
    label.add_css_class("dim-label");
    label.set_width_chars(12);

    let value_label = gtk::Label::new(None);
    value_label.set_xalign(0.0);
    value_label.set_hexpand(true);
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

    row.append(&label);
    row.append(&value_label);
    list.append(&row);
    value_label
}

/// Returns whether an ODBC field should be masked in the read-only summary.
fn field_is_secret(field: &ConnectionFieldValue) -> bool {
    let key = field.key.to_ascii_lowercase();
    field.mask_in_ui || key.contains("password") || key.contains("secret") || key.contains("token")
        || crate::odbc_properties::property_keyword(field)
            .is_some_and(crate::odbc_properties::sensitive_keyword)
}

#[cfg(test)]
mod tests {
    /// Access Mode belongs directly below Driver so users can see the requested capability
    /// before inspecting provider-specific fields or schemas.
    #[gtk::test]
    fn access_mode_summary_follows_driver_and_refreshes() {
        let mut profile = sample_odbc_profile();
        let display = AkhOdbcConnectionDisplay::new(&profile);
        let mut labels = Vec::new();
        collect_label_texts(display.upcast_ref(), &mut labels);
        let position = labels.iter().position(|text| text == "Driver").unwrap();
        assert_eq!(&labels[position..position+4], ["Driver", &profile.driver_name, "Access Mode", "Read Only"]);
        profile.allow_writes = true;
        display.set_profile(&profile);
        let mut labels = Vec::new();
        collect_label_texts(display.upcast_ref(), &mut labels);
        assert!(labels.iter().any(|text| text == "Allow writes"));
    }

    use super::*;
    use crate::state::{
        ConnectionFieldValue, ConnectionProfile, ConnectionSchema, ConnectionSchemaSource,
        ConnectionType,
    };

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
            allow_writes: false,
            supports_schemas: true,
            schemas: vec![
                ConnectionSchema {
                    name: String::from("public"),
                    enabled: true,
                    source: ConnectionSchemaSource::User,
                    alias: None,
                },
                ConnectionSchema {
                    name: String::from("audit"),
                    enabled: true,
                    source: ConnectionSchemaSource::Found,
                    alias: None,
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
    fn constructs_odbc_connection_display_with_card_like_detail_layout() {
        let profile = sample_odbc_profile();
        let widget = AkhOdbcConnectionDisplay::new(&profile);

        assert!(
            widget.summary_list().has_css_class("boxed-list"),
            "The ODBC display should use a boxed-list layout for the top summary."
        );
        assert!(
            widget.summary_list().first_child().is_some(),
            "The ODBC summary should render at least one structured row."
        );

        let mut label_texts = Vec::new();
        collect_label_texts(widget.upcast_ref(), &mut label_texts);
        assert!(
            label_texts.iter().any(|text| text == "Name"),
            "The structured ODBC summary should include the name label."
        );
        assert!(
            label_texts.iter().any(|text| text == "Warehouse ODBC"),
            "The structured ODBC summary should include the profile name value."
        );
        assert!(
            label_texts
                .iter()
                .any(|text| text == profile.description.as_deref().unwrap_or("No description")),
            "The structured ODBC summary should include the description value."
        );
        assert!(
            label_texts.iter().any(|text| text == "Description"),
            "The structured ODBC summary should include the description label."
        );
        assert!(
            label_texts
                .iter()
                .any(|text| text == profile.driver_name.as_str()),
            "The structured ODBC summary should include the driver value."
        );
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
