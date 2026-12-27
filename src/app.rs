use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::thread;
use std::time::Duration;

use directories::BaseDirs;
use relm4::gtk;
use relm4::gtk::gdk;
use relm4::gtk::gio;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;
use relm4::prelude::*;
use sourceview5::prelude::*;

use crate::app_settings::{ExportDialogSettings, PreferenceStore, PreferenceValue};
use crate::appimage_desktop_integration::{
    install_desktop_integration, set_default_for_akh, should_offer_desktop_integration,
};
use crate::export::{
    csv::export_query_result_to_csv,
    dialog::{ExportRequest, show_export_options_dialog},
    xlsx::{XlsxWorksheetExport, export_query_results_to_xlsx},
};
use crate::i18n::trc;
use crate::import::{
    ImportWarning, ImportedReportDraft, PendingImport, fallback_title_from_path,
    safely_import_cognos_report_from_path,
};
use crate::prompt_validation::{
    PromptExecutionBlocker, validate_prompt_references, validate_report_prompts,
};
use crate::query_execution::{
    ConnectionManager, QueryExecutionBatchViewModelV1, QueryExecutionConnectionSectionV1,
    QueryExecutionConnectionStatusV1, QueryExecutionFailurePolicyV1, QueryExecutionQueryRowV1,
    QueryExecutionQueryStatusV1, ReportExecutionEvent, ReportExecutionUpdate,
    build_executable_query_for_query, initial_query_execution_order, refresh_query_execution_order,
};
use crate::report_storage::{
    PersistedReportPreview, import_report_with_version, normalize_report_path, save_report,
};
use crate::sql_names::{NamesRequest, SqlNames};
use crate::state::{
    AppState, ConnectionProfile, ConnectionRuntimeState, ExecutionErrorAction,
    ExecutionState, OpenReportState, QueryPart, QueryResult, QueryRunInputs, ReportAssetsV1, ReportAttachmentsV1,
    ReportDefinition, ReportLayout, ReportPrompt, ReportQuery, ReportSelection,
    CopyKind, next_select_all_target, selection_to_clipboard_text,
};
use crate::ui::reconcile_query_page_sets;
use crate::ui::workspace::page_layout::common::layout_adapter;
use crate::ui::workspace::page_layout::common::layout_adapter::page_layout_from_page_sets;
use crate::ui::workspace::page_layout::common::runtime::PageLayoutQueryRuntime;
use crate::ui::workspace::page_layout::renderer::report_preview;
use crate::ui::{
    EditReportDraft, NewReportDraft, ReportDialogInitialTab, ReportEditorQueryDiffV2, ShellCommand,
    ShellComponent, ShellInput, ShellOutput, action_state_for_state,
    blueprint::error_dialog::AkhErrorDialog, show_about_window, show_desktop_integration_prompt,
    show_edit_connection_window, show_edit_query_dialog_at_tab, show_imported_report_dialog,
    show_manage_connections_window, show_new_report_dialog, show_preferences_window,
    show_prompt_runner_window, unsafe_sql_statement_names,
};

/// Maximum number of worker events handled per GTK poll tick.
const MAX_EXECUTION_EVENTS_PER_POLL: usize = 8;
/// Poll interval used to pull background execution updates into GTK.
const EXECUTION_POLL_INTERVAL_MS: u64 = 16;
/// How long the progress of running queries is gathered before it is shown. A large result arrives in many pieces, and
/// showing each of them would keep the window too busy to answer clicks.
const PROGRESS_SHOWN_EVERY_MS: u64 = 100;
/// Short delay that lets GTK paint the refresh overlay before query work begins.
const EXECUTION_START_DELAY_MS: u64 = 250;
/// Amount of effective scroll movement needed before Ctrl-wheel changes zoom.

/// Returns a stable path used when deciding whether a report file is already open.
fn comparable_report_path(path: &Path) -> PathBuf {
    /*
     * Open dialogs usually return absolute paths, but loaded reports may have
     * been created from relative paths or paths passing through symlinks.
     * Canonicalizing both sides prevents duplicate workspace entries for the
     * same file while still falling back gracefully if the path cannot be read.
     */
    path.canonicalize()
        .unwrap_or_else(|_| normalize_report_path(path))
}

/// Returns the configured dialog folder, falling back to the user's home folder.
fn configured_dialog_dir(configured_path: Option<&str>) -> Option<PathBuf> {
    configured_path
        .and_then(|path| valid_directory_path(Path::new(path)))
        .or_else(user_home_dir)
}

/// Returns the folder Save As should start from for one report.
fn save_as_dialog_dir(
    report: &OpenReportState,
    configured_save_dir: Option<&str>,
) -> Option<PathBuf> {
    report
        .file_path()
        .and_then(Path::parent)
        .and_then(valid_directory_path)
        .or_else(|| configured_dialog_dir(configured_save_dir))
}

/// Returns the supplied path when it is an existing directory.
fn valid_directory_path(path: &Path) -> Option<PathBuf> {
    path.is_dir().then(|| path.to_path_buf())
}

/// Returns the current user's home directory for file chooser fallbacks.
fn user_home_dir() -> Option<PathBuf> {
    BaseDirs::new().map(|dirs| dirs.home_dir().to_path_buf())
}

/// Returns prompt variable names that are referenced by structured query parts.
fn used_prompt_names(report: &ReportDefinition) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    for part in report.all_query_parts() {
        if let QueryPart::Prompt { variable_name } = part
            && seen.insert(variable_name.clone())
        {
            names.push(variable_name.clone());
        }
    }
    names
}

/// Returns whether the report query references the reserved selected-schema token.
pub(crate) fn report_uses_selected_schema(report: &ReportDefinition) -> bool {
    selected_schema_query_name(report).is_some()
}

/// Returns the first query name that references the reserved selected-schema token.
fn selected_schema_query_name(report: &ReportDefinition) -> Option<String> {
    if report.queries.is_empty() {
        return report
            .query_parts
            .iter()
            .any(|part| matches!(part, QueryPart::SelectedSchema))
            .then(|| ReportDefinition::DEFAULT_QUERY_NAME.to_string());
    }

    report.queries.iter().find_map(|query| {
        query
            .query_parts
            .iter()
            .any(|part| matches!(part, QueryPart::SelectedSchema))
            .then(|| query.name.clone())
    })
}

/// Returns unique unsafe SQL statement names detected across every report query.
fn unsafe_statement_names_for_report(report: &ReportDefinition) -> Vec<String> {
    let mut unsafe_statements = Vec::new();
    for query in report_queries_for_review(report) {
        unsafe_statements.extend(unsafe_sql_statement_names(
            &query.sql_variant,
            &query.query_text,
        ));
    }
    unsafe_statements.sort();
    unsafe_statements.dedup();
    unsafe_statements
}

/// Returns query entries that should be used by review-only report checks.
fn report_queries_for_review(report: &ReportDefinition) -> Vec<ReportQuery> {
    if report.queries.is_empty() {
        return vec![ReportQuery::default_from_legacy(
            report.sql_variant.clone(),
            report.query_text.clone(),
            report.query_parts.clone(),
            report.connection_name.clone(),
        )];
    }

    report.queries.clone()
}

