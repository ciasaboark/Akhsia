use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::gdk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::app_settings::save_connection_profiles;
use crate::connection_storage::{
    default_connection_export_filename, export_connection, import_connection,
    normalize_connection_export_path,
};
use crate::ui::file_folders::{self, FileKind};
use crate::state::{ConnectionFieldValue, ConnectionProfile};
use crate::ui::confirmation_dialog::{ConfirmationDialog, build_confirmation};
use adw::prelude::*;
use crate::ui::blueprint::error_dialog::AkhErrorDialog;
use crate::ui::blueprint::manage_connections::create_connection_dialog::{AkhCreateConnectionDialog, AkhCreateConnectionDialogContent};
use crate::ui::blueprint::manage_connections::edit_connection_dialog::{
    AkhEditConnectionDialog, AkhEditConnectionDialogContent,
};
use crate::ui::blueprint::manage_connections::manage_connection_dialog::{
    AkhManageConnectionDialog, AkhManageConnectionDialogContent,
};
pub(super) mod schemas;
pub mod sqlite;

/// Human-readable driver label used for the built-in SQLite connection type.
const _: &str = "SQLite";
/// Model column index containing the displayed driver name.
const _: u32 = 0;
/// Model column index containing the separator marker flag.
const _: u32 = 1;

/// Describes whether the connection editor is creating a new profile or editing an existing one.
#[derive(Clone)]
enum ConnectionEditorMode {
    /// Creates a brand-new profile with a newly allocated id.
    Add,
    /// Updates an existing connection in place.
    Edit(ConnectionProfile),
}

/// Finds the open manager in the application's live window registry. Closed
/// windows leave that registry, so reopening never reuses a destroyed widget.
fn existing_manage_connections_window() -> Option<gtk::Window> {
    relm4::main_application().windows().into_iter().find(|window| {
        window.child().is_some_and(|child| child.is::<AkhManageConnectionDialogContent>())
    })
}

/// Whether a window that edits connections is open. It works on its own copy of them, which it saves over any other.
pub(crate) fn connection_windows_open() -> bool {
    relm4::main_application().windows().into_iter().filter_map(|window| window.child()).any(|child| {
        child.is::<AkhManageConnectionDialogContent>() || child.is::<AkhEditConnectionDialogContent>() || child.is::<AkhCreateConnectionDialogContent>()
    })
}

/// Presents the existing connection manager or creates its single working window.
pub(crate) fn show_manage_connections_window(
    connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    next_connection_id: Rc<Cell<u64>>,
    on_changed: impl Fn(Vec<ConnectionProfile>) + 'static,
) {
    if let Some(window) = existing_manage_connections_window() {
        // Keep its selection and signal handlers rather than rebuilding the UI
        // or registering another set of edit/import/delete callbacks.
        window.present();
        return;
    }
    let on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)> = Rc::new(on_changed);
    install_manage_connections_css();
    let selected_connection_id = Rc::new(RefCell::new(
        connection_profiles
            .borrow()
            .first()
            .map(|profile| profile.id),
    ));

    let initial_profiles = connection_profiles.borrow().clone();
    let dialog = AkhManageConnectionDialog::new(
        &initial_profiles,
        next_connection_id.get(),
        *selected_connection_id.borrow(),
    );
    let dialog_window = dialog.window().clone().upcast::<gtk::Window>();
    let dialog_content = dialog.content().clone();
    let refresh_dialog = {
        let dialog_content = dialog_content.clone();
        let connection_profiles = connection_profiles.clone();
        let selected_connection_id = selected_connection_id.clone();
        Rc::new(move || {
            let resolved_selected_connection_id = {
                let profiles = connection_profiles.borrow();
                selected_connection_id
                    .borrow()
                    .and_then(|selected_id| {
                        profiles
                            .iter()
                            .any(|profile| profile.id == selected_id)
                            .then_some(selected_id)
                    })
                    .or_else(|| profiles.first().map(|profile| profile.id))
            };

            *selected_connection_id.borrow_mut() = resolved_selected_connection_id;
            {
                let profiles = connection_profiles.borrow();
                dialog_content.set_connection_profiles(profiles.as_slice());
            }
            dialog_content.set_selected_connection_id(resolved_selected_connection_id);
        })
    };

    dialog.connect_connection_selected({
        let selected_connection_id = selected_connection_id.clone();
        move |connection_id| {
            *selected_connection_id.borrow_mut() = Some(connection_id);
        }
    });

    dialog.connect_add_clicked({
        let dialog_window = dialog_window.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let refresh_dialog = refresh_dialog.clone();
        move || {
            show_connection_editor_dialog(
                &dialog_window,
                ConnectionEditorMode::Add,
                connection_profiles.clone(),
                next_connection_id.clone(),
                on_changed.clone(),
                selected_connection_id.clone(),
                refresh_dialog.clone(),
            );
        }
    });

    dialog.connect_import_clicked({
        let dialog_window = dialog_window.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let refresh_dialog = refresh_dialog.clone();
        move || {
            show_import_connection_dialog(
                &dialog_window,
                connection_profiles.clone(),
                next_connection_id.clone(),
                on_changed.clone(),
                selected_connection_id.clone(),
                refresh_dialog.clone(),
            );
        }
    });

    dialog.connect_edit_requested({
        let dialog_window = dialog_window.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let refresh_dialog = refresh_dialog.clone();
        move |profile| {
            show_connection_editor_dialog(
                &dialog_window,
                ConnectionEditorMode::Edit(profile),
                connection_profiles.clone(),
                next_connection_id.clone(),
                on_changed.clone(),
                selected_connection_id.clone(),
                refresh_dialog.clone(),
            );
        }
    });

    dialog.connect_clone_clicked({
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let refresh_dialog = refresh_dialog.clone();
        move |profile| {
            let new_id = next_connection_id.get();
            next_connection_id.set(new_id + 1);

            let mut cloned_connection = profile.clone();
            cloned_connection.id = new_id;
            cloned_connection.name = format!("{} Copy", profile.name);

            connection_profiles.borrow_mut().push(cloned_connection);
            persist_connection_profiles(&connection_profiles);
            on_changed(connection_profiles.borrow().clone());
            *selected_connection_id.borrow_mut() = Some(new_id);
            refresh_dialog();
        }
    });

    dialog.connect_delete_clicked({
        let dialog_window = dialog_window.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let refresh_dialog = refresh_dialog.clone();
        move |profile| {
            let profile_id = profile.id;
            let connection_name = profile.name.clone();
            show_delete_confirmation_dialog(&dialog_window, &connection_name, {
                let connection_profiles = connection_profiles.clone();
                let _next_connection_id = next_connection_id.clone();
                let on_changed = on_changed.clone();
                let selected_connection_id = selected_connection_id.clone();
                let refresh_dialog = refresh_dialog.clone();
                move || {
                    connection_profiles
                        .borrow_mut()
                        .retain(|candidate| candidate.id != profile_id);
                    persist_connection_profiles(&connection_profiles);
                    on_changed(connection_profiles.borrow().clone());
                    *selected_connection_id.borrow_mut() = connection_profiles
                        .borrow()
                        .first()
                        .map(|candidate| candidate.id);
                    refresh_dialog();
                }
            });
        }
    });

    dialog.connect_export_clicked({
        let dialog_window = dialog_window.clone();
        move |profile| {
            show_export_connection_dialog(&dialog_window, &profile);
        }
    });

    dialog.present();
}

