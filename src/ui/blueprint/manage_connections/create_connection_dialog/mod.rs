//! Blueprint-backed create-connection dialog window.
//!
//! This module provides the reusable add-dialog shell used by the manage-
//! connections flow. The dialog wraps the existing SQLite and ODBC editor
//! widgets and schema editor in a tabbed window with standard GTK window
//! chrome.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, gdk, glib, prelude::*, subclass::prelude::*};

use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType};
use crate::ui::blueprint::manage_connections::odbc_connection_editor::{
    AkhOdbcConnectionEditor,
    build_connection_editor_validation_updater as build_odbc_connection_editor_validation_updater,
    editor_profile_from_controls as build_odbc_editor_profile_from_controls,
    rebuild_dynamic_fields as rebuild_odbc_dynamic_fields,
    selected_driver_name as selected_odbc_driver_name,
    set_driver_selector_to_name as set_odbc_driver_selector_to_name,
};
use crate::ui::blueprint::manage_connections::schema_editor::AkhConnectionSchemaEditor;
use crate::ui::blueprint::manage_connections::sqlite_connection_editor::AkhSqliteConnectionEditor;
use crate::ui::manage_connections::schemas::SchemaUiContext;

const DEFAULT_WINDOW_TITLE: &str = "Add Connection";
const DEFAULT_WINDOW_WIDTH: i32 = 720;
const DEFAULT_WINDOW_HEIGHT: i32 = 640;
const CONNECTION_TYPE_LABEL_COLUMN: u32 = 0;

#[derive(Clone)]
enum ConnectionEditorVariant {
    Sqlite(AkhSqliteConnectionEditor),
    Odbc(AkhOdbcConnectionEditor),
}

mod imp {
    use super::*;

