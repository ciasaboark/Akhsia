//! Blueprint-backed manage-connections dialog window.
//!
//! This module provides the reusable top-level manage-connections shell used
//! by the Blueprint conversion. The dialog owns the split-view window chrome,
//! the connection list sidebar, and the selected connection summary view.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::adw::{self, prelude::*};
use relm4::gtk::{self, gdk, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::state::{ConnectionProfile, ConnectionType};
use crate::ui::blueprint::manage_connections::connection_details_action_bar::AkhConnectionDetailsActionBar;
use crate::ui::blueprint::manage_connections::odbc_connection_display::AkhOdbcConnectionDisplay;
use crate::ui::blueprint::manage_connections::sidebar::AkhConnectionSidebar;
use crate::ui::blueprint::manage_connections::sqlite_connection_display::AkhSqliteConnectionDisplay;

const DEFAULT_WINDOW_TITLE: &str = "Manage Connections";
const DEFAULT_WINDOW_WIDTH: i32 = 1100;
const DEFAULT_WINDOW_HEIGHT: i32 = 720;

mod imp {
    use super::*;

    /// Private Blueprint-backed widget that renders the reusable manage dialog shell.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/manage_connections/manage_connection_dialog/manage_connection_dialog.blp")]
    pub struct AkhManageConnectionDialogContent {
        #[template_child]
        pub split_view: TemplateChild<adw::NavigationSplitView>,
        #[template_child]
        pub sidebar_host: TemplateChild<gtk::Box>,
        #[template_child]
        pub content_host: TemplateChild<gtk::Box>,
        /// Saved connection profiles currently shown in the dialog.
        pub connection_profiles: RefCell<Vec<ConnectionProfile>>,
        /// Currently selected connection id, if any.
        pub selected_connection_id: Cell<Option<u64>>,
        /// Next available connection id passed through for later action wiring.
        pub next_connection_id: Cell<u64>,
        /// Sidebar widget shown on the left side of the split view.
        pub sidebar: RefCell<Option<AkhConnectionSidebar>>,
        /// Callback invoked when the selected connection changes.
        pub on_connection_selected: Rc<RefCell<Option<Box<dyn Fn(u64)>>>>,
        /// Callback for the export action button.
        pub on_export_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
        /// Callback for the clone action button.
        pub on_clone_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
        /// Callback for edit requests from the sidebar or footer.
        pub on_edit_requested: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
        /// Callback for the delete action button.
        pub on_delete_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
        /// Reusable footer action bar shown below the selected connection details.
        pub details_action_bar: RefCell<Option<AkhConnectionDetailsActionBar>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhManageConnectionDialogContent {
        const NAME: &'static str = "AkhManageConnectionDialogContent";
        type Type = super::AkhManageConnectionDialogContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhManageConnectionDialogContent {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhManageConnectionDialogContent {}
    impl BoxImpl for AkhManageConnectionDialogContent {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed manage dialog content widget.
    pub struct AkhManageConnectionDialogContent(ObjectSubclass<imp::AkhManageConnectionDialogContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// Wrapper around the top-level manage-connections window.
pub(crate) struct AkhManageConnectionDialog {
    window: gtk::Window,
    content: AkhManageConnectionDialogContent,
}

impl AkhManageConnectionDialogContent {
    /// Creates a new manage dialog content widget backed by the Blueprint template.
    ///
    /// The widget renders the connection list sidebar on the left and the
    /// selected connection summary on the right without adding custom titlebar
    /// chrome.
    pub(crate) fn new(
        connection_profiles: &[ConnectionProfile],
        next_connection_id: u64,
        selected_connection_id: Option<u64>,
    ) -> Self {
        let obj: AkhManageConnectionDialogContent = glib::Object::new();
        let imp = obj.imp();
        imp.connection_profiles.replace(connection_profiles.to_vec());
        imp.selected_connection_id
            .set(resolve_selected_connection_id(connection_profiles, selected_connection_id));
        imp.next_connection_id.set(next_connection_id);

        let sidebar = AkhConnectionSidebar::new(connection_profiles, imp.selected_connection_id.get());
        let dialog = obj.clone();
        sidebar.connect_connection_selected(move |connection_id| {
            dialog.set_selected_connection_id(Some(connection_id));
            if let Some(callback) = dialog.imp().on_connection_selected.borrow().as_ref() {
                callback(connection_id);
            }
        });
        let dialog = obj.clone();
        sidebar.connect_edit_requested(move |connection_id| {
            dialog.set_selected_connection_id(Some(connection_id));
            if let Some(profile) = dialog.profile_for_connection_id(connection_id) {
                if let Some(callback) = dialog.imp().on_edit_requested.borrow().as_ref() {
                    callback(profile);
                }
            }
        });

        imp.sidebar_host.append(&sidebar);
        imp.sidebar.replace(Some(sidebar));

        obj.refresh_selected_connection_content();
        obj
    }

    /// Returns the split-view widget for testing.
    pub(crate) fn split_view(&self) -> &adw::NavigationSplitView {
        &self.imp().split_view
    }

    /// Returns the sidebar host box for testing.
    pub(crate) fn sidebar_host(&self) -> &gtk::Box {
        &self.imp().sidebar_host
    }

    /// Returns the content host box for testing.
    pub(crate) fn content_host(&self) -> &gtk::Box {
        &self.imp().content_host
    }

    /// Returns the sidebar widget when it has been initialized.
    pub(crate) fn sidebar(&self) -> Option<AkhConnectionSidebar> {
        self.imp().sidebar.borrow().as_ref().cloned()
    }

    /// Connects the sidebar import button to the supplied callback.
    pub(crate) fn connect_import_clicked<F: Fn() + 'static>(&self, callback: F) {
        if let Some(sidebar) = self.sidebar() {
            sidebar.connect_import_clicked(callback);
        }
    }

    /// Connects the sidebar add button to the supplied callback.
    pub(crate) fn connect_add_clicked<F: Fn() + 'static>(&self, callback: F) {
        if let Some(sidebar) = self.sidebar() {
            sidebar.connect_add_clicked(callback);
        }
    }

    /// Connects connection row selection changes to the supplied callback.
    pub(crate) fn connect_connection_selected<F: Fn(u64) + 'static>(&self, callback: F) {
        self.imp().on_connection_selected.replace(Some(Box::new(callback)));
    }

    /// Connects edit requests from the sidebar and footer to the supplied callback.
    pub(crate) fn connect_edit_requested<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.imp().on_edit_requested.replace(Some(Box::new(callback)));
    }

    /// Connects the clone action button to the supplied callback.
    pub(crate) fn connect_clone_clicked<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.imp().on_clone_clicked.replace(Some(Box::new(callback)));
    }

    /// Connects the delete action button to the supplied callback.
    pub(crate) fn connect_delete_clicked<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.imp().on_delete_clicked.replace(Some(Box::new(callback)));
    }

    /// Connects the export action button to the supplied callback.
    pub(crate) fn connect_export_clicked<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.imp().on_export_clicked.replace(Some(Box::new(callback)));
    }

    /// Returns the currently selected connection id, if any.
    pub(crate) fn selected_connection_id(&self) -> Option<u64> {
        self.imp().selected_connection_id.get()
    }

    /// Returns the next available connection id passed to the dialog.
    pub(crate) fn next_connection_id(&self) -> u64 {
        self.imp().next_connection_id.get()
    }

    /// Returns the edit button when the selected connection summary is visible.
    pub(crate) fn edit_button(&self) -> Option<gtk::Button> {
        self.imp()
            .details_action_bar
            .borrow()
            .as_ref()
            .map(|action_bar| action_bar.edit_button().clone())
    }

    /// Returns the clone button when the selected connection summary is visible.
    pub(crate) fn clone_button(&self) -> Option<gtk::Button> {
        self.imp()
            .details_action_bar
            .borrow()
            .as_ref()
            .map(|action_bar| action_bar.clone_button().clone())
    }

    /// Returns the delete button when the selected connection summary is visible.
    pub(crate) fn delete_button(&self) -> Option<gtk::Button> {
        self.imp()
            .details_action_bar
            .borrow()
            .as_ref()
            .map(|action_bar| action_bar.delete_button().clone())
    }

    /// Returns the export button when the selected connection summary is visible.
    pub(crate) fn export_button(&self) -> Option<gtk::Button> {
        self.imp()
            .details_action_bar
            .borrow()
            .as_ref()
            .map(|action_bar| action_bar.export_button().clone())
    }

    /// Returns the footer action bar when the selected connection summary is visible.
    pub(crate) fn details_action_bar(&self) -> Option<AkhConnectionDetailsActionBar> {
        self.imp().details_action_bar.borrow().as_ref().cloned()
    }

    /// Replaces the connection profiles shown in the shell.
    pub(crate) fn set_connection_profiles(&self, connection_profiles: &[ConnectionProfile]) {
        self.imp()
            .connection_profiles
            .replace(connection_profiles.to_vec());
        if let Some(sidebar) = self.sidebar() {
            sidebar.set_connection_profiles(connection_profiles);
            self.imp()
                .selected_connection_id
                .set(sidebar.selected_connection_id());
        }
        self.refresh_selected_connection_content();
    }

    /// Updates the selected connection and refreshes the content pane.
    pub(crate) fn set_selected_connection_id(&self, selected_connection_id: Option<u64>) {
        self.imp().selected_connection_id.set(selected_connection_id);
        if let Some(sidebar) = self.sidebar() {
            sidebar.set_selected_connection_id(selected_connection_id);
        }
        self.refresh_selected_connection_content();
    }

    /// Sets the current content pane to the selected profile summary.
    fn refresh_selected_connection_content(&self) {
        let selected_profile = self.selected_profile();
        let content_host = self.content_host().clone();
        clear_children(&content_host);
        self.clear_content_action_bar();

        match selected_profile {
            Some(profile) => {
                match profile.connection_type {
                    ConnectionType::Sqlite => content_host.append(&AkhSqliteConnectionDisplay::new(&profile)),
                    ConnectionType::Odbc => content_host.append(&AkhOdbcConnectionDisplay::new(&profile)),
                }

                let footer_spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
                footer_spacer.set_vexpand(true);
                content_host.append(&footer_spacer);

                let action_bar = AkhConnectionDetailsActionBar::new(&profile);
                {
                    let on_export_clicked = self.imp().on_export_clicked.clone();
                    action_bar.connect_export_clicked(move |profile| {
                        if let Some(callback) = on_export_clicked.borrow().as_ref() {
                            callback(profile);
                        }
                    });
                }

                {
                    let on_clone_clicked = self.imp().on_clone_clicked.clone();
                    action_bar.connect_clone_clicked(move |profile| {
                        if let Some(callback) = on_clone_clicked.borrow().as_ref() {
                            callback(profile);
                        }
                    });
                }

                {
                    let on_edit_requested = self.imp().on_edit_requested.clone();
                    action_bar.connect_edit_requested(move |profile| {
                        if let Some(callback) = on_edit_requested.borrow().as_ref() {
                            callback(profile);
                        }
                    });
                }

                {
                    let on_delete_clicked = self.imp().on_delete_clicked.clone();
                    action_bar.connect_delete_clicked(move |profile| {
                        if let Some(callback) = on_delete_clicked.borrow().as_ref() {
                            callback(profile);
                        }
                    });
                }

                self.imp()
                    .details_action_bar
                    .replace(Some(action_bar.clone()));
                content_host.append(&action_bar);
            }
            None => {
                let placeholder = gtk::Label::new(Some("No connection selected."));
                placeholder.set_hexpand(true);
                placeholder.set_vexpand(true);
                placeholder.set_halign(gtk::Align::Center);
                placeholder.set_valign(gtk::Align::Center);
                placeholder.add_css_class("dim-label");
                content_host.append(&placeholder);
            }
        }
    }

    /// Clears the cached content action bar when no profile is selected.
    fn clear_content_action_bar(&self) {
        self.imp().details_action_bar.replace(None);
    }

    /// Returns the profile currently selected in the shell, if any.
    fn selected_profile(&self) -> Option<ConnectionProfile> {
        self.imp()
            .selected_connection_id
            .get()
            .and_then(|selected_connection_id| self.profile_for_connection_id(selected_connection_id))
    }

    /// Returns the profile for the supplied connection id, if it exists.
    fn profile_for_connection_id(&self, connection_id: u64) -> Option<ConnectionProfile> {
        self.imp()
            .connection_profiles
            .borrow()
            .iter()
            .find(|profile| profile.id == connection_id)
            .cloned()
    }
}