/// Opens the connection editor directly for one saved connection profile.
pub(crate) fn show_edit_connection_window(
    parent: &gtk::ApplicationWindow,
    connection_id: u64,
    connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    next_connection_id: Rc<Cell<u64>>,
    on_changed: impl Fn(Vec<ConnectionProfile>) + 'static,
) {
    let Some(profile) = connection_profiles
        .borrow()
        .iter()
        .find(|candidate| candidate.id == connection_id)
        .cloned()
    else {
        return;
    };

    let selected_connection_id = Rc::new(RefCell::new(Some(connection_id)));
    /*
     * The editor normally refreshes the visible manage-connections shell after
     * saving. The footer shortcut should only show the editor, so a no-op
     * refresh callback lets us reuse the same validation/save path without
     * opening the full manage-connections window.
     */
    let refresh_ui: Rc<dyn Fn()> = Rc::new(|| {});
    show_connection_editor_dialog(
        parent.upcast_ref::<gtk::Window>(),
        ConnectionEditorMode::Edit(profile),
        connection_profiles,
        next_connection_id,
        Rc::new(on_changed),
        selected_connection_id,
        refresh_ui,
    );
}

/// Installs CSS used by the manage-connections list rows.
pub(super) fn install_manage_connections_css() {
    let Some(display) = gdk::Display::default() else {
        return;
    };

    let provider = gtk::CssProvider::new();
    provider.load_from_data(
        "
        button.connection-list-row {
            border-radius: 0;
            border-width: 0 0 1px 0;
            border-style: solid;
            border-color: alpha(currentColor, 0.18);
            background: transparent;
            padding: 0;
        }

        button.connection-list-row:hover {
            background-color: alpha(currentColor, 0.04);
        }

        button.connection-list-row.selected-connection-row {
            background-color: alpha(@accent_color, 0.18);
        }

        button.connection-list-row.selected-connection-row:hover {
            background-color: alpha(@accent_color, 0.22);
        }

        box.connection-list-row-content {
            padding: 10px 12px;
        }
        ",
    );
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// Snapshots unsaved edit controls for a test without applying or persisting them.
fn current_connection_test_profile(
    content: &AkhEditConnectionDialogContent,
    original: &ConnectionProfile,
) -> Result<ConnectionProfile, String> {
    if let Some(editor) = content.sqlite_editor() {
        let path = editor.file_path().ok_or_else(|| String::from("Database File is required."))?;
        let mut profile = original.clone();
        profile.fields = vec![ConnectionFieldValue {
            key: String::from("database_file"), label: String::from("Database File"), value: path,
            required: true, mask_in_ui: false, exclude_from_export: false,
        }];
        profile.allow_writes = editor.allow_writes_check().is_active();
        return Ok(profile);
    }
    let editor = content.odbc_editor().ok_or_else(|| String::from("No editable connection was found."))?;
    editor.validate_additional_properties()?;
    for widget in editor.field_widgets().borrow().iter() {
        if widget.template().required && widget.value().trim().is_empty() {
            return Err(format!("{} is required.", widget.template().display_label()));
        }
    }
    Ok(editor.profile_from_controls(original.id, Some(original)))
}

/// Opens the connection editor dialog for either creating or editing a profile.
fn show_connection_editor_dialog(
    parent: &gtk::Window,
    mode: ConnectionEditorMode,
    connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    next_connection_id: Rc<Cell<u64>>,
    on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)>,
    selected_connection_id: Rc<RefCell<Option<u64>>>,
    refresh_ui: Rc<dyn Fn()>,
) {
    let is_editing = matches!(mode, ConnectionEditorMode::Edit(_));
    let editing_profile = match &mode {
        ConnectionEditorMode::Add => None,
        ConnectionEditorMode::Edit(profile) => Some(profile.clone()),
    };

    if is_editing {
        let Some(existing_profile) = editing_profile else {
            return;
        };

        let dialog = AkhEditConnectionDialog::new(parent, &existing_profile);
        let dialog_content = dialog.content().clone();
        let status_label = dialog_content.status_label().clone();
        let dialog_window = dialog.window().clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let refresh_ui = refresh_ui.clone();
        let profile_id = existing_profile.id;

        dialog_content.test_button().connect_clicked({
            let content = dialog_content.downgrade();
            let original = existing_profile.clone();
            let window = dialog_window.downgrade();
            move |button| {
                let Some(content) = content.upgrade() else { return; };
                content.status_label().set_visible(false);
                match current_connection_test_profile(&content, &original) {
                    Ok(profile) => {
                        if let Some(window) = window.upgrade() {
                            crate::ui::connection_test::start(&window, profile, button);
                        }
                    }
                    Err(error) => {
                        content.status_label().set_label(&error);
                        content.status_label().set_visible(true);
                    }
                }
            }
        });

        dialog_content.connect_cancel_clicked({
            let dialog_window = dialog_window.clone();
            move || {
                dialog_window.close();
            }
        });

        dialog_content.connect_save_clicked({
            let dialog_content = dialog_content.clone();
            let status_label = status_label.clone();
            let connection_profiles = connection_profiles.clone();
            let _next_connection_id = next_connection_id.clone();
            let on_changed = on_changed.clone();
            let selected_connection_id = selected_connection_id.clone();
            let refresh_ui = refresh_ui.clone();
            let dialog_window = dialog_window.clone();
            move || {
                status_label.set_label("");
                status_label.set_visible(false);

                let duplicate_name_exists = match dialog_content
                    .sqlite_editor()
                    .map(|editor| editor.name_entry().text().trim().to_string())
                    .or_else(|| {
                        dialog_content
                            .odbc_editor()
                            .map(|editor| editor.name_entry().text().trim().to_string())
                    }) {
                    Some(name) if !name.is_empty() => connection_profiles
                        .borrow()
                        .iter()
                        .any(|connection| connection.name == name && connection.id != profile_id),
                    Some(_) => false,
                    None => {
                        status_label.set_label("No editable connection widget was found.");
                        status_label.set_visible(true);
                        return;
                    }
                };

                if let Some(sqlite_editor) = dialog_content.sqlite_editor() {
                    let name = sqlite_editor.name_entry().text().trim().to_string();
                    if name.is_empty() {
                        status_label.set_label("Name is required.");
                        status_label.set_visible(true);
                        return;
                    }
                    if duplicate_name_exists {
                        status_label.set_label("Connection names must be unique.");
                        status_label.set_visible(true);
                        return;
                    }

                    let Some(database_file) = sqlite_editor.file_path() else {
                        status_label.set_label("Database File is required.");
                        status_label.set_visible(true);
                        return;
                    };

                    let fields = vec![ConnectionFieldValue {
                        key: String::from("database_file"),
                        label: String::from("Database File"),
                        value: database_file,
                        required: true,
                        mask_in_ui: false,
                        exclude_from_export: false,
                    }];

                    let updated_profile = ConnectionProfile {
                        id: profile_id,
                        name,
                        description: optional_text(sqlite_editor.description_entry().text().trim()),
                        connection_type: crate::state::ConnectionType::Sqlite,
                        driver_name: String::from("SQLite"),
                        fields,
                        allow_writes: sqlite_editor.allow_writes_check().is_active(),
                        supports_schemas: false,
                        // Native SQLite has no schema editor or schema draft to save.
                        schemas: Vec::new(),
                        schemas_fetched: false,
                    };

                    if let Some(connection) = connection_profiles
                        .borrow_mut()
                        .iter_mut()
                        .find(|candidate| candidate.id == profile_id)
                    {
                        *connection = updated_profile.clone();
                    }

                    persist_connection_profiles(&connection_profiles);
                    on_changed(connection_profiles.borrow().clone());
                    *selected_connection_id.borrow_mut() = Some(profile_id);
                    refresh_ui();
                    dialog_window.close();
                    return;
                }

                let Some(odbc_editor) = dialog_content.odbc_editor() else {
                    status_label.set_label("No editable connection widget was found.");
                    status_label.set_visible(true);
                    return;
                };

                let name = odbc_editor.name_entry().text().trim().to_string();
                if name.is_empty() {
                    status_label.set_label("Name is required.");
                    status_label.set_visible(true);
                    return;
                }
                if duplicate_name_exists {
                    status_label.set_label("Connection names must be unique.");
                    status_label.set_visible(true);
                    return;
                }

                if let Err(error) = odbc_editor.validate_additional_properties() {
                    status_label.set_label(&error);
                    status_label.set_visible(true);
                    return;
                }
                let field_widgets = odbc_editor.field_widgets();
                for widget in field_widgets.borrow().iter() {
                    let template = widget.template().clone();
                    let value = widget.value();
                    if template.required && value.trim().is_empty() {
                        status_label
                            .set_label(&format!("{} is required.", template.display_label()));
                        status_label.set_visible(true);
                        return;
                    }
                }

                let mut updated_profile = odbc_editor.profile_from_controls(profile_id, Some(&existing_profile));
                updated_profile.id = profile_id;
                // ODBC profiles without schema support also have no schema editor.
                // The profile builder already preserves their existing schema state.
                if let Some(schema_state) = dialog_content.schema_draft_profile() {
                    updated_profile.schemas = schema_state.schemas;
                    updated_profile.schemas_fetched = schema_state.schemas_fetched;
                }

                if let Some(connection) = connection_profiles
                    .borrow_mut()
                    .iter_mut()
                    .find(|candidate| candidate.id == profile_id)
                {
                    *connection = updated_profile.clone();
                }

                persist_connection_profiles(&connection_profiles);
                on_changed(connection_profiles.borrow().clone());
                *selected_connection_id.borrow_mut() = Some(profile_id);
                refresh_ui();
                dialog_window.close();
            }
        });

        dialog.present();
        return;
    }

    let dialog = AkhCreateConnectionDialog::new(parent, None);
    let dialog_content = dialog.content().clone();
    let status_label = dialog_content.status_label().clone();
    let dialog_window = dialog.window().clone();
    let connection_profiles = connection_profiles.clone();
    let next_connection_id = next_connection_id.clone();
    let on_changed = on_changed.clone();
    let selected_connection_id = selected_connection_id.clone();
    let refresh_ui = refresh_ui.clone();

    dialog_content.connect_cancel_clicked({
        let dialog_window = dialog_window.clone();
        move || {
            dialog_window.close();
        }
    });

    dialog_content.connect_create_clicked({
        let dialog_content = dialog_content.clone();
        let status_label = status_label.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let refresh_ui = refresh_ui.clone();
        let dialog_window = dialog_window.clone();
        move || {
            status_label.set_label("");
            status_label.set_visible(false);

            let duplicate_name_exists = match dialog_content
                .sqlite_editor()
                .map(|editor| editor.name_entry().text().trim().to_string())
                .or_else(|| {
                    dialog_content
                        .odbc_editor()
                        .map(|editor| editor.name_entry().text().trim().to_string())
                }) {
                Some(name) if !name.is_empty() => connection_profiles
                    .borrow()
                    .iter()
                    .any(|connection| connection.name == name),
                Some(_) => false,
                None => {
                    status_label.set_label("No editable connection widget was found.");
                    status_label.set_visible(true);
                    return;
                }
            };

            let selected_id = if let Some(sqlite_editor) = dialog_content.sqlite_editor() {
                let name = sqlite_editor.name_entry().text().trim().to_string();
                if name.is_empty() {
                    status_label.set_label("Name is required.");
                    status_label.set_visible(true);
                    return;
                }
                if duplicate_name_exists {
                    status_label.set_label("Connection names must be unique.");
                    status_label.set_visible(true);
                    return;
                }

                let Some(database_file) = sqlite_editor.file_path() else {
                    status_label.set_label("Database File is required.");
                    status_label.set_visible(true);
                    return;
                };

                let fields = vec![ConnectionFieldValue {
                    key: String::from("database_file"),
                    label: String::from("Database File"),
                    value: database_file,
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: false,
                }];

                let new_id = next_connection_id.get();
                next_connection_id.set(new_id + 1);
                connection_profiles.borrow_mut().push(ConnectionProfile {
                    id: new_id,
                    name,
                    description: optional_text(sqlite_editor.description_entry().text().trim()),
                    connection_type: crate::state::ConnectionType::Sqlite,
                    driver_name: String::from("SQLite"),
                    fields,
                    allow_writes: sqlite_editor.allow_writes_check().is_active(),
                    supports_schemas: false,
                    // Do not copy the ODBC tab's schema draft into a native SQLite profile.
                    schemas: Vec::new(),
                    schemas_fetched: false,
                });
                new_id
            } else if let Some(odbc_editor) = dialog_content.odbc_editor() {
                let name = odbc_editor.name_entry().text().trim().to_string();
                if name.is_empty() {
                    status_label.set_label("Name is required.");
                    status_label.set_visible(true);
                    return;
                }
                if duplicate_name_exists {
                    status_label.set_label("Connection names must be unique.");
                    status_label.set_visible(true);
                    return;
                }

                if let Err(error) = odbc_editor.validate_additional_properties() {
                    status_label.set_label(&error);
                    status_label.set_visible(true);
                    return;
                }
                let field_widgets = odbc_editor.field_widgets();
                for widget in field_widgets.borrow().iter() {
                    let template = widget.template().clone();
                    let value = widget.value();
                    if template.required && value.trim().is_empty() {
                        status_label
                            .set_label(&format!("{} is required.", template.display_label()));
                        status_label.set_visible(true);
                        return;
                    }
                }

                let mut new_profile = odbc_editor.profile_from_controls(next_connection_id.get(), None);
                if let Some(schema_state) = dialog_content.schema_draft_profile() {
                    new_profile.schemas = schema_state.schemas;
                    new_profile.schemas_fetched = schema_state.schemas_fetched;
                }

                let new_id = next_connection_id.get();
                next_connection_id.set(new_id + 1);
                new_profile.id = new_id;
                connection_profiles.borrow_mut().push(new_profile);
                new_id
            } else {
                status_label.set_label("No editable connection widget was found.");
                status_label.set_visible(true);
                return;
            };

            persist_connection_profiles(&connection_profiles);
            on_changed(connection_profiles.borrow().clone());
            *selected_connection_id.borrow_mut() = Some(selected_id);
            refresh_ui();
            dialog_window.close();
        }
    });

    dialog.present();
}

