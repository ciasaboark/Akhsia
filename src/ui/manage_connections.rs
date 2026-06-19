use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use odbc_api::Environment;
use relm4::gtk;
use relm4::gtk::gdk;
use relm4::gtk::glib;
use relm4::gtk::glib::types::StaticType;
use relm4::gtk::prelude::*;

use crate::app_settings::save_connection_profiles;
use crate::connection_storage::{
    default_connection_export_filename, export_connection, import_connection,
    normalize_connection_export_path,
};
use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionSchemaSource};
use crate::ui::{ERROR_DIALOG_STYLE_CLASS, install_error_dialog_css};

mod schemas;
mod sqlite;

/// Human-readable driver label used for the built-in SQLite connection type.
const SQLITE_DRIVER_NAME: &str = "SQLite";
/// Model column index containing the displayed driver name.
const DRIVER_MODEL_NAME_COLUMN: u32 = 0;
/// Model column index containing the separator marker flag.
const DRIVER_MODEL_IS_SEPARATOR_COLUMN: u32 = 1;
/// Initial split position for the 1100px-wide manage connections window.
const INITIAL_CONNECTION_PANEL_WIDTH: i32 = 550;

/// Describes whether the connection editor is creating a new profile or editing an existing one.
#[derive(Clone)]
enum ConnectionEditorMode {
    /// Creates a brand-new profile with a newly allocated id.
    Add,
    /// Updates an existing connection in place.
    Edit(ConnectionProfile),
}

/// Opens the master-detail connection management window.
pub(crate) fn show_manage_connections_window(
    parent: &gtk::ApplicationWindow,
    connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    next_connection_id: Rc<Cell<u64>>,
    on_changed: impl Fn(Vec<ConnectionProfile>) + 'static,
) {
    let on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)> = Rc::new(on_changed);
    install_manage_connections_css();
    let application = relm4::main_application();
    let window = gtk::Window::builder()
        .application(&application)
        .title("Manage Connections")
        .default_width(1100)
        .default_height(720)
        .transient_for(parent)
        .build();

    let selected_connection_id = Rc::new(RefCell::new(
        connection_profiles
            .borrow()
            .first()
            .map(|profile| profile.id),
    ));

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let content = gtk::Paned::new(gtk::Orientation::Horizontal);
    content.set_wide_handle(true);
    content.set_position(INITIAL_CONNECTION_PANEL_WIDTH);
    content.set_resize_start_child(false);
    content.set_resize_end_child(true);

    let list_panel = gtk::Box::new(gtk::Orientation::Vertical, 8);
    list_panel.set_margin_top(8);
    list_panel.set_margin_bottom(8);
    list_panel.set_margin_start(8);
    list_panel.set_margin_end(8);
    list_panel.set_hexpand(true);
    list_panel.set_vexpand(true);

    let list_toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let import_button = build_icon_button("folder-open-symbolic", "Import connection");
    let list_toolbar_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    list_toolbar_spacer.set_hexpand(true);
    let add_button = build_icon_button("list-add-symbolic", "Add connection");
    let list_scroller = gtk::ScrolledWindow::new();
    list_scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    list_scroller.set_vexpand(true);
    list_scroller.set_hexpand(true);
    let list_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    list_box.set_hexpand(true);
    list_scroller.set_child(Some(&list_box));
    list_toolbar.append(&list_toolbar_spacer);
    list_toolbar.append(&import_button);
    list_toolbar.append(&add_button);
    list_panel.append(&list_toolbar);
    list_panel.append(&list_scroller);

    let detail_panel = gtk::Box::new(gtk::Orientation::Vertical, 12);
    detail_panel.set_margin_top(8);
    detail_panel.set_margin_bottom(8);
    detail_panel.set_margin_start(8);
    detail_panel.set_margin_end(8);
    detail_panel.set_hexpand(true);
    detail_panel.set_vexpand(true);

    content.set_start_child(Some(&list_panel));
    content.set_end_child(Some(&detail_panel));
    root.append(&content);
    window.set_child(Some(&root));
    install_escape_to_close(&window);

    {
        let window = window.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed_for_add = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let list_box = list_box.clone();
        let detail_panel = detail_panel.clone();
        add_button.connect_clicked(move |_| {
            show_connection_editor_dialog(
                &window,
                ConnectionEditorMode::Add,
                connection_profiles.clone(),
                next_connection_id.clone(),
                on_changed_for_add.clone(),
                selected_connection_id.clone(),
                list_box.clone(),
                detail_panel.clone(),
            );
        });
    }

    {
        let window = window.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let list_box = list_box.clone();
        let detail_panel = detail_panel.clone();
        import_button.connect_clicked(move |_| {
            show_import_connection_dialog(
                &window,
                connection_profiles.clone(),
                next_connection_id.clone(),
                on_changed.clone(),
                selected_connection_id.clone(),
                list_box.clone(),
                detail_panel.clone(),
            );
        });
    }

    refresh_connections_ui(
        &list_box,
        &detail_panel,
        connection_profiles,
        next_connection_id,
        on_changed,
        selected_connection_id,
        &window,
    );

    window.present();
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
     * The editor normally refreshes the visible manage-connections panes after
     * saving. The footer shortcut should only show the editor, so placeholder
     * panes let us reuse the same validation/save path without opening the
     * full master-detail window.
     */
    show_connection_editor_dialog(
        parent.upcast_ref::<gtk::Window>(),
        ConnectionEditorMode::Edit(profile),
        connection_profiles,
        next_connection_id,
        Rc::new(on_changed),
        selected_connection_id,
        gtk::Box::new(gtk::Orientation::Vertical, 0),
        gtk::Box::new(gtk::Orientation::Vertical, 0),
    );
}

