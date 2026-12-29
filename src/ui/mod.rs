mod about_window;
pub(crate) mod assistant;
pub(crate) mod analytics_prompt;
pub(crate) mod blueprint;
mod blueprint_smoke_test;
pub(crate) mod color_picker;
pub(crate) mod confirmation_dialog;
pub(super) mod connection_test;
mod desktop_integration;
pub(crate) mod dialog_header;
#[cfg(test)]
mod dialog_header_shots;
mod error_dialog;
pub(crate) mod date_picker;
pub(crate) mod file_folders;
mod focus;
mod font_selector;
pub(crate) mod shortcuts_dialog;
pub(crate) mod date_format_reference;
pub(crate) mod duration_format_reference;
pub(crate) mod number_format_reference;
pub(crate) mod reference_window;
pub(crate) mod format_preferences;
mod font_style_widget;
pub(crate) mod icon_dialog;
mod main_toolbar;
pub(crate) mod toolbar_dividers;
mod manage_connections;
mod manage_prompts;
mod report_attachments_window;
mod menu_bar;
pub(crate) mod missing_connection_dialog;
mod new_report_dialog;
pub(crate) mod notifications;
mod preferences_search;
mod preferences_window;
mod prompt_editor;
mod prompt_runner;
mod report_editor;
mod scheduler_editor;
pub(crate) mod scheduler_window;
mod shell;
pub(crate) mod sql_check_memo;
mod sql_argument_hint;
mod sql_names_hint;
mod sql_suggestions;
mod status_bar;
pub(crate) mod tab_strip;
pub(crate) mod column_layout;
pub(crate) mod template_editor_window;
pub(crate) mod templates_window;
pub(crate) mod undrawn_widgets_dialog;
pub(crate) mod unsaved_changes_dialog;
pub(crate) mod version_mismatch_dialog;
pub(crate) mod workspace;

use crate::state::ReportLayout;

pub(crate) use about_window::{AKHSIA_WEBSITE_URL, open_manual, show_about_window};
pub(crate) use blueprint::manage_connections::odbc_connection_editor::main_panel_odbc_keywords;
pub(crate) use blueprint::manage_connections::odbc_connection_editor::{ConnectionFieldChoice, connection_field_choices, installed_odbc_drivers};
pub(crate) use manage_connections::connection_windows_open;
pub(crate) use desktop_integration::show_desktop_integration_prompt;
pub(crate) use error_dialog::{ERROR_DIALOG_STYLE_CLASS, install_error_dialog_css};
pub(crate) use main_toolbar::{MainToolbarComponent, MainToolbarInput};
pub(crate) use manage_connections::{show_edit_connection_window, show_manage_connections_window};
pub(crate) use menu_bar::{MenuBarComponent, MenuBarInput, MenuBarOutput, MenuBarState};
#[cfg(test)]
pub(crate) use new_report_dialog::compute_report_editor_query_diff;
pub(crate) use new_report_dialog::{
    EditReportDraft, NewReportDraft, ReportDialogInitialTab, ReportEditorQueryDiffV2,
    apply_editor_style_scheme, query_parts_from_rendered_text, show_edit_query_dialog_at_tab,
    show_imported_report_dialog, show_new_report_dialog, sql_execution_review_reasons,
    unsafe_sql_statement_names,
};
pub(crate) use preferences_window::{request_highlight as request_preferences_highlight, request_section as request_preferences_section, show_preferences_window};
pub(crate) use prompt_runner::show_prompt_runner_window;
pub(crate) use shell::{ShellComponent, ShellInput, ShellOutput};
pub(crate) use status_bar::{StatusBarComponent, StatusBarInput, StatusBarOutput};
pub(crate) use workspace::page_layout::common::layout_adapter::reconcile_query_page_sets;
pub(crate) use workspace::{
    ReportViewActionState, ReportViewCapabilities, WorkspaceHostComponent, WorkspaceInput,
    WorkspaceOutput, action_state_for_state, capabilities_for_state,
};

/// Identifies shell actions that are already wired in the UI even when they are still stubs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ShellCommand {
    New,
    Open,
    Import,
    Close,
    Save,
    SaveAs,
    Export,
    Print,
    Exit,
    Undo,
    Redo,
    Cut,
    Copy,
    CopyWithFormatting,
    CopyRawValues,
    Paste,
    Find,
    Preferences,
    EditQuery,
    EditQueryAtTab(ReportDialogInitialTab),
    RefreshData,
    ManageConnections,
    /// Opens the independent singleton scheduler and its pending queue.
    ManageSchedules,
    EditActiveConnection,
    ManagePrompts,
    /// Opens the template manager, which does not need a report.
    ManageTemplates,
    /// Shows the pictures the report holds, to view, add and delete them.
    ReportAttachments,
    ShowPrompt,
    Connect,
    Disconnect,
    ConnectionInfo,
    Manual,
    /// Opens the keyboard shortcuts dialog, which covers the whole app.
    KeyboardShortcuts,
    About,
    ActivateWindow(u64),
    SelectSchema(Option<String>),
    SetReportLayout(ReportLayout),
    /// Saves whether table headers stay in view while rows scroll.
    SetFreezeHeader(bool),
    SetShowRowNumbers(bool),
    /// Saves how the Manage Templates window lays its templates out.
    SetTemplateManagerLayout(crate::app_settings::TemplateManagerLayout),
    /// Saves the colors the color picker remembers: saved and recent colors, tab and color space.
    SetColorSettings(crate::app_settings::ColorSettings),
    CycleNextReport,
    CancelRefresh,
}