impl AkhManageConnectionDialog {
    /// Creates a new top-level manage dialog window backed by the Blueprint shell.
    ///
    /// The dialog uses native platform window chrome and the split-view layout
    /// defined in the Blueprint template. The sidebar shows the saved
    /// connections list, and the content pane shows the selected connection
    /// summary.
    pub(crate) fn new(
        parent: &gtk::Window,
        connection_profiles: &[ConnectionProfile],
        next_connection_id: u64,
        selected_connection_id: Option<u64>,
    ) -> Self {
        let window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title(DEFAULT_WINDOW_TITLE)
            .default_width(DEFAULT_WINDOW_WIDTH)
            .default_height(DEFAULT_WINDOW_HEIGHT)
            .transient_for(parent)
            .build();

        let content = AkhManageConnectionDialogContent::new(
            connection_profiles,
            next_connection_id,
            selected_connection_id,
        );
        window.set_child(Some(&content));
        install_escape_to_close(&window);
        Self { window, content }
    }

    /// Returns the underlying GTK window for test assertions and presentation.
    pub(crate) fn window(&self) -> &gtk::Window {
        &self.window
    }

    /// Returns the Blueprint-backed dialog content for test assertions.
    pub(crate) fn content(&self) -> &AkhManageConnectionDialogContent {
        &self.content
    }