/// Installs Escape-key handling that closes a standalone window.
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

/// Removes all children from a GTK box before rebuilding its contents.
pub(crate) fn clear_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Rebuilds both panes of the connection-management window from the current state.
pub(crate) fn refresh_connections_ui(
    list_box: &gtk::Box,
    detail_panel: &gtk::Box,
    connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    next_connection_id: Rc<Cell<u64>>,
    on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)>,
    selected_connection_id: Rc<RefCell<Option<u64>>>,
    window: &gtk::Window,
) {
    clear_children(list_box);
    clear_children(detail_panel);

    {
        let profiles = connection_profiles.borrow();
        let selected_exists = selected_connection_id
            .borrow()
            .and_then(|id| profiles.iter().find(|profile| profile.id == id).map(|_| id))
            .is_some();
        if !selected_exists {
            *selected_connection_id.borrow_mut() = profiles.first().map(|profile| profile.id);
        }
    }

    for profile in connection_profiles.borrow().iter().cloned() {
        let card_button = gtk::Button::new();
        card_button.add_css_class("flat");
        card_button.add_css_class("connection-list-row");
        card_button.set_halign(gtk::Align::Fill);
        card_button.set_hexpand(true);

        let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
        card.add_css_class("connection-list-row-content");
        card.set_halign(gtk::Align::Fill);
        card.set_hexpand(true);

        let title = gtk::Label::new(Some(&profile.name));
        title.set_xalign(0.0);
        title.add_css_class("heading");
        let subtitle = gtk::Label::new(Some(
            profile.description.as_deref().unwrap_or("No description"),
        ));
        subtitle.set_xalign(0.0);
        subtitle.set_wrap(true);
        subtitle.add_css_class("dim-label");
        let driver = gtk::Label::new(Some(&profile.driver_name));
        driver.set_xalign(0.0);
        driver.add_css_class("caption");

        card.append(&title);
        card.append(&subtitle);
        card.append(&driver);
        card_button.set_child(Some(&card));

        if selected_connection_id.borrow().as_ref() == Some(&profile.id) {
            card_button.add_css_class("selected-connection-row");
        }

        {
            let list_box = list_box.clone();
            let detail_panel = detail_panel.clone();
            let connection_profiles = connection_profiles.clone();
            let next_connection_id = next_connection_id.clone();
            let on_changed_for_card = on_changed.clone();
            let selected_connection_id = selected_connection_id.clone();
            let window = window.clone();
            card_button.connect_clicked(move |_| {
                *selected_connection_id.borrow_mut() = Some(profile.id);
                refresh_connections_ui(
                    &list_box,
                    &detail_panel,
                    connection_profiles.clone(),
                    next_connection_id.clone(),
                    on_changed_for_card.clone(),
                    selected_connection_id.clone(),
                    &window,
                );
            });
        }

        list_box.append(&card_button);
    }

    build_connection_detail_panel(
        list_box,
        detail_panel,
        connection_profiles,
        next_connection_id,
        on_changed,
        selected_connection_id,
        window,
    );
}

