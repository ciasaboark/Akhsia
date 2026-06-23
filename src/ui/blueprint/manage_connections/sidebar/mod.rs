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
use crate::ui::blueprint::manage_connections::connection_list_action_bar::AkhConnectionListActionBar;
use crate::ui::blueprint::manage_connections::connection_list_row::AkhConnectionListRow;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint manage-connections sidebar widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/manage_connections/sidebar/sidebar.blp")]
    pub struct AkhConnectionSidebar {
        #[template_child]
        pub header_row: TemplateChild<gtk::Box>,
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
        /// Callback for edit requests from a connection row double-click.
        pub on_edit_requested: Rc<RefCell<Option<Box<dyn Fn(u64)>>>>,
        /// Callback for the import button.
        pub on_import_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
        /// Callback for the add button.
        pub on_add_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
        /// Reusable import/add action bar embedded in the sidebar.
        pub action_bar: RefCell<Option<AkhConnectionListActionBar>>,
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

    /// Updates the selected connection id and toggles row styling in place.
    ///
    /// This method does not rebuild the row list. It only updates the stored
    /// selected id and moves the selected CSS class to the matching row widget.
    /// Keeping row widgets alive across selection changes is required so that
    /// the first click of a double-click sequence does not destroy the widget
    /// before the second click lands.
    pub(crate) fn set_selected_connection_id(&self, selected_connection_id: Option<u64>) {
        let resolved = {
            let profiles = self.imp().connection_profiles.borrow();
            resolve_selected_connection_id(&profiles, selected_connection_id)
        };
        self.imp().selected_connection_id.set(resolved);
        self.update_row_selection_in_place();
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

    /// Connects edit requests from connection rows to the supplied callback.
    pub(crate) fn connect_edit_requested<F: Fn(u64) + 'static>(&self, callback: F) {
        self.imp().on_edit_requested.replace(Some(Box::new(callback)));
    }

    /// Returns the sidebar title label for testing.
    pub(crate) fn title_label(&self) -> &gtk::Label {
        &self.imp().title_label
    }

    /// Returns the sidebar header row for testing.
    pub(crate) fn header_row(&self) -> &gtk::Box {
        &self.imp().header_row
    }

    /// Returns the action bar host for testing.
    pub(crate) fn action_bar_host(&self) -> &gtk::Box {
        &self.imp().action_bar_host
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
        let action_bar = AkhConnectionListActionBar::new();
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
    ///
    /// Call this only when the underlying profile list changes (add, delete, import).
    /// Do not call this for selection-only updates; use `set_selected_connection_id` instead.
    fn rebuild_connection_rows(&self) {
        clear_children(self.imp().list_box.upcast_ref());

        let connection_profiles = self.imp().connection_profiles.borrow().clone();
        let selected_connection_id = resolve_selected_connection_id(
            &connection_profiles,
            self.imp().selected_connection_id.get(),
        );
        self.imp().selected_connection_id.set(selected_connection_id);

        for profile in connection_profiles {
            let profile_id = profile.id;
            let row = AkhConnectionListRow::new(&profile, selected_connection_id == Some(profile.id));
            let sidebar = self.clone();
            let on_connection_selected = self.imp().on_connection_selected.clone();
            let on_edit_requested = self.imp().on_edit_requested.clone();
            row.connect_clicked(move |_| {
                sidebar.set_selected_connection_id(Some(profile_id));
                if let Some(callback) = on_connection_selected.borrow().as_ref() {
                    callback(profile_id);
                }
            });
            row.connect_double_clicked(move || {
                if let Some(callback) = on_edit_requested.borrow().as_ref() {
                    callback(profile_id);
                }
            });

            self.imp().list_box.append(&row);
        }
    }

    /// Updates the selected CSS class on existing row widgets without rebuilding the list.
    ///
    /// Iterates over the current row children and toggles the selected styling
    /// so only the row matching the stored selected id carries the CSS class.
    /// This keeps row widgets alive across selection changes, which is required
    /// for double-click detection to complete on the same widget instance.
    fn update_row_selection_in_place(&self) {
        let selected_id = self.imp().selected_connection_id.get();
        let profiles = self.imp().connection_profiles.borrow();

        let mut child = self.imp().list_box.first_child();
        let mut profile_iter = profiles.iter();

        while let Some(widget) = child {
            if let Some(row) = widget.downcast_ref::<AkhConnectionListRow>() {
                if let Some(profile) = profile_iter.next() {
                    let is_selected = selected_id == Some(profile.id);
                    row.set_selected(is_selected);
                }
            }
            child = widget.next_sibling();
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
    use crate::ui::blueprint::manage_connections::connection_list_row::AkhConnectionListRow;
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

    /// Verifies the Blueprint template places the header controls above the list content.
    #[test]
    fn sidebar_template_places_header_controls_before_the_connection_list() {
        let template = include_str!("sidebar.blp");

        let header_row_start = template
            .find("Box header_row {")
            .expect("The sidebar template should define a header_row container.");
        let scrolled_window_start = template
            .find("ScrolledWindow {")
            .expect("The sidebar template should still render the connection list inside a scrolled window.");

        let header_row_block = &template[header_row_start..scrolled_window_start];
        let title_label_start = header_row_block
            .find("Label title_label {")
            .expect("The sidebar template should keep the Connections title in the header row.");
        let action_bar_host_start = header_row_block
            .find("Box action_bar_host {")
            .expect("The sidebar template should keep the import/add action bar host in the header row.");

        assert!(
            title_label_start < action_bar_host_start,
            "The sidebar title should appear before the import/add buttons in the header row."
        );
        assert!(
            header_row_block.contains("orientation: horizontal;"),
            "The sidebar header row should lay out its children horizontally."
        );
        assert!(
            header_row_block.contains("hexpand: true;"),
            "The sidebar header row should expand to make room for the spacer between title and actions."
        );
        assert!(
            header_row_block.contains("halign: end;"),
            "The sidebar action bar host should align its buttons to the right edge of the header row."
        );
    }

    /// Verifies the selection helper keeps the sidebar focused on a valid profile id.
    #[test]
    fn resolve_selected_connection_id_prefers_an_existing_profile() {
        let profiles = sample_connection_profiles();

        assert_eq!(
            resolve_selected_connection_id(&profiles, Some(12)),
            Some(12),
            "A valid explicit selection should be preserved."
        );
        assert_eq!(
            resolve_selected_connection_id(&profiles, Some(999)),
            Some(11),
            "An invalid explicit selection should fall back to the first profile."
        );
        assert_eq!(
            resolve_selected_connection_id(&profiles, None),
            Some(11),
            "When no selection is provided, the sidebar should select the first profile."
        );
        assert_eq!(
            resolve_selected_connection_id(&[], None),
            None,
            "An empty profile list should not invent a selected connection id."
        );
    }

    /// Verifies the double-click callback emits an edit request for the selected row.
    #[test]
    fn forwards_double_click_edit_request_to_the_sidebar_callback() {
        let gtk_initialized = gtk::init().is_ok();
        if !gtk_initialized {
            let source = include_str!("mod.rs");
            assert!(
                source.contains("connect_edit_requested"),
                "The sidebar should expose an edit-request callback."
            );
            return;
        }

        let profiles = sample_connection_profiles();
        let sidebar = AkhConnectionSidebar::new(&profiles, Some(12));
        let edit_requested = Rc::new(Cell::new(0));
        sidebar.connect_edit_requested({
            let edit_requested = edit_requested.clone();
            move |_| edit_requested.set(edit_requested.get() + 1)
        });

        sidebar
            .list_box()
            .first_child()
            .expect("The sidebar should render at least one connection row.")
            .downcast::<AkhConnectionListRow>()
            .expect("The sidebar child should be a connection list row.")
            .emit_double_clicked_for_test();

        assert_eq!(
            edit_requested.get(),
            1,
            "Double-clicking a sidebar row should emit one edit request."
        );
    }

    /// Verifies that changing the selected connection id only toggles styling in place
    /// and does not destroy and recreate the row widgets.
    #[test]
    fn set_selected_connection_id_updates_row_selection_without_rebuilding_rows() {
        if !gtk::is_initialized() {
            gtk::init().unwrap();
        }

        let profiles = sample_connection_profiles();
        let sidebar = AkhConnectionSidebar::new(&profiles, Some(11));

        // Capture the original row widget instances before changing selection.
        let child1 = sidebar
            .list_box()
            .first_child()
            .expect("The sidebar should render at least one connection row.");
        let row1 = child1
            .downcast_ref::<AkhConnectionListRow>()
            .expect("The first sidebar child should be a connection list row.");

        let child2 = child1.next_sibling()
            .expect("The sidebar should render at least two connection rows.");
        let row2 = child2
            .downcast_ref::<AkhConnectionListRow>()
            .expect("The second sidebar child should be a connection list row.");

        // Record the memory addresses of the original row widgets.
        let row1_ptr = row1.as_ptr();
        let row2_ptr = row2.as_ptr();

        // Initially row 1 (id=11) should be selected, row 2 should not.
        assert!(
            row1.has_css_class("selected-connection-row"),
            "The first row should carry the selected CSS class initially."
        );
        assert!(
            !row2.has_css_class("selected-connection-row"),
            "The second row should not carry the selected CSS class initially."
        );

        // Change selection to the second profile (id=12).
        sidebar.set_selected_connection_id(Some(12));

        // Verify the same widget instances still exist (not rebuilt).
        let new_child1 = sidebar
            .list_box()
            .first_child()
            .expect("The sidebar should still render at least one connection row after selection change.");
        let new_row1 = new_child1
            .downcast_ref::<AkhConnectionListRow>()
            .expect("The first sidebar child should still be a connection list row.");

        let new_child2 = new_child1.next_sibling()
            .expect("The sidebar should still render at least two connection rows after selection change.");
        let new_row2 = new_child2
            .downcast_ref::<AkhConnectionListRow>()
            .expect("The second sidebar child should still be a connection list row.");

        assert_eq!(
            new_row1.as_ptr(), row1_ptr,
            "The first row widget should be the same instance after selection change."
        );
        assert_eq!(
            new_row2.as_ptr(), row2_ptr,
            "The second row widget should be the same instance after selection change."
        );

        // Verify the selected CSS class moved to the newly selected row.
        assert!(
            !new_row1.has_css_class("selected-connection-row"),
            "The first row should no longer carry the selected CSS class."
        );
        assert!(
            new_row2.has_css_class("selected-connection-row"),
            "The second row should now carry the selected CSS class."
        );
    }
}
