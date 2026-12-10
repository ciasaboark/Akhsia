use relm4::gtk::gio;
use relm4::gtk::glib::variant::ToVariant;
use relm4::gtk::prelude::*;
use relm4::gtk::{self, glib};
use relm4::prelude::*;

use crate::state::{AppState, ReportLayout};

use super::{
    ReportViewActionState, ReportViewCapabilities, ShellCommand, action_state_for_state,
    capabilities_for_state,
};

/// Captures the shell state needed to render menu toggles correctly.
#[derive(Clone, Debug)]
pub(crate) struct MenuBarState {
    /// Indicates whether the main toolbar should appear checked and visible.
    pub(crate) show_main_toolbar: bool,
    /// Indicates whether the table minimap should appear checked and visible.
    pub(crate) show_table_minimap: bool,
    /// Indicates whether at least one report is currently loaded.
    pub(crate) has_loaded_report: bool,
    /// Indicates whether the active report has data that can be exported.
    pub(crate) active_report_can_export: bool,
    /// Indicates whether the active report uses at least one prompt token.
    pub(crate) active_report_uses_prompts: bool,
    /// Indicates whether the active report references a known saved connection.
    pub(crate) active_connection_exists: bool,
    /// Indicates whether the active report's selected connection is currently connected.
    pub(crate) active_connection_connected: bool,
    /// Lists the open reports shown in the Window menu.
    pub(crate) open_reports: Vec<OpenReportMenuEntry>,
    /// Records which report is currently active.
    pub(crate) active_report_id: Option<u64>,
    /// Records which renderer the active report currently uses.
    pub(crate) active_report_layout: Option<ReportLayout>,
    /// Declares which shell actions the active report renderer supports.
    pub(crate) active_view_capabilities: ReportViewCapabilities,
    /// Declares which active renderer actions are currently available.
    pub(crate) active_view_actions: ReportViewActionState,
}

/// Stores the data required to render one entry in the Window menu.
#[derive(Clone, Debug)]
pub(crate) struct OpenReportMenuEntry {
    /// Stable id used to activate the report.
    pub(crate) id: u64,
    /// User-visible label for the report.
    pub(crate) title: String,
}

impl From<&AppState> for MenuBarState {
    fn from(value: &AppState) -> Self {
        Self {
            show_main_toolbar: value.ui.show_main_toolbar,
            show_table_minimap: value.settings.view.table_layout.show_minimap,
            has_loaded_report: !value.loaded_reports.is_empty(),
            active_report_can_export: value
                .active_report()
                .and_then(|report| report.active_query_result())
                .is_some(),
            active_report_uses_prompts: value.active_report_uses_defined_prompt_tokens(),
            active_connection_exists: value.active_connection_exists(),
            active_connection_connected: value.active_connection_is_connected(),
            open_reports: value
                .loaded_reports
                .iter()
                .map(|report| OpenReportMenuEntry {
                    id: report.id,
                    title: report.title().to_string(),
                })
                .collect(),
            active_report_id: value.active_report_id,
            active_report_layout: value.active_report_layout(),
            active_view_capabilities: capabilities_for_state(value),
            active_view_actions: action_state_for_state(value),
        }
    }
}

/// Owns the old-school menu bar and its backing action group.
pub(crate) struct MenuBarComponent {
    state: MenuBarState,
    show_main_toolbar_action: gio::SimpleAction,
    show_table_minimap_action: gio::SimpleAction,
    close_action: gio::SimpleAction,
    save_action: gio::SimpleAction,
    save_as_action: gio::SimpleAction,
    export_action: gio::SimpleAction,
    print_action: gio::SimpleAction,
    undo_action: gio::SimpleAction,
    redo_action: gio::SimpleAction,
    cut_action: gio::SimpleAction,
    copy_action: gio::SimpleAction,
    copy_with_formatting_action: gio::SimpleAction,
    copy_raw_values_action: gio::SimpleAction,
    paste_action: gio::SimpleAction,
    find_action: gio::SimpleAction,
    table_layout_action: gio::SimpleAction,
    page_layout_action: gio::SimpleAction,
    edit_query_action: gio::SimpleAction,
    refresh_data_action: gio::SimpleAction,
    manage_prompts_action: gio::SimpleAction,
    report_attachments_action: gio::SimpleAction,
    manage_templates_action: gio::SimpleAction,
    show_prompt_action: gio::SimpleAction,
    manage_connections_action: gio::SimpleAction,
    connect_action: gio::SimpleAction,
    disconnect_action: gio::SimpleAction,
    connection_info_action: gio::SimpleAction,
    no_reports_open_action: gio::SimpleAction,
    activate_window_action: gio::SimpleAction,
    file_menu: gio::Menu,
    view_menu: gio::Menu,
    window_menu: gio::Menu,
    edit_menu: gio::Menu,
    /// What the menu models were last built from. They are only rebuilt when it changes,
    /// because replacing a menu model closes any menu or submenu the user has open.
    menu_signature: std::cell::RefCell<String>,
}