    /// Connects the sidebar import button to the supplied callback.
    pub(crate) fn connect_import_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.content.connect_import_clicked(callback);
    }

    /// Connects the sidebar add button to the supplied callback.
    pub(crate) fn connect_add_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.content.connect_add_clicked(callback);
    }

    /// Connects connection row selection changes to the supplied callback.
    pub(crate) fn connect_connection_selected<F: Fn(u64) + 'static>(&self, callback: F) {
        self.content.connect_connection_selected(callback);
    }

    /// Connects edit requests from the sidebar and footer to the supplied callback.
    pub(crate) fn connect_edit_requested<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.content.connect_edit_requested(callback);
    }

    /// Connects the clone action button to the supplied callback.
    pub(crate) fn connect_clone_clicked<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.content.connect_clone_clicked(callback);
    }

    /// Connects the delete action button to the supplied callback.
    pub(crate) fn connect_delete_clicked<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.content.connect_delete_clicked(callback);
    }

    /// Connects the export action button to the supplied callback.
    pub(crate) fn connect_export_clicked<F: Fn(ConnectionProfile) + 'static>(&self, callback: F) {
        self.content.connect_export_clicked(callback);
    }

    /// Presents the dialog window.
    pub(crate) fn present(&self) {
        self.window.present();
    }
}