/// Builds the detail pane for the selected connection, or an empty-state message.
fn build_connection_detail_panel(
    list_box: &gtk::Box,
    detail_panel: &gtk::Box,
    connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    next_connection_id: Rc<Cell<u64>>,
    on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)>,
    selected_connection_id: Rc<RefCell<Option<u64>>>,
    window: &gtk::Window,
) {
    let selected_id = *selected_connection_id.borrow();
    let selected_profile = selected_id.and_then(|id| {
        connection_profiles
            .borrow()
            .iter()
            .find(|profile| profile.id == id)
            .cloned()
    });

    let Some(profile) = selected_profile else {
        let placeholder = gtk::Label::new(Some("No connection selected."));
        placeholder.set_vexpand(true);
        placeholder.set_hexpand(true);
        placeholder.set_halign(gtk::Align::Center);
        placeholder.set_valign(gtk::Align::Center);
        detail_panel.append(&placeholder);
        return;
    };

    let title = gtk::Label::new(Some(&profile.name));
    title.add_css_class("title-2");
    title.set_xalign(0.0);
    detail_panel.append(&title);

    let form = gtk::Grid::new();
    form.set_row_spacing(8);
    form.set_column_spacing(12);
    form.set_hexpand(true);

    attach_detail_value_row(&form, 0, "Name", &profile.name, false);
    attach_detail_value_row(
        &form,
        1,
        "Description",
        profile.description.as_deref().unwrap_or("No description"),
        false,
    );
    attach_detail_value_row(&form, 2, "Driver", &profile.driver_name, false);
    let mut row = 3;
    let mut access_mode_shown = false;
    if profile.connection_type == crate::state::ConnectionType::Odbc {
        let value = attach_detail_value_row(&form, row, "Access Mode", profile.access_mode_label(), false);
        set_access_mode_label(&value, &profile);
        row += 1;
        access_mode_shown = true;
    }
    for field in &profile.fields {
        attach_detail_value_row(
            &form,
            row,
            &field.label,
            &field.value,
            is_secret_connection_field(field),
        );
        row += 1;
        if !access_mode_shown && field.key == "database_file" {
            let value = attach_detail_value_row(&form, row, "Access Mode", profile.access_mode_label(), false);
            set_access_mode_label(&value, &profile);
            row += 1;
            access_mode_shown = true;
        }
    }
    // Incomplete legacy definitions can lack a database-file field; still expose their mode.
    if !access_mode_shown {
        let value = attach_detail_value_row(&form, row, "Access Mode", profile.access_mode_label(), false);
        set_access_mode_label(&value, &profile);
    }

    detail_panel.append(&form);

    if let Some(sqlite_details) = sqlite::build_detail_section(&profile) {
        detail_panel.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        detail_panel.append(&sqlite_details);
    }

    detail_panel.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    detail_panel.append(&schemas::build_detail_section(&profile));

    let footer_spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    footer_spacer.set_vexpand(true);
    detail_panel.append(&footer_spacer);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::Fill);
    footer.set_hexpand(true);
    let export_button = build_icon_button("media-floppy-symbolic", "Export connection");
    let clone_button = build_icon_button("edit-copy-symbolic", "Clone connection");
    let footer_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    footer_spacer.set_hexpand(true);
    let test_button = gtk::Button::with_label("Test Connection");
    let edit_button = build_icon_button("document-edit-symbolic", "Edit connection");
    let delete_button = build_icon_button("user-trash-symbolic", "Delete connection");
    delete_button.add_css_class("destructive-action");
    footer.append(&export_button);
    footer.append(&clone_button);
    footer.append(&footer_spacer);
    footer.append(&test_button);
    footer.append(&edit_button);
    footer.append(&delete_button);
    detail_panel.append(&footer);

    {
        let window = window.downgrade();
        let profile = profile.clone();
        test_button.connect_clicked(move |button| {
            if let Some(window) = window.upgrade() {
                crate::ui::connection_test::start(&window, profile.clone(), button);
            }
        });
    }

    {
        let window = window.clone();
        let profile_for_export = profile.clone();
        export_button.connect_clicked(move |_| {
            show_export_connection_dialog(&window, &profile_for_export);
        });
    }

    {
        let list_box = list_box.clone();
        let detail_panel = detail_panel.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let window = window.clone();
        clone_button.connect_clicked(move |_| {
            if let Some(source_connection) = connection_profiles
                .borrow()
                .iter()
                .find(|candidate| Some(candidate.id) == *selected_connection_id.borrow())
                .cloned()
            {
                let new_id = next_connection_id.get();
                next_connection_id.set(new_id + 1);

                let mut cloned_connection = source_connection.clone();
                cloned_connection.id = new_id;
                cloned_connection.name = format!("{} Copy", source_connection.name);

                connection_profiles.borrow_mut().push(cloned_connection);
                persist_connection_profiles(&connection_profiles);
                on_changed(connection_profiles.borrow().clone());
                *selected_connection_id.borrow_mut() = Some(new_id);

                refresh_connections_ui(
                    &list_box,
                    &detail_panel,
                    connection_profiles.clone(),
                    next_connection_id.clone(),
                    on_changed.clone(),
                    selected_connection_id.clone(),
                    &window,
                );
            }
        });
    }

    {
        let list_box = list_box.clone();
        let detail_panel = detail_panel.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let window = window.clone();
        let connection_name = profile.name.clone();
        delete_button.connect_clicked(move |_| {
            let list_box_for_confirm = list_box.clone();
            show_delete_confirmation_dialog(&window, &connection_name, {
                let detail_panel = detail_panel.clone();
                let connection_profiles = connection_profiles.clone();
                let next_connection_id = next_connection_id.clone();
                let on_changed = on_changed.clone();
                let selected_connection_id = selected_connection_id.clone();
                let window = window.clone();
                let profile_id = profile.id;
                move || {
                    connection_profiles
                        .borrow_mut()
                        .retain(|candidate| candidate.id != profile_id);
                    persist_connection_profiles(&connection_profiles);
                    on_changed(connection_profiles.borrow().clone());
                    *selected_connection_id.borrow_mut() = connection_profiles
                        .borrow()
                        .first()
                        .map(|candidate| candidate.id);
                    refresh_connections_ui(
                        &list_box_for_confirm,
                        &detail_panel,
                        connection_profiles.clone(),
                        next_connection_id.clone(),
                        on_changed.clone(),
                        selected_connection_id.clone(),
                        &window,
                    );
                }
            });
        });
    }
}