/// Defines the messages consumed by the menu bar component itself.
#[derive(Debug)]
pub(crate) enum MenuBarInput {
    /// Replaces the menu state with the latest shell snapshot.
    SyncState(MenuBarState),
    /// Reports a command activation from any regular menu item.
    TriggerCommand(ShellCommand),
    /// Toggles the main toolbar visibility request.
    ToggleMainToolbar,
    /// Toggles the table minimap visibility request.
    ToggleTableMinimap,
    /// Switches the active report into one explicit renderer.
    SetReportLayout(ReportLayout),
    /// Activates one of the loaded reports from the Window menu.
    ActivateWindow(u64),
}

/// Reports menu-level events back to the shell.
#[derive(Clone, Debug)]
pub(crate) enum MenuBarOutput {
    /// Requests a new main toolbar visibility value.
    SetMainToolbarVisible(bool),
    /// Requests a new table minimap visibility value.
    SetTableMinimapVisible(bool),
    /// Reports a non-toggle shell command.
    Command(ShellCommand),
}

#[relm4::component(pub(crate))]
impl SimpleComponent for MenuBarComponent {
    type Init = MenuBarState;
    type Input = MenuBarInput;
    type Output = MenuBarOutput;

    view! {
        #[root]
        root = gtk::Box {
            set_orientation: gtk::Orientation::Vertical,
        }
    }