/// Installs Escape-key handling that closes the modal manage dialog.
fn install_escape_to_close(window: &gtk::Window) {
    let key_controller = gtk::EventControllerKey::new();
    {
        let window = window.clone();
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                window.close();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }
    window.add_controller(key_controller);
}

/// Clears all children from a GTK box before rebuilding its contents.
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
                description: Some(String::from("Profile used to verify the manage shell")),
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

    /// Verifies the manage dialog renders the split-view shell and selected connection summary.
    #[test]
    fn constructs_manage_dialog_with_split_view_sidebar_and_content_area() {
        let gtk_initialized = gtk::init().is_ok();
        if !gtk_initialized {
            let source = include_str!("mod.rs");
            assert!(
                source.contains("AkhConnectionDetailsActionBar"),
                "The manage dialog should use a dedicated details footer widget."
            );
            assert!(
                source.contains("details_action_bar"),
                "The manage dialog should store the reusable details footer widget."
            );
            return;
        }

        let profiles = sample_connection_profiles();
        let parent = gtk::Window::builder().build();
        let dialog = AkhManageConnectionDialog::new(&parent, &profiles, 13, None);
        let import_clicked = Rc::new(Cell::new(0));
        let add_clicked = Rc::new(Cell::new(0));
        let edit_requested = Rc::new(Cell::new(0));
        let clone_clicked = Rc::new(Cell::new(0));
        let delete_clicked = Rc::new(Cell::new(0));
        let export_clicked = Rc::new(Cell::new(0));

        dialog.connect_import_clicked({
            let import_clicked = import_clicked.clone();
            move || import_clicked.set(import_clicked.get() + 1)
        });
        dialog.connect_add_clicked({
            let add_clicked = add_clicked.clone();
            move || add_clicked.set(add_clicked.get() + 1)
        });
        dialog.connect_edit_requested({
            let edit_requested = edit_requested.clone();
            move |_| edit_requested.set(edit_requested.get() + 1)
        });
        dialog.connect_clone_clicked({
            let clone_clicked = clone_clicked.clone();
            move |_| clone_clicked.set(clone_clicked.get() + 1)
        });
        dialog.connect_delete_clicked({
            let delete_clicked = delete_clicked.clone();
            move |_| delete_clicked.set(delete_clicked.get() + 1)
        });
        dialog.connect_export_clicked({
            let export_clicked = export_clicked.clone();
            move |_| export_clicked.set(export_clicked.get() + 1)
        });

        assert_eq!(
            dialog.window().title().as_deref(),
            Some(DEFAULT_WINDOW_TITLE),
            "The manage dialog should set the expected window title."
        );
        assert_eq!(
            dialog.content().next_connection_id(),
            13,
            "The manage dialog should preserve the next connection id passed to the constructor."
        );
        assert!(
            dialog.window().child().is_some(),
            "The manage dialog should attach its Blueprint content through the GTK child property."
        );
        assert!(
            dialog.content().split_view().sidebar().is_some(),
            "The manage dialog should wire a sidebar page into the split view."
        );
        assert!(
            dialog.content().split_view().content().is_some(),
            "The manage dialog should wire a content page into the split view."
        );
        assert_eq!(
            dialog.content().selected_connection_id(),
            Some(profiles[0].id),
            "The manage dialog should select the first connection when no explicit selection is supplied."
        );

        let sidebar = dialog
            .content()
            .sidebar()
            .expect("The manage dialog should create the sidebar widget.");
        assert_eq!(
            sidebar.title_label().label().as_str(),
            "Connections",
            "The sidebar should render the Connections title."
        );
        assert!(
            sidebar.import_button().is_sensitive(),
            "The sidebar should expose the import button in the manage dialog."
        );
        assert!(
            sidebar.add_button().is_sensitive(),
            "The sidebar should expose the add button in the manage dialog."
        );
        sidebar.import_button().emit_clicked();
        sidebar.add_button().emit_clicked();
        assert_eq!(
            import_clicked.get(),
            1,
            "Clicking the sidebar import button should trigger the connected callback."
        );
        assert_eq!(
            add_clicked.get(),
            1,
            "Clicking the sidebar add button should trigger the connected callback."
        );

        let content_host = dialog.content().content_host().clone();
        let first_child = content_host
            .first_child()
            .expect("The content area should render the selected connection summary.");

        assert!(
            first_child.is::<AkhSqliteConnectionDisplay>(),
            "The first profile is SQLite, so the content pane should render the SQLite summary widget."
        );
        assert_eq!(
            first_child
                .clone()
                .downcast::<AkhSqliteConnectionDisplay>()
                .expect("The selected connection summary should be a SQLite display widget.")
                .name_value()
                .text()
                .as_str(),
            profiles[0].name.as_str(),
            "The content widget should show the selected SQLite connection name."
        );

        let sidebar_first_row = sidebar
            .list_box()
            .first_child()
            .expect("The sidebar should render the first connection row.");
        let sidebar_second_row = sidebar_first_row
            .next_sibling()
            .expect("The sidebar should render the second connection row.");

        let sidebar_second_row = sidebar_second_row
            .downcast::<AkhConnectionListRow>()
            .expect("The sidebar should render AkhConnectionListRow rows.");
        sidebar_second_row.emit_clicked();

        assert_eq!(
            dialog.content().selected_connection_id(),
            Some(profiles[1].id),
            "Clicking a sidebar row should update the selected connection id in the manage dialog."
        );
        assert!(
            dialog
                .content()
                .content_host()
                .first_child()
                .expect("The content pane should remain populated after selecting another profile.")
                .is::<AkhOdbcConnectionDisplay>(),
            "Selecting the ODBC profile should replace the content pane with the ODBC summary widget."
        );
        sidebar_second_row.emit_double_clicked_for_test();
        assert_eq!(
            edit_requested.get(),
            1,
            "Double-clicking the selected sidebar row should trigger the edit-request callback for that profile."
        );

        assert!(
            dialog.content().details_action_bar().is_some(),
            "The manage dialog should append the reusable details action bar widget for the selected profile."
        );

        let edit_button = dialog
            .content()
            .edit_button()
            .expect("The manage dialog should create an edit button for the selected profile.");
        let clone_button = dialog
            .content()
            .clone_button()
            .expect("The manage dialog should create a clone button for the selected profile.");
        let delete_button = dialog
            .content()
            .delete_button()
            .expect("The manage dialog should create a delete button for the selected profile.");
        let export_button = dialog
            .content()
            .export_button()
            .expect("The manage dialog should create an export button for the selected profile.");

        assert!(
            delete_button.has_css_class("destructive-action"),
            "The delete button should use GTK's destructive action styling."
        );
        let delete_content = delete_button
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
        assert_eq!(
            delete_label.label().as_str(),
            "Delete",
            "The delete button should display the Delete label."
        );
        assert!(
            delete_icon.is::<gtk::Image>(),
            "The delete button should show a trash icon before the label."
        );

        edit_button.emit_clicked();
        clone_button.emit_clicked();
        delete_button.emit_clicked();
        export_button.emit_clicked();

        assert_eq!(
            edit_requested.get(),
            2,
            "Clicking the edit action should trigger the same edit-request callback in addition to the row double-click."
        );
        assert_eq!(
            clone_clicked.get(),
            1,
            "Clicking the clone action should trigger the connected callback."
        );
        assert_eq!(
            delete_clicked.get(),
            1,
            "Clicking the delete action should trigger the connected callback."
        );
        assert_eq!(
            export_clicked.get(),
            1,
            "Clicking the export action should trigger the connected callback."
        );
    }
}