/// Updates access-mode text and highlights write permission using the theme's danger color.
pub(crate) fn set_access_mode_label(label: &gtk::Label, profile: &ConnectionProfile) {
    label.set_text(profile.access_mode_label());
    // Remove stale styling when an existing details widget changes back to read-only.
    if profile.allow_writes {
        label.add_css_class("error");
    } else {
        label.remove_css_class("error");
    }
}

/// Attaches one read-only key/value row and returns its value label for optional styling.
fn attach_detail_value_row(
    grid: &gtk::Grid,
    row: i32,
    label_text: &str,
    value: &str,
    is_secret: bool,
) -> gtk::Label {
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
    value_label
}

/// Returns whether the field contains secret material that should never be echoed back.
fn is_secret_connection_field(field: &ConnectionFieldValue) -> bool {
    field.mask_in_ui || should_mask_connection_field_in_ui(&field.key)
        || crate::odbc_properties::property_keyword(field)
            .is_some_and(crate::odbc_properties::sensitive_keyword)
}

/// Builds a compact icon-only footer button.
pub(crate) fn build_icon_button(icon_name: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("flat");
    button.set_tooltip_text(Some(tooltip));
    button.set_child(Some(&gtk::Image::from_icon_name(icon_name)));
    button
}

/// Opens the `.akc` file picker and imports a connection on success.
fn show_import_connection_dialog(
    parent: &gtk::Window,
    connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    next_connection_id: Rc<Cell<u64>>,
    on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)>,
    selected_connection_id: Rc<RefCell<Option<u64>>>,
    refresh_ui: Rc<dyn Fn()>,
) {
    let parent_window = parent.clone();
    let dialog = gtk::FileChooserDialog::builder()
        .title("Import Connection")
        .transient_for(parent)
        .modal(true)
        .action(gtk::FileChooserAction::Open)
        .build();
    dialog.add_button("Cancel", gtk::ResponseType::Cancel);
    dialog.add_button("Import", gtk::ResponseType::Accept);
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.add_filter(&connection_file_filter());
    file_folders::start_in(&dialog, file_folders::start_folder(FileKind::Connection).as_deref());

    let parent_window_for_response = parent_window.clone();
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept
            && let Some(file) = dialog.file()
            && let Some(path) = file.path()
        {
            match import_connection(&path) {
                Ok(imported_connection) => {
                    file_folders::remember(FileKind::Connection, &path);
                    if connection_name_exists(
                        &connection_profiles.borrow(),
                        &imported_connection.name,
                        None,
                    ) {
                        show_import_rename_dialog(
                            &parent_window_for_response,
                            imported_connection,
                            connection_profiles.clone(),
                            next_connection_id.clone(),
                            on_changed.clone(),
                            selected_connection_id.clone(),
                            refresh_ui.clone(),
                        );
                    } else {
                        commit_imported_connection(
                            imported_connection,
                            connection_profiles.clone(),
                            next_connection_id.clone(),
                            on_changed.clone(),
                            selected_connection_id.clone(),
                            refresh_ui.clone(),
                        );
                    }
                }
                Err(error) => {
                    show_error_dialog(&parent_window_for_response, "Import Connection", &error);
                }
            }
        }
        dialog.close();
    });
    dialog.present();
}