    /// Builds the menu bar action group and attaches it to the popover menu widget.
    fn init(
        state: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let file_menu = build_file_menu(state.active_view_capabilities);
        let view_menu = build_view_menu(
            state.active_view_capabilities,
            matches!(state.active_report_layout, Some(ReportLayout::Page)),
        );
        let window_menu = build_window_menu();
        let edit_menu = build_edit_menu(state.active_view_capabilities);
        let menu_bar = gtk::PopoverMenuBar::from_model(Some(&build_menu_model(
            &file_menu,
            &view_menu,
            &window_menu,
            &edit_menu,
        )));
        let action_group = gio::SimpleActionGroup::new();

        install_command_action(
            &action_group,
            "new",
            sender.input_sender(),
            ShellCommand::New,
        );
        install_command_action(
            &action_group,
            "open",
            sender.input_sender(),
            ShellCommand::Open,
        );
        install_command_action(
            &action_group,
            "import",
            sender.input_sender(),
            ShellCommand::Import,
        );
        let close_action = install_command_action(
            &action_group,
            "close",
            sender.input_sender(),
            ShellCommand::Close,
        );
        let save_action = install_command_action(
            &action_group,
            "save",
            sender.input_sender(),
            ShellCommand::Save,
        );
        let save_as_action = install_command_action(
            &action_group,
            "save-as",
            sender.input_sender(),
            ShellCommand::SaveAs,
        );
        let export_action = install_command_action(
            &action_group,
            "export",
            sender.input_sender(),
            ShellCommand::Export,
        );
        let print_action = install_command_action(
            &action_group,
            "print",
            sender.input_sender(),
            ShellCommand::Print,
        );
        install_command_action(
            &action_group,
            "exit",
            sender.input_sender(),
            ShellCommand::Exit,
        );
        let undo_action = install_command_action(
            &action_group,
            "undo",
            sender.input_sender(),
            ShellCommand::Undo,
        );
        let redo_action = install_command_action(
            &action_group,
            "redo",
            sender.input_sender(),
            ShellCommand::Redo,
        );
        let cut_action = install_command_action(
            &action_group,
            "cut",
            sender.input_sender(),
            ShellCommand::Cut,
        );
        let copy_action = install_command_action(
            &action_group,
            "copy",
            sender.input_sender(),
            ShellCommand::Copy,
        );
        let copy_with_formatting_action = install_command_action(
            &action_group,
            "copy-with-formatting",
            sender.input_sender(),
            ShellCommand::CopyWithFormatting,
        );
        let copy_raw_values_action = install_command_action(
            &action_group,
            "copy-raw-values",
            sender.input_sender(),
            ShellCommand::CopyRawValues,
        );
        let paste_action = install_command_action(
            &action_group,
            "paste",
            sender.input_sender(),
            ShellCommand::Paste,
        );
        let find_action = install_command_action(
            &action_group,
            "find",
            sender.input_sender(),
            ShellCommand::Find,
        );
        install_command_action(
            &action_group,
            "preferences",
            sender.input_sender(),
            ShellCommand::Preferences,
        );
        let table_layout_input_sender = sender.input_sender().clone();
        let table_layout_action = gio::SimpleAction::new_stateful(
            "table-layout",
            None,
            &matches!(state.active_report_layout, Some(ReportLayout::Table)).to_variant(),
        );
        table_layout_action.connect_activate(move |_, _| {
            table_layout_input_sender.emit(MenuBarInput::SetReportLayout(ReportLayout::Table));
        });
        action_group.add_action(&table_layout_action);

        let page_layout_input_sender = sender.input_sender().clone();
        let page_layout_action = gio::SimpleAction::new_stateful(
            "page-layout",
            None,
            &matches!(state.active_report_layout, Some(ReportLayout::Page)).to_variant(),
        );
        page_layout_action.connect_activate(move |_, _| {
            page_layout_input_sender.emit(MenuBarInput::SetReportLayout(ReportLayout::Page));
        });
        action_group.add_action(&page_layout_action);
        let edit_query_action = install_command_action(
            &action_group,
            "edit-query",
            sender.input_sender(),
            ShellCommand::EditQuery,
        );
        let refresh_data_action = install_command_action(
            &action_group,
            "refresh-data",
            sender.input_sender(),
            ShellCommand::RefreshData,
        );
        let manage_prompts_action = install_command_action(
            &action_group,
            "manage-prompts",
            sender.input_sender(),
            ShellCommand::ManagePrompts,
        );
        let report_attachments_action = install_command_action(
            &action_group,
            "report-attachments",
            sender.input_sender(),
            ShellCommand::ReportAttachments,
        );
        let manage_templates_action = install_command_action(
            &action_group,
            "manage-templates",
            sender.input_sender(),
            ShellCommand::ManageTemplates,
        );
        let show_prompt_action = install_command_action(
            &action_group,
            "show-prompt",
            sender.input_sender(),
            ShellCommand::ShowPrompt,
        );
        let manage_connections_action = install_command_action(
            &action_group,
            "manage-connections",
            sender.input_sender(),
            ShellCommand::ManageConnections,
        );
        install_command_action(
            &action_group,
            "manage-schedules",
            sender.input_sender(),
            ShellCommand::ManageSchedules,
        );
        let connect_action = install_command_action(
            &action_group,
            "connect",
            sender.input_sender(),
            ShellCommand::Connect,
        );
        let disconnect_action = install_command_action(
            &action_group,
            "disconnect",
            sender.input_sender(),
            ShellCommand::Disconnect,
        );
        let connection_info_action = install_command_action(
            &action_group,
            "connection-info",
            sender.input_sender(),
            ShellCommand::ConnectionInfo,
        );
        install_command_action(
            &action_group,
            "manual",
            sender.input_sender(),
            ShellCommand::Manual,
        );
        install_command_action(
            &action_group,
            "keyboard-shortcuts",
            sender.input_sender(),
            ShellCommand::KeyboardShortcuts,
        );
        install_command_action(
            &action_group,
            "about",
            sender.input_sender(),
            ShellCommand::About,
        );

        let no_reports_open_action = gio::SimpleAction::new("no-reports-open", None);
        no_reports_open_action.set_enabled(false);
        action_group.add_action(&no_reports_open_action);

        let activate_window_action =
            install_activate_window_action(&action_group, sender.input_sender());

        let show_main_input_sender = sender.input_sender().clone();
        let show_main_toolbar_action = gio::SimpleAction::new_stateful(
            "show-main-toolbar",
            None,
            &state.show_main_toolbar.to_variant(),
        );
        show_main_toolbar_action.connect_activate(move |_, _| {
            show_main_input_sender.emit(MenuBarInput::ToggleMainToolbar);
        });
        action_group.add_action(&show_main_toolbar_action);

        let show_minimap_input_sender = sender.input_sender().clone();
        let show_table_minimap_action = gio::SimpleAction::new_stateful(
            "show-table-minimap",
            None,
            &state.show_table_minimap.to_variant(),
        );
        show_table_minimap_action.connect_activate(move |_, _| {
            show_minimap_input_sender.emit(MenuBarInput::ToggleTableMinimap);
        });
        action_group.add_action(&show_table_minimap_action);

        // Page-layout viewer options live in the viewer module; the menu just flips them.
        let options = crate::ui::workspace::page_layout::renderer::grid_viewer::view_options();
        let continuous_action = gio::SimpleAction::new_stateful(
            "page-continuous",
            None,
            &(!options.single).to_variant(),
        );
        let single_action =
            gio::SimpleAction::new_stateful("page-single", None, &options.single.to_variant());
        let minimap_action =
            gio::SimpleAction::new_stateful("page-minimap", None, &options.minimap.to_variant());
        {
            let (continuous, single) = (continuous_action.clone(), single_action.clone());
            continuous_action.connect_activate(move |_, _| {
                crate::ui::workspace::page_layout::renderer::grid_viewer::set_view_options(|o| {
                    o.single = false
                });
                continuous.set_state(&true.to_variant());
                single.set_state(&false.to_variant());
            });
        }
        {
            let (continuous, single) = (continuous_action.clone(), single_action.clone());
            single_action.connect_activate(move |_, _| {
                crate::ui::workspace::page_layout::renderer::grid_viewer::set_view_options(|o| {
                    o.single = true
                });
                continuous.set_state(&false.to_variant());
                single.set_state(&true.to_variant());
            });
        }
        {
            let minimap = minimap_action.clone();
            minimap_action.connect_activate(move |_, _| {
                let show =
                    !crate::ui::workspace::page_layout::renderer::grid_viewer::view_options()
                        .minimap;
                crate::ui::workspace::page_layout::renderer::grid_viewer::set_view_options(|o| {
                    o.minimap = show
                });
                minimap.set_state(&show.to_variant());
            });
        }
        let freeze_action = gio::SimpleAction::new_stateful(
            "freeze-headers",
            None,
            &crate::ui::workspace::table::freeze_header().to_variant(),
        );
        {
            let freeze = freeze_action.clone();
            let input_sender = sender.input_sender().clone();
            freeze_action.connect_activate(move |_, _| {
                let enabled = !crate::ui::workspace::table::freeze_header();
                crate::ui::workspace::table::set_freeze_header(enabled);
                freeze.set_state(&enabled.to_variant());
                // The choice is a saved setting.
                input_sender.emit(MenuBarInput::TriggerCommand(ShellCommand::SetFreezeHeader(
                    enabled,
                )));
            });
        }
        action_group.add_action(&freeze_action);
        let row_numbers_action = gio::SimpleAction::new_stateful(
            "show-row-numbers",
            None,
            &crate::ui::workspace::table::show_row_numbers().to_variant(),
        );
        {
            let row_numbers = row_numbers_action.clone();
            let input_sender = sender.input_sender().clone();
            row_numbers_action.connect_activate(move |_, _| {
                let enabled = !crate::ui::workspace::table::show_row_numbers();
                crate::ui::workspace::table::set_show_row_numbers(enabled);
                row_numbers.set_state(&enabled.to_variant());
                // The choice is a saved setting.
                input_sender.emit(MenuBarInput::TriggerCommand(
                    ShellCommand::SetShowRowNumbers(enabled),
                ));
            });
        }
        action_group.add_action(&row_numbers_action);
        action_group.add_action(&continuous_action);
        action_group.add_action(&single_action);
        action_group.add_action(&minimap_action);

        root.insert_action_group("menu", Some(&action_group));
        let action_group_for_window = action_group.clone();
        menu_bar.connect_map(move |widget| {
            /*
             * Menu mnemonics work through the widget hierarchy, but global
             * accelerators resolve more reliably when the action group is also
             * attached at the application-window level.
             */
            if let Some(window) = widget.root().and_downcast::<gtk::ApplicationWindow>() {
                window.insert_action_group("menu", Some(&action_group_for_window));
            }
        });
        menu_bar.set_hexpand(true);
        root.append(&menu_bar);

        let model = MenuBarComponent {
            state,
            show_main_toolbar_action,
            show_table_minimap_action,
            close_action,
            save_action,
            save_as_action,
            export_action,
            print_action,
            undo_action,
            redo_action,
            cut_action,
            copy_action,
            copy_with_formatting_action,
            copy_raw_values_action,
            paste_action,
            find_action,
            table_layout_action,
            page_layout_action,
            edit_query_action,
            refresh_data_action,
            manage_prompts_action,
            report_attachments_action,
            manage_templates_action,
            show_prompt_action,
            manage_connections_action,
            connect_action,
            disconnect_action,
            connection_info_action,
            no_reports_open_action,
            activate_window_action,
            file_menu,
            view_menu,
            window_menu,
            edit_menu,
            menu_signature: std::cell::RefCell::new(String::new()),
        };
        let widgets = view_output!();
        model.refresh_stateful_actions();

        ComponentParts { model, widgets }
    }