    /// Private Blueprint-backed widget that renders the reusable add-dialog content.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/manage_connections/create_connection_dialog/create_connection_dialog.blp"
    )]
    pub struct AkhCreateConnectionDialogContent {
        #[template_child]
        pub driver_selector: TemplateChild<gtk::ComboBox>,
        #[template_child]
        pub notebook_host: TemplateChild<gtk::Box>,
        #[template_child]
        pub status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub cancel_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub create_button: TemplateChild<gtk::Button>,
        /// Notebook shown in the dialog.
        pub notebook: RefCell<Option<gtk::Notebook>>,
        /// Host box where the active editor widget is swapped in.
        pub connection_editor_host: RefCell<Option<gtk::Box>>,
        /// SQLite editor kept alive even when the ODBC editor is active.
        pub sqlite_editor: RefCell<Option<AkhSqliteConnectionEditor>>,
        /// ODBC editor kept alive even when the SQLite editor is active.
        pub odbc_editor: RefCell<Option<AkhOdbcConnectionEditor>>,
        /// Currently active editor widget.
        pub connection_editor: RefCell<Option<ConnectionEditorVariant>>,
        /// Schema editor shown in the tabbed shell.
        pub schema_editor: RefCell<Option<AkhConnectionSchemaEditor>>,
        /// Draft profile used by the schema editor.
        pub schema_draft_profiles: RefCell<Option<Rc<RefCell<Vec<ConnectionProfile>>>>>,
        /// Profile id represented by the schema draft.
        pub schema_draft_profile_id: Cell<u64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhCreateConnectionDialogContent {
        const NAME: &'static str = "AkhCreateConnectionDialogContent";
        type Type = super::AkhCreateConnectionDialogContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhCreateConnectionDialogContent {
        fn dispose(&self) {
            let obj = self.obj();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhCreateConnectionDialogContent {}
    impl BoxImpl for AkhCreateConnectionDialogContent {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed add-dialog content widget.
    pub struct AkhCreateConnectionDialogContent(ObjectSubclass<imp::AkhCreateConnectionDialogContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// Wrapper around the modal create dialog window.
pub(crate) struct AkhCreateConnectionDialog {
    window: gtk::Window,
    content: AkhCreateConnectionDialogContent,
}

impl AkhCreateConnectionDialogContent {
    /// Creates a new add-dialog content widget backed by the Blueprint template.
    ///
    /// The widget starts with the SQLite editor selected unless `initial_driver`
    /// points at a non-SQLite driver, in which case the ODBC editor is shown.
    pub(crate) fn new(parent: &gtk::Window, initial_driver: Option<&str>) -> Self {
        let obj: AkhCreateConnectionDialogContent = glib::Object::new();
        let imp = obj.imp();
        configure_connection_type_selector(&imp.driver_selector);
        populate_connection_type_selector(&imp.driver_selector);
        set_initial_connection_type(&imp.driver_selector, initial_driver);

        let notebook = gtk::Notebook::new();
        notebook.set_hexpand(true);
        notebook.set_vexpand(true);

        let connection_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
        connection_page.set_hexpand(true);
        connection_page.set_vexpand(true);
        connection_page.set_margin_top(8);
        connection_page.set_margin_bottom(8);
        connection_page.set_margin_start(8);
        connection_page.set_margin_end(8);

        let connection_editor_host = gtk::Box::new(gtk::Orientation::Vertical, 8);
        connection_editor_host.set_hexpand(true);
        connection_editor_host.set_vexpand(true);
        connection_page.append(&connection_editor_host);

        let schema_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
        schema_page.set_hexpand(true);
        schema_page.set_vexpand(true);
        schema_page.set_margin_top(8);
        schema_page.set_margin_bottom(8);
        schema_page.set_margin_start(8);
        schema_page.set_margin_end(8);

        let sqlite_editor = AkhSqliteConnectionEditor::new(parent, None);
        let odbc_editor = AkhOdbcConnectionEditor::new(None);
        let schema_draft_profile_id = 0;

        let initial_driver = initial_driver
            .map(normalize_driver_type_label)
            .unwrap_or_else(|| String::from("SQLite"));
        let initial_is_sqlite = is_sqlite_driver_type(&initial_driver);

        let schema_draft_profiles = Rc::new(RefCell::new(vec![build_schema_draft_profile(
            schema_draft_profile_id,
            &sqlite_editor,
            &odbc_editor,
            if initial_is_sqlite {
                ConnectionType::Sqlite
            } else {
                ConnectionType::Odbc
            },
        )]));
        let schema_context = SchemaUiContext {
            window: parent.clone(),
            connection_profiles: schema_draft_profiles.clone(),
            next_connection_id: Rc::new(Cell::new(schema_draft_profile_id + 1)),
            on_changed: Rc::new(|_| {}),
            selected_connection_id: Rc::new(RefCell::new(Some(schema_draft_profile_id))),
            list_box: gtk::Box::new(gtk::Orientation::Vertical, 0),
            detail_panel: gtk::Box::new(gtk::Orientation::Vertical, 0),
            persist_immediately: false,
        };
        let schema_editor = AkhConnectionSchemaEditor::new(schema_draft_profile_id, schema_context);

        notebook.append_page(&connection_page, Some(&gtk::Label::new(Some("Connection"))));
        notebook.append_page(&schema_editor, Some(&gtk::Label::new(Some("Schema"))));
        imp.notebook_host.append(&notebook);

        imp.notebook.replace(Some(notebook));
        imp.connection_editor_host
            .replace(Some(connection_editor_host));
        imp.sqlite_editor.replace(Some(sqlite_editor.clone()));
        imp.odbc_editor.replace(Some(odbc_editor.clone()));
        imp.connection_editor.replace(Some(if initial_is_sqlite {
            ConnectionEditorVariant::Sqlite(sqlite_editor.clone())
        } else {
            ConnectionEditorVariant::Odbc(odbc_editor.clone())
        }));
        imp.schema_editor.replace(Some(schema_editor.clone()));
        imp.schema_draft_profiles
            .replace(Some(schema_draft_profiles.clone()));
        imp.schema_draft_profile_id.set(schema_draft_profile_id);

        if initial_is_sqlite {
            obj.swap_active_editor(ConnectionEditorVariant::Sqlite(sqlite_editor));
        } else {
            if !initial_driver.is_empty() {
                set_odbc_driver_selector_to_name(odbc_editor.driver_selector(), &initial_driver);
            } else {
                set_initial_odbc_driver(&odbc_editor);
            }
            obj.swap_active_editor(ConnectionEditorVariant::Odbc(odbc_editor.clone()));
        }

        install_odbc_editor_handlers(obj.clone(), odbc_editor.clone());
        obj.update_schema_tab_visibility_from_active_editor();
        obj.install_driver_change_handlers();
        obj
    }

    /// Returns the notebook for testing.
    pub(crate) fn notebook(&self) -> gtk::Notebook {
        self.imp()
            .notebook
            .borrow()
            .as_ref()
            .expect("The add dialog notebook should be initialized.")
            .clone()
    }

    /// Returns the outer driver selector for testing and wiring.
    pub(crate) fn driver_selector(&self) -> &gtk::ComboBox {
        &self.imp().driver_selector
    }

    /// Returns the create button for testing and wiring.
    pub(crate) fn create_button(&self) -> &gtk::Button {
        &self.imp().create_button
    }

    /// Returns the cancel button for testing and wiring.
    pub(crate) fn cancel_button(&self) -> &gtk::Button {
        &self.imp().cancel_button
    }

    /// Returns the status label for validation feedback.
    pub(crate) fn status_label(&self) -> &gtk::Label {
        &self.imp().status_label
    }

    /// Returns the currently active SQLite editor, if the dialog is showing it.
    pub(crate) fn sqlite_editor(&self) -> Option<AkhSqliteConnectionEditor> {
        self.imp()
            .connection_editor
            .borrow()
            .as_ref()
            .and_then(|editor| match editor {
                ConnectionEditorVariant::Sqlite(widget) => Some(widget.clone()),
                ConnectionEditorVariant::Odbc(_) => None,
            })
    }

    /// Returns the currently active ODBC editor, if the dialog is showing it.
    pub(crate) fn odbc_editor(&self) -> Option<AkhOdbcConnectionEditor> {
        self.imp()
            .connection_editor
            .borrow()
            .as_ref()
            .and_then(|editor| match editor {
                ConnectionEditorVariant::Sqlite(_) => None,
                ConnectionEditorVariant::Odbc(widget) => Some(widget.clone()),
            })
    }

    /// Returns the schema editor widget.
    pub(crate) fn schema_editor(&self) -> Option<AkhConnectionSchemaEditor> {
        self.imp().schema_editor.borrow().as_ref().cloned()
    }

    /// Returns the current schema draft profile used by the schema editor.
    pub(crate) fn schema_draft_profile(&self) -> Option<ConnectionProfile> {
        let imp = self.imp();
        let profile_id = imp.schema_draft_profile_id.get();
        let schema_draft_profiles = imp.schema_draft_profiles.borrow();
        let schema_draft_profiles = schema_draft_profiles.as_ref()?;
        schema_draft_profiles
            .borrow()
            .iter()
            .find(|profile| profile.id == profile_id)
            .cloned()
    }

    /// Writes a validation message into the dialog status line.
    pub(crate) fn set_status_text(&self, message: Option<&str>) {
        match message {
            Some(message) if !message.trim().is_empty() => {
                self.status_label().set_label(message);
                self.status_label().set_visible(true);
            }
            _ => {
                self.status_label().set_label("");
                self.status_label().set_visible(false);
            }
        }
    }

    /// Connects the cancel button to the supplied callback.
    pub(crate) fn connect_cancel_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.cancel_button().connect_clicked(move |_| callback());
    }

    /// Connects the create button to the supplied callback.
    pub(crate) fn connect_create_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.create_button().connect_clicked(move |_| callback());
    }

    /// Swaps the active editor widget into the connection tab host.
    fn swap_active_editor(&self, editor: ConnectionEditorVariant) {
        let imp = self.imp();
        let host = imp
            .connection_editor_host
            .borrow()
            .as_ref()
            .expect("The add dialog editor host should be initialized.")
            .clone();

        clear_children(&host);
        match &editor {
            ConnectionEditorVariant::Sqlite(widget) => host.append(widget),
            ConnectionEditorVariant::Odbc(widget) => host.append(widget),
        }
        imp.connection_editor.replace(Some(editor));
    }

    /// Updates the schema tab visibility based on the active editor state.
    fn update_schema_tab_visibility_from_active_editor(&self) {
        let Some(schema_editor) = self.schema_editor() else {
            return;
        };

        let supports_schemas = self
            .odbc_editor()
            .map(|odbc_editor| odbc_editor.supports_schemas_check().is_active())
            .unwrap_or(false);
        update_schema_tab_visibility(&self.notebook(), &schema_editor, supports_schemas);
    }

    /// Connects the type selector to editor swapping and schema visibility updates.
    fn install_driver_change_handlers(&self) {
        let this = self.clone();
        self.driver_selector().connect_changed(move |selector| {
            let selected_label = selected_type_label(selector);
            if is_sqlite_driver_type(&selected_label) {
                let sqlite_editor = this
                    .imp()
                    .sqlite_editor
                    .borrow()
                    .as_ref()
                    .cloned()
                    .expect("The SQLite editor should be initialized.");
                this.swap_active_editor(ConnectionEditorVariant::Sqlite(sqlite_editor));
                this.update_schema_tab_visibility_from_active_editor();
                return;
            }

            let odbc_editor = this
                .imp()
                .odbc_editor
                .borrow()
                .as_ref()
                .cloned()
                .expect("The ODBC editor should be initialized.");
            if is_sqlite_driver_type(&selected_odbc_driver_name(odbc_editor.driver_selector())) {
                set_initial_odbc_driver(&odbc_editor);
            }
            this.swap_active_editor(ConnectionEditorVariant::Odbc(odbc_editor.clone()));
            this.update_schema_tab_visibility_from_active_editor();
        });
    }
}

impl AkhCreateConnectionDialog {
    /// Creates a new modal add dialog shell backed by the Blueprint template.
    pub(crate) fn new(parent: &gtk::Window, initial_driver: Option<&str>) -> Self {
        let window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title(DEFAULT_WINDOW_TITLE)
            .default_width(DEFAULT_WINDOW_WIDTH)
            .default_height(DEFAULT_WINDOW_HEIGHT)
            .modal(true)
            .transient_for(parent)
            .build();
        let content = AkhCreateConnectionDialogContent::new(&window, initial_driver);
        window.set_child(Some(&content));
        install_escape_to_close(&window);
        Self { window, content }
    }

    /// Presents the dialog window.
    pub(crate) fn present(&self) {
        self.window.present();
    }

    /// Returns the dialog window for wiring or inspection.
    pub(crate) fn window(&self) -> &gtk::Window {
        &self.window
    }

    /// Returns the dialog content widget for wiring or inspection.
    pub(crate) fn content(&self) -> &AkhCreateConnectionDialogContent {
        &self.content
    }
}

/// Installs Escape-key handling that closes the modal add dialog.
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

/// Builds the active editor profile used by the schema draft.
fn build_schema_draft_profile(
    profile_id: u64,
    sqlite_editor: &AkhSqliteConnectionEditor,
    odbc_editor: &AkhOdbcConnectionEditor,
    active_type: ConnectionType,
) -> ConnectionProfile {
    match active_type {
        ConnectionType::Sqlite => {
            let mut fields = Vec::new();
            let database_file = sqlite_editor.file_path().unwrap_or_default();
            fields.push(ConnectionFieldValue {
                key: String::from("database_file"),
                label: String::from("Database File"),
                value: database_file,
                required: true,
                mask_in_ui: false,
                exclude_from_export: false,
            });

            ConnectionProfile {
                id: profile_id,
                name: sqlite_editor.name_entry().text().trim().to_string(),
                description: optional_text(sqlite_editor.description_entry().text().trim()),
                connection_type: ConnectionType::Sqlite,
                driver_name: String::from("SQLite"),
                fields,
                supports_schemas: false,
                schemas: Vec::new(),
                schemas_fetched: false,
            }
        }
        ConnectionType::Odbc => build_odbc_editor_profile_from_controls(
            profile_id,
            odbc_editor.driver_selector(),
            odbc_editor.name_entry(),
            odbc_editor.description_entry(),
            odbc_editor.supports_schemas_check(),
            &odbc_editor.field_widgets(),
            None,
        ),
    }
}

/// Updates a temporary draft profile while preserving schema edits.
fn update_schema_draft_profile(
    profile_id: u64,
    schema_draft_profiles: &Rc<RefCell<Vec<ConnectionProfile>>>,
    mut updated_profile: ConnectionProfile,
) {
    if let Some(profile) = schema_draft_profiles
        .borrow_mut()
        .iter_mut()
        .find(|profile| profile.id == profile_id)
    {
        updated_profile.schemas = profile.schemas.clone();
        updated_profile.schemas_fetched = profile.schemas_fetched;
        *profile = updated_profile;
    }
}

/// Removes any auto-discovered schemas after the driver changes.
/// Shows or removes the schema tab based on the editor checkbox state.
fn update_schema_tab_visibility(
    notebook: &gtk::Notebook,
    schema_page: &AkhConnectionSchemaEditor,
    supports_schemas: bool,
) {
    let widget: &gtk::Widget = schema_page.upcast_ref();
    let page_num = notebook.page_num(widget);
    if supports_schemas {
        if page_num.is_none() {
            notebook.append_page(widget, Some(&gtk::Label::new(Some("Schema"))));
        }
    } else if let Some(page_num) = page_num {
        notebook.remove_page(Some(page_num));
    }
}

/// Determines whether the outer selector currently points at SQLite.
fn is_sqlite_driver_type(driver_type: &str) -> bool {
    driver_type.eq_ignore_ascii_case("sqlite")
}

/// Normalizes the selector text used for the outer editor choice.
fn normalize_driver_type_label(driver_type: &str) -> String {
    driver_type.trim().to_string()
}

/// Configures the outer editor-type selector.
fn configure_connection_type_selector(selector: &gtk::ComboBox) {
    let model = gtk::ListStore::new(&[String::static_type()]);
    selector.set_model(Some(&model));
    let renderer = gtk::CellRendererText::new();
    selector.pack_start(&renderer, true);
    selector.add_attribute(&renderer, "text", CONNECTION_TYPE_LABEL_COLUMN as i32);
}

/// Populates the outer editor-type selector with SQLite and ODBC choices.
fn populate_connection_type_selector(selector: &gtk::ComboBox) {
    let model = selector
        .model()
        .and_then(|model| model.downcast::<gtk::ListStore>().ok())
        .expect("The connection type selector should always be backed by a gtk::ListStore.");
    model.clear();

    for label in ["SQLite", "ODBC"] {
        let iter = model.append();
        model.set(&iter, &[(CONNECTION_TYPE_LABEL_COLUMN, &label)]);
    }
}

/// Returns the currently selected editor type label.
fn selected_type_label(selector: &gtk::ComboBox) -> String {
    selector
        .active_iter()
        .and_then(|iter| {
            let model = selector.model()?;
            Some(model.get::<String>(&iter, CONNECTION_TYPE_LABEL_COLUMN as i32))
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| String::from("SQLite"))
}

/// Selects the initial active editor within the outer selector.
fn set_initial_connection_type(selector: &gtk::ComboBox, initial_driver: Option<&str>) {
    if let Some(driver) = initial_driver {
        if !is_sqlite_driver_type(driver) {
            selector.set_active(Some(1));
            return;
        }
    }
    selector.set_active(Some(0));
}

/// Selects the first non-SQLite ODBC driver in the editor when one is available.
fn set_initial_odbc_driver(editor: &AkhOdbcConnectionEditor) {
    let selector = editor.driver_selector();
    let model = selector
        .model()
        .and_then(|model| model.downcast::<gtk::ListStore>().ok())
        .expect("The ODBC editor should be backed by a gtk::ListStore.");

    if let Some(iter) = model.iter_first() {
        loop {
            let driver_name: String = model.get(&iter, 0);
            if !driver_name.trim().is_empty() && !is_sqlite_driver_type(&driver_name) {
                selector.set_active_iter(Some(&iter));
                return;
            }

            if !model.iter_next(&iter) {
                break;
            }
        }
    }
}

/// Installs per-ODBC-editor callbacks that keep the schema tab in sync.
fn install_odbc_editor_handlers(
    dialog: AkhCreateConnectionDialogContent,
    odbc_editor: AkhOdbcConnectionEditor,
) {
    let schema_editor = dialog.schema_editor();
    let Some(schema_editor) = schema_editor else {
        return;
    };

    let notebook = dialog.notebook();
    {
        let dialog = dialog.clone();
        let odbc_editor = odbc_editor.clone();
        let schema_editor = schema_editor.clone();
        let notebook = notebook.clone();
        odbc_editor.driver_selector().connect_changed(move |_| {
            schema_editor.rebuild();
            dialog.update_schema_tab_visibility_from_active_editor();
            if notebook.page_num(&schema_editor).is_some() {
                schema_editor.refresh_if_needed();
            }
        });
    }

    {
        let dialog = dialog.clone();
        odbc_editor
            .supports_schemas_check()
            .connect_toggled(move |_| {
                dialog.update_schema_tab_visibility_from_active_editor();
            });
    }
}

/// Clears all children from a GTK box before rebuilding its contents.
fn clear_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Converts an optional text field into an owned optional string.
fn optional_text(value: &str) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_parent_window() -> gtk::Window {
        let application = relm4::main_application();
        gtk::Window::builder()
            .application(&application)
            .title("Parent Window")
            .build()
    }

    /// Verifies the add dialog shell renders editor swapping and schema tab visibility.
    #[gtk::test]
    fn constructs_create_dialog_with_driver_switching_and_schema_tab_visibility() {
        let parent = sample_parent_window();
        let dialog = AkhCreateConnectionDialog::new(&parent, None);

        assert!(
            dialog.window().titlebar().is_none(),
            "The add dialog should use normal window chrome instead of a custom titlebar."
        );

        let notebook = dialog.content().notebook();
        assert_eq!(
            notebook.n_pages(),
            1,
            "The add dialog should start with only the Connection tab visible for SQLite."
        );

        assert!(
            dialog.content().sqlite_editor().is_some(),
            "SQLite should be the initial editor variant."
        );
        assert!(
            dialog.content().odbc_editor().is_none(),
            "The ODBC editor should not be active until the driver selector changes."
        );

        let driver_selector = dialog.content().driver_selector().clone();
        set_connection_type_selector_to_odbc(&driver_selector);
        dialog
            .content()
            .update_schema_tab_visibility_from_active_editor();

        assert!(
            dialog.content().odbc_editor().is_some(),
            "The dialog should swap to the ODBC editor when the type selector changes."
        );
        assert!(
            dialog.content().sqlite_editor().is_none(),
            "The SQLite editor should no longer be the active editor after switching types."
        );

        let odbc_editor = dialog
            .content()
            .odbc_editor()
            .expect("The ODBC editor should be active after switching types.");
        set_odbc_driver_selector_to_name(odbc_editor.driver_selector(), "SnowflakeDSIIDriver");
        dialog
            .content()
            .update_schema_tab_visibility_from_active_editor();

        let notebook = dialog.content().notebook();
        assert_eq!(
            notebook.n_pages(),
            2,
            "The Schema tab should become available once the ODBC editor is active."
        );

        let connection_page = notebook
            .nth_page(Some(0))
            .expect("The first notebook page should exist.");
        let schema_page = notebook
            .nth_page(Some(1))
            .expect("The second notebook page should exist.");
        assert_eq!(
            notebook
                .tab_label_text(&connection_page)
                .expect("The first notebook tab should have a label."),
            "Connection",
            "The first notebook tab should be labeled Connection."
        );
        assert_eq!(
            notebook
                .tab_label_text(&schema_page)
                .expect("The second notebook tab should have a label."),
            "Schema",
            "The second notebook tab should be labeled Schema."
        );
    }

    /// Switches the outer selector to the ODBC editor variant for testing.
    fn set_connection_type_selector_to_odbc(selector: &gtk::ComboBox) {
        selector.set_active(Some(1));
    }
}