/// Shows the rename prompt used when an imported connection name already exists.
fn show_import_rename_dialog(
    parent: &gtk::Window,
    imported_connection: ConnectionProfile,
    connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    next_connection_id: Rc<Cell<u64>>,
    on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)>,
    selected_connection_id: Rc<RefCell<Option<u64>>>,
    refresh_ui: Rc<dyn Fn()>,
) {
    let dialog = gtk::Window::builder()
        .application(&relm4::main_application())
        .title("Rename Imported Connection")
        .default_width(460)
        .default_height(180)
        .modal(true)
        .transient_for(parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    let prompt = gtk::Label::new(Some(&format!(
        "A connection named \"{}\" already exists. Enter a new connection name to import this file.",
        imported_connection.name
    )));
    prompt.set_wrap(true);
    prompt.set_xalign(0.0);

    let name_entry = gtk::Entry::new();
    name_entry.set_text(&format!("{} Copy", imported_connection.name));

    let status_label = gtk::Label::new(None);
    status_label.set_xalign(0.0);
    status_label.add_css_class("error");

    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    spacer.set_vexpand(true);

    let cancel_button = gtk::Button::with_label("Cancel");
    let import_button = gtk::Button::with_label("Import");
    import_button.add_css_class("suggested-action");

    root.append(&prompt);
    root.append(&name_entry);
    root.append(&status_label);
    root.append(&spacer);
    dialog.set_child(Some(&root));
    crate::ui::dialog_header::set_header_buttons(&dialog, &cancel_button, &import_button);

    {
        let dialog = dialog.clone();
        cancel_button.connect_clicked(move |_| {
            dialog.close();
        });
    }

    {
        let dialog = dialog.clone();
        let name_entry = name_entry.clone();
        let status_label = status_label.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let refresh_ui = refresh_ui.clone();
        import_button.connect_clicked(move |_| {
            let requested_name = name_entry.text().trim().to_string();
            if requested_name.is_empty() {
                status_label.set_label("Connection name is required.");
                return;
            }
            if connection_name_exists(&connection_profiles.borrow(), &requested_name, None) {
                status_label.set_label("Connection names must be unique.");
                return;
            }

            let mut renamed_connection = imported_connection.clone();
            renamed_connection.name = requested_name;
            commit_imported_connection(
                renamed_connection,
                connection_profiles.clone(),
                next_connection_id.clone(),
                on_changed.clone(),
                selected_connection_id.clone(),
                refresh_ui.clone(),
            );
            dialog.close();
        });
    }

    dialog.present();
    name_entry.grab_focus();
    name_entry.select_region(0, -1);
}

/// Commits one imported connection into the app model, settings, and visible selection.
fn commit_imported_connection(
    mut imported_connection: ConnectionProfile,
    connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    next_connection_id: Rc<Cell<u64>>,
    on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)>,
    selected_connection_id: Rc<RefCell<Option<u64>>>,
    refresh_ui: Rc<dyn Fn()>,
) {
    let new_id = next_connection_id.get();
    next_connection_id.set(new_id + 1);
    imported_connection.id = new_id;
    imported_connection.sync_connection_type_from_driver();

    connection_profiles.borrow_mut().push(imported_connection);
    persist_connection_profiles(&connection_profiles);
    on_changed(connection_profiles.borrow().clone());
    *selected_connection_id.borrow_mut() = Some(new_id);
    refresh_ui();
}