    /// Converts action activations into structured shell events and keeps checkmarks in sync.
    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        match message {
            MenuBarInput::SyncState(state) => {
                self.state = state;
            }
            MenuBarInput::TriggerCommand(command) => {
                sender
                    .output(MenuBarOutput::Command(command))
                    .expect("shell component should stay alive for menu lifetime");
            }
            MenuBarInput::ToggleMainToolbar => {
                self.state.show_main_toolbar = !self.state.show_main_toolbar;
                sender
                    .output(MenuBarOutput::SetMainToolbarVisible(
                        self.state.show_main_toolbar,
                    ))
                    .expect("shell component should stay alive for menu lifetime");
            }
            MenuBarInput::ToggleTableMinimap => {
                self.state.show_table_minimap = !self.state.show_table_minimap;
                sender
                    .output(MenuBarOutput::SetTableMinimapVisible(
                        self.state.show_table_minimap,
                    ))
                    .expect("shell component should stay alive for menu lifetime");
            }
            MenuBarInput::SetReportLayout(layout) => {
                sender
                    .output(MenuBarOutput::Command(ShellCommand::SetReportLayout(
                        layout,
                    )))
                    .expect("shell component should stay alive for menu lifetime");
            }
            MenuBarInput::ActivateWindow(report_id) => {
                sender
                    .output(MenuBarOutput::Command(ShellCommand::ActivateWindow(
                        report_id,
                    )))
                    .expect("shell component should stay alive for menu lifetime");
            }
        }