/// Builds the SQL text shown in unsafe-report warning dialogs.
fn report_sql_text_for_review(report: &ReportDefinition) -> String {
    let queries = report_queries_for_review(report);
    if queries.len() == 1 {
        return queries
            .first()
            .map(|query| query.query_text.clone())
            .unwrap_or_default();
    }

    queries
        .iter()
        .map(|query| {
            let query_name = if query.name.trim().is_empty() {
                ReportDefinition::DEFAULT_QUERY_NAME
            } else {
                query.name.trim()
            };
            format!("-- Query: {query_name}\n{}", query.query_text)
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Returns the connections the report's queries use that are not defined in app settings, each
/// once, in the order the queries first use them.
fn missing_connection_names_for_report(
    report: &ReportDefinition,
    connection_profiles: &[ConnectionProfile],
) -> Vec<String> {
    let mut missing: Vec<String> = Vec::new();
    for query in report_queries_for_review(report) {
        let Some(connection_name) = query.connection_name else {
            continue;
        };
        let defined = connection_profiles
            .iter()
            .any(|profile| profile.name == connection_name);
        if !defined && !missing.contains(&connection_name) {
            missing.push(connection_name);
        }
    }
    missing
}

/// Selects open sessions whose explicit access mode changed. Unopened profiles stay disconnected,
/// while edited open sessions reconnect using the updated definition, even if also renamed.
fn access_mode_reconnect_profiles(
    previous: &[ConnectionProfile],
    updated: &[ConnectionProfile],
    runtime_states: &HashMap<String, ConnectionRuntimeState>,
) -> Vec<ConnectionProfile> {
    updated
        .iter()
        .filter(|profile| {
            previous.iter().any(|old| {
                old.id == profile.id
                    && old.allow_writes != profile.allow_writes
                    && runtime_states
                        .get(&old.name)
                        .is_some_and(ConnectionRuntimeState::is_connected)
            })
        })
        .cloned()
        .collect()
}

/// Returns enabled schema names for the supplied connection profile.
fn enabled_schema_names(profile: &ConnectionProfile) -> Vec<String> {
    if !profile.supports_schemas {
        return Vec::new();
    }

    let mut names = profile
        .schemas
        .iter()
        .filter(|schema| schema.enabled)
        .map(|schema| schema.name.trim())
        .filter(|name| !name.is_empty())
        .fold(Vec::new(), |mut names, name| {
            if !names.iter().any(|existing: &String| existing == name) {
                names.push(name.to_string());
            }
            names
        });
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// Which queries a run is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunScope {
    /// Every query, for fresh data: a refresh, or a report that was just opened or created.
    All,
    /// Only the queries without a result for what they are now: after an edit, new prompt answers or another schema.
    Needed,
}

/// Returns the prompt answers that still fit after the report's prompts were edited. An answer goes when its prompt is
/// gone or now asks for something else; a new message or help text does not change what was answered.
fn prompt_answers_after_edit(
    answers: &HashMap<String, String>,
    old: &[ReportPrompt],
    new: &[ReportPrompt],
) -> HashMap<String, String> {
    answers
        .iter()
        .filter(|(name, _)| {
            let kind = |prompts: &[ReportPrompt]| {
                prompts.iter().find(|prompt| prompt.variable_name == **name).map(|prompt| prompt.data_type.clone())
            };
            kind(new).is_some_and(|new| Some(new) == kind(old))
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

/// Returns prompt definitions used by the query, preserving prompt-manager order.
pub(crate) fn used_prompts(report: &ReportDefinition) -> Vec<ReportPrompt> {
    let used_names = used_prompt_names(report)
        .into_iter()
        .collect::<HashSet<_>>();
    report
        .prompts
        .iter()
        .filter(|prompt| used_names.contains(&prompt.variable_name))
        .cloned()
        .collect()
}

/// Owns the top-level application state and shell controller.
pub(crate) struct AppModel {
    /// Retains process-owned services independently of auxiliary windows.
    services: Rc<crate::application_services::ApplicationServices>,
    /// Prevents repeated close events from opening duplicate scheduler exit prompts.
    scheduler_exit_pending: bool,
    state: AppState,
    shell: Controller<ShellComponent>,
    accelerators: AppAccelerators,
    connection_profiles: Rc<RefCell<Vec<crate::state::ConnectionProfile>>>,
    connection_manager: ConnectionManager,
    preference_store: PreferenceStore,
    /// Follows the size and state of the main window, to remember them.
    window_tracker: Rc<crate::window_state::Tracker>,
    /// The names of tables and columns that SQL editors suggest.
    sql_names: SqlNames,
    /// Connections that an open SQL editor asked for, whether or not a report uses them.
    editor_connections: HashSet<String>,
    next_connection_id: Rc<Cell<u64>>,
    next_report_id: u64,
    next_execution_token: u64,
    inflight_results: HashMap<(u64, u64, usize), QueryResult>,
    /// Whether progress of running queries is waiting to be shown.
    run_progress_waiting: bool,
    inflight_query_indices: HashMap<(u64, u64), usize>,
    pending_execution_batches: HashMap<(u64, u64, String), VecDeque<usize>>,
    /// Immutable approved payloads, removed when each query is dispatched or cancelled.
    approved_execution_queries: HashMap<(u64, u64, usize), crate::query_execution::ApprovedQuery>,
    /// Revokes requests even after they have moved out of the pending payload map.
    query_cancellations: HashMap<u64, Vec<crate::query_execution::QueryCancellation>>,
    /// Reports whose run the assistant started and that have not ended. Only these are cancelled when it is stopped.
    assistant_runs: std::collections::BTreeSet<u64>,
    pending_execution_connection_order: HashMap<(u64, u64), VecDeque<String>>,
    pending_save_flow: Option<PendingSaveFlow>,
    /// Reports whose user agreed to save widgets from a newer version in this version's format.
    newer_widget_save_confirmed: HashSet<u64>,
    /// Whether the question about saving widgets from a newer version is on screen.
    newer_widget_save_prompt_open: bool,
    /// A print or export the user agreed to even though some widgets cannot be drawn.
    undrawn_widgets_accepted: Option<ShellCommand>,
}

/// What continues once the user has agreed to save a report that holds widgets from a newer version.
#[derive(Clone, Debug)]
pub(crate) enum NewerWidgetSaveResume {
    /// A save to the report's own file.
    Save,
    /// A save to the path chosen in Save As.
    SaveAs(PathBuf),
    /// The saves that come before closing a report or the application.
    SaveFlow,
}

mod assistant_access;

/// Describes the application-level messages received from child components.
#[derive(Debug)]
pub(crate) enum AppInput {
    /// Reports an event produced by the shell subtree.
    Shell(ShellOutput),
    /// Does something for the AI assistant with the state of the app.
    Assistant(assistant_access::AssistantErrand),
    /// Reports a command triggered by an application-level accelerator.
    Command(ShellCommand),
    /// Creates a new in-memory report from the dialog draft.
    CreateReport(NewReportDraft),
    /// Opens the new-report dialog with a confirmed Cognos import.
    ReviewImportedReport(PendingImport),
    /// Saves the supplied report to the path chosen from a Save As dialog.
    SaveReportAs { report_id: u64, path: PathBuf },
    /// The user agreed to save a report that holds widgets from a newer version, and the save
    /// that was waiting for the answer continues.
    NewerWidgetSaveConfirmed {
        report_id: u64,
        resume: NewerWidgetSaveResume,
    },
    /// The user declined to save a report that holds widgets from a newer version.
    NewerWidgetSaveDeclined,
    /// The user agreed to print or export although some widgets cannot be drawn.
    UndrawnWidgetsAccepted(ShellCommand),
    /// Exports the active report after export options and destination are known.
    ExportReport {
        path: PathBuf,
        request: ExportRequest,
        export_settings: ExportDialogSettings,
        result_sender: std::sync::mpsc::Sender<crate::export::progress::ExportEvent>,
        cancel: crate::export::progress::ExportCancel,
    },
    /// Applies the result of a background export attempt to app-level state.
    ExportReportFinished {
        path: PathBuf,
        result: Result<(), String>,
    },
    /// Applies edits made in the shared query editor to one existing report.
    EditReportQuery {
        report_id: u64,
        draft: EditReportDraft,
    },
    /// Opens the report file chosen from an Open dialog.
    OpenReport { path: PathBuf },
    /// Finishes opening a report after the user accepts a missing-connection warning.
    OpenImportedReport {
        path: PathBuf,
        report_definition: ReportDefinition,
    },
    /// Continues one run only if its queries and execution inputs still match the review.
    RunReportAfterUnsafeReview {
        report_id: u64,
        scope: RunScope,
        consent: ExecutionConsent,
    },
    /// Starts the dirty-close flow for the whole application.
    RequestExitApplication,
    /// The application is to quit because it was asked to deliberately: the user chose Exit from the tray icon, or the
    /// installer needs the program's files. That is a choice to stop the schedules, so no warning about them, and on
    /// to the checks for unsaved reports.
    ExitFromTray,
    /// The main window was resized or maximized, or the other way round.
    MainWindowChanged(crate::app_settings::MainWindowSettings),
    /// The AI assistant panel moved between beside the main window and its own window.
    AssistantPlacementChanged(crate::app_settings::AssistantPlacement),
    /// A file was attached from the chat's + button, so its folder is remembered for the next attach.
    AssistantAttachedFile(PathBuf),
    /// Completes the asynchronous scheduled-job check before the normal dirty-report flow.
    SchedulerExitChecked(Result<bool, String>),
    /// Confirms application exit after the scheduler warning.
    ConfirmSchedulerExit,
    /// Leaves the application running after dismissing the scheduler warning.
    CancelSchedulerExit,
    /// Continues closing one dirty report after the prompt choice is known.
    ResolveCloseDirtyReport {
        report_id: u64,
        decision: DirtyReportDecision,
        final_action: PostCloseAction,
    },
    /// Continues exiting when several dirty reports are open.
    ResolveExitDirtyReports { decision: DirtyReportsExitDecision },
    /// Replaces the saved connection profiles after the manager window edits them.
    ConnectionProfilesUpdated(Vec<ConnectionProfile>),
    /// Applies one background query execution update to the active report state.
    ExecutionUpdate(ReportExecutionEvent),
    /// Shows the progress of running queries that was gathered since it was last shown.
    ShowRunProgress,
    /// Applies runtime prompt values and continues report execution.
    PromptValuesSubmitted {
        report_id: u64,
        scope: RunScope,
        values: HashMap<String, String>,
    },
    /// The prompt dialog was closed without running the report.
    PromptDismissed { report_id: u64 },
    /// Applies the result of a manual footer connection attempt.
    ConnectionConnectFinished {
        connection_name: String,
        result: Result<(), String>,
    },
    /// An SQL editor needs a connection, or none any more, to suggest names.
    EditorNames(NamesRequest),
    /// Reports that a Save As dialog was dismissed without choosing a path.
    SaveReportAsCanceled,
    /// Clears the active report table selection.
    ClearReportSelection,
    /// Selects every data cell in the active table-view report.
    SelectAllReportData {
        /// Always with the headers. Otherwise they are added when all the data is selected already.
        with_headers: bool,
    },
    /// Applies one Ctrl-mouse-wheel zoom movement from the main window.
    /// Applies one preference change from the Preferences window.
    PreferenceChanged { key: String, value: PreferenceValue },
    /// Installs the optional AppImage desktop integration.
    InstallDesktopIntegration,
    /// Makes Akhsia the default application for `.akh` files.
    SetDefaultDesktopApplication,
}

/// Stores the application-level actions used by keyboard accelerators.
struct AppAccelerators {
    new_action: gio::SimpleAction,
    open_action: gio::SimpleAction,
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
    paste_action: gio::SimpleAction,
    find_action: gio::SimpleAction,
    preferences_action: gio::SimpleAction,
    edit_query_action: gio::SimpleAction,
    show_prompt_action: gio::SimpleAction,
    refresh_data_action: gio::SimpleAction,
    about_action: gio::SimpleAction,
    cycle_next_report_action: gio::SimpleAction,
    table_layout_action: gio::SimpleAction,
    page_layout_action: gio::SimpleAction,
}

/// Describes the user choice made when closing one dirty report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DirtyReportDecision {
    Cancel,
    DiscardChanges,
    SaveChanges,
}

/// Describes the user choice made when exiting with multiple dirty reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DirtyReportsExitDecision {
    Cancel,
    DiscardAll,
    SaveAll,
}

/// Describes what should happen after any pending save flow finishes.
#[derive(Clone, Debug)]
pub(crate) enum PostCloseAction {
    /// Close exactly one report after save work finishes.
    CloseReport(u64),
    /// Quit the whole application after save work finishes.
    ExitApplication,
}

/// Builds the prompt message for a single dirty report dialog.
///
/// Returns text that includes the report title and appropriate wording based on
/// whether the final action is closing the report or exiting the application.
fn dirty_report_prompt_text(report_title: &str, final_action: &PostCloseAction) -> String {
    let action_text = match final_action {
        PostCloseAction::CloseReport(_) => "close the report",
        PostCloseAction::ExitApplication => "close the application",
    };
    format!(
        "Report '{}' has unsaved changes.\n\nSaving will preserve your changes before {}.",
        report_title, action_text
    )
}

/// Tracks one in-progress "save before close/exit" workflow.
#[derive(Clone, Debug)]
struct PendingSaveFlow {
    /// Reports that still need to be saved before the final action can happen.
    remaining_report_ids: Vec<u64>,
    /// Final follow-up once every requested save has completed successfully.
    completion: PostCloseAction,
}

/// Describes why a report is considered unsafe to open or refresh.
#[derive(Clone, Debug, PartialEq, Eq)]
enum UnsafeReportReason {
    /// The report was created or last edited while safe mode was disabled.
    SafeModeDisabled { unsafe_statements: Vec<String> },
    /// The report claims safe mode, but the query contains unsafe SQL.
    UnsafeSqlDetected { unsafe_statements: Vec<String> },
}

#[cfg(test)]
mod tests {
    #[relm4::gtk::test]
    fn the_main_window_leaves_escape_to_a_focus_that_wants_it() {
        use relm4::gtk::{self, gdk, prelude::*};
        let window = gtk::ApplicationWindow::builder().build();
        let (sender, _receiver) = relm4::channel::<super::AppInput>();
        super::install_main_window_keyboard_handler(&window, sender);
        let input = gtk::TextView::new();
        window.set_child(Some(&input));
        window.present();
        input.grab_focus();
        // Whether the window keeps the key to itself.
        let kept = || {
            let controllers = window.observe_controllers();
            (0..controllers.n_items())
                .filter_map(|index| controllers.item(index).and_downcast::<gtk::EventControllerKey>())
                .filter(|keys| keys.propagation_phase() == gtk::PropagationPhase::Capture)
                .any(|keys| keys.emit_by_name::<bool>("key-pressed", &[&gtk::glib::translate::IntoGlib::into_glib(gdk::Key::Escape), &0u32, &gdk::ModifierType::empty()]))
        };
        assert!(kept());
        input.add_css_class(crate::ui::assistant::TAKES_ESCAPE);
        assert!(!kept());
        input.remove_css_class(crate::ui::assistant::TAKES_ESCAPE);
        assert!(kept());
        window.destroy();
    }

    use relm4::gtk;

    /// Shared, inactive and query-specific connections retain ownership until their last report closes.
    #[test]
    fn report_connection_ownership_counts_all_open_reports_and_query_targets() {
        let shared =
            report_with_queries(vec![connected_report_query("Main", "SELECT 1", "Shared")]);
        let mut reports = vec![
            OpenReportState::new(
                1,
                shared.clone(),
                Some(String::from("Shared")),
                None,
                None,
                false,
                HashMap::new(),
            ),
            OpenReportState::new(
                2,
                shared,
                Some(String::from("Shared")),
                None,
                None,
                false,
                HashMap::new(),
            ),
        ];
        assert_eq!(
            super::open_report_connection_names(&reports),
            std::collections::HashSet::from([String::from("Shared")])
        );
        // Closing one tab must not release a database still used by another tab.
        reports.remove(0);
        assert!(super::open_report_connection_names(&reports).contains("Shared"));
        reports.clear();
        assert!(super::open_report_connection_names(&reports).is_empty());

        let mixed = report_with_queries(vec![
            connected_report_query("A", "SELECT 1", "Warehouse A"),
            connected_report_query("B", "SELECT 2", "Warehouse B"),
        ]);
        reports.push(OpenReportState::new(
            3,
            mixed,
            Some(String::from("Warehouse A")),
            None,
            None,
            false,
            HashMap::new(),
        ));
        let single = report_with_queries(vec![connected_report_query(
            "Main",
            "SELECT 3",
            "Old target",
        )]);
        reports.push(OpenReportState::new(
            4,
            single,
            Some(String::from("Runtime override")),
            None,
            None,
            false,
            HashMap::new(),
        ));
        assert_eq!(
            super::open_report_connection_names(&reports),
            std::collections::HashSet::from([
                String::from("Warehouse A"),
                String::from("Warehouse B"),
                String::from("Runtime override"),
            ]),
            "Keep inactive/mixed targets, but release a single query's superseded saved target."
        );
    }

    /// A timer must not dispatch an old approved request after cancel or replacement.
    #[gtk::test]
    fn superseded_run_revokes_requests_already_owned_by_a_dispatch_timer() {
        use crate::query_execution::{ApprovedQuery, ExecutableQuery};
        let old = ApprovedQuery::read_only(
            ExecutableQuery {
                sql: String::from("SELECT 1"),
                params: Vec::new(),
            },
            "Generic SQL",
        )
        .unwrap();
        let unrelated = ApprovedQuery::read_only(
            ExecutableQuery {
                sql: String::from("SELECT 2"),
                params: Vec::new(),
            },
            "Generic SQL",
        )
        .unwrap();
        let mut handles = HashMap::new();
        handles.insert(1, vec![old.cancellation_handle()]);
        handles.insert(2, vec![unrelated.cancellation_handle()]);
        let timer_ran = std::rc::Rc::new(std::cell::Cell::new(false));
        let dispatched = std::rc::Rc::new(std::cell::Cell::new(false));
        {
            let timer_ran = timer_ran.clone();
            let dispatched = dispatched.clone();
            gtk::glib::timeout_add_local_once(
                std::time::Duration::from_millis(super::EXECUTION_START_DELAY_MS),
                move || {
                    timer_ran.set(true);
                    if !old.is_cancelled() {
                        dispatched.set(true);
                    }
                },
            );
        }

        /*
         * The timer now owns the request, so removing pending payloads alone
         * would not stop it. Revoke via the independently retained handles and
         * install a replacement run before the actual GTK timer fires.
         */
        super::revoke_report_query_approvals(&mut handles, 1);
        let replacement = ApprovedQuery::read_only(
            ExecutableQuery {
                sql: String::from("SELECT 3"),
                params: Vec::new(),
            },
            "Generic SQL",
        )
        .unwrap();
        handles.insert(1, vec![replacement.cancellation_handle()]);
        let context = gtk::glib::MainContext::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while !timer_ran.get() && std::time::Instant::now() < deadline {
            while context.iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(
            timer_ran.get(),
            "The test must exercise the delayed callback, not simply leave it pending."
        );
        assert!(
            !dispatched.get(),
            "A superseded approved request must not dispatch."
        );
        assert!(
            !replacement.is_cancelled(),
            "A new run must have fresh cancellation state."
        );
        assert!(
            !unrelated.is_cancelled(),
            "Cancelling one report must not cancel another."
        );
    }

    /// Closing with schedules switched on and nothing to keep them running asks one question with two answers, and
    /// leaving it alone means Cancel.
    #[gtk::test]
    fn the_scheduler_exit_question_offers_cancel_and_quit() {
        use adw::prelude::*;
        use gtk::prelude::*;
        use std::{cell::Cell, rc::Rc};
        adw::init().unwrap();
        let window = gtk::ApplicationWindow::new(&gtk::Application::new(None::<&str>, Default::default()));
        for (button, quit, cancel) in [("Quit", 1, 0), ("Cancel", 0, 1)] {
            let (quit_count, cancel_count) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
            let (on_quit, on_cancel) = (quit_count.clone(), cancel_count.clone());
            let dialog = super::scheduler_exit_dialog(
                &window,
                move || on_quit.set(on_quit.get() + 1),
                move || on_cancel.set(on_cancel.get() + 1),
            );
            assert_eq!(dialog.alert.heading().as_deref(), Some("Quit Akhsia?"));
            assert!(dialog.alert.body().contains("Scheduled reports will not run"));
            assert_eq!(dialog.alert.default_response().as_deref(), Some("cancel"));
            dialog.window.present();
            crate::ui::confirmation_dialog::response_button(&dialog.window, button).emit_clicked();
            assert_eq!((quit_count.get(), cancel_count.get()), (quit, cancel), "{button}");
        }
    }

    /// Consent must authorize only the exact prepared statement and parameter values, once.
    #[test]
    fn execution_consent_rejects_different_payloads_and_reuse() {
        use crate::query_execution::{ApprovedQuery, ExecutableQuery, QueryParameter};
        let definition =
            report_with_queries(vec![report_query("Write", "UPDATE entries SET value = ?")]);
        let report = OpenReportState::new(1, definition, None, None, None, false, HashMap::new());
        let mut review = super::UnsafeExecutionReview::for_report(&report, &[0]);
        let query = ExecutableQuery {
            sql: String::from("UPDATE entries SET value = ?"),
            params: vec![QueryParameter::Number(String::from("2"))],
        };
        review.executable_queries = vec![query.clone()];
        // Only the app module can construct this proof. Tests stand in for the
        // acknowledgement handler so no database or interactive window is needed.
        let mut consent = super::ExecutionConsent {
            remaining_queries: review.executable_queries.clone(),
            review,
        };

        /*
         * Rejected attempts must neither execute nor consume the valid entry.
         * Compare ordered typed parameters as well as SQL: a changed value or
         * binding type can change what a write does even when its SQL is identical.
         */
        let mut changed = query.clone();
        changed.params = vec![QueryParameter::Number(String::from("3"))];
        assert!(ApprovedQuery::after_review(changed, &mut consent).is_err());
        let mut changed = query.clone();
        changed.params = vec![QueryParameter::Text(String::from("2"))];
        assert!(ApprovedQuery::after_review(changed, &mut consent).is_err());
        let mut changed = query.clone();
        changed.sql = String::from("DELETE FROM entries");
        assert!(ApprovedQuery::after_review(changed, &mut consent).is_err());
        assert!(ApprovedQuery::after_review(query.clone(), &mut consent).is_ok());
        assert!(
            ApprovedQuery::after_review(query, &mut consent).is_err(),
            "The same acknowledgement must not authorize another dispatch."
        );
    }
    /// Consent must not survive a connection edit, even if its visible name and
    /// SQL are unchanged. The backend dialect also independently gates SQL.
    #[test]
    fn execution_review_tracks_connection_configuration() {
        let definition = report_with_queries(vec![report_query("Main", "SELECT 1")]);
        let mut report =
            OpenReportState::new(1, definition, None, None, None, false, HashMap::new());
        let mut profile = test_connection_profile("Audit");
        report.active_connection_name = Some(profile.name.clone());
        let first = super::UnsafeExecutionReview::for_execution(&report, &[profile.clone()], &[0]);
        profile.allow_writes = !profile.allow_writes;
        let changed = super::UnsafeExecutionReview::for_execution(&report, &[profile.clone()], &[0]);
        assert_ne!(
            first, changed,
            "A changed access mode requires fresh consent."
        );
        profile.connection_type = crate::state::ConnectionType::Odbc;
        profile.driver_name = String::from("Unrecognized Audit Driver");
        assert!(
            super::execution_context_review_reason(&report, &[profile], &[0]).is_some(),
            "Unknown execution dialects must require acknowledgment."
        );
    }

    /// An edited report must be reviewed again, even when it originally contained only SELECT.
    #[test]
    fn unsafe_execution_review_is_required_for_each_run_and_each_change() {
        let definition = report_with_queries(vec![report_query("Main", "SELECT 1")]);
        let mut report =
            OpenReportState::new(1, definition, None, None, None, false, HashMap::new());
        assert!(!super::execution_needs_unsafe_review(&report, None));

        /*
         * This reproduces Apply Changes turning a previously safe report into a
         * write. Review must depend on the current SQL, not on how it was opened.
         * The same gate is called by creation, edits, refresh and prompt submission.
         */
        report.report.queries[0] = report_query("Main", "UPDATE entries SET value = 2");
        assert!(super::execution_needs_unsafe_review(&report, None));
        let review = super::UnsafeExecutionReview::for_report(&report, &[0]);
        assert!(!super::execution_needs_unsafe_review(
            &report,
            Some(&review)
        ));
        assert!(
            super::execution_needs_unsafe_review(&report, None),
            "Approval passed to one execution must not authorize a later refresh."
        );

        // A delayed confirmation must not authorize different SQL or different runtime inputs.
        report.report.queries[0] = report_query("Main", "DELETE FROM entries");
        assert!(super::execution_needs_unsafe_review(&report, Some(&review)));
        let review = super::UnsafeExecutionReview::for_report(&report, &[0]);
        report.active_connection_name = Some(String::from("Other database"));
        assert!(super::execution_needs_unsafe_review(&report, Some(&review)));
        let review = super::UnsafeExecutionReview::for_report(&report, &[0]);
        report
            .prompt_values
            .insert(String::from("filter"), String::from("changed"));
        assert!(super::execution_needs_unsafe_review(&report, Some(&review)));

        // Preserve the existing warning when Safe Mode is disabled, even for SELECT-only SQL.
        report.report.queries[0] = report_query("Main", "SELECT 1");
        report.report.safe_mode = false;
        assert!(super::execution_needs_unsafe_review(&report, None));

        // Legacy single-query reports have no stored query UUID. Their adapter
        // must not generate a different approval identity on every comparison.
        report.report.queries.clear();
        let review = super::UnsafeExecutionReview::for_report(&report, &[0]);
        assert!(!super::execution_needs_unsafe_review(
            &report,
            Some(&review)
        ));
    }

    /// The risk review must display highlighted SQL without letting users change the approved text.
    #[gtk::test]
    fn unsafe_review_uses_read_only_sql_highlighting_and_explicit_acknowledgement() {
        /// Finds the GtkSourceView nested inside the dialog's scroller.
        fn find_sql_view(widget: &gtk::Widget) -> Option<sourceview5::View> {
            if let Some(view) = widget.downcast_ref::<sourceview5::View>() {
                return Some(view.clone());
            }
            let mut child = widget.first_child();
            while let Some(widget) = child {
                if let Some(view) = find_sql_view(&widget) {
                    return Some(view);
                }
                child = widget.next_sibling();
            }
            None
        }
        /// Finds the checkbox which gates the destructive query action.
        fn find_acknowledgement(widget: &gtk::Widget) -> Option<gtk::CheckButton> {
            if let Some(check) = widget.downcast_ref::<gtk::CheckButton>() {
                return Some(check.clone());
            }
            let mut child = widget.first_child();
            while let Some(widget) = child {
                if let Some(check) = find_acknowledgement(&widget) {
                    return Some(check);
                }
                child = widget.next_sibling();
            }
            None
        }
        use sourceview5::prelude::*;
        let parent = gtk::ApplicationWindow::new(&relm4::main_application());
        let sql = "UPDATE entries SET value = 2 WHERE id = 1";
        let dialog = super::build_unsafe_report_dialog(
            &parent,
            "Unsafe SQL",
            "Warning",
            "Review before running.",
            sql,
            "Run Anyway",
        );
        let view =
            find_sql_view(dialog.window.upcast_ref()).expect("Review should use GtkSourceView.");
        let buffer = view.buffer().downcast::<sourceview5::Buffer>().unwrap();

        /*
         * Merely using a source widget does not activate highlighting. Check the
         * language and syntax setting as well as the exact SQL being reviewed.
         * Acknowledgement must start unchecked so Enter cannot run a write immediately.
         */
        assert_eq!(buffer.language().unwrap().id(), "sql");
        assert!(buffer.is_highlight_syntax());
        assert_eq!(
            buffer.text(&buffer.start_iter(), &buffer.end_iter(), false),
            sql
        );
        assert!(!view.is_editable());
        assert!(!dialog.accept_button.is_sensitive());
        assert!(dialog.accept_button.has_css_class("destructive-action"));
        let check = find_acknowledgement(dialog.window.upcast_ref()).unwrap();
        check.set_active(true);
        assert!(dialog.accept_button.is_sensitive());
        check.set_active(false);
        assert!(!dialog.accept_button.is_sensitive());
        dialog.window.close();
    }

    /// Only already-open sessions should reconnect after an access-mode edit. Name changes
    /// must not hide the old session, and unrelated or unopened profiles must stay untouched.
    #[test]
    fn access_mode_edits_reconnect_only_open_sessions() {
        let original = test_connection_profile("Old name");
        let mut updated = original.clone();
        updated.allow_writes = true;
        updated.name = String::from("New name");
        let mut states = std::collections::HashMap::new();
        states.insert(
            original.name.clone(),
            crate::state::ConnectionRuntimeState::Connected,
        );
        let reconnect =
            super::access_mode_reconnect_profiles(&[original.clone()], &[updated.clone()], &states);
        assert_eq!(reconnect.len(), 1);
        assert_eq!(reconnect[0].name, "New name");
        assert!(reconnect[0].allow_writes);
        states.insert(
            original.name.clone(),
            crate::state::ConnectionRuntimeState::Disconnected,
        );
        assert!(
            super::access_mode_reconnect_profiles(&[original.clone()], &[updated], &states)
                .is_empty()
        );
        states.insert(
            original.name.clone(),
            crate::state::ConnectionRuntimeState::Connected,
        );
        assert!(
            super::access_mode_reconnect_profiles(&[original.clone()], &[original], &states)
                .is_empty()
        );
    }

    use super::{
        PostCloseAction, dirty_report_prompt_text, execution_connection_name,
        export_active_report_result, missing_connection_names_for_report,
        partition_report_execution_batches, report_definition_for_save, report_sql_text_for_review,
        spawn_export_worker, unsafe_statement_names_for_report,
    };
    use crate::export::CsvExportOptions;
    use crate::export::dialog::ExportRequest;
    use crate::query_execution::{
        QueryExecutionBatchViewModelV1, QueryExecutionConnectionSectionV1,
        QueryExecutionConnectionStatusV1, QueryExecutionFailurePolicyV1, QueryExecutionQueryRowV1,
        QueryExecutionQueryStatusV1,
    };
    use crate::state::{
        AppState, ConnectionProfile, ConnectionType, OpenReportState, QueryPart, QueryResult,
        ReportAssetsV1, ReportAttachmentsV1, ReportDefinition, ReportLayout, ReportQuery,
        ResultCell, ResultColumn, ResultRow,
    };
    use crate::ui::compute_report_editor_query_diff;
    use std::collections::HashMap;
    use std::fs;
    use std::path::PathBuf;

    /// Builds a minimal report with the supplied query list.
    fn report_with_queries(queries: Vec<ReportQuery>) -> ReportDefinition {
        let first_query = queries.first().cloned().unwrap_or_else(|| {
            ReportQuery::default_from_legacy(
                String::from("Generic SQL"),
                String::from("select 1"),
                QueryPart::from_query_text(String::from("select 1")),
                None,
            )
        });

        ReportDefinition {
            title: String::from("Unsafe Scan Test"),
            description: None,
            author: None,
            sql_variant: first_query.sql_variant.clone(),
            query_text: first_query.query_text.clone(),
            query_parts: first_query.query_parts.clone(),
            safe_mode: true,
            connection_name: first_query.connection_name.clone(),
            queries,
            selected_schema: None,
            layout: ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        }
    }

    /// Builds one named report query for unsafe-review tests.
    fn report_query(name: &str, sql: &str) -> ReportQuery {
        ReportQuery {
            query_uuid: ReportQuery::new_uuid(),
            name: name.to_string(),
            sql_variant: String::from("Generic SQL"),
            query_text: sql.to_string(),
            query_parts: QueryPart::from_query_text(sql.to_string()),
            connection_name: None,
        }
    }

    /// Builds one named report query that references a saved connection name.
    fn connected_report_query(name: &str, sql: &str, connection_name: &str) -> ReportQuery {
        ReportQuery {
            connection_name: Some(connection_name.to_string()),
            ..report_query(name, sql)
        }
    }

    /// Builds a minimal connection profile for report-open warning tests.
    fn test_connection_profile(name: &str) -> ConnectionProfile {
        ConnectionProfile {
            id: 1,
            name: name.to_string(),
            description: None,
            connection_type: ConnectionType::Sqlite,
            driver_name: String::from("SQLite"),
            fields: Vec::new(),
            allow_writes: false,
            supports_schemas: false,
            schemas: Vec::new(),
            schemas_fetched: false,
        }
    }

    /// Builds a small representative query result for export tests.
    fn sample_query_result() -> QueryResult {
        QueryResult {
            columns: vec![
                ResultColumn::new(String::from("id"), None),
                ResultColumn::new(String::from("name"), None),
            ],
            rows: vec![ResultRow {
                values: vec![
                    ResultCell::value(String::from("1")),
                    ResultCell::value(String::from("alpha")),
                ],
            }],
            row_count: 1,
        }
    }

    /// Creates a unique temporary export directory for export-helper tests.
    fn create_temp_export_dir() -> PathBuf {
        let path = std::env::temp_dir().join(format!("akhsia-export-app-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).expect("export helper tests should be able to create temp dirs.");
        path
    }

    /// Removes a temporary export directory created by an export-helper test.
    fn remove_temp_export_dir(path: &PathBuf) {
        let _ = fs::remove_dir_all(path);
    }

    /// Checks that unsafe review scans every named query, not just legacy fields.
    #[test]
    fn unsafe_statement_names_for_report_scan_all_queries() {
        /*
         * Multi-query reports still carry legacy single-query fields for old
         * storage/editor compatibility. The unsafe warning must not trust those
         * fields because a later query tab can contain destructive SQL while
         * the first/legacy query is harmless.
         */
        let report = report_with_queries(vec![
            report_query("Query 1", "select 1"),
            report_query("Cleanup", "delete from audit_log"),
        ]);

        assert_eq!(
            unsafe_statement_names_for_report(&report),
            vec![String::from("DELETE")],
            "Unsafe SQL in a non-first query should still trigger report-level risk handling."
        );
    }

    /// Checks that unsafe warning dialogs show all query text for review.
    #[test]
    fn report_sql_text_for_review_includes_query_names() {
        /*
         * The unsafe open/refresh dialogs ask the user to review the exact SQL
         * before continuing. With multiple query tabs, showing only the legacy
         * query text would hide the query that actually caused the warning.
         */
        let report = report_with_queries(vec![
            report_query("Query 1", "select 1"),
            report_query("Cleanup", "delete from audit_log"),
        ]);

        let review_text = report_sql_text_for_review(&report);

        assert!(
            review_text.contains("-- Query: Query 1\nselect 1"),
            "The warning dialog should show the first query with its query name."
        );
        assert!(
            review_text.contains("-- Query: Cleanup\ndelete from audit_log"),
            "The warning dialog should show later query tabs instead of only the legacy SQL field."
        );
    }

    /// Checks that open-time missing-connection warnings inspect every query.
    #[test]
    fn missing_connection_names_for_report_scans_later_queries() {
        /*
         * Multi-query files may have a valid first query and an invalid later
         * query. The open warning should catch that before execution rather
         * than relying on the legacy top-level connection field.
         */
        let report = report_with_queries(vec![
            connected_report_query("Query 1", "select 1", "Local"),
            connected_report_query("Archive", "select 2", "Missing Warehouse"),
        ]);

        assert_eq!(
            missing_connection_names_for_report(&report, &[test_connection_profile("Local")]),
            [String::from("Missing Warehouse")],
            "A later query's missing connection is found, and defined connections are left out."
        );
    }

    /// Several queries can use the same missing connection, and several connections can be missing.
    #[test]
    fn missing_connection_names_for_report_lists_each_connection_once_in_order() {
        let report = report_with_queries(vec![
            connected_report_query("A", "select 1", "Warehouse B"),
            connected_report_query("B", "select 2", "Local"),
            connected_report_query("C", "select 3", "Warehouse B"),
            connected_report_query("D", "select 4", "Warehouse A"),
        ]);
        assert_eq!(
            missing_connection_names_for_report(&report, &[test_connection_profile("Local")]),
            [String::from("Warehouse B"), String::from("Warehouse A")]
        );
        assert!(
            missing_connection_names_for_report(
                &report,
                &[
                    test_connection_profile("Local"),
                    test_connection_profile("Warehouse A"),
                    test_connection_profile("Warehouse B"),
                ]
            )
            .is_empty()
        );
    }

    /// Checks that footer-selected connections override stale saved query values.
    #[test]
    fn execution_connection_name_prefers_runtime_footer_selection() {
        /*
         * Opening an old file can leave query-level connection names pointing
         * at missing definitions. Once the user chooses a connection in the
         * footer, execution should use that runtime choice instead of the stale
         * saved query connection.
         */
        let report_definition = report_with_queries(vec![connected_report_query(
            "Query 1",
            "select 1",
            "Missing Warehouse",
        )]);
        let open_report = OpenReportState::new(
            1,
            report_definition,
            Some(String::from("Local")),
            None,
            None,
            false,
            HashMap::new(),
        );

        assert_eq!(
            execution_connection_name(&open_report, 0).as_deref(),
            Some("Local"),
            "Runtime footer selection should be the connection used for execution."
        );
    }

    /// Checks that mixed-connection reports keep each query on its saved backend.
    #[test]
    fn execution_connection_name_prefers_saved_query_connections_for_mixed_reports() {
        /*
         * A report with more than one saved connection must not flatten all
         * queries onto the footer-selected connection. Each query should keep
         * the backend it was authored against so mixed Snowflake/SQLite
         * reports can actually execute both sides.
         */
        let report_definition = report_with_queries(vec![
            connected_report_query("Query 1", "select 1", "Warehouse A"),
            connected_report_query("Archive", "select 2", "Warehouse B"),
        ]);
        let open_report = OpenReportState::new(
            1,
            report_definition,
            Some(String::from("Local")),
            None,
            None,
            false,
            HashMap::new(),
        );

        assert_eq!(
            execution_connection_name(&open_report, 0).as_deref(),
            Some("Warehouse A"),
            "The first mixed-connection query should still execute on its saved backend."
        );
        assert_eq!(
            execution_connection_name(&open_report, 1).as_deref(),
            Some("Warehouse B"),
            "The later mixed-connection query should also execute on its saved backend."
        );
    }

    /// Checks that saving persists the runtime connection override into queries.
    #[test]
    fn report_definition_for_save_applies_runtime_connection_to_query_entries() {
        /*
         * The footer connection selector changes the in-memory report session.
         * Saving after that change should not write the old query connection
         * back to disk, otherwise reopening the report would resurrect the
         * stale connection name.
         */
        let report_definition = report_with_queries(vec![
            connected_report_query("Query 1", "select 1", "Missing Warehouse"),
            connected_report_query("Audit", "select 2", "Missing Warehouse"),
        ]);
        let open_report = OpenReportState::new(
            1,
            report_definition,
            Some(String::from("Local")),
            None,
            None,
            false,
            HashMap::new(),
        );

        let saved_report = report_definition_for_save(&open_report);

        assert_eq!(
            saved_report.connection_name.as_deref(),
            Some("Local"),
            "Compatibility connection field should match the runtime footer connection."
        );
        assert!(
            saved_report
                .queries
                .iter()
                .all(|query| query.connection_name.as_deref() == Some("Local")),
            "Every query should persist the runtime footer connection override."
        );
    }

    /// Checks that saving preserves mixed per-query connection names.
    #[test]
    fn report_definition_for_save_preserves_mixed_query_connections() {
        /*
         * Mixed-connection reports must remain mixed on disk. If the save path
         * blindly rewrites every query to the footer-selected connection, the
         * next reopen would collapse the Snowflake and SQLite batches into one
         * backend and the new query batch UI would be misleading.
         */
        let report_definition = report_with_queries(vec![
            connected_report_query("Query 1", "select 1", "Warehouse A"),
            connected_report_query("Archive", "select 2", "Warehouse B"),
        ]);
        let open_report = OpenReportState::new(
            1,
            report_definition,
            Some(String::from("Local")),
            None,
            None,
            false,
            HashMap::new(),
        );

        let saved_report = report_definition_for_save(&open_report);

        assert!(
            saved_report.connection_name.is_none(),
            "Mixed-connection reports should not save a single top-level connection override."
        );
        assert_eq!(
            saved_report.queries[0].connection_name.as_deref(),
            Some("Warehouse A"),
            "The first query should keep its saved backend when the report mixes connections."
        );
        assert_eq!(
            saved_report.queries[1].connection_name.as_deref(),
            Some("Warehouse B"),
            "The second query should keep its saved backend when the report mixes connections."
        );
    }

    /// Checks that saving preserves embedded attachments from the open report state.
    #[test]
    fn save_failure_message_names_the_report_path_and_error() {
        assert_eq!(
            super::save_failed_message(
                "Sales",
                std::path::Path::new("/tmp/sales.akh"),
                "disk full"
            ),
            "Unable to save report Sales as /tmp/sales.akh.\n\nError: disk full"
        );
    }

    /// The page set being viewed is saved with its own report, and choosing one is not an unsaved change.
    #[test]
    fn report_definition_for_save_takes_the_page_set_viewed_in_that_report() {
        use crate::state::{PageDefinitionV1, PageLayoutV1};
        use crate::ui::workspace::page_layout::common::layout_adapter::set_shown_page_set;
        let ids = || vec![String::from("page-1"), String::from("page-2"), String::from("page-3")];
        let open = |id: u64| {
            let mut definition = report_with_queries(vec![connected_report_query("Query 1", "select 1", "Local")]);
            definition.page_layout = Some(PageLayoutV1 {
                page_definitions: ids().into_iter().map(|id| PageDefinitionV1::new_default(id.clone(), id)).collect(),
                last_page_set_id: Some(String::from("page-3")),
                ..PageLayoutV1::default()
            });
            OpenReportState::new(id, definition, Some(String::from("Local")), None, None, false, HashMap::new())
        };
        let (first, second, untouched) = (open(8101), open(8102), open(8103));
        set_shown_page_set(8101, "page-1", ids());
        set_shown_page_set(8102, "page-2", ids());
        let saved = |report: &OpenReportState| report_definition_for_save(report).page_layout.unwrap().last_page_set_id;
        assert_eq!(saved(&first).as_deref(), Some("page-1"));
        assert_eq!(saved(&second).as_deref(), Some("page-2"));
        assert_eq!(saved(&untouched).as_deref(), Some("page-3"), "not viewed since it was opened");
        assert!(!first.dirty);
    }

    #[test]
    fn report_definition_for_save_preserves_attachments() {
        /*
         * Embedded images are now stored in attachments, not just the legacy
         * asset map. Saving must carry those attachments forward so the
         * validator sees the same image data that the editor rendered.
         */
        let mut report_definition = report_with_queries(vec![connected_report_query(
            "Query 1",
            "select 1",
            "Missing Warehouse",
        )]);
        report_definition.attachments.attachments.insert(
            "image-hash".to_string(),
            crate::state::ReportAttachmentV1 {
                source_hash: "image-hash".to_string(),
                kind: crate::state::ReportAttachmentKindV1::Image,
                mime_type: "image/png".to_string(),
                width: Some(100),
                height: Some(80),
                data_base64: "data".to_string(),
                original_filename: Some("image.png".to_string()),
                source_file_hash: None,
                added_ms: None,
            },
        );
        let open_report = OpenReportState::new(
            1,
            report_definition,
            Some(String::from("Local")),
            None,
            None,
            false,
            HashMap::new(),
        );

        let saved_report = report_definition_for_save(&open_report);

        assert!(
            saved_report
                .attachments
                .attachments
                .contains_key("image-hash"),
            "Saving should preserve the embedded attachment map."
        );
    }

    /// Checks that the app export helper returns the export error instead of showing a dialog.
    #[cfg(unix)]
    #[test]
    fn export_active_report_returns_the_export_error_instead_of_showing_a_dialog() {
        use std::os::unix::fs::PermissionsExt;
        use std::sync::Arc;

        let temp_dir = create_temp_export_dir();
        let mut permissions = fs::metadata(&temp_dir)
            .expect("export helper tests should be able to inspect the temp dir.")
            .permissions();
        permissions.set_mode(0o555);
        fs::set_permissions(&temp_dir, permissions)
            .expect("export helper tests should be able to make the directory read-only.");

        let report_definition = report_with_queries(vec![report_query("Query 1", "select 1")]);
        let mut active_report = OpenReportState::new(
            1,
            report_definition,
            None,
            None,
            None,
            false,
            HashMap::new(),
        );
        active_report.set_active_query_result(Arc::new(sample_query_result()));

        let mut state = AppState::default();
        state.loaded_reports.push(active_report);
        state.active_report_id = Some(1);

        let export_path = temp_dir.join("report.csv");
        let result = export_active_report_result(
            &state,
            export_path.as_path(),
            &ExportRequest::Csv {
                options: CsvExportOptions::default(),
            },
            &crate::export::progress::ProgressSink::none(),
        );

        assert!(
            result.is_err(),
            "The export helper should return the filesystem error instead of showing a dialog."
        );

        let mut restored_permissions = fs::metadata(&temp_dir)
            .expect("export helper tests should still be able to read the temp dir metadata.")
            .permissions();
        restored_permissions.set_mode(0o755);
        fs::set_permissions(&temp_dir, restored_permissions)
            .expect("export helper tests should restore the temp directory permissions.");
        remove_temp_export_dir(&temp_dir);
    }

    /// Verifies the async export worker returns the same synchronous export result from a worker thread.
    #[test]
    fn export_active_report_worker_returns_the_synchronous_export_result() {
        use std::sync::Arc;
        use std::time::Duration;

        let temp_dir = create_temp_export_dir();
        let report_definition = report_with_queries(vec![report_query("Query 1", "select 1")]);
        let mut active_report = OpenReportState::new(
            1,
            report_definition,
            None,
            None,
            None,
            false,
            HashMap::new(),
        );
        active_report.set_active_query_result(Arc::new(sample_query_result()));

        let mut state = AppState::default();
        state.loaded_reports.push(active_report);
        state.active_report_id = Some(1);

        let export_path = temp_dir.join("report.csv");
        let receiver = spawn_export_worker(
            state,
            export_path.clone(),
            ExportRequest::Csv {
                options: CsvExportOptions::default(),
            },
            crate::export::progress::ExportCancel::new(),
        );

        // It says what it is doing, and last how it went.
        let result = loop {
            match receiver
                .recv_timeout(Duration::from_secs(5))
                .expect("The async export worker should eventually finish exporting.")
            {
                crate::export::progress::ExportEvent::Progress(_) => continue,
                crate::export::progress::ExportEvent::Finished(result) => break result,
            }
        };
        assert!(
            result.is_ok(),
            "The async export worker should still use the synchronous export core."
        );
        assert!(
            export_path.exists(),
            "The async export worker should still create the export file at the requested path."
        );

        remove_temp_export_dir(&temp_dir);
    }

    /// Regression test: Verify query diff payload captures changes correctly.
    #[test]
    fn query_diff_payload_captures_changes() {
        let original = vec![
            report_query("Query 1", "select 1"),
            report_query("Query 2", "select 2"),
        ];
        let current = vec![
            report_query("Query 1", "select 1"),
            report_query("Query 3", "select 3"),
        ];

        let diff = compute_report_editor_query_diff(&original, &current);

        assert_eq!(diff.added_query_names, vec!["Query 3"]);
        assert_eq!(diff.removed_query_names, vec!["Query 2"]);
        assert!(diff.edited_query_names.is_empty());
    }

    /// Regression test: Verify edited-only queries produce correct diff.
    #[test]
    fn query_diff_edited_only() {
        let original = vec![report_query("Query 1", "select 1")];
        let current = vec![report_query("Query 1", "select 1 edited")];

        let diff = compute_report_editor_query_diff(&original, &current);

        assert!(diff.added_query_names.is_empty());
        assert!(diff.removed_query_names.is_empty());
        assert_eq!(diff.edited_query_names, vec!["Query 1"]);
    }

    /// Regression test: Verify empty diff when no changes.
    #[test]
    fn query_diff_no_changes() {
        let original = vec![report_query("Query 1", "select 1")];
        let current = vec![report_query("Query 1", "select 1")];

        let diff = compute_report_editor_query_diff(&original, &current);

        assert!(diff.added_query_names.is_empty());
        assert!(diff.removed_query_names.is_empty());
        assert!(diff.edited_query_names.is_empty());
    }

    /// Builds an open report with three queries on one connection, each with a result for what it is now.
    fn report_with_results(profile: &ConnectionProfile) -> OpenReportState {
        let mut definition = report_with_queries(vec![
            connected_report_query("Alpha", "select 1", &profile.name),
            connected_report_query("Beta", "select ??region??", &profile.name),
            connected_report_query("Gamma", "select 3 from ??schema??.t", &profile.name),
        ]);
        definition.queries[1].query_parts = vec![
            QueryPart::Text { value: String::from("select ") },
            QueryPart::Prompt { variable_name: String::from("region") },
        ];
        definition.queries[2].query_parts = vec![
            QueryPart::Text { value: String::from("select 3 from ") },
            QueryPart::SelectedSchema,
            QueryPart::Text { value: String::from(".t") },
        ];
        let mut report = OpenReportState::new(1, definition, None, Some(String::from("east")), None, false, HashMap::new());
        report.prompt_values.insert(String::from("region"), String::from("North"));
        run_all(&mut report, profile);
        report
    }

    /// Stands in for a run of every query that succeeds.
    fn run_all(report: &mut OpenReportState, profile: &ConnectionProfile) {
        let inputs = super::query_run_inputs(report, std::slice::from_ref(profile));
        for (index, inputs) in inputs.into_iter().enumerate() {
            report.query_states[index].begin_run(inputs);
            report.query_states[index].finish_run(std::sync::Arc::new(crate::state::QueryResult {
                columns: Vec::new(),
                rows: Vec::new(),
                row_count: index,
            }));
        }
    }

    /// Checks which queries run again after each kind of change to a report whose results are all current.
    #[test]
    fn only_queries_whose_data_can_differ_need_a_run() {
        type Change = fn(&mut OpenReportState, &mut ConnectionProfile);
        let cases: Vec<(&str, Change, Vec<usize>)> = vec![
            ("nothing", |_, _| {}, vec![]),
            ("title", |report, _| report.report.title = String::from("Other"), vec![]),
            ("query name", |report, _| report.report.queries[0].name = String::from("Other"), vec![]),
            ("order", |report, _| report.report.queries.reverse(), vec![]),
            ("removed query", |report, _| drop(report.report.queries.remove(0)), vec![]),
            ("added query", |report, _| report.report.queries.insert(0, connected_report_query("New", "select 9", "Main")), vec![0]),
            ("SQL", |report, _| report.report.queries[0].query_parts = QueryPart::from_query_text(String::from("select 2")), vec![0]),
            ("SQL and order", |report, _| {
                report.report.queries[0].query_parts = QueryPart::from_query_text(String::from("select 2"));
                report.report.queries.reverse();
            }, vec![2]),
            ("dialect", |report, _| report.report.queries[0].sql_variant = String::from("MySQL"), vec![0]),
            ("prompt answer", |report, _| drop(report.prompt_values.insert(String::from("region"), String::from("South"))), vec![1]),
            ("no prompt answer", |report, _| report.prompt_values.clear(), vec![1]),
            ("schema", |report, _| report.active_schema_name = Some(String::from("west")), vec![2]),
            ("database file", |_, profile| profile.driver_name = String::from("Other"), vec![0, 1, 2]),
            ("connection description", |_, profile| profile.description = Some(String::from("Other")), vec![]),
            ("connection removed", |_, profile| profile.name = String::from("Gone"), vec![0, 1, 2]),
        ];
        for (name, change, expected) in cases {
            let mut profile = test_connection_profile("Main");
            let mut report = report_with_results(&profile);
            change(&mut report, &mut profile);
            report.sync_query_states_to_report();
            assert_eq!(super::queries_needing_run(&report, &[profile]), expected, "after a change of: {name}");
        }
    }

    /// Checks that a query whose run did not end well still needs one, although it has an older result.
    #[test]
    fn a_query_that_did_not_finish_still_needs_a_run() {
        let profile = test_connection_profile("Main");
        let mut report = report_with_results(&profile);
        let inputs = super::query_run_inputs(&report, std::slice::from_ref(&profile));
        report.query_states[1].begin_run(inputs[1].clone());
        assert_eq!(super::queries_needing_run(&report, std::slice::from_ref(&profile)), vec![1]);

        run_all(&mut report, &profile);
        report.query_states[2].current_result = None;
        assert_eq!(super::queries_needing_run(&report, &[profile]), vec![2]);
    }

    /// Checks that an unsafe query is reviewed when it is to run, and only then.
    #[test]
    fn the_unsafe_review_covers_the_queries_that_run() {
        let profile = test_connection_profile("Main");
        let definition = report_with_queries(vec![
            connected_report_query("Read", "SELECT 1", "Main"),
            connected_report_query("Write", "DELETE FROM entries", "Main"),
        ]);
        let mut report = OpenReportState::new(1, definition, None, None, None, false, HashMap::new());
        let profiles = [profile];
        let reason = |report: &OpenReportState, selected: &[usize]| super::execution_context_review_reason(report, &profiles, selected);
        assert!(reason(&report, &[0]).is_none());
        assert!(reason(&report, &[1]).is_some());
        assert!(reason(&report, &[0, 1]).is_some());
        let review = super::UnsafeExecutionReview::for_execution(&report, &profiles, &[1]);
        assert_eq!(review.executable_queries.len(), 1, "Consent must not cover a query that was not shown.");
        assert_eq!(review.executable_queries[0].sql, "DELETE FROM entries");
        assert_ne!(review, super::UnsafeExecutionReview::for_execution(&report, &profiles, &[0, 1]));

        report.report.safe_mode = false;
        assert!(reason(&report, &[0]).is_some(), "Without Safe Mode every run is reviewed.");
    }

    /// Checks that prompt answers survive an edit unless their prompt asks for something else now.
    #[test]
    fn prompt_answers_survive_edits_that_do_not_concern_them() {
        let prompt = |name: &str, max: Option<usize>| {
            let mut config = crate::state::PromptStringConfig::default();
            config.max_length = max.map(|max| max.try_into().unwrap());
            crate::state::ReportPrompt {
                variable_name: name.to_string(),
                prompt_message: String::from("Which?"),
                help_text: None,
                data_type: crate::state::PromptDataType::String(config),
            }
        };
        let answers = HashMap::from(["kept", "changed", "removed"].map(|name| (name.to_string(), String::from("x"))));
        let old = [prompt("kept", None), prompt("changed", None), prompt("removed", None)];
        let mut reworded = prompt("kept", None);
        reworded.prompt_message = String::from("Which one?");
        let new = [reworded, prompt("changed", Some(3)), prompt("added", None)];
        let left = super::prompt_answers_after_edit(&answers, &old, &new);
        assert_eq!(left, HashMap::from([(String::from("kept"), String::from("x"))]));
    }

    /// Regression test: Verify report execution partitions queries by connection before dispatch.
    #[test]
    fn start_report_execution_partitions_queries_by_connection_before_dispatch() {
        /*
         * The scheduler still computes one linear execution order, but the
         * runtime must hand the worker layer connection-local batches so the
         * later concurrency work can run safely per database.
         */
        let report = report_with_queries(vec![
            connected_report_query("Alpha", "select 1", "Warehouse B"),
            connected_report_query("Beta", "select 2", "Warehouse A"),
            connected_report_query("Gamma", "select 3", "Warehouse B"),
        ]);
        let open_report = OpenReportState::new(1, report, None, None, None, false, HashMap::new());

        let (connection_order, pending_batches, batch_view_model) =
            partition_report_execution_batches(&open_report, 11, &[0, 1, 2]);

        assert_eq!(
            connection_order.into_iter().collect::<Vec<_>>(),
            vec![String::from("Warehouse B"), String::from("Warehouse A")],
            "Connections should keep the first-seen order from the scheduler output."
        );
        assert_eq!(
            pending_batches
                .get("Warehouse B")
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .collect::<Vec<_>>(),
            vec![0, 2],
            "The first connection batch should preserve the scheduler order within that connection."
        );
        assert_eq!(
            pending_batches
                .get("Warehouse A")
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .collect::<Vec<_>>(),
            vec![1],
            "The second connection batch should preserve its query order."
        );
        assert_eq!(
            batch_view_model.connection_sections.len(),
            2,
            "The seeded batch view model should include one status section per connection."
        );
        assert!(
            batch_view_model
                .query_rows
                .iter()
                .all(|row| matches!(row.status, QueryExecutionQueryStatusV1::Queued)),
            "All seeded batch rows should begin in the queued state before the first worker update."
        );
    }

    /// Regression test: batch-fatal failures should only clear the current connection batch.
    #[test]
    fn apply_batch_failure_policy_fails_only_the_current_batch_for_batch_fatal_errors() {
        /*
         * The report runner now groups queries by connection, so a failure in
         * one connection batch must not erase the queued work for another
         * connection. This test simulates the state after the first query in a
         * connection batch has already been dispatched and then checks that a
         * batch-fatal failure only affects the remainder of that one batch.
         */
        let report_definition = report_with_queries(vec![
            connected_report_query("Alpha", "select 1", "Warehouse A"),
            connected_report_query("Beta", "select 2", "Warehouse A"),
            connected_report_query("Gamma", "select 3", "Warehouse B"),
        ]);
        let report = OpenReportState::new(
            7,
            report_definition,
            None,
            None,
            None,
            false,
            HashMap::new(),
        );

        let (_connection_order, pending_batches, batch_view_model) =
            partition_report_execution_batches(&report, 11, &[0, 1, 2]);
        let mut pending_execution_batches = pending_batches
            .into_iter()
            .map(|(connection_name, mut queue)| {
                if connection_name == "Warehouse A" {
                    queue.pop_front().expect(
                        "The first dispatched query should be removed from the pending queue.",
                    );
                }
                ((report.id, 11, connection_name), queue)
            })
            .collect::<HashMap<_, _>>();

        let mut batch_state = Some(batch_view_model);
        let has_remaining_batches = super::apply_batch_failure_policy_to_view_model(
            &report.report.queries,
            &mut pending_execution_batches,
            &mut batch_state,
            report.id,
            11,
            "Warehouse A",
            "Alpha",
            QueryExecutionFailurePolicyV1::FailBatch,
            "Unable to execute query: syntax error",
        );

        assert!(
            has_remaining_batches,
            "A later connection batch should remain queued after the failed batch is removed."
        );
        assert!(
            !pending_execution_batches.contains_key(&(report.id, 11, String::from("Warehouse A"))),
            "The failed connection batch should be removed from the queue so it does not continue."
        );
        assert!(
            pending_execution_batches.contains_key(&(report.id, 11, String::from("Warehouse B"))),
            "A separate connection batch must remain queued after the failure."
        );

        let batch_state = batch_state
            .expect("The batch popup state should still be available while later batches run.");
        let alpha_row = batch_state
            .query_rows
            .iter()
            .find(|row| row.connection_name == "Warehouse A" && row.query_name == "Alpha")
            .expect("The failing query row should still be present in the popup state.");
        assert!(
            matches!(
                alpha_row.status,
                QueryExecutionQueryStatusV1::Failed {
                    non_recoverable: true
                }
            ),
            "The failing query should be marked batch-fatal in the popup row status."
        );

        let beta_row = batch_state
            .query_rows
            .iter()
            .find(|row| row.connection_name == "Warehouse A" && row.query_name == "Beta")
            .expect(
                "The later query in the same batch should still be present in the popup state.",
            );
        assert!(
            matches!(beta_row.status, QueryExecutionQueryStatusV1::Skipped),
            "The remainder of the failed batch should be skipped rather than retried."
        );

        let gamma_row = batch_state
            .query_rows
            .iter()
            .find(|row| row.connection_name == "Warehouse B" && row.query_name == "Gamma")
            .expect("The later connection batch should still be present in the popup state.");
        assert!(
            matches!(gamma_row.status, QueryExecutionQueryStatusV1::Queued),
            "A separate connection batch must remain queued after a batch-fatal failure."
        );

        let warehouse_a_section = batch_state
            .connection_sections
            .iter()
            .find(|section| section.connection_name == "Warehouse A")
            .expect("The failed connection should still have a status section in the popup state.");
        assert!(
            matches!(
                warehouse_a_section.status,
                QueryExecutionConnectionStatusV1::Failed { .. }
            ),
            "The failed connection section should reflect that the batch stopped."
        );
    }

    /// Regression test: the popup should surface live progress for a running batch.
    #[test]
    fn update_batch_progress_status_updates_the_matching_connection_section() {
        /*
         * The batch popup has to look live while the executor is still
         * working. The headline alone is not enough because the user needs to
         * see which connection is opening and which one is already running.
         */
        let mut batch_state = Some(QueryExecutionBatchViewModelV1 {
            execution_token: 11,
            headline: String::from("Fetching Data"),
            status_message: String::from("Preparing query batch"),
            connection_sections: vec![
                QueryExecutionConnectionSectionV1 {
                    connection_name: String::from("Warehouse A"),
                    status_text: String::from("Queued"),
                    status: QueryExecutionConnectionStatusV1::Closed,
                },
                QueryExecutionConnectionSectionV1 {
                    connection_name: String::from("Warehouse B"),
                    status_text: String::from("Queued"),
                    status: QueryExecutionConnectionStatusV1::Closed,
                },
            ],
            query_rows: vec![QueryExecutionQueryRowV1 {
                connection_name: String::from("Warehouse A"),
                query_name: String::from("Alpha"),
                status: QueryExecutionQueryStatusV1::Queued,
            }],
        });

        assert!(
            super::update_batch_progress_status(
                &mut batch_state,
                "Warehouse A",
                String::from("Connecting to warehouse.example.com"),
                String::from("Connecting to warehouse.example.com"),
                QueryExecutionConnectionStatusV1::Opening,
            ),
            "The connecting update should find the matching connection section."
        );
        assert!(
            super::update_batch_progress_status(
                &mut batch_state,
                "Warehouse A",
                String::from("Running queries..."),
                String::from("Running queries..."),
                QueryExecutionConnectionStatusV1::Open,
            ),
            "The running update should keep the same connection section in sync."
        );

        let batch_state = batch_state.expect("The batch popup state should still exist.");
        assert_eq!(
            batch_state.status_message, "Running queries...",
            "The popup-wide status line should follow the latest execution phase."
        );

        let warehouse_a_section = batch_state
            .connection_sections
            .iter()
            .find(|section| section.connection_name == "Warehouse A")
            .expect("The matching connection section should still be present.");
        assert_eq!(
            warehouse_a_section.status_text, "Running queries...",
            "The matching connection section should show the active phase text."
        );
        assert!(
            matches!(
                warehouse_a_section.status,
                QueryExecutionConnectionStatusV1::Open
            ),
            "The matching connection section should be marked open while work is still running."
        );

        let warehouse_b_section = batch_state
            .connection_sections
            .iter()
            .find(|section| section.connection_name == "Warehouse B")
            .expect("The unrelated connection section should still be present.");
        assert_eq!(
            warehouse_b_section.status_text, "Queued",
            "Other connections in the popup should remain unchanged."
        );
        assert!(
            matches!(
                warehouse_b_section.status,
                QueryExecutionConnectionStatusV1::Closed
            ),
            "Other connections in the popup should remain untouched."
        );
    }

    /// Regression test: a successful query should flip only its matching popup row to succeeded.
    #[test]
    fn mark_batch_query_row_succeeded_updates_only_the_matching_row() {
        /*
         * The popup needs to show one checkmark per completed query while the
         * rest of the batch keeps spinning. That makes mixed-duration batches
         * readable when one query finishes before another connection drains.
         */
        let mut batch_state = Some(QueryExecutionBatchViewModelV1 {
            execution_token: 12,
            headline: String::from("Fetching Data"),
            status_message: String::from("Running queries..."),
            connection_sections: vec![
                QueryExecutionConnectionSectionV1 {
                    connection_name: String::from("Warehouse A"),
                    status_text: String::from("Connecting to warehouse"),
                    status: QueryExecutionConnectionStatusV1::Opening,
                },
                QueryExecutionConnectionSectionV1 {
                    connection_name: String::from("Warehouse B"),
                    status_text: String::from("Queued"),
                    status: QueryExecutionConnectionStatusV1::Closed,
                },
            ],
            query_rows: vec![
                QueryExecutionQueryRowV1 {
                    connection_name: String::from("Warehouse A"),
                    query_name: String::from("Alpha"),
                    status: QueryExecutionQueryStatusV1::Running,
                },
                QueryExecutionQueryRowV1 {
                    connection_name: String::from("Warehouse A"),
                    query_name: String::from("Beta"),
                    status: QueryExecutionQueryStatusV1::Queued,
                },
                QueryExecutionQueryRowV1 {
                    connection_name: String::from("Warehouse B"),
                    query_name: String::from("Gamma"),
                    status: QueryExecutionQueryStatusV1::Queued,
                },
            ],
        });

        assert!(
            super::mark_batch_query_row_succeeded(&mut batch_state, "Warehouse A", "Alpha"),
            "The matching query row should be found and updated."
        );

        let batch_state = batch_state.expect("The batch popup state should still exist.");
        let alpha_row = batch_state
            .query_rows
            .iter()
            .find(|row| row.connection_name == "Warehouse A" && row.query_name == "Alpha")
            .expect("The matching row should still be present after the update.");
        assert!(
            matches!(alpha_row.status, QueryExecutionQueryStatusV1::Succeeded),
            "The matching row should switch to the succeeded state."
        );

        let beta_row = batch_state
            .query_rows
            .iter()
            .find(|row| row.connection_name == "Warehouse A" && row.query_name == "Beta")
            .expect("The later row in the same connection batch should still be present.");
        assert!(
            matches!(beta_row.status, QueryExecutionQueryStatusV1::Queued),
            "The helper should not change unrelated rows in the same connection batch."
        );

        let gamma_row = batch_state
            .query_rows
            .iter()
            .find(|row| row.connection_name == "Warehouse B" && row.query_name == "Gamma")
            .expect("The later row in a separate connection batch should still be present.");
        assert!(
            matches!(gamma_row.status, QueryExecutionQueryStatusV1::Queued),
            "The helper should leave other connection batches unchanged."
        );
    }

    /// Verifies the dirty-report prompt text includes the report title and correct action wording.
    #[test]
    fn dirty_report_prompt_text_matches_close_and_exit_copy() {
        let report_title = "My Report";

        // Test report-closing wording
        let close_prompt = dirty_report_prompt_text(report_title, &PostCloseAction::CloseReport(1));
        assert!(
            close_prompt.contains(report_title),
            "The prompt should include the report title."
        );
        assert!(
            close_prompt.contains("close the report"),
            "The prompt should mention closing the report."
        );
        assert!(
            close_prompt.contains("Saving will preserve your changes before close the report"),
            "The prompt should include the full save + close message."
        );

        // Test application-closing wording
        let exit_prompt = dirty_report_prompt_text(report_title, &PostCloseAction::ExitApplication);
        assert!(
            exit_prompt.contains(report_title),
            "The prompt should include the report title."
        );
        assert!(
            exit_prompt.contains("close the application"),
            "The prompt should mention closing the application."
        );
        assert!(
            exit_prompt.contains("Saving will preserve your changes before close the application"),
            "The prompt should include the full save + exit message."
        );
    }
}

#[relm4::component(pub(crate))]
impl SimpleComponent for AppModel {
    type Init = Rc<crate::application_services::ApplicationServices>;
    type Input = AppInput;
    type Output = ();

    view! {
        #[root]
        main_window = gtk::ApplicationWindow {
            #[watch]
            set_title: Some(&model.state.window_title()),
            set_default_width: 1400,
            set_default_height: 900,
        }
    }

    /// Builds the top-level window and launches the shell component.
    fn init(
        services: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        // Use the map containing bundled fonts for custom GTK layouts as well
        // as Cairo report output, avoiding platform-dependent font substitution.
        root.set_font_map(Some(&pangocairo::FontMap::default()));
        // Like every other Akhsia window, draw our own title bar and window buttons
        // instead of the host's native ones, so themes can style them.
        let header = gtk::HeaderBar::new();
        root.set_titlebar(Some(&header));
        let accelerators = install_accelerators(&root, sender.input_sender().clone());
        register_accelerators(&root);

        let mut state = AppState::default();
        let preference_store = PreferenceStore::open_or_default();
        state.settings = preference_store.settings().clone();
        // The Windows-style themes are only offered on Windows, so ignore a saved
        // choice elsewhere (for example a preferences file copied between machines).
        if cfg!(windows) {
            crate::windows_theme::apply(&crate::windows_theme::startup_id(&state.settings.appearance.theme));
        }
        let loaded_connection_profiles = preference_store
            .settings()
            .connection_profiles
            .iter()
            .cloned()
            .map(|mut profile| {
                profile.sync_connection_type_from_driver();
                profile
            })
            .collect::<Vec<_>>();
        state.replace_connection_profiles(loaded_connection_profiles.clone());
        state.selected_connection_name = loaded_connection_profiles
            .first()
            .map(|profile| profile.name.clone());
        let next_connection_id = loaded_connection_profiles
            .iter()
            .map(|profile| profile.id)
            .max()
            .unwrap_or(0)
            + 1;
        // Page layouts format their table cells with the saved default formats.
        crate::formatting::set_app_formats(state.settings.formats.clone());
        // The menu and the tables read the saved choice from here.
        crate::ui::workspace::table::set_freeze_header(
            state.settings.view.table_layout.freeze_header,
        );
        crate::ui::workspace::table::set_show_row_numbers(
            state.settings.view.table_layout.show_row_numbers,
        );
        // The template manager opens in the layout it was last left in, and reports changes of it.
        crate::ui::templates_window::install(state.settings.view.template_manager.layout, {
            let input_sender = sender.input_sender().clone();
            move |layout| input_sender.emit(AppInput::Command(ShellCommand::SetTemplateManagerLayout(layout)))
        });
        // The color picker reads its saved colors from here and sends changes back to be saved.
        crate::ui::color_picker::install(state.settings.colors.clone(), {
            let input_sender = sender.input_sender().clone();
            move |colors| {
                input_sender.emit(AppInput::Command(ShellCommand::SetColorSettings(colors)))
            }
        });
        let shell = ShellComponent::builder()
            .launch(state.clone())
            .forward(sender.input_sender(), AppInput::Shell);

        let state_window_at_start = state.settings.window.main;
        let state_assistant_placement = state.settings.window.assistant_panel;
        let state_assistant_attach_dir = state.settings.files.last_assistant_attach_dir.clone();
        let connection_profiles = Rc::new(RefCell::new(loaded_connection_profiles));
        let connection_manager = ConnectionManager::default();
        let sql_names = SqlNames::new(connection_profiles.clone(), connection_manager.clone(), {
            let input_sender = sender.input_sender().clone();
            move |request| input_sender.emit(AppInput::EditorNames(request))
        });
        let mut model = AppModel {
            services,
            scheduler_exit_pending: false,
            state,
            shell,
            accelerators,
            connection_profiles,
            connection_manager,
            window_tracker: Rc::new(crate::window_state::Tracker::new(state_window_at_start)),
            preference_store,
            sql_names,
            editor_connections: HashSet::new(),
            next_connection_id: Rc::new(Cell::new(next_connection_id)),
            next_report_id: 1,
            next_execution_token: 1,
            inflight_results: HashMap::new(),
            run_progress_waiting: false,
            inflight_query_indices: HashMap::new(),
            pending_execution_batches: HashMap::new(),
            approved_execution_queries: HashMap::new(),
            query_cancellations: HashMap::new(),
            assistant_runs: std::collections::BTreeSet::new(),
            pending_execution_connection_order: HashMap::new(),
            pending_save_flow: None,
            newer_widget_save_confirmed: HashSet::new(),
            newer_widget_save_prompt_open: false,
            undrawn_widgets_accepted: None,
        };
        let widgets = view_output!();
        // The window opens as it was left, as far as that fits.
        crate::window_state::restore(&root, &state_window_at_start);
        {
            let (tracker, window, input) = (model.window_tracker.clone(), root.clone(), sender.input_sender().clone());
            glib::timeout_add_seconds_local(1, move || {
                if let Some(main) = tracker.sample(&window) {
                    input.emit(AppInput::MainWindowChanged(main));
                }
                glib::ControlFlow::Continue
            });
        }
        model
            .connection_manager
            .retain_report_connections(&HashSet::new());
        model.sync_accelerators();

        /*
         * Keep the shell as a standalone child component so future app-level
         * concerns, such as dialogs or background workers, can evolve without
         * turning the window component into a monolith.
         */
        // The shell sits in an overlay, so that cards can slide in over the whole window.
        let window_overlay = gtk::Overlay::new();
        window_overlay.set_child(Some(model.shell.widget()));
        crate::ui::notifications::install(&window_overlay);
        match crate::assistant::service::current() {
            Some(assistant) => {
                let input = sender.input_sender().clone();
                let open_settings: Rc<dyn Fn()> = Rc::new(move || {
                    crate::ui::request_preferences_section("AI Assistant");
                    input.emit(AppInput::Command(ShellCommand::Preferences));
                });
                let placement = {
                    let input = sender.input_sender().clone();
                    crate::ui::assistant::dock::PanelPlacement {
                        initial: state_assistant_placement,
                        remember: Rc::new(move |placement| input.emit(AppInput::AssistantPlacementChanged(placement))),
                    }
                };
                let attach_folder = {
                    let folder = Rc::new(RefCell::new(state_assistant_attach_dir.clone()));
                    let input = sender.input_sender().clone();
                    crate::ui::assistant::dock::AttachFolder {
                        remembered: folder.clone(),
                        remember: Rc::new(move |path: PathBuf| {
                            if let Some(parent) = path.parent().filter(|parent| parent.is_dir()) {
                                *folder.borrow_mut() = Some(parent.display().to_string());
                            }
                            input.emit(AppInput::AssistantAttachedFile(path));
                        }),
                    }
                };
                root.set_child(Some(&crate::ui::assistant::dock::attach(
                    &assistant,
                    Rc::new(assistant_access::toolbox(&assistant, sender.input_sender().clone())),
                    &root,
                    &header,
                    &window_overlay,
                    open_settings,
                    attach_folder,
                    placement,
                )));
            }
            None => root.set_child(Some(&window_overlay)),
        }
        model
            .services
            .attach_shell(&root, sender.input_sender().clone());
        {
            let input_sender = sender.input_sender().clone();
            root.connect_close_request(move |_| {
                input_sender.emit(AppInput::RequestExitApplication);
                glib::Propagation::Stop
            });
        }
        install_main_window_keyboard_handler(&root, sender.input_sender().clone());
        install_main_window_scroll_zoom_handler(&root, sender.input_sender().clone());
        if should_offer_desktop_integration(&model.state.settings) {
            let prompt_parent = root.clone();
            let prompt_settings = model.state.settings.clone();
            let prompt_sender = sender.input_sender().clone();
            glib::idle_add_local_once(move || {
                show_desktop_integration_prompt(
                    &prompt_parent,
                    &prompt_settings,
                    {
                        let prompt_sender = prompt_sender.clone();
                        move || {
                            prompt_sender.emit(AppInput::InstallDesktopIntegration);
                        }
                    },
                    || {},
                );
            });
        }

        model.offer_analytics(&root, &window_overlay, sender.input_sender());
        crate::analytics::startup_ready();
        ComponentParts { model, widgets }
    }

    /// Applies shell events to application state and fans the updated state back down.
    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        match message {
            AppInput::Shell(output) => match output {
                ShellOutput::SetMainToolbarVisible(is_visible) => {
                    self.state.ui.show_main_toolbar = is_visible;
                    self.sync_shell_state();
                }
                ShellOutput::SetTableMinimapVisible(is_visible) => {
                    self.set_table_minimap_visible(is_visible);
                }
                ShellOutput::Command(command) => self.handle_command(command, &sender),
                ShellOutput::ReportSelectionChanged(selection) => {
                    self.apply_active_report_selection(selection);
                    self.sync_shell_state();
                    self.sync_accelerators();
                }
                ShellOutput::QueryTabSelected {
                    report_id,
                    query_index,
                } => {
                    self.select_report_query_tab(report_id, query_index);
                }
                ShellOutput::PageLayoutChanged {
                    report_id,
                    page_layout,
                } => {
                    if let Some(report) = self
                        .state
                        .loaded_reports
                        .iter_mut()
                        .find(|report| report.id == report_id)
                    {
                        report.set_page_layout_from_view(page_layout);
                        self.sync_shell_state();
                    }
                }
                ShellOutput::PageSetsEdited {
                    report_id,
                    page_layout,
                } => {
                    if let Some(report) = self
                        .state
                        .loaded_reports
                        .iter_mut()
                        .find(|report| report.id == report_id)
                    {
                        report.apply_page_set_edit(page_layout);
                        self.sync_shell_state();
                    }
                }
                ShellOutput::PageAssetsChanged { report_id, assets } => {
                    if let Some(report) = self
                        .state
                        .loaded_reports
                        .iter_mut()
                        .find(|report| report.id == report_id)
                    {
                        report.report.assets = assets;
                        self.sync_shell_state();
                    }
                }
                ShellOutput::PageAttachmentsChanged {
                    report_id,
                    attachments,
                } => {
                    if let Some(report) = self
                        .state
                        .loaded_reports
                        .iter_mut()
                        .find(|report| report.id == report_id)
                    {
                        // Each page set editor reports only what it has seen, so add to the report's set.
                        report.report.attachments.merge_from(attachments);
                        self.sync_shell_state();
                    }
                }
                ShellOutput::PageEditHistoryChanged {
                    report_id,
                    can_undo,
                    can_redo,
                    is_dirty,
                } => {
                    self.update_report_edit_history_state(report_id, can_undo, can_redo, is_dirty);
                }
            },
            AppInput::Command(command) => self.handle_command(command, &sender),
            AppInput::CreateReport(draft) => {
                self.create_report(draft, &sender);
            }
            AppInput::ReviewImportedReport(pending_import) => {
                self.review_imported_report(pending_import, &sender);
            }
            AppInput::SaveReportAs { report_id, path } => {
                self.save_report_as(report_id, path, &sender);
            }
            AppInput::ExportReport {
                path,
                request,
                export_settings,
                result_sender,
                cancel,
            } => {
                let _ = self
                    .preference_store
                    .set_export_dialog_settings(export_settings);
                self.export_active_report_async(
                    path,
                    request,
                    result_sender,
                    cancel,
                    sender.input_sender().clone(),
                );
            }
            AppInput::ExportReportFinished { path, result } => {
                if result.is_ok() {
                    self.remember_file_dialog_parent("files.last_export_dir", &path);
                }
            }
            AppInput::Assistant(errand) => errand.run(self, &sender),
            AppInput::EditReportQuery { report_id, draft } => {
                self.edit_report_query(report_id, draft, &sender);
            }
            AppInput::OpenReport { path } => {
                self.open_report(path, &sender);
            }
            AppInput::OpenImportedReport {
                path,
                report_definition,
            } => {
                self.finish_open_report(path, report_definition, &sender);
            }
            AppInput::RunReportAfterUnsafeReview { report_id, scope, consent } => {
                self.start_report_execution_after_review(report_id, scope, Some(consent), &sender);
            }
            AppInput::MainWindowChanged(main) => {
                if let Err(error) = self.preference_store.set_main_window(main) {
                    eprintln!("{error}");
                }
            }
            AppInput::AssistantAttachedFile(path) => {
                self.remember_file_dialog_parent("files.last_assistant_attach_dir", &path);
            }
            AppInput::AssistantPlacementChanged(placement) => {
                if let Err(error) = self.preference_store.set_assistant_placement(placement) {
                    eprintln!("{error}");
                }
            }
            AppInput::RequestExitApplication => {
                // What the window looks like now, so that a change in the last second is not lost.
                if let Some(main) = self.window_tracker.sample(&self.shell_root_window()) {
                    let _ = self.preference_store.set_main_window(main);
                }
                if self.services.tray_available() {
                    self.shell_root_window().set_visible(false);
                } else {
                    self.request_exit_application(&sender);
                }
            }
            AppInput::ExitFromTray => {
                // The window may be hidden in the tray, and the questions about unsaved reports need it.
                if self.state.loaded_reports.iter().any(|report| report.dirty) {
                    self.shell_root_window().present();
                }
                self.finish_exit_application(&sender);
            }
            AppInput::SchedulerExitChecked(result) => match result {
                Ok(false) => {
                    self.scheduler_exit_pending = false;
                    self.finish_exit_application(&sender);
                }
                Ok(true) => {
                    let window = self.shell_root_window();
                    window.present();
                    let accept = sender.input_sender().clone();
                    let cancel = sender.input_sender().clone();
                    scheduler_exit_dialog(
                        &window,
                        move || accept.emit(AppInput::ConfirmSchedulerExit),
                        move || cancel.emit(AppInput::CancelSchedulerExit),
                    )
                    .alert
                    .present();
                }
                Err(error) => {
                    self.scheduler_exit_pending = false;
                    show_error_dialog(
                        &self.shell_root_window(),
                        "Unable to Check Scheduled Jobs",
                        &error,
                    );
                }
            },
            AppInput::ConfirmSchedulerExit => {
                self.scheduler_exit_pending = false;
                self.finish_exit_application(&sender);
            }
            AppInput::CancelSchedulerExit => {
                self.scheduler_exit_pending = false;
            }
            AppInput::ResolveCloseDirtyReport {
                report_id,
                decision,
                final_action,
            } => {
                self.resolve_close_dirty_report(report_id, decision, final_action, &sender);
            }
            AppInput::ResolveExitDirtyReports { decision } => {
                self.resolve_exit_dirty_reports(decision, &sender);
            }
            AppInput::ConnectionProfilesUpdated(connection_profiles) => {
                if let Err(error) = self.replace_connections(connection_profiles, &sender) {
                    eprintln!("{error}");
                }
            }
            AppInput::ShowRunProgress => {
                self.run_progress_waiting = false;
                self.sync_shell_state();
            }
            AppInput::ExecutionUpdate(event) => {
                self.apply_execution_update(event, &sender);
            }
            AppInput::PromptValuesSubmitted { report_id, scope, values } => {
                self.apply_prompt_values_and_run(report_id, scope, values, &sender);
            }
            AppInput::PromptDismissed { report_id } => {
                // Backing out of the prompt with no data to show is when the "no data" card is due.
                if let Some(report) = self
                    .state
                    .loaded_reports
                    .iter_mut()
                    .find(|report| report.id == report_id)
                    && report.active_query_result().is_none()
                    && !report.execution_state.shows_overlay()
                {
                    report.data_load_stage = crate::state::DataLoadStage::BackedOut;
                    self.sync_shell_state();
                }
            }
            AppInput::ConnectionConnectFinished {
                connection_name,
                result,
            } => {
                self.apply_manual_connection_result(connection_name, result);
            }
            AppInput::EditorNames(request) => self.handle_editor_names(request, &sender),
            AppInput::SaveReportAsCanceled => {
                self.pending_save_flow = None;
            }
            AppInput::NewerWidgetSaveDeclined => {
                self.newer_widget_save_prompt_open = false;
                self.pending_save_flow = None;
            }
            AppInput::UndrawnWidgetsAccepted(command) => {
                self.undrawn_widgets_accepted = Some(command.clone());
                self.handle_command(command, &sender);
            }
            AppInput::NewerWidgetSaveConfirmed { report_id, resume } => {
                self.newer_widget_save_prompt_open = false;
                self.newer_widget_save_confirmed.insert(report_id);
                match resume {
                    NewerWidgetSaveResume::Save => self.handle_command(ShellCommand::Save, &sender),
                    NewerWidgetSaveResume::SaveAs(path) => {
                        self.save_report_as(report_id, path, &sender)
                    }
                    NewerWidgetSaveResume::SaveFlow => {
                        self.advance_pending_save_flow_with_sender(&sender)
                    }
                }
            }
            AppInput::ClearReportSelection => {
                if self.state.has_report_selection() {
                    // The query tab's own copy is what the rebuilt view reads.
                    self.apply_active_report_selection(Vec::new());
                    self.force_active_report_view_rebind();
                    self.sync_shell_state();
                    self.sync_accelerators();
                }
            }
            AppInput::SelectAllReportData { with_headers } => {
                if self.active_table_data_can_select_all() {
                    let selection = vec![if with_headers {
                        ReportSelection::AllWithHeaders
                    } else {
                        next_select_all_target(&self.state.selected_report_elements)
                    }];
                    self.apply_active_report_selection(selection);
                    self.force_active_report_view_rebind();
                    self.sync_shell_state();
                    self.sync_accelerators();
                }
            }
            AppInput::PreferenceChanged { key, value } => {
                if let Err(error) = self.change_preference(&key, value) {
                    if key == "scheduler.start_at_login" {
                        show_error_dialog(&self.shell_root_window(), "Login Startup", &error);
                    } else {
                        eprintln!("{error}");
                    }
                }
            }
            AppInput::InstallDesktopIntegration => match install_desktop_integration() {
                Ok(result) => {
                    if let Err(error) = self.preference_store.set_desktop_integration_state(
                        Some(result.last_ran_utc.clone()),
                        Some(result.desktop_file_path.display().to_string()),
                        Some(result.mime_file_path.display().to_string()),
                    ) {
                        eprintln!("{error}");
                    } else {
                        self.state.settings = self.preference_store.settings().clone();
                        self.sync_shell_state();
                    }

                    if !result.warnings.is_empty() {
                        eprintln!(
                            "Desktop integration completed with warnings:\n{}",
                            result.warnings.join("\n")
                        );
                    }
                }
                Err(error) => {
                    eprintln!("{error}");
                }
            },
            AppInput::SetDefaultDesktopApplication => {
                if let Err(error) = set_default_for_akh() {
                    eprintln!("{error}");
                }
            }
        }
    }
}

impl AppModel {
    /// Saves one changed preference and puts it into effect.
    fn change_preference(&mut self, key: &str, value: PreferenceValue) -> Result<(), String> {
        if key == "scheduler.start_at_login"
            && let PreferenceValue::Bool(enabled) = &value
        {
            crate::login_start::set_enabled(*enabled)?;
        }
        if let Err(error) = self.preference_store.set(key, value) {
            if key == "scheduler.start_at_login" {
                let _ = crate::login_start::set_enabled(self.state.settings.scheduler.start_at_login);
            }
            return Err(error);
        }
        self.state.settings = self.preference_store.settings().clone();
        if key.starts_with("analytics.") {
            crate::crash_reporting::apply(&self.state.settings.analytics);
            crate::analytics::apply(&self.state.settings.analytics);
            if key == "analytics.enabled" {
                crate::analytics::settings_snapshot(&self.state.settings);
                crate::analytics::environment_snapshot();
            }
        }
        crate::formatting::set_app_formats(self.state.settings.formats.clone());
        self.sync_shell_state();
        Ok(())
    }

    /// Saves a new list of connections and puts it into effect, even when saving fails.
    fn replace_connections(&mut self, connection_profiles: Vec<ConnectionProfile>, sender: &ComponentSender<Self>) -> Result<(), String> {
        let reconnect_profiles =
            access_mode_reconnect_profiles(&self.state.connection_profiles, &connection_profiles, &self.state.connection_runtime_states);
        let saved = self.preference_store.set_connection_profiles(connection_profiles.clone());
        self.apply_connection_profile_updates(connection_profiles);
        self.connection_manager.sync_profiles(&self.state.connection_profiles);
        for profile in reconnect_profiles {
            self.connect_profile(profile, sender);
        }
        self.sql_names.forget();
        self.sync_shell_state();
        self.sync_accelerators();
        saved
    }

    /// Applies connection definition edits and immediately updates open reports.
    fn apply_connection_profile_updates(&mut self, connection_profiles: Vec<ConnectionProfile>) {
        let previous_profiles = self.state.connection_profiles.clone();
        let previous_by_id = previous_profiles
            .iter()
            .map(|profile| (profile.id, profile.name.clone()))
            .collect::<HashMap<_, _>>();
        let updated_ids = connection_profiles
            .iter()
            .map(|profile| profile.id)
            .collect::<HashSet<_>>();
        let removed_names = previous_profiles
            .iter()
            .filter(|profile| !updated_ids.contains(&profile.id))
            .map(|profile| profile.name.clone())
            .collect::<HashSet<_>>();

        for profile in &previous_profiles {
            if !updated_ids.contains(&profile.id) {
                self.connection_manager.retire_connection(profile.id);
            }
        }

        self.state
            .replace_connection_profiles(connection_profiles.clone());
        if self.state.selected_connection_name.is_none() {
            self.state.selected_connection_name = self
                .state
                .connection_profiles
                .first()
                .map(|profile| profile.name.clone());
        }
        *self.connection_profiles.borrow_mut() = connection_profiles;

        for report in &mut self.state.loaded_reports {
            let Some(connection_name) = report.active_connection_name.clone() else {
                continue;
            };
            let connection_was_removed = removed_names.contains(&connection_name);
            let connection_was_renamed = previous_by_id.iter().any(|(id, previous_name)| {
                previous_name == &connection_name
                    && self
                        .state
                        .connection_profiles
                        .iter()
                        .find(|profile| profile.id == *id)
                        .map(|profile| profile.name.as_str())
                        != Some(connection_name.as_str())
            });

            if connection_was_removed || connection_was_renamed {
                revoke_report_query_approvals(&mut self.query_cancellations, report.id);
                self.approved_execution_queries
                    .retain(|(id, _, _), _| *id != report.id);
                report.active_connection_name = None;
                report.active_schema_name = None;
                report.active_execution_token = None;
                if matches!(report.execution_state, ExecutionState::Running { .. }) {
                    report.execution_state = ExecutionState::Idle;
                }
                report.mark_model_dirty();
            }
        }

        let schema_resolutions = self
            .state
            .loaded_reports
            .iter()
            .map(|report| {
                (
                    report.id,
                    self.resolve_report_schema(
                        report.active_connection_name.as_deref(),
                        report
                            .active_schema_name
                            .as_deref()
                            .or(report.report.selected_schema.as_deref()),
                    ),
                )
            })
            .collect::<HashMap<_, _>>();
        for report in &mut self.state.loaded_reports {
            if let Some(resolved_schema) = schema_resolutions.get(&report.id) {
                report.active_schema_name = resolved_schema.clone();
                report.report.selected_schema = resolved_schema.clone();
            }
        }
        self.sync_report_connection_usage();
    }

    /// Releases persistent database sessions as soon as their last owning report
    /// closes or changes connection. Inactive reports and all query-level targets
    /// still count; footer selection alone never owns a database session.
    fn sync_report_connection_usage(&mut self) {
        let names = self.connection_names_in_use();
        let ids = self
            .state
            .connection_profiles
            .iter()
            .filter(|profile| names.contains(&profile.name))
            .map(|profile| profile.id)
            .collect();
        self.connection_manager.retain_report_connections(&ids);
        self.state
            .connection_runtime_states
            .retain(|name, _| names.contains(name));
    }

    /// The connections that may be open: those of open reports, and those that an open SQL editor asked for.
    fn connection_names_in_use(&self) -> HashSet<String> {
        let mut names = open_report_connection_names(&self.state.loaded_reports);
        names.extend(self.editor_connections.iter().cloned());
        names
    }

    /// Does what an SQL editor needs to suggest names.
    fn handle_editor_names(&mut self, request: NamesRequest, sender: &ComponentSender<Self>) {
        match request {
            NamesRequest::Connect(name) => {
                let Some(profile) = self.state.connection_profile_by_name(&name).cloned() else { return };
                self.editor_connections.insert(name);
                self.connect_profile(profile, sender);
            }
            NamesRequest::Lost(name) => {
                if let Some(state) = self.state.connection_runtime_states.get_mut(&name).filter(|state| state.is_connected()) {
                    *state = ConnectionRuntimeState::Disconnected;
                }
                self.sync_shell_state();
            }
            NamesRequest::Closed => {
                self.editor_connections.clear();
                self.sync_report_connection_usage();
                self.sync_shell_state();
            }
        }
    }

    /// Returns why a report should be treated as unsafe before execution.
    fn unsafe_report_reason(report_definition: &ReportDefinition) -> Option<UnsafeReportReason> {
        let unsafe_statements = unsafe_statement_names_for_report(report_definition);

        if !report_definition.safe_mode {
            Some(UnsafeReportReason::SafeModeDisabled { unsafe_statements })
        } else if !unsafe_statements.is_empty() {
            Some(UnsafeReportReason::UnsafeSqlDetected { unsafe_statements })
        } else {
            None
        }
    }

    /// Pushes the latest application state into the running shell component.
    fn sync_shell_state(&self) {
        self.sql_names.connections_changed(&self.state.connection_runtime_states);
        /*
         * The shell is treated as a pure view over application state. Sending a
         * complete snapshot keeps child components consistent even when several
         * UI regions depend on the same state transition.
         */
        self.shell
            .sender()
            .send(ShellInput::SyncState(self.state.clone()))
            .expect("shell component should stay alive for the app lifetime");
    }

    /// Synchronizes accelerator enablement with the current application state.
    fn sync_accelerators(&self) {
        let has_loaded_report = !self.state.loaded_reports.is_empty();
        let active_connection_exists = self.state.active_connection_exists();

        self.accelerators.new_action.set_enabled(true);
        self.accelerators.open_action.set_enabled(true);
        self.accelerators
            .close_action
            .set_enabled(has_loaded_report);
        self.accelerators.save_action.set_enabled(has_loaded_report);
        self.accelerators
            .save_as_action
            .set_enabled(has_loaded_report);
        self.accelerators.export_action.set_enabled(
            self.state
                .active_report()
                .and_then(|report| report.active_query_result())
                .is_some(),
        );
        let view_action_state = action_state_for_state(&self.state);
        self.accelerators
            .print_action
            .set_enabled(view_action_state.can_print);
        self.accelerators
            .undo_action
            .set_enabled(has_loaded_report && view_action_state.can_undo);
        self.accelerators
            .redo_action
            .set_enabled(has_loaded_report && view_action_state.can_redo);
        self.accelerators
            .cut_action
            .set_enabled(view_action_state.can_cut);
        self.accelerators
            .copy_action
            .set_enabled(view_action_state.can_copy);
        self.accelerators
            .copy_with_formatting_action
            .set_enabled(view_action_state.can_copy_with_formatting);
        self.accelerators
            .paste_action
            .set_enabled(view_action_state.can_paste);
        self.accelerators
            .find_action
            .set_enabled(view_action_state.can_find);
        self.accelerators.preferences_action.set_enabled(true);
        self.accelerators
            .edit_query_action
            .set_enabled(has_loaded_report);
        self.accelerators
            .show_prompt_action
            .set_enabled(self.state.active_report_uses_defined_prompt_tokens());
        self.accelerators
            .refresh_data_action
            .set_enabled(active_connection_exists);
        self.accelerators.about_action.set_enabled(true);
        self.accelerators
            .cycle_next_report_action
            .set_enabled(has_loaded_report);
        self.accelerators
            .table_layout_action
            .set_enabled(has_loaded_report);
        self.accelerators
            .page_layout_action
            .set_enabled(has_loaded_report);
    }

    /// Asks the user once whether analytics may be sent, unless they already said so by turning it on.
    fn offer_analytics(
        &mut self,
        window: &gtk::ApplicationWindow,
        overlay: &gtk::Overlay,
        input: &relm4::Sender<AppInput>,
    ) {
        let analytics = &self.state.settings.analytics;
        if analytics.prompt_shown {
            return;
        }
        if analytics.enabled {
            // Whoever turned it on by hand has answered already.
            let _ = self.preference_store.set("analytics.prompt_shown", PreferenceValue::Bool(true));
            self.state.settings = self.preference_store.settings().clone();
            return;
        }
        let input = input.clone();
        crate::ui::analytics_prompt::show_later(window, overlay, move |allowed| {
            if allowed {
                input.emit(AppInput::PreferenceChanged {
                    key: String::from("analytics.enabled"),
                    value: PreferenceValue::Bool(true),
                });
            }
            input.emit(AppInput::PreferenceChanged {
                key: String::from("analytics.prompt_shown"),
                value: PreferenceValue::Bool(true),
            });
        });
    }

    /// Applies a shell or accelerator command to the running application state.
    fn handle_command(&mut self, command: ShellCommand, sender: &ComponentSender<Self>) {
        if let Some(name) = feature_name(&command) {
            crate::analytics::track("feature_used", serde_json::json!({ "name": name }));
        }
        match command {
            ShellCommand::Connect => {
                self.connect_footer_connection(sender);
            }
            ShellCommand::Disconnect => {
                if let Some(connection_name) =
                    self.state.footer_connection_name().map(str::to_string)
                {
                    if let Some(connection_id) = self
                        .state
                        .connection_profile_by_name(&connection_name)
                        .map(|profile| profile.id)
                    {
                        self.connection_manager.disconnect(connection_id);
                    }
                    self.state
                        .connection_runtime_states
                        .insert(connection_name, ConnectionRuntimeState::Disconnected);
                }
                self.sync_shell_state();
            }
            ShellCommand::RefreshData => {
                if let Some(report_id) = self.state.active_report_id {
                    self.request_report_refresh(report_id, sender);
                }
            }
            ShellCommand::CancelRefresh => {
                if let Some(report_id) = self.state.active_report_id {
                    self.cancel_report_execution(report_id);
                }
            }
            ShellCommand::SetFreezeHeader(enabled) => {
                if let Err(error) = self.preference_store.set(
                    "view.table_layout.freeze_header",
                    PreferenceValue::Bool(enabled),
                ) {
                    eprintln!("{error}");
                }
                self.state.settings = self.preference_store.settings().clone();
            }
            ShellCommand::SetTemplateManagerLayout(layout) => {
                if let Err(error) = self.preference_store.set(
                    "view.template_manager.layout",
                    PreferenceValue::String(layout.name().to_string()),
                ) {
                    eprintln!("{error}");
                }
                self.state.settings = self.preference_store.settings().clone();
            }
            ShellCommand::SetColorSettings(colors) => {
                if let Err(error) = self.preference_store.set_color_settings(colors) {
                    eprintln!("{error}");
                }
                self.state.settings = self.preference_store.settings().clone();
            }
            ShellCommand::SetShowRowNumbers(enabled) => {
                if let Err(error) = self.preference_store.set(
                    "view.table_layout.show_row_numbers",
                    PreferenceValue::Bool(enabled),
                ) {
                    eprintln!("{error}");
                }
                self.state.settings = self.preference_store.settings().clone();
            }
            ShellCommand::SetReportLayout(layout) => {
                self.state.set_active_report_layout(layout);
                self.sync_shell_state();
            }
            ShellCommand::CycleNextReport => {
                self.cycle_next_report();
                self.sync_shell_state();
            }
            ShellCommand::New => {
                let input_sender = sender.input_sender().clone();
                let connection_profiles = self.state.connection_profiles.clone();
                show_new_report_dialog(
                    &self.shell_root_window(),
                    &connection_profiles,
                    self.sql_names.clone(),
                    format!("Report{}", self.next_report_id),
                    move |draft| {
                        input_sender.emit(AppInput::CreateReport(draft));
                    },
                );
            }
            ShellCommand::EditQuery => {
                self.show_edit_report_dialog(sender, ReportDialogInitialTab::Query);
            }
            ShellCommand::EditQueryAtTab(initial_tab) => {
                self.show_edit_report_dialog(sender, initial_tab);
            }
            ShellCommand::Open => {
                let initial_dir = configured_dialog_dir(
                    self.state.settings.files.last_open_report_dir.as_deref(),
                );
                show_open_report_dialog(
                    &self.shell_root_window(),
                    initial_dir.as_deref(),
                    sender.input_sender().clone(),
                );
            }
            ShellCommand::Import => {
                let initial_dir = configured_dialog_dir(
                    self.state.settings.files.last_import_report_dir.as_deref(),
                );
                show_import_report_dialog(
                    &self.shell_root_window(),
                    initial_dir.as_deref(),
                    sender.input_sender().clone(),
                );
            }
            ShellCommand::Close => {
                self.request_close_active_report(sender);
            }
            ShellCommand::ManageTemplates => {
                crate::ui::templates_window::open(None, None);
            }
            ShellCommand::ManageConnections => {
                let input_sender = sender.input_sender().clone();
                show_manage_connections_window(
                    self.connection_profiles.clone(),
                    self.next_connection_id.clone(),
                    move |connection_profiles| {
                        input_sender.emit(AppInput::ConnectionProfilesUpdated(connection_profiles));
                    },
                );
            }
            ShellCommand::ManageSchedules => {
                let input = sender.input_sender().clone();
                crate::ui::scheduler_window::show(
                    self.services.database(),
                    self.services.scheduler_control(),
                    move || {
                        input.emit(AppInput::PreferenceChanged {
                            key: "scheduler.enabled".into(),
                            value: PreferenceValue::Bool(true),
                        });
                    },
                );
            }
            ShellCommand::EditActiveConnection => {
                let Some(connection_name) = self.state.footer_connection_name() else {
                    return;
                };
                let Some(connection_id) = self
                    .state
                    .connection_profile_by_name(connection_name)
                    .map(|profile| profile.id)
                else {
                    return;
                };
                let input_sender = sender.input_sender().clone();
                show_edit_connection_window(
                    &self.shell_root_window(),
                    connection_id,
                    self.connection_profiles.clone(),
                    self.next_connection_id.clone(),
                    move |connection_profiles| {
                        input_sender.emit(AppInput::ConnectionProfilesUpdated(connection_profiles));
                    },
                );
            }
            ShellCommand::ManagePrompts => {
                // Prompts are managed on the Prompts tab of the report editor.
                self.show_edit_report_dialog(sender, ReportDialogInitialTab::Prompts);
            }
            ShellCommand::ShowPrompt => {
                if let Some(report_id) = self.state.active_report_id {
                    self.show_report_prompt_window(report_id, RunScope::Needed, sender);
                }
            }
            ShellCommand::Save => {
                let Some(active_report) = self.state.active_report() else {
                    return;
                };

                if !active_report.has_known_file_path() {
                    let initial_dir = save_as_dialog_dir(
                        active_report,
                        self.state.settings.files.last_save_report_dir.as_deref(),
                    );
                    show_save_as_dialog(
                        &self.shell_root_window(),
                        active_report,
                        initial_dir.as_deref(),
                        sender.input_sender().clone(),
                    );
                    return;
                }

                let active_report_id = active_report.id;
                if self.confirm_newer_widget_save(
                    active_report_id,
                    NewerWidgetSaveResume::Save,
                    sender,
                ) {
                    return;
                }
                let Some(active_report) = self.state.active_report() else {
                    return;
                };
                let active_report_snapshot = active_report.file_path().map(|path| {
                    let report_definition = report_definition_for_save(active_report);
                    // Drawn from the report, under the redaction policy, and not copied from the window.
                    let preview = report_preview::preview_for_report(active_report, report_preview::default_policy());
                    (path.to_path_buf(), report_definition, preview)
                });

                if let Some((file_path, report_definition, preview)) = active_report_snapshot {
                    let preview_png = preview.as_ref().map(|preview| preview.png.clone());
                    let persisted = preview.as_ref().map(PersistedReportPreview::from_saved);
                    if let Err(error) = save_report(&file_path, &report_definition, persisted) {
                        eprintln!("{error}");
                        show_save_failed_dialog(
                            &self.shell_root_window(),
                            &report_definition.title,
                            &file_path,
                            &error,
                        );
                        return;
                    }

                    // The file has a new modification time, so its thumbnail is written again.
                    if let Some(png) = preview_png {
                        crate::thumbnail_cache::update_from_png(&file_path, png);
                    }
                    if let Some(active_report) = self.state.active_report_mut() {
                        apply_saved_runtime_fields(active_report, &report_definition);
                        active_report.mark_saved();
                        self.shell
                            .sender()
                            .send(ShellInput::MarkActiveEditSaved {
                                report_id: active_report.id,
                            })
                            .expect("shell component should stay alive for the app lifetime");
                    }
                    self.sync_shell_state();
                }
            }
            ShellCommand::SaveAs => {
                if let Some(active_report) = self.state.active_report() {
                    let initial_dir = save_as_dialog_dir(
                        active_report,
                        self.state.settings.files.last_save_report_dir.as_deref(),
                    );
                    show_save_as_dialog(
                        &self.shell_root_window(),
                        active_report,
                        initial_dir.as_deref(),
                        sender.input_sender().clone(),
                    );
                }
            }
            ShellCommand::Print => {
                if self.warn_about_undrawn_widgets(ShellCommand::Print, sender) {
                    return;
                }
                if let Some(active_report) = self.state.active_report()
                    && active_report.report.layout == ReportLayout::Page
                {
                    let window = self.shell_root_window();
                    match crate::ui::workspace::page_layout::renderer::output::plan_for_report(
                        &self.state,
                        active_report,
                    ) {
                        Some(plan) => crate::ui::workspace::page_layout::renderer::output::print_plan(
                            &window,
                            plan,
                            active_report.title(),
                        ),
                        None => crate::ui::workspace::page_layout::renderer::output::show_nothing_to_output(&window),
                    }
                }
            }
            ShellCommand::Export => {
                if self.warn_about_undrawn_widgets(ShellCommand::Export, sender) {
                    return;
                }
                if let Some(active_report) = self.state.active_report()
                    && active_report.active_query_result().is_some()
                {
                    let input_sender = sender.input_sender().clone();
                    show_export_options_dialog(
                        &self.shell_root_window(),
                        active_report.title(),
                        active_report.report.queries.len() > 1,
                        crate::ui::workspace::page_layout::renderer::output::plan_for_report(
                            &self.state,
                            active_report,
                        )
                        .map(|plan| plan.page_sets()),
                        active_report.report.layout == ReportLayout::Page,
                        self.state.settings.export_dialog.clone(),
                        move |path, request, export_settings, result_sender, cancel| {
                            input_sender.emit(AppInput::ExportReport {
                                path,
                                request,
                                export_settings,
                                result_sender,
                                cancel,
                            });
                        },
                    );
                }
            }
            ShellCommand::ActivateWindow(report_id) => {
                self.state.show_report(report_id);
                self.state.selected_report_elements.clear();
                self.sync_shell_state();
            }
            ShellCommand::SelectSchema(schema_name) => {
                let mut changed_report_id = None;
                if let Some(active_report) = self.state.active_report_mut() {
                    if active_report.active_schema_name == schema_name {
                        self.sync_shell_state();
                        self.sync_accelerators();
                        return;
                    }
                    active_report.active_schema_name = schema_name;
                    active_report.report.selected_schema = active_report.active_schema_name.clone();
                    active_report.mark_model_dirty();
                    changed_report_id = Some(active_report.id);
                }
                self.sync_shell_state();
                if let Some(report_id) = changed_report_id {
                    // Every query that names the schema has other SQL now, so those are the ones that run.
                    self.start_report_execution(report_id, RunScope::Needed, sender);
                }
            }
            ShellCommand::Copy => {
                self.copy_active_report_selection_to_clipboard();
            }
            ShellCommand::CopyWithFormatting => {
                crate::ui::workspace::table::copy_selection(CopyKind::WithFormatting);
            }
            ShellCommand::CopyRawValues => {
                crate::ui::workspace::table::copy_selection(CopyKind::RawValues);
            }
            ShellCommand::Undo => {
                self.shell
                    .sender()
                    .send(ShellInput::UndoActiveEdit)
                    .expect("shell component should stay alive for app lifetime");
            }
            ShellCommand::Redo => {
                self.shell
                    .sender()
                    .send(ShellInput::RedoActiveEdit)
                    .expect("shell component should stay alive for app lifetime");
            }
            ShellCommand::About => {
                show_about_window(&self.shell_root_window());
            }
            ShellCommand::Manual => {
                crate::ui::open_manual(self.shell_root_window().upcast_ref());
            }
            ShellCommand::KeyboardShortcuts => {
                crate::ui::shortcuts_dialog::present(&self.shell_root_window());
            }
            ShellCommand::Preferences => {
                let input_sender = sender.input_sender().clone();
                show_preferences_window(
                    &self.shell_root_window(),
                    self.preference_store.settings().clone(),
                    move |key, value| {
                        input_sender.emit(AppInput::PreferenceChanged { key, value });
                    },
                    {
                        let input_sender = sender.input_sender().clone();
                        move || {
                            input_sender.emit(AppInput::InstallDesktopIntegration);
                        }
                    },
                    {
                        let input_sender = sender.input_sender().clone();
                        move || {
                            input_sender.emit(AppInput::SetDefaultDesktopApplication);
                        }
                    },
                );
            }
            ShellCommand::Exit => self.request_exit_application(sender),
            _ => {}
        }

        self.sync_accelerators();
    }

    /// Returns the application window hosting the shell.
    ///
    /// The active window is not always the shell: while a dialog is open, or when no window has
    /// the keyboard focus, it is another window or none. The shell is then the application window
    /// that is still there.
    fn shell_root_window(&self) -> gtk::ApplicationWindow {
        let application = relm4::main_application();
        application
            .active_window()
            .and_downcast::<gtk::ApplicationWindow>()
            .or_else(|| {
                application
                    .windows()
                    .into_iter()
                    .find_map(|window| window.downcast::<gtk::ApplicationWindow>().ok())
            })
            .expect("the Akhsia shell should always have an application window")
    }

    /// Opens the combined report editor on the requested tab.
    fn show_edit_report_dialog(
        &self,
        sender: &ComponentSender<Self>,
        initial_tab: ReportDialogInitialTab,
    ) {
        let Some(active_report) = self.state.active_report().cloned() else {
            return;
        };
        let input_sender = sender.input_sender().clone();
        let connection_profiles = self.state.connection_profiles.clone();
        show_edit_query_dialog_at_tab(
            &self.shell_root_window(),
            &connection_profiles,
            self.sql_names.clone(),
            EditReportDraft {
                title: active_report.report.title.clone(),
                description: active_report.report.description.clone(),
                author: active_report.report.author.clone(),
                sql_variant: active_report
                    .report
                    .queries
                    .first()
                    .map(|query| query.sql_variant.clone())
                    .unwrap_or_else(|| active_report.report.sql_variant.clone()),
                query_text: active_report
                    .report
                    .queries
                    .first()
                    .map(|query| query.query_text.clone())
                    .unwrap_or_else(|| active_report.report.query_text.clone()),
                query_parts: active_report
                    .report
                    .queries
                    .first()
                    .map(|query| query.query_parts.clone())
                    .unwrap_or_else(|| active_report.report.query_parts.clone()),
                queries: active_report.report.queries_for_storage(),
                prompts: active_report.report.prompts.clone(),
                safe_mode: active_report.report.safe_mode,
                connection_name: active_report.active_connection_name.clone(),
                selected_schema: active_report.active_schema_name.clone(),
                query_diff: None,
            },
            active_report.report.prompts.clone(),
            initial_tab,
            move |draft| {
                input_sender.emit(AppInput::EditReportQuery {
                    report_id: active_report.id,
                    draft,
                });
            },
        );
    }

    /// Starts a manual connection attempt for the footer-selected connection.
    fn connect_footer_connection(&mut self, sender: &ComponentSender<Self>) {
        let Some(connection_name) = self.state.footer_connection_name().map(str::to_string) else {
            return;
        };
        let Some(connection_profile) = self
            .state
            .connection_profile_by_name(&connection_name)
            .cloned()
        else {
            return;
        };

        self.connect_profile(connection_profile, sender);
    }

    /// Opens or recreates a selected profile session and reports the result through the usual
    /// connection-status flow. Access-mode edits use this to replace an already-open session.
    fn connect_profile(
        &mut self,
        connection_profile: ConnectionProfile,
        sender: &ComponentSender<Self>,
    ) {
        self.sync_report_connection_usage();
        if !self.connection_names_in_use().contains(&connection_profile.name) {
            return;
        }
        let connection_name = connection_profile.name.clone();
        self.state
            .connection_runtime_states
            .insert(connection_name.clone(), ConnectionRuntimeState::Connecting);
        self.sync_shell_state();

        let receiver = self.connection_manager.connect(connection_profile);
        let input_sender = sender.input_sender().clone();
        glib::timeout_add_local(
            std::time::Duration::from_millis(EXECUTION_POLL_INTERVAL_MS),
            move || match receiver.try_recv() {
                Ok(result) => {
                    input_sender.emit(AppInput::ConnectionConnectFinished {
                        connection_name: connection_name.clone(),
                        result,
                    });
                    glib::ControlFlow::Break
                }
                Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(TryRecvError::Disconnected) => {
                    input_sender.emit(AppInput::ConnectionConnectFinished {
                        connection_name: connection_name.clone(),
                        result: {
                            crate::crash_reporting::report("connection.worker_stopped", "connecting");
                            Err(String::from("Connection worker stopped before connecting."))
                        },
                    });
                    glib::ControlFlow::Break
                }
            },
        );
    }

    /// Applies the result of a manual footer connection attempt to shell state.
    fn apply_manual_connection_result(
        &mut self,
        connection_name: String,
        result: Result<(), String>,
    ) {
        if !self.connection_names_in_use().contains(&connection_name) {
            // A connect response can arrive after its last report has closed.
            self.sync_report_connection_usage();
            self.sync_shell_state();
            self.sync_accelerators();
            return;
        }
        let runtime_state = match result {
            Ok(()) => ConnectionRuntimeState::Connected,
            Err(message) => ConnectionRuntimeState::Failed { message },
        };
        self.state
            .connection_runtime_states
            .insert(connection_name, runtime_state);
        self.sync_shell_state();
        self.sync_accelerators();
    }

    /// Resolves a saved schema name against the currently available connection schemas.
    fn resolve_report_schema(
        &self,
        connection_name: Option<&str>,
        saved_schema: Option<&str>,
    ) -> Option<String> {
        let connection_name = connection_name?;
        let profile = self.state.connection_profile_by_name(connection_name)?;
        let enabled_names = enabled_schema_names(profile);
        if enabled_names.is_empty() {
            return None;
        }
        if let Some(saved_schema) = saved_schema
            .map(str::trim)
            .filter(|schema| !schema.is_empty())
            && let Some(enabled_schema) = enabled_names
                .iter()
                .find(|schema| schema.as_str() == saved_schema)
        {
            return Some(enabled_schema.clone());
        }
        enabled_names.into_iter().next()
    }

    /// Copies the selected table-view cells for the active report to the clipboard.
    fn copy_active_report_selection_to_clipboard(&self) {
        // The table view copies a slice at a time and shows its progress when it is slow.
        if crate::ui::workspace::table::copy_selection(CopyKind::Plain) {
            return;
        }
        let Some(active_report) = self.state.active_report() else {
            return;
        };
        let Some(query_result) = active_report.active_query_result().map(AsRef::as_ref) else {
            return;
        };
        let Some(text) =
            selection_to_clipboard_text(
                query_result,
                &self.state.selected_report_elements,
                crate::ui::workspace::table::CellFormats::new(query_result, self.state.view_formats()).formatters(),
            )
        else {
            return;
        };

        let root_window = self.shell_root_window();
        gtk::prelude::WidgetExt::display(&root_window)
            .clipboard()
            .set_text(&text);
    }

    /// Returns whether the active report can accept table-wide selection.
    fn active_table_data_can_select_all(&self) -> bool {
        self.state.active_report_is_table_view()
            && self
                .state
                .active_report()
                .and_then(|report| report.active_query_result())
                .is_some_and(|result| !result.columns.is_empty() && !result.rows.is_empty())
    }

    /// Applies Ctrl-wheel zoom after accumulating smooth-scroll deltas.
    /// Forces the workspace to re-bind recycled table cells after external selection changes.
    fn force_active_report_view_rebind(&mut self) {
        let Some(active_report) = self.state.active_report_mut() else {
            return;
        };
        /*
         * Table clicks update the visible recycled cells locally before the
         * selection reaches AppState. Escape clears selection from the main
         * window instead, so changing the Arc identity gives the workspace a
         * cheap invalidation signal without adding global GTK widget handles.
         */
        active_report.replace_active_query_result_for_rebind();
    }

    /// Stores one table selection on the active report query tab.
    fn apply_active_report_selection(&mut self, selection: Vec<ReportSelection>) {
        self.state.selected_report_elements = selection.clone();
        let Some(active_report) = self.state.active_report_mut() else {
            return;
        };
        if let Some(query_state) = active_report
            .query_states
            .get_mut(active_report.active_query_index)
        {
            query_state.selection = selection;
        }
    }

    /// Selects one query result tab for the active report.
    fn select_report_query_tab(&mut self, report_id: u64, query_index: usize) {
        let Some(report) = self
            .state
            .loaded_reports
            .iter_mut()
            .find(|report| report.id == report_id)
        else {
            return;
        };

        if query_index >= report.query_states.len() {
            return;
        }

        report.active_query_index = query_index;
        self.state.selected_report_elements = report
            .query_states
            .get(query_index)
            .map(|query_state| query_state.selection.clone())
            .unwrap_or_default();
        self.sync_shell_state();
        self.sync_accelerators();
    }

    /// Creates a new in-memory report and makes it the active workspace window.
    fn create_report(&mut self, draft: NewReportDraft, sender: &ComponentSender<Self>) {
        let report_id = self.next_report_id;
        self.next_report_id += 1;
        let active_schema_name = self.resolve_report_schema(
            draft.connection_name.as_deref(),
            draft.selected_schema.as_deref(),
        );
        let queries = if draft.queries.is_empty() {
            vec![crate::state::ReportQuery::default_from_legacy(
                draft.sql_variant.clone(),
                draft.query_text.clone(),
                draft.query_parts.clone(),
                draft.connection_name.clone(),
            )]
        } else {
            draft.queries
        };
        let report_definition = ReportDefinition {
            title: draft.title,
            description: draft.description,
            author: draft.author,
            sql_variant: draft.sql_variant,
            query_text: draft.query_text.clone(),
            query_parts: draft.query_parts,
            safe_mode: draft.safe_mode,
            connection_name: draft.connection_name.clone(),
            queries,
            selected_schema: active_schema_name.clone(),
            layout: ReportLayout::Table,
            page_layout: None,
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: draft.prompts,
        };
        let prompt_validation = validate_report_prompts(&report_definition).prompts;

        let report = OpenReportState::new(
            report_id,
            report_definition,
            draft.connection_name,
            active_schema_name,
            None,
            true,
            prompt_validation,
        );

        self.state.loaded_reports.push(report);
        self.state.show_report(report_id);
        self.state.selected_report_elements.clear();
        self.sync_report_connection_usage();
        self.sync_shell_state();
        self.sync_accelerators();
        self.start_report_execution(report_id, RunScope::All, sender);
    }

    /// Opens the query editor pre-filled from a confirmed Cognos import.
    fn review_imported_report(
        &mut self,
        pending_import: PendingImport,
        sender: &ComponentSender<Self>,
    ) {
        self.remember_file_dialog_parent(
            "files.last_import_report_dir",
            &pending_import.source_path,
        );
        let title = pending_import
            .draft
            .title
            .clone()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| fallback_title_from_path(&pending_import.source_path));
        let connection_profiles = self.state.connection_profiles.clone();
        let input_sender = sender.input_sender().clone();
        show_imported_report_dialog(
            &self.shell_root_window(),
            &connection_profiles,
            self.sql_names.clone(),
            title,
            pending_import.draft.description,
            pending_import.draft.sql,
            pending_import.draft.converted_prompts,
            move |draft| {
                input_sender.emit(AppInput::CreateReport(draft));
            },
        );
    }

    /// Requests fresh data for every query, through the same safety gate used by all report runs.
    fn request_report_refresh(&mut self, report_id: u64, sender: &ComponentSender<Self>) {
        self.start_report_execution(report_id, RunScope::All, sender);
    }

    /// Applies one accepted query-editor draft to an existing in-memory report.
    fn edit_report_query(
        &mut self,
        report_id: u64,
        draft: EditReportDraft,
        sender: &ComponentSender<Self>,
    ) {
        let active_schema_name = self.resolve_report_schema(
            draft.connection_name.as_deref(),
            draft.selected_schema.as_deref(),
        );
        let Some(report) = self
            .state
            .loaded_reports
            .iter_mut()
            .find(|report| report.id == report_id)
        else {
            return;
        };

        /*
         * Editing the query is still only an in-memory document change, so the
         * saved file remains untouched until the user explicitly saves. The
         * fetched data, however, should immediately reflect the edited query,
         * while queries that still ask for the same data keep their results.
         */
        let reconciliation_inputs = {
            let old_queries = report.report.queries.clone();
            report.report.title = draft.title;
            report.report.description = draft.description;
            report.report.author = draft.author;
            report.report.queries = if draft.queries.is_empty() {
                vec![ReportQuery::default_from_legacy(
                    draft.sql_variant,
                    draft.query_text.clone(),
                    draft.query_parts,
                    draft.connection_name.clone(),
                )]
            } else {
                draft.queries
            };
            report.report.sync_legacy_query_fields_from_first_query();
            report.prompt_values =
                prompt_answers_after_edit(&report.prompt_values, &report.report.prompts, &draft.prompts);
            report.report.prompts = draft.prompts;
            report.report.safe_mode = draft.safe_mode;
            report.active_connection_name = report.report.connection_name.clone();
            report.active_schema_name = active_schema_name.clone();
            report.report.selected_schema = active_schema_name;
            report.prompt_validation = validate_report_prompts(&report.report).prompts;
            report.sync_query_states_to_report();
            report.mark_model_dirty();

            draft.query_diff.map(|query_diff| {
                let report_assets = report.report.assets.clone();
                let report_attachments = report.report.attachments.clone();
                let report_file_path = report.file_path.clone();
                let new_queries = report.report.queries.clone();
                (
                    query_diff,
                    old_queries,
                    report_assets,
                    report_attachments,
                    report_file_path,
                    new_queries,
                )
            })
        };

        // Reconcile page sets if query diff is present.
        if let Some((
            query_diff,
            old_queries,
            report_assets,
            report_attachments,
            report_file_path,
            new_queries,
        )) = reconciliation_inputs
        {
            self.reconcile_page_sets_for_query_changes(
                report_id,
                &old_queries,
                &new_queries,
                &query_diff,
                &report_assets,
                &report_attachments,
                report_file_path.as_deref(),
            );
        }

        self.sync_shell_state();
        self.sync_accelerators();
        self.start_report_execution(report_id, RunScope::Needed, sender);
    }

    /// Reconciles page sets with report queries after editor changes.
    ///
    /// This function:
    /// - Converts the current page layout to page set summaries
    /// - Reconciles page sets with the query diff
    /// - Persists the reconciled page sets back to the report's page layout
    /// - Refreshes shell state to reflect the updated layout
    fn reconcile_page_sets_for_query_changes(
        &mut self,
        report_id: u64,
        old_queries: &[ReportQuery],
        new_queries: &[ReportQuery],
        diff: &ReportEditorQueryDiffV2,
        assets: &ReportAssetsV1,
        attachments: &ReportAttachmentsV1,
        report_file_path: Option<&Path>,
    ) {
        // Get current page sets from the report's page layout
        let mut page_sets = {
            let Some(report) = self
                .state
                .loaded_reports
                .iter_mut()
                .find(|report| report.id == report_id)
            else {
                return;
            };

            match &report.report.page_layout {
                Some(layout) => {
                    // Convert the layout to page sets for reconciliation
                    let query_names: Vec<String> =
                        new_queries.iter().map(|q| q.name.clone()).collect();
                    let query_uuids: Vec<uuid::Uuid> =
                        new_queries.iter().map(|query| query.query_uuid).collect();
                    let query_ids: Vec<String> = query_uuids
                        .iter()
                        .map(|uuid| layout_adapter::query_key(*uuid))
                        .collect();
                    let runtime = PageLayoutQueryRuntime::from_query_results(&query_ids, &[]);
                    layout_adapter::page_sets_from_layout(
                        layout,
                        &query_names,
                        &query_uuids,
                        &runtime,
                        assets,
                        attachments,
                        report_file_path,
                    )
                }
                None => Vec::new(),
            }
        };

        // Reconcile page sets with the query diff
        let result =
            reconcile_query_page_sets(&mut page_sets, diff, assets, attachments, report_file_path);

        // Convert reconciled page sets back to a concrete layout
        let Some(report) = self
            .state
            .loaded_reports
            .iter_mut()
            .find(|report| report.id == report_id)
        else {
            return;
        };

        let new_layout = page_layout_from_page_sets(&page_sets, report.report.page_layout.as_ref());
        report.report.page_layout = Some(new_layout);

        // Store reconciliation result for debugging/testing
        report.query_page_set_reconciliation_result = Some(result);

        // Refresh shell state to reflect the updated layout.
        self.sync_shell_state();
    }

    /// Cancels one in-flight execution logically so later worker updates are ignored.
    fn cancel_report_execution(&mut self, report_id: u64) {
        revoke_report_query_approvals(&mut self.query_cancellations, report_id);
        self.approved_execution_queries
            .retain(|(id, _, _), _| *id != report_id);
        let Some(report_index) = self
            .state
            .loaded_reports
            .iter()
            .position(|report| report.id == report_id)
        else {
            return;
        };

        /*
         * Clearing the execution token acts as a request-id invalidation step.
         * The worker may continue briefly, but any later updates will no longer
         * match the active token and will therefore be ignored.
         */
        self.inflight_results
            .retain(|(existing_report_id, _, _), _| *existing_report_id != report_id);
        self.inflight_query_indices
            .retain(|(existing_report_id, _), _| *existing_report_id != report_id);
        clear_pending_execution_batches(
            &mut self.pending_execution_batches,
            &mut self.pending_execution_connection_order,
            &mut self.state.loaded_reports[report_index].query_execution_batch_state,
            report_id,
            None,
        );
        let report = &mut self.state.loaded_reports[report_index];
        report.active_execution_token = None;
        report.execution_state = if let Some(result) = report.active_query_result() {
            ExecutionState::Succeeded {
                row_count: result.row_count,
                duration_ms: 0,
            }
        } else {
            // Cancelling a fetch that produced nothing leaves the report with no data to show.
            report.data_load_stage = crate::state::DataLoadStage::BackedOut;
            ExecutionState::Idle
        };

        if let Some(connection_name) = report.active_connection_name.clone() {
            let runtime_state = if report.active_query_result().is_some() {
                ConnectionRuntimeState::Connected
            } else {
                ConnectionRuntimeState::Disconnected
            };
            self.state
                .connection_runtime_states
                .insert(connection_name, runtime_state);
        }

        self.sync_shell_state();
        self.sync_accelerators();
    }

    /// Opens one persisted report file and loads it into application state.
    fn open_report(&mut self, path: PathBuf, sender: &ComponentSender<Self>) {
        if self.activate_loaded_report_for_path(&path) {
            self.remember_file_dialog_parent("files.last_open_report_dir", &path);
            return;
        }

        let started = std::time::Instant::now();
        match import_report_with_version(&path) {
            Ok((report_definition, file_version)) => {
                log::info!(
                    "Opened report \"{}\" from {} (file version {file_version}, {} queries) in {} ms",
                    report_definition.title,
                    path.display(),
                    report_definition.queries.len(),
                    started.elapsed().as_millis()
                );
                track_report_opened(&report_definition, file_version, started.elapsed());
                self.check_connections_and_open_report(path, report_definition, sender);
            }
            Err(error) => {
                log::warn!("The report {} could not be opened: {error}", path.display());
                show_error_dialog(&self.shell_root_window(), "Open Report", &error);
            }
        }
    }

    /// Activates an already-loaded report whose on-disk path matches the selected path.
    fn activate_loaded_report_for_path(&mut self, path: &Path) -> bool {
        let selected_path = comparable_report_path(path);
        let Some(report_id) = self.state.loaded_reports.iter().find_map(|report| {
            let report_path = report.file_path()?;
            (comparable_report_path(report_path) == selected_path).then_some(report.id)
        }) else {
            return false;
        };

        self.state.show_report(report_id);
        self.state.selected_report_elements.clear();
        self.sync_shell_state();
        self.sync_accelerators();
        true
    }

    /// Checks missing connections before loading a report; execution performs the SQL review.
    fn check_connections_and_open_report(
        &mut self,
        path: PathBuf,
        report_definition: ReportDefinition,
        sender: &ComponentSender<Self>,
    ) {
        let missing_connections = missing_connection_names_for_report(
            &report_definition,
            &self.state.connection_profiles,
        );
        if !missing_connections.is_empty() {
            show_missing_connection_warning_dialog(
                &self.shell_root_window(),
                &missing_connections,
                path,
                report_definition,
                sender.input_sender().clone(),
            );
            return;
        }

        self.finish_open_report(path, report_definition, sender);
    }

    /// Finalizes one imported report after the missing-connection check passes.
    fn finish_open_report(
        &mut self,
        path: PathBuf,
        report_definition: ReportDefinition,
        sender: &ComponentSender<Self>,
    ) {
        self.remember_file_dialog_parent("files.last_open_report_dir", &path);
        // The thumbnail of the file is as good as the preview that was saved in it, until the report is drawn.
        crate::thumbnail_cache::update_from_file(&path);
        let report_id = self.next_report_id;
        self.next_report_id += 1;
        let connection_name = initial_report_connection_name(&report_definition);
        let active_schema_name = self.resolve_report_schema(
            connection_name.as_deref(),
            report_definition.selected_schema.as_deref(),
        );
        let mut report_definition = report_definition;
        report_definition.selected_schema = active_schema_name.clone();
        let should_run_initial_query = report_has_known_initial_connection(
            &report_definition,
            &self.state.connection_profiles,
        );
        let prompt_validation = validate_report_prompts(&report_definition).prompts;

        let report = OpenReportState::new(
            report_id,
            report_definition,
            connection_name,
            active_schema_name,
            Some(path),
            false,
            prompt_validation,
        );

        self.state.loaded_reports.push(report);
        self.state.show_report(report_id);
        self.state.selected_report_elements.clear();
        self.sync_report_connection_usage();
        self.sync_shell_state();

        if should_run_initial_query {
            self.start_report_execution(report_id, RunScope::All, sender);
        } else {
            self.sync_accelerators();
        }
    }

    /// Persists a report to the chosen Save As path and updates its in-memory path.
    /// Tells the user before a print or export that some widgets cannot be drawn by this version
    /// and will be missing from the output.
    ///
    /// Returns true when the question was shown, in which case the command continues from the
    /// answer. Returns false when there is nothing to warn about or the user already agreed.
    fn warn_about_undrawn_widgets(
        &mut self,
        command: ShellCommand,
        sender: &ComponentSender<Self>,
    ) -> bool {
        if self.undrawn_widgets_accepted.take().as_ref() == Some(&command) {
            return false;
        }
        let Some(names) = self
            .state
            .active_report()
            .and_then(|report| report.report.page_layout.as_ref())
            .map(|layout| layout.unknown_widget_names())
            .filter(|names| !names.is_empty())
        else {
            return false;
        };
        let accept_sender = sender.input_sender().clone();
        crate::ui::undrawn_widgets_dialog::build_undrawn_widgets_dialog(
            self.shell_root_window().upcast_ref(),
            &names,
            move || accept_sender.emit(AppInput::UndrawnWidgetsAccepted(command.clone())),
        )
        .window
        .present();
        true
    }

    /// Asks the user before a report that holds widgets from a newer version is saved, because
    /// saving writes them in this version's format and drops what it does not understand.
    ///
    /// Returns true when the question was shown, in which case the caller stops and the save
    /// continues from the answer. Returns false when the save can go ahead.
    fn confirm_newer_widget_save(
        &mut self,
        report_id: u64,
        resume: NewerWidgetSaveResume,
        sender: &ComponentSender<Self>,
    ) -> bool {
        let has_newer_widgets = self
            .state
            .loaded_reports
            .iter()
            .find(|report| report.id == report_id)
            .and_then(|report| report.report.page_layout.as_ref())
            .is_some_and(|layout| layout.has_widgets_from_newer_version());
        if !has_newer_widgets || self.newer_widget_save_confirmed.contains(&report_id) {
            return false;
        }
        if self.newer_widget_save_prompt_open {
            // The question is already on screen; a second Save does not ask it again.
            return true;
        }
        self.newer_widget_save_prompt_open = true;
        let (confirm_sender, decline_sender) =
            (sender.input_sender().clone(), sender.input_sender().clone());
        let parent = self.shell_root_window();
        crate::ui::version_mismatch_dialog::build_version_mismatch_dialog(
            Some(parent.upcast_ref()),
            move || {
                confirm_sender.emit(AppInput::NewerWidgetSaveConfirmed {
                    report_id,
                    resume: resume.clone(),
                })
            },
            move || decline_sender.emit(AppInput::NewerWidgetSaveDeclined),
        )
        .present();
        true
    }

    fn save_report_as(&mut self, report_id: u64, path: PathBuf, sender: &ComponentSender<Self>) {
        let path = normalize_report_path(&path);
        if self.confirm_newer_widget_save(
            report_id,
            NewerWidgetSaveResume::SaveAs(path.clone()),
            sender,
        ) {
            return;
        }
        let report_title = self
            .state
            .loaded_reports
            .iter()
            .find(|report| report.id == report_id)
            .map(|report| report.title().to_string())
            .unwrap_or_default();
        if self
            .persist_report_to_path(report_id, path.clone())
            .map_err(|error| {
                show_save_failed_dialog(&self.shell_root_window(), &report_title, &path, &error)
            })
            .is_err()
        {
            self.pending_save_flow = None;
            return;
        }

        if self.pending_save_flow.is_some() {
            self.advance_pending_save_flow_with_sender(sender);
        }
    }

    /// Starts the export on a background worker so the GTK main loop stays responsive.
    fn export_active_report_async(
        &self,
        path: PathBuf,
        request: ExportRequest,
        result_sender: std::sync::mpsc::Sender<crate::export::progress::ExportEvent>,
        cancel: crate::export::progress::ExportCancel,
        input_sender: relm4::Sender<AppInput>,
    ) {
        use crate::export::progress::ExportEvent;
        let normalized_path = normalize_export_request_path(&path, &request);
        let worker_receiver =
            spawn_export_worker(self.state.clone(), normalized_path.clone(), request.clone(), cancel);

        glib::timeout_add_local(
            Duration::from_millis(EXECUTION_POLL_INTERVAL_MS),
            move || {
                // What the export has said since the last look goes to the window, then, if it is over, how it went.
                loop {
                    match worker_receiver.try_recv() {
                        Ok(ExportEvent::Progress(status)) => {
                            let _ = result_sender.send(ExportEvent::Progress(status));
                        }
                        Ok(ExportEvent::Finished(result)) => {
                            let _ = result_sender.send(ExportEvent::Finished(result.clone()));
                            input_sender.emit(AppInput::ExportReportFinished {
                                path: normalized_path.clone(),
                                result,
                            });
                            return glib::ControlFlow::Break;
                        }
                        Err(TryRecvError::Empty) => return glib::ControlFlow::Continue,
                        Err(TryRecvError::Disconnected) => {
                            crate::crash_reporting::report("export.worker_stopped", "disconnected");
                            let result = Err(String::from("The export operation did not complete."));
                            let _ = result_sender.send(ExportEvent::Finished(result.clone()));
                            input_sender.emit(AppInput::ExportReportFinished {
                                path: normalized_path.clone(),
                                result,
                            });
                            return glib::ControlFlow::Break;
                        }
                    }
                }
            },
        );
    }

    /// Begins the close flow for the currently active report.
    fn request_close_active_report(&mut self, sender: &ComponentSender<Self>) {
        let Some(active_report) = self.state.active_report().cloned() else {
            return;
        };

        if !active_report.dirty {
            self.close_report(active_report.id);
            return;
        }

        show_dirty_report_dialog(
            &self.shell_root_window(),
            active_report.id,
            active_report.title(),
            PostCloseAction::CloseReport(active_report.id),
            sender.input_sender().clone(),
        );
    }

    /// Begins the close flow for the whole application window.
    fn request_exit_application(&mut self, sender: &ComponentSender<Self>) {
        // With a tray icon the schedules keep running, and when the whole session is ending nobody has chosen to stop
        // them: neither asks about them.
        if !crate::session_end::warns_about_schedules(true, self.services.tray_available(), crate::session_end::is_ending()) {
            self.finish_exit_application(sender);
            return;
        }
        if self.scheduler_exit_pending {
            return;
        }
        self.scheduler_exit_pending = true;
        let database = self.services.database();
        let input = sender.input_sender().clone();
        glib::spawn_future_local(async move {
            let result = relm4::spawn(async move {
                // Only a schedule that is switched on stops the reports from running.
                database
                    .lock()
                    .await
                    .jobs()
                    .await
                    .map(|jobs| jobs.iter().any(|job| job.enabled))
            })
            .await
            .unwrap_or_else(|error| Err(error.to_string()));
            input.emit(AppInput::SchedulerExitChecked(result));
        });
    }

    /// Runs the established unsaved-report checks after scheduler exit has been resolved.
    fn finish_exit_application(&mut self, sender: &ComponentSender<Self>) {
        let dirty_reports: Vec<(u64, String)> = self
            .state
            .loaded_reports
            .iter()
            .filter(|report| report.dirty)
            .map(|report| (report.id, report.title().to_string()))
            .collect();

        match dirty_reports.len() {
            0 => quit_application(),
            1 => {
                let (report_id, report_title) = dirty_reports[0].clone();
                show_dirty_report_dialog(
                    &self.shell_root_window(),
                    report_id,
                    &report_title,
                    PostCloseAction::ExitApplication,
                    sender.input_sender().clone(),
                );
            }
            _ => {
                let dirty_report_titles: Vec<String> = dirty_reports
                    .iter()
                    .map(|(_, title)| title.clone())
                    .collect();
                show_dirty_reports_exit_dialog(
                    &self.shell_root_window(),
                    &dirty_report_titles,
                    sender.input_sender().clone(),
                );
            }
        }
    }

    /// Handles the user's single-dirty-report prompt choice.
    fn resolve_close_dirty_report(
        &mut self,
        report_id: u64,
        decision: DirtyReportDecision,
        final_action: PostCloseAction,
        sender: &ComponentSender<Self>,
    ) {
        match decision {
            DirtyReportDecision::Cancel => {}
            DirtyReportDecision::DiscardChanges => self.finish_post_close_action(final_action),
            DirtyReportDecision::SaveChanges => {
                self.begin_pending_save_flow(vec![report_id], final_action, sender);
            }
        }
    }

    /// Handles the user's multi-dirty-report exit prompt choice.
    fn resolve_exit_dirty_reports(
        &mut self,
        decision: DirtyReportsExitDecision,
        sender: &ComponentSender<Self>,
    ) {
        match decision {
            DirtyReportsExitDecision::Cancel => {}
            DirtyReportsExitDecision::DiscardAll => quit_application(),
            DirtyReportsExitDecision::SaveAll => {
                let dirty_report_ids = self
                    .state
                    .loaded_reports
                    .iter()
                    .filter(|report| report.dirty)
                    .map(|report| report.id)
                    .collect();
                self.begin_pending_save_flow(
                    dirty_report_ids,
                    PostCloseAction::ExitApplication,
                    sender,
                );
            }
        }
    }

    /// Starts one queued save-before-close flow.
    fn begin_pending_save_flow(
        &mut self,
        report_ids: Vec<u64>,
        completion: PostCloseAction,
        sender: &ComponentSender<Self>,
    ) {
        self.pending_save_flow = Some(PendingSaveFlow {
            remaining_report_ids: report_ids,
            completion,
        });
        self.advance_pending_save_flow_with_sender(sender);
    }

    /// Continues the queued save-before-close flow.
    fn advance_pending_save_flow_with_sender(&mut self, sender: &ComponentSender<Self>) {
        loop {
            let Some(pending_save_flow) = self.pending_save_flow.as_mut() else {
                return;
            };

            if pending_save_flow.remaining_report_ids.is_empty() {
                let completion = pending_save_flow.completion.clone();
                self.pending_save_flow = None;
                self.finish_post_close_action(completion);
                return;
            }

            let report_id = pending_save_flow.remaining_report_ids.remove(0);
            let Some(report) = self
                .state
                .loaded_reports
                .iter()
                .find(|report| report.id == report_id)
                .cloned()
            else {
                continue;
            };

            if !report.dirty {
                continue;
            }

            if self.confirm_newer_widget_save(report_id, NewerWidgetSaveResume::SaveFlow, sender) {
                // Ask first; the report stays at the front of the flow until the user answers.
                if let Some(flow) = self.pending_save_flow.as_mut() {
                    flow.remaining_report_ids.insert(0, report_id);
                }
                return;
            }

            if let Some(existing_path) = report.file_path().map(|path| path.to_path_buf()) {
                if let Err(error) = self.persist_report_to_path(report_id, existing_path.clone()) {
                    self.pending_save_flow = None;
                    show_save_failed_dialog(
                        &self.shell_root_window(),
                        report.title(),
                        &existing_path,
                        &error,
                    );
                    return;
                }
                continue;
            }

            let initial_dir = save_as_dialog_dir(
                &report,
                self.state.settings.files.last_save_report_dir.as_deref(),
            );
            show_save_as_dialog(
                &self.shell_root_window(),
                &report,
                initial_dir.as_deref(),
                sender.input_sender().clone(),
            );
            return;
        }
    }

    /// Applies the final close or exit action once pending saves are complete.
    fn finish_post_close_action(&mut self, final_action: PostCloseAction) {
        match final_action {
            PostCloseAction::CloseReport(report_id) => self.close_report(report_id),
            PostCloseAction::ExitApplication => quit_application(),
        }
    }

    /// Removes one open report from memory and retargets the active window selection.
    fn close_report(&mut self, report_id: u64) {
        if let Some(report) = self.state.loaded_reports.iter().find(|report| report.id == report_id) {
            log::info!("Closed report \"{}\"", report.title());
        }
        revoke_report_query_approvals(&mut self.query_cancellations, report_id);
        self.approved_execution_queries
            .retain(|(id, _, _), _| *id != report_id);
        self.state
            .loaded_reports
            .retain(|report| report.id != report_id);
        match self.state.loaded_reports.first().map(|report| report.id) {
            Some(first) => self.state.show_report(first),
            None => self.state.active_report_id = None,
        }
        self.state.selected_report_elements.clear();
        self.sync_report_connection_usage();
        self.sync_shell_state();
        self.sync_accelerators();
    }

    /// Stores undo/redo availability reported by the active report view.
    fn update_report_edit_history_state(
        &mut self,
        report_id: u64,
        can_undo: bool,
        can_redo: bool,
        is_dirty: Option<bool>,
    ) {
        let Some(report) = self
            .state
            .loaded_reports
            .iter_mut()
            .find(|report| report.id == report_id)
        else {
            return;
        };

        report.can_undo = can_undo;
        report.can_redo = can_redo;
        if let Some(is_dirty) = is_dirty {
            report.set_view_history_dirty(is_dirty);
        }
        self.sync_shell_state();
        self.sync_accelerators();
    }

    /// Activates the next open report in window order for the Ctrl+Tab shortcut.
    fn cycle_next_report(&mut self) {
        if self.state.loaded_reports.is_empty() {
            return;
        }

        let next_index = self
            .state
            .active_report_id
            .and_then(|active_report_id| {
                self.state
                    .loaded_reports
                    .iter()
                    .position(|report| report.id == active_report_id)
            })
            .map(|index| (index + 1) % self.state.loaded_reports.len())
            .unwrap_or(0);

        self.state.show_report(self.state.loaded_reports[next_index].id);
        self.state.selected_report_elements.clear();
    }

    /// Persists one report definition to the supplied on-disk path.
    fn persist_report_to_path(&mut self, report_id: u64, path: PathBuf) -> Result<(), String> {
        let Some(report) = self
            .state
            .loaded_reports
            .iter()
            .find(|report| report.id == report_id)
            .cloned()
        else {
            return Ok(());
        };

        let started = std::time::Instant::now();
        let report_definition = report_definition_for_save(&report);
        let preview = report_preview::preview_for_report(&report, report_preview::default_policy());
        let preview_png = preview.as_ref().map(|preview| preview.png.clone());
        if let Err(error) = save_report(&path, &report_definition, preview.as_ref().map(PersistedReportPreview::from_saved)) {
            log::warn!("The report \"{}\" could not be saved to {}: {error}", report_definition.title, path.display());
            return Err(error);
        }
        log::info!("Saved report \"{}\" to {} in {} ms", report_definition.title, path.display(), started.elapsed().as_millis());
        if let Some(png) = preview_png {
            crate::thumbnail_cache::update_from_png(&path, png);
        }
        let remembered_path = path.clone();

        if let Some(report) = self
            .state
            .loaded_reports
            .iter_mut()
            .find(|report| report.id == report_id)
        {
            report.file_path = Some(path);
            apply_saved_runtime_fields(report, &report_definition);
            report.mark_saved();
            self.shell
                .sender()
                .send(ShellInput::MarkActiveEditSaved { report_id })
                .expect("shell component should stay alive for the app lifetime");
        }

        self.remember_file_dialog_parent("files.last_save_report_dir", &remembered_path);
        self.sync_shell_state();
        self.sync_accelerators();
        Ok(())
    }

    /// Remembers the parent folder for a file chooser preference key.
    fn remember_file_dialog_parent(&mut self, key: &'static str, path: &Path) {
        let Some(parent) = path.parent().filter(|parent| parent.is_dir()) else {
            return;
        };

        let value = parent.to_string_lossy().to_string();
        if let Err(error) = self
            .preference_store
            .set(key, PreferenceValue::OptionalString(Some(value)))
        {
            eprintln!("{error}");
            return;
        }

        /*
         * The shell renders from AppState, not directly from PreferenceStore.
         * Keep the state snapshot in sync after persistence succeeds so the
         * next dialog opened in this process uses the updated folder.
         */
        self.state.settings = self.preference_store.settings().clone();
    }

    /// Persists and applies the table minimap visibility preference.
    fn set_table_minimap_visible(&mut self, is_visible: bool) {
        if let Err(error) = self.preference_store.set(
            "view.table_layout.show_minimap",
            PreferenceValue::Bool(is_visible),
        ) {
            eprintln!("{error}");
            return;
        }
        self.state.settings = self.preference_store.settings().clone();
        self.sync_shell_state();
    }

    /// Starts a background query execution for the supplied report id when a
    /// known saved connection is available.
    /// Starts a run of the queries in `scope`. A run still going on is cancelled; its unfinished queries count as needed.
    fn start_report_execution(&mut self, report_id: u64, scope: RunScope, sender: &ComponentSender<Self>) {
        self.sync_report_connection_usage();
        // A superseded batch must not enqueue edited SQL while the new run is
        // waiting for consent. Already-dispatched work keeps its original SQL;
        // invalidating its token prevents its callbacks from scheduling more.
        if self
            .state
            .loaded_reports
            .iter()
            .any(|report| report.id == report_id && report.active_execution_token.is_some())
        {
            self.cancel_report_execution(report_id);
        }
        self.start_report_execution_after_review(report_id, scope, None, sender);
    }

    /// Validates execution inputs and consumes an optional approval for this run only.
    fn start_report_execution_after_review(
        &mut self,
        report_id: u64,
        scope: RunScope,
        mut consent: Option<ExecutionConsent>,
        sender: &ComponentSender<Self>,
    ) {
        let Some(report_index) = self
            .state
            .loaded_reports
            .iter()
            .position(|report| report.id == report_id)
        else {
            return;
        };

        let selected = {
            let report = &self.state.loaded_reports[report_index];
            match scope {
                RunScope::All => all_query_indices(report),
                RunScope::Needed => queries_needing_run(report, &self.state.connection_profiles),
            }
        };
        if selected.is_empty() {
            // Every result is still the right one, so an error or progress card from before has nothing to say.
            let report = &mut self.state.loaded_reports[report_index];
            report.data_load_stage = crate::state::DataLoadStage::Fetching;
            report.execution_state = ExecutionState::Succeeded {
                row_count: report.active_query_result().map_or(0, |result| result.row_count),
                duration_ms: 0,
            };
            self.sync_shell_state();
            self.sync_accelerators();
            return;
        }

        // Whatever the report was waiting on, it is being checked again now.
        self.state.loaded_reports[report_index].data_load_stage =
            crate::state::DataLoadStage::Checking;

        if let Some(blocker) = self.prompt_execution_blocker(report_index) {
            self.show_prompt_execution_error(report_index, blocker);
            self.sync_shell_state();
            self.sync_accelerators();
            return;
        }

        if let Some(query_name) = self.schema_execution_blocker(report_index) {
            self.show_schema_execution_error(report_index, &query_name);
            self.sync_shell_state();
            self.sync_accelerators();
            return;
        }

        if self.report_needs_prompt_values(report_index) {
            self.state.loaded_reports[report_index].data_load_stage =
                crate::state::DataLoadStage::PromptShowing;
            // A card from an earlier back-out goes away while the prompt is up.
            self.sync_shell_state();
            self.show_report_prompt_window(report_id, scope, sender);
            return;
        }

        // Review after collecting prompt values so their submission cannot bypass
        // consent or force the user to approve the same run twice. No token or
        // database work is created until this exact execution has been approved.
        let report = &self.state.loaded_reports[report_index];
        let review = UnsafeExecutionReview::for_execution(report, &self.state.connection_profiles, &selected);
        let reason = execution_context_review_reason(report, &self.state.connection_profiles, &selected);
        if reason.is_some() && consent.as_ref().map(|consent| &consent.review) != Some(&review) {
            show_unsafe_report_execution_dialog(
                &self.shell_root_window(),
                report,
                reason.expect("Unsafe execution needs a reason"),
                review,
                scope,
                sender.input_sender().clone(),
            );
            return;
        }

        let execution_token = self.next_execution_token;
        self.next_execution_token += 1;
        let selected_schema = self.state.loaded_reports[report_index]
            .active_schema_name
            .clone();
        self.state.loaded_reports[report_index]
            .report
            .selected_schema = selected_schema;

        // Seal the exact prepared SQL and parameters now. Dispatch never rebuilds
        // SQL from mutable report state after a review has been accepted.
        let report = &self.state.loaded_reports[report_index];
        let queries = report_queries_for_review(&report.report);
        let run_inputs = query_run_inputs(report, &self.state.connection_profiles);
        for &index in &selected {
            if let Some(query_state) = self.state.loaded_reports[report_index].query_states.get_mut(index) {
                query_state.begin_run(run_inputs[index].clone());
            }
        }
        let mut approved = Vec::with_capacity(selected.len());
        for &index in &selected {
            let definition = &queries[index];
            let payload = run_inputs[index].query.clone();
            let result = if let Some(consent) = consent.as_mut() {
                crate::query_execution::ApprovedQuery::after_review(payload, consent)
            } else {
                crate::query_execution::ApprovedQuery::read_only(payload, &definition.sql_variant)
            };
            match result {
                Ok(query) => approved.push((index, query)),
                Err(message) => {
                    // Fail closed if inputs diverge from the review; no request
                    // from this run has reached a worker at this point.
                    let query_name = definition.name.clone();
                    self.fail_report_execution_before_enqueue(
                        report_index,
                        execution_token,
                        query_name,
                        message,
                    );
                    self.sync_shell_state();
                    return;
                }
            }
        }
        revoke_report_query_approvals(&mut self.query_cancellations, report_id);
        self.approved_execution_queries
            .retain(|(id, _, _), _| *id != report_id);
        for (index, query) in approved {
            self.query_cancellations
                .entry(report_id)
                .or_default()
                .push(query.cancellation_handle());
            self.approved_execution_queries
                .insert((report_id, execution_token, index), query);
        }

        let query_count = self.state.loaded_reports[report_index]
            .query_states
            .len()
            .max(self.state.loaded_reports[report_index].report.queries.len())
            .max(1);
        let has_loaded_results = self.state.loaded_reports[report_index]
            .query_states
            .iter()
            .any(|query_state| query_state.current_result.is_some());
        let active_query_index = self.state.loaded_reports[report_index].active_query_index;
        let execution_order = if has_loaded_results {
            refresh_query_execution_order(query_count, active_query_index)
        } else {
            initial_query_execution_order(query_count)
        };
        let execution_order: Vec<usize> = execution_order.into_iter().filter(|index| selected.contains(index)).collect();

        let (connection_order, connection_batches, batch_view_model) = {
            let report = &self.state.loaded_reports[report_index];
            partition_report_execution_batches(report, execution_token, &execution_order)
        };

        self.inflight_results
            .retain(|(existing_report_id, _, _), _| *existing_report_id != report_id);
        self.inflight_query_indices
            .retain(|(existing_report_id, _), _| *existing_report_id != report_id);
        clear_pending_execution_batches(
            &mut self.pending_execution_batches,
            &mut self.pending_execution_connection_order,
            &mut self.state.loaded_reports[report_index].query_execution_batch_state,
            report_id,
            Some(execution_token),
        );
        self.pending_execution_connection_order
            .insert((report_id, execution_token), connection_order);
        for (connection_name, connection_queue) in connection_batches {
            self.pending_execution_batches.insert(
                (report_id, execution_token, connection_name),
                connection_queue,
            );
        }

        self.state.loaded_reports[report_index].active_execution_token = Some(execution_token);
        self.state.loaded_reports[report_index].data_load_stage =
            crate::state::DataLoadStage::Fetching;
        self.state.loaded_reports[report_index].execution_state = ExecutionState::Running {
            headline: String::from("Fetching Data"),
            detail: String::from("Preparing query batch"),
        };
        self.state.loaded_reports[report_index].query_execution_batch_state =
            Some(batch_view_model);
        self.sync_shell_state();
        self.sync_accelerators();

        self.enqueue_next_report_query_execution(report_id, execution_token, sender);
    }

    /// Enqueues the next query in a report execution batch, if any remain.
    fn enqueue_next_report_query_execution(
        &mut self,
        report_id: u64,
        execution_token: u64,
        sender: &ComponentSender<Self>,
    ) -> bool {
        let connection_name = {
            let Some(connection_order) = self
                .pending_execution_connection_order
                .get_mut(&(report_id, execution_token))
            else {
                return false;
            };

            loop {
                let Some(connection_name) = connection_order.front().cloned() else {
                    return false;
                };
                let queue_key = (report_id, execution_token, connection_name.clone());
                let queue_is_empty = self
                    .pending_execution_batches
                    .get(&queue_key)
                    .is_none_or(VecDeque::is_empty);
                if queue_is_empty {
                    connection_order.pop_front();
                    self.pending_execution_batches.remove(&queue_key);
                    continue;
                }

                break connection_name;
            }
        };

        let queue_key = (report_id, execution_token, connection_name.clone());
        let Some(query_index) = self
            .pending_execution_batches
            .get_mut(&queue_key)
            .and_then(VecDeque::pop_front)
        else {
            return false;
        };

        let Some(report_index) = self
            .state
            .loaded_reports
            .iter()
            .position(|report| report.id == report_id)
        else {
            return false;
        };

        if self.state.loaded_reports[report_index].active_execution_token != Some(execution_token) {
            return false;
        }

        let query_name = report_query_name(&self.state.loaded_reports[report_index], query_index);

        let Some(connection_profile) = self
            .state
            .connection_profile_by_name(&connection_name)
            .cloned()
        else {
            self.state
                .connection_runtime_states
                .insert(connection_name, ConnectionRuntimeState::MissingDefinition);
            self.fail_report_execution_before_enqueue(
                report_index,
                execution_token,
                query_name,
                String::from("The selected connection no longer exists."),
            );
            self.sync_shell_state();
            self.sync_accelerators();
            return false;
        };

        let host = crate::query_execution::connection_target_label(&connection_profile);
        let Some(query) =
            self.approved_execution_queries
                .remove(&(report_id, execution_token, query_index))
        else {
            self.fail_report_execution_before_enqueue(
                report_index,
                execution_token,
                query_name,
                String::from("This query has no approval for the current execution."),
            );
            self.sync_shell_state();
            return false;
        };

        let running_state = ExecutionState::Running {
            headline: String::from("Fetching Data"),
            detail: format!("Connecting to {host} for query \"{query_name}\""),
        };
        {
            let report = &mut self.state.loaded_reports[report_index];
            report.execution_state = running_state.clone();
            if let Some(query_state) = report.query_states.get_mut(query_index) {
                query_state.execution_state = running_state;
            }
        }
        self.inflight_query_indices
            .insert((report_id, execution_token), query_index);
        self.state.connection_runtime_states.insert(
            connection_profile.name.clone(),
            ConnectionRuntimeState::Connecting,
        );
        self.sync_shell_state();
        self.sync_accelerators();

        let input_sender = sender.input_sender().clone();
        let connection_manager = self.connection_manager.clone();
        let connection_name_for_sender = connection_name.clone();
        glib::timeout_add_local_once(
            std::time::Duration::from_millis(EXECUTION_START_DELAY_MS),
            move || {
                if query.is_cancelled() {
                    return;
                }
                let receiver = connection_manager.enqueue_report_execution(
                    report_id,
                    execution_token,
                    connection_name_for_sender.clone(),
                    query_index,
                    connection_profile,
                    query,
                );
                glib::timeout_add_local(
                    std::time::Duration::from_millis(EXECUTION_POLL_INTERVAL_MS),
                    move || {
                        /*
                         * Draining the entire channel in one GTK tick can starve
                         * redraws, which makes the refresh overlay appear late
                         * and can look like a UI freeze during F5 refreshes.
                         * Process a bounded batch, then yield back to GTK so
                         * painting and input keep moving.
                         */
                        for _ in 0..MAX_EXECUTION_EVENTS_PER_POLL {
                            match receiver.try_recv() {
                                Ok(event) => input_sender.emit(AppInput::ExecutionUpdate(event)),
                                Err(TryRecvError::Empty) => return glib::ControlFlow::Continue,
                                Err(TryRecvError::Disconnected) => {
                                    return glib::ControlFlow::Break;
                                }
                            }
                        }
                        glib::ControlFlow::Continue
                    },
                );
            },
        );
        true
    }

    /// Fails one execution batch before a worker query has been enqueued.
    fn fail_report_execution_before_enqueue(
        &mut self,
        report_index: usize,
        execution_token: u64,
        query_name: String,
        message: String,
    ) {
        let report_id = self.state.loaded_reports[report_index].id;
        revoke_report_query_approvals(&mut self.query_cancellations, report_id);
        self.approved_execution_queries
            .retain(|(id, token, _), _| *id != report_id || *token != execution_token);
        clear_pending_execution_batches(
            &mut self.pending_execution_batches,
            &mut self.pending_execution_connection_order,
            &mut self.state.loaded_reports[report_index].query_execution_batch_state,
            report_id,
            Some(execution_token),
        );
        self.inflight_query_indices
            .remove(&(report_id, execution_token));
        self.inflight_results
            .retain(|(existing_report_id, existing_token, _), _| {
                *existing_report_id != report_id || *existing_token != execution_token
            });
        self.state.loaded_reports[report_index].active_execution_token = None;
        self.state.loaded_reports[report_index].execution_state = ExecutionState::Failed {
            headline: String::from("Error Fetching Data"),
            message: format!("Query \"{query_name}\": {message}"),
            actions: vec![ExecutionErrorAction::EditQuery, ExecutionErrorAction::Retry],
            kind: None,
        };
    }

    /// Returns whether the report has prompt tokens that still need runtime values.
    fn report_needs_prompt_values(&self, report_index: usize) -> bool {
        let report = &self.state.loaded_reports[report_index];
        used_prompts(&report.report)
            .iter()
            .any(|prompt| !report.prompt_values.contains_key(&prompt.variable_name))
    }

    /// Returns the prompt validation issue that should stop execution, if any.
    fn prompt_execution_blocker(&self, report_index: usize) -> Option<PromptExecutionBlocker> {
        let report = &self.state.loaded_reports[report_index];
        let validation_report = crate::prompt_validation::PromptValidationReport {
            prompts: report.prompt_validation.clone(),
        };
        validate_prompt_references(&report.report, &validation_report)
    }

    /// Returns the query name that should block execution for a missing schema.
    fn schema_execution_blocker(&self, report_index: usize) -> Option<String> {
        let report = &self.state.loaded_reports[report_index];
        if !report_uses_selected_schema(&report.report) {
            return None;
        }
        if report.active_schema_name.is_some() {
            return None;
        }
        selected_schema_query_name(&report.report)
    }

    /// Shows a prompt-related error in the same floating card used for query failures.
    fn show_prompt_execution_error(
        &mut self,
        report_index: usize,
        blocker: PromptExecutionBlocker,
    ) {
        let actions = if blocker.manage_prompts_only() {
            vec![ExecutionErrorAction::ManagePrompts]
        } else {
            vec![
                ExecutionErrorAction::EditQuery,
                ExecutionErrorAction::ManagePrompts,
            ]
        };
        self.state.loaded_reports[report_index].execution_state = ExecutionState::Failed {
            headline: String::from("Prompt Error"),
            message: blocker.message(),
            actions,
            kind: None,
        };
    }

    /// Shows the missing-schema error card for reports using the reserved schema token.
    fn show_schema_execution_error(&mut self, report_index: usize, query_name: &str) {
        self.state.loaded_reports[report_index].execution_state = ExecutionState::Failed {
            headline: String::from("Schema Error"),
            message: format!(
                "Query \"{query_name}\" uses the reserved ??schema?? token, but the selected connection does not have any enabled schemas.",
            ),
            actions: vec![
                ExecutionErrorAction::EditQuery,
                ExecutionErrorAction::ManageConnections,
            ],
            kind: None,
        };
    }

    /// Opens the runtime prompt window for the supplied report.
    /// The queries in `scope` run once it has been answered.
    fn show_report_prompt_window(&self, report_id: u64, scope: RunScope, sender: &ComponentSender<Self>) {
        let Some(report) = self
            .state
            .loaded_reports
            .iter()
            .find(|report| report.id == report_id)
        else {
            return;
        };
        let prompts = used_prompts(&report.report);
        if prompts.is_empty() {
            return;
        }

        let current_values = report.prompt_values.clone();
        let input_sender = sender.input_sender().clone();
        show_prompt_runner_window(
            &self.shell_root_window(),
            prompts,
            current_values,
            {
                let input_sender = input_sender.clone();
                move |values| {
                    input_sender.emit(AppInput::PromptValuesSubmitted { report_id, scope, values });
                }
            },
            move || input_sender.emit(AppInput::PromptDismissed { report_id }),
        );
    }

    /// Stores runtime prompt values and reruns the report using those values.
    fn apply_prompt_values_and_run(
        &mut self,
        report_id: u64,
        scope: RunScope,
        values: HashMap<String, String>,
        sender: &ComponentSender<Self>,
    ) {
        let Some(report) = self
            .state
            .loaded_reports
            .iter_mut()
            .find(|report| report.id == report_id)
        else {
            return;
        };
        /*
         * Prompt answers are runtime session state. They should survive refresh
         * and Show Prompt during this process, but must not make the report
         * dirty or be persisted to disk.
         */
        report.prompt_values = values;
        self.start_report_execution(report_id, scope, sender);
    }

    /// Applies one background execution update to the matching open report.
    fn apply_execution_update(
        &mut self,
        event: ReportExecutionEvent,
        sender: &ComponentSender<Self>,
    ) {
        let event_key = (event.report_id, event.execution_token);
        let query_index = event.query_index;
        let result_key = (event.report_id, event.execution_token, query_index);
        let Some(report_index) = self
            .state
            .loaded_reports
            .iter()
            .position(|report| report.id == event.report_id)
        else {
            return;
        };

        if self.state.loaded_reports[report_index].active_execution_token
            != Some(event.execution_token)
        {
            return;
        }

        // Which kind of database it is, for analytics; the connection's name is not sent.
        let driver = self
            .state
            .connection_profiles
            .iter()
            .find(|profile| profile.name == event.connection_name)
            .map_or("unknown", |profile| connection_type_word(profile.connection_type));
        let report = &mut self.state.loaded_reports[report_index];
        let active_connection_name = report.active_connection_name.clone();
        let query_name = report_query_name(report, query_index);
        let report_title = report.report.title.clone();
        let mut enqueue_next_query = false;
        let only_progress = event.update.is_only_progress();
        match event.update {
            ReportExecutionUpdate::Connecting { host } => {
                update_batch_progress_status(
                    &mut report.query_execution_batch_state,
                    &event.connection_name,
                    format!("Connecting to {host}"),
                    format!("Connecting to {host}"),
                    QueryExecutionConnectionStatusV1::Opening,
                );
                report.execution_state = ExecutionState::Running {
                    headline: String::from("Fetching Data"),
                    detail: format!("Connecting to {host} for query \"{query_name}\""),
                };
                if let Some(query_state) = report.query_states.get_mut(query_index) {
                    query_state.execution_state = report.execution_state.clone();
                }
            }
            ReportExecutionUpdate::Started { columns } => {
                update_batch_progress_status(
                    &mut report.query_execution_batch_state,
                    &event.connection_name,
                    String::from("Running queries..."),
                    String::from("Running queries..."),
                    QueryExecutionConnectionStatusV1::Open,
                );
                self.inflight_results.insert(result_key, QueryResult::started(columns));
            }
            ReportExecutionUpdate::RowsChunk { rows, rows_read } => {
                if let Some(result) = self.inflight_results.get_mut(&result_key) {
                    result.push_chunk(rows, rows_read);
                }
                update_batch_progress_status(
                    &mut report.query_execution_batch_state,
                    &event.connection_name,
                    String::from("Running queries..."),
                    String::from("Running queries..."),
                    QueryExecutionConnectionStatusV1::Open,
                );
                report.execution_state = ExecutionState::Running {
                    headline: String::from("Fetching Data"),
                    detail: format!("Query \"{query_name}\" fetched {rows_read} rows"),
                };
                if let Some(query_state) = report.query_states.get_mut(query_index) {
                    query_state.execution_state = report.execution_state.clone();
                }
            }
            ReportExecutionUpdate::Succeeded {
                row_count,
                duration_ms,
                ..
            } => {
                let result = self
                    .inflight_results
                    .remove(&result_key)
                    .unwrap_or(QueryResult {
                        columns: Vec::new(),
                        rows: Vec::new(),
                        row_count,
                    });
                // The column types are settled once, here, with the whole result in hand.
                let result = Arc::new(result.finish());
                log::info!(
                    "Query \"{query_name}\" of \"{report_title}\" on \"{}\" returned {row_count} rows and {} columns in {duration_ms} ms",
                    event.connection_name,
                    result.columns.len()
                );
                crate::analytics::track(
                    "query_finished",
                    serde_json::json!({
                        "source": "interactive",
                        "result": "ok",
                        "driver": driver,
                        "duration_ms": duration_ms,
                        "row_count": row_count,
                        "row_range": crate::analytics::row_bucket(row_count),
                        "column_count": result.columns.len(),
                    }),
                );
                if let Some(query_state) = report.query_states.get_mut(query_index) {
                    query_state.finish_run(result);
                    query_state.execution_state = ExecutionState::Succeeded {
                        row_count,
                        duration_ms,
                    };
                }
                mark_batch_query_row_succeeded(
                    &mut report.query_execution_batch_state,
                    &event.connection_name,
                    &query_name,
                );
                self.inflight_query_indices.remove(&event_key);
                if self.pending_execution_batches.iter().any(
                    |((existing_report_id, existing_token, _), pending)| {
                        *existing_report_id == event.report_id
                            && *existing_token == event.execution_token
                            && !pending.is_empty()
                    },
                ) {
                    update_batch_progress_status(
                        &mut report.query_execution_batch_state,
                        &event.connection_name,
                        String::from("Fetching remaining queries"),
                        String::from("Running remaining queries"),
                        QueryExecutionConnectionStatusV1::Open,
                    );
                    report.execution_state = ExecutionState::Running {
                        headline: String::from("Fetching Data"),
                        detail: String::from("Fetching remaining queries"),
                    };
                    enqueue_next_query = true;
                } else {
                    update_batch_progress_status(
                        &mut report.query_execution_batch_state,
                        &event.connection_name,
                        String::from("Connected"),
                        String::from("Connected"),
                        QueryExecutionConnectionStatusV1::Open,
                    );
                    clear_pending_execution_batches(
                        &mut self.pending_execution_batches,
                        &mut self.pending_execution_connection_order,
                        &mut report.query_execution_batch_state,
                        event.report_id,
                        Some(event.execution_token),
                    );
                    report.active_execution_token = None;
                    report.execution_state = ExecutionState::Succeeded {
                        row_count,
                        duration_ms,
                    };
                }
                if let Some(connection_name) = active_connection_name {
                    self.state
                        .connection_runtime_states
                        .insert(connection_name, ConnectionRuntimeState::Connected);
                }
            }
            ReportExecutionUpdate::Failed {
                message,
                failure_policy,
                kind,
                ..
            } => {
                log::warn!("Query \"{query_name}\" of \"{report_title}\" on \"{}\" failed: {message}", event.connection_name);
                crate::analytics::track(
                    "query_finished",
                    serde_json::json!({
                        "source": "interactive",
                        "result": "failed",
                        "driver": driver,
                        "cause": kind.map_or("other", |kind| match kind {
                            crate::state::FailureKind::Network => "network",
                            crate::state::FailureKind::DatabaseFileMissing => "database file missing",
                        }),
                    }),
                );
                self.inflight_results.remove(&result_key);
                self.inflight_query_indices.remove(&event_key);
                let has_pending_batches = apply_batch_failure_policy_to_view_model(
                    &report.report.queries,
                    &mut self.pending_execution_batches,
                    &mut report.query_execution_batch_state,
                    event.report_id,
                    event.execution_token,
                    &event.connection_name,
                    &query_name,
                    failure_policy,
                    &message,
                );

                let failure_state = ExecutionState::Failed {
                    headline: String::from("Error Fetching Data"),
                    message: format!("Query \"{query_name}\": Error: {message}"),
                    actions: vec![ExecutionErrorAction::EditQuery, ExecutionErrorAction::Retry],
                    kind,
                };
                if has_pending_batches {
                    report.execution_state = ExecutionState::Running {
                        headline: String::from("Fetching Data"),
                        detail: String::from("Fetching remaining queries"),
                    };
                    if let Some(query_state) = report.query_states.get_mut(query_index) {
                        query_state.execution_state = failure_state.clone();
                    }
                    enqueue_next_query = true;
                } else {
                    clear_pending_execution_batches(
                        &mut self.pending_execution_batches,
                        &mut self.pending_execution_connection_order,
                        &mut report.query_execution_batch_state,
                        event.report_id,
                        Some(event.execution_token),
                    );
                    report.active_execution_token = None;
                    report.execution_state = failure_state.clone();
                    if let Some(query_state) = report.query_states.get_mut(query_index) {
                        query_state.execution_state = failure_state;
                    }
                }
                if let Some(connection_name) = active_connection_name {
                    let runtime_state = match failure_policy {
                        QueryExecutionFailurePolicyV1::FailBatch => {
                            ConnectionRuntimeState::Failed {
                                message: message.clone(),
                            }
                        }
                        QueryExecutionFailurePolicyV1::FailOnlyThisQuery => {
                            ConnectionRuntimeState::Connected
                        }
                    };
                    self.state
                        .connection_runtime_states
                        .insert(connection_name, runtime_state);
                }
            }
            ReportExecutionUpdate::QueryCancelled => {
                log::info!("Query \"{query_name}\" of \"{report_title}\" on \"{}\" was cancelled", event.connection_name);
                crate::analytics::track(
                    "query_finished",
                    serde_json::json!({ "source": "interactive", "result": "cancelled", "driver": driver }),
                );
                self.inflight_results.remove(&result_key);
                self.inflight_query_indices.remove(&event_key);
                clear_pending_execution_batches(
                    &mut self.pending_execution_batches,
                    &mut self.pending_execution_connection_order,
                    &mut report.query_execution_batch_state,
                    event.report_id,
                    Some(event.execution_token),
                );
                report.active_execution_token = None;
                report.execution_state = ExecutionState::Idle;
                if let Some(query_state) = report.query_states.get_mut(query_index) {
                    query_state.execution_state = ExecutionState::Idle;
                }
            }
        }

        if report.active_execution_token.is_none() {
            revoke_report_query_approvals(&mut self.query_cancellations, event.report_id);
            self.approved_execution_queries.retain(|(id, token, _), _| {
                *id != event.report_id || *token != event.execution_token
            });
        }
        if enqueue_next_query {
            self.enqueue_next_report_query_execution(
                event.report_id,
                event.execution_token,
                sender,
            );
        }
        if only_progress {
            self.show_run_progress_soon(sender);
            return;
        }
        self.sync_shell_state();
        self.sync_accelerators();
    }

    /// Shows how far the running queries are, together with whatever else arrives shortly after.
    fn show_run_progress_soon(&mut self, sender: &ComponentSender<Self>) {
        if std::mem::replace(&mut self.run_progress_waiting, true) {
            return;
        }
        let input_sender = sender.input_sender().clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(PROGRESS_SHOWN_EVERY_MS), move || {
            input_sender.emit(AppInput::ShowRunProgress);
        });
    }
}

/// Returns the display name for one query index in an open report.
fn report_query_name(report: &OpenReportState, query_index: usize) -> String {
    report
        .report
        .queries
        .get(query_index)
        .map(|query| query.name.trim())
        .filter(|name| !name.is_empty())
        .unwrap_or(ReportDefinition::DEFAULT_QUERY_NAME)
        .to_string()
}

/// Returns the connection that should be used for one query execution.
fn execution_connection_name(report: &OpenReportState, query_index: usize) -> Option<String> {
    /*
     * Footer connection changes are runtime overrides for the whole open
     * report. Query-level saved values remain useful when a report is first
     * opened, but they must not trap execution on a stale connection after the
     * user has selected a different footer connection.
     */
    let query_connection_name = report
        .report
        .queries
        .get(query_index)
        .and_then(|query| query.connection_name.clone())
        .filter(|connection_name| !connection_name.trim().is_empty());

    if report_has_multiple_query_connections(&report.report) {
        return query_connection_name.or_else(|| report.report.connection_name.clone());
    }

    report
        .active_connection_name
        .clone()
        .or(query_connection_name)
        .or_else(|| report.report.connection_name.clone())
}

/// Finds all effective query targets still owned by open reports, including
/// inactive reports and mixed-connection reports, with runtime overrides applied.
fn open_report_connection_names(reports: &[OpenReportState]) -> HashSet<String> {
    reports
        .iter()
        .flat_map(|report| {
            (0..report.report.queries.len().max(1))
                .filter_map(move |index| execution_connection_name(report, index))
                .filter(|name| !name.trim().is_empty())
        })
        .collect()
}

/// Returns the position of every query, counting the single query of a report from an old file.
fn all_query_indices(report: &OpenReportState) -> Vec<usize> {
    (0..report.report.queries.len().max(1)).collect()
}

/// Returns what each query of the report would run with now, in report order.
fn query_run_inputs(report: &OpenReportState, profiles: &[ConnectionProfile]) -> Vec<QueryRunInputs> {
    report_queries_for_review(&report.report)
        .into_iter()
        .zip(prepared_queries_for_review(report))
        .enumerate()
        .map(|(index, (definition, query))| QueryRunInputs {
            query,
            sql_variant: definition.sql_variant,
            target: execution_connection_name(report, index)
                .and_then(|name| profiles.iter().find(|profile| profile.name == name))
                .map(database_fingerprint),
        })
        .collect()
}

/// Identifies the database a connection leads to. Its name, description and schema list can change without the data
/// being any other. The credentials are only in it as part of the hash.
fn database_fingerprint(profile: &ConnectionProfile) -> String {
    let profile = ConnectionProfile {
        name: String::new(),
        description: None,
        supports_schemas: false,
        schemas: Vec::new(),
        schemas_fetched: false,
        ..profile.clone()
    };
    let serialized = serde_json::to_vec(&profile).expect("Connection profiles serialize");
    blake3::hash(&serialized).to_hex().to_string()
}

/// Returns the queries that have no result for what they are now: never run, changed, failed or cancelled, or waiting for
/// a prompt to be answered.
fn queries_needing_run(report: &OpenReportState, profiles: &[ConnectionProfile]) -> Vec<usize> {
    let queries = report_queries_for_review(&report.report);
    query_run_inputs(report, profiles)
        .iter()
        .enumerate()
        .filter(|(index, inputs)| {
            let unanswered = queries[*index].query_parts.iter().any(
                |part| matches!(part, QueryPart::Prompt { variable_name } if !report.prompt_values.contains_key(variable_name)),
            );
            unanswered || report.query_states.get(*index).is_none_or(|state| state.needs_run(inputs))
        })
        .map(|(index, _)| index)
        .collect()
}

/// Returns the connection label used to group one query into a batch queue.
fn execution_connection_name_for_batch(report: &OpenReportState, query_index: usize) -> String {
    execution_connection_name(report, query_index)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| String::from("No connection is selected."))
}

/// Partitions one report's execution order into connection-local batch queues.
fn partition_report_execution_batches(
    report: &OpenReportState,
    execution_token: u64,
    execution_order: &[usize],
) -> (
    VecDeque<String>,
    HashMap<String, VecDeque<usize>>,
    QueryExecutionBatchViewModelV1,
) {
    let mut connection_groups: Vec<(String, Vec<usize>)> = Vec::new();
    let mut connection_indices: HashMap<String, usize> = HashMap::new();
    let mut query_rows = Vec::with_capacity(execution_order.len());

    for &query_index in execution_order {
        let connection_name = execution_connection_name_for_batch(report, query_index);
        let connection_group_index = *connection_indices
            .entry(connection_name.clone())
            .or_insert_with(|| {
                connection_groups.push((connection_name.clone(), Vec::new()));
                connection_groups.len() - 1
            });
        connection_groups[connection_group_index]
            .1
            .push(query_index);
        query_rows.push(QueryExecutionQueryRowV1 {
            connection_name: connection_name.clone(),
            query_name: report_query_name(report, query_index),
            status: QueryExecutionQueryStatusV1::Queued,
        });
    }

    let mut connection_order = VecDeque::new();
    let mut pending_batches = HashMap::new();
    let mut connection_sections = Vec::with_capacity(connection_groups.len());

    for (connection_name, query_indices) in connection_groups {
        connection_order.push_back(connection_name.clone());
        pending_batches.insert(connection_name.clone(), query_indices.into_iter().collect());
        connection_sections.push(QueryExecutionConnectionSectionV1 {
            connection_name: connection_name.clone(),
            status_text: String::from("Queued"),
            status: QueryExecutionConnectionStatusV1::Closed,
        });
    }

    (
        connection_order,
        pending_batches,
        QueryExecutionBatchViewModelV1 {
            execution_token,
            headline: String::from("Fetching Data"),
            status_message: String::from("Preparing query batch"),
            connection_sections,
            query_rows,
        },
    )
}

/// Removes all pending queues and batch state for one report execution token.
fn clear_pending_execution_batches(
    pending_execution_batches: &mut HashMap<(u64, u64, String), VecDeque<usize>>,
    pending_execution_connection_order: &mut HashMap<(u64, u64), VecDeque<String>>,
    query_execution_batch_state: &mut Option<QueryExecutionBatchViewModelV1>,
    report_id: u64,
    execution_token: Option<u64>,
) {
    pending_execution_batches.retain(|(existing_report_id, existing_token, _), _| {
        *existing_report_id != report_id
            || execution_token.is_some_and(|token| *existing_token != token)
    });
    if let Some(execution_token) = execution_token {
        pending_execution_connection_order.remove(&(report_id, execution_token));
    } else {
        pending_execution_connection_order
            .retain(|(existing_report_id, _), _| *existing_report_id != report_id);
    }
    query_execution_batch_state.take();
}

/// Updates the connection-section state for one batch failure.
fn update_batch_failure_connection_section(
    batch_state: &mut QueryExecutionBatchViewModelV1,
    connection_name: &str,
    failure_policy: QueryExecutionFailurePolicyV1,
    message: &str,
) {
    if let Some(section) = batch_state
        .connection_sections
        .iter_mut()
        .find(|section| section.connection_name == connection_name)
    {
        match failure_policy {
            QueryExecutionFailurePolicyV1::FailBatch => {
                section.status_text = String::from("Batch failed");
                section.status = QueryExecutionConnectionStatusV1::Failed {
                    message: message.to_string(),
                };
            }
            QueryExecutionFailurePolicyV1::FailOnlyThisQuery => {
                section.status_text = String::from("Running remaining queries");
                section.status = QueryExecutionConnectionStatusV1::Open;
            }
        }
    }
}

/// Updates the query-row state for one batch failure.
fn update_batch_failure_query_rows(
    batch_state: &mut QueryExecutionBatchViewModelV1,
    connection_name: &str,
    query_name: &str,
    is_batch_fatal: bool,
    remaining_query_names: &[String],
) {
    for row in &mut batch_state.query_rows {
        if row.connection_name != connection_name {
            continue;
        }

        if row.query_name == query_name {
            row.status = QueryExecutionQueryStatusV1::Failed {
                non_recoverable: is_batch_fatal,
            };
        } else if is_batch_fatal
            && remaining_query_names
                .iter()
                .any(|remaining_name| remaining_name == &row.query_name)
        {
            row.status = QueryExecutionQueryStatusV1::Skipped;
        }
    }
}

/// Applies one failure to the batch popup state without changing unrelated connection batches.
fn apply_batch_failure_policy_to_view_model(
    report_queries: &[ReportQuery],
    pending_execution_batches: &mut HashMap<(u64, u64, String), VecDeque<usize>>,
    query_execution_batch_state: &mut Option<QueryExecutionBatchViewModelV1>,
    report_id: u64,
    execution_token: u64,
    connection_name: &str,
    query_name: &str,
    failure_policy: QueryExecutionFailurePolicyV1,
    message: &str,
) -> bool {
    let is_batch_fatal = matches!(failure_policy, QueryExecutionFailurePolicyV1::FailBatch);
    let batch_key = (report_id, execution_token, connection_name.to_string());
    let remaining_query_names = if is_batch_fatal {
        pending_execution_batches
            .get(&batch_key)
            .map(|queue| {
                queue
                    .iter()
                    .filter_map(|query_index| report_queries.get(*query_index))
                    .map(|query| query.name.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    if is_batch_fatal {
        pending_execution_batches.remove(&batch_key);
    }

    let Some(batch_state) = query_execution_batch_state.as_mut() else {
        return pending_execution_batches.iter().any(
            |((existing_report_id, existing_token, _), pending)| {
                *existing_report_id == report_id
                    && *existing_token == execution_token
                    && !pending.is_empty()
            },
        );
    };

    update_batch_failure_connection_section(batch_state, connection_name, failure_policy, message);
    update_batch_failure_query_rows(
        batch_state,
        connection_name,
        query_name,
        is_batch_fatal,
        &remaining_query_names,
    );

    pending_execution_batches
        .iter()
        .any(|((existing_report_id, existing_token, _), pending)| {
            *existing_report_id == report_id
                && *existing_token == execution_token
                && !pending.is_empty()
        })
}

/// Marks one finished query row as succeeded in the popup view model.
fn mark_batch_query_row_succeeded(
    batch_state: &mut Option<QueryExecutionBatchViewModelV1>,
    connection_name: &str,
    query_name: &str,
) -> bool {
    let Some(batch_state) = batch_state.as_mut() else {
        return false;
    };

    let Some(row) = batch_state
        .query_rows
        .iter_mut()
        .find(|row| row.connection_name == connection_name && row.query_name == query_name)
    else {
        return false;
    };

    row.status = QueryExecutionQueryStatusV1::Succeeded;
    true
}

/// Updates the batch popup's status line and one matching connection section.
fn update_batch_progress_status(
    batch_state: &mut Option<QueryExecutionBatchViewModelV1>,
    connection_name: &str,
    status_message: String,
    section_status_text: String,
    section_status: QueryExecutionConnectionStatusV1,
) -> bool {
    let Some(batch_state) = batch_state.as_mut() else {
        return false;
    };

    batch_state.status_message = status_message;
    let Some(section) = batch_state
        .connection_sections
        .iter_mut()
        .find(|section| section.connection_name == connection_name)
    else {
        return false;
    };

    section.status_text = section_status_text;
    section.status = section_status;
    true
}

/// Returns the saved connection that should initialize one open report session.
fn initial_report_connection_name(report: &ReportDefinition) -> Option<String> {
    report
        .queries
        .first()
        .and_then(|query| query.connection_name.clone())
        .or_else(|| report.connection_name.clone())
}

/// Returns whether one connection name refers to a currently defined profile.
fn connection_name_exists(
    connection_profiles: &[ConnectionProfile],
    connection_name: &str,
) -> bool {
    connection_profiles
        .iter()
        .any(|profile| profile.name == connection_name)
}

/// Returns whether a report should automatically execute after opening.
fn report_has_known_initial_connection(
    report: &ReportDefinition,
    connection_profiles: &[ConnectionProfile],
) -> bool {
    initial_report_connection_name(report)
        .as_deref()
        .is_some_and(|connection_name| connection_name_exists(connection_profiles, connection_name))
}

/// Applies the runtime connection override, and the page set being viewed, to report fields before saving.
fn report_definition_for_save(report: &OpenReportState) -> ReportDefinition {
    let mut report_definition = report.report.clone();
    // Remember which page set was showing, so that reopening the report starts on it.
    if let Some(page_layout) = report_definition.page_layout.as_mut() {
        let page_set_ids: Vec<&str> = page_layout.page_definitions.iter().map(|page| page.id.as_str()).collect();
        if let Some(shown) = layout_adapter::shown_page_set(report.id, &page_set_ids) {
            page_layout.last_page_set_id = Some(shown);
        }
    }
    if report_has_multiple_query_connections(&report.report) {
        report_definition.connection_name = None;
    } else if let Some(active_connection_name) = report.active_connection_name.clone() {
        report_definition.connection_name = Some(active_connection_name.clone());
        for query in &mut report_definition.queries {
            query.connection_name = Some(active_connection_name.clone());
        }
    } else {
        report_definition.connection_name = None;
    }
    report_definition.selected_schema = if report_uses_selected_schema(&report_definition) {
        report.active_schema_name.clone()
    } else {
        None
    };
    report_definition.sync_legacy_query_fields_from_first_query();
    if report_has_multiple_query_connections(&report.report) {
        report_definition.connection_name = None;
    }
    report_definition
}

/// Returns whether the report mixes more than one saved query connection.
fn report_has_multiple_query_connections(report: &ReportDefinition) -> bool {
    let mut connection_names = HashSet::new();

    for query in &report.queries {
        let Some(connection_name) = query
            .connection_name
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            continue;
        };

        connection_names.insert(connection_name.to_string());
        if connection_names.len() > 1 {
            return true;
        }
    }

    false
}

/// Applies saved runtime compatibility fields back to the open report state.
fn apply_saved_runtime_fields(report: &mut OpenReportState, saved_definition: &ReportDefinition) {
    report.report.connection_name = saved_definition.connection_name.clone();
    report.report.selected_schema = saved_definition.selected_schema.clone();
    report.report.queries = saved_definition.queries.clone();
    report.report.page_layout = saved_definition.page_layout.clone();
    // What was saved is in this version's format now, so there is nothing left to warn about.
    if let Some(layout) = report.report.page_layout.as_mut() {
        layout.clear_load_warnings();
    }
    report.report.assets = saved_definition.assets.clone();
    report.report.attachments = saved_definition.attachments.clone();
    report.report.sync_legacy_query_fields_from_first_query();
}

/// Normalizes an export path using the extension implied by the selected request.
fn normalize_export_request_path(path: &Path, request: &ExportRequest) -> PathBuf {
    let suffix = format!(".{}", request.suggested_extension());
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return path.with_extension(request.suggested_extension());
    };

    let updated_file_name = replace_tail_extension(file_name, &suffix);
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(updated_file_name),
        _ => PathBuf::from(updated_file_name),
    }
}

/// Replaces the tail extension of a filename while preserving earlier dots.
fn replace_tail_extension(filename: &str, suffix: &str) -> String {
    let trimmed = filename.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let path = Path::new(trimmed);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(trimmed);

    format!("{stem}{suffix}")
}

/// Builds the ordered XLSX worksheet list for every loaded report query.
fn xlsx_worksheets_for_report(
    report: &OpenReportState,
) -> Result<Vec<XlsxWorksheetExport<'_>>, String> {
    /*
     * Excel is the multi-query export format. Refuse partial workbooks so the
     * file always represents the same query tab set the user sees on screen.
     */
    let query_names = report_query_names_for_export(&report.report);
    let mut worksheets = Vec::with_capacity(query_names.len());
    for (query_index, query_name) in query_names.iter().enumerate() {
        let query_result = report
            .query_states
            .get(query_index)
            .and_then(|query_state| query_state.current_result.as_deref())
            .ok_or_else(|| {
                format!(
                    "Query \"{query_name}\" has not finished loading and cannot be included in the Excel export."
                )
        })?;
        worksheets.push(XlsxWorksheetExport {
            name: query_name.clone(),
            query_result,
        });
    }

    Ok(worksheets)
}

/// Returns query names in the same order used by the table-layout result tabs.
fn report_query_names_for_export(report: &ReportDefinition) -> Vec<String> {
    if report.queries.is_empty() {
        return vec![ReportDefinition::DEFAULT_QUERY_NAME.to_string()];
    }

    report
        .queries
        .iter()
        .enumerate()
        .map(|(index, query)| {
            let trimmed_name = query.name.trim();
            if trimmed_name.is_empty() {
                format!("Query {}", index + 1)
            } else {
                trimmed_name.to_string()
            }
        })
        .collect()
}

/// Applies an initial folder to a file chooser when the folder is valid.
fn set_file_chooser_current_folder(dialog: &gtk::FileChooserDialog, folder: Option<&Path>) {
    let Some(folder) = folder else {
        return;
    };

    let file = gio::File::for_path(folder);
    if let Err(error) = dialog.set_current_folder(Some(&file)) {
        eprintln!(
            "Unable to set file chooser folder to {}: {error}",
            folder.display()
        );
    }
}

/// Opens the report picker used by both the File menu and empty workspace state.
fn show_open_report_dialog(
    parent: &gtk::ApplicationWindow,
    initial_dir: Option<&Path>,
    input_sender: relm4::Sender<AppInput>,
) {
    let dialog = gtk::FileChooserDialog::builder()
        .title(trc("file_dialog.open_report.title", "Open Report"))
        .transient_for(parent)
        .modal(true)
        .action(gtk::FileChooserAction::Open)
        .build();
    dialog.add_button(
        &trc("file_dialog.open_report.cancel", "Cancel"),
        gtk::ResponseType::Cancel,
    );
    dialog.add_button(
        &trc("file_dialog.open_report.open", "Open"),
        gtk::ResponseType::Accept,
    );
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.add_filter(&report_file_filter());
    set_file_chooser_current_folder(&dialog, initial_dir);

    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept
            && let Some(file) = dialog.file()
            && let Some(path) = file.path()
        {
            input_sender.emit(AppInput::OpenReport { path });
        }
        dialog.close();
    });
    dialog.present();
}

/// Opens the Cognos import picker for `.imr` and `.iqd` files.
fn show_import_report_dialog(
    parent: &gtk::ApplicationWindow,
    initial_dir: Option<&Path>,
    input_sender: relm4::Sender<AppInput>,
) {
    let dialog = gtk::FileChooserDialog::builder()
        .title(trc(
            "file_dialog.import_cognos.title",
            "Import Cognos Report",
        ))
        .transient_for(parent)
        .modal(true)
        .action(gtk::FileChooserAction::Open)
        .build();
    dialog.add_button(
        &trc("file_dialog.import_cognos.cancel", "Cancel"),
        gtk::ResponseType::Cancel,
    );
    dialog.add_button(
        &trc("file_dialog.import_cognos.import", "Import"),
        gtk::ResponseType::Accept,
    );
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.add_filter(&cognos_import_file_filter());
    set_file_chooser_current_folder(&dialog, initial_dir);

    let parent_window = parent.clone();
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept
            && let Some(file) = dialog.file()
            && let Some(path) = file.path()
        {
            match safely_import_cognos_report_from_path(&path, current_import_timestamp()) {
                Ok(draft) => show_import_confirmation_dialog(
                    &parent_window,
                    PendingImport {
                        source_path: path,
                        draft,
                    },
                    input_sender.clone(),
                ),
                Err(error) => show_error_dialog(&parent_window, "Import Cognos Report", &error),
            }
        }
        dialog.close();
    });
    dialog.present();
}