/// Opens the export file picker for the selected connection.
fn show_export_connection_dialog(parent: &gtk::Window, connection: &ConnectionProfile) {
    let dialog = gtk::FileChooserDialog::builder()
        .title("Export Connection")
        .transient_for(parent)
        .modal(true)
        .action(gtk::FileChooserAction::Save)
        .build();
    dialog.add_button("Cancel", gtk::ResponseType::Cancel);
    dialog.add_button("Export", gtk::ResponseType::Accept);
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.add_filter(&connection_file_filter());
    file_folders::start_in(&dialog, file_folders::start_folder(FileKind::Connection).as_deref());
    dialog.set_current_name(&default_connection_export_filename(&connection.name));

    let connection = connection.clone();
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept
            && let Some(file) = dialog.file()
            && let Some(path) = file.path()
        {
            let normalized_path = normalize_connection_export_path(&path, &connection.name);
            if let Err(error) = export_connection(&normalized_path, &connection) {
                show_error_dialog(
                    dialog
                        .transient_for()
                        .as_ref()
                        .unwrap_or(dialog.upcast_ref::<gtk::Window>()),
                    "Export Connection",
                    &error,
                );
            } else {
                file_folders::remember(FileKind::Connection, &normalized_path);
            }
        }
        dialog.close();
    });
    dialog.present();
}

/// Shows a confirmation dialog before deleting a connection profile.
fn show_delete_confirmation_dialog(
    parent: &gtk::Window,
    connection_name: &str,
    on_confirm: impl Fn() + 'static,
) {
    let dialog = build_delete_confirmation_dialog(connection_name, on_confirm);
    dialog.window.set_transient_for(Some(parent));
    dialog.window.present();
}

/// Builds the standard alert used before deleting a saved connection. Closing without Delete
/// leaves the connection intact.
fn build_delete_confirmation_dialog(
    connection_name: &str,
    on_confirm: impl Fn() + 'static,
) -> ConfirmationDialog {
    build_confirmation(None, &format!("Delete connection {connection_name}?"),
        "Reports using this connection will no longer be able to fetch data.\n\nThis action cannot be undone.",
        "Delete", true, on_confirm, || {})
}

/// Builds the shared file filter used for `.akc` import and export dialogs.
fn connection_file_filter() -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Akhsia Connections (*.akc)"));
    filter.add_pattern("*.akc");
    filter
}