        self.refresh_stateful_actions();
    }
}

impl MenuBarComponent {
    /// Applies the latest menu state to the backing actions.
    fn refresh_stateful_actions(&self) {
        /*
         * PopoverMenuBar renders checkmarks from the action state instead of
         * from component fields, so the actions must be updated whenever shell
         * state changes.
         */
        self.show_main_toolbar_action
            .set_state(&self.state.show_main_toolbar.to_variant());
        self.show_table_minimap_action
            .set_state(&self.state.show_table_minimap.to_variant());
        self.table_layout_action.set_state(
            &matches!(self.state.active_report_layout, Some(ReportLayout::Table)).to_variant(),
        );
        self.page_layout_action.set_state(
            &matches!(self.state.active_report_layout, Some(ReportLayout::Page)).to_variant(),
        );

        self.close_action.set_enabled(self.state.has_loaded_report);
        self.save_action.set_enabled(self.state.has_loaded_report);
        self.save_as_action
            .set_enabled(self.state.has_loaded_report);
        self.export_action
            .set_enabled(self.state.active_report_can_export);
        self.print_action
            .set_enabled(self.state.active_view_actions.can_print);
        self.undo_action
            .set_enabled(self.state.active_view_actions.can_undo);
        self.redo_action
            .set_enabled(self.state.active_view_actions.can_redo);
        self.cut_action
            .set_enabled(self.state.active_view_actions.can_cut);
        self.copy_action
            .set_enabled(self.state.active_view_actions.can_copy);
        self.copy_with_formatting_action
            .set_enabled(self.state.active_view_actions.can_copy_with_formatting);
        self.copy_raw_values_action
            .set_enabled(self.state.active_view_actions.can_copy_with_formatting);
        self.paste_action
            .set_enabled(self.state.active_view_actions.can_paste);
        self.find_action
            .set_enabled(self.state.active_view_actions.can_find);
        self.show_table_minimap_action
            .set_enabled(self.state.active_view_capabilities.supports_minimap);
        self.table_layout_action
            .set_enabled(self.state.has_loaded_report);
        self.page_layout_action
            .set_enabled(self.state.has_loaded_report);
        self.edit_query_action
            .set_enabled(self.state.has_loaded_report);
        self.refresh_data_action
            .set_enabled(self.state.has_loaded_report);
        self.manage_prompts_action
            .set_enabled(self.state.has_loaded_report);
        self.report_attachments_action
            .set_enabled(self.state.has_loaded_report);
        self.show_prompt_action
            .set_enabled(self.state.active_report_uses_prompts);
        self.manage_connections_action.set_enabled(true);
        // The templates do not belong to a report, so they can be managed without one.
        self.manage_templates_action.set_enabled(true);

        /*
         * Connection-dependent commands should be visibly unavailable before a
         * session is established so users do not invoke no-op placeholders that
         * only make sense with connection context.
         */
        self.connect_action.set_enabled(
            self.state.active_connection_exists && !self.state.active_connection_connected,
        );
        self.disconnect_action
            .set_enabled(self.state.active_connection_connected);
        self.connection_info_action
            .set_enabled(self.state.active_connection_exists);

        self.no_reports_open_action.set_enabled(false);
        self.activate_window_action
            .set_enabled(self.state.has_loaded_report);
        // Every shell state sync lands here, including ones that change nothing the menus
        // show. Rebuilding then would close the menu the user is looking at.
        let is_page_layout = matches!(self.state.active_report_layout, Some(ReportLayout::Page));
        let signature = format!(
            "{:?}|{}|{:?}|{:?}",
            self.state.active_view_capabilities, is_page_layout, self.state.open_reports, self.state.active_report_id
        );
        if *self.menu_signature.borrow() == signature {
            return;
        }
        *self.menu_signature.borrow_mut() = signature;
        rebuild_file_menu(&self.file_menu, self.state.active_view_capabilities);
        rebuild_view_menu(
            &self.view_menu,
            self.state.active_view_capabilities,
            matches!(self.state.active_report_layout, Some(ReportLayout::Page)),
        );
        rebuild_window_menu(
            &self.window_menu,
            &self.state.open_reports,
            self.state.active_report_id,
        );
        rebuild_edit_menu(&self.edit_menu, self.state.active_view_capabilities);
    }
}