/// Installs CSS used by the manage-connections list rows.
fn install_manage_connections_css() {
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

/// Rebuilds both panes of the connection-management window from the current state.
fn refresh_connections_ui(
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

    for (index, field) in profile.fields.iter().enumerate() {
        attach_detail_value_row(
            &form,
            (index + 3) as i32,
            &field.label,
            &field.value,
            is_secret_connection_field(field),
        );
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
    let edit_button = build_icon_button("document-edit-symbolic", "Edit connection");
    let delete_button = build_icon_button("user-trash-symbolic", "Delete connection");
    delete_button.add_css_class("destructive-action");
    footer.append(&export_button);
    footer.append(&clone_button);
    footer.append(&footer_spacer);
    footer.append(&edit_button);
    footer.append(&delete_button);
    detail_panel.append(&footer);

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

    {
        let list_box = list_box.clone();
        let detail_panel = detail_panel.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let window = window.clone();
        let profile = profile.clone();
        edit_button.connect_clicked(move |_| {
            show_connection_editor_dialog(
                &window,
                ConnectionEditorMode::Edit(profile.clone()),
                connection_profiles.clone(),
                next_connection_id.clone(),
                on_changed.clone(),
                selected_connection_id.clone(),
                list_box.clone(),
                detail_panel.clone(),
            );
        });
    }
}

/// Opens the connection editor dialog for either creating or editing a profile.
fn show_connection_editor_dialog(
    parent: &gtk::Window,
    mode: ConnectionEditorMode,
    connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    next_connection_id: Rc<Cell<u64>>,
    on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)>,
    selected_connection_id: Rc<RefCell<Option<u64>>>,
    list_box: gtk::Box,
    detail_panel: gtk::Box,
) {
    let application = relm4::main_application();
    let is_editing = matches!(mode, ConnectionEditorMode::Edit(_));
    let editing_profile = match &mode {
        ConnectionEditorMode::Add => None,
        ConnectionEditorMode::Edit(profile) => Some(profile.clone()),
    };
    let dialog = gtk::Window::builder()
        .application(&application)
        .title(if is_editing {
            "Edit Connection"
        } else {
            "Add Connection"
        })
        .default_width(720)
        .default_height(640)
        .modal(true)
        .transient_for(parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    root.set_margin_top(8);
    root.set_margin_bottom(8);
    root.set_margin_start(8);
    root.set_margin_end(8);

    let form = gtk::Grid::new();
    form.set_row_spacing(8);
    form.set_column_spacing(12);
    form.set_vexpand(false);

    let driver_label = gtk::Label::new(Some("Database Driver *"));
    driver_label.set_xalign(0.0);
    let driver_selector = build_driver_selector();
    populate_driver_selector(&driver_selector);
    if let Some(profile) = editing_profile.as_ref() {
        set_driver_selector_to_name(&driver_selector, &profile.driver_name);
    }
    form.attach(&driver_label, 0, 0, 1, 1);
    form.attach(&driver_selector, 1, 0, 1, 1);

    let name_label = gtk::Label::new(Some("Name *"));
    name_label.set_xalign(0.0);
    let name_entry = gtk::Entry::new();
    name_entry.set_placeholder_text(Some("Connection name"));
    if let Some(profile) = editing_profile.as_ref() {
        name_entry.set_text(&profile.name);
    }
    form.attach(&name_label, 0, 1, 1, 1);
    form.attach(&name_entry, 1, 1, 1, 1);

    let description_label = gtk::Label::new(Some("Description"));
    description_label.set_xalign(0.0);
    let description_entry = gtk::Entry::new();
    description_entry.set_placeholder_text(Some("Optional description"));
    if let Some(profile) = editing_profile.as_ref() {
        description_entry.set_text(profile.description.as_deref().unwrap_or(""));
    }
    form.attach(&description_label, 0, 2, 1, 1);
    form.attach(&description_entry, 1, 2, 1, 1);

    let supports_schemas_check = gtk::CheckButton::with_label("This database supports schemas");
    supports_schemas_check.set_tooltip_text(Some(
        "Enable when this connection has a real schema namespace between database/catalog and table.",
    ));
    let initial_driver_name = selected_driver_name(&driver_selector);
    supports_schemas_check.set_visible(!sqlite::is_sqlite_driver(&initial_driver_name));
    supports_schemas_check.set_active(
        editing_profile
            .as_ref()
            .map(|profile| profile.supports_schemas)
            .unwrap_or_else(|| schemas::driver_is_known_schema_capable(&initial_driver_name)),
    );
    form.attach(&supports_schemas_check, 1, 3, 1, 1);

    let dynamic_fields_host = gtk::Box::new(gtk::Orientation::Vertical, 8);
    dynamic_fields_host.set_vexpand(false);
    let status_label = gtk::Label::new(None);
    status_label.set_xalign(0.0);
    status_label.add_css_class("error");

    let required_hint = gtk::Label::new(Some("* Required"));
    required_hint.set_xalign(0.0);
    required_hint.add_css_class("dim-label");

    let connection_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    connection_page.set_margin_top(8);
    connection_page.set_margin_bottom(8);
    connection_page.set_margin_start(8);
    connection_page.set_margin_end(8);
    connection_page.set_hexpand(true);
    connection_page.set_vexpand(true);
    connection_page.append(&form);
    connection_page.append(&required_hint);
    connection_page.append(&dynamic_fields_host);
    connection_page.append(&status_label);
    let connection_page_spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    connection_page_spacer.set_vexpand(true);
    connection_page.append(&connection_page_spacer);

    let notebook = gtk::Notebook::new();
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);
    notebook.append_page(&connection_page, Some(&gtk::Label::new(Some("Connection"))));
    root.append(&notebook);
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    footer.set_valign(gtk::Align::End);
    let cancel_button = gtk::Button::with_label("Cancel");
    let create_button = gtk::Button::with_label(if is_editing {
        "Save"
    } else {
        "Create Connection"
    });
    create_button.add_css_class("suggested-action");
    footer.append(&cancel_button);
    footer.append(&create_button);
    root.append(&footer);

    dialog.set_child(Some(&root));
    install_escape_to_close(&dialog);

    let field_widgets: Rc<RefCell<Vec<DialogFieldWidget>>> = Rc::new(RefCell::new(Vec::new()));
    let initial_field_values = Rc::new(
        editing_profile
            .as_ref()
            .map(profile_field_values)
            .unwrap_or_default(),
    );
    let update_create_button = build_connection_editor_validation_updater(
        name_entry.clone(),
        field_widgets.clone(),
        create_button.clone(),
    );

    rebuild_dynamic_fields(
        parent,
        &dynamic_fields_host,
        &field_widgets,
        &selected_driver_name(&driver_selector),
        &initial_field_values,
        Some(update_create_button.clone()),
    );
    update_create_button();

    let schema_draft_profile_id = editing_profile
        .as_ref()
        .map(|profile| profile.id)
        .unwrap_or(0);
    let schema_draft_profiles = Rc::new(RefCell::new(vec![editor_profile_from_controls(
        schema_draft_profile_id,
        &driver_selector,
        &name_entry,
        &description_entry,
        &supports_schemas_check,
        &field_widgets,
        editing_profile.as_ref(),
    )]));
    let schema_context = schemas::SchemaUiContext {
        window: dialog.clone(),
        connection_profiles: schema_draft_profiles.clone(),
        next_connection_id: Rc::new(Cell::new(schema_draft_profile_id + 1)),
        on_changed: Rc::new(|_| {}),
        selected_connection_id: Rc::new(RefCell::new(Some(schema_draft_profile_id))),
        list_box: gtk::Box::new(gtk::Orientation::Vertical, 0),
        detail_panel: gtk::Box::new(gtk::Orientation::Vertical, 0),
        persist_immediately: false,
    };
    let schema_panel = schemas::build_manager_panel(schema_draft_profile_id, schema_context);
    notebook.append_page(&schema_panel.root, Some(&gtk::Label::new(Some("Schemas"))));
    update_schema_tab_visibility(
        &notebook,
        &schema_panel.root,
        supports_schemas_check.is_active(),
    );
    name_entry.connect_changed({
        let update_create_button = update_create_button.clone();
        move |_| update_create_button()
    });

    {
        let dynamic_fields_host = dynamic_fields_host.clone();
        let field_widgets = field_widgets.clone();
        let initial_field_values = initial_field_values.clone();
        let parent = parent.clone();
        let update_create_button = update_create_button.clone();
        let notebook = notebook.clone();
        let schema_panel = schema_panel.clone();
        let schema_draft_profiles = schema_draft_profiles.clone();
        let supports_schemas_check = supports_schemas_check.clone();
        driver_selector.connect_changed(move |selector| {
            let driver_name = selected_driver_name(selector);
            rebuild_dynamic_fields(
                &parent,
                &dynamic_fields_host,
                &field_widgets,
                &driver_name,
                &initial_field_values,
                Some(update_create_button.clone()),
            );
            reset_discovered_schema_draft(schema_draft_profile_id, &schema_draft_profiles);
            schema_panel.rebuild();
            let is_sqlite = sqlite::is_sqlite_driver(&driver_name);
            supports_schemas_check.set_visible(!is_sqlite);
            supports_schemas_check
                .set_active(!is_sqlite && schemas::driver_is_known_schema_capable(&driver_name));
            update_schema_tab_visibility(
                &notebook,
                &schema_panel.root,
                supports_schemas_check.is_active(),
            );
            update_create_button();
        });
    }

    {
        let notebook = notebook.clone();
        let schema_panel = schema_panel.clone();
        supports_schemas_check.connect_toggled(move |checkbox| {
            update_schema_tab_visibility(&notebook, &schema_panel.root, checkbox.is_active());
        });
    }

    {
        let driver_selector = driver_selector.clone();
        let name_entry = name_entry.clone();
        let description_entry = description_entry.clone();
        let field_widgets = field_widgets.clone();
        let editing_profile = editing_profile.clone();
        let schema_draft_profiles = schema_draft_profiles.clone();
        let schema_panel = schema_panel.clone();
        let supports_schemas_check = supports_schemas_check.clone();
        let notebook_for_signal = notebook.clone();
        notebook.connect_switch_page(move |_, _, page_num| {
            let Some(active_page) = notebook_for_signal.nth_page(Some(page_num)) else {
                return;
            };
            if active_page != schema_panel.root {
                return;
            }

            update_schema_draft_profile(
                schema_draft_profile_id,
                &schema_draft_profiles,
                editor_profile_from_controls(
                    schema_draft_profile_id,
                    &driver_selector,
                    &name_entry,
                    &description_entry,
                    &supports_schemas_check,
                    &field_widgets,
                    editing_profile.as_ref(),
                ),
            );
            schema_panel.refresh_if_needed();
        });
    }

    {
        let dialog = dialog.clone();
        cancel_button.connect_clicked(move |_| {
            dialog.close();
        });
    }

    {
        let dialog = dialog.clone();
        let parent = parent.clone();
        let connection_profiles = connection_profiles.clone();
        let next_connection_id = next_connection_id.clone();
        let on_changed = on_changed.clone();
        let selected_connection_id = selected_connection_id.clone();
        let list_box = list_box.clone();
        let detail_panel = detail_panel.clone();
        let driver_selector = driver_selector.clone();
        let name_entry = name_entry.clone();
        let description_entry = description_entry.clone();
        let supports_schemas_check = supports_schemas_check.clone();
        let field_widgets = field_widgets.clone();
        let status_label = status_label.clone();
        let editing_profile = editing_profile.clone();
        let schema_draft_profiles = schema_draft_profiles.clone();
        create_button.connect_clicked(move |_| {
            let name = name_entry.text().trim().to_string();
            if name.is_empty() {
                status_label.set_label("Name is required.");
                return;
            }

            let duplicate_name_exists = connection_profiles.borrow().iter().any(|connection| {
                if connection.name != name {
                    return false;
                }

                /*
                 * Editing a profile should allow the existing name to remain
                 * unchanged, but any other profile must be rejected because
                 * report files resolve connections by name.
                 */
                editing_profile
                    .as_ref()
                    .map(|profile| profile.id != connection.id)
                    .unwrap_or(true)
            });
            if duplicate_name_exists {
                status_label.set_label("Connection names must be unique.");
                return;
            }

            let mut fields = Vec::new();
            for widget in field_widgets.borrow().iter() {
                let template = widget.template().clone();
                let value = widget.value();
                if template.required && value.trim().is_empty() {
                    status_label.set_label(&format!("{} is required.", template.display_label()));
                    return;
                }

                fields.push(ConnectionFieldValue {
                    key: template.key.clone(),
                    label: template.display_label(),
                    value,
                    required: template.required,
                    mask_in_ui: template.mask_in_ui,
                    exclude_from_export: template.exclude_from_export,
                });
            }

            let driver_name = selected_driver_name(&driver_selector);
            let connection_type = ConnectionProfile::inferred_connection_type(&driver_name);
            let description = optional_text(description_entry.text().trim());
            let supports_schemas = supports_schemas_check.is_visible()
                && supports_schemas_check.is_active()
                && connection_type == crate::state::ConnectionType::Odbc;
            let schema_state = schema_draft_profiles
                .borrow()
                .iter()
                .find(|profile| profile.id == schema_draft_profile_id)
                .cloned();
            let schemas = if supports_schemas {
                schema_state
                    .as_ref()
                    .map(|profile| profile.schemas.clone())
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let schemas_fetched = if supports_schemas {
                schema_state
                    .as_ref()
                    .map(|profile| profile.schemas_fetched)
                    .unwrap_or(false)
            } else {
                false
            };
            let selected_id = match &mode {
                ConnectionEditorMode::Add => {
                    let new_id = next_connection_id.get();
                    next_connection_id.set(new_id + 1);
                    connection_profiles.borrow_mut().push(ConnectionProfile {
                        id: new_id,
                        name,
                        description,
                        connection_type,
                        driver_name,
                        fields,
                        supports_schemas,
                        schemas,
                        schemas_fetched,
                    });
                    new_id
                }
                ConnectionEditorMode::Edit(existing_profile) => {
                    if let Some(connection) = connection_profiles
                        .borrow_mut()
                        .iter_mut()
                        .find(|candidate| candidate.id == existing_profile.id)
                    {
                        connection.name = name;
                        connection.description = description;
                        connection.connection_type = connection_type;
                        connection.driver_name = driver_name;
                        connection.fields = fields;
                        connection.supports_schemas = supports_schemas;
                        connection.schemas = schemas;
                        connection.schemas_fetched = schemas_fetched;
                    }
                    existing_profile.id
                }
            };
            persist_connection_profiles(&connection_profiles);
            on_changed(connection_profiles.borrow().clone());
            *selected_connection_id.borrow_mut() = Some(selected_id);

            refresh_connections_ui(
                &list_box,
                &detail_panel,
                connection_profiles.clone(),
                next_connection_id.clone(),
                on_changed.clone(),
                selected_connection_id.clone(),
                &parent,
            );
            dialog.close();
        });
    }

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

/// Builds the live validator used to enable or disable the editor's primary action.
fn build_connection_editor_validation_updater(
    name_entry: gtk::Entry,
    field_widgets: Rc<RefCell<Vec<DialogFieldWidget>>>,
    create_button: gtk::Button,
) -> Rc<dyn Fn()> {
    Rc::new(move || {
        let can_create = !name_entry.text().trim().is_empty()
            && field_widgets
                .borrow()
                .iter()
                .all(|widget| !widget.template().required || !widget.value().trim().is_empty());
        create_button.set_sensitive(can_create);
    })
}

/// Opens the `.akc` file picker and imports a connection on success.
fn show_import_connection_dialog(
    parent: &gtk::Window,
    connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    next_connection_id: Rc<Cell<u64>>,
    on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)>,
    selected_connection_id: Rc<RefCell<Option<u64>>>,
    list_box: gtk::Box,
    detail_panel: gtk::Box,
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

    let parent_window_for_response = parent_window.clone();
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept
            && let Some(file) = dialog.file()
            && let Some(path) = file.path()
        {
            match import_connection(&path) {
                Ok(imported_connection) => {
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
                            list_box.clone(),
                            detail_panel.clone(),
                        );
                    } else {
                        commit_imported_connection(
                            imported_connection,
                            connection_profiles.clone(),
                            next_connection_id.clone(),
                            on_changed.clone(),
                            selected_connection_id.clone(),
                            list_box.clone(),
                            detail_panel.clone(),
                            &parent_window_for_response,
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
    list_box: gtk::Box,
    detail_panel: gtk::Box,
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

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let cancel_button = gtk::Button::with_label("Cancel");
    let import_button = gtk::Button::with_label("Import");
    footer.append(&cancel_button);
    footer.append(&import_button);

    root.append(&prompt);
    root.append(&name_entry);
    root.append(&status_label);
    root.append(&spacer);
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    root.append(&footer);
    dialog.set_child(Some(&root));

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
        let list_box = list_box.clone();
        let detail_panel = detail_panel.clone();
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
                list_box.clone(),
                detail_panel.clone(),
                dialog
                    .transient_for()
                    .as_ref()
                    .unwrap_or(dialog.upcast_ref::<gtk::Window>()),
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
    list_box: gtk::Box,
    detail_panel: gtk::Box,
    parent: &gtk::Window,
) {
    let new_id = next_connection_id.get();
    next_connection_id.set(new_id + 1);
    imported_connection.id = new_id;
    imported_connection.sync_connection_type_from_driver();

    connection_profiles.borrow_mut().push(imported_connection);
    persist_connection_profiles(&connection_profiles);
    on_changed(connection_profiles.borrow().clone());
    *selected_connection_id.borrow_mut() = Some(new_id);

    refresh_connections_ui(
        &list_box,
        &detail_panel,
        connection_profiles,
        next_connection_id,
        on_changed,
        selected_connection_id,
        parent,
    );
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
    let application = relm4::main_application();
    let dialog = gtk::Window::builder()
        .application(&application)
        .title("Delete Connection")
        .default_width(420)
        .default_height(140)
        .modal(true)
        .transient_for(parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    let prompt = gtk::Label::new(Some(&format!("Delete connection \"{}\"?", connection_name)));
    prompt.set_xalign(0.0);
    prompt.add_css_class("title-4");
    let detail = gtk::Label::new(Some(
        "This removes the saved connection definition from Akhsia.",
    ));
    detail.set_xalign(0.0);
    detail.set_wrap(true);
    root.append(&prompt);
    root.append(&detail);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let cancel_button = gtk::Button::with_label("Cancel");
    let delete_button = gtk::Button::with_label("Delete");
    delete_button.add_css_class("destructive-action");
    footer.append(&cancel_button);
    footer.append(&delete_button);
    root.append(&footer);
    dialog.set_child(Some(&root));

    {
        let dialog = dialog.clone();
        cancel_button.connect_clicked(move |_| {
            dialog.close();
        });
    }

    {
        let dialog = dialog.clone();
        delete_button.connect_clicked(move |_| {
            on_confirm();
            dialog.close();
        });
    }

    dialog.present();
}

/// Describes one editable field template rendered for a connection driver.
#[derive(Clone)]
struct ConnectionFieldTemplate {
    key: String,
    label: String,
    required: bool,
    mask_in_ui: bool,
    exclude_from_export: bool,
    kind: ConnectionFieldKind,
}

/// Defines how one connection field is rendered in the add-connection dialog.
#[derive(Clone)]
enum ConnectionFieldKind {
    /// Renders a standard free-form text entry.
    Text { placeholder: String },
    /// Renders a read-only file path display with a browse button.
    FilePath,
    /// Renders a constrained choice selector.
    Choice { options: Vec<&'static str> },
}

/// Stores one live dialog widget together with its template metadata.
enum DialogFieldWidget {
    /// Stores a free-form text entry field.
    Entry {
        template: ConnectionFieldTemplate,
        widget: gtk::Entry,
    },
    /// Stores a read-only file path selected through a file chooser.
    FilePath {
        template: ConnectionFieldTemplate,
        value: Rc<RefCell<String>>,
    },
    /// Stores a combo-box choice field.
    Choice {
        template: ConnectionFieldTemplate,
        widget: gtk::ComboBoxText,
    },
}

impl DialogFieldWidget {
    /// Returns the template associated with the live dialog widget.
    fn template(&self) -> &ConnectionFieldTemplate {
        match self {
            DialogFieldWidget::Entry { template, .. }
            | DialogFieldWidget::FilePath { template, .. }
            | DialogFieldWidget::Choice { template, .. } => template,
        }
    }

    /// Returns the current string value from the live dialog widget.
    fn value(&self) -> String {
        match self {
            DialogFieldWidget::Entry { widget, .. } => widget.text().to_string(),
            DialogFieldWidget::FilePath { value, .. } => value.borrow().clone(),
            DialogFieldWidget::Choice { widget, .. } => widget
                .active_text()
                .map(|value| value.to_string())
                .unwrap_or_default(),
        }
    }
}

/// Rebuilds the dynamic field list for the selected driver.
fn rebuild_dynamic_fields(
    parent: &gtk::Window,
    host: &gtk::Box,
    field_widgets: &Rc<RefCell<Vec<DialogFieldWidget>>>,
    driver_name: &str,
    initial_field_values: &HashMap<String, String>,
    on_changed: Option<Rc<dyn Fn()>>,
) {
    let previous_values = if field_widgets.borrow().is_empty() {
        initial_field_values.clone()
    } else {
        current_field_values(field_widgets)
    };
    clear_children(host);
    field_widgets.borrow_mut().clear();

    let heading = gtk::Label::new(Some("Connection Fields"));
    heading.add_css_class("title-4");
    heading.set_xalign(0.0);
    host.append(&heading);

    let grid = gtk::Grid::new();
    grid.set_row_spacing(8);
    grid.set_column_spacing(12);
    host.append(&grid);

    let templates = field_templates_for_driver(
        driver_name,
        previous_values
            .get("snowflake_authentication_mode")
            .map(String::as_str),
    );

    for (index, template) in templates.into_iter().enumerate() {
        let label = gtk::Label::new(Some(&template.label));
        label.set_xalign(0.0);
        grid.attach(&label, 0, index as i32, 1, 1);

        match template.kind.clone() {
            ConnectionFieldKind::Text { placeholder } => {
                let entry = gtk::Entry::new();
                entry.set_placeholder_text(Some(&placeholder));
                if template.mask_in_ui {
                    /*
                     * Keep secret values readable by the code while presenting
                     * only placeholder glyphs to the user during normal app use.
                     */
                    entry.set_visibility(false);
                    entry.set_invisible_char(Some('*'));
                    entry.set_input_purpose(gtk::InputPurpose::Password);
                }
                if let Some(existing_value) = previous_values.get(&template.key) {
                    entry.set_text(existing_value);
                }
                if let Some(on_changed) = on_changed.as_ref() {
                    let on_changed = on_changed.clone();
                    entry.connect_changed(move |_| on_changed());
                }
                grid.attach(&entry, 1, index as i32, 1, 1);
                field_widgets.borrow_mut().push(DialogFieldWidget::Entry {
                    template,
                    widget: entry,
                });
            }
            ConnectionFieldKind::FilePath => {
                sqlite::attach_file_path_editor_row(
                    parent,
                    &grid,
                    index as i32,
                    template,
                    &previous_values,
                    field_widgets,
                    on_changed.clone(),
                );
            }
            ConnectionFieldKind::Choice { options } => {
                let selector = gtk::ComboBoxText::new();
                for option in options {
                    selector.append_text(option);
                }

                let selected_value = previous_values
                    .get(&template.key)
                    .cloned()
                    .or_else(|| selector.active_text().map(|value| value.to_string()));
                if let Some(selected_value) = selected_value {
                    let active_index = selector
                        .model()
                        .and_then(|_| template_choice_index(&template, selected_value.as_str()))
                        .unwrap_or(0);
                    selector.set_active(Some(active_index));
                } else {
                    selector.set_active(Some(0));
                }

                if template.key == "snowflake_authentication_mode" {
                    let parent = parent.clone();
                    let host = host.clone();
                    let field_widgets = field_widgets.clone();
                    let driver_name = driver_name.to_string();
                    let initial_field_values = previous_values.clone();
                    let on_changed = on_changed.clone();
                    selector.connect_changed(move |_| {
                        rebuild_dynamic_fields(
                            &parent,
                            &host,
                            &field_widgets,
                            &driver_name,
                            &initial_field_values,
                            on_changed.clone(),
                        );
                        if let Some(on_changed) = on_changed.as_ref() {
                            on_changed();
                        }
                    });
                } else if let Some(on_changed) = on_changed.as_ref() {
                    let on_changed = on_changed.clone();
                    selector.connect_changed(move |_| on_changed());
                }

                grid.attach(&selector, 1, index as i32, 1, 1);
                field_widgets.borrow_mut().push(DialogFieldWidget::Choice {
                    template,
                    widget: selector,
                });
            }
        }
    }
}

/// Returns field templates based on the selected ODBC driver description.
fn field_templates_for_driver(
    driver_name: &str,
    selected_auth_mode: Option<&str>,
) -> Vec<ConnectionFieldTemplate> {
    let lower = driver_name.to_ascii_lowercase();

    if lower.contains("snowflake") {
        let auth_mode = selected_auth_mode.unwrap_or("externalbrowser");
        let mut fields = vec![
            text_field_template("server", "Server", true, "xy12345.snowflakecomputing.com"),
            text_field_template("database", "Database", true, "ANALYTICS"),
            text_field_template("warehouse", "Warehouse", true, "REPORTING_WH"),
            text_field_template("role", "Role", false, "REPORT_READER"),
            choice_field_template(
                "snowflake_authentication_mode",
                "Authentication Mode",
                true,
                vec![
                    "snowflake",
                    "externalbrowser",
                    "okta",
                    "oauth",
                    "oauth_client_credentials",
                    "snowflake_jwt",
                    "programmatic_access_token",
                    "WORKLOAD_IDENTITY",
                ],
            ),
        ];
        fields.extend(snowflake_auth_fields(auth_mode));
        return fields;
    }

    if lower.contains("postgres") {
        return vec![
            text_field_template("server", "Server", true, "localhost"),
            text_field_template("port", "Port", true, "5432"),
            text_field_template("database", "Database", true, "reporting"),
            text_field_template("user", "User Name", true, "report_user"),
        ];
    }

    if lower.contains("mysql") || lower.contains("mariadb") {
        return vec![
            text_field_template("server", "Server", true, "localhost"),
            text_field_template("port", "Port", true, "3306"),
            text_field_template("database", "Database", true, "reporting"),
            text_field_template("user", "User Name", true, "report_user"),
        ];
    }

    if sqlite::is_sqlite_driver(driver_name) {
        return vec![sqlite::file_path_field_template(
            "database_file",
            "Database File",
            true,
        )];
    }

    vec![
        text_field_template("server", "Server", true, "Server or host name"),
        text_field_template("database", "Database", false, "Database name"),
        text_field_template("user", "User Name", false, "Optional"),
    ]
}

/// Returns the authentication-specific Snowflake fields for the selected mode.
fn snowflake_auth_fields(auth_mode: &str) -> Vec<ConnectionFieldTemplate> {
    match auth_mode {
        "snowflake" => vec![
            text_field_template("user", "User Name", true, "report_user"),
            text_field_template("password", "Password", true, "Required"),
        ],
        "externalbrowser" => vec![text_field_template("user", "User Name", false, "Optional")],
        "okta" => vec![
            text_field_template("okta_url", "Okta URL", true, "https://company.okta.com"),
            text_field_template("user", "User Name", true, "report_user"),
            text_field_template("password", "Password", true, "Required"),
        ],
        "oauth" => vec![text_field_template(
            "token",
            "OAuth Token",
            true,
            "Required",
        )],
        "oauth_client_credentials" => vec![
            text_field_template("oauth_client_id", "OAuth Client ID", true, "Required"),
            text_field_template(
                "oauth_client_secret",
                "OAuth Client Secret",
                true,
                "Required",
            ),
            text_field_template(
                "oauth_token_request_url",
                "Token Request URL",
                true,
                "https://...",
            ),
            text_field_template("oauth_scope", "OAuth Scope", false, "Optional"),
        ],
        "snowflake_jwt" => vec![
            text_field_template("user", "User Name", true, "report_user"),
            text_field_template(
                "private_key_file",
                "Private Key File",
                true,
                "/path/to/rsa_key.p8",
            ),
            text_field_template(
                "private_key_password",
                "Private Key Password",
                false,
                "Optional",
            ),
        ],
        "programmatic_access_token" => {
            vec![text_field_template("token", "PAT Token", true, "Required")]
        }
        "WORKLOAD_IDENTITY" => vec![
            choice_field_template(
                "workload_identity_provider",
                "Workload Identity Provider",
                true,
                vec!["AWS", "AZURE", "GCP", "OIDC"],
            ),
            text_field_template("token", "OIDC Token", false, "Required for OIDC"),
        ],
        _ => Vec::new(),
    }
}

/// Creates one text-field template entry.
fn text_field_template(
    key: &str,
    label: &str,
    required: bool,
    placeholder: &str,
) -> ConnectionFieldTemplate {
    let mask_in_ui = should_mask_connection_field_in_ui(key);
    let exclude_from_export = should_exclude_connection_field_from_export(key);
    ConnectionFieldTemplate {
        key: key.to_string(),
        label: label.to_string(),
        required,
        mask_in_ui,
        exclude_from_export,
        kind: ConnectionFieldKind::Text {
            placeholder: placeholder.to_string(),
        },
    }
}

/// Creates one choice-field template entry.
fn choice_field_template(
    key: &str,
    label: &str,
    required: bool,
    options: Vec<&'static str>,
) -> ConnectionFieldTemplate {
    ConnectionFieldTemplate {
        key: key.to_string(),
        label: label.to_string(),
        required,
        mask_in_ui: false,
        exclude_from_export: false,
        kind: ConnectionFieldKind::Choice { options },
    }
}

impl ConnectionFieldTemplate {
    /// Returns the label to display in the form, including required marker.
    fn display_label(&self) -> String {
        if self.required {
            format!("{} *", self.label)
        } else {
            self.label.clone()
        }
    }
}

/// Returns the current field values before a dynamic rebuild.
fn current_field_values(
    field_widgets: &Rc<RefCell<Vec<DialogFieldWidget>>>,
) -> HashMap<String, String> {
    field_widgets
        .borrow()
        .iter()
        .map(|widget| (widget.template().key.clone(), widget.value()))
        .collect()
}

/// Builds a draft profile from the current connection editor controls.
fn editor_profile_from_controls(
    profile_id: u64,
    driver_selector: &gtk::ComboBox,
    name_entry: &gtk::Entry,
    description_entry: &gtk::Entry,
    supports_schemas_check: &gtk::CheckButton,
    field_widgets: &Rc<RefCell<Vec<DialogFieldWidget>>>,
    existing_profile: Option<&ConnectionProfile>,
) -> ConnectionProfile {
    let driver_name = selected_driver_name(driver_selector);
    let connection_type = ConnectionProfile::inferred_connection_type(&driver_name);
    let fields = field_widgets
        .borrow()
        .iter()
        .map(|widget| {
            let template = widget.template().clone();
            ConnectionFieldValue {
                key: template.key.clone(),
                label: template.display_label(),
                value: widget.value(),
                required: template.required,
                mask_in_ui: template.mask_in_ui,
                exclude_from_export: template.exclude_from_export,
            }
        })
        .collect();

    ConnectionProfile {
        id: profile_id,
        name: name_entry.text().trim().to_string(),
        description: optional_text(description_entry.text().trim()),
        connection_type,
        driver_name,
        fields,
        supports_schemas: supports_schemas_check.is_visible()
            && supports_schemas_check.is_active()
            && connection_type == crate::state::ConnectionType::Odbc,
        schemas: existing_profile
            .map(|profile| profile.schemas.clone())
            .unwrap_or_default(),
        schemas_fetched: existing_profile
            .map(|profile| profile.schemas_fetched)
            .unwrap_or(false),
    }
}

/// Replaces non-schema draft profile fields while preserving schema edits.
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

/// Clears auto-discovered schemas after the selected driver changes.
fn reset_discovered_schema_draft(
    profile_id: u64,
    schema_draft_profiles: &Rc<RefCell<Vec<ConnectionProfile>>>,
) {
    if let Some(profile) = schema_draft_profiles
        .borrow_mut()
        .iter_mut()
        .find(|profile| profile.id == profile_id)
    {
        profile
            .schemas
            .retain(|schema| schema.source == ConnectionSchemaSource::User);
        profile.schemas_fetched = false;
    }
}

/// Shows or removes the schema tab based on the editor checkbox state.
fn update_schema_tab_visibility(
    notebook: &gtk::Notebook,
    schema_page: &gtk::Box,
    supports_schemas: bool,
) {
    let page_num = notebook.page_num(schema_page);
    if supports_schemas {
        if page_num.is_none() {
            notebook.append_page(schema_page, Some(&gtk::Label::new(Some("Schemas"))));
        }
    } else if let Some(page_num) = page_num {
        notebook.remove_page(Some(page_num));
    }
}

/// Returns the option index for a choice field, defaulting to the first entry.
fn template_choice_index(template: &ConnectionFieldTemplate, value: &str) -> Option<u32> {
    match &template.kind {
        ConnectionFieldKind::Choice { options } => options
            .iter()
            .position(|candidate| *candidate == value)
            .map(|index| index as u32),
        ConnectionFieldKind::Text { .. } | ConnectionFieldKind::FilePath => None,
    }
}

/// Populates the driver selector from installed ODBC drivers when available.
fn populate_driver_selector(selector: &gtk::ComboBox) {
    let model = driver_selector_model(selector);
    model.clear();
    append_driver_row(&model, SQLITE_DRIVER_NAME, false);

    let drivers = installed_odbc_drivers();
    if !drivers.is_empty() {
        /*
         * The separator makes it obvious that SQLite is a built-in connection
         * type while the remaining entries come from the local ODBC manager.
         */
        append_driver_row(&model, "", true);
        for driver in drivers {
            append_driver_row(&model, &driver, false);
        }
    }

    selector.set_active(Some(0));
}

/// Selects the given driver name in the combo box when that driver is available.
fn set_driver_selector_to_name(selector: &gtk::ComboBox, driver_name: &str) {
    let model = driver_selector_model(selector);
    if let Some(iter) = model.iter_first() {
        loop {
            let is_separator: bool = model.get(&iter, DRIVER_MODEL_IS_SEPARATOR_COLUMN as i32);
            let candidate: String = model.get(&iter, DRIVER_MODEL_NAME_COLUMN as i32);
            if !is_separator && candidate == driver_name {
                selector.set_active_iter(Some(&iter));
                return;
            }

            if !model.iter_next(&iter) {
                break;
            }
        }
    }

    selector.set_active(Some(0));
}

/// Returns the currently selected driver name.
fn selected_driver_name(selector: &gtk::ComboBox) -> String {
    selector
        .active_iter()
        .and_then(|iter| {
            let model = selector.model()?;
            Some(model.get::<String>(&iter, DRIVER_MODEL_NAME_COLUMN as i32))
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| String::from(SQLITE_DRIVER_NAME))
}

/// Queries the installed ODBC driver list from the driver manager.
fn installed_odbc_drivers() -> Vec<String> {
    let Ok(environment) = Environment::new() else {
        return Vec::new();
    };

    let Ok(drivers) = environment.drivers() else {
        return Vec::new();
    };

    let mut names: Vec<String> = drivers
        .into_iter()
        .map(|driver| driver.description)
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Builds the custom driver selector used by the connection editor.
fn build_driver_selector() -> gtk::ComboBox {
    let model = gtk::ListStore::new(&[String::static_type(), bool::static_type()]);
    let selector = gtk::ComboBox::with_model(&model);
    let renderer = gtk::CellRendererText::new();

    selector.pack_start(&renderer, true);
    selector.add_attribute(&renderer, "text", DRIVER_MODEL_NAME_COLUMN as i32);
    selector.set_row_separator_func(|model: &gtk::TreeModel, iter: &gtk::TreeIter| {
        model.get::<bool>(iter, DRIVER_MODEL_IS_SEPARATOR_COLUMN as i32)
    });

    selector
}

/// Returns the list-store model backing the custom driver selector.
fn driver_selector_model(selector: &gtk::ComboBox) -> gtk::ListStore {
    selector
        .model()
        .and_then(|model| model.downcast::<gtk::ListStore>().ok())
        .expect("Driver selector should always be backed by a gtk::ListStore.")
}

/// Appends one visible driver row or separator row to the selector model.
fn append_driver_row(model: &gtk::ListStore, driver_name: &str, is_separator: bool) {
    let iter = model.append();
    model.set(
        &iter,
        &[
            (DRIVER_MODEL_NAME_COLUMN, &driver_name),
            (DRIVER_MODEL_IS_SEPARATOR_COLUMN, &is_separator),
        ],
    );
}

/// Attaches one read-only key/value row to the details grid.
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

/// Returns whether the field contains secret material that should never be echoed back.
fn is_secret_connection_field(field: &ConnectionFieldValue) -> bool {
    field.mask_in_ui || should_mask_connection_field_in_ui(&field.key)
}

/// Builds a compact icon-only footer button.
fn build_icon_button(icon_name: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("flat");
    button.set_tooltip_text(Some(tooltip));
    button.set_child(Some(&gtk::Image::from_icon_name(icon_name)));
    button
}

/// Builds the shared file filter used for `.akc` import and export dialogs.
fn connection_file_filter() -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Akhsia Connections (*.akc)"));
    filter.add_pattern("*.akc");
    filter
}

/// Builds the generic all-files filter so users can override the SQLite filter.
fn all_files_filter() -> gtk::FileFilter {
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

/// Returns whether a field should be stripped from exported connection definitions.
fn should_exclude_connection_field_from_export(key: &str) -> bool {
    let key = key.to_ascii_lowercase();

    /*
     * Exported connection definitions should only contain structural
     * connectivity data, never secrets, usernames, or machine-specific key
     * file paths.
     */
    should_mask_connection_field_in_ui(&key) || key == "user" || key == "private_key_file"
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

/// Converts one saved connection profile into a key/value map for editor prefilling.
fn profile_field_values(profile: &ConnectionProfile) -> HashMap<String, String> {
    profile
        .fields
        .iter()
        .map(|field| (field.key.clone(), field.value.clone()))
        .collect()
}

/// Removes all children from a GTK box before rebuilding its contents.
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

/// Updates the read-only file path display, keeping the full path in the tooltip.
fn update_file_path_display(label: &gtk::Label, path: &str) {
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
    install_error_dialog_css(&gtk::prelude::WidgetExt::display(parent));
    let dialog = gtk::Window::builder()
        .application(&relm4::main_application())
        .title(title)
        .default_width(460)
        .default_height(160)
        .modal(true)
        .transient_for(parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.add_css_class(ERROR_DIALOG_STYLE_CLASS);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    let body = gtk::Label::new(Some(message));
    body.set_xalign(0.0);
    body.set_wrap(true);

    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    spacer.set_vexpand(true);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let ok_button = gtk::Button::with_label("OK");
    footer.append(&ok_button);

    root.append(&body);
    root.append(&spacer);
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    root.append(&footer);
    dialog.set_child(Some(&root));

    {
        let dialog = dialog.clone();
        ok_button.connect_clicked(move |_| {
            dialog.close();
        });
    }

    dialog.present();
}