/// Shows the imported SQL for user review before creating an Akhsia report.
fn show_import_confirmation_dialog(
    parent: &gtk::ApplicationWindow,
    pending_import: PendingImport,
    input_sender: relm4::Sender<AppInput>,
) {
    let dialog = gtk::Window::builder()
        .application(&relm4::main_application())
        .title(trc("import.confirm.title", "Confirm Cognos Import"))
        .default_width(900)
        .default_height(680)
        .modal(true)
        .transient_for(parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    let title = pending_import
        .draft
        .title
        .as_deref()
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| {
            pending_import
                .source_path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("Imported Report")
        });
    let title_template = trc(
        "import.confirm.report_title_prefix",
        "Report title: {title}",
    );
    let title_label = gtk::Label::new(Some(&title_template.replace("{title}", title)));
    title_label.add_css_class("title-3");
    title_label.set_xalign(0.0);

    let description_label = gtk::Label::new(Some(&pending_import.draft.description));
    description_label.set_xalign(0.0);
    description_label.set_wrap(true);

    let warning_text = import_confirmation_warning_text(&pending_import.draft);
    let warning_label = gtk::Label::new(warning_text.as_deref());
    warning_label.set_xalign(0.0);
    warning_label.set_wrap(true);
    warning_label.set_visible(warning_text.is_some());

    let sql_buffer = gtk::TextBuffer::new(None);
    sql_buffer.set_text(&pending_import.draft.sql);
    let sql_view = gtk::TextView::with_buffer(&sql_buffer);
    sql_view.set_editable(false);
    sql_view.set_cursor_visible(false);
    sql_view.set_monospace(true);
    sql_view.set_wrap_mode(gtk::WrapMode::None);
    sql_view.set_hexpand(true);
    sql_view.set_vexpand(true);

    let sql_scroller = gtk::ScrolledWindow::new();
    sql_scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    sql_scroller.set_hexpand(true);
    sql_scroller.set_vexpand(true);
    sql_scroller.set_child(Some(&sql_view));

    let cancel_button = gtk::Button::with_label(&trc("import.confirm.cancel", "Cancel"));
    let import_button = gtk::Button::with_label(&trc("import.confirm.import", "Import"));
    import_button.add_css_class("suggested-action");

    root.append(&title_label);
    root.append(&description_label);
    root.append(&warning_label);
    root.append(&sql_scroller);
    dialog.set_child(Some(&root));
    crate::ui::dialog_header::set_header_buttons(&dialog, &cancel_button, &import_button);
    install_escape_to_close_window(&dialog);

    {
        let dialog = dialog.clone();
        cancel_button.connect_clicked(move |_| {
            dialog.close();
        });
    }

    {
        let dialog = dialog.clone();
        import_button.connect_clicked(move |_| {
            input_sender.emit(AppInput::ReviewImportedReport(pending_import.clone()));
            dialog.close();
        });
    }

    dialog.present();
}