/// Creates a regular menu action that forwards to the Relm4 message loop.
fn install_command_action(
    action_group: &gio::SimpleActionGroup,
    action_name: &str,
    input_sender: &relm4::Sender<MenuBarInput>,
    command: ShellCommand,
) -> gio::SimpleAction {
    let action = gio::SimpleAction::new(action_name, None);
    let input_sender = input_sender.clone();
    action.connect_activate(move |_, _| {
        input_sender.emit(MenuBarInput::TriggerCommand(command.clone()));
    });
    action_group.add_action(&action);
    action
}

/// Creates the parameterized action used by the Window menu entries.
fn install_activate_window_action(
    action_group: &gio::SimpleActionGroup,
    input_sender: &relm4::Sender<MenuBarInput>,
) -> gio::SimpleAction {
    let action = gio::SimpleAction::new("activate-window", Some(&String::static_variant_type()));
    let input_sender = input_sender.clone();
    action.connect_activate(move |_, parameter| {
        /*
         * The Window menu is rebuilt directly from in-memory state, so parsing
         * should only fail if the menu item payload and state model drift apart.
         */
        let Some(report_id_text) = parameter.and_then(|value| value.str()) else {
            return;
        };
        let Ok(report_id) = report_id_text.parse::<u64>() else {
            return;
        };
        input_sender.emit(MenuBarInput::ActivateWindow(report_id));
    });
    action_group.add_action(&action);
    action
}

/// Builds the menu model used by the popover menu bar.
fn build_menu_model(
    file_menu: &gio::Menu,
    view_menu: &gio::Menu,
    window_menu: &gio::Menu,
    edit_menu: &gio::Menu,
) -> gio::Menu {
    let root = gio::Menu::new();
    let report_menu = build_report_menu();
    let connection_menu = build_database_menu();
    let help_menu = build_help_menu();
    root.append_submenu(Some("_File"), file_menu);
    root.append_submenu(Some("_Edit"), edit_menu);
    root.append_submenu(Some("_View"), view_menu);
    root.append_submenu(Some("_Report"), &report_menu);
    root.append_submenu(Some("_Connection"), &connection_menu);
    let schedule_menu = gio::Menu::new();
    append_menu_action(&schedule_menu, "_Scheduled Jobs", "menu.manage-schedules");
    root.append_submenu(Some("_Schedule"), &schedule_menu);
    root.append_submenu(Some("_Window"), window_menu);
    root.append_submenu(Some("_Help"), &help_menu);
    root
}

/// Builds the File menu for document lifecycle commands.
fn build_file_menu(capabilities: ReportViewCapabilities) -> gio::Menu {
    let menu = gio::Menu::new();
    populate_file_menu(&menu, capabilities);
    menu
}

/// Populates the File menu for the active renderer.
fn populate_file_menu(menu: &gio::Menu, capabilities: ReportViewCapabilities) {
    append_menu_action_with_accel(&menu, "_New", "menu.new", "<Primary>n");
    append_menu_action_with_accel(&menu, "_Open", "menu.open", "<Primary>o");
    append_menu_action(&menu, "_Import", "menu.import");
    append_menu_action_with_accel(&menu, "_Close", "menu.close", "<Primary>w");
    let section = gio::Menu::new();
    menu.append_section(None, &section);
    append_menu_action_with_accel(&menu, "_Save", "menu.save", "<Primary>s");
    append_menu_action_with_accel(&menu, "Save _As", "menu.save-as", "<Primary><Shift>s");
    append_menu_action_with_accel(&menu, "_Export", "menu.export", "<Primary>e");
    if capabilities.supports_print {
        let section = gio::Menu::new();
        menu.append_section(None, &section);
        append_menu_action_with_accel(&menu, "_Print", "menu.print", "<Primary>p");
    }
    let section = gio::Menu::new();
    menu.append_section(None, &section);
    append_menu_action(&menu, "E_xit", "menu.exit");
}