/// Builds the generic all-files filter so users can override the SQLite filter.
pub(crate) fn all_files_filter() -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("All Files"));
    filter.add_pattern("*");
    filter
}

/// Returns whether a field should be masked while the application is running.
fn should_mask_connection_field_in_ui(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key.contains("password") || key.contains("secret") || key.contains("token")
}

/// Saves the current in-memory connection profiles back to the application settings file.
fn persist_connection_profiles(connection_profiles: &Rc<RefCell<Vec<ConnectionProfile>>>) {
    if let Err(error) = save_connection_profiles(&connection_profiles.borrow()) {
        eprintln!("{error}");
    }
}

/// Returns whether a connection name already exists, optionally excluding one id.
fn connection_name_exists(
    connection_profiles: &[ConnectionProfile],
    connection_name: &str,
    excluded_id: Option<u64>,
) -> bool {
    connection_profiles
        .iter()
        .any(|connection| connection.name == connection_name && excluded_id != Some(connection.id))
}

/// Converts an optional text field into an owned optional string.
fn optional_text(value: &str) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

/// Updates the read-only file path display, keeping the full path in the tooltip.
pub fn update_file_path_display(label: &gtk::Label, path: &str) {
    if path.trim().is_empty() {
        label.set_text("No file selected");
        label.add_css_class("dim-label");
        label.set_tooltip_text(None);
        return;
    }

    label.remove_css_class("dim-label");
    label.set_text(path);
    label.set_tooltip_text(Some(path));
}

/// Shows a simple error dialog for import/export failures.
fn show_error_dialog(parent: &gtk::Window, title: &str, message: &str) {
    AkhErrorDialog::new(message)
        .with_title(title)
        .with_button_label("Close")
        .show_modal(parent);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::confirmation_dialog::response_button;

    /// Testing must snapshot unsaved access/file changes without applying them to the saved profile.
    #[gtk::test]
    fn connection_test_uses_unsaved_sqlite_controls() {
        let original: ConnectionProfile = serde_json::from_value(serde_json::json!({
            "id": 1, "name": "Test", "driver_name": "SQLite", "connection_type": "sqlite", "allow_writes": false,
            "fields": [{"key":"database_file", "label":"Database File", "value":"/tmp/original.sqlite",
                "required":true,"mask_in_ui":false,"exclude_from_export":false}]
        })).unwrap();
        let parent = gtk::Window::new();
        let dialog = AkhEditConnectionDialog::new(&parent, &original);
        let editor = dialog.content().sqlite_editor().unwrap();
        editor.set_file_path(Some(String::from("/tmp/unsaved.sqlite")));
        editor.allow_writes_check().set_active(true);
        let probe = current_connection_test_profile(dialog.content(), &original).unwrap();
        assert_eq!(probe.fields[0].value, "/tmp/unsaved.sqlite");
        assert!(probe.allow_writes);
        assert_eq!(original.fields[0].value, "/tmp/original.sqlite");
        assert!(!original.allow_writes, "Testing must not apply unsaved settings.");
    }

    /// Reopening should focus the same working window, but closing it permits a fresh one.
    #[gtk::test]
    fn manage_connections_reuses_open_window_and_recreates_after_close() {
        let application = relm4::main_application();
        application.register(None::<&gtk::gio::Cancellable>).unwrap();
        let profiles = Rc::new(RefCell::new(Vec::new()));
        let next_id = Rc::new(Cell::new(1));
        show_manage_connections_window(profiles.clone(), next_id.clone(), |_| {});
        let first = existing_manage_connections_window().unwrap();

        /*
         * A second menu activation must preserve the same live widget and its
         * callbacks. Keep a strong reference to the first window while closing
         * it, proving the registry excludes closed windows even before they
         * are freed and that reopening does not revive destroyed content.
         */
        show_manage_connections_window(profiles.clone(), next_id.clone(), |_| {});
        assert_eq!(existing_manage_connections_window().unwrap(), first);
        assert_eq!(application.windows().iter().filter(|window| {
            window.child().is_some_and(|child| child.is::<AkhManageConnectionDialogContent>())
        }).count(), 1);
        assert!(first.transient_for().is_none(), "The singleton remains an independent window.");
        first.close();
        assert!(existing_manage_connections_window().is_none());
        show_manage_connections_window(profiles, next_id, |_| {});
        let reopened = existing_manage_connections_window().unwrap();
        assert_ne!(reopened, first);
        reopened.close();
    }

    /// Connection deletion keeps both consequence paragraphs, with cancellation as the safe
    /// default and deletion styled as destructive. A dismissal must not invoke deletion.
    #[gtk::test]
    #[allow(deprecated)]
    fn delete_connection_uses_standard_alert_and_requires_confirmation() {
        adw::init().unwrap();
        for action in ["Cancel", "Delete", "window close"] {
            let calls=Rc::new(Cell::new(0)); let count=calls.clone();
            let dialog=build_delete_confirmation_dialog("Warehouse <A> & B",
                move || count.set(count.get()+1));
            assert_eq!(dialog.alert.heading().as_deref(),Some("Delete connection Warehouse <A> & B?"));
            assert!(dialog.alert.body().contains("will no longer be able to fetch data"));
            assert!(dialog.alert.body().ends_with("This action cannot be undone."));
            assert_eq!(dialog.alert.default_response().as_deref(),Some("cancel"));
            assert_eq!(dialog.alert.response_appearance("accept"),adw::ResponseAppearance::Destructive);
            dialog.window.present();
            if action=="window close" {dialog.window.close();}
            else {response_button(&dialog.window,action).emit_clicked();}
            assert_eq!(calls.get(),i32::from(action=="Delete"));
        }
    }
}