/// Installs Escape-key handling for dialog-style windows that cancel by closing.
fn install_escape_to_close_window(window: &gtk::Window) {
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

/// Whether the focus is somewhere that has a use of its own for Escape at the moment, which the window must let it have.
fn focused_widget_takes_escape(window: &gtk::Widget) -> bool {
    window
        .downcast_ref::<gtk::Window>()
        .and_then(gtk::prelude::GtkWindowExt::focus)
        .is_some_and(|focus| focus.has_css_class(crate::ui::assistant::TAKES_ESCAPE))
}

/// Installs main-window table selection keyboard handling.
fn install_main_window_keyboard_handler(
    window: &gtk::ApplicationWindow,
    input_sender: relm4::Sender<AppInput>,
) {
    let key_controller = gtk::EventControllerKey::new();
    key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    key_controller.connect_key_pressed(move |controller, key, _, modifiers| {
        if key == gdk::Key::Escape
            && !controller
                .widget()
                .is_some_and(|widget| focused_widget_takes_escape(&widget) || crate::ui::assistant::chat_takes_escape(&widget))
        {
            input_sender.emit(AppInput::ClearReportSelection);
            glib::Propagation::Stop
        } else if modifiers.contains(crate::platform::primary_modifier())
            && matches!(key, gdk::Key::a | gdk::Key::A)
            && controller
                .widget()
                .is_some_and(|widget| !focused_widget_accepts_text(&widget) && !crate::ui::assistant::has_keyboard_in_chat(&widget))
        {
            input_sender.emit(AppInput::SelectAllReportData { with_headers: modifiers.contains(gdk::ModifierType::SHIFT_MASK) });
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    window.add_controller(key_controller);
}

/// Installs Ctrl-wheel zoom handling for the main application window.
fn install_main_window_scroll_zoom_handler(
    window: &gtk::ApplicationWindow,
    input_sender: relm4::Sender<AppInput>,
) {
    let scroll_controller =
        gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    scroll_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    scroll_controller.connect_scroll(move |controller, _, delta_y| {
        let modifiers = controller.current_event_state();
        if !modifiers.contains(crate::platform::primary_modifier()) {
            return glib::Propagation::Proceed;
        }

        if controller
            .widget()
            .is_some_and(|widget| focused_widget_accepts_text(&widget))
        {
            return glib::Propagation::Proceed;
        }

        // The page layout viewer zooms itself; only other views use the application's zoom.
        if crate::ui::workspace::page_layout::renderer::grid_viewer::zoom_with_wheel(delta_y) {
            return glib::Propagation::Stop;
        }
        if crate::ui::workspace::table::zoom_with_wheel(delta_y) {
            return glib::Propagation::Stop;
        }

        glib::Propagation::Proceed
    });
    window.add_controller(scroll_controller);
}

/// Returns whether the active focus target should keep Ctrl+A for text selection.
fn focused_widget_accepts_text(widget: &gtk::Widget) -> bool {
    let Some(root) = widget.root() else {
        return false;
    };
    let Ok(window) = root.downcast::<gtk::Window>() else {
        return false;
    };
    let Some(focus) = gtk::prelude::GtkWindowExt::focus(&window) else {
        return false;
    };

    focus.is::<gtk::Editable>()
        || focus.is::<gtk::TextView>()
        || focus.ancestor(gtk::Entry::static_type()).is_some()
        || focus.ancestor(gtk::TextView::static_type()).is_some()
}

/// Builds warning text shown in the import confirmation dialog.
fn import_confirmation_warning_text(draft: &ImportedReportDraft) -> Option<String> {
    if draft.warnings.is_empty() {
        return None;
    }

    let mut lines = vec![String::from(
        "The selected file can be imported, but there are issues that may require manual cleanup:",
    )];
    for warning in &draft.warnings {
        lines.push(format!("- {}", import_dialog_warning_text(warning, draft)));
    }
    lines.push(String::from(
        "You can continue importing this file, but you may need to recreate or edit the SQL before the report can run.",
    ));
    Some(lines.join("\n"))
}

/// Returns one warning line for the import confirmation dialog.
fn import_dialog_warning_text(warning: &ImportWarning, draft: &ImportedReportDraft) -> String {
    match warning {
        ImportWarning::NoUsableSql if draft.catalog_entries.is_empty() => {
            String::from("No embedded SQL was found, and no Cognos catalog entries were detected.")
        }
        ImportWarning::NoUsableSql => String::from("No embedded SQL was found."),
        ImportWarning::CatalogEntriesDetected => String::from(
            "Cognos catalog entries were detected and will be included as SQL comments.",
        ),
        ImportWarning::PromptsDetected => {
            String::from("Cognos prompts were detected and converted where possible.")
        }
        ImportWarning::UnsupportedPromptsDetected => String::from(
            "Some Cognos prompts could not be converted and are listed in the SQL comments.",
        ),
    }
}

/// Builds the file filter for Cognos import sources.
fn cognos_import_file_filter() -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Cognos reports (*.imr, *.iqd)"));
    filter.add_pattern("*.imr");
    filter.add_pattern("*.IMR");
    filter.add_pattern("*.iqd");
    filter.add_pattern("*.IQD");
    filter
}

/// Returns a local timestamp for import comments and descriptions.
fn current_import_timestamp() -> String {
    match glib::DateTime::now_local().and_then(|date_time| date_time.format("%x %X")) {
        Ok(value) => value.to_string(),
        Err(_) => String::from("unknown import time"),
    }
}

/// Shows the warning displayed when a saved report references a missing connection.
fn show_missing_connection_warning_dialog(
    parent: &gtk::ApplicationWindow,
    connection_names: &[String],
    path: PathBuf,
    report_definition: ReportDefinition,
    input_sender: relm4::Sender<AppInput>,
) {
    crate::ui::missing_connection_dialog::build_missing_connection_dialog(
        Some(parent.upcast_ref()),
        &trc("report_open.missing_connection.title", "Open Report"),
        connection_names,
        &trc("report_open.missing_connection.load_report", "Load Report"),
        move || {
            input_sender.emit(AppInput::OpenImportedReport {
                path: path.clone(),
                report_definition: report_definition.clone(),
            });
        },
    )
    .present();
}

/// Shows the SQL review required immediately before an unsafe execution.
fn show_unsafe_report_execution_dialog(
    parent: &gtk::ApplicationWindow,
    report: &OpenReportState,
    reason: UnsafeReportReason,
    review: UnsafeExecutionReview,
    scope: RunScope,
    input_sender: relm4::Sender<AppInput>,
) {
    // Show the same resolved SQL that the sealed requests will execute, rather
    // than the saved text before schema substitution or prompt preparation.
    let mut displayed_definition = report.report.clone();
    displayed_definition.queries = selected_queries_for_review(&report.report, &review.selected);
    for (definition, payload) in displayed_definition
        .queries
        .iter_mut()
        .zip(&review.executable_queries)
    {
        definition.query_text = payload.sql.clone();
    }
    let dialog = build_unsafe_report_dialog(
        parent,
        "Unsafe SQL",
        "Warning. Running this report may modify data",
        &unsafe_execution_message(&reason),
        &report_sql_text_for_review(&displayed_definition),
        "Run Anyway",
    );

    let report_id = report.id;
    let accepted = Rc::new(Cell::new(false));
    {
        let accepted = accepted.clone();
        let input_sender = input_sender.clone();
        dialog.window.connect_close_request(move |_| {
            if !accepted.get() {
                // Reuse the existing no-data state when a user backs out before a run.
                input_sender.emit(AppInput::PromptDismissed { report_id });
            }
            glib::Propagation::Proceed
        });
    }
    let run_button = dialog.accept_button.clone();
    {
        let window = dialog.window.clone();
        dialog.cancel_button.connect_clicked(move |_| {
            window.close();
        });
    }

    {
        let window = dialog.window.clone();
        run_button.connect_clicked(move |_| {
            // Consume acceptance before closing so one review cannot enqueue two runs.
            if accepted.replace(true) {
                return;
            }
            window.close();
            input_sender.emit(AppInput::RunReportAfterUnsafeReview {
                report_id,
                scope,
                consent: ExecutionConsent {
                    remaining_queries: review.executable_queries.clone(),
                    review: review.clone(),
                },
            });
        });
    }

    dialog.window.present();
}

/// Captures the SQL and execution inputs approved for one run. Comparing the
/// complete inputs prevents a delayed response from approving changed queries.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UnsafeExecutionReview {
    /// Ordered target fingerprints prevent delayed consent from authorizing a
    /// different server, driver, access mode, or advanced-property configuration.
    execution_targets: Vec<Option<String>>,
    queries: Vec<ReportQuery>,
    /// The positions of the queries this run is for. Only those are approved.
    selected: Vec<usize>,
    /// What the selected queries run, in the same order.
    executable_queries: Vec<crate::query_execution::ExecutableQuery>,
    safe_mode: bool,
    connection_name: Option<String>,
    saved_connection_name: Option<String>,
    schema_name: Option<String>,
    prompt_values: HashMap<String, String>,
}

impl UnsafeExecutionReview {
    /// Snapshots the loaded report's current execution inputs, excluding display-only state.
    fn for_report(report: &OpenReportState, selected: &[usize]) -> Self {
        let mut queries = report_queries_for_review(&report.report);
        if report.report.queries.is_empty() {
            // The legacy adapter creates a fresh UUID on every call. It is not
            // part of the SQL being approved and must not invalidate consent.
            queries[0].query_uuid = uuid::Uuid::nil();
        }
        Self {
            execution_targets: Vec::new(),
            queries,
            selected: selected.to_vec(),
            executable_queries: selected_prepared_queries(report, selected),
            safe_mode: report.report.safe_mode,
            connection_name: report.active_connection_name.clone(),
            saved_connection_name: report.report.connection_name.clone(),
            schema_name: report.active_schema_name.clone(),
            prompt_values: report.prompt_values.clone(),
        }
    }

    /// Includes every resolved query target without storing credentials in the review.
    fn for_execution(report: &OpenReportState, profiles: &[ConnectionProfile], selected: &[usize]) -> Self {
        let mut review = Self::for_report(report, selected);
        review.execution_targets = review
            .queries
            .iter()
            .enumerate()
            .map(|(index, _)| {
                let name = execution_connection_name(report, index)?;
                let profile = profiles.iter().find(|profile| profile.name == name)?;
                let serialized =
                    serde_json::to_vec(profile).expect("Connection profiles serialize");
                Some(blake3::hash(&serialized).to_hex().to_string())
            })
            .collect();
        review
    }
}

/// Determines review requirements using the actual target of each query as well
/// as its saved SQL dialect. Unknown ODBC dialects cannot establish automatic
/// safety; changing the editor's dialect must not weaken a backend's checks.
/// Only the `selected` queries count, as the others do not run.
fn execution_context_review_reason(
    report: &OpenReportState,
    profiles: &[ConnectionProfile],
    selected: &[usize],
) -> Option<UnsafeReportReason> {
    if let Some(reason) = unsafe_execution_reason(report, selected) {
        return Some(reason);
    }
    let mut reasons = Vec::new();
    for (&index, payload) in selected.iter().zip(&selected_prepared_queries(report, selected)) {
        let profile = execution_connection_name(report, index)
            .and_then(|name| profiles.iter().find(|profile| profile.name == name));
        let Some(profile) = profile else {
            continue;
        };
        let Some(dialect) = crate::query_execution::target_sql_dialect(profile) else {
            reasons.push(String::from(
                "The connection's SQL dialect could not be established",
            ));
            continue;
        };
        reasons.extend(crate::ui::sql_execution_review_reasons(
            dialect,
            &payload.sql,
        ));
    }
    reasons.sort();
    reasons.dedup();
    (!reasons.is_empty()).then_some(UnsafeReportReason::UnsafeSqlDetected {
        unsafe_statements: reasons,
    })
}

/// Revokes every request from one run, including requests owned by timers or workers.
fn revoke_report_query_approvals(
    cancellations: &mut HashMap<u64, Vec<crate::query_execution::QueryCancellation>>,
    report_id: u64,
) {
    if let Some(handles) = cancellations.remove(&report_id) {
        for handle in handles {
            handle.cancel();
        }
    }
}

/// Proof of acknowledgement, minted only by the warning's acceptance handler.
/// Private state prevents other modules from inventing consent; each prepared
/// payload can be consumed once, including its ordered bind parameter values.
#[derive(Debug)]
pub(crate) struct ExecutionConsent {
    review: UnsafeExecutionReview,
    remaining_queries: Vec<crate::query_execution::ExecutableQuery>,
}

impl ExecutionConsent {
    /// Removes exactly one reviewed payload. Failed matches do not consume consent.
    pub(crate) fn take_query_approval(
        &mut self,
        query: &crate::query_execution::ExecutableQuery,
    ) -> bool {
        let Some(index) = self
            .remaining_queries
            .iter()
            .position(|approved| approved == query)
        else {
            return false;
        };
        self.remaining_queries.remove(index);
        true
    }
}

/// Prepares immutable SQL and parameters using the schema that execution will use.
fn prepared_queries_for_review(
    report: &OpenReportState,
) -> Vec<crate::query_execution::ExecutableQuery> {
    let mut definition = report.report.clone();
    definition.selected_schema = report.active_schema_name.clone();
    report_queries_for_review(&definition)
        .iter()
        .map(|query| build_executable_query_for_query(&definition, query, &report.prompt_values))
        .collect()
}

/// Returns the queries at the `selected` positions, as they are written.
fn selected_queries_for_review(report: &ReportDefinition, selected: &[usize]) -> Vec<ReportQuery> {
    let queries = report_queries_for_review(report);
    selected.iter().filter_map(|index| queries.get(*index).cloned()).collect()
}

/// Returns the queries at the `selected` positions, as they would run.
fn selected_prepared_queries(
    report: &OpenReportState,
    selected: &[usize],
) -> Vec<crate::query_execution::ExecutableQuery> {
    let queries = prepared_queries_for_review(report);
    selected.iter().filter_map(|index| queries.get(*index).cloned()).collect()
}

/// Checks both saved SQL and final SQL, including resolved schema substitutions, of the queries that are to run.
fn unsafe_execution_reason(report: &OpenReportState, selected: &[usize]) -> Option<UnsafeReportReason> {
    let queries = selected_queries_for_review(&report.report, selected);
    if queries.is_empty() {
        return None;
    }
    let mut definition = report.report.clone();
    definition.queries = queries.clone();
    if let Some(reason) = AppModel::unsafe_report_reason(&definition) {
        return Some(reason);
    }
    let mut statements = Vec::new();
    for (definition, query) in queries.iter().zip(selected_prepared_queries(report, selected)) {
        for name in crate::ui::sql_execution_review_reasons(&definition.sql_variant, &query.sql) {
            if !statements.contains(&name) {
                statements.push(name);
            }
        }
    }
    (!statements.is_empty()).then_some(UnsafeReportReason::UnsafeSqlDetected {
        unsafe_statements: statements,
    })
}

/// Requires fresh consent for unsafe runs unless this call carries matching approval.
fn execution_needs_unsafe_review(
    report: &OpenReportState,
    review: Option<&UnsafeExecutionReview>,
) -> bool {
    let selected = all_query_indices(report);
    unsafe_execution_reason(report, &selected).is_some()
        && review != Some(&UnsafeExecutionReview::for_report(report, &selected))
}

/// Stores the widgets that callers need to wire after building a risk dialog.
struct UnsafeReportDialog {
    /// Modal dialog window that owns the warning UI.
    window: gtk::Window,
    /// Button that dismisses the warning without continuing.
    cancel_button: gtk::Button,
    /// Button that continues after the acknowledgement checkbox is checked.
    accept_button: gtk::Button,
}

/// Builds the shared unsafe-report review dialog.
fn build_unsafe_report_dialog(
    parent: &gtk::ApplicationWindow,
    title: &str,
    headline: &str,
    message: &str,
    sql_text: &str,
    accept_label: &str,
) -> UnsafeReportDialog {
    let window = gtk::Window::builder()
        .application(&relm4::main_application())
        .title(title)
        .default_width(780)
        .default_height(560)
        .modal(true)
        .transient_for(parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(12);
    root.set_margin_start(16);
    root.set_margin_end(16);

    let headline_label = gtk::Label::new(Some(headline));
    headline_label.add_css_class("title-2");
    headline_label.set_xalign(0.0);

    let message_label = gtk::Label::new(Some(message));
    message_label.set_wrap(true);
    message_label.set_xalign(0.0);

    let sql_buffer = sourceview5::Buffer::new(None);
    let language_manager = sourceview5::LanguageManager::new();
    sql_buffer.set_language(language_manager.language("sql").as_ref());
    sql_buffer.set_highlight_syntax(true);
    crate::ui::apply_editor_style_scheme(&sql_buffer);
    {
        let weak = sql_buffer.downgrade();
        relm4::adw::StyleManager::default().connect_dark_notify(move |_| {
            if let Some(buffer) = weak.upgrade() {
                crate::ui::apply_editor_style_scheme(&buffer);
            }
        });
    }
    sql_buffer.set_text(sql_text);
    let sql_view = sourceview5::View::with_buffer(&sql_buffer);
    sql_view.set_show_line_numbers(true);
    sql_view.set_editable(false);
    sql_view.set_cursor_visible(false);
    sql_view.set_monospace(true);
    sql_view.set_wrap_mode(gtk::WrapMode::None);
    sql_view.set_hexpand(true);
    sql_view.set_vexpand(true);

    let sql_scroller = gtk::ScrolledWindow::new();
    sql_scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    sql_scroller.set_min_content_height(260);
    sql_scroller.set_hexpand(true);
    sql_scroller.set_vexpand(true);
    sql_scroller.set_child(Some(&sql_view));

    let risk_check = gtk::CheckButton::with_label(&trc(
        "unsafe_report.warning.accept_risk_checkbox",
        "I understand the risks",
    ));
    let cancel_button = gtk::Button::with_label(&trc("unsafe_report.warning.cancel", "Cancel"));
    let accept_button = gtk::Button::with_label(accept_label);
    accept_button.add_css_class("destructive-action");
    accept_button.set_sensitive(false);

    {
        let accept_button = accept_button.clone();
        risk_check.connect_toggled(move |check| {
            accept_button.set_sensitive(check.is_active());
        });
    }

    // The checkbox stays under the SQL; Cancel and the action are in the header.
    root.append(&headline_label);
    root.append(&message_label);
    root.append(&sql_scroller);
    root.append(&risk_check);
    window.set_child(Some(&root));
    crate::ui::dialog_header::set_header_buttons(&window, &cancel_button, &accept_button);

    UnsafeReportDialog {
        window,
        cancel_button,
        accept_button,
    }
}

/// Explains the risks consistently for every execution entry point.
fn unsafe_execution_message(reason: &UnsafeReportReason) -> String {
    let prefix = match reason {
        UnsafeReportReason::SafeModeDisabled { .. } => {
            "This report was created with safe mode disabled."
        }
        UnsafeReportReason::UnsafeSqlDetected { .. } => "This report contains unsafe SQL.",
    };

    let statement_text = match reason {
        UnsafeReportReason::SafeModeDisabled { unsafe_statements }
        | UnsafeReportReason::UnsafeSqlDetected { unsafe_statements } => {
            unsafe_statement_text_or_examples(unsafe_statements)
        }
    };

    format!(
        "{prefix} The query may contain unsafe SQL statements ({statement_text}). Running this report may alter or remove data from the database or create duplicate data. Are you sure you want to run the report?"
    )
}

/// Formats detected unsafe statement names or falls back to common examples.
fn unsafe_statement_text_or_examples(unsafe_statements: &[String]) -> String {
    if unsafe_statements.is_empty() {
        String::from("DELETE, TRUNCATE, INSERT, DROP, etc...")
    } else {
        unsafe_statements.join(", ")
    }
}

/// Shows a simple error dialog for report-open failures.
/// Tells the user a save failed, naming the report, the path it was saved to, and why it failed.
fn show_save_failed_dialog(
    parent: &gtk::ApplicationWindow,
    report_title: &str,
    path: &Path,
    error: &str,
) {
    show_error_dialog(
        parent,
        "Save Report",
        &save_failed_message(report_title, path, error),
    );
}

/// Builds the text of the save failure alert.
fn save_failed_message(report_title: &str, path: &Path, error: &str) -> String {
    format!(
        "Unable to save report {report_title} as {}.\n\nError: {error}",
        path.display()
    )
}

fn show_error_dialog(parent: &gtk::ApplicationWindow, title: &str, message: &str) {
    // Only which dialog it was: the message can name files and connections.
    crate::analytics::track("error_shown", serde_json::json!({ "dialog": title }));
    AkhErrorDialog::new(message)
        .with_title(title)
        .with_button_label(trc("dialog.error.close", "Close"))
        .show_modal(parent);
}

/// Runs the export writer for the active report state and returns the export result.
fn export_active_report_result(
    state: &AppState,
    path: &Path,
    request: &ExportRequest,
    progress: &crate::export::progress::ProgressSink,
) -> Result<(), String> {
    export_active_report_timed(state, path, request, progress, &mut None)
}

/// Where the time of a PDF export went: drawing and joining the pages, and writing the file.
#[derive(Clone, Copy, Debug)]
struct PdfPhases {
    timings: crate::ui::workspace::page_layout::renderer::pdf_parallel::PdfTimings,
    write: Duration,
}

/// The same, also saying where the time went when the export was a PDF.
fn export_active_report_timed(
    state: &AppState,
    path: &Path,
    request: &ExportRequest,
    progress: &crate::export::progress::ProgressSink,
    phases: &mut Option<PdfPhases>,
) -> Result<(), String> {
    match request {
        ExportRequest::Csv { options } => {
            let Some(query_result) = state
                .active_report()
                .and_then(|report| report.active_query_result())
            else {
                return Err(String::from(
                    "No active query result is available to export.",
                ));
            };

            crate::export::csv::export_query_result_to_csv_with_progress(path, query_result, options, &state.settings.formats, progress)
        }
        ExportRequest::Pdf { pages } => {
            let Some(active_report) = state.active_report() else {
                return Err(String::from("No active report is available to export."));
            };
            let plan = crate::ui::workspace::page_layout::renderer::output::plan_for_report(
                state,
                active_report,
            )
            .ok_or_else(|| String::from("This report has no page layout to export."))?;
            // Selected numbers are grid rows; each row prints all of its sheets (3A, 3B, ...).
            let sheet_indexes = pages.as_ref().map(|rows| plan.page_indexes_for_rows(rows));
            let (bytes, timings) = crate::ui::workspace::page_layout::renderer::pdf_parallel::render_plan_pages_to_pdf_timed(
                &plan,
                sheet_indexes.as_deref(),
                progress,
            )
            // The message as it is, so that an export the user stopped can be told from one that failed.
            .map_err(|error| error.message)?;
            progress.report_line("Writing the file…");
            let write_started = std::time::Instant::now();
            let written = std::fs::write(path, bytes).map_err(|error| error.to_string());
            *phases = Some(PdfPhases { timings, write: write_started.elapsed() });
            written
        }
        ExportRequest::Xlsx { raw_values } => {
            let Some(active_report) = state.active_report() else {
                return Err(String::from("No active report is available to export."));
            };

            let worksheets = xlsx_worksheets_for_report(active_report)?;
            let values = if *raw_values {
                crate::export::ExportValues::Raw
            } else {
                crate::export::ExportValues::Formatted(&state.settings.formats)
            };
            crate::export::xlsx::export_query_results_to_xlsx_with_progress(path, &worksheets, values, progress)
        }
    }
}

/// The name that analytics knows a command by, if it is one worth counting. Commands that carry anything of the
/// user's, and the small editing ones, are left out.
fn feature_name(command: &ShellCommand) -> Option<&'static str> {
    Some(match command {
        ShellCommand::New => "new_report",
        ShellCommand::Open => "open_report",
        ShellCommand::Import => "import_report",
        ShellCommand::Save => "save_report",
        ShellCommand::SaveAs => "save_report_as",
        ShellCommand::Export => "export_dialog",
        ShellCommand::Print => "print",
        ShellCommand::Preferences => "preferences",
        ShellCommand::EditQuery | ShellCommand::EditQueryAtTab(_) => "edit_query",
        ShellCommand::RefreshData => "refresh_data",
        ShellCommand::ManageConnections => "manage_connections",
        ShellCommand::ManageSchedules => "manage_schedules",
        ShellCommand::ManagePrompts => "manage_prompts",
        ShellCommand::ManageTemplates => "manage_templates",
        ShellCommand::ReportAttachments => "report_attachments",
        ShellCommand::CopyWithFormatting => "copy_with_formatting",
        ShellCommand::CopyRawValues => "copy_raw_values",
        ShellCommand::Manual => "manual",
        ShellCommand::About => "about",
        _ => return None,
    })
}

/// The kind of database a connection reaches, as a word for analytics.
fn connection_type_word(connection_type: crate::state::ConnectionType) -> &'static str {
    match connection_type {
        crate::state::ConnectionType::Sqlite => "sqlite",
        crate::state::ConnectionType::Odbc => "odbc",
    }
}

/// Tells analytics that a report was opened: the version of its file, how long it took and how big it is.
fn track_report_opened(report: &ReportDefinition, file_version: u64, duration: Duration) {
    crate::redaction::remember_name(&report.title);
    use crate::state::PageObjectKindV1;
    let objects = report.page_layout.as_ref().map_or(&[][..], |layout| layout.objects.as_slice());
    let count = |wanted: fn(&PageObjectKindV1) -> bool| objects.iter().filter(|object| wanted(&object.kind)).count();
    crate::analytics::track(
        "report_opened",
        serde_json::json!({
            "file_version": file_version,
            "current_file_version": crate::report_storage::current_report_format_version(),
            "is_current_version": file_version == u64::from(crate::report_storage::current_report_format_version()),
            "duration_ms": crate::analytics::millis(duration),
            "query_count": report.queries.len(),
            "prompt_count": report.prompts.len(),
            "page_count": report.page_layout.as_ref().map_or(0, |layout| layout.page_definitions.len()),
            "widget_count": objects.len(),
            "table_count": count(|kind| matches!(kind, PageObjectKindV1::QueryTable(_))),
            "chart_count": count(|kind| matches!(kind, PageObjectKindV1::Chart(_))),
        }),
    );
}

/// Tells analytics how long an export took and how big it was, without saying what was in it.
fn track_export(
    state: &AppState,
    request: &ExportRequest,
    path: &Path,
    duration: Duration,
    phases: Option<PdfPhases>,
    result: &Result<(), String>,
) {
    let result_word = match result {
        Ok(()) => "ok",
        Err(message) if message == crate::export::progress::CANCELLED_MESSAGE => "cancelled",
        Err(_) => "failed",
    };
    let format = match request {
        ExportRequest::Csv { .. } => "CSV",
        ExportRequest::Xlsx { .. } => "Excel",
        _ => "PDF",
    };
    let title = state.active_report().map_or("", |report| report.title());
    match result {
        Ok(()) => log::info!("Exported \"{title}\" as {format} to {} in {} ms", path.display(), duration.as_millis()),
        Err(_) if result_word == "cancelled" => log::info!("The {format} export of \"{title}\" to {} was cancelled", path.display()),
        Err(error) => log::warn!("The {format} export of \"{title}\" to {} failed: {error}", path.display()),
    }
    let mut properties = serde_json::json!({
        "duration_ms": crate::analytics::millis(duration),
        "result": result_word,
    });
    if let Some(object) = properties.as_object_mut() {
        let mut insert = |key: &str, value: serde_json::Value| {
            object.insert(key.to_string(), value);
        };
        match request {
            ExportRequest::Csv { .. } => {
                insert("format", "csv".into());
                if let Some(result) = state.active_report().and_then(|report| report.active_query_result()) {
                    insert("row_count", result.row_count.into());
                    insert("column_count", result.columns.len().into());
                }
            }
            ExportRequest::Xlsx { .. } => {
                insert("format", "xlsx".into());
                if let Some(report) = state.active_report()
                    && let Ok(sheets) = xlsx_worksheets_for_report(report)
                {
                    insert("sheet_count", sheets.len().into());
                    insert("row_count", sheets.iter().map(|sheet| sheet.query_result.row_count).sum::<usize>().into());
                }
            }
            ExportRequest::Pdf { pages } => {
                insert("format", "pdf".into());
                if let Some(report) = state.active_report()
                    && let Some(plan) =
                        crate::ui::workspace::page_layout::renderer::output::plan_for_report(state, report)
                {
                    let count = pages.as_ref().map_or_else(
                        || plan.pages.len(),
                        |rows| plan.page_indexes_for_rows(rows).len(),
                    );
                    insert("page_count", count.into());
                }
                if let Some(phases) = phases {
                    insert("render_ms", crate::analytics::millis(phases.timings.render).into());
                    insert("merge_ms", crate::analytics::millis(phases.timings.merge).into());
                    insert("write_ms", crate::analytics::millis(phases.write).into());
                    insert("parts", phases.timings.parts.into());
                    insert("workers", phases.timings.workers.into());
                }
            }
        }
        if result.is_ok()
            && let Ok(metadata) = std::fs::metadata(path)
        {
            insert("file_size", crate::analytics::size_bucket(metadata.len()).into());
        }
    }
    crate::analytics::track("export_finished", properties);
    if result_word == "failed" {
        let format = match request {
            ExportRequest::Csv { .. } => "csv",
            ExportRequest::Xlsx { .. } => "xlsx",
            ExportRequest::Pdf { .. } => "pdf",
        };
        crate::crash_reporting::report("export.failed", format);
    }
}

/// Starts one export worker thread and returns a receiver that yields what the export is doing and, last, how it went.
fn spawn_export_worker(
    state: AppState,
    path: PathBuf,
    request: ExportRequest,
    cancel: crate::export::progress::ExportCancel,
) -> std::sync::mpsc::Receiver<crate::export::progress::ExportEvent> {
    use crate::export::progress::{ExportEvent, ProgressSink};
    let (worker_sender, worker_receiver) = std::sync::mpsc::channel();

    thread::spawn(move || {
        let progress = ProgressSink::with_cancel(worker_sender.clone(), cancel);
        let started = std::time::Instant::now();
        let mut phases = None;
        let result = export_active_report_timed(&state, path.as_path(), &request, &progress, &mut phases);
        let duration = started.elapsed();
        let _ = worker_sender.send(ExportEvent::Finished(result.clone()));
        // After the window was told, so that working out the sizes does not keep it waiting.
        track_export(&state, &request, path.as_path(), duration, phases, &result);
    });

    worker_receiver
}

/// Opens the Save As dialog for the currently active report.
fn show_save_as_dialog(
    parent: &gtk::ApplicationWindow,
    report: &OpenReportState,
    initial_dir: Option<&Path>,
    input_sender: relm4::Sender<AppInput>,
) {
    let dialog = gtk::FileChooserDialog::builder()
        .title(trc("file_dialog.save_report.title", "Save Report As"))
        .transient_for(parent)
        .modal(true)
        .action(gtk::FileChooserAction::Save)
        .build();
    dialog.add_button(
        &trc("file_dialog.save_report.cancel", "Cancel"),
        gtk::ResponseType::Cancel,
    );
    dialog.add_button(
        &trc("file_dialog.save_report.save", "Save"),
        gtk::ResponseType::Accept,
    );
    dialog.set_default_response(gtk::ResponseType::Accept);

    /*
     * Unsaved reports need a deterministic placeholder name so Save As feels
     * like a normal desktop flow instead of forcing the user to start from an
     * empty filename every time.
     */
    dialog.set_current_name(&report.suggested_file_name());

    let mut selected_existing_file = false;
    if let Some(existing_path) = report.file_path() {
        let existing_file = gio::File::for_path(existing_path);
        selected_existing_file = dialog.set_file(&existing_file).is_ok();
    }
    if !selected_existing_file {
        set_file_chooser_current_folder(&dialog, initial_dir);
    }
    dialog.add_filter(&report_file_filter());

    let report_id = report.id;
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept
            && let Some(file) = dialog.file()
            && let Some(path) = file.path()
        {
            input_sender.emit(AppInput::SaveReportAs { report_id, path });
        } else {
            input_sender.emit(AppInput::SaveReportAsCanceled);
        }
        dialog.close();
    });
    dialog.present();
}