/// Rebuilds the File menu when the active renderer changes command availability.
fn rebuild_file_menu(file_menu: &gio::Menu, capabilities: ReportViewCapabilities) {
    file_menu.remove_all();
    populate_file_menu(file_menu, capabilities);
}

/// Builds the Edit menu for editor and clipboard commands.
fn build_edit_menu(capabilities: ReportViewCapabilities) -> gio::Menu {
    let menu = gio::Menu::new();
    populate_edit_menu(&menu, capabilities);
    menu
}

/// Populates the Edit menu for the active renderer.
fn populate_edit_menu(menu: &gio::Menu, capabilities: ReportViewCapabilities) {
    if capabilities.supports_formatting {
        append_menu_action_with_accel(&menu, "_Undo", "menu.undo", "<Primary>z");
        append_menu_action_with_accel(&menu, "_Redo", "menu.redo", "<Primary><Shift>z");
        let section = gio::Menu::new();
        menu.append_section(None, &section);
    }
    if capabilities.supports_cut {
        append_menu_action_with_accel(&menu, "Cu_t", "menu.cut", "<Primary>x");
    }
    if capabilities.supports_copy {
        append_menu_action_with_accel(&menu, "_Copy", "menu.copy", "<Primary>c");
    }
    if capabilities.supports_copy_with_formatting {
        // Plain Copy writes the values as shown; these write the values keeping the table's
        // shape, formatted or raw.
        let copy_as = gio::Menu::new();
        append_menu_action_with_accel(&copy_as, "With _Formatting", "menu.copy-with-formatting", "<Primary><Shift>c");
        copy_as.append(Some("_Raw Values"), Some("menu.copy-raw-values"));
        menu.append_submenu(Some("Copy _As"), &copy_as);
    }
    if capabilities.supports_paste {
        append_menu_action_with_accel(&menu, "_Paste", "menu.paste", "<Primary>v");
    }
    if capabilities.supports_find {
        let section = gio::Menu::new();
        menu.append_section(None, &section);
        append_menu_action_with_accel(&menu, "_Find", "menu.find", "<Primary>f");
    }
    let section = gio::Menu::new();
    menu.append_section(None, &section);
    append_menu_action_with_accel(&menu, "_Preferences", "menu.preferences", "<Primary>comma");
}

/// Rebuilds the Edit menu when the active renderer changes command availability.
fn rebuild_edit_menu(edit_menu: &gio::Menu, capabilities: ReportViewCapabilities) {
    edit_menu.remove_all();
    populate_edit_menu(edit_menu, capabilities);
}

/// Builds the View menu including layout visibility toggles.
fn build_view_menu(capabilities: ReportViewCapabilities, is_page_layout: bool) -> gio::Menu {
    let menu = gio::Menu::new();
    populate_view_menu(&menu, capabilities, is_page_layout);
    menu
}

/// Populates the View menu based on the active renderer capabilities.
fn populate_view_menu(
    menu: &gio::Menu,
    capabilities: ReportViewCapabilities,
    is_page_layout: bool,
) {
    let layouts = gio::Menu::new();
    append_menu_radio_with_accel(&layouts, "_Table Layout", "menu.table-layout", "<Alt>1");
    append_menu_radio_with_accel(&layouts, "_Page Layout", "menu.page-layout", "<Alt>2");
    menu.append_section(None, &layouts);
    let options = gio::Menu::new();
    if capabilities.supports_minimap {
        append_menu_toggle(&options, "Show _Minimap", "menu.show-table-minimap");
    }
    if !is_page_layout {
        append_menu_toggle(&options, "Freeze _Headers", "menu.freeze-headers");
        append_menu_toggle(&options, "Show _Row Numbers", "menu.show-row-numbers");
    }
    if is_page_layout {
        // How the page set viewer lays its pages out.
        let page_layout = gio::Menu::new();
        append_menu_radio(&page_layout, "_Continuous", "menu.page-continuous");
        append_menu_radio(&page_layout, "_Single Page", "menu.page-single");
        options.append_submenu(Some("_Layout"), &page_layout);
        append_menu_toggle(&options, "Show Page _Minimap", "menu.page-minimap");
    }
    menu.append_section(None, &options);
}

/// Rebuilds the View menu when renderer-specific commands change.
fn rebuild_view_menu(
    view_menu: &gio::Menu,
    capabilities: ReportViewCapabilities,
    is_page_layout: bool,
) {
    view_menu.remove_all();
    populate_view_menu(view_menu, capabilities, is_page_layout);
}

