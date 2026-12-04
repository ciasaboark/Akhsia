//! Blueprint-backed edit-connection dialog window.
//!
//! This module provides the reusable edit-dialog shell used by the manage-
//! connections flow. The dialog wraps the existing connection editor widgets
//! and schema editor in a tabbed window with standard GTK window chrome.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, gdk, glib, prelude::*, subclass::prelude::*};

use crate::state::{ConnectionProfile, ConnectionType};
use crate::ui::blueprint::manage_connections::odbc_connection_editor::AkhOdbcConnectionEditor;
use crate::ui::blueprint::manage_connections::schema_editor::AkhConnectionSchemaEditor;
use crate::ui::blueprint::manage_connections::sqlite_connection_editor::AkhSqliteConnectionEditor;
use crate::ui::manage_connections::schemas::SchemaUiContext;

const DEFAULT_WINDOW_TITLE: &str = "Edit Connection";
const DEFAULT_WINDOW_WIDTH: i32 = 720;
const DEFAULT_WINDOW_HEIGHT: i32 = 640;

#[derive(Clone)]
enum ConnectionEditorVariant {
    Sqlite(AkhSqliteConnectionEditor),
    Odbc(AkhOdbcConnectionEditor),
}

mod imp {
    use super::*;

    /// Private Blueprint-backed widget that renders the reusable edit-dialog content.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/manage_connections/edit_connection_dialog/edit_connection_dialog.blp"
    )]
    pub struct AkhEditConnectionDialogContent {
        #[template_child]
        pub notebook_host: TemplateChild<gtk::Box>,
        #[template_child]
        pub status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub cancel_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub save_button: TemplateChild<gtk::Button>,
        /// Header action for testing the unsaved form values.
        pub test_button: gtk::Button,
        /// Notebook shown in the dialog.
        pub notebook: RefCell<Option<gtk::Notebook>>,
        /// Currently active editor widget.
        pub(super) connection_editor: RefCell<Option<ConnectionEditorVariant>>,
        /// Schema editor shown in the tabbed shell.
        pub schema_editor: RefCell<Option<AkhConnectionSchemaEditor>>,
        /// Draft profile used by the schema editor.
        pub(super) schema_draft_profiles: RefCell<Option<Rc<RefCell<Vec<ConnectionProfile>>>>>,
        /// Profile id represented by the schema draft.
        pub schema_draft_profile_id: Cell<Option<u64>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhEditConnectionDialogContent {
        const NAME: &'static str = "AkhEditConnectionDialogContent";
        type Type = super::AkhEditConnectionDialogContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhEditConnectionDialogContent {
        fn dispose(&self) {
            let obj = self.obj();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhEditConnectionDialogContent {}
    impl BoxImpl for AkhEditConnectionDialogContent {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed edit dialog content widget.
    pub struct AkhEditConnectionDialogContent(ObjectSubclass<imp::AkhEditConnectionDialogContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// Wrapper around the modal edit dialog window.
pub(crate) struct AkhEditConnectionDialog {
    window: gtk::Window,
    content: AkhEditConnectionDialogContent,
}

impl AkhEditConnectionDialogContent {
    /// Creates a new edit-dialog content widget backed by the Blueprint template.
    pub(crate) fn new(parent: &gtk::Window, existing_profile: &ConnectionProfile) -> Self {
        let obj: AkhEditConnectionDialogContent = glib::Object::new();
        let imp = obj.imp();
        imp.test_button.set_label("Test Connection");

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

        let connection_editor = match existing_profile.connection_type {
            ConnectionType::Sqlite => {
                let editor = AkhSqliteConnectionEditor::new(parent, Some(existing_profile));
                connection_page.append(&editor);
                ConnectionEditorVariant::Sqlite(editor)
            }
            ConnectionType::Odbc => {
                let editor = AkhOdbcConnectionEditor::new(Some(existing_profile));
                connection_page.append(&editor);
                ConnectionEditorVariant::Odbc(editor)
            }
        };

        notebook.append_page(&connection_page, Some(&gtk::Label::new(Some("Connection"))));

        let supports_schemas = existing_profile.supports_schemas;
        let (schema_editor, schema_draft_profiles, schema_draft_profile_id) = if supports_schemas {
            let schema_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
            schema_page.set_hexpand(true);
            schema_page.set_vexpand(true);
            schema_page.set_margin_top(8);
            schema_page.set_margin_bottom(8);
            schema_page.set_margin_start(8);
            schema_page.set_margin_end(8);

            let schema_draft_profiles = Rc::new(RefCell::new(vec![existing_profile.clone()]));
            let schema_draft_profile_id = existing_profile.id;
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
            let schema_editor =
                AkhConnectionSchemaEditor::new(schema_draft_profile_id, schema_context);
            if let ConnectionEditorVariant::Odbc(editor) = &connection_editor {
                // Discover with what is typed in the dialog, not only what was saved.
                let editor = editor.clone();
                let drafts = schema_draft_profiles.clone();
                schema_editor.set_before_refresh(move || {
                    editor.sync_draft_connection(&drafts, schema_draft_profile_id);
                });
            }
            schema_page.append(&schema_editor);
            notebook.append_page(&schema_page, Some(&gtk::Label::new(Some("Schema"))));
            (
                Some(schema_editor),
                Some(schema_draft_profiles),
                Some(schema_draft_profile_id),
            )
        } else {
            (None, None, None)
        };
        if let ConnectionEditorVariant::Odbc(editor) = &connection_editor {
            let page = editor.advanced_properties_page();
            notebook.append_page(&page, Some(&gtk::Label::new(Some("Advanced Properties"))));
        }
        imp.notebook_host.append(&notebook);

        imp.notebook.replace(Some(notebook));
        imp.connection_editor.replace(Some(connection_editor));
        imp.schema_editor.replace(schema_editor);
        imp.schema_draft_profiles.replace(schema_draft_profiles);
        imp.schema_draft_profile_id.set(schema_draft_profile_id);

        obj
    }

    #[cfg(test)]
    /// Returns the notebook for testing.
    pub(crate) fn notebook(&self) -> gtk::Notebook {
        self.imp()
            .notebook
            .borrow()
            .as_ref()
            .expect("The edit dialog notebook should be initialized.")
            .clone()
    }

    /// Returns the save button for testing and wiring.
    pub(crate) fn save_button(&self) -> &gtk::Button {
        &self.imp().save_button
    }

    /// Returns the header test action so the caller can validate current form values.
    pub(crate) fn test_button(&self) -> &gtk::Button { &self.imp().test_button }

    /// Returns the cancel button for testing and wiring.
    pub(crate) fn cancel_button(&self) -> &gtk::Button {
        &self.imp().cancel_button
    }

    /// Returns the status label for validation feedback.
    pub(crate) fn status_label(&self) -> &gtk::Label {
        &self.imp().status_label
    }

    /// Returns the SQLite editor when the dialog is editing a SQLite profile.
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

    /// Returns the ODBC editor when the dialog is editing an ODBC profile.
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

    #[cfg(test)]
    /// Returns the schema editor widget.
    pub(crate) fn schema_editor(&self) -> Option<AkhConnectionSchemaEditor> {
        self.imp().schema_editor.borrow().as_ref().cloned()
    }

    /// Returns the current schema draft profile used by the schema editor.
    pub(crate) fn schema_draft_profile(&self) -> Option<ConnectionProfile> {
        let imp = self.imp();
        let profile_id = imp.schema_draft_profile_id.get()?;
        let schema_draft_profiles = imp.schema_draft_profiles.borrow();
        let schema_draft_profiles = schema_draft_profiles.as_ref()?;
        schema_draft_profiles
            .borrow()
            .iter()
            .find(|profile| profile.id == profile_id)
            .cloned()
    }

    /// Connects the cancel button to the supplied callback.
    pub(crate) fn connect_cancel_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.cancel_button().connect_clicked(move |_| callback());
    }

    /// Connects the save button to the supplied callback.
    pub(crate) fn connect_save_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.save_button().connect_clicked(move |_| callback());
    }
}

impl AkhEditConnectionDialog {
    /// Creates a new modal edit dialog shell backed by the Blueprint template.
    pub(crate) fn new(parent: &gtk::Window, existing_profile: &ConnectionProfile) -> Self {
        let window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title(DEFAULT_WINDOW_TITLE)
            .default_width(DEFAULT_WINDOW_WIDTH)
            .default_height(DEFAULT_WINDOW_HEIGHT)
            .modal(true)
            .transient_for(parent)
            .build();
        let content = AkhEditConnectionDialogContent::new(&window, existing_profile);
        window.set_child(Some(&content));
        crate::ui::dialog_header::move_buttons_to_header(&window, content.cancel_button(), content.save_button());
        // pack_end places subsequent actions inward, immediately left of Save.
        window.titlebar().unwrap().downcast::<gtk::HeaderBar>().unwrap().pack_end(content.test_button());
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
    pub(crate) fn content(&self) -> &AkhEditConnectionDialogContent {
        &self.content
    }
}

/// Installs Escape-key handling that closes the modal edit dialog.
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

#[cfg(test)]
mod tests {
    /// The test action belongs immediately left of Save in the edit-window header.
    #[gtk::test]
    fn test_connection_button_is_left_of_save() {
        let parent = gtk::Window::new();
        let dialog = AkhEditConnectionDialog::new(&parent, &sample_sqlite_profile());
        dialog.window().present();
        let context = glib::MainContext::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(300);
        while std::time::Instant::now() < deadline {
            while context.iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // Check actual allocated positions, since pack_end insertion order and
        // widget-tree order do not by themselves prove the visual placement.
        let test = dialog.content().test_button();
        let save = dialog.content().save_button();
        assert_eq!(test.label().as_deref(), Some("Test Connection"));
        assert!(test.ancestor(gtk::HeaderBar::static_type()).is_some());
        assert!(test.compute_bounds(dialog.window()).unwrap().x() < save.compute_bounds(dialog.window()).unwrap().x());
        dialog.window().close();
    }
    use super::*;
    use crate::state::{ConnectionFieldValue, ConnectionSchema, ConnectionSchemaSource};
    use crate::state::{ConnectionProfile, ConnectionType};

    fn sample_sqlite_profile() -> ConnectionProfile {
        ConnectionProfile {
            id: 91,
            name: String::from("Sample SQLite"),
            description: Some(String::from("Profile used to verify the edit dialog")),
            connection_type: ConnectionType::Sqlite,
            driver_name: String::from("SQLite"),
            fields: vec![ConnectionFieldValue {
                key: String::from("database_file"),
                label: String::from("Database File"),
                value: String::from("/tmp/sample.sqlite"),
                required: true,
                mask_in_ui: false,
                exclude_from_export: false,
            }],
            allow_writes: false,
            supports_schemas: false,
            schemas: vec![ConnectionSchema {
                name: String::from("public"),
                enabled: true,
                source: ConnectionSchemaSource::User,
                alias: None,
            }],
            schemas_fetched: false,
        }
    }

    fn sample_odbc_profile() -> ConnectionProfile {
        ConnectionProfile {
            id: 92,
            name: String::from("Sample ODBC"),
            description: Some(String::from("Profile used to verify the schema tab")),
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
            allow_writes: false,
            supports_schemas: true,
            schemas: vec![ConnectionSchema {
                name: String::from("public"),
                enabled: true,
                source: ConnectionSchemaSource::User,
                alias: None,
            }],
            schemas_fetched: true,
        }
    }

    /// Verifies the edit dialog shell hides the schema tab for SQLite profiles with normal window chrome.
    #[gtk::test]
    fn constructs_edit_dialog_with_connection_tab_only_for_sqlite_profiles() {
        let application = relm4::main_application();
        let parent = gtk::Window::builder()
            .application(&application)
            .title("Parent Window")
            .build();
        let profile = sample_sqlite_profile();
        let dialog = AkhEditConnectionDialog::new(&parent, &profile);

        assert!(
            dialog.window().titlebar().is_some(),
            "The edit dialog has a header with Cancel and the action."
        );
        assert!(
            dialog.content().cancel_button().ancestor(gtk::HeaderBar::static_type()).is_some()
                && dialog.content().save_button().ancestor(gtk::HeaderBar::static_type()).is_some(),
            "Cancel and Save are in the header, not along the bottom."
        );

        let notebook = dialog.content().notebook();
        assert_eq!(
            notebook.n_pages(),
            1,
            "The edit dialog should expose only the Connection tab for SQLite profiles."
        );

        let connection_page = notebook
            .nth_page(Some(0))
            .expect("The first notebook page should exist.");
        assert_eq!(
            notebook
                .tab_label_text(&connection_page)
                .expect("The first notebook tab should have a label."),
            "Connection",
            "The first notebook tab should be labeled Connection."
        );

        let sqlite_editor = dialog
            .content()
            .sqlite_editor()
            .expect("SQLite profiles should render the SQLite editor widget.");
        assert_eq!(
            sqlite_editor.name_entry().text().to_string(),
            profile.name,
            "The SQLite editor should be prefilled from the existing profile."
        );
        assert!(
            dialog.content().schema_editor().is_none(),
            "SQLite profiles should not create a visible schema editor widget."
        );
    }

    /// Verifies the edit dialog still shows the schema tab for profiles that support schemas.
    #[gtk::test]
    fn constructs_edit_dialog_with_schema_tab_for_schema_capable_profiles() {
        let application = relm4::main_application();
        let parent = gtk::Window::builder()
            .application(&application)
            .title("Parent Window")
            .build();
        let profile = sample_odbc_profile();
        let dialog = AkhEditConnectionDialog::new(&parent, &profile);

        let notebook = dialog.content().notebook();
        assert_eq!(
            notebook.n_pages(),
            3,
            "Schema-capable ODBC profiles should expose Connection, Schema and Advanced Properties."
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

        let odbc_editor = dialog
            .content()
            .odbc_editor()
            .expect("ODBC profiles should render the ODBC editor widget.");
        let advanced = odbc_editor.advanced_properties_page();
        assert_eq!(notebook.page_num(&advanced), Some(2));
        assert_eq!(notebook.tab_label_text(&advanced).as_deref(), Some("Advanced Properties"));
        assert!(!advanced.is_ancestor(&connection_page), "Advanced controls must not appear in Connection.");
        let schema_editor = dialog.content().schema_editor().expect(
            "The edit dialog should render the schema editor widget when schemas are supported.",
        );
        assert_eq!(
            odbc_editor.name_entry().text().as_str(),
            profile.name.as_str(),
            "The ODBC editor should be prefilled from the existing profile."
        );
        assert_eq!(
            schema_editor.title_label(),
            "Schemas",
            "The schema editor should be embedded in the Schema tab."
        );
    }
}