/// Shows the single-report dirty prompt used by Close and single-report exit.
fn show_dirty_report_dialog(
    parent: &gtk::ApplicationWindow,
    report_id: u64,
    report_title: &str,
    final_action: PostCloseAction,
    input_sender: relm4::Sender<AppInput>,
) {
    let prompt_text = dirty_report_prompt_text(report_title, &final_action);
    let resolve = move |decision: DirtyReportDecision| {
        let (input_sender, final_action) = (input_sender.clone(), final_action.clone());
        move || {
            input_sender.emit(AppInput::ResolveCloseDirtyReport {
                report_id,
                decision: decision.clone(),
                final_action: final_action.clone(),
            });
        }
    };
    crate::ui::unsaved_changes_dialog::build_unsaved_changes_dialog(
        Some(parent.upcast_ref()),
        &prompt_text,
        None,
        "Discard Changes",
        "Save Changes",
        resolve(DirtyReportDecision::Cancel),
        resolve(DirtyReportDecision::DiscardChanges),
        resolve(DirtyReportDecision::SaveChanges),
    )
    .present();
}

/// The question that is asked before quitting while reports are scheduled and nothing keeps them running.
pub(crate) fn scheduler_exit_dialog(
    parent: &gtk::ApplicationWindow,
    on_quit: impl Fn() + 'static,
    on_cancel: impl Fn() + 'static,
) -> crate::ui::confirmation_dialog::ConfirmationDialog {
    crate::ui::confirmation_dialog::build_confirmation(
        Some(parent.upcast_ref()),
        "Quit Akhsia?",
        "Scheduled reports will not run while Akhsia is closed. Any jobs in progress will be cancelled.",
        "Quit",
        false,
        on_quit,
        on_cancel,
    )
}