/// Builds the Report menu for report-specific commands.
fn build_report_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    append_menu_action_with_accel(&menu, "_Close", "menu.close", "<Primary>w");
    let section = gio::Menu::new();
    menu.append_section(None, &section);
    append_menu_action_with_accel(
        &menu,
        "Edit _Report",
        "menu.edit-query",
        "<Primary><Shift>e",
    );
    append_menu_action(&menu, "Manage _Prompts", "menu.manage-prompts");
    append_menu_action(&menu, "Report _Attachments…", "menu.report-attachments");
    append_menu_action_with_accel(
        &menu,
        "Show _Prompt",
        "menu.show-prompt",
        "<Primary><Shift>p",
    );
    append_menu_action_with_accel(&menu, "_Refresh", "menu.refresh-data", "F5");
    let templates = gio::Menu::new();
    append_menu_action(&templates, "Manage _Templates", "menu.manage-templates");
    menu.append_section(None, &templates);
    menu
}

/// Builds the Connection menu for connection-related commands.
fn build_database_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    append_menu_action(&menu, "_Manage Connections", "menu.manage-connections");
    let section = gio::Menu::new();
    menu.append_section(None, &section);
    append_menu_action(&menu, "_Connect", "menu.connect");
    append_menu_action(&menu, "_Disconnect", "menu.disconnect");
    append_menu_action(&menu, "Connection _Info", "menu.connection-info");
    menu
}

/// Builds the Window menu model that will later be rebuilt from report state.
fn build_window_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    append_menu_action(&menu, "No reports open", "menu.no-reports-open");
    menu
}

/// Rebuilds the Window menu to match the current report list.
fn rebuild_window_menu(
    menu: &gio::Menu,
    open_reports: &[OpenReportMenuEntry],
    active_report_id: Option<u64>,
) {
    menu.remove_all();

    if open_reports.is_empty() {
        append_menu_action(&menu, "No reports open", "menu.no-reports-open");
        return;
    }

    for report in open_reports {
        let label = if Some(report.id) == active_report_id {
            format!("• {}", report.title)
        } else {
            report.title.clone()
        };
        let item = gio::MenuItem::new(Some(&label), None);
        item.set_action_and_target_value(
            Some("menu.activate-window"),
            Some(&report.id.to_string().to_variant()),
        );
        menu.append_item(&item);
    }
}

/// Builds the Help menu for documentation and app metadata commands.
fn build_help_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    append_menu_action(&menu, "_Manual", "menu.manual");
    append_menu_action(&menu, "_Keyboard Shortcuts", "menu.keyboard-shortcuts");
    let section = gio::Menu::new();
    menu.append_section(None, &section);
    append_menu_action_with_accel(&menu, "_About Akhsia", "menu.about", "F1");
    menu
}

/// Appends a normal action item to a menu model.
fn append_menu_action(menu: &gio::Menu, label: &str, detailed_action: &str) {
    menu.append(Some(label), Some(detailed_action));
}

/// Appends a normal action item plus the visible accelerator label shown in GTK menus.
fn append_menu_action_with_accel(
    menu: &gio::Menu,
    label: &str,
    detailed_action: &str,
    accel: &str,
) {
    let item = gio::MenuItem::new(Some(label), Some(detailed_action));
    item.set_attribute_value("accel", Some(&glib::Variant::from(accel)));
    menu.append_item(&item);
}

/// Appends a checkmark toggle item to a menu model.
fn append_menu_toggle(menu: &gio::Menu, label: &str, detailed_action: &str) {
    let item = gio::MenuItem::new(Some(label), Some(detailed_action));
    item.set_attribute_value("toggle-type", Some(&glib::Variant::from("checkmark")));
    menu.append_item(&item);
}

/// Appends a radio-style toggle item plus the visible accelerator label shown in GTK menus.
fn append_menu_radio_with_accel(menu: &gio::Menu, label: &str, detailed_action: &str, accel: &str) {
    let item = gio::MenuItem::new(Some(label), Some(detailed_action));
    item.set_attribute_value("toggle-type", Some(&glib::Variant::from("radio")));
    item.set_attribute_value("accel", Some(&glib::Variant::from(accel)));
    menu.append_item(&item);
}

/// Appends a radio-style toggle item to a menu model.
fn append_menu_radio(menu: &gio::Menu, label: &str, detailed_action: &str) {
    let item = gio::MenuItem::new(Some(label), Some(detailed_action));
    item.set_attribute_value("toggle-type", Some(&glib::Variant::from("radio")));
    menu.append_item(&item);
}
