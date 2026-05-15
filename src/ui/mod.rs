mod format_toolbar;
mod main_toolbar;
mod manage_connections;
mod manage_prompts;
mod menu_bar;
mod new_report_dialog;
mod prompt_editor;
mod shell;
mod status_bar;
mod workspace;

use crate::state::ReportLayout;

pub(crate) use format_toolbar::{FormatToolbarComponent, FormatToolbarInput};
pub(crate) use main_toolbar::MainToolbarComponent;
pub(crate) use manage_connections::show_manage_connections_window;
pub(crate) use manage_prompts::show_manage_prompts_window;
pub(crate) use menu_bar::{MenuBarComponent, MenuBarInput, MenuBarOutput, MenuBarState};
pub(crate) use new_report_dialog::{
    EditReportDraft, NewReportDraft, SqlCompletionMetadataProvider, show_edit_query_dialog,
    show_imported_report_dialog, show_new_report_dialog, unsafe_sql_statement_names,
};
pub(crate) use shell::{ShellComponent, ShellInput, ShellOutput};
pub(crate) use status_bar::{StatusBarComponent, StatusBarInput, StatusBarOutput};
pub(crate) use workspace::{WorkspaceHostComponent, WorkspaceInput, WorkspaceOutput};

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
    Paste,
    Find,
    Zoom,
    EditQuery,
    RefreshData,
    ManageConnections,
    ManagePrompts,
    Connect,
    Disconnect,
    ConnectionInfo,
    Manual,
    About,
    BoldText,
    ItalicText,
    UnderlineText,
    AlignLeft,
    AlignCenter,
    AlignRight,
    ZoomIn,
    ZoomOut,
    ApplyZoomPercent(String),
    ActivateWindow(u64),
    SelectConnection(Option<String>),
    SetReportLayout(ReportLayout),
    CycleNextReport,
    CancelRefresh,
}