/// Quits the application once every open template with unsaved changes has been dealt with.
///
/// Each template editor window asks about its own changes, one after another. Cancelling any of
/// them keeps the application open.
fn quit_application() {
    crate::ui::template_editor_window::close_all_then(std::rc::Rc::new(|| {
        relm4::main_application().quit();
    }));
}

/// Shows the multi-report dirty prompt used when the whole app is closing.
fn show_dirty_reports_exit_dialog(
    parent: &gtk::ApplicationWindow,
    report_titles: &[String],
    input_sender: relm4::Sender<AppInput>,
) {
    // Build the list of report titles for the details
    let report_list: String = report_titles
        .iter()
        .map(|title| format!("• {title}"))
        .collect::<Vec<_>>()
        .join("\n");
    let resolve = move |decision: DirtyReportsExitDecision| {
        let input_sender = input_sender.clone();
        move || {
            input_sender.emit(AppInput::ResolveExitDirtyReports {
                decision: decision.clone(),
            })
        }
    };
    crate::ui::unsaved_changes_dialog::build_unsaved_changes_dialog(
        Some(parent.upcast_ref()),
        "These reports have unsaved changes:",
        Some(&report_list),
        "Discard All",
        "Save All",
        resolve(DirtyReportsExitDecision::Cancel),
        resolve(DirtyReportsExitDecision::DiscardAll),
        resolve(DirtyReportsExitDecision::SaveAll),
    )
    .present();
}

