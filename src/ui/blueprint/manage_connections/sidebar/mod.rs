//! Blueprint-backed manage-connections sidebar widget.
//!
//! This module provides the reusable master-side panel used by the future
//! split-view manage-connections dialog. The sidebar renders the connection
//! heading, the saved connection rows, and the import/add actions while
//! keeping selection handling inside the widget.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::state::ConnectionProfile;
use crate::ui::blueprint::manage_connections::action_bar::AkhConnectionActionBar;
use crate::ui::blueprint::manage_connections::connection_list_row::AkhConnectionListRow;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint manage-connections sidebar widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/manage_connections/sidebar/sidebar.blp")]
    pub struct AkhConnectionSidebar {
        #[template_child]
        pub title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub action_bar_host: TemplateChild<gtk::Box>,
        #[template_child]
        pub list_box: TemplateChild<gtk::Box>,
        /// Saved connection profiles currently shown in the sidebar.
        pub connection_profiles: RefCell<Vec<ConnectionProfile>>,
        /// Currently selected connection id, if any.
        pub selected_connection_id: Cell<Option<u64>>,
        /// Callback for connection selection changes.
        pub on_connection_selected: Rc<RefCell<Option<Box<dyn Fn(u64)>>>>,
        /// Callback for the import button.
        pub on_import_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
        /// Callback for the add button.
        pub on_add_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
        /// Reusable import/add action bar embedded in the sidebar.
        pub action_bar: RefCell<Option<AkhConnectionActionBar>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhConnectionSidebar {
        const NAME: &'static str = "AkhConnectionSidebar";
        type Type = super::AkhConnectionSidebar;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhConnectionSidebar {
        fn dispose(&self) {
            let obj = self.obj();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhConnectionSidebar {}
    impl BoxImpl for AkhConnectionSidebar {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed manage-connections sidebar widget.
    pub struct AkhConnectionSidebar(ObjectSubclass<imp::AkhConnectionSidebar>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhConnectionSidebar {
    /// Creates a new sidebar widget backed by the Blueprint template.
    ///
    /// The widget renders the `Connections` heading, the import/add action bar,
    /// and the saved connection rows that the manage shell will later place on
    /// the left side of the split view.
    pub(crate) fn new(connection_profiles: &[ConnectionProfile], selected_connection_id: Option<u64>) -> Self {
        let obj: AkhConnectionSidebar = glib::Object::new();
        obj.configure_action_buttons();
        obj.set_connection_profiles(connection_profiles);
        obj.set_selected_connection_id(selected_connection_id);
        obj
    }

    /// Replaces the sidebar's connection list and rebuilds the rows.
    pub(crate) fn set_connection_profiles(&self, connection_profiles: &[ConnectionProfile]) {
        self.imp()
            .connection_profiles
            .replace(connection_profiles.to_vec());
        self.rebuild_connection_rows();
    }

    /// Updates the selected connection id and rebuilds the rows.
    pub(crate) fn set_selected_connection_id(&self, selected_connection_id: Option<u64>) {
        self.imp().selected_connection_id.set(selected_connection_id);
        self.rebuild_connection_rows();
    }

    /// Connects the import button to the supplied callback.
    pub(crate) fn connect_import_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp().on_import_clicked.replace(Some(Box::new(callback)));
    }

    /// Connects the add button to the supplied callback.
    pub(crate) fn connect_add_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp().on_add_clicked.replace(Some(Box::new(callback)));
    }

    /// Connects the row-selection callback used by the manage shell.
    pub(crate) fn connect_connection_selected<F: Fn(u64) + 'static>(&self, callback: F) {
        self.imp().on_connection_selected.replace(Some(Box::new(callback)));
    }

    /// Returns the sidebar title label for testing.
    pub(crate) fn title_label(&self) -> &gtk::Label {
        &self.imp().title_label
    }

    /// Returns the import button for testing.
    pub(crate) fn import_button(&self) -> gtk::Button {
        self.imp()
            .action_bar
            .borrow()
            .as_ref()
            .expect("The sidebar action bar should be initialized.")
            .import_button()
            .clone()
    }

    /// Returns the add button for testing.
    pub(crate) fn add_button(&self) -> gtk::Button {
        self.imp()
            .action_bar
            .borrow()
            .as_ref()
            .expect("The sidebar action bar should be initialized.")
            .add_button()
            .clone()
    }

    /// Returns the list container for testing.
    pub(crate) fn list_box(&self) -> &gtk::Box {
        &self.imp().list_box
    }

    /// Returns the currently selected connection id, if any.
    pub(crate) fn selected_connection_id(&self) -> Option<u64> {
        self.imp().selected_connection_id.get()
    }

    /// Configures the icon-only toolbar buttons used by the sidebar.
    fn configure_action_buttons(&self) {
        let action_bar = AkhConnectionActionBar::new();
        self.imp().action_bar_host.append(&action_bar);

        {
            let on_import_clicked = self.imp().on_import_clicked.clone();
            action_bar.connect_import_clicked(move || {
                if let Some(callback) = on_import_clicked.borrow().as_ref() {
                    callback();
                }
            });
        }

        {
            let on_add_clicked = self.imp().on_add_clicked.clone();
            action_bar.connect_add_clicked(move || {
                if let Some(callback) = on_add_clicked.borrow().as_ref() {
                    callback();
                }
            });
        }

        self.imp().action_bar.replace(Some(action_bar));
    }

    /// Rebuilds the visible list rows from the current sidebar state.
    fn rebuild_connection_rows(&self) {
        clear_children(self.imp().list_box.upcast_ref());

        let connection_profiles = self.imp().connection_profiles.borrow().clone();
        let selected_connection_id = resolve_selected_connection_id(
            &connection_profiles,
            self.imp().selected_connection_id.get(),
        );
        self.imp().selected_connection_id.set(selected_connection_id);

        for profile in connection_profiles {
            let row = AkhConnectionListRow::new(&profile, selected_connection_id == Some(profile.id));
            let sidebar = self.clone();
            let on_connection_selected = self.imp().on_connection_selected.clone();
            row.connect_clicked(move |_| {
                sidebar.set_selected_connection_id(Some(profile.id));
                if let Some(callback) = on_connection_selected.borrow().as_ref() {
                    callback(profile.id);
                }
            });

            self.imp().list_box.append(&row);
        }
    }
}

/// Clears all children from a GTK box before rebuilding its rows.
fn clear_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Resolves the selected connection id against the current profile list.
fn resolve_selected_connection_id(
    connection_profiles: &[ConnectionProfile],
    selected_connection_id: Option<u64>,
) -> Option<u64> {
    if let Some(selected_connection_id) = selected_connection_id
        .filter(|selected_connection_id| {
            connection_profiles
                .iter()
                .any(|profile| profile.id == *selected_connection_id)
        })
    {
        return Some(selected_connection_id);
    }

    connection_profiles.first().map(|profile| profile.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionSchema, ConnectionSchemaSource, ConnectionType};

    fn sample_connection_profiles() -> Vec<ConnectionProfile> {
        vec![
            ConnectionProfile {
                id: 11,
                name: String::from("Warehouse SQLite"),
                description: Some(String::from("Profile used to verify sidebar rendering")),
                connection_type: ConnectionType::Sqlite,
                driver_name: String::from("SQLite"),
                fields: vec![ConnectionFieldValue {
                    key: String::from("database_file"),
                    label: String::from("Database File"),
                    value: String::from("/tmp/warehouse.sqlite"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: false,
                }],
                supports_schemas: false,
                schemas: Vec::new(),
                schemas_fetched: false,
            },
            ConnectionProfile {
                id: 12,
                name: String::from("Warehouse ODBC"),
                description: Some(String::from("A second profile for selection checks")),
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
            },
        ]
    }

    /// Verifies the sidebar renders the title, action buttons, rows, and selection callback.
    #[gtk::test]
    fn constructs_sidebar_with_connections_title_and_action_buttons() {
        let profiles = sample_connection_profiles();
        let sidebar = AkhConnectionSidebar::new(&profiles, Some(11));

        assert_eq!(
            sidebar.title_label().label().as_str(),
            "Connections",
            "The sidebar should render the Connections title."
        );
        assert!(
            sidebar.import_button().tooltip_text().as_deref() == Some("Import connection"),
            "The import button should expose the expected tooltip."
        );
        assert!(
            sidebar.add_button().tooltip_text().as_deref() == Some("Add connection"),
            "The add button should expose the expected tooltip."
        );

        let first_child = sidebar
            .list_box()
            .first_child()
            .expect("The sidebar should render at least one connection row.");
        let first_row = first_child
            .downcast::<AkhConnectionListRow>()
            .expect("The sidebar should render AkhConnectionListRow widgets.");
        assert_eq!(
            first_row.name_value().text().as_str(),
            profiles[0].name.as_str(),
            "The first rendered row should show the first profile name."
        );
        assert!(
            first_row.has_css_class("selected-connection-row"),
            "The first row should be selected when its id is passed to the widget constructor."
        );

        let second_child = first_row
            .next_sibling()
            .expect("The sidebar should render a second connection row for the ODBC profile.");
        let second_row = second_child
            .downcast::<AkhConnectionListRow>()
            .expect("The second sidebar row should also use AkhConnectionListRow.");
        assert_eq!(
            second_row.name_value().text().as_str(),
            profiles[1].name.as_str(),
            "The second rendered row should show the second profile name."
        );
        assert!(
            !second_row.has_css_class("selected-connection-row"),
            "Only the selected connection row should carry the selected styling."
        );

        let selected_connection_id = Rc::new(Cell::new(None));
        let selected_connection_id_clone = selected_connection_id.clone();
        sidebar.connect_connection_selected(move |connection_id| {
            selected_connection_id_clone.set(Some(connection_id));
        });

        second_row.emit_clicked();

        assert_eq!(
            selected_connection_id.get(),
            Some(profiles[1].id),
            "Clicking a sidebar row should emit its connection id to the selection callback."
        );
        assert_eq!(
            sidebar.selected_connection_id(),
            Some(profiles[1].id),
            "Clicking a sidebar row should update the widget's selected connection id."
        );

        let refreshed_first_row = sidebar
            .list_box()
            .first_child()
            .expect("The sidebar should still render the first row after selection changes.")
            .downcast::<AkhConnectionListRow>()
            .expect("The refreshed first row should still use AkhConnectionListRow.");
        let refreshed_second_row = refreshed_first_row
            .next_sibling()
            .expect("The sidebar should still render the second row after selection changes.")
            .downcast::<AkhConnectionListRow>()
            .expect("The refreshed second row should still use AkhConnectionListRow.");
        assert!(
            !refreshed_first_row.has_css_class("selected-connection-row"),
            "Selecting a different row should remove the selected styling from the previous row."
        );
        assert!(
            refreshed_second_row.has_css_class("selected-connection-row"),
            "Selecting a different row should apply the selected styling to the clicked row."
        );
    }
}