/// Builds the shared file filter used for `.akh` open and save dialogs.
fn report_file_filter() -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Akhsia Reports (*.akh)"));
    filter.add_pattern("*.akh");
    filter
}

/// Registers cross-platform command accelerators against the main window action group.
fn register_accelerators(_window: &gtk::ApplicationWindow) {
    /*
     * GTK interprets <Primary> using the platform's standard shortcut modifier,
     * which keeps the same accelerator definitions usable across Linux, Windows,
     * and macOS without hardcoding Ctrl versus Command.
     */
    let application = relm4::main_application();
    application.set_accels_for_action("app.accel-new", &["<Primary>n"]);
    application.set_accels_for_action("app.accel-open", &["<Primary>o"]);
    application.set_accels_for_action("app.accel-close", &["<Primary>w"]);
    application.set_accels_for_action("app.accel-save", &["<Primary>s"]);
    application.set_accels_for_action("app.accel-save-as", &["<Primary><Shift>s"]);
    application.set_accels_for_action("app.accel-export", &["<Primary>e"]);
    application.set_accels_for_action("app.accel-print", &["<Primary>p"]);
    application.set_accels_for_action("app.accel-undo", &["<Primary>z"]);
    application.set_accels_for_action("app.accel-redo", &["<Primary><Shift>z"]);
    application.set_accels_for_action("app.accel-cut", &["<Primary>x"]);
    application.set_accels_for_action("app.accel-copy", &["<Primary>c"]);
    application.set_accels_for_action("app.accel-copy-with-formatting", &["<Primary><Shift>c"]);
    application.set_accels_for_action("app.accel-paste", &["<Primary>v"]);
    application.set_accels_for_action("app.accel-find", &["<Primary>f"]);
    application.set_accels_for_action("app.accel-preferences", &["<Primary>comma"]);
    application.set_accels_for_action("app.accel-edit-query", &["<Primary><Shift>e"]);
    application.set_accels_for_action("app.accel-show-prompt", &["<Primary><Shift>p"]);
    application.set_accels_for_action("app.accel-refresh-data", &["F5"]);
    application.set_accels_for_action("app.assistant-halt", &["F12"]);
    application.set_accels_for_action("app.accel-about", &["F1"]);
    application.set_accels_for_action("app.accel-cycle-next-report", &["<Primary>Tab"]);
    application.set_accels_for_action("app.accel-table-layout", &["<Alt>1"]);
    application.set_accels_for_action("app.accel-page-layout", &["<Alt>2"]);
}

/// Installs application-level accelerator actions which remain reachable even
/// when focus is outside the menu widget hierarchy.
fn install_accelerators(
    _window: &gtk::ApplicationWindow,
    input_sender: relm4::Sender<AppInput>,
) -> AppAccelerators {
    let application = relm4::main_application();

    // Stops the assistant's running turn from any window of the app, dialogs included. With no turn running it does nothing.
    let halt = gio::SimpleAction::new("assistant-halt", None);
    halt.connect_activate(|_, _| {
        if let Some(assistant) = crate::assistant::service::current() {
            assistant.halt_running();
        }
    });
    application.add_action(&halt);

    AppAccelerators {
        new_action: install_accelerator_action(
            &application,
            "accel-new",
            input_sender.clone(),
            ShellCommand::New,
        ),
        open_action: install_accelerator_action(
            &application,
            "accel-open",
            input_sender.clone(),
            ShellCommand::Open,
        ),
        close_action: install_accelerator_action(
            &application,
            "accel-close",
            input_sender.clone(),
            ShellCommand::Close,
        ),
        save_action: install_accelerator_action(
            &application,
            "accel-save",
            input_sender.clone(),
            ShellCommand::Save,
        ),
        save_as_action: install_accelerator_action(
            &application,
            "accel-save-as",
            input_sender.clone(),
            ShellCommand::SaveAs,
        ),
        export_action: install_accelerator_action(
            &application,
            "accel-export",
            input_sender.clone(),
            ShellCommand::Export,
        ),
        print_action: install_accelerator_action(
            &application,
            "accel-print",
            input_sender.clone(),
            ShellCommand::Print,
        ),
        undo_action: install_accelerator_action(
            &application,
            "accel-undo",
            input_sender.clone(),
            ShellCommand::Undo,
        ),
        redo_action: install_accelerator_action(
            &application,
            "accel-redo",
            input_sender.clone(),
            ShellCommand::Redo,
        ),
        cut_action: install_accelerator_action(
            &application,
            "accel-cut",
            input_sender.clone(),
            ShellCommand::Cut,
        ),
        copy_action: install_accelerator_action(
            &application,
            "accel-copy",
            input_sender.clone(),
            ShellCommand::Copy,
        ),
        copy_with_formatting_action: install_accelerator_action(
            &application,
            "accel-copy-with-formatting",
            input_sender.clone(),
            ShellCommand::CopyWithFormatting,
        ),
        paste_action: install_accelerator_action(
            &application,
            "accel-paste",
            input_sender.clone(),
            ShellCommand::Paste,
        ),
        find_action: install_accelerator_action(
            &application,
            "accel-find",
            input_sender.clone(),
            ShellCommand::Find,
        ),
        preferences_action: install_accelerator_action(
            &application,
            "accel-preferences",
            input_sender.clone(),
            ShellCommand::Preferences,
        ),
        edit_query_action: install_accelerator_action(
            &application,
            "accel-edit-query",
            input_sender.clone(),
            ShellCommand::EditQuery,
        ),
        show_prompt_action: install_accelerator_action(
            &application,
            "accel-show-prompt",
            input_sender.clone(),
            ShellCommand::ShowPrompt,
        ),
        refresh_data_action: install_accelerator_action(
            &application,
            "accel-refresh-data",
            input_sender.clone(),
            ShellCommand::RefreshData,
        ),
        table_layout_action: install_accelerator_action(
            &application,
            "accel-table-layout",
            input_sender.clone(),
            ShellCommand::SetReportLayout(ReportLayout::Table),
        ),
        page_layout_action: install_accelerator_action(
            &application,
            "accel-page-layout",
            input_sender.clone(),
            ShellCommand::SetReportLayout(ReportLayout::Page),
        ),
        about_action: install_accelerator_action(
            &application,
            "accel-about",
            input_sender.clone(),
            ShellCommand::About,
        ),
        cycle_next_report_action: install_accelerator_action(
            &application,
            "accel-cycle-next-report",
            input_sender,
            ShellCommand::CycleNextReport,
        ),
    }
}

/// Installs one application-level accelerator action.
fn install_accelerator_action(
    application: &gtk::Application,
    action_name: &str,
    input_sender: relm4::Sender<AppInput>,
    command: ShellCommand,
) -> gio::SimpleAction {
    let action = gio::SimpleAction::new(action_name, None);
    let copies = matches!(command, ShellCommand::Copy | ShellCommand::CopyWithFormatting);
    let formatted = matches!(command, ShellCommand::CopyWithFormatting);
    action.connect_activate(move |_, _| {
        // The shortcut comes here before the widget with the keyboard hears of it, and would copy from the report.
        if copies && crate::ui::assistant::copied_in_chat(formatted) {
            return;
        }
        input_sender.emit(AppInput::Command(command.clone()));
    });
    application.add_action(&action);
    action
}
