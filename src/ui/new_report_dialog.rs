use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use relm4::gtk;
use relm4::gtk::gdk;
use relm4::gtk::glib;
use relm4::gtk::pango;
use relm4::gtk::prelude::*;
use sourceview5::prelude::*;
use sqlparser::ast::{Query, Select, SetExpr, Statement};
use sqlparser::dialect::{Dialect, SQLiteDialect};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Location, Span, Tokenizer};

use crate::sql_completion::{SqlCompletion, SqlCompletionRequest, SqlMetadata};
use crate::sql_dialects;
use crate::sql_names::SqlNames;
use crate::state::{
    ConnectionProfile, ConnectionType, QueryPart, ReportDefinition, ReportPrompt, ReportQuery,
};
use crate::ui::confirmation_dialog::{ConfirmationDialog, build_confirmation};
use adw::prelude::*;


use super::manage_prompts::build_prompt_manager_panel;
use super::sql_argument_hint::ArgumentHint;
use super::sql_suggestions::{Suggestion, Suggestions};
use super::report_editor::query_tab::{
    QueryEditorState, QueryListBehavior, build_query_list_panel, initial_queries_for_dialog,
    install_query_list_handlers,
};
use crate::sql_format::{self, FormatOptions};
use super::report_editor::query_validation::{first_duplicate_query_name, query_names_are_unique};

/// Width of a scrollbar while the pointer is on it, in pixels.
const SCROLLBAR_SPACE: i32 = 16;
const FORMAT_SHORTCUT: &str = "<Primary><Shift>f";
const SQL_ERROR_TAG_NAME: &str = "sql-validation-error";
const SQL_FIND_HIGHLIGHT_TAG_NAME: &str = "sql-find-highlight";
const SQL_PROMPT_TOKEN_TAG_NAME: &str = "sql-prompt-token";
const VALIDATION_DEBOUNCE_DELAY_MS: u64 = 250;
const VALIDATION_MAX_INTERVAL_MS: u64 = 1_500;
const UNSAFE_SQL_EDITOR_CLASS: &str = "unsafe-sql-editor";
/// Identifies which tab should be selected when the report editor opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReportDialogInitialTab {
    /// Show the report metadata fields.
    Info,
    /// Show the SQL query editor and focus the SQL text input.
    Query,
    /// Show the prompt manager page.
    Prompts,
}

/// Stores the draft values collected from the new report dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NewReportDraft {
    /// User-facing title shown for this report.
    pub(crate) title: String,
    /// Optional user-facing description for the report.
    pub(crate) description: Option<String>,
    /// Optional user-facing author or owner information for the report.
    pub(crate) author: Option<String>,
    /// SQL dialect chosen for the report.
    pub(crate) sql_variant: String,
    /// SQL text entered by the user.
    pub(crate) query_text: String,
    /// Structured query parts that identify prompt tokens unambiguously.
    pub(crate) query_parts: Vec<QueryPart>,
    /// Ordered named queries contained in the report draft.
    pub(crate) queries: Vec<ReportQuery>,
    /// Prompt definitions created with the report.
    pub(crate) prompts: Vec<ReportPrompt>,
    /// Whether non-SELECT or mutating SQL should be rejected.
    pub(crate) safe_mode: bool,
    /// Saved connection name initially associated with the report.
    pub(crate) connection_name: Option<String>,
    /// Saved schema name used by the reserved schema token.
    pub(crate) selected_schema: Option<String>,
}

/// Query diff payload that captures changes made in the report editor.
///
/// This payload is computed only when the user clicks Apply Changes and carries
/// the query delta back to the main window without doing field-level diffing.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct ReportEditorQueryDiffV1 {
    /// Names of queries that were added in the editor.
    pub(crate) added_query_names: Vec<String>,
    /// Names of queries that were removed in the editor.
    pub(crate) removed_query_names: Vec<String>,
    /// Names of queries that were edited in the editor.
    pub(crate) edited_query_names: Vec<String>,
}

/// Computes the difference between two query lists by comparing query names.
///
/// - Names present only in `current` go into `added_query_names`
/// - Names present only in `original` go into `removed_query_names`
/// - Names present in both but with a different `ReportQuery` value go into `edited_query_names`
#[cfg(test)]
pub(crate) fn compute_report_editor_query_diff(
    original: &[ReportQuery],
    current: &[ReportQuery],
) -> ReportEditorQueryDiffV1 {
    let original_names: Vec<String> = original.iter().map(|q| q.name.clone()).collect();
    let current_names: Vec<String> = current.iter().map(|q| q.name.clone()).collect();

    let added_query_names: Vec<String> = current_names
        .iter()
        .filter(|name| !original_names.contains(name))
        .cloned()
        .collect();

    let removed_query_names: Vec<String> = original_names
        .iter()
        .filter(|name| !current_names.contains(name))
        .cloned()
        .collect();

    let edited_query_names: Vec<String> = current_names
        .iter()
        .filter(|name| original_names.contains(name))
        .filter_map(|name| {
            let original_index = original_names.iter().position(|n| n == name)?;
            let current_index = current_names.iter().position(|n| n == name)?;
            let original_query = original.get(original_index)?;
            let current_query = current.get(current_index)?;
            if report_queries_match_for_legacy_diff(original_query, current_query) {
                None
            } else {
                Some(name.clone())
            }
        })
        .collect();

    ReportEditorQueryDiffV1 {
        added_query_names,
        removed_query_names,
        edited_query_names,
    }
}

/// Compares report queries the way the legacy name-based diff expects.
///
/// The diff payload is intended to track user-visible query changes, not the
/// persisted UUID migration field. UUIDs are therefore ignored here so the
/// legacy Apply Changes path does not treat a stable query as edited merely
/// because the UUID was introduced later in the file format.
#[cfg(test)]
fn report_queries_match_for_legacy_diff(original: &ReportQuery, current: &ReportQuery) -> bool {
    original.name == current.name
        && original.sql_variant == current.sql_variant
        && original.query_text == current.query_text
        && original.query_parts == current.query_parts
        && original.connection_name == current.connection_name
}

/// Query diff payload that captures changes made in the report editor using stable UUIDs.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct ReportEditorQueryDiffV2 {
    /// UUIDs of queries that were added in the editor.
    pub(crate) added_query_uuids: Vec<uuid::Uuid>,
    /// UUIDs of queries that were removed in the editor.
    pub(crate) removed_query_uuids: Vec<uuid::Uuid>,
    /// UUIDs of queries that were edited in the editor.
    pub(crate) edited_query_uuids: Vec<uuid::Uuid>,
}

/// Computes the difference between two query lists by comparing query UUIDs.
pub(crate) fn compute_report_editor_query_diff_by_uuid(
    original: &[ReportQuery],
    current: &[ReportQuery],
) -> ReportEditorQueryDiffV2 {
    let original_by_uuid: std::collections::HashMap<uuid::Uuid, &ReportQuery> = original
        .iter()
        .map(|query| (query.query_uuid, query))
        .collect();
    let current_by_uuid: std::collections::HashMap<uuid::Uuid, &ReportQuery> = current
        .iter()
        .map(|query| (query.query_uuid, query))
        .collect();
    let original_uuids: HashSet<uuid::Uuid> = original_by_uuid.keys().copied().collect();
    let current_uuids: HashSet<uuid::Uuid> = current_by_uuid.keys().copied().collect();

    let added_query_uuids: Vec<uuid::Uuid> = current
        .iter()
        .filter_map(|query| {
            if original_uuids.contains(&query.query_uuid) {
                None
            } else {
                Some(query.query_uuid)
            }
        })
        .collect();

    let removed_query_uuids: Vec<uuid::Uuid> = original
        .iter()
        .filter_map(|query| {
            if current_uuids.contains(&query.query_uuid) {
                None
            } else {
                Some(query.query_uuid)
            }
        })
        .collect();

    let edited_query_uuids: Vec<uuid::Uuid> = current
        .iter()
        .filter_map(|current_query| {
            let original_query = original_by_uuid.get(&current_query.query_uuid)?;
            if *original_query != current_query {
                Some(current_query.query_uuid)
            } else {
                None
            }
        })
        .collect();

    ReportEditorQueryDiffV2 {
        added_query_uuids,
        removed_query_uuids,
        edited_query_uuids,
    }
}

/// Stores the existing report values used to pre-populate the edit-query dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EditReportDraft {
    /// User-facing title currently associated with the report.
    pub(crate) title: String,
    /// Optional user-facing description currently associated with the report.
    pub(crate) description: Option<String>,
    /// Optional user-facing author or owner information currently associated with the report.
    pub(crate) author: Option<String>,
    /// SQL dialect currently associated with the report.
    pub(crate) sql_variant: String,
    /// SQL text currently stored by the report.
    pub(crate) query_text: String,
    /// Structured query parts currently stored by the report.
    pub(crate) query_parts: Vec<QueryPart>,
    /// Ordered named queries currently stored by the report.
    pub(crate) queries: Vec<ReportQuery>,
    /// Prompt definitions currently stored by the report.
    pub(crate) prompts: Vec<ReportPrompt>,
    /// Whether non-SELECT or mutating SQL should be rejected.
    pub(crate) safe_mode: bool,
    /// Saved connection name currently associated with the report.
    pub(crate) connection_name: Option<String>,
    /// Saved schema name used by the reserved schema token.
    pub(crate) selected_schema: Option<String>,
    /// Query diff payload that travels from the editor back to the app on Apply Changes.
    pub(crate) query_diff: Option<ReportEditorQueryDiffV2>,
}

/// Builds the single numbered query used by current single-editor dialog paths.
fn default_draft_query(
    sql_variant: String,
    query_text: String,
    query_parts: Vec<QueryPart>,
    connection_name: Option<String>,
) -> ReportQuery {
    ReportQuery::default_from_legacy(sql_variant, query_text, query_parts, connection_name)
}

/// Stores the current SQL validation state for the dialog.
struct AutoValidationState {
    /// Latest validation result that matches the current draft contents.
    latest_result: Option<Result<(), ValidationError>>,
    /// Tracks when the last validation run completed.
    last_validation_at: Instant,
    /// Pending debounce source waiting to revalidate after typing pauses.
    pending_debounce: Option<glib::SourceId>,
}

/// Stores the widgets that make up the editor-local find/replace bar.
#[derive(Clone)]
struct SqlFindReplaceBar {
    /// Root container shown only while the user is finding or replacing text.
    root: gtk::Box,
    /// Plain-text query input used by both find and replace modes.
    find_entry: gtk::SearchEntry,
    /// Replacement text input shown only when replace mode is active.
    replace_entry: gtk::Entry,
    /// Replaces the currently selected search match.
    replace_button: gtk::Button,
    /// Container for replacement controls, hidden for find-only mode.
    replace_row: gtk::Box,
    /// Container for less common search options.
    options_row: gtk::Box,
    /// Toggles replace controls without opening a second dialog.
    replace_toggle: gtk::ToggleButton,
    /// Toggles the options row.
    options_toggle: gtk::ToggleButton,
    /// Controls whether matching should respect text case.
    case_sensitive_check: gtk::CheckButton,
    /// Shows the current match index and total match count.
    match_count_label: gtk::Label,
}

/// Keeps the editor-local SQL completion popover and selected dialect state.
#[derive(Clone)]
struct SqlKeywordCompletion {
    /// Floating keyword suggestion list anchored to the editor caret.
    popover: gtk::Popover,
    /// List of visible keyword choices in the floating popover.
    list: Suggestions,
    /// Current SQL variant used to choose keyword proposals.
    sql_variant: Rc<RefCell<String>>,
    /// Current connection name used to load database metadata.
    connection_name: Rc<RefCell<Option<String>>>,
    /// The names of tables and columns, which the application keeps for each connection.
    names: SqlNames,
    /// The schema that the report uses where the SQL has `??schema??`.
    selected_schema: Option<String>,
    /// The characters that the chosen suggestion replaces.
    replace: Rc<Cell<(i32, i32)>>,
    /// Where the cursor was when suggestions were asked for that names may still be added to, and whether the user asked
    /// for them with a key.
    waiting: Rc<Cell<Option<(i32, bool)>>>,
    /// Says under the editor why there are no names.
    hint: gtk::Label,
    arguments: ArgumentHint,
    /// Prompt variable names available to insert in the current report query.
    prompt_names: Rc<RefCell<Vec<String>>>,
    /// Whether the selected connection can provide a reserved schema token.
    schema_prompt_available: Rc<RefCell<bool>>,
    /// Ends the search for names with typos that runs in the background.
    stop_search: Rc<RefCell<Arc<AtomicBool>>>,
}

impl SqlKeywordCompletion {
    /// Closes the list, also for what is still being searched.
    fn hide(&self) {
        self.stop_search.borrow().store(true, Ordering::Relaxed);
        self.popover.popdown();
    }
}

/// Distinguishes between create-report and edit-query dialog behavior.
enum ReportDialogMode {
    /// Creates a brand-new report and returns a full draft to the caller.
    Create(Rc<dyn Fn(NewReportDraft)>),
    /// Updates one existing in-memory report without auto-saving it to disk.
    Edit {
        /// Callback that receives the edited draft with query diff payload.
        on_accept: Rc<dyn Fn(EditReportDraft)>,
        /// Original query objects captured when the dialog opened.
        original_queries: Vec<ReportQuery>,
    },
}

/// Opens the initial "New Report" dialog with a syntax-highlighted SQL editor.
pub(crate) fn show_new_report_dialog<F>(
    parent: &gtk::ApplicationWindow,
    connection_profiles: &[ConnectionProfile],
    names: SqlNames,
    suggested_title: String,
    on_create: F,
) where
    F: Fn(NewReportDraft) + 'static,
{
    let query_text = String::new();
    let query_parts = QueryPart::from_query_text(query_text.clone());
    show_report_query_dialog(
        parent,
        connection_profiles,
        names,
        Some(NewReportDraft {
            title: suggested_title,
            description: None,
            author: None,
            sql_variant: String::from("Generic SQL"),
            query_text: query_text.clone(),
            query_parts: query_parts.clone(),
            queries: vec![default_draft_query(
                String::from("Generic SQL"),
                query_text,
                query_parts,
                None,
            )],
            prompts: Vec::new(),
            safe_mode: true,
            connection_name: None,
            selected_schema: None,
        }),
        Vec::new(),
        ReportDialogMode::Create(Rc::new(on_create)),
        ReportDialogInitialTab::Info,
    );
}

/// Opens the new-report dialog pre-filled from an imported report draft.
pub(crate) fn show_imported_report_dialog<F>(
    parent: &gtk::ApplicationWindow,
    connection_profiles: &[ConnectionProfile],
    names: SqlNames,
    title: String,
    description: String,
    query_text: String,
    prompts: Vec<ReportPrompt>,
    on_create: F,
) where
    F: Fn(NewReportDraft) + 'static,
{
    let draft = build_imported_report_draft(title, description, query_text, prompts.clone());
    show_report_query_dialog(
        parent,
        connection_profiles,
        names,
        Some(draft),
        prompts,
        ReportDialogMode::Create(Rc::new(on_create)),
        ReportDialogInitialTab::Info,
    );
}

/// Converts one imported Cognos/IQD SQL payload into the report editor draft.
fn build_imported_report_draft(
    title: String,
    description: String,
    query_text: String,
    prompts: Vec<ReportPrompt>,
) -> NewReportDraft {
    let query_parts = QueryPart::from_query_text(query_text.clone());
    NewReportDraft {
        title,
        description: (!description.trim().is_empty()).then_some(description),
        author: None,
        sql_variant: String::from("Generic SQL"),
        query_text: query_text.clone(),
        query_parts: query_parts.clone(),
        queries: vec![default_draft_query(
            String::from("Generic SQL"),
            query_text,
            query_parts,
            None,
        )],
        prompts,
        safe_mode: true,
        connection_name: None,
        selected_schema: None,
    }
}

/// Opens the shared query editor for one existing report on a specific tab.
pub(crate) fn show_edit_query_dialog_at_tab<F>(
    parent: &gtk::ApplicationWindow,
    connection_profiles: &[ConnectionProfile],
    names: SqlNames,
    draft: EditReportDraft,
    prompts: Vec<ReportPrompt>,
    initial_tab: ReportDialogInitialTab,
    on_accept: F,
) where
    F: Fn(EditReportDraft) + 'static,
{
    // Capture the original query objects before showing the dialog
    let original_queries = draft.queries.clone();

    show_report_query_dialog(
        parent,
        connection_profiles,
        names,
        Some(NewReportDraft {
            title: draft.title,
            description: draft.description,
            author: draft.author,
            sql_variant: draft.sql_variant,
            query_text: draft.query_text.clone(),
            query_parts: draft.query_parts,
            queries: draft.queries,
            prompts: prompts.clone(),
            safe_mode: draft.safe_mode,
            connection_name: draft.connection_name,
            selected_schema: draft.selected_schema,
        }),
        prompts,
        ReportDialogMode::Edit {
            on_accept: Rc::new(on_accept),
            original_queries,
        },
        initial_tab,
    );
}

/// Returns unsafe statement names detected in SQL text for report-open checks.
pub(crate) fn unsafe_sql_statement_names(sql_variant: &str, sql_text: &str) -> Vec<String> {
    remembered_unsafe_statements(sql_variant, sql_text).unwrap_or_default()
}

/// Classifies executable SQL for automatic approval. Unlike editor diagnostics,
/// unknown syntax requires review because a driver's dialect may accept it.
pub(crate) fn sql_execution_review_reasons(sql_variant: &str, sql_text: &str) -> Vec<String> {
    if sql_text.contains('\0') {
        return vec![String::from("SQL contains an embedded NUL character")];
    }
    remembered_unsafe_statements(sql_variant, sql_text)
        .unwrap_or_else(|| vec![String::from("SQL that could not be classified")])
}

/// Returns the unsafe statements in SQL, or nothing when it cannot be parsed. SQL that was asked about lately is not
/// parsed again.
fn remembered_unsafe_statements(sql_variant: &str, sql_text: &str) -> Option<Vec<String>> {
    super::sql_check_memo::remembered(sql_variant, sql_text, || {
        classified_statements(sql_variant, sql_text)
    })
}

/// Returns the unsafe statements in SQL of one variant, or nothing when it cannot be parsed.
fn classified_statements(sql_variant: &str, sql_text: &str) -> Option<Vec<String>> {
    let checker = sql_dialects::named(sql_variant).checker;
    let readable = checker.readable(sql_text);
    let mut found = find_unsafe_statements(checker.dialect().as_ref(), &readable)?;
    // What was replaced for the parser counts here as well.
    if readable != sql_text {
        collect_conservative_review_reasons(sql_text, &mut found);
    }
    Some(found)
}

/// Opens the shared report-query editor used by both create and edit flows.
fn show_report_query_dialog(
    parent: &gtk::ApplicationWindow,
    connection_profiles: &[ConnectionProfile],
    names: SqlNames,
    initial_draft: Option<NewReportDraft>,
    available_prompts: Vec<ReportPrompt>,
    mode: ReportDialogMode,
    initial_tab: ReportDialogInitialTab,
) {
    install_sql_editor_css();
    let application = relm4::main_application();
    let (dialog_title, submit_label) = match mode {
        ReportDialogMode::Create(_) => ("New Report", "Create Report"),
        ReportDialogMode::Edit { .. } => ("Edit Report", "Apply Changes"),
    };
    let is_create_mode = matches!(mode, ReportDialogMode::Create(_));
    let dialog = gtk::Window::builder()
        .application(&application)
        .title(dialog_title)
        .default_width(900)
        .default_height(700)
        .modal(true)
        .transient_for(parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    root.set_margin_top(8);
    root.set_margin_bottom(8);
    root.set_margin_start(8);
    root.set_margin_end(8);

    let validation_state = Rc::new(RefCell::new(AutoValidationState {
        latest_result: None,
        last_validation_at: Instant::now() - Duration::from_millis(VALIDATION_MAX_INTERVAL_MS),
        pending_debounce: None,
    }));
    let initial_queries = initial_draft
        .as_ref()
        .map(|draft| {
            initial_queries_for_dialog(
                &draft.queries,
                &draft.sql_variant,
                &draft.query_text,
                &draft.query_parts,
                draft.connection_name.clone(),
            )
        })
        .unwrap_or_else(|| {
            initial_queries_for_dialog(
                &[],
                "Generic SQL",
                "",
                &QueryPart::from_query_text(String::new()),
                None,
            )
        });
    let query_editor_state = QueryEditorState {
        queries: Rc::new(RefCell::new(initial_queries)),
        active_index: Rc::new(Cell::new(0)),
    };

    let (metadata_page, title_entry, title_required_label, description_entry, author_entry) =
        build_metadata_page();
    let variant_selector = build_variant_selector();
    let connection_selector = build_connection_selector(connection_profiles);
    let safe_mode_check = gtk::CheckButton::with_label("Safe Mode");
    let prompt_state = Rc::new(RefCell::new(available_prompts));
    let prompt_names = prompt_state
        .borrow()
        .iter()
        .map(|prompt| prompt.variable_name.clone())
        .collect::<Vec<_>>();
    let prompt_names_state = Rc::new(RefCell::new(prompt_names));
    let prompt_insert_button = build_insert_prompt_button(&prompt_names_state.borrow());
    let shortcut = gtk::accelerator_parse(FORMAT_SHORTCUT).map_or_else(String::new, |(key, modifiers)| gtk::accelerator_get_label(key, modifiers).to_string());
    let format_button = build_editor_button(crate::icons::FORMAT_SQL_ICON_NAME, "Format SQL", &format!("Format SQL ({shortcut})"));
    let header_row = build_header_row(
        &connection_selector,
        &variant_selector,
        &prompt_insert_button,
        &format_button,
    );
    let (editor, editor_buffer, editor_view) = build_sql_editor();
    let keyword_completion = install_keyword_completion(
        &editor_buffer,
        &editor_view,
        names,
        initial_draft.as_ref().and_then(|draft| draft.selected_schema.clone()),
        prompt_names_state.clone(),
    );
    install_names_updates(&dialog, &editor_buffer, &editor_view, &keyword_completion);
    update_schema_prompt_completion_availability(
        &keyword_completion,
        connection_profiles,
        &connection_selector,
    );
    install_insert_prompt_button(
        &prompt_insert_button,
        &editor_buffer,
        &editor_view,
        prompt_names_state.clone(),
    );
    let find_replace_bar = build_find_replace_bar(&editor_buffer, &editor_view);
    editor.add_overlay(&find_replace_bar.root);
    install_find_replace_shortcuts(&dialog, &editor_buffer, &editor_view, &find_replace_bar);
    apply_initial_draft(
        initial_draft.as_ref(),
        &title_entry,
        &description_entry,
        &author_entry,
        &variant_selector,
        &connection_selector,
        &safe_mode_check,
        &editor_buffer,
    );
    update_title_required_label(&title_required_label, &title_entry);
    refresh_prompt_token_highlights(&editor_buffer, &prompt_names_state.borrow());
    install_prompt_token_highlight_updates(&editor_buffer, prompt_names_state.clone());
    update_keyword_completion(
        &keyword_completion,
        variant_selector
            .active_text()
            .as_deref()
            .unwrap_or("Generic SQL"),
    );
    install_keyword_completion_variant_updates(&variant_selector, &keyword_completion);
    update_keyword_completion_connection(&keyword_completion, &connection_selector);
    install_keyword_completion_connection_updates(
        &connection_selector,
        &keyword_completion,
        connection_profiles,
        &editor_buffer,
    );
    update_editor_safe_mode_style(&editor_view, safe_mode_check.is_active());
    let validation_row = build_validation_row();
    install_formatting(&format_button, &editor_buffer, &editor_view, &keyword_completion, &validation_row);
    let submit_button_holder = Rc::new(RefCell::new(None::<gtk::Button>));
    let prompt_panel = build_prompt_manager_panel(
        &dialog,
        prompt_state.borrow().clone(),
        prompt_state
            .borrow()
            .iter()
            .map(|prompt| {
                (
                    prompt.variable_name.clone(),
                    crate::prompt_validation::validate_prompt(prompt),
                )
            })
            .collect(),
        {
            let prompt_state = prompt_state.clone();
            let prompt_names_state = prompt_names_state.clone();
            let prompt_insert_button = prompt_insert_button.clone();
            let submit_button_holder = submit_button_holder.clone();
            let title_entry = title_entry.clone();
            let description_entry = description_entry.clone();
            let author_entry = author_entry.clone();
            let variant_selector = variant_selector.clone();
            let connection_selector = connection_selector.clone();
            let safe_mode_check = safe_mode_check.clone();
            let editor_buffer = editor_buffer.clone();
            let query_editor_state = query_editor_state.clone();
            move |prompts| {
                let prompt_names = prompts
                    .iter()
                    .map(|prompt| prompt.variable_name.clone())
                    .collect::<Vec<_>>();
                prompt_insert_button.set_sensitive(!prompt_names.is_empty());
                prompt_names_state.replace(prompt_names);
                refresh_prompt_token_highlights(&editor_buffer, &prompt_names_state.borrow());
                prompt_state.replace(prompts);
                if let Some(button) = submit_button_holder.borrow().as_ref() {
                    update_create_button_sensitivity(
                        button,
                        &current_draft(
                            &query_editor_state,
                            &title_entry,
                            &description_entry,
                            &author_entry,
                            &variant_selector,
                            &connection_selector,
                            &safe_mode_check,
                            &editor_buffer,
                            &prompt_state,
                        ),
                    );
                }
            }
        },
    );
    let close_allowed = Rc::new(Cell::new(false));
    let close_guard_enabled = true;
    let initial_dialog_draft = Rc::new(current_draft(
        &query_editor_state,
        &title_entry,
        &description_entry,
        &author_entry,
        &variant_selector,
        &connection_selector,
        &safe_mode_check,
        &editor_buffer,
        &prompt_state,
    ));
    let request_dialog_close = build_report_dialog_close_request(
        &dialog,
        &query_editor_state,
        &title_entry,
        &description_entry,
        &author_entry,
        &variant_selector,
        &connection_selector,
        &safe_mode_check,
        &editor_buffer,
        &prompt_state,
        initial_dialog_draft,
        close_allowed.clone(),
        close_guard_enabled,
    );

    let action_bar = build_action_bar(
        &dialog,
        &query_editor_state,
        &title_entry,
        &description_entry,
        &author_entry,
        &variant_selector,
        &connection_selector,
        &safe_mode_check,
        &editor_buffer,
        &editor_view,
        validation_state.clone(),
        &validation_row,
        &prompt_state,
        &submit_button_holder,
        &title_required_label,
        submit_label,
        mode,
        request_dialog_close.clone(),
        close_allowed.clone(),
    );
    let query_list_panel = build_query_list_panel(&query_editor_state);
    {
        let query_editor_state_for_save = query_editor_state.clone();
        let variant_selector_for_save = variant_selector.clone();
        let connection_selector_for_save = connection_selector.clone();
        let editor_buffer_for_save = editor_buffer.clone();
        let prompt_state_for_save = prompt_state.clone();
        let on_save_active = Rc::new(move || {
            save_active_query_from_controls(
                &query_editor_state_for_save,
                &variant_selector_for_save,
                &connection_selector_for_save,
                &editor_buffer_for_save,
                &prompt_state_for_save,
            );
        });

        let variant_selector_for_load = variant_selector.clone();
        let connection_selector_for_load = connection_selector.clone();
        let editor_buffer_for_load = editor_buffer.clone();
        let prompt_names_state_for_load = prompt_names_state.clone();
        let on_load_query = Rc::new(move |query: ReportQuery| {
            load_query_into_controls(
                &query,
                &variant_selector_for_load,
                &connection_selector_for_load,
                &editor_buffer_for_load,
            );
            refresh_prompt_token_highlights(
                &editor_buffer_for_load,
                &prompt_names_state_for_load.borrow(),
            );
        });

        let submit_button_holder_for_refresh = submit_button_holder.clone();
        let query_editor_state_for_refresh = query_editor_state.clone();
        let title_entry_for_refresh = title_entry.clone();
        let description_entry_for_refresh = description_entry.clone();
        let author_entry_for_refresh = author_entry.clone();
        let variant_selector_for_refresh = variant_selector.clone();
        let connection_selector_for_refresh = connection_selector.clone();
        let safe_mode_check_for_refresh = safe_mode_check.clone();
        let editor_buffer_for_refresh = editor_buffer.clone();
        let prompt_state_for_refresh = prompt_state.clone();
        let on_refresh_submit = Rc::new(move || {
            if let Some(button) = submit_button_holder_for_refresh.borrow().as_ref() {
                update_create_button_sensitivity(
                    button,
                    &current_draft(
                        &query_editor_state_for_refresh,
                        &title_entry_for_refresh,
                        &description_entry_for_refresh,
                        &author_entry_for_refresh,
                        &variant_selector_for_refresh,
                        &connection_selector_for_refresh,
                        &safe_mode_check_for_refresh,
                        &editor_buffer_for_refresh,
                        &prompt_state_for_refresh,
                    ),
                );
            }
        });

        prompt_insert_button.set_sensitive(!prompt_names_state.borrow().is_empty());
        install_query_list_handlers(QueryListBehavior {
            parent: dialog.clone(),
            panel: query_list_panel.clone(),
            query_editor_state: query_editor_state.clone(),
            on_save_active,
            on_load_query,
            on_refresh_submit,
        });
    }

    let notebook = build_dialog_notebook(
        &metadata_page,
        &query_list_panel.root,
        &header_row,
        &editor,
        &validation_row,
        &keyword_completion.hint,
        &prompt_panel.root,
    );
    notebook.set_current_page(Some(notebook_page_for_initial_tab(initial_tab)));
    install_notebook_tab_shortcuts(&dialog, &notebook, &editor_buffer, &editor_view);
    // Cancel asks to close the window the same way Escape does, so unsaved changes are checked.
    let cancel_request = request_dialog_close.clone();
    install_report_dialog_close_handlers(&dialog, request_dialog_close, close_allowed.clone());
    root.append(&notebook);
    // Cancel at the left; the action at the right, with Safe Mode to its left.
    let header = gtk::HeaderBar::new();
    crate::ui::dialog_header::add_cancel_button(&header, move || cancel_request());
    header.pack_end(&action_bar);
    dialog.set_titlebar(Some(&header));

    dialog.set_child(Some(&root));

    install_auto_validation(
        connection_profiles,
        &variant_selector,
        &connection_selector,
        &safe_mode_check,
        &editor_buffer,
        &editor_view,
        &validation_row,
        validation_state,
        &prompt_names_state.borrow(),
    );

    dialog.present();

    if is_create_mode {
        let title_entry = title_entry.clone();
        glib::idle_add_local_once(move || {
            /*
             * New reports start with an auto-generated title, but selecting it
             * lets the user immediately replace the placeholder by typing.
             */
            title_entry.grab_focus();
            title_entry.select_region(0, -1);
        });
    } else {
        /*
         * Editing an existing query should immediately show the current
         * validation state and start the caret at the beginning of the SQL text
         * so keyboard users can begin reviewing from the top of the statement.
         */
        let title_entry = title_entry.clone();
        let notebook = notebook.clone();
        let buffer = editor_buffer.clone();
        let view = editor_view.clone();
        glib::idle_add_local_once(move || {
            title_entry.select_region(0, 0);
            notebook.set_current_page(Some(notebook_page_for_initial_tab(initial_tab)));
            if matches!(initial_tab, ReportDialogInitialTab::Query) {
                focus_query_editor_at_start(&buffer, &view);
            }
        });
    }
}

/// Converts an initial-tab enum into the notebook page index used by GTK.
fn notebook_page_for_initial_tab(initial_tab: ReportDialogInitialTab) -> u32 {
    match initial_tab {
        ReportDialogInitialTab::Info => 0,
        ReportDialogInitialTab::Query => 1,
        ReportDialogInitialTab::Prompts => 2,
    }
}

/// Installs Alt+1/Alt+2/Alt+3 tab switching for the report editor window.
fn install_notebook_tab_shortcuts(
    dialog: &gtk::Window,
    notebook: &gtk::Notebook,
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
) {
    let key_controller = gtk::EventControllerKey::new();
    {
        let notebook = notebook.clone();
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        key_controller.connect_key_pressed(move |_, key, _, state| {
            if !state.contains(gdk::ModifierType::ALT_MASK) {
                return glib::Propagation::Proceed;
            }

            let page = match key {
                gdk::Key::_1 => Some(0),
                gdk::Key::_2 => Some(1),
                gdk::Key::_3 => Some(2),
                _ => None,
            };

            let Some(page) = page else {
                return glib::Propagation::Proceed;
            };
            notebook.set_current_page(Some(page));
            if page == 1 {
                focus_query_editor_at_start(&editor_buffer, &editor_view);
            }
            glib::Propagation::Stop
        });
    }
    dialog.add_controller(key_controller);
}

/// Builds the shared close request used by Escape, Cancel, and window close.
fn build_report_dialog_close_request(
    dialog: &gtk::Window,
    query_editor_state: &QueryEditorState,
    title_entry: &gtk::Entry,
    description_buffer: &gtk::TextBuffer,
    author_entry: &gtk::Entry,
    variant_selector: &gtk::ComboBoxText,
    connection_selector: &gtk::ComboBoxText,
    safe_mode_check: &gtk::CheckButton,
    editor_buffer: &sourceview5::Buffer,
    prompt_state: &Rc<RefCell<Vec<ReportPrompt>>>,
    initial_draft: Rc<NewReportDraft>,
    close_allowed: Rc<Cell<bool>>,
    close_guard_enabled: bool,
) -> Rc<dyn Fn()> {
    let dialog = dialog.clone();
    let query_editor_state = query_editor_state.clone();
    let title_entry = title_entry.clone();
    let description_buffer = description_buffer.clone();
    let author_entry = author_entry.clone();
    let variant_selector = variant_selector.clone();
    let connection_selector = connection_selector.clone();
    let safe_mode_check = safe_mode_check.clone();
    let editor_buffer = editor_buffer.clone();
    let prompt_state = prompt_state.clone();

    Rc::new(move || {
        if close_allowed.get() || !close_guard_enabled {
            close_allowed.set(true);
            dialog.close();
            return;
        }

        let current = current_draft(
            &query_editor_state,
            &title_entry,
            &description_buffer,
            &author_entry,
            &variant_selector,
            &connection_selector,
            &safe_mode_check,
            &editor_buffer,
            &prompt_state,
        );
        if current == *initial_draft {
            close_allowed.set(true);
            dialog.close();
            return;
        }

        show_discard_report_changes_dialog(&dialog, close_allowed.clone());
    })
}

/// Installs Escape and OS-level close handling for the report editor dialog.
fn install_report_dialog_close_handlers(
    dialog: &gtk::Window,
    request_dialog_close: Rc<dyn Fn()>,
    close_allowed: Rc<Cell<bool>>,
) {
    {
        let request_dialog_close = request_dialog_close.clone();
        let close_allowed = close_allowed.clone();
        dialog.connect_close_request(move |_| {
            if close_allowed.get() {
                return glib::Propagation::Proceed;
            }

            request_dialog_close();
            glib::Propagation::Stop
        });
    }

    let key_controller = gtk::EventControllerKey::new();
    let request_dialog_close = request_dialog_close.clone();
    key_controller.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            request_dialog_close();
            return glib::Propagation::Stop;
        }

        glib::Propagation::Proceed
    });
    dialog.add_controller(key_controller);
}

/// Confirms discarding unsaved edits made in the report editor.
fn show_discard_report_changes_dialog(dialog: &gtk::Window, close_allowed: Rc<Cell<bool>>) {
    build_discard_report_changes_dialog(dialog, close_allowed).window.present();
}

/// Builds the discard confirmation. Only explicit confirmation enables the editor's close guard;
/// Cancel, Escape and window close leave the unsaved draft open.
fn build_discard_report_changes_dialog(
    editor: &gtk::Window,
    close_allowed: Rc<Cell<bool>>,
) -> ConfirmationDialog {
    let editor_for_close = editor.clone();
    build_confirmation(Some(editor), "Discard your changes to this report?",
        "All edits made since opening the report editor will be lost. This action cannot be undone.",
        "Discard Changes", true, move || {
            close_allowed.set(true);
            editor_for_close.close();
        }, || {})
}

/// Places the SQL editor cursor at the beginning and focuses the editor widget.
fn focus_query_editor_at_start(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
) {
    let start_iter = editor_buffer.start_iter();
    editor_buffer.place_cursor(&start_iter);
    editor_view.grab_focus();
    let mut scroll_iter = editor_buffer.start_iter();
    editor_view.scroll_to_iter(&mut scroll_iter, 0.0, false, 0.0, 0.0);
}

/// Applies one starting draft to the shared dialog controls.
fn apply_initial_draft(
    initial_draft: Option<&NewReportDraft>,
    title_entry: &gtk::Entry,
    description_buffer: &gtk::TextBuffer,
    author_entry: &gtk::Entry,
    variant_selector: &gtk::ComboBoxText,
    connection_selector: &gtk::ComboBoxText,
    safe_mode_check: &gtk::CheckButton,
    editor_buffer: &sourceview5::Buffer,
) {
    let Some(initial_draft) = initial_draft else {
        return;
    };

    title_entry.set_text(&initial_draft.title);
    description_buffer.set_text(initial_draft.description.as_deref().unwrap_or_default());
    author_entry.set_text(initial_draft.author.as_deref().unwrap_or_default());
    set_variant_selector_value(variant_selector, &initial_draft.sql_variant);
    connection_selector.set_active_id(initial_draft.connection_name.as_deref().or(Some("")));
    safe_mode_check.set_active(initial_draft.safe_mode);
    editor_buffer.set_text(&initial_draft.query_text);
}

/// Builds the full-width report metadata inputs shown on the Info tab.
fn build_metadata_page() -> (
    gtk::Box,
    gtk::Entry,
    gtk::Label,
    gtk::TextBuffer,
    gtk::Entry,
) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    page.set_hexpand(true);
    page.set_vexpand(true);

    let title_label = gtk::Label::new(Some("Title"));
    title_label.set_xalign(0.0);
    let title_entry = gtk::Entry::new();
    title_entry.set_hexpand(true);
    title_entry.set_tooltip_text(Some("Enter the report title."));
    let title_required_label = gtk::Label::new(Some("Required"));
    title_required_label.add_css_class("report-required-message");
    title_required_label.set_xalign(0.0);

    let title_section = build_title_section(&title_label, &title_entry, &title_required_label);

    let author_label = gtk::Label::new(Some("Author"));
    author_label.set_xalign(0.0);
    let author_entry = gtk::Entry::new();
    author_entry.set_hexpand(true);
    author_entry.set_tooltip_text(Some("Optionally enter report author or owner information."));

    let author_section = build_labeled_entry_section(&author_label, &author_entry);

    let description_label = gtk::Label::new(Some("Description"));
    description_label.set_xalign(0.0);
    let description_buffer = gtk::TextBuffer::new(None);
    let description_view = gtk::TextView::with_buffer(&description_buffer);
    description_view.set_wrap_mode(gtk::WrapMode::WordChar);
    description_view.set_top_margin(6);
    description_view.set_bottom_margin(6);
    description_view.set_left_margin(6);
    description_view.set_right_margin(6);
    description_view.set_vexpand(true);
    description_view.set_hexpand(true);
    description_view.set_tooltip_text(Some("Optionally describe what this report shows."));

    let description_scroller = gtk::ScrolledWindow::new();
    description_scroller.add_css_class("report-description-editor");
    description_scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    description_scroller.set_min_content_height(180);
    description_scroller.set_vexpand(true);
    description_scroller.set_hexpand(true);
    description_scroller.set_child(Some(&description_view));

    let description_section = gtk::Box::new(gtk::Orientation::Vertical, 4);
    description_section.set_hexpand(true);
    description_section.set_vexpand(true);
    description_section.append(&description_label);
    description_section.append(&description_scroller);

    page.append(&title_section);
    page.append(&author_section);
    page.append(&description_section);

    (
        page,
        title_entry,
        title_required_label,
        description_buffer,
        author_entry,
    )
}

/// Builds the title section with its required-field validation message.
fn build_title_section(
    label: &gtk::Label,
    entry: &gtk::Entry,
    required_label: &gtk::Label,
) -> gtk::Box {
    let section = gtk::Box::new(gtk::Orientation::Vertical, 4);
    section.set_hexpand(true);
    section.append(label);
    section.append(entry);
    section.append(required_label);
    section
}

/// Builds one full-width single-line metadata field section.
fn build_labeled_entry_section(label: &gtk::Label, entry: &gtk::Entry) -> gtk::Box {
    let section = gtk::Box::new(gtk::Orientation::Vertical, 4);
    section.set_hexpand(true);
    section.append(label);
    section.append(entry);
    section
}

/// Shows the title required message only when the title entry is blank.
fn update_title_required_label(required_label: &gtk::Label, title_entry: &gtk::Entry) {
    required_label.set_visible(title_entry.text().trim().is_empty());
}

/// Builds the tabbed container for Info, Query, and Prompts pages.
fn build_dialog_notebook(
    metadata_page: &gtk::Box,
    query_list_panel: &gtk::Box,
    header_row: &gtk::Box,
    editor: &gtk::Overlay,
    validation_row: &gtk::Label,
    names_hint: &gtk::Label,
    prompt_panel: &gtk::Box,
) -> gtk::Notebook {
    let notebook = gtk::Notebook::new();
    notebook.set_vexpand(true);
    notebook.set_hexpand(true);

    let info_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    info_page.set_margin_top(8);
    info_page.set_margin_bottom(8);
    info_page.set_margin_start(8);
    info_page.set_margin_end(8);
    info_page.append(metadata_page);

    let query_page = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    query_page.set_margin_top(8);
    query_page.set_margin_bottom(8);
    query_page.set_margin_start(8);
    query_page.set_margin_end(8);
    query_page.append(query_list_panel);
    query_page.append(&gtk::Separator::new(gtk::Orientation::Vertical));

    let query_editor_area = gtk::Box::new(gtk::Orientation::Vertical, 8);
    query_editor_area.set_hexpand(true);
    query_editor_area.set_vexpand(true);
    query_editor_area.append(header_row);
    query_editor_area.append(editor);
    query_editor_area.append(validation_row);
    query_editor_area.append(names_hint);
    query_page.append(&query_editor_area);

    let prompts_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    prompts_page.set_vexpand(true);
    prompts_page.set_hexpand(true);
    prompts_page.append(prompt_panel);

    notebook.append_page(&info_page, Some(&gtk::Label::new(Some("Info"))));
    notebook.append_page(&query_page, Some(&gtk::Label::new(Some("Query"))));
    notebook.append_page(&prompts_page, Some(&gtk::Label::new(Some("Prompts"))));
    notebook
}

/// Copies the current editor controls into the active query draft.
fn save_active_query_from_controls(
    query_editor_state: &QueryEditorState,
    variant_selector: &gtk::ComboBoxText,
    connection_selector: &gtk::ComboBoxText,
    editor_buffer: &sourceview5::Buffer,
    prompt_state: &Rc<RefCell<Vec<ReportPrompt>>>,
) {
    let active_index = query_editor_state.active_index.get();
    let mut queries = query_editor_state.queries.borrow_mut();
    let Some(query) = queries.get_mut(active_index) else {
        return;
    };

    let prompt_names = prompt_state
        .borrow()
        .iter()
        .map(|prompt| prompt.variable_name.clone())
        .collect::<Vec<_>>();
    query.sql_variant = variant_selector
        .active_text()
        .map(|value| value.to_string())
        .unwrap_or_else(|| String::from("Generic SQL"));
    query.connection_name = active_connection_name(connection_selector);
    query.query_text = editor_buffer
        .text(
            &editor_buffer.start_iter(),
            &editor_buffer.end_iter(),
            false,
        )
        .to_string();
    query.query_parts = query_parts_from_rendered_text(&query.query_text, &prompt_names);
}

/// Loads one query draft into the shared query editor controls.
fn load_query_into_controls(
    query: &ReportQuery,
    variant_selector: &gtk::ComboBoxText,
    connection_selector: &gtk::ComboBoxText,
    editor_buffer: &sourceview5::Buffer,
) {
    set_variant_selector_value(variant_selector, &query.sql_variant);
    connection_selector.set_active_id(query.connection_name.as_deref().or(Some("")));
    editor_buffer.set_text(&query.query_text);
}

/// Builds the combined header row shown above the SQL editor.
fn build_header_row(
    connection_selector: &gtk::ComboBoxText,
    variant_selector: &gtk::ComboBoxText,
    prompt_insert_button: &gtk::Button,
    format_button: &gtk::Button,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);

    let connection_label = gtk::Label::new(Some("Connection"));
    connection_label.set_xalign(0.0);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);

    let variant_label = gtk::Label::new(Some("SQL Variant"));
    variant_label.set_xalign(0.0);

    row.append(&connection_label);
    row.append(connection_selector);
    row.append(&variant_label);
    row.append(variant_selector);
    row.append(&spacer);
    row.append(prompt_insert_button);
    row.append(format_button);
    row
}

/// Builds the prompt insertion button shown above the SQL editor.
fn build_insert_prompt_button(prompt_names: &[String]) -> gtk::Button {
    let button = build_editor_button(crate::icons::PROMPT_INSERT_ICON_NAME, "Insert Prompt", "Insert Prompt");
    button.set_sensitive(!prompt_names.is_empty());
    button
}

/// Builds a button with only an icon for the row above the SQL editor.
fn build_editor_button(icon_name: &str, name: &str, tooltip: &str) -> gtk::Button {
    let icon = gtk::Image::from_icon_name(icon_name);
    icon.set_pixel_size(crate::icons::EDITOR_ICON_SIZE);
    let button = gtk::Button::builder().child(&icon).tooltip_text(tooltip).build();
    button.add_css_class("image-button");
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    button
}

/// Opens a small prompt picker and inserts the chosen prompt at the editor cursor.
fn install_insert_prompt_button(
    button: &gtk::Button,
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    prompt_names: Rc<RefCell<Vec<String>>>,
) {
    let editor_buffer = editor_buffer.clone();
    let editor_view = editor_view.clone();
    button.connect_clicked(move |button| {
        let listbox = gtk::ListBox::new();
        listbox.set_selection_mode(gtk::SelectionMode::Single);
        populate_keyword_completion_rows(&listbox, &prompt_names.borrow());

        let popover = gtk::Popover::builder()
            .autohide(true)
            .has_arrow(true)
            .child(&listbox)
            .build();
        popover.set_parent(button);

        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let popover_for_row = popover.clone();
        listbox.connect_row_activated(move |_, row| {
            if let Some(prompt_name) = keyword_from_completion_row(row) {
                insert_prompt_token_at_cursor(&editor_buffer, &editor_view, &prompt_name);
                popover_for_row.popdown();
            }
        });

        popover.popup();
    });
}

/// Builds the SQL dialect selector used by validation and future save logic.
fn build_variant_selector() -> gtk::ComboBoxText {
    let selector = gtk::ComboBoxText::new();
    for name in sql_dialects::names() {
        selector.append_text(name);
    }
    selector.set_active(Some(0));
    selector.set_tooltip_text(Some("Select the SQL dialect used by this report."));
    selector
}

/// Selects one SQL dialect in the combo box when that dialect is available.
fn set_variant_selector_value(selector: &gtk::ComboBoxText, sql_variant: &str) {
    if let Some(index) = sql_dialects::names()
        .iter()
        .position(|name| *name == sql_variant)
    {
        selector.set_active(Some(index as u32));
    }
}

/// Builds the initial saved-connection selector for the report draft.
fn build_connection_selector(connection_profiles: &[ConnectionProfile]) -> gtk::ComboBoxText {
    let selector = gtk::ComboBoxText::new();
    selector.append(Some(""), "No Connection");
    for connection_profile in connection_profiles {
        selector.append(Some(&connection_profile.name), &connection_profile.name);
    }
    selector.set_active_id(Some(""));
    selector.set_tooltip_text(Some("Choose the saved connection this report should use."));
    selector
}

/// Picks the light or dark source style scheme matching the current theme.
pub(crate) fn apply_editor_style_scheme(buffer: &sourceview5::Buffer) {
    let dark = relm4::adw::StyleManager::default().is_dark();
    let manager = sourceview5::StyleSchemeManager::default();
    let candidates: &[&str] = if dark {
        &["Adwaita-dark", "oblivion", "classic-dark"]
    } else {
        &["Adwaita", "classic"]
    };
    if let Some(scheme) = candidates.iter().find_map(|id| manager.scheme(id)) {
        buffer.set_style_scheme(Some(&scheme));
    }
}

/// Builds the SQL editor overlay using GtkSourceView for syntax highlighting.
fn build_sql_editor() -> (gtk::Overlay, sourceview5::Buffer, sourceview5::View) {
    let buffer = sourceview5::Buffer::new(None);
    let language_manager = sourceview5::LanguageManager::new();

    /*
     * GtkSourceView highlights SQL generically. That is good enough for the
     * first shell dialog even though later validation will distinguish between
     * dialects such as Snowflake and PostgreSQL.
     */
    if let Some(sql_language) = language_manager.language("sql") {
        buffer.set_language(Some(&sql_language));
    }
    buffer.set_highlight_syntax(true);
    buffer.set_highlight_matching_brackets(true);
    buffer.set_enable_undo(true);
    // Follow the app's light or dark style so the editor and its syntax colours match the theme.
    apply_editor_style_scheme(&buffer);
    {
        let weak = buffer.downgrade();
        relm4::adw::StyleManager::default().connect_dark_notify(move |_| {
            if let Some(buffer) = weak.upgrade() {
                apply_editor_style_scheme(&buffer);
            }
        });
    }
    ensure_error_tag(&buffer);
    ensure_find_highlight_tag(&buffer);
    ensure_prompt_token_tag(&buffer);

    let view = sourceview5::View::with_buffer(&buffer);
    view.set_monospace(true);
    view.set_show_line_numbers(true);
    view.set_highlight_current_line(true);
    view.set_tab_width(4);
    view.set_indent_width(4);
    view.set_insert_spaces_instead_of_tabs(true);
    view.set_auto_indent(true);
    view.set_vexpand(true);
    view.set_hexpand(true);
    view.add_css_class("sql-editor");
    keep_text_off_scrollbars(&view);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    scroller.set_hexpand(true);
    scroller.set_child(Some(&view));

    let overlay = gtk::Overlay::new();
    overlay.set_vexpand(true);
    overlay.set_hexpand(true);
    overlay.set_child(Some(&scroller));
    (overlay, buffer, view)
}

/// Leaves the right and bottom edge of the editor blank, because the scrollbars are drawn on top of it there.
///
/// These are gutters, not margins: a margin scrolls with the text, so the bars would still cover the lines
/// in the middle of a long query.
fn keep_text_off_scrollbars(view: &sourceview5::View) {
    let blank = |width, height| gtk::Box::builder().width_request(width).height_request(height).can_target(false).build();
    view.set_gutter(gtk::TextWindowType::Right, Some(&blank(SCROLLBAR_SPACE, -1)));
    view.set_gutter(gtk::TextWindowType::Bottom, Some(&blank(-1, SCROLLBAR_SPACE)));
}

/// Installs keyword completion on the SQL editor.
fn install_keyword_completion(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    names: SqlNames,
    selected_schema: Option<String>,
    prompt_names: Rc<RefCell<Vec<String>>>,
) -> SqlKeywordCompletion {
    // Choosing needs the list, and the list what choosing does.
    let chosen: Rc<RefCell<Option<Box<dyn Fn(&str)>>>> = Rc::default();
    let list = Suggestions::new({
        let chosen = chosen.clone();
        move |name| {
            if let Some(choose) = chosen.borrow().as_ref() {
                choose(name);
            }
        }
    });

    let popover = gtk::Popover::builder()
        .autohide(false)
        .has_arrow(false)
        .halign(gtk::Align::Start)
        .child(&list.root)
        .build();
    popover.add_css_class("sql-keyword-completion-popover");
    popover.set_parent(editor_view);
    popover.set_visible(false);

    let connection_name = Rc::new(RefCell::new(None::<String>));
    let act = |act: fn(&SqlNames, Option<&str>)| {
        let (names, connection_name) = (names.clone(), connection_name.clone());
        move || {
            let connection_name = connection_name.borrow().clone();
            act(&names, connection_name.as_deref());
        }
    };
    let hint = super::sql_names_hint::build(act(SqlNames::connect), act(SqlNames::retry));
    let menu = gtk::gio::Menu::new();
    let format = gtk::gio::MenuItem::new(Some("Format SQL"), Some("sql-editor.format"));
    format.set_attribute_value("accel", Some(&FORMAT_SHORTCUT.to_variant()));
    menu.append_item(&format);
    menu.append(Some("Refresh Table and Field Names"), Some("sql-names.refresh"));
    editor_view.set_extra_menu(Some(&menu));
    let actions = gtk::gio::SimpleActionGroup::new();
    let refresh_action = gtk::gio::SimpleAction::new("refresh", None);
    let refresh = act(SqlNames::refresh);
    refresh_action.connect_activate(move |_, _| refresh());
    actions.add_action(&refresh_action);
    editor_view.insert_action_group("sql-names", Some(&actions));

    let completion = SqlKeywordCompletion {
        popover,
        list,
        sql_variant: Rc::new(RefCell::new(String::from("Generic SQL"))),
        connection_name,
        names,
        selected_schema,
        replace: Rc::default(),
        waiting: Rc::default(),
        hint,
        arguments: ArgumentHint::new(editor_view),
        prompt_names,
        schema_prompt_available: Rc::new(RefCell::new(false)),
        stop_search: Rc::default(),
    };

    {
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let completion_for_rows = completion.clone();
        chosen.replace(Some(Box::new(move |name| insert_keyword_completion(&editor_buffer, &editor_view, &completion_for_rows, name))));
    }

    {
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let completion_for_changed = completion.clone();
        editor_buffer.clone().connect_changed(move |_| {
            update_keyword_completion_popup(
                &editor_buffer,
                &editor_view,
                &completion_for_changed,
                false,
            );
        });
    }

    {
        let (editor_view, completion) = (editor_view.clone(), completion.clone());
        editor_buffer.connect_cursor_position_notify(move |editor_buffer| {
            let call = with_completion_request(editor_buffer, &completion, None, |request| request.call());
            completion.arguments.update(&editor_view, editor_buffer, call);
        });
    }

    install_keyword_completion_key_handling(editor_buffer, editor_view, &completion);
    completion
}

/// Lets the button, the editor's menu and Ctrl+Shift+F lay out the SQL in the editor.
fn install_formatting(button: &gtk::Button, editor_buffer: &sourceview5::Buffer, editor_view: &sourceview5::View, completion: &SqlKeywordCompletion, status_label: &gtk::Label) {
    let format: Rc<dyn Fn()> = {
        let (editor_buffer, editor_view, completion, status_label) = (editor_buffer.clone(), editor_view.clone(), completion.clone(), status_label.clone());
        Rc::new(move || format_editor(&editor_buffer, &editor_view, &completion, &status_label))
    };
    button.connect_clicked({
        let (format, editor_view) = (format.clone(), editor_view.clone());
        move |_| {
            format();
            editor_view.grab_focus();
        }
    });
    let action = gtk::gio::SimpleAction::new("format", None);
    action.connect_activate({
        let format = format.clone();
        move |_, _| format()
    });
    let actions = gtk::gio::SimpleActionGroup::new();
    actions.add_action(&action);
    editor_view.insert_action_group("sql-editor", Some(&actions));

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, state| {
        let is_wanted = state.contains(crate::platform::primary_modifier() | gdk::ModifierType::SHIFT_MASK) && matches!(key, gdk::Key::f | gdk::Key::F);
        if is_wanted {
            format();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    editor_view.add_controller(keys);
}

fn format_editor(editor_buffer: &sourceview5::Buffer, editor_view: &sourceview5::View, completion: &SqlKeywordCompletion, status_label: &gtk::Label) {
    completion.waiting.set(None);
    completion.hide();
    let sql = editor_buffer.text(&editor_buffer.start_iter(), &editor_buffer.end_iter(), false);
    let dialect = crate::sql_dialects::named(&completion.sql_variant.borrow());
    let formatted = match sql_format::format(&sql, dialect, &FormatOptions::default()) {
        Ok(formatted) => formatted,
        Err(error) => return status_label.set_label(&error.to_string()),
    };
    if formatted == sql.as_str() {
        return;
    }
    let cursor = sql_format::same_place(&sql, editor_buffer.cursor_position().max(0) as usize, &formatted);
    // One step for Undo.
    editor_buffer.begin_user_action();
    editor_buffer.delete(&mut editor_buffer.start_iter(), &mut editor_buffer.end_iter());
    editor_buffer.insert(&mut editor_buffer.start_iter(), &formatted);
    editor_buffer.place_cursor(&editor_buffer.iter_at_offset(cursor as i32));
    editor_buffer.end_user_action();
    // The new text is no reason to suggest something.
    completion.waiting.set(None);
    completion.hide();
    editor_view.scroll_mark_onscreen(&editor_buffer.get_insert());
}

/// Follows the names that the application reads and the state of the connection for as long as the dialog is open.
fn install_names_updates(dialog: &gtk::Window, editor_buffer: &sourceview5::Buffer, editor_view: &sourceview5::View, completion: &SqlKeywordCompletion) {
    let editor = completion.names.open_editor({
        let (editor_buffer, editor_view, completion) = (editor_buffer.clone(), editor_view.clone(), completion.clone());
        move || {
            request_missing_names(&editor_buffer, &completion);
            // Suggestions that were asked for appear when their names arrive, unless the user went on.
            if let Some((cursor, force_open)) = completion.waiting.get()
                && cursor == editor_buffer.cursor_position()
                && editor_view.has_focus()
            {
                update_keyword_completion_popup(&editor_buffer, &editor_view, &completion, force_open);
            }
        }
    });
    let names = completion.names.clone();
    // The dialog's own parts keep it alive after it is closed, so that it is not destroyed then.
    dialog.connect_unrealize(move |_| names.close_editor(editor));
}

/// Has the names read that the SQL in the editor has a use for, and says so under the editor when that is not possible.
/// Returns whether names may still arrive.
fn request_missing_names(editor_buffer: &sourceview5::Buffer, completion: &SqlKeywordCompletion) -> bool {
    let connection_name = completion.connection_name.borrow().clone();
    let connection_name = connection_name.as_deref();
    let (metadata, _) = completion.names.of(connection_name);
    let needed = with_completion_request(editor_buffer, completion, metadata.as_deref(), |request| request.names_needed());
    let is_waiting = metadata.is_none() || !needed.is_empty();
    completion.names.want(connection_name, needed);
    let (_, status) = completion.names.of(connection_name);
    super::sql_names_hint::show(&completion.hint, connection_name, &status);
    is_waiting
}

fn with_completion_request<T>(
    editor_buffer: &sourceview5::Buffer,
    completion: &SqlKeywordCompletion,
    metadata: Option<&SqlMetadata>,
    work: impl FnOnce(SqlCompletionRequest) -> T,
) -> T {
    let sql_text = editor_buffer.text(&editor_buffer.start_iter(), &editor_buffer.end_iter(), false);
    work(SqlCompletionRequest {
        sql_variant: &completion.sql_variant.borrow(),
        sql_text: &sql_text,
        cursor: editor_buffer.cursor_position().max(0) as usize,
        metadata,
        selected_schema: completion.selected_schema.as_deref(),
    })
}

/// Updates SQL keyword proposals whenever the selected SQL dialect changes.
fn update_keyword_completion(completion: &SqlKeywordCompletion, sql_variant: &str) {
    completion.sql_variant.replace(sql_variant.to_string());
}

/// Connects SQL variant changes to keyword completion updates.
fn install_keyword_completion_variant_updates(
    variant_selector: &gtk::ComboBoxText,
    completion: &SqlKeywordCompletion,
) {
    let completion = completion.clone();
    variant_selector.connect_changed(move |selector| {
        update_keyword_completion(
            &completion,
            selector.active_text().as_deref().unwrap_or("Generic SQL"),
        );
        completion.hide();
    });
}

/// Updates the selected connection used by metadata-backed completion.
fn update_keyword_completion_connection(
    completion: &SqlKeywordCompletion,
    connection_selector: &gtk::ComboBoxText,
) {
    completion
        .connection_name
        .replace(active_connection_name(connection_selector));
}

/// Connects connection changes to metadata-backed completion updates.
fn install_keyword_completion_connection_updates(
    connection_selector: &gtk::ComboBoxText,
    completion: &SqlKeywordCompletion,
    connection_profiles: &[ConnectionProfile],
    editor_buffer: &sourceview5::Buffer,
) {
    request_missing_names(editor_buffer, completion);
    let editor_buffer = editor_buffer.clone();
    let completion = completion.clone();
    let connection_profiles = connection_profiles.to_vec();
    connection_selector.connect_changed(move |selector| {
        update_keyword_completion_connection(&completion, selector);
        update_schema_prompt_completion_availability(&completion, &connection_profiles, selector);
        request_missing_names(&editor_buffer, &completion);
        completion.hide();
    });
}

/// Updates whether `??schema??` should be offered for the selected connection.
fn update_schema_prompt_completion_availability(
    completion: &SqlKeywordCompletion,
    connection_profiles: &[ConnectionProfile],
    connection_selector: &gtk::ComboBoxText,
) {
    let connection_supports_schemas = active_connection_name(connection_selector)
        .and_then(|connection_name| {
            connection_profiles
                .iter()
                .find(|profile| profile.name == connection_name)
                .map(|profile| profile.supports_schemas)
        })
        .unwrap_or(false);
    completion
        .schema_prompt_available
        .replace(connection_supports_schemas);
}

/// Installs keyboard navigation for the SQL keyword completion popover.
fn install_keyword_completion_key_handling(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    completion: &SqlKeywordCompletion,
) {
    let key_controller = gtk::EventControllerKey::new();
    key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let editor_buffer = editor_buffer.clone();
    let editor_view_for_keys = editor_view.clone();
    let completion = completion.clone();
    key_controller.connect_key_pressed(move |_, key, _, state| {
        if key == gdk::Key::BackSpace
            && delete_prompt_token_near_cursor(&editor_buffer, &completion.prompt_names.borrow())
        {
            return glib::Propagation::Stop;
        }

        if state.contains(crate::platform::primary_modifier()) && key == gdk::Key::space {
            update_keyword_completion_popup(
                &editor_buffer,
                &editor_view_for_keys,
                &completion,
                true,
            );
            return glib::Propagation::Stop;
        }

        if !completion.popover.is_visible() {
            if key == gdk::Key::Escape && completion.arguments.close() {
                return glib::Propagation::Stop;
            }
            return glib::Propagation::Proceed;
        }

        match key {
            gdk::Key::Down => {
                completion.list.move_by(1);
                glib::Propagation::Stop
            }
            gdk::Key::Up => {
                completion.list.move_by(-1);
                glib::Propagation::Stop
            }
            gdk::Key::Page_Down | gdk::Key::KP_Page_Down => {
                completion.list.move_page(1);
                glib::Propagation::Stop
            }
            gdk::Key::Page_Up | gdk::Key::KP_Page_Up => {
                completion.list.move_page(-1);
                glib::Propagation::Stop
            }
            // With nothing selected these keys do what they always do.
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::Tab if completion.list.selected().is_none() => {
                completion.waiting.set(None);
                completion.hide();
                glib::Propagation::Proceed
            }
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::Tab => {
                insert_selected_keyword_completion(
                    &editor_buffer,
                    &editor_view_for_keys,
                    &completion,
                );
                glib::Propagation::Stop
            }
            gdk::Key::Escape => {
                completion.waiting.set(None);
                completion.hide();
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });
    editor_view.add_controller(key_controller);
}

/// Keeps prompt tokens visually distinct as the SQL text changes.
fn install_prompt_token_highlight_updates(
    editor_buffer: &sourceview5::Buffer,
    prompt_names: Rc<RefCell<Vec<String>>>,
) {
    let editor_buffer = editor_buffer.clone();
    editor_buffer.clone().connect_changed(move |_| {
        refresh_prompt_token_highlights(&editor_buffer, &prompt_names.borrow());
    });
}

/// Applies the prompt token background tag to known rendered prompt markers.
fn refresh_prompt_token_highlights(editor_buffer: &sourceview5::Buffer, prompt_names: &[String]) {
    editor_buffer.remove_tag_by_name(
        SQL_PROMPT_TOKEN_TAG_NAME,
        &editor_buffer.start_iter(),
        &editor_buffer.end_iter(),
    );

    let sql_text = editor_buffer
        .text(
            &editor_buffer.start_iter(),
            &editor_buffer.end_iter(),
            false,
        )
        .to_string();
    for prompt_name in prompt_names {
        let token_text = format!("??{prompt_name}??");
        for (start_offset, _) in sql_text.match_indices(&token_text) {
            let start = editor_buffer.iter_at_offset(start_offset as i32);
            let end = editor_buffer.iter_at_offset((start_offset + token_text.len()) as i32);
            editor_buffer.apply_tag_by_name(SQL_PROMPT_TOKEN_TAG_NAME, &start, &end);
        }
    }
    for (start_offset, _) in sql_text.match_indices("??schema??") {
        let start = editor_buffer.iter_at_offset(start_offset as i32);
        let end = editor_buffer.iter_at_offset((start_offset + "??schema??".len()) as i32);
        editor_buffer.apply_tag_by_name(SQL_PROMPT_TOKEN_TAG_NAME, &start, &end);
    }
}

/// Deletes an entire rendered prompt token when backspace is pressed beside it.
fn delete_prompt_token_near_cursor(
    editor_buffer: &sourceview5::Buffer,
    prompt_names: &[String],
) -> bool {
    let cursor_offset = editor_buffer.cursor_position().max(0) as usize;
    let sql_text = editor_buffer
        .text(
            &editor_buffer.start_iter(),
            &editor_buffer.end_iter(),
            false,
        )
        .to_string();
    // GTK offsets are characters; the span helper works on byte offsets.
    let Some((start_byte, end_byte)) = prompt_token_span_around_offset(
        &sql_text,
        char_offset_to_byte_offset(&sql_text, cursor_offset),
        prompt_names,
        true,
    ) else {
        return false;
    };
    let start_offset = sql_text[..start_byte].chars().count();
    let end_offset = sql_text[..end_byte].chars().count();

    let mut start = editor_buffer.iter_at_offset(start_offset as i32);
    let mut end = editor_buffer.iter_at_offset(end_offset as i32);
    editor_buffer.delete(&mut start, &mut end);
    true
}

/// Finds a rendered prompt token touching the supplied cursor offset.
fn prompt_token_span_around_offset(
    sql_text: &str,
    cursor_offset: usize,
    prompt_names: &[String],
    include_schema: bool,
) -> Option<(usize, usize)> {
    let mut token_names = prompt_names.to_vec();
    if include_schema {
        token_names.push(String::from("schema"));
    }

    for prompt_name in token_names {
        let token_text = format!("??{prompt_name}??");
        for (start, _) in sql_text.match_indices(&token_text) {
            let end = start + token_text.len();
            /*
             * Backspace should treat the prompt as atomic when the cursor is
             * inside the rendered token or immediately after it.
             */
            if cursor_offset > start && cursor_offset <= end {
                return Some((start, end));
            }
        }
    }

    None
}

/// Refreshes the visible keyword matches for the word currently being typed.
fn update_keyword_completion_popup(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    completion: &SqlKeywordCompletion,
    force_open: bool,
) {
    let may_get_names = request_missing_names(editor_buffer, completion);
    completion.waiting.set(None);
    completion.stop_search.borrow().store(true, Ordering::Relaxed);
    if !editor_can_show_completion_popup(editor_view) {
        completion.hide();
        return;
    }

    if let Some(prompt_prefix) = current_prompt_completion_prefix(editor_buffer) {
        let mut prompt_names = completion.prompt_names.borrow().clone();
        if *completion.schema_prompt_available.borrow()
            && !prompt_names.iter().any(|name| name == "schema")
        {
            prompt_names.push(String::from("schema"));
        }
        let matches = prompt_names
            .iter()
            .filter(|prompt_name| {
                prompt_name
                    .to_ascii_lowercase()
                    .starts_with(&prompt_prefix.to_ascii_lowercase())
            })
            .map(|prompt_name| Suggestion::from(format!("??{prompt_name}??")))
            .collect::<Vec<_>>();
        if matches.is_empty() {
            completion.hide();
            return;
        }

        completion.list.show(&matches, true, false);
        point_keyword_completion_at_cursor(editor_buffer, editor_view, completion);
        completion.popover.popup();
        return;
    }

    let (metadata, _) = completion.names.of(completion.connection_name.borrow().as_deref());
    let found = with_completion_request(editor_buffer, completion, metadata.as_deref(), |request| request.complete());
    if !force_open && !found.is_begun {
        completion.hide();
        return;
    }
    if may_get_names {
        completion.waiting.set(Some((editor_buffer.cursor_position(), force_open)));
    }
    completion.replace.set((found.replace.start as i32, found.replace.end as i32));
    if found.is_partial && let Some(metadata) = metadata {
        search_with_typos(editor_buffer, editor_view, completion, metadata);
        if found.items.is_empty() && completion.popover.is_visible() {
            // What is there stays until the result is, as the list would flicker with each letter otherwise.
            completion.list.unselect();
            return;
        }
    }
    show_found_names(editor_buffer, editor_view, completion, found);
}

fn show_found_names(editor_buffer: &sourceview5::Buffer, editor_view: &sourceview5::View, completion: &SqlKeywordCompletion, found: SqlCompletion) {
    let matches = found.items.into_iter().map(|item| Suggestion { name: item.insert_text, detail: item.detail }).collect::<Vec<_>>();
    if matches.is_empty() {
        // Names with typos may still follow.
        completion.popover.popdown();
        return;
    }

    // The names may have come while the user was choosing already.
    completion.list.show(&matches, found.is_close, completion.popover.is_visible());
    point_keyword_completion_at_cursor(editor_buffer, editor_view, completion);
    completion.popover.popup();
}

/// Looks for names with typos in the background, and shows them with the others unless the user went on.
fn search_with_typos(editor_buffer: &sourceview5::Buffer, editor_view: &sourceview5::View, completion: &SqlKeywordCompletion, metadata: Arc<SqlMetadata>) {
    let stop = Arc::<AtomicBool>::default();
    completion.stop_search.replace(stop.clone());
    let cursor = editor_buffer.cursor_position();
    let sql_text = editor_buffer.text(&editor_buffer.start_iter(), &editor_buffer.end_iter(), false).to_string();
    let (sql_variant, selected_schema) = (completion.sql_variant.borrow().clone(), completion.selected_schema.clone());
    let search = gtk::gio::spawn_blocking({
        let stop = stop.clone();
        move || {
            let request = SqlCompletionRequest {
                sql_variant: &sql_variant,
                sql_text: &sql_text,
                cursor: cursor.max(0) as usize,
                metadata: Some(&metadata),
                selected_schema: selected_schema.as_deref(),
            };
            request.complete_with_typos(&stop)
        }
    });
    let (editor_buffer, editor_view, completion) = (editor_buffer.clone(), editor_view.clone(), completion.clone());
    glib::spawn_future_local(async move {
        let found = search.await;
        if stop.load(Ordering::Relaxed) {
            return;
        }
        match found {
            Ok(found) if cursor == editor_buffer.cursor_position() && editor_view.has_focus() && editor_can_show_completion_popup(&editor_view) => {
                show_found_names(&editor_buffer, &editor_view, &completion, found);
            }
            _ => completion.popover.popdown(),
        }
    });
}

/// Returns whether the SQL editor is attached deeply enough for popup windows.
fn editor_can_show_completion_popup(editor_view: &sourceview5::View) -> bool {
    /*
     * Imported reports set the editor buffer while the dialog is still being
     * constructed. That emits `changed` before GTK has attached the editor to a
     * realized native surface; attempting to open a Popover at that point can
     * abort inside GDK popup creation. User-triggered completion only needs to
     * work after the editor is mapped, so skip early programmatic updates.
     */
    editor_view.root().is_some() && editor_view.is_mapped()
}

/// Returns the selected saved connection name from a combo box.
fn active_connection_name(connection_selector: &gtk::ComboBoxText) -> Option<String> {
    connection_selector
        .active_id()
        .map(|value| value.to_string())
        .filter(|value| !value.trim().is_empty())
}

/// Returns the prompt variable prefix when the cursor follows a `??` prompt marker.
fn current_prompt_completion_prefix(editor_buffer: &sourceview5::Buffer) -> Option<String> {
    let cursor_offset = editor_buffer.cursor_position().max(0) as usize;
    let sql_text = editor_buffer
        .text(
            &editor_buffer.start_iter(),
            &editor_buffer.end_iter(),
            false,
        )
        .to_string();
    // GTK reports the cursor in characters; the prefix helper works on byte offsets.
    prompt_completion_prefix_at(&sql_text, char_offset_to_byte_offset(&sql_text, cursor_offset))
}

/// Converts a character offset into a byte offset, clamping to the end of the text.
fn char_offset_to_byte_offset(text: &str, char_offset: usize) -> usize {
    text.char_indices()
        .nth(char_offset)
        .map_or(text.len(), |(index, _)| index)
}

/// Returns the active prompt-completion prefix at one byte offset.
fn prompt_completion_prefix_at(sql_text: &str, cursor_offset: usize) -> Option<String> {
    if cursor_offset > sql_text.len() {
        return None;
    }

    let before_cursor = &sql_text[..cursor_offset];
    let marker_start = before_cursor.rfind("??")?;
    if marker_start > 0
        && before_cursor[..marker_start]
            .chars()
            .next_back()
            .is_some_and(is_sql_completion_identifier_char)
    {
        return None;
    }

    let prefix = &before_cursor[marker_start + 2..];
    if prefix.contains("??")
        || prefix
            .chars()
            .any(|character| !is_sql_completion_identifier_char(character))
    {
        return None;
    }

    Some(prefix.to_string())
}

/// Returns whether one character can be part of a SQL completion token.
fn is_sql_completion_identifier_char(value: char) -> bool {
    value.is_ascii_alphanumeric() || value == '_'
}

/// Rebuilds the keyword completion listbox from one filtered keyword set.
fn populate_keyword_completion_rows(listbox: &gtk::ListBox, matches: &[String]) {
    while let Some(child) = listbox.first_child() {
        listbox.remove(&child);
    }

    for keyword in matches {
        let label = gtk::Label::new(Some(keyword));
        label.set_xalign(0.0);
        label.set_margin_top(4);
        label.set_margin_bottom(4);
        label.set_margin_start(8);
        label.set_margin_end(8);

        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&label));
        listbox.append(&row);
    }
}

/// Positions the completion popover at the SQL editor cursor.
fn point_keyword_completion_at_cursor(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    completion: &SqlKeywordCompletion,
) {
    let cursor = editor_buffer.iter_at_offset(editor_buffer.cursor_position());
    let cursor_location = editor_view.iter_location(&cursor);
    let (window_x, window_y) = editor_view.buffer_to_window_coords(
        gtk::TextWindowType::Widget,
        cursor_location.x(),
        cursor_location.y() + cursor_location.height(),
    );
    let pointing_to = gdk::Rectangle::new(window_x, window_y, 1, 1);
    completion.popover.set_pointing_to(Some(&pointing_to));
}

/// Inserts the currently selected keyword completion.
fn insert_selected_keyword_completion(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    completion: &SqlKeywordCompletion,
) {
    let Some(keyword) = completion.list.selected() else { return };
    insert_keyword_completion(editor_buffer, editor_view, completion, &keyword);
}

/// Extracts the keyword text stored in one completion row.
fn keyword_from_completion_row(row: &gtk::ListBoxRow) -> Option<String> {
    row.child()?
        .downcast::<gtk::Label>()
        .ok()
        .map(|label| label.text().to_string())
}

/// Replaces the current prefix with the selected keyword completion.
fn insert_keyword_completion(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    completion: &SqlKeywordCompletion,
    keyword: &str,
) {
    if keyword.starts_with("??") && keyword.ends_with("??") {
        insert_prompt_completion(editor_buffer, editor_view, completion, keyword);
        return;
    }

    let (start, end) = completion.replace.get();
    editor_buffer.begin_user_action();
    editor_buffer.delete(&mut editor_buffer.iter_at_offset(start), &mut editor_buffer.iter_at_offset(end));
    editor_buffer.insert(&mut editor_buffer.iter_at_offset(start), keyword);
    editor_buffer.end_user_action();
    // The names that this choice has read are not to open the list again.
    completion.waiting.set(None);
    completion.hide();
    editor_view.grab_focus();
}

/// Replaces the current `??prefix` input with a full rendered prompt token.
fn insert_prompt_completion(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    completion: &SqlKeywordCompletion,
    token_text: &str,
) {
    let Some((start_offset, end_offset)) = prompt_completion_range_before_cursor(editor_buffer)
    else {
        insert_prompt_token_at_cursor(editor_buffer, editor_view, token_text.trim_matches('?'));
        completion.hide();
        return;
    };

    let mut start = editor_buffer.iter_at_offset(start_offset);
    let mut end = editor_buffer.iter_at_offset(end_offset);
    editor_buffer.delete(&mut start, &mut end);
    let mut insert_at = editor_buffer.iter_at_offset(start.offset());
    editor_buffer.insert(&mut insert_at, token_text);
    completion.hide();
    editor_view.grab_focus();
}

/// Returns the editor range for the active `??prefix` prompt completion input.
fn prompt_completion_range_before_cursor(
    editor_buffer: &sourceview5::Buffer,
) -> Option<(i32, i32)> {
    current_prompt_completion_prefix(editor_buffer)?;
    let cursor = editor_buffer.iter_at_offset(editor_buffer.cursor_position());
    let mut start = cursor;
    while start.backward_char() {
        if !is_sql_completion_identifier_char(start.char()) {
            start.forward_char();
            break;
        }
    }
    start.backward_char();
    start.backward_char();
    Some((start.offset(), cursor.offset()))
}

/// Inserts one rendered prompt token at the editor cursor.
fn insert_prompt_token_at_cursor(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    prompt_name: &str,
) {
    let token_text = format!("??{}??", prompt_name.trim_matches('?'));
    let mut cursor = editor_buffer.iter_at_offset(editor_buffer.cursor_position());
    editor_buffer.insert(&mut cursor, &token_text);
    editor_view.grab_focus();
}

/// Builds the editor-local floating find/replace bar hidden above the SQL editor.
fn build_find_replace_bar(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
) -> SqlFindReplaceBar {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.add_css_class("sql-find-replace-popover");
    root.set_halign(gtk::Align::End);
    root.set_valign(gtk::Align::Start);
    root.set_margin_top(0);
    root.set_margin_end(8);
    root.set_visible(false);

    let find_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let find_entry = gtk::SearchEntry::new();
    find_entry.set_width_chars(28);
    find_entry.set_tooltip_text(Some("Find plain text in the SQL editor."));

    let match_count_label = gtk::Label::new(Some("0 of 0"));
    match_count_label.add_css_class("dim-label");
    match_count_label.set_margin_end(4);

    let previous_button = gtk::Button::from_icon_name("go-up-symbolic");
    previous_button.set_tooltip_text(Some("Find previous match."));
    let next_button = gtk::Button::from_icon_name("go-down-symbolic");
    next_button.set_tooltip_text(Some("Find next match."));
    let replace_toggle = gtk::ToggleButton::new();
    replace_toggle.set_icon_name("edit-find-replace-symbolic");
    replace_toggle.set_tooltip_text(Some("Show replace controls."));
    let options_toggle = gtk::ToggleButton::new();
    options_toggle.set_icon_name("emblem-system-symbolic");
    options_toggle.set_tooltip_text(Some("Show search options."));
    let close_button = gtk::Button::from_icon_name("window-close-symbolic");
    close_button.add_css_class("flat");
    close_button.set_tooltip_text(Some("Close find controls."));

    find_row.append(&find_entry);
    find_row.append(&match_count_label);
    find_row.append(&previous_button);
    find_row.append(&next_button);
    find_row.append(&replace_toggle);
    find_row.append(&options_toggle);
    find_row.append(&close_button);

    let replace_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let replace_entry = gtk::Entry::new();
    replace_entry.set_icon_from_icon_name(
        gtk::EntryIconPosition::Primary,
        Some("edit-find-replace-symbolic"),
    );
    replace_entry.set_placeholder_text(Some("Replace"));
    replace_entry.set_hexpand(true);
    replace_entry.set_tooltip_text(Some("Replacement text. Regex is not supported."));

    let replace_button = gtk::Button::with_label("Replace");
    let replace_all_button = gtk::Button::with_label("Replace All");

    replace_row.append(&replace_entry);
    replace_row.append(&replace_button);
    replace_row.append(&replace_all_button);
    replace_row.set_visible(false);

    let options_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let case_sensitive_check = gtk::CheckButton::with_label("Case sensitive");
    options_row.append(&case_sensitive_check);
    options_row.set_visible(false);

    let bar = SqlFindReplaceBar {
        root,
        find_entry,
        replace_entry,
        replace_button,
        replace_row,
        options_row,
        replace_toggle,
        options_toggle,
        case_sensitive_check,
        match_count_label,
    };

    {
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let bar_for_search = bar.clone();
        bar.find_entry.clone().connect_activate(move |entry| {
            run_editor_find_next(
                &editor_buffer,
                &editor_view,
                &bar_for_search,
                entry.text().as_ref(),
                false,
            );
            entry.grab_focus();
        });
    }

    {
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let bar_for_search = bar.clone();
        next_button.connect_clicked(move |_| {
            run_editor_find_next(
                &editor_buffer,
                &editor_view,
                &bar_for_search,
                bar_for_search.find_entry.text().as_ref(),
                true,
            );
        });
    }

    {
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let bar_for_search = bar.clone();
        previous_button.connect_clicked(move |_| {
            run_editor_find_previous(
                &editor_buffer,
                &editor_view,
                &bar_for_search,
                bar_for_search.find_entry.text().as_ref(),
                true,
            );
        });
    }

    {
        let bar_for_close = bar.clone();
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        close_button.connect_clicked(move |_| {
            close_find_replace_bar(&editor_buffer, &editor_view, &bar_for_close);
        });
    }

    {
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let bar_for_replace = bar.clone();
        bar.replace_button.clone().connect_clicked(move |_| {
            replace_editor_match(
                &editor_buffer,
                &editor_view,
                &bar_for_replace,
                bar_for_replace.find_entry.text().as_ref(),
                bar_for_replace.replace_entry.text().as_ref(),
            );
        });
    }

    {
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let bar_for_replace = bar.clone();
        replace_all_button.connect_clicked(move |_| {
            replace_all_editor_matches(
                &editor_buffer,
                &editor_view,
                &bar_for_replace,
                bar_for_replace.find_entry.text().as_ref(),
                bar_for_replace.replace_entry.text().as_ref(),
            );
        });
    }

    {
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let bar_for_replace = bar.clone();
        bar.replace_entry.clone().connect_activate(move |_| {
            if bar_for_replace.replace_button.is_sensitive() {
                replace_editor_match(
                    &editor_buffer,
                    &editor_view,
                    &bar_for_replace,
                    bar_for_replace.find_entry.text().as_ref(),
                    bar_for_replace.replace_entry.text().as_ref(),
                );
                bar_for_replace.replace_entry.grab_focus();
            }
        });
    }

    install_find_dialog_key_handling(editor_buffer, editor_view, &bar);
    update_replace_button_sensitivity(editor_buffer, &bar);

    {
        let editor_buffer = editor_buffer.clone();
        let bar_for_changed = bar.clone();
        bar.find_entry.clone().connect_search_changed(move |_| {
            refresh_find_matches(&editor_buffer, &bar_for_changed);
            update_replace_button_sensitivity(&editor_buffer, &bar_for_changed);
        });
    }

    {
        let editor_buffer = editor_buffer.clone();
        let bar_for_case = bar.clone();
        bar.case_sensitive_check.clone().connect_toggled(move |_| {
            refresh_find_matches(&editor_buffer, &bar_for_case);
            update_replace_button_sensitivity(&editor_buffer, &bar_for_case);
        });
    }

    {
        let bar_for_replace_toggle = bar.clone();
        bar.replace_toggle.clone().connect_toggled(move |toggle| {
            bar_for_replace_toggle
                .replace_row
                .set_visible(toggle.is_active());
        });
    }

    {
        let bar_for_options_toggle = bar.clone();
        bar.options_toggle.clone().connect_toggled(move |toggle| {
            bar_for_options_toggle
                .options_row
                .set_visible(toggle.is_active());
        });
    }

    {
        let editor_buffer = editor_buffer.clone();
        let bar_for_buffer_changes = bar.clone();
        editor_buffer.clone().connect_changed(move |_| {
            if bar_for_buffer_changes.root.is_visible() {
                refresh_find_matches(&editor_buffer, &bar_for_buffer_changes);
                update_replace_button_sensitivity(&editor_buffer, &bar_for_buffer_changes);
            }
        });
    }

    {
        let editor_buffer = editor_buffer.clone();
        let bar_for_selection = bar.clone();
        editor_buffer
            .clone()
            .connect_has_selection_notify(move |_| {
                update_replace_button_sensitivity(&editor_buffer, &bar_for_selection);
            });
    }

    {
        let editor_buffer = editor_buffer.clone();
        let bar_for_cursor = bar.clone();
        editor_buffer
            .clone()
            .connect_cursor_position_notify(move |_| {
                update_replace_button_sensitivity(&editor_buffer, &bar_for_cursor);
            });
    }

    bar.root.append(&find_row);
    bar.root.append(&bar.replace_row);
    bar.root.append(&bar.options_row);
    bar
}

/// Installs Ctrl+F and Ctrl+H shortcuts scoped to the query dialog window.
fn install_find_replace_shortcuts(
    dialog: &gtk::Window,
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    bar: &SqlFindReplaceBar,
) {
    let key_controller = gtk::EventControllerKey::new();
    /*
     * Ctrl+F also exists as an application-level accelerator. Capturing on the
     * dialog before child widgets handle keys keeps the modal query editor in
     * control of its own find UI.
     */
    key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let bar_for_shortcuts = bar.clone();
    let editor_buffer_for_shortcuts = editor_buffer.clone();
    let editor_view_for_shortcuts = editor_view.clone();
    let dialog_for_shortcuts = dialog.clone();
    key_controller.connect_key_pressed(move |_, key, _, state| {
        if !state.contains(crate::platform::primary_modifier()) {
            if key == gdk::Key::Escape
                && bar_for_shortcuts.root.is_visible()
                && editor_has_focus(&dialog_for_shortcuts, &editor_view_for_shortcuts)
            {
                close_find_replace_bar(
                    &editor_buffer_for_shortcuts,
                    &editor_view_for_shortcuts,
                    &bar_for_shortcuts,
                );
                return glib::Propagation::Stop;
            }

            return glib::Propagation::Proceed;
        }

        match key {
            // With Shift it formats the SQL.
            gdk::Key::f | gdk::Key::F if !state.contains(gdk::ModifierType::SHIFT_MASK) => {
                show_find_replace_bar(&bar_for_shortcuts, false);
                refresh_find_matches(&editor_buffer_for_shortcuts, &bar_for_shortcuts);
                glib::Propagation::Stop
            }
            gdk::Key::h | gdk::Key::H => {
                show_find_replace_bar(&bar_for_shortcuts, true);
                refresh_find_matches(&editor_buffer_for_shortcuts, &bar_for_shortcuts);
                glib::Propagation::Stop
            }
            gdk::Key::z | gdk::Key::Z => {
                if editor_has_focus(&dialog_for_shortcuts, &editor_view_for_shortcuts) {
                    if editor_buffer_for_shortcuts.can_undo() {
                        editor_buffer_for_shortcuts.undo();
                    }
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            }
            gdk::Key::y | gdk::Key::Y => {
                if editor_has_focus(&dialog_for_shortcuts, &editor_view_for_shortcuts) {
                    if editor_buffer_for_shortcuts.can_redo() {
                        editor_buffer_for_shortcuts.redo();
                    }
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            }
            gdk::Key::x | gdk::Key::X => {
                if editor_has_focus(&dialog_for_shortcuts, &editor_view_for_shortcuts) {
                    editor_view_for_shortcuts.emit_cut_clipboard();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            }
            gdk::Key::c | gdk::Key::C => {
                if editor_has_focus(&dialog_for_shortcuts, &editor_view_for_shortcuts) {
                    editor_view_for_shortcuts.emit_copy_clipboard();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            }
            gdk::Key::v | gdk::Key::V => {
                if editor_has_focus(&dialog_for_shortcuts, &editor_view_for_shortcuts) {
                    editor_view_for_shortcuts.emit_paste_clipboard();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            }
            _ => glib::Propagation::Proceed,
        }
    });
    dialog.add_controller(key_controller);
}

/// Installs key handling that belongs specifically to the find/replace overlay.
fn install_find_dialog_key_handling(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    bar: &SqlFindReplaceBar,
) {
    let key_controller = gtk::EventControllerKey::new();
    key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let editor_buffer = editor_buffer.clone();
    let editor_view = editor_view.clone();
    let bar_for_escape = bar.clone();
    key_controller.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            close_find_replace_bar(&editor_buffer, &editor_view, &bar_for_escape);
            return glib::Propagation::Stop;
        }

        glib::Propagation::Proceed
    });
    bar.root.add_controller(key_controller);
}

/// Returns whether keyboard focus is currently inside the SQL editor.
fn editor_has_focus(dialog: &gtk::Window, editor_view: &sourceview5::View) -> bool {
    let Some(focus_widget) = gtk::prelude::GtkWindowExt::focus(dialog) else {
        return false;
    };

    let editor_widget = editor_view.clone().upcast::<gtk::Widget>();
    focus_widget == editor_widget || focus_widget.is_ancestor(editor_view)
}

/// Closes the find/replace overlay while preserving any selected editor match.
fn close_find_replace_bar(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    bar: &SqlFindReplaceBar,
) {
    clear_find_highlights(editor_buffer);
    bar.root.set_visible(false);
    /*
     * Returning focus to the editor keeps the active text selection visibly
     * highlighted after the floating find UI closes.
     */
    editor_view.grab_focus();
}

/// Shows the find/replace bar and moves focus into the find text entry.
fn show_find_replace_bar(bar: &SqlFindReplaceBar, replace_mode: bool) {
    bar.root.set_visible(true);
    bar.replace_toggle.set_active(replace_mode);
    bar.replace_row.set_visible(replace_mode);
    /*
     * Selecting the previous search term matches normal editor behavior and
     * lets the user immediately type over it after pressing Ctrl+F/Ctrl+H.
     */
    bar.find_entry.grab_focus();
    bar.find_entry.select_region(0, -1);
}

/// Finds the next plain-text match from the cursor, wrapping at EOF.
fn run_editor_find_next(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    bar: &SqlFindReplaceBar,
    search_text: &str,
    focus_editor: bool,
) -> bool {
    if search_text.is_empty() {
        refresh_find_matches(editor_buffer, bar);
        return false;
    }

    let flags = find_search_flags(bar.case_sensitive_check.is_active());
    let start = editor_buffer
        .selection_bounds()
        .map(|(_, end)| end)
        .unwrap_or_else(|| editor_buffer.iter_at_offset(editor_buffer.cursor_position()));

    let match_bounds = start.forward_search(search_text, flags, None).or_else(|| {
        editor_buffer
            .start_iter()
            .forward_search(search_text, flags, None)
    });

    select_editor_match(editor_buffer, editor_view, bar, match_bounds, focus_editor)
}

/// Finds the previous plain-text match from the cursor, wrapping at BOF.
fn run_editor_find_previous(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    bar: &SqlFindReplaceBar,
    search_text: &str,
    focus_editor: bool,
) -> bool {
    if search_text.is_empty() {
        refresh_find_matches(editor_buffer, bar);
        return false;
    }

    let flags = find_search_flags(bar.case_sensitive_check.is_active());
    let start = editor_buffer
        .selection_bounds()
        .map(|(start, _)| start)
        .unwrap_or_else(|| editor_buffer.iter_at_offset(editor_buffer.cursor_position()));

    let match_bounds = start.backward_search(search_text, flags, None).or_else(|| {
        editor_buffer
            .end_iter()
            .backward_search(search_text, flags, None)
    });

    select_editor_match(editor_buffer, editor_view, bar, match_bounds, focus_editor)
}

/// Selects one editor search match and scrolls it into view.
fn select_editor_match(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    bar: &SqlFindReplaceBar,
    match_bounds: Option<(gtk::TextIter, gtk::TextIter)>,
    focus_editor: bool,
) -> bool {
    let Some((mut match_start, match_end)) = match_bounds else {
        refresh_find_matches(editor_buffer, bar);
        return false;
    };

    editor_buffer.select_range(&match_end, &match_start);
    if focus_editor {
        editor_view.grab_focus();
    }
    editor_view.scroll_to_iter(&mut match_start, 0.1, false, 0.0, 0.0);
    refresh_find_matches(editor_buffer, bar);
    update_replace_button_sensitivity(editor_buffer, bar);
    true
}

/// Replaces the current match, or finds the next match if none is selected.
fn replace_editor_match(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    bar: &SqlFindReplaceBar,
    search_text: &str,
    replacement_text: &str,
) -> bool {
    if search_text.is_empty() {
        refresh_find_matches(editor_buffer, bar);
        return false;
    }

    if let Some((mut selection_start, mut selection_end)) = editor_buffer.selection_bounds() {
        let selected_text = editor_buffer
            .text(&selection_start, &selection_end, false)
            .to_string();
        if text_matches_search(
            &selected_text,
            search_text,
            bar.case_sensitive_check.is_active(),
        ) {
            editor_buffer.begin_user_action();
            editor_buffer.delete(&mut selection_start, &mut selection_end);
            editor_buffer.insert(&mut selection_start, replacement_text);
            editor_buffer.end_user_action();
            return run_editor_find_next(editor_buffer, editor_view, bar, search_text, true);
        }
    }

    run_editor_find_next(editor_buffer, editor_view, bar, search_text, true)
}

/// Replaces every plain-text editor match in one undoable operation.
fn replace_all_editor_matches(
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    bar: &SqlFindReplaceBar,
    search_text: &str,
    replacement_text: &str,
) -> usize {
    if search_text.is_empty() {
        refresh_find_matches(editor_buffer, bar);
        return 0;
    }

    let mut replaced_count = 0;
    let mut scan_iter = editor_buffer.start_iter();
    let flags = find_search_flags(bar.case_sensitive_check.is_active());
    editor_buffer.begin_user_action();
    while let Some((mut match_start, mut match_end)) =
        scan_iter.forward_search(search_text, flags, None)
    {
        editor_buffer.delete(&mut match_start, &mut match_end);
        editor_buffer.insert(&mut match_start, replacement_text);
        scan_iter = match_start;
        replaced_count += 1;
    }
    editor_buffer.end_user_action();

    if replaced_count > 0 {
        let mut start_iter = editor_buffer.start_iter();
        editor_buffer.place_cursor(&start_iter);
        editor_view.scroll_to_iter(&mut start_iter, 0.0, false, 0.0, 0.0);
    }
    refresh_find_matches(editor_buffer, bar);

    replaced_count
}

/// Returns search flags for the current find options.
fn find_search_flags(case_sensitive: bool) -> gtk::TextSearchFlags {
    if case_sensitive {
        gtk::TextSearchFlags::TEXT_ONLY
    } else {
        gtk::TextSearchFlags::TEXT_ONLY | gtk::TextSearchFlags::CASE_INSENSITIVE
    }
}

/// Checks one selected string against the active search text.
fn text_matches_search(selected_text: &str, search_text: &str, case_sensitive: bool) -> bool {
    if case_sensitive {
        selected_text == search_text
    } else {
        selected_text.to_lowercase() == search_text.to_lowercase()
    }
}

/// Rebuilds match highlights and updates the visible match counter.
fn refresh_find_matches(editor_buffer: &sourceview5::Buffer, bar: &SqlFindReplaceBar) {
    clear_find_highlights(editor_buffer);
    let search_text = bar.find_entry.text();
    if search_text.is_empty() {
        bar.match_count_label.set_text("0 of 0");
        return;
    }

    let flags = find_search_flags(bar.case_sensitive_check.is_active());
    let mut scan_iter = editor_buffer.start_iter();
    let mut total_matches = 0;
    let mut current_match = 0;
    let selection_bounds = editor_buffer
        .selection_bounds()
        .map(|(start, end)| (start.offset(), end.offset()));

    while let Some((match_start, match_end)) = scan_iter.forward_search(&search_text, flags, None) {
        total_matches += 1;
        if let Some((selection_start, selection_end)) = selection_bounds {
            if selection_start == match_start.offset() && selection_end == match_end.offset() {
                current_match = total_matches;
            }
        }
        editor_buffer.apply_tag_by_name(SQL_FIND_HIGHLIGHT_TAG_NAME, &match_start, &match_end);
        scan_iter = match_end;
    }

    if total_matches == 0 {
        bar.match_count_label.set_text("0 of 0");
    } else {
        let current_match = if current_match == 0 { 1 } else { current_match };
        bar.match_count_label
            .set_text(&format!("{current_match} of {total_matches}"));
    }
}

/// Enables Replace only when the current selection exactly matches the search text.
fn update_replace_button_sensitivity(editor_buffer: &sourceview5::Buffer, bar: &SqlFindReplaceBar) {
    let search_text = bar.find_entry.text();
    if search_text.is_empty() {
        bar.replace_button.set_sensitive(false);
        return;
    }

    let Some((selection_start, selection_end)) = editor_buffer.selection_bounds() else {
        bar.replace_button.set_sensitive(false);
        return;
    };

    let selected_text = editor_buffer
        .text(&selection_start, &selection_end, false)
        .to_string();
    bar.replace_button.set_sensitive(text_matches_search(
        &selected_text,
        search_text.as_ref(),
        bar.case_sensitive_check.is_active(),
    ));
}

/// Clears all non-selection find highlighting from the SQL editor buffer.
fn clear_find_highlights(editor_buffer: &sourceview5::Buffer) {
    editor_buffer.remove_tag_by_name(
        SQL_FIND_HIGHLIGHT_TAG_NAME,
        &editor_buffer.start_iter(),
        &editor_buffer.end_iter(),
    );
}

/// Installs CSS used to visually warn when safe mode is disabled.
fn install_sql_editor_css() {
    let Some(display) = gdk::Display::default() else {
        return;
    };

    let provider = gtk::CssProvider::new();
    provider.load_from_data(
        "
        button.sql-validation-warning {
            background-color: #e5a50a;
            color: rgba(0, 0, 0, 0.8);
        }

        /* The blank edges look like the text area. */
        textview.sql-editor border.right,
        textview.sql-editor border.bottom {
            background: none;
        }

        textview.unsafe-sql-editor,
        textview.unsafe-sql-editor text,
        sourceview.unsafe-sql-editor,
        sourceview.unsafe-sql-editor text {
            /* A subtle theme-derived tint preserves syntax highlighting in
             * both light and dark editor schemes, including live changes. */
            background-image: none;
            background-color: mix(@theme_base_color, @error_color, 0.08);
        }

        .sql-find-replace-popover {
            background-color: @theme_base_color;
            border: 1px solid alpha(currentColor, 0.12);
            border-top: 0;
            border-radius: 0 0 8px 8px;
            box-shadow: 0 6px 18px alpha(black, 0.24);
            padding: 8px;
        }

        .sql-keyword-completion-popover contents {
            background-color: @theme_base_color;
            border: 1px solid alpha(currentColor, 0.14);
            border-radius: 6px;
            box-shadow: 0 6px 18px alpha(black, 0.22);
            padding: 2px;
            min-width: 160px;
        }

        .sql-keyword-completion-list {
            background: none;
        }

        .sql-keyword-completion-list row {
            border-radius: 4px;
            min-height: 0;
            padding: 0;
        }

        .report-description-editor {
            background-color: @theme_base_color;
            border: 1px solid @borders;
            border-radius: 6px;
        }

        .report-description-editor textview,
        .report-description-editor textview text {
            background-color: @theme_base_color;
        }

        .report-required-message {
            color: #b00020;
            font-size: 0.9em;
        }
        ",
    );
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// Updates the SQL editor warning background based on safe-mode state.
fn update_editor_safe_mode_style(editor_view: &sourceview5::View, safe_mode_enabled: bool) {
    if safe_mode_enabled {
        editor_view.remove_css_class(UNSAFE_SQL_EDITOR_CLASS);
    } else {
        editor_view.add_css_class(UNSAFE_SQL_EDITOR_CLASS);
    }
}

/// Builds the status row shown below the SQL editor.
fn build_validation_row() -> gtk::Label {
    let label = gtk::Label::new(Some("Enter SQL to validate."));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_wrap(true);
    label
}

/// Installs continuous background validation on the SQL editor and dropdowns.
fn install_auto_validation(
    connection_profiles: &[ConnectionProfile],
    variant_selector: &gtk::ComboBoxText,
    connection_selector: &gtk::ComboBoxText,
    safe_mode_check: &gtk::CheckButton,
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    status_label: &gtk::Label,
    validation_state: Rc<RefCell<AutoValidationState>>,
    prompt_names: &[String],
) {
    let _ = run_validation(
        &current_sql_draft(
            variant_selector,
            connection_selector,
            safe_mode_check,
            editor_buffer,
            prompt_names,
        ),
        editor_buffer,
        editor_view,
        status_label,
        &validation_state,
    );

    {
        let variant_selector = variant_selector.clone();
        let connection_selector = connection_selector.clone();
        let safe_mode_check = safe_mode_check.clone();
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let status_label = status_label.clone();
        let validation_state = validation_state.clone();
        let prompt_names = prompt_names.to_vec();
        editor_buffer.clone().connect_changed(move |_| {
            schedule_auto_validation(
                &variant_selector,
                &connection_selector,
                &safe_mode_check,
                &editor_buffer,
                &editor_view,
                &status_label,
                validation_state.clone(),
                &prompt_names,
            );
        });
    }

    {
        let variant_selector = variant_selector.clone();
        let connection_selector = connection_selector.clone();
        let safe_mode_check = safe_mode_check.clone();
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let status_label = status_label.clone();
        let validation_state = validation_state.clone();
        let prompt_names = prompt_names.to_vec();
        variant_selector.clone().connect_changed(move |_| {
            schedule_auto_validation(
                &variant_selector,
                &connection_selector,
                &safe_mode_check,
                &editor_buffer,
                &editor_view,
                &status_label,
                validation_state.clone(),
                &prompt_names,
            );
        });
    }

    {
        let variant_selector = variant_selector.clone();
        let connection_selector = connection_selector.clone();
        let safe_mode_check = safe_mode_check.clone();
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let status_label = status_label.clone();
        let validation_state = validation_state.clone();
        let prompt_names = prompt_names.to_vec();
        safe_mode_check.clone().connect_toggled(move |check| {
            update_editor_safe_mode_style(&editor_view, check.is_active());
            schedule_auto_validation(
                &variant_selector,
                &connection_selector,
                &safe_mode_check,
                &editor_buffer,
                &editor_view,
                &status_label,
                validation_state.clone(),
                &prompt_names,
            );
        });
    }

    {
        let connection_profiles = connection_profiles.to_vec();
        let variant_selector = variant_selector.clone();
        let connection_selector = connection_selector.clone();
        let safe_mode_check = safe_mode_check.clone();
        let editor_buffer = editor_buffer.clone();
        let editor_view = editor_view.clone();
        let status_label = status_label.clone();
        let validation_state = validation_state.clone();
        let prompt_names = prompt_names.to_vec();
        connection_selector
            .clone()
            .connect_changed(move |selector| {
                apply_inferred_sql_variant(
                    &variant_selector,
                    &connection_profiles,
                    selector.active_id().as_deref(),
                );
                schedule_auto_validation(
                    &variant_selector,
                    &connection_selector,
                    &safe_mode_check,
                    &editor_buffer,
                    &editor_view,
                    &status_label,
                    validation_state.clone(),
                    &prompt_names,
                );
            });
    }
}

/// Schedules automatic validation using a trailing debounce and a max typing interval.
fn schedule_auto_validation(
    variant_selector: &gtk::ComboBoxText,
    connection_selector: &gtk::ComboBoxText,
    safe_mode_check: &gtk::CheckButton,
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    status_label: &gtk::Label,
    validation_state: Rc<RefCell<AutoValidationState>>,
    prompt_names: &[String],
) {
    {
        let mut validation_state_ref = validation_state.borrow_mut();
        if let Some(source_id) = validation_state_ref.pending_debounce.take() {
            source_id.remove();
        }

        if validation_state_ref.last_validation_at.elapsed()
            >= Duration::from_millis(VALIDATION_MAX_INTERVAL_MS)
        {
            drop(validation_state_ref);
            let _ = run_validation(
                &current_sql_draft(
                    variant_selector,
                    connection_selector,
                    safe_mode_check,
                    editor_buffer,
                    prompt_names,
                ),
                editor_buffer,
                editor_view,
                status_label,
                &validation_state,
            );
            return;
        }
    }

    let variant_selector = variant_selector.clone();
    let connection_selector = connection_selector.clone();
    let safe_mode_check = safe_mode_check.clone();
    let editor_buffer = editor_buffer.clone();
    let editor_view = editor_view.clone();
    let status_label = status_label.clone();
    let validation_state_for_timeout = validation_state.clone();
    let prompt_names = prompt_names.to_vec();
    let source_id = glib::timeout_add_local(
        Duration::from_millis(VALIDATION_DEBOUNCE_DELAY_MS),
        move || {
            let _ = run_validation(
                &current_sql_draft(
                    &variant_selector,
                    &connection_selector,
                    &safe_mode_check,
                    &editor_buffer,
                    &prompt_names,
                ),
                &editor_buffer,
                &editor_view,
                &status_label,
                &validation_state_for_timeout,
            );
            validation_state_for_timeout.borrow_mut().pending_debounce = None;
            glib::ControlFlow::Break
        },
    );
    validation_state.borrow_mut().pending_debounce = Some(source_id);
}

/// Builds the bottom action bar with fixed Cancel and positive submit buttons.
fn build_action_bar(
    dialog: &gtk::Window,
    query_editor_state: &QueryEditorState,
    title_entry: &gtk::Entry,
    description_buffer: &gtk::TextBuffer,
    author_entry: &gtk::Entry,
    variant_selector: &gtk::ComboBoxText,
    connection_selector: &gtk::ComboBoxText,
    safe_mode_check: &gtk::CheckButton,
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    validation_state: Rc<RefCell<AutoValidationState>>,
    validation_status_label: &gtk::Label,
    prompt_state: &Rc<RefCell<Vec<ReportPrompt>>>,
    submit_button_holder: &Rc<RefCell<Option<gtk::Button>>>,
    title_required_label: &gtk::Label,
    submit_label: &str,
    mode: ReportDialogMode,
    request_dialog_close: Rc<dyn Fn()>,
    close_allowed: Rc<Cell<bool>>,
) -> gtk::Box {
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    bar.set_hexpand(true);

    let create_button = gtk::Button::with_label(submit_label);
    create_button.add_css_class("suggested-action");
    if matches!(mode, ReportDialogMode::Edit { .. }) {
        create_button.add_css_class("report-apply-changes");
    }
    submit_button_holder.replace(Some(create_button.clone()));

    // Cancel is in the window's header, next to the title, not in this bar.
    let _ = &request_dialog_close;

    update_create_button_sensitivity(
        &create_button,
        &current_draft(
            query_editor_state,
            title_entry,
            description_buffer,
            author_entry,
            variant_selector,
            connection_selector,
            safe_mode_check,
            editor_buffer,
            prompt_state,
        ),
    );

    {
        let create_button = create_button.clone();
        let title_entry = title_entry.clone();
        let description_buffer = description_buffer.clone();
        let author_entry = author_entry.clone();
        let variant_selector = variant_selector.clone();
        let connection_selector = connection_selector.clone();
        let safe_mode_check = safe_mode_check.clone();
        let editor_buffer = editor_buffer.clone();
        let prompt_state = prompt_state.clone();
        let query_editor_state = query_editor_state.clone();
        editor_buffer.clone().connect_changed(move |_| {
            update_create_button_sensitivity(
                &create_button,
                &current_draft(
                    &query_editor_state,
                    &title_entry,
                    &description_buffer,
                    &author_entry,
                    &variant_selector,
                    &connection_selector,
                    &safe_mode_check,
                    &editor_buffer,
                    &prompt_state,
                ),
            );
        });
    }

    {
        let create_button = create_button.clone();
        let title_entry = title_entry.clone();
        let description_buffer = description_buffer.clone();
        let author_entry = author_entry.clone();
        let variant_selector = variant_selector.clone();
        let connection_selector = connection_selector.clone();
        let safe_mode_check = safe_mode_check.clone();
        let editor_buffer = editor_buffer.clone();
        let prompt_state = prompt_state.clone();
        let query_editor_state = query_editor_state.clone();
        connection_selector.clone().connect_changed(move |_| {
            update_create_button_sensitivity(
                &create_button,
                &current_draft(
                    &query_editor_state,
                    &title_entry,
                    &description_buffer,
                    &author_entry,
                    &variant_selector,
                    &connection_selector,
                    &safe_mode_check,
                    &editor_buffer,
                    &prompt_state,
                ),
            );
        });
    }

    {
        let create_button = create_button.clone();
        let title_entry = title_entry.clone();
        let description_buffer = description_buffer.clone();
        let author_entry = author_entry.clone();
        let variant_selector = variant_selector.clone();
        let connection_selector = connection_selector.clone();
        let safe_mode_check = safe_mode_check.clone();
        let editor_buffer = editor_buffer.clone();
        let prompt_state = prompt_state.clone();
        let query_editor_state = query_editor_state.clone();
        variant_selector.clone().connect_changed(move |_| {
            update_create_button_sensitivity(
                &create_button,
                &current_draft(
                    &query_editor_state,
                    &title_entry,
                    &description_buffer,
                    &author_entry,
                    &variant_selector,
                    &connection_selector,
                    &safe_mode_check,
                    &editor_buffer,
                    &prompt_state,
                ),
            );
        });
    }

    {
        let create_button = create_button.clone();
        let title_entry = title_entry.clone();
        let description_buffer = description_buffer.clone();
        let author_entry = author_entry.clone();
        let variant_selector = variant_selector.clone();
        let connection_selector = connection_selector.clone();
        let safe_mode_check = safe_mode_check.clone();
        let editor_buffer = editor_buffer.clone();
        let prompt_state = prompt_state.clone();
        let query_editor_state = query_editor_state.clone();
        let safe_mode_check_for_signal = safe_mode_check.clone();
        safe_mode_check_for_signal.connect_toggled(move |_| {
            update_create_button_sensitivity(
                &create_button,
                &current_draft(
                    &query_editor_state,
                    &title_entry,
                    &description_buffer,
                    &author_entry,
                    &variant_selector,
                    &connection_selector,
                    &safe_mode_check,
                    &editor_buffer,
                    &prompt_state,
                ),
            );
        });
    }

    {
        let create_button = create_button.clone();
        let title_entry = title_entry.clone();
        let description_buffer = description_buffer.clone();
        let author_entry = author_entry.clone();
        let variant_selector = variant_selector.clone();
        let connection_selector = connection_selector.clone();
        let safe_mode_check = safe_mode_check.clone();
        let editor_buffer = editor_buffer.clone();
        let prompt_state = prompt_state.clone();
        let query_editor_state = query_editor_state.clone();
        let title_required_label = title_required_label.clone();
        title_entry.clone().connect_changed(move |_| {
            update_title_required_label(&title_required_label, &title_entry);
            update_create_button_sensitivity(
                &create_button,
                &current_draft(
                    &query_editor_state,
                    &title_entry,
                    &description_buffer,
                    &author_entry,
                    &variant_selector,
                    &connection_selector,
                    &safe_mode_check,
                    &editor_buffer,
                    &prompt_state,
                ),
            );
        });
    }

    let dialog_for_ok = dialog.clone();
    let title_entry_for_ok = title_entry.clone();
    let description_buffer_for_ok = description_buffer.clone();
    let author_entry_for_ok = author_entry.clone();
    let variant_selector_for_ok = variant_selector.clone();
    let connection_selector_for_ok = connection_selector.clone();
    let safe_mode_check_for_ok = safe_mode_check.clone();
    let editor_buffer_for_ok = editor_buffer.clone();
    let editor_view_for_ok = editor_view.clone();
    let prompt_state_for_ok = prompt_state.clone();
    let query_editor_state_for_ok = query_editor_state.clone();
    let validation_state_for_ok = validation_state.clone();
    let validation_status_label_for_ok = validation_status_label.clone();
    let mode_for_ok = mode;
    let close_allowed_for_ok = close_allowed.clone();
    create_button.connect_clicked(move |_| {
        let draft = current_draft(
            &query_editor_state_for_ok,
            &title_entry_for_ok,
            &description_buffer_for_ok,
            &author_entry_for_ok,
            &variant_selector_for_ok,
            &connection_selector_for_ok,
            &safe_mode_check_for_ok,
            &editor_buffer_for_ok,
            &prompt_state_for_ok,
        );
        clear_validation_error(&editor_buffer_for_ok);
        let validation_result = validate_report_queries(&draft);

        if let Err(query_error) = validation_result {
            validation_status_label_for_ok.set_label(&query_error.error.message);
            if query_error.error.blocks_submit() {
                validation_state_for_ok.borrow_mut().latest_result =
                    Some(Err(query_error.error.clone()));
                return;
            }
            show_validation_choice_dialog(
                &dialog_for_ok,
                draft,
                query_error.error,
                &editor_buffer_for_ok,
                &editor_view_for_ok,
                &mode_for_ok,
                close_allowed_for_ok.clone(),
            );
            return;
        }

        validation_status_label_for_ok.set_label("All report queries are valid.");
        validation_state_for_ok.borrow_mut().latest_result = Some(Ok(()));
        accept_dialog_draft(&mode_for_ok, draft);
        close_allowed_for_ok.set(true);
        dialog_for_ok.close();
    });

    bar.set_hexpand(false);
    bar.set_valign(gtk::Align::Center);
    bar.append(safe_mode_check);
    bar.append(&create_button);
    bar
}

/// Accepts the current dialog draft according to the create or edit mode.
fn accept_dialog_draft(mode: &ReportDialogMode, draft: NewReportDraft) {
    match mode {
        ReportDialogMode::Create(on_create) => on_create(draft),
        ReportDialogMode::Edit {
            on_accept,
            original_queries,
        } => {
            // Compute the query diff using the original query objects and current queries
            let current_queries = &draft.queries;
            let query_diff =
                compute_report_editor_query_diff_by_uuid(original_queries, current_queries);

            on_accept(EditReportDraft {
                title: draft.title,
                description: draft.description,
                author: draft.author,
                sql_variant: draft.sql_variant,
                query_text: draft.query_text,
                query_parts: draft.query_parts,
                queries: draft.queries,
                prompts: draft.prompts,
                safe_mode: draft.safe_mode,
                connection_name: draft.connection_name,
                selected_schema: draft.selected_schema,
                query_diff: Some(query_diff),
            });
        }
    }
}

/// Enables the Create Report button only when the required draft inputs exist.
fn update_create_button_sensitivity(button: &gtk::Button, draft: &NewReportDraft) {
    // Check all query tabs so an error in an inactive query still warns before applying edits.
    if button.has_css_class("report-apply-changes") {
        let has_sql_errors = draft.queries.iter().any(|query| {
            validate_query_sql(&query.name, &query.sql_variant, &query.query_parts,
                &query.query_text, draft.safe_mode).is_err()
        });
        if has_sql_errors {
            button.remove_css_class("suggested-action");
            button.add_css_class("sql-validation-warning");
        } else {
            button.remove_css_class("sql-validation-warning");
            button.add_css_class("suggested-action");
        }
    }
    /*
     * The dialog should not let the user proceed until the required inputs
     * exist: a visible title, a saved connection choice, and some
     * non-whitespace SQL text.
     */
    let queries_have_required_fields = !draft.queries.is_empty()
        && draft
            .queries
            .iter()
            .all(|query| query.connection_name.is_some() && !query.query_text.trim().is_empty());
    let has_required_fields = !draft.title.trim().is_empty()
        && queries_have_required_fields
        && query_names_are_unique(&draft.queries);
    let prompts_are_valid = draft
        .prompts
        .iter()
        .all(|prompt| crate::prompt_validation::validate_prompt(prompt).is_valid());
    let safety_allows_submit = !draft.safe_mode
        || draft.queries.iter().all(|query| {
            let validation_sql = sql_for_validation(&query.query_parts, &query.query_text);
            validate_sql_safety(&query.sql_variant, &validation_sql)
                .map(|_| true)
                .unwrap_or(false)
        });
    button.set_sensitive(has_required_fields && prompts_are_valid && safety_allows_submit);
}

/// Opens the follow-up prompt used when the latest SQL validation failed.
fn show_validation_choice_dialog(
    parent: &gtk::Window,
    draft: NewReportDraft,
    validation_error: ValidationError,
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    mode: &ReportDialogMode,
    close_allowed: Rc<Cell<bool>>,
) {
    build_validation_choice_dialog(
        parent,
        draft,
        validation_error,
        editor_buffer,
        editor_view,
        mode,
        close_allowed,
    )
    .window.present();
}

/// Builds the reusable validation-choice dialog used when SQL validation fails.
fn build_validation_choice_dialog(
    parent: &gtk::Window,
    draft: NewReportDraft,
    validation_error: ValidationError,
    editor_buffer: &sourceview5::Buffer,
    editor_view: &sourceview5::View,
    mode: &ReportDialogMode,
    close_allowed: Rc<Cell<bool>>,
) -> ConfirmationDialog {
    let query_name = draft.queries.iter().find(|query| {
        validate_query_sql(&query.name, &query.sql_variant, &query.query_parts,
            &query.query_text, draft.safe_mode).is_err()
    }).or_else(|| draft.queries.first())
        .map(|query| query.name.as_str()).unwrap_or(ReportDefinition::DEFAULT_QUERY_NAME);
    let action = match mode {
        ReportDialogMode::Create(_) => "Create report anyway?",
        ReportDialogMode::Edit { .. } => "Apply changes anyway?",
    };
    let heading = format!("Query {query_name} has SQL validation errors. {action}");
    let editor_buffer = editor_buffer.clone();
    let editor_view = editor_view.clone();
    let error_for_cancel = validation_error.clone();
    let mode = clone_dialog_mode(mode);
    let editor_window = parent.clone();
    let dialog = build_confirmation(Some(parent), &heading, "", "Continue Anyway", false,
        move || {
            accept_dialog_draft(&mode, draft.clone());
            close_allowed.set(true);
            editor_window.close();
        },
        move || {
            reveal_validation_error(&editor_buffer, &editor_view, error_for_cancel.span);
            editor_view.grab_focus();
        });
    // Ellipsize wrapped diagnostics after five visible lines so a long parser error cannot
    // expand the confirmation indefinitely. Keep the complete message available as a tooltip.
    let errors = gtk::Label::new(Some(&validation_error.message));
    errors.add_css_class("monospace");
    errors.set_xalign(0.0);
    errors.set_wrap(true);
    errors.set_wrap_mode(pango::WrapMode::WordChar);
    errors.set_max_width_chars(40);
    errors.set_lines(5);
    errors.set_ellipsize(pango::EllipsizeMode::End);
    errors.set_selectable(true);
    errors.set_tooltip_text(Some(&validation_error.message));
    dialog.alert.set_extra_child(Some(&errors));
    // Keep diagnostics selectable without selecting them as the initial focus target.
    if let Some(default) = dialog.window.default_widget() {
        gtk::prelude::GtkWindowExt::set_focus(&dialog.window, Some(&default));
    }
    dialog
}

/// Clones the shared dialog mode so callbacks can outlive the stack frame.
fn clone_dialog_mode(mode: &ReportDialogMode) -> ReportDialogMode {
    match mode {
        ReportDialogMode::Create(on_create) => ReportDialogMode::Create(on_create.clone()),
        ReportDialogMode::Edit {
            on_accept,
            original_queries,
        } => ReportDialogMode::Edit {
            on_accept: on_accept.clone(),
            original_queries: original_queries.clone(),
        },
    }
}

/// Extracts the full current draft contents from the dialog controls.
fn current_draft(
    query_editor_state: &QueryEditorState,
    title_entry: &gtk::Entry,
    description_buffer: &gtk::TextBuffer,
    author_entry: &gtk::Entry,
    variant_selector: &gtk::ComboBoxText,
    connection_selector: &gtk::ComboBoxText,
    safe_mode_check: &gtk::CheckButton,
    editor_buffer: &sourceview5::Buffer,
    prompt_state: &Rc<RefCell<Vec<ReportPrompt>>>,
) -> NewReportDraft {
    save_active_query_from_controls(
        query_editor_state,
        variant_selector,
        connection_selector,
        editor_buffer,
        prompt_state,
    );
    let description = description_buffer
        .text(
            &description_buffer.start_iter(),
            &description_buffer.end_iter(),
            false,
        )
        .trim()
        .to_string();
    let author = author_entry.text().trim().to_string();
    let prompts = prompt_state.borrow().clone();
    let mut queries = query_editor_state.queries.borrow().clone();
    if queries.is_empty() {
        queries.push(default_draft_query(
            String::from("Generic SQL"),
            String::new(),
            QueryPart::from_query_text(String::new()),
            None,
        ));
    }
    let first_query = queries.first().cloned().unwrap_or_else(|| {
        default_draft_query(
            String::from("Generic SQL"),
            String::new(),
            QueryPart::from_query_text(String::new()),
            None,
        )
    });
    NewReportDraft {
        title: title_entry.text().trim().to_string(),
        description: if description.is_empty() {
            None
        } else {
            Some(description)
        },
        author: if author.is_empty() {
            None
        } else {
            Some(author)
        },
        sql_variant: first_query.sql_variant.clone(),
        query_parts: first_query.query_parts.clone(),
        queries,
        prompts,
        query_text: first_query.query_text.clone(),
        safe_mode: safe_mode_check.is_active(),
        connection_name: first_query.connection_name.clone(),
        selected_schema: None,
    }
}

/// Converts editor-visible SQL into structured query parts using known prompt names.
pub(crate) fn query_parts_from_rendered_text(query_text: &str, prompt_names: &[String]) -> Vec<QueryPart> {
    let mut parts = Vec::new();
    let mut text_start = 0;
    let mut search_start = 0;

    while search_start < query_text.len() {
        let Some(relative_start) = query_text[search_start..].find("??") else {
            break;
        };
        let start = search_start + relative_start;
        let name_start = start + 2;
        let Some(relative_end) = query_text[name_start..].find("??") else {
            break;
        };
        let end = name_start + relative_end;
        let prompt_name = &query_text[name_start..end];
        let token_end = end + 2;

        if prompt_name == "schema" || prompt_names.iter().any(|name| name == prompt_name) {
            if start > text_start {
                parts.push(QueryPart::Text {
                    value: query_text[text_start..start].to_string(),
                });
            }
            if prompt_name == "schema" {
                parts.push(QueryPart::SelectedSchema);
            } else {
                parts.push(QueryPart::Prompt {
                    variable_name: prompt_name.to_string(),
                });
            }
            text_start = token_end;
        }
        search_start = token_end;
    }

    if text_start < query_text.len() {
        parts.push(QueryPart::Text {
            value: query_text[text_start..].to_string(),
        });
    }

    if parts.is_empty() {
        QueryPart::from_query_text(query_text.to_string())
    } else {
        parts
    }
}

/// Extracts only the SQL-related draft fields needed by automatic validation.
fn current_sql_draft(
    variant_selector: &gtk::ComboBoxText,
    connection_selector: &gtk::ComboBoxText,
    safe_mode_check: &gtk::CheckButton,
    editor_buffer: &sourceview5::Buffer,
    prompt_names: &[String],
) -> NewReportDraft {
    let query_text = editor_buffer
        .text(
            &editor_buffer.start_iter(),
            &editor_buffer.end_iter(),
            false,
        )
        .to_string();
    let sql_variant = variant_selector
        .active_text()
        .map(|value| value.to_string())
        .unwrap_or_else(|| String::from("Generic SQL"));
    let query_parts = query_parts_from_rendered_text(&query_text, prompt_names);
    let connection_name = connection_selector.active_id().and_then(|value| {
        if value.is_empty() {
            None
        } else {
            Some(value.to_string())
        }
    });
    NewReportDraft {
        title: String::new(),
        description: None,
        author: None,
        sql_variant: sql_variant.clone(),
        query_parts: query_parts.clone(),
        queries: vec![default_draft_query(
            sql_variant,
            query_text.clone(),
            query_parts,
            connection_name.clone(),
        )],
        prompts: Vec::new(),
        query_text,
        safe_mode: safe_mode_check.is_active(),
        connection_name,
        selected_schema: None,
    }
}

/// Runs SQL validation immediately and updates the visible diagnostics.
fn run_validation(
    draft: &NewReportDraft,
    editor_buffer: &sourceview5::Buffer,
    _editor_view: &sourceview5::View,
    status_label: &gtk::Label,
    validation_state: &Rc<RefCell<AutoValidationState>>,
) -> Result<(), ValidationError> {
    let validation_result = validate_query_sql(
        ReportDefinition::DEFAULT_QUERY_NAME,
        &draft.sql_variant,
        &draft.query_parts,
        &draft.query_text,
        draft.safe_mode,
    );
    clear_validation_error(editor_buffer);

    match validation_result {
        Ok(message) => {
            status_label.set_label(&message);
            let mut validation_state_ref = validation_state.borrow_mut();
            validation_state_ref.latest_result = Some(Ok(()));
            validation_state_ref.last_validation_at = Instant::now();
            Ok(())
        }
        Err(error) => {
            status_label.set_label(&error.message);
            highlight_validation_error(editor_buffer, error.span);
            let mut validation_state_ref = validation_state.borrow_mut();
            validation_state_ref.latest_result = Some(Err(error.clone()));
            validation_state_ref.last_validation_at = Instant::now();
            Err(error)
        }
    }
}

/// Describes a validation failure for one query in a multi-query draft.
#[derive(Clone, Debug)]
struct QueryValidationError {
    /// Query-specific validation error with a user-facing message.
    error: ValidationError,
}

/// Validates every query in a report draft and identifies the first failure.
fn validate_report_queries(draft: &NewReportDraft) -> Result<(), QueryValidationError> {
    if let Some(duplicate_name) = first_duplicate_query_name(&draft.queries) {
        return Err(QueryValidationError {
            error: ValidationError {
                message: format!(
                    "Query name '{duplicate_name}' is used more than once. Rename one of the duplicate queries before applying changes."
                ),
                span: Span::empty(),
                kind: ValidationErrorKind::Naming,
            },
        });
    }

    for query in draft.queries.iter() {
        if let Err(error) = validate_query_sql(
            &query.name,
            &query.sql_variant,
            &query.query_parts,
            &query.query_text,
            draft.safe_mode,
        ) {
            return Err(QueryValidationError { error });
        }
    }

    Ok(())
}

/// Validates one query and prefixes failures with its user-facing name.
fn validate_query_sql(
    query_name: &str,
    sql_variant: &str,
    query_parts: &[QueryPart],
    query_text: &str,
    safe_mode: bool,
) -> Result<String, ValidationError> {
    let validation_sql = sql_for_validation(query_parts, query_text);
    let validation_result = if safe_mode {
        validate_sql_safety(sql_variant, &validation_sql)
            .and_then(|_| validate_sql(sql_variant, &validation_sql))
    } else {
        validate_sql(sql_variant, &validation_sql)
    };

    validation_result.map_err(|mut error| {
        error.message = format!("Query '{}': {}", query_name, error.message);
        error
    })
}

/// Renders SQL for parser validation by replacing prompt parts with safe literals.
fn sql_for_validation(query_parts: &[QueryPart], fallback_query_text: &str) -> String {
    if query_parts.is_empty() {
        return fallback_query_text.to_string();
    }

    query_parts
        .iter()
        .map(|part| match part {
            QueryPart::Text { value } => value.clone(),
            QueryPart::Prompt { .. } => String::from("'x'"),
            QueryPart::SelectedSchema => String::from("schema_name"),
        })
        .collect()
}

/// Describes a validation failure that can be shown and highlighted in the editor.
#[derive(Clone, Debug)]
struct ValidationError {
    /// Human-readable message presented below the editor.
    message: String,
    /// Best-effort source span to underline in the SQL text.
    span: Span,
    /// Distinguishes blocking safety failures from syntax warnings.
    kind: ValidationErrorKind,
}

impl ValidationError {
    /// Returns whether this error must block the dialog without an override prompt.
    fn blocks_submit(&self) -> bool {
        self.kind != ValidationErrorKind::Syntax
    }
}

/// Describes which validator produced a visible validation error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ValidationErrorKind {
    /// SQL syntax could not be parsed.
    Syntax,
    /// Safe mode rejected non-SELECT or mutating SQL.
    Safety,
    /// Report metadata or query names are invalid and must be repaired.
    Naming,
}

/// Validates SQL text against the currently selected dialect.
fn validate_sql(sql_variant: &str, sql_text: &str) -> Result<String, ValidationError> {
    let dialect = dialect_from_name(sql_variant);
    let sql_text = &*sql_dialects::named(sql_variant).checker.readable(sql_text);

    let mut tokenizer = Tokenizer::new(dialect.as_ref(), sql_text);
    let tokens = tokenizer
        .tokenize_with_location()
        .map_err(|error| ValidationError {
            message: format!(
                "Validation failed at line {}, column {}: {}",
                error.location.line, error.location.column, error.message
            ),
            span: error.location.span_to(error.location),
            kind: ValidationErrorKind::Syntax,
        })?;

    let mut parser = Parser::new(dialect.as_ref()).with_tokens_with_locations(tokens.clone());
    parser.parse_statements().map_err(|error| ValidationError {
        message: build_parser_error_message(&error.to_string(), parser.index(), &tokens),
        span: best_parser_error_span(parser.index(), &tokens, sql_text),
        kind: ValidationErrorKind::Syntax,
    })?;

    Ok(format!("{} SQL is valid.", sql_variant.trim_end_matches(" SQL")))
}

/// Validates that safe mode can allow the supplied SQL text.
fn validate_sql_safety(sql_variant: &str, sql_text: &str) -> Result<(), ValidationError> {
    let dialect = dialect_from_name(sql_variant);
    validate_sql_safety_with_dialect(dialect.as_ref(), &sql_dialects::named(sql_variant).checker.readable(sql_text))
}

/// Validates that the parsed SQL consists only of safe SELECT statements.
fn validate_sql_safety_with_dialect(
    dialect: &dyn Dialect,
    sql_text: &str,
) -> Result<(), ValidationError> {
    let unsafe_statements = unsafe_sql_statements(dialect, sql_text);
    if unsafe_statements.is_empty() {
        return Ok(());
    }

    let location = Location::new(1, 1);
    Err(ValidationError {
        message: format!(
            "Safety validation failed. This query uses unsafe statements ({}). Unsafe statements are not allowed while in safe mode.",
            unsafe_statements.join(", ")
        ),
        span: location.span_to(location),
        kind: ValidationErrorKind::Safety,
    })
}

/// Returns the unsafe or non-SELECT statements found in a parseable SQL string.
fn unsafe_sql_statements(dialect: &dyn Dialect, sql_text: &str) -> Vec<String> {
    /*
     * Syntax errors are intentionally ignored here. The normal SQL syntax
     * validator will produce the precise parser error, while safety validation
     * only blocks statements that can be parsed and classified.
     */
    find_unsafe_statements(dialect, sql_text).unwrap_or_default()
}

/// Returns the unsafe or non-SELECT statements found in SQL, or nothing when it cannot be parsed.
fn find_unsafe_statements(dialect: &dyn Dialect, sql_text: &str) -> Option<Vec<String>> {
    let statements = Parser::parse_sql(dialect, sql_text).ok()?;
    let mut unsafe_statements = Vec::new();
    for statement in statements {
        collect_unsafe_statement(&statement, &mut unsafe_statements);
    }
    collect_conservative_review_reasons(sql_text, &mut unsafe_statements);
    unsafe_statements.sort();
    unsafe_statements.dedup();
    Some(unsafe_statements)
}

/// Supplements structural analysis at every nesting depth without treating SQL
/// inside literals as executable. SQLite tokenization deliberately exposes text
/// hidden by nested comments in other dialects: ambiguous interpretation must
/// require review rather than silently weakening a connection's protection.
fn collect_conservative_review_reasons(sql: &str, reasons: &mut Vec<String>) {
    if !reasons.is_empty() { return; }
    use sqlparser::tokenizer::Token;
    let Ok(tokens) = Tokenizer::new(&SQLiteDialect {}, sql).tokenize() else {
        reasons.push(String::from("SQL has ambiguous lexical syntax"));
        return;
    };
    let tokens: Vec<_> = tokens.iter().filter(|token| !matches!(token, Token::Whitespace(_))).collect();
    for (index, token) in tokens.iter().enumerate() {
        let Token::Word(word) = token else { continue; };
        let name = word.value.to_ascii_uppercase();
        // Quoted identifiers are not statement keywords. Function identifiers,
        // however, can be quoted and still invoke effectful extension routines.
        if word.quote_style.is_none() && ["INSERT", "UPDATE", "DELETE", "MERGE", "INTO",
            "CREATE", "DROP", "ALTER", "REPLACE", "ATTACH", "DETACH", "PRAGMA",
            "VACUUM", "REINDEX", "ANALYZE", "USE", "SET"].contains(&name.as_str()) {
            reasons.push(name.clone());
        }
        if matches!(tokens.get(index + 1), Some(Token::LParen))
            && ["EVAL", "LOAD_EXTENSION", "WRITEFILE"].contains(&name.as_str()) {
            reasons.push(format!("Potentially effectful function: {}", word.value));
        }
    }
}

#[cfg(test)]
mod safety_audit_regressions {
    /// The queries that go with each dialect: those that only read are allowed, the others are not.
    #[test]
    fn sql_samples_of_every_dialect_are_told_apart() {
        let samples: serde_json::Value = serde_json::from_str(include_str!("../sql_dialects/samples.json")).unwrap();
        for dialect in crate::sql_dialects::all() {
            let of = |kind: &str| samples[&dialect.name][kind].as_array().cloned().unwrap_or_default();
            let reasons = |sql: &serde_json::Value| super::sql_execution_review_reasons(&dialect.name, sql.as_str().unwrap());
            for sql in of("valid") {
                assert_eq!(reasons(&sql), Vec::<String>::new(), "{}: {sql}", dialect.name);
            }
            for sql in of("changes").iter().chain(&of("not_understood")) {
                assert!(!reasons(sql).is_empty(), "{}: {sql}", dialect.name);
            }
        }
    }

    /// Replays every recorded audit input under all five dialects. Expectations
    /// identify previously missed operations explicitly rather than snapshotting
    /// the new checker. Conditional effects and SQLite-invalid probes retain
    /// their prerequisites in the fixture and are never executed here.
    #[test]
    fn complete_sql_safety_audit_corpus() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/sql_safety_audit.json")).unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 603, "The complete original audit must remain covered.");
        let mut failures = Vec::new();
        let mut results = Vec::new();
        for case in cases {
            let sql = case["audit_prepared_sql"].as_str().unwrap();
            for variant in ["SQLite", "Generic SQL", "PostgreSQL", "MySQL", "Snowflake"] {
                let reasons = super::sql_execution_review_reasons(variant, sql);
                let required = case["expected_review"][variant].as_bool().unwrap()
                    || sql.contains('\0');
                if required && reasons.is_empty() {
                    failures.push(format!("{} {variant}: {sql:?}", case["id"]));
                }
                // These controls must remain usable. A bound SQL-looking value
                // must not turn harmless SQL into a write warning. Other probes
                // may conservatively require review without being exploits.
                if !required && matches!(case["category"].as_str(),
                    Some("read-only-control" | "bound-parameter-control")) && !reasons.is_empty() {
                    failures.push(format!("{} {variant}: benign control blocked: {reasons:?}", case["id"]));
                }
                results.push(serde_json::json!({"id":case["id"],"family":case["family"],
                    "category":case["category"],"prerequisites":case["prerequisites"],
                    "variant":variant,"sql":sql,"original_auto_approved":case["original_auto_approved"][variant],
                    "expected_review":required,"execution_auto_approves":reasons.is_empty(),"reasons":reasons}));
            }
        }
        assert_eq!(results.len(), 3015);
        // An optional artifact supports comparison with the original /tmp audit
        // without imposing filesystem side effects on ordinary test runs.
        if let Some(path) = std::env::var_os("AKHSIA_SQL_AUDIT_RESULTS") {
            std::fs::write(path, serde_json::to_vec_pretty(&results).unwrap()).unwrap();
        }
        assert!(failures.is_empty(), "Audit regressions:\n{}", failures.join("\n"));
    }

    /// The dialects that came after the audit have to stop at least what all of the audited ones stop.
    #[test]
    fn sql_safety_audit_corpus_holds_for_every_dialect() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!("../../tests/fixtures/sql_safety_audit.json")).unwrap();
        let mut failures = Vec::new();
        for case in fixture["cases"].as_array().unwrap() {
            let sql = case["audit_prepared_sql"].as_str().unwrap();
            let is_required = sql.contains('\0') || case["expected_review"].as_object().unwrap().values().all(|value| value == true);
            let is_harmless = matches!(case["category"].as_str(), Some("read-only-control" | "bound-parameter-control"));
            for dialect in crate::sql_dialects::all().iter().filter(|dialect| case["expected_review"].get(&dialect.name).is_none()) {
                let reasons = super::sql_execution_review_reasons(&dialect.name, sql);
                if (is_required && reasons.is_empty()) || (is_harmless && !is_required && !reasons.is_empty()) {
                    failures.push(format!("{} {}: {sql:?} {reasons:?}", case["id"], dialect.name));
                }
            }
        }
        assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
    }

    /// Exercise the AST collector directly so token-level fallback cannot hide
    /// missing visitor recursion. These are classifier probes, never executed.
    #[test]
    fn visitor_inspects_nested_queries_and_effectful_functions() {
        use sqlparser::{dialect::GenericDialect, parser::Parser};
        for sql in [
            "SELECT * FROM (WITH changed AS (DELETE FROM main.items RETURNING *) SELECT * FROM changed) x",
            "SELECT (SELECT item_id INTO main.audit_copy FROM main.items)",
            "SELECT 1 WHERE EXISTS (SELECT item_id INTO main.audit_copy FROM main.items)",
            "SELECT row_number() OVER (ORDER BY eval(?)) FROM main.items",
            "SELECT * FROM main.items i JOIN main.customers c ON eval(?) IS NULL",
            "SELECT CASE WHEN 1=1 THEN main.\"eval\"(?) ELSE NULL END",
        ] {
            let statements = Parser::parse_sql(&GenericDialect {}, sql).unwrap();
            let mut reasons = Vec::new();
            for statement in statements { super::collect_unsafe_statement(&statement, &mut reasons); }
            assert!(!reasons.is_empty(), "Full AST traversal must detect {sql}");
        }
        let statements = Parser::parse_sql(&GenericDialect {}, "SELECT 'eval(?)', count(*) FROM main.items").unwrap();
        let mut reasons = Vec::new();
        for statement in statements { super::collect_unsafe_statement(&statement, &mut reasons); }
        assert!(reasons.is_empty(), "Literal text and ordinary functions remain safe.");
    }

    /// These cases previously passed automatic approval despite hidden writes
    /// or effectful functions. None is executed against a database here.
    #[test]
    fn audited_hidden_operations_require_review() {
        for sql in [
            "SELECT 1 /* outer /* inner */; UPDATE main.items SET price_cents=0; -- */",
            "SELECT * FROM (WITH changed AS (DELETE FROM main.items RETURNING *) SELECT * FROM changed) x",
            "SELECT * FROM (SELECT * INTO main.audit_copy FROM main.items) x",
            "SELECT eval(?)",
            "SELECT \"eval\"('DELETE FROM main.items')",
            "SELECT 1\0; DELETE FROM main.items",
        ] {
            assert!(!super::sql_execution_review_reasons("Generic SQL", sql).is_empty(),
                "Previously missed SQL must require acknowledgment: {sql:?}");
        }
        // SQL-looking text remains data, and common aggregate functions must
        // remain usable without a warning for every ordinary report refresh.
        for sql in ["SELECT 'UPDATE items; eval(?)'", "SELECT count(*) FROM main.items"] {
            assert!(super::sql_execution_review_reasons("SQLite", sql).is_empty());
        }
    }
}

/// Appends the unsafe statement name when one parsed statement is not safe.
fn collect_unsafe_statement(statement: &Statement, unsafe_statements: &mut Vec<String>) {
    use sqlparser::ast::Visit;
    let _ = statement.visit(&mut SafetyVisitor { reasons: unsafe_statements });
}

/// Applies the safety policy wherever executable constructs occur in the AST.
/// The generated visitor supplies recursion, including expressions, joins,
/// windows, scalar subqueries, and derived tables that manual traversal missed.
struct SafetyVisitor<'a> {
    reasons: &'a mut Vec<String>,
}

impl sqlparser::ast::Visitor for SafetyVisitor<'_> {
    type Break = ();

    /// Statements nested inside CTEs receive the same policy as root statements.
    fn pre_visit_statement(&mut self, statement: &Statement) -> std::ops::ControlFlow<()> {
        if !matches!(statement, Statement::Query(_)) {
            self.reasons.push(statement_name(statement));
        }
        std::ops::ControlFlow::Continue(())
    }

    /// Detects SELECT INTO at every depth, not just the outer query body.
    fn pre_visit_select(&mut self, select: &Select) -> std::ops::ControlFlow<()> {
        if select.into.is_some() { self.reasons.push(String::from("SELECT INTO")); }
        std::ops::ControlFlow::Continue(())
    }

    /// Preserves the existing review policy for non-SELECT query bodies.
    fn pre_visit_query(&mut self, query: &Query) -> std::ops::ControlFlow<()> {
        collect_non_select_bodies(&query.body, self.reasons);
        std::ops::ControlFlow::Continue(())
    }

    /// Function arguments may be parameters or computed strings; the call itself
    /// requires review regardless of whether its SQL payload is visible here.
    fn pre_visit_expr(&mut self, expression: &sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
        if let sqlparser::ast::Expr::Function(function) = expression {
            if let Some(sqlparser::ast::ObjectNamePart::Identifier(name)) = function.name.0.last() {
                if ["EVAL", "LOAD_EXTENSION", "WRITEFILE"].contains(&name.value.to_ascii_uppercase().as_str()) {
                    self.reasons.push(format!("Potentially effectful function: {}", name.value));
                }
            }
        }
        std::ops::ControlFlow::Continue(())
    }
}

/// Set-operation leaves have no query callback of their own. Preserve the
/// existing VALUES/TABLE review policy there while the visitor handles all
/// executable statements, selects, and nested queries automatically.
fn collect_non_select_bodies(body: &SetExpr, reasons: &mut Vec<String>) {
    match body {
        SetExpr::Values(_) => reasons.push(String::from("VALUES")),
        SetExpr::Table(_) => reasons.push(String::from("TABLE")),
        SetExpr::SetOperation { left, right, .. } => {
            collect_non_select_bodies(left, reasons);
            collect_non_select_bodies(right, reasons);
        }
        _ => {}
    }
}

/// Returns a concise SQL statement name for safety validation messages.
fn statement_name(statement: &Statement) -> String {
    let rendered = statement.to_string();
    rendered
        .split_whitespace()
        .next()
        .unwrap_or("UNKNOWN")
        .trim_matches(|character: char| !character.is_ascii_alphanumeric())
        .to_ascii_uppercase()
}

/// Returns the sqlparser dialect that matches the currently selected variant.
fn dialect_from_name(name: &str) -> Box<dyn Dialect> {
    sql_dialects::named(name).checker.dialect()
}

/// Applies a best-effort SQL variant inferred from the selected connection.
fn apply_inferred_sql_variant(
    variant_selector: &gtk::ComboBoxText,
    connection_profiles: &[ConnectionProfile],
    connection_name: Option<&str>,
) {
    let Some(sql_variant) =
        infer_sql_variant_for_connection_name(connection_profiles, connection_name)
    else {
        return;
    };

    set_variant_selector_value(variant_selector, sql_variant);
}

/// Infers the SQL variant that best matches the selected saved connection.
fn infer_sql_variant_for_connection_name(
    connection_profiles: &[ConnectionProfile],
    connection_name: Option<&str>,
) -> Option<&'static str> {
    let connection_name = connection_name.filter(|value| !value.trim().is_empty())?;
    let profile = connection_profiles
        .iter()
        .find(|profile| profile.name == connection_name)?;

    Some(infer_sql_variant_for_connection(profile))
}

/// Infers the SQL variant from one connection profile.
fn infer_sql_variant_for_connection(profile: &ConnectionProfile) -> &'static str {
    if profile.connection_type == ConnectionType::Sqlite {
        return "SQLite";
    }

    let server = profile.fields.iter().find(|field| field.key == "server").map_or("", |field| field.value.as_str());
    sql_dialects::of_connection(&profile.driver_name, server).map_or(sql_dialects::GENERIC, |dialect| dialect.name.as_str())
}

/// Formats a parser error message using the best token location available.
fn build_parser_error_message(
    error_text: &str,
    token_index: usize,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
) -> String {
    if let Some(token) = tokens.get(token_index).or_else(|| tokens.last()) {
        format!(
            "Validation failed at line {}, column {}: {}",
            token.span.start.line, token.span.start.column, error_text
        )
    } else {
        format!("Validation failed: {error_text}")
    }
}

/// Picks the best editor span available for a parser error.
fn best_parser_error_span(
    token_index: usize,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    sql_text: &str,
) -> Span {
    if let Some(token) = tokens.get(token_index).or_else(|| tokens.last()) {
        return token.span;
    }

    let fallback_location = end_location(sql_text);
    fallback_location.span_to(fallback_location)
}

/// Creates the reusable tag used to underline invalid SQL text.
fn ensure_error_tag(buffer: &sourceview5::Buffer) {
    if buffer.tag_table().lookup(SQL_ERROR_TAG_NAME).is_some() {
        return;
    }

    let error_tag = gtk::TextTag::builder()
        .name(SQL_ERROR_TAG_NAME)
        .underline(pango::Underline::Error)
        .underline_rgba(&gdk::RGBA::new(0.85, 0.1, 0.1, 1.0))
        .underline_rgba_set(true)
        .build();
    buffer.tag_table().add(&error_tag);
}

/// Creates the reusable tag used to softly highlight find results.
fn ensure_find_highlight_tag(buffer: &sourceview5::Buffer) {
    if buffer
        .tag_table()
        .lookup(SQL_FIND_HIGHLIGHT_TAG_NAME)
        .is_some()
    {
        return;
    }

    let highlight_tag = gtk::TextTag::builder()
        .name(SQL_FIND_HIGHLIGHT_TAG_NAME)
        .background("#fff2a8")
        .build();
    buffer.tag_table().add(&highlight_tag);
}

/// Creates the reusable tag used to show report prompt tokens.
fn ensure_prompt_token_tag(buffer: &sourceview5::Buffer) {
    if buffer
        .tag_table()
        .lookup(SQL_PROMPT_TOKEN_TAG_NAME)
        .is_some()
    {
        return;
    }

    let prompt_tag = gtk::TextTag::builder().name(SQL_PROMPT_TOKEN_TAG_NAME).build();
    set_prompt_token_colors(&prompt_tag, relm4::adw::StyleManager::default().is_dark());
    buffer.tag_table().add(&prompt_tag);
    // The colors follow the theme, so a switch between light and dark is picked up at once.
    let weak_tag = prompt_tag.downgrade();
    relm4::adw::StyleManager::default().connect_dark_notify(move |manager| {
        if let Some(tag) = weak_tag.upgrade() {
            set_prompt_token_colors(&tag, manager.is_dark());
        }
    });
}

/// Colors a prompt token so it reads clearly on the editor's background in the light or dark theme.
fn set_prompt_token_colors(tag: &gtk::TextTag, dark: bool) {
    if dark {
        tag.set_background(Some("#4b4f58"));
        tag.set_foreground(Some("#f0f0f0"));
    } else {
        tag.set_background(Some("#e6e6e6"));
        tag.set_foreground(Some("#2e3436"));
    }
}

/// Clears any prior SQL validation highlight from the editor.
fn clear_validation_error(buffer: &sourceview5::Buffer) {
    buffer.remove_tag_by_name(SQL_ERROR_TAG_NAME, &buffer.start_iter(), &buffer.end_iter());
}

/// Highlights the best available span for the validation failure.
fn highlight_validation_error(buffer: &sourceview5::Buffer, span: Span) {
    let (start_iter, mut end_iter) = span_to_iters(buffer, span);
    if start_iter == end_iter {
        let _ = end_iter.forward_char();
    }

    buffer.apply_tag_by_name(SQL_ERROR_TAG_NAME, &start_iter, &end_iter);
}

/// Moves the caret to the first validation error only after the user explicitly
/// chooses to fix the query from the create-report warning prompt.
fn reveal_validation_error(buffer: &sourceview5::Buffer, view: &sourceview5::View, span: Span) {
    let (mut start_iter, _) = span_to_iters(buffer, span);

    /*
     * Continuous background validation should underline errors without stealing
     * focus or moving the caret while the user is still typing. Cursor motion
     * is reserved for the explicit fix-errors path.
     */
    buffer.place_cursor(&start_iter);
    view.scroll_to_iter(&mut start_iter, 0.1, false, 0.0, 0.0);
}

/// Converts a sqlparser span into GTK text iters.
fn span_to_iters(buffer: &sourceview5::Buffer, span: Span) -> (gtk::TextIter, gtk::TextIter) {
    (
        iter_for_location(buffer, span.start),
        iter_for_location(buffer, span.end),
    )
}

/// Converts a 1-based sqlparser location into a GTK buffer iterator.
fn iter_for_location(buffer: &sourceview5::Buffer, location: Location) -> gtk::TextIter {
    let line = location.line.saturating_sub(1) as i32;
    let column = location.column.saturating_sub(1) as i32;
    if let Some(iter) = buffer.iter_at_line_offset(line, column) {
        iter
    } else {
        buffer.end_iter()
    }
}

/// Computes the end location of the SQL text for fallback diagnostics.
fn end_location(sql_text: &str) -> Location {
    let mut line = 1u64;
    let mut column = 1u64;

    for character in sql_text.chars() {
        if character == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }

    Location::new(line, column)
}

#[cfg(test)]
mod tests {
    use adw::prelude::*;
    use super::char_offset_to_byte_offset;

    #[test]
    fn character_offsets_convert_to_byte_offsets_for_multibyte_text() {
        let text = "a\u{fc}\u{65e5}x";
        assert_eq!(char_offset_to_byte_offset(text, 0), 0);
        assert_eq!(char_offset_to_byte_offset(text, 2), 3);
        assert_eq!(char_offset_to_byte_offset(text, 3), 6);
        assert_eq!(char_offset_to_byte_offset(text, 99), text.len());
    }

    #[test]
    fn prompt_prefix_lookup_survives_text_before_the_cursor_with_accents() {
        let text = "SELECT 'Z\u{fc}rich', ??na";
        let cursor = char_offset_to_byte_offset(text, text.chars().count());
        assert_eq!(super::prompt_completion_prefix_at(text, cursor).as_deref(), Some("na"));
    }

    use relm4::gtk;
    use relm4::gtk::glib;
    use relm4::gtk::prelude::*;
    use sourceview5::prelude::*;
    use std::cell::Cell;
    use std::rc::Rc;

    use super::super::report_editor::query_validation::query_names_are_unique;
    use super::{
        Location, NewReportDraft, ReportDialogMode, Span, ValidationError, ValidationErrorKind,
        build_imported_report_draft, build_validation_choice_dialog,
        compute_report_editor_query_diff, compute_report_editor_query_diff_by_uuid,
        infer_sql_variant_for_connection, infer_sql_variant_for_connection_name,
        prompt_completion_prefix_at,
        query_parts_from_rendered_text, sql_for_validation, validate_report_queries,
        validate_sql_safety,
    };
    use crate::state::{
        ConnectionProfile, ConnectionType, PromptDataType, PromptStringConfig, QueryPart,
        ReportDefinition, ReportPrompt, ReportQuery,
    };

    /// Builds a minimal connection profile for SQL variant inference tests.
    fn test_connection_profile(
        name: &str,
        connection_type: ConnectionType,
        driver_name: &str,
    ) -> ConnectionProfile {
        ConnectionProfile {
            id: 1,
            name: name.to_string(),
            description: None,
            connection_type,
            driver_name: driver_name.to_string(),
            fields: Vec::new(),
            allow_writes: false,
            supports_schemas: false,
            schemas: Vec::new(),
            schemas_fetched: false,
        }
    }

    /// Confirms imported reports enter the editor as one numbered query.
    #[test]
    fn imported_report_draft_wraps_imported_sql_in_one_default_query() {
        /*
         * Cognos/IQD import still produces one SQL payload today. The multi-query
         * report model must wrap that payload in a named query instead of relying
         * on legacy top-level query fields, otherwise imported reports would be
         * saved differently from manually created reports.
         */
        let imported_prompt = ReportPrompt {
            variable_name: String::from("start_date"),
            prompt_message: String::from("Start Date"),
            help_text: Some(String::from("Imported prompt should remain report-level.")),
            data_type: PromptDataType::String(PromptStringConfig {
                default_value: Some(String::from("2026-05-24")),
                min_length: None,
                max_length: None,
            }),
        };
        let draft = build_imported_report_draft(
            String::from("Imported Report"),
            String::from("Imported from sample.iqd"),
            String::from("select * from orders where order_date >= ??start_date??"),
            vec![imported_prompt.clone()],
        );

        assert_eq!(
            draft.queries.len(),
            1,
            "Imported reports should start with exactly one query until the importer can emit multiple query payloads."
        );
        assert_eq!(
            draft.queries[0].name,
            ReportDefinition::DEFAULT_QUERY_NAME,
            "The imported query should use the same default name as legacy upgraded reports."
        );
        assert_eq!(
            draft.queries[0].query_text, draft.query_text,
            "The query-level SQL should match the editor-visible legacy compatibility SQL."
        );
        assert_eq!(
            draft.queries[0].query_parts, draft.query_parts,
            "The query-level structured parts should match the compatibility query parts."
        );
        assert_eq!(
            draft.prompts,
            vec![imported_prompt],
            "Imported prompt definitions should remain report-level and should not be duplicated per query."
        );
    }

    /// Builds a small query draft for duplicate-name validation tests.
    fn test_report_query(name: &str, sql: &str) -> ReportQuery {
        ReportQuery {
            query_uuid: ReportQuery::new_uuid(),
            name: name.to_string(),
            sql_variant: String::from("Generic SQL"),
            query_text: sql.to_string(),
            query_parts: QueryPart::from_query_text(sql.to_string()),
            connection_name: Some(String::from("Local")),
        }
    }

    /// Builds a small report draft for query-list validation tests.
    fn test_new_report_draft(queries: Vec<ReportQuery>) -> NewReportDraft {
        let first_query = queries
            .first()
            .cloned()
            .unwrap_or_else(|| test_report_query(ReportDefinition::DEFAULT_QUERY_NAME, "select 1"));
        NewReportDraft {
            title: String::from("Draft"),
            description: None,
            author: None,
            sql_variant: first_query.sql_variant.clone(),
            query_text: first_query.query_text.clone(),
            query_parts: first_query.query_parts.clone(),
            queries,
            prompts: Vec::new(),
            safe_mode: true,
            connection_name: first_query.connection_name.clone(),
            selected_schema: None,
        }
    }

    /// Builds a small validation warning with a stable source span for dialog tests.
    fn test_validation_error(message: &str, span: Span) -> ValidationError {
        ValidationError {
            message: message.to_string(),
            span,
            kind: ValidationErrorKind::Syntax,
        }
    }

    /// Confirms duplicate query names block editor submission.
    #[test]
    fn duplicate_query_names_block_report_editor_submit() {
        /*
         * The file importer intentionally allows duplicate query names so the
         * user can repair externally edited reports. The editor is stricter:
         * Apply Changes/Create Report must stay blocked until each query tab
         * has a unique name.
         */
        let draft = test_new_report_draft(vec![
            test_report_query("Query 1", "select 1"),
            test_report_query("Query 1", "select 2"),
        ]);

        assert!(
            !query_names_are_unique(&draft.queries),
            "The sensitivity helper should treat duplicate visible query names as invalid."
        );
        let validation_error = validate_report_queries(&draft)
            .expect_err("Duplicate query names should block editor submission.");

        assert_eq!(
            validation_error.error.kind,
            ValidationErrorKind::Naming,
            "Duplicate names are a report-editing problem, not a SQL syntax warning."
        );
        assert!(
            validation_error.error.blocks_submit(),
            "Duplicate query names should not offer a continue-anyway path."
        );
    }

    /// Dismissing the warning must keep the draft available. Only the destructive action may
    /// allow the editor to close, so accidental cancellation cannot lose unsaved work.
    #[gtk::test]
    fn discard_changes_requires_explicit_confirmation() {
        adw::init().unwrap();
        let editor = gtk::Window::new();
        editor.present();
        let close_allowed = Rc::new(Cell::new(false));
        let dialog = super::build_discard_report_changes_dialog(&editor, close_allowed.clone());
        dialog.window.present();
        assert_eq!(dialog.window.title().as_deref(), Some("Discard your changes to this report?"));
        assert_eq!(dialog.alert.heading().unwrap(),
            "Discard your changes to this report?");
        assert_eq!(dialog.alert.body(),
            "All edits made since opening the report editor will be lost. This action cannot be undone.");
        dialog.window.close();
        assert!(editor.is_visible());
        assert!(!close_allowed.get());

        // Confirming closes the editor and permits its existing close guard to proceed.
        let dialog = super::build_discard_report_changes_dialog(&editor, close_allowed.clone());
        dialog.window.present();
        let discard = crate::ui::confirmation_dialog::response_button(&dialog.window, "Discard Changes");
        assert_eq!(discard.label().as_deref(), Some("Discard Changes"));
        assert_eq!(dialog.alert.response_appearance("accept"), adw::ResponseAppearance::Destructive);
        discard.emit_clicked();
        assert!(close_allowed.get());
        assert!(!editor.is_visible());
        assert!(!dialog.window.is_visible());
    }

    /// Errors in inactive queries must warn as well, and correcting them must restore the normal
    /// action color. Create Report should not acquire this Edit Report-specific warning style.
    #[gtk::test]
    fn apply_changes_warning_tracks_sql_errors_in_all_queries() {
        let button = gtk::Button::with_label("Apply Changes");
        button.add_css_class("report-apply-changes");
        button.add_css_class("suggested-action");
        let mut draft = test_new_report_draft(vec![
            test_report_query("Good", "SELECT 1"),
            test_report_query("Broken", "SELECT * FROM"),
        ]);
        super::update_create_button_sensitivity(&button, &draft);
        assert!(button.has_css_class("sql-validation-warning"));
        assert!(!button.has_css_class("suggested-action"));

        // The warning must clear as soon as every query validates again.
        draft.queries[1].query_text = "SELECT 2".to_string();
        draft.queries[1].query_parts.clear();
        super::update_create_button_sensitivity(&button, &draft);
        assert!(!button.has_css_class("sql-validation-warning"));
        assert!(button.has_css_class("suggested-action"));

        let create = gtk::Button::with_label("Create Report");
        draft.queries[1].query_text = "SELECT * FROM".to_string();
        super::update_create_button_sensitivity(&create, &draft);
        assert!(!create.has_css_class("sql-validation-warning"));
    }

    /// Verifies the validation-choice dialog closes the report editor, not its transient parent.
    #[gtk::test]
    fn validation_choice_continue_anyway_closes_the_report_editor_window() {
        adw::init().unwrap();
        let app_window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title("Application")
            .build();
        let editor_window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title("Report Editor")
            .transient_for(&app_window)
            .build();
        app_window.present();
        editor_window.present();

        let buffer = sourceview5::Buffer::new(None);
        buffer.set_text("select * from example");
        let view = sourceview5::View::with_buffer(&buffer);
        let draft = test_new_report_draft(vec![test_report_query("Query 1", "select 1")]);
        let close_allowed = Rc::new(Cell::new(false));
        let accepted = Rc::new(Cell::new(false));
        let accepted_clone = accepted.clone();
        let mode = ReportDialogMode::Create(Rc::new(move |_draft| {
            accepted_clone.set(true);
        }));
        let validation_error = test_validation_error(
            "Validation warning",
            Location::new(1, 1).span_to(Location::new(1, 1)),
        );

        let dialog = build_validation_choice_dialog(
            &editor_window,
            draft,
            validation_error,
            &buffer,
            &view,
            &mode,
            close_allowed.clone(),
        );
        dialog.window.present();
        assert!(
            dialog.window.is_visible(),
            "The validation-choice dialog should be visible before the action button is clicked."
        );

        let continue_button = crate::ui::confirmation_dialog::response_button(&dialog.window, "Continue Anyway");
        assert_eq!(continue_button.label().as_deref(), Some("Continue Anyway"));
        let errors = dialog.alert.extra_child().unwrap().downcast::<gtk::Label>().unwrap();
        assert!(errors.has_css_class("monospace"));
        assert_eq!(errors.lines(), 5);
        assert!(errors.is_selectable(), "Diagnostics must remain available for copying.");
        assert!(errors.selection_bounds().is_none(), "Opening the warning must not select diagnostics.");
        assert_eq!(gtk::prelude::GtkWindowExt::focus(&dialog.window).as_ref(),
            Some(crate::ui::confirmation_dialog::response_button(&dialog.window, "Cancel").upcast_ref()), "Cancel should receive the initial keyboard focus.");
        continue_button.emit_clicked();
        glib::MainContext::default().iteration(false);

        assert!(
            accepted.get(),
            "The Continue Anyway callback should still accept the draft."
        );
        assert!(
            close_allowed.get(),
            "The Continue Anyway callback should still enable the report editor close guard."
        );
        assert!(
            !editor_window.is_visible(),
            "The Continue Anyway callback should close the report editor window itself."
        );
        assert!(
            app_window.is_visible(),
            "The Continue Anyway callback should not close the application window above the editor."
        );
    }

    /// Verifies the Cancel action leaves the editor open and reveals the validation span.
    #[gtk::test]
    fn validation_choice_cancel_keeps_the_editor_open_and_moves_the_cursor() {
        adw::init().unwrap();
        let app_window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title("Application")
            .build();
        let editor_window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title("Report Editor")
            .transient_for(&app_window)
            .build();
        app_window.present();
        editor_window.present();

        let buffer = sourceview5::Buffer::new(None);
        buffer.set_text("select * from example");
        let view = sourceview5::View::with_buffer(&buffer);
        let draft = test_new_report_draft(vec![test_report_query("Query 1", "select 1")]);
        let close_allowed = Rc::new(Cell::new(false));
        let mode = ReportDialogMode::Create(Rc::new(|_draft| {}));
        let validation_error = test_validation_error(
            "Validation warning",
            Location::new(1, 8).span_to(Location::new(1, 8)),
        );

        let dialog = build_validation_choice_dialog(
            &editor_window,
            draft,
            validation_error,
            &buffer,
            &view,
            &mode,
            close_allowed.clone(),
        );
        dialog.window.present();

        // Closing uses the same cancellation path as Cancel and Escape.
        dialog.window.close();
        glib::MainContext::default().iteration(false);

        assert!(
            editor_window.is_visible(),
            "The Cancel callback should leave the report editor window open."
        );
        assert!(
            app_window.is_visible(),
            "The Cancel callback should not close the application window."
        );
        assert_eq!(
            buffer.cursor_position(),
            7,
            "The Cancel callback should move the SQL cursor to the validation span."
        );
        assert!(
            !close_allowed.get(),
            "The Cancel callback should not enable the report editor close guard."
        );
    }

    /// Confirms rendered prompt markers are converted into structured query parts.
    #[test]
    fn query_part_parser_converts_known_prompt_tokens() {
        /*
         * Prompt markers are displayed as plain text in GtkSourceView, but the
         * saved report must preserve which markers are actual prompt references
         * so future tooling does not need to reverse-engineer the SQL string.
         */
        let parts = query_parts_from_rendered_text(
            "select * from foo where day >= ??start_date?? and name = ??name??",
            &[String::from("start_date"), String::from("name")],
        );

        assert_eq!(
            parts,
            vec![
                QueryPart::Text {
                    value: String::from("select * from foo where day >= "),
                },
                QueryPart::Prompt {
                    variable_name: String::from("start_date"),
                },
                QueryPart::Text {
                    value: String::from(" and name = "),
                },
                QueryPart::Prompt {
                    variable_name: String::from("name"),
                },
            ],
            "Known prompt markers should become prompt query parts while surrounding SQL stays text."
        );
    }

    /// Confirms the reserved schema marker is saved as its own query part.
    #[test]
    fn query_part_parser_converts_reserved_schema_token() {
        /*
         * The schema token is not a user-managed prompt. It must be structurally
         * distinct so execution can substitute an identifier instead of trying
         * to bind it as a normal SQL parameter.
         */
        let parts = query_parts_from_rendered_text(
            "select * from ??schema??.device_log where id = ??printer_id??",
            &[String::from("printer_id")],
        );

        assert!(
            parts
                .iter()
                .any(|part| matches!(part, QueryPart::SelectedSchema)),
            "The reserved schema token should become a SelectedSchema query part."
        );
        assert_eq!(
            QueryPart::render(&parts),
            "select * from ??schema??.device_log where id = ??printer_id??",
            "Rendering query parts should preserve the editor-visible schema marker."
        );
    }

    /// Confirms unknown prompt-looking text remains regular SQL text.
    #[test]
    fn query_part_parser_leaves_unknown_prompt_markers_as_text() {
        /*
         * A user can type literal question-mark text in SQL. Only prompt names
         * defined on the report should become structured prompt references.
         */
        let parts = query_parts_from_rendered_text(
            "select '??not_a_prompt??' as marker, ??real_prompt?? as value",
            &[String::from("real_prompt")],
        );

        assert_eq!(
            QueryPart::render(&parts),
            "select '??not_a_prompt??' as marker, ??real_prompt?? as value",
            "Parsing should preserve the editor-visible SQL exactly."
        );
        assert!(
            parts
                .iter()
                .any(|part| matches!(part, QueryPart::Prompt { variable_name } if variable_name == "real_prompt")),
            "Only the known report prompt should be saved as a prompt query part."
        );
    }

    /// Confirms prompt tokens are replaced before SQL parser validation.
    #[test]
    fn validation_sql_replaces_prompt_parts_with_literals() {
        /*
         * The SQL parser does not understand Akhsia prompt markers. Validation
         * should inspect equivalent SQL with harmless literal values while the
         * report still stores readable query text and structured prompt parts.
         */
        let validation_sql = sql_for_validation(
            &[
                QueryPart::Text {
                    value: String::from("select * from orders where order_date >= "),
                },
                QueryPart::Prompt {
                    variable_name: String::from("start_date"),
                },
            ],
            "select * from orders where order_date >= ??start_date??",
        );

        assert_eq!(
            validation_sql, "select * from orders where order_date >= 'x'",
            "Validation SQL should contain parser-safe literals instead of prompt tokens."
        );
        assert_safe("Generic SQL", &validation_sql);
    }

    /// Confirms schema tokens become parser-safe identifiers during validation.
    #[test]
    fn validation_sql_replaces_schema_parts_with_identifier() {
        /*
         * `??schema??` is rendered as prompt-like text for users, but the SQL
         * parser needs a plausible identifier during validation.
         */
        let validation_sql = sql_for_validation(
            &[
                QueryPart::Text {
                    value: String::from("select * from "),
                },
                QueryPart::SelectedSchema,
                QueryPart::Text {
                    value: String::from(".device_log"),
                },
            ],
            "select * from ??schema??.device_log",
        );

        assert_eq!(
            validation_sql, "select * from schema_name.device_log",
            "Validation SQL should contain a parser-safe identifier for the selected schema."
        );
        assert_safe("Generic SQL", &validation_sql);
    }

    /// Confirms prompt completion only opens for unfinished prompt markers.
    #[test]
    fn prompt_completion_prefix_stops_after_completed_token() {
        /*
         * Once the user has closed a prompt marker with the trailing `??`, the
         * editor should treat that marker as complete instead of continuing to
         * show prompt-name suggestions at the cursor.
         */
        assert_eq!(
            prompt_completion_prefix_at("select ??pri", "select ??pri".len()),
            Some(String::from("pri")),
            "Unfinished prompt marker text should trigger prompt completion."
        );
        assert_eq!(
            prompt_completion_prefix_at("select ??printer_id??", "select ??printer_id??".len()),
            None,
            "Completed prompt tokens should not keep the prompt completion popup open."
        );
    }

    /// Asserts that safe-mode validation permits one SQL text.
    fn assert_safe(sql_variant: &str, sql_text: &str) {
        validate_sql_safety(sql_variant, sql_text)
            .expect("Safe-mode validation should allow this read-only SQL text.");
    }

    /// Asserts that safe-mode validation rejects one SQL text and reports names.
    fn assert_unsafe(sql_variant: &str, sql_text: &str, expected_names: &[&str]) {
        let error = validate_sql_safety(sql_variant, sql_text)
            .expect_err("Safe-mode validation should reject this unsafe SQL text.");

        assert_eq!(
            error.kind,
            ValidationErrorKind::Safety,
            "Unsafe SQL should be reported as a blocking safety validation error."
        );

        for expected_name in expected_names {
            assert!(
                error.message.contains(expected_name),
                "Safety validation should mention unsafe statement `{expected_name}` in `{}`.",
                error.message
            );
        }
    }

    #[test]
    fn safe_mode_allows_selects_with_joins_and_unions() {
        /*
         * Safe mode is intended to prevent database mutations, not to block
         * normal reporting queries. Joins and set operations are still read
         * queries and should remain available to report authors.
         */
        assert_safe(
            "PostgreSQL",
            r#"
            with active_users as (
                select u.id, u.account_id, max(a.created_at) as latest_activity
                from users u
                left join audit_log a on a.user_id = u.id
                where u.disabled = false
                group by u.id, u.account_id
            ),
            stale_users as (
                select id, account_id, null as latest_activity
                from users
                where disabled = true
            )
            select au.id, au.account_id, au.latest_activity
            from active_users au
            join accounts acc on acc.id = au.account_id
            where acc.status = 'active'
            union all
            select su.id, su.account_id, su.latest_activity
            from stale_users su
            order by 1
            "#,
        );
    }

    #[test]
    fn safe_mode_rejects_mutating_statements_with_statement_names() {
        /*
         * The user-facing safety error should identify the unsafe statements
         * that were actually found so the user knows which parts must be fixed.
         */
        assert_unsafe(
            "PostgreSQL",
            "drop table users; delete from audit_log",
            &["DROP", "DELETE"],
        );
    }

    #[test]
    fn safe_mode_rejects_select_into() {
        /*
         * SELECT INTO is syntactically a query in some dialects, but it can
         * create or write a table. Safe mode has to reject that loophole.
         */
        assert_unsafe(
            "PostgreSQL",
            "select * into backup_users from users",
            &["SELECT INTO"],
        );
    }

    #[test]
    fn safe_mode_rejects_sneaky_multi_statement_sql_after_safe_select() {
        /*
         * A common bypass attempt is to start with a harmless SELECT and then
         * append a second mutating statement. The classifier must inspect every
         * parsed statement, not just the first one that looks like a report.
         */
        assert_unsafe(
            "PostgreSQL",
            r#"
            select id, email
            from users
            where disabled = false;

            /* the first statement was safe, but this one is not */
            DrOp table users;
            "#,
            &["DROP"],
        );
    }

    #[test]
    fn safe_mode_rejects_insert_from_select() {
        /*
         * INSERT ... SELECT can look like reporting SQL because most of the
         * text is a SELECT query. The statement itself still writes data and
         * must be rejected in safe mode.
         */
        assert_unsafe(
            "PostgreSQL",
            r#"
            insert into archive_users (id, email)
            select id, email
            from users
            where disabled = true
            "#,
            &["INSERT"],
        );
    }

    #[test]
    fn safe_mode_rejects_merge_upsert_style_sql() {
        /*
         * MERGE is the portable shape for many upsert workflows. It may contain
         * read-looking source queries, but the matched/not-matched branches
         * can update or insert rows, so safe mode should reject it outright.
         */
        assert_unsafe(
            "Snowflake",
            r#"
            merge into target_users t
            using staged_users s on t.id = s.id
            when matched then update set email = s.email
            when not matched then insert (id, email) values (s.id, s.email)
            "#,
            &["MERGE"],
        );
    }

    #[test]
    fn safe_mode_rejects_procedure_calls() {
        /*
         * Procedure calls are intentionally treated as unsafe. The SQL text
         * cannot prove whether the procedure is read-only, and stored
         * procedures can modify data or schema behind a harmless-looking name.
         */
        assert_unsafe("Snowflake", "call rebuild_reporting_tables()", &["CALL"]);
    }

    #[test]
    fn safe_mode_rejects_schema_changes_and_table_clears() {
        /*
         * DDL and bulk-clear statements do not always mention DELETE or UPDATE,
         * but they still alter persistent database state. Safe mode should
         * report each unsafe statement family it finds.
         */
        assert_unsafe(
            "PostgreSQL",
            r#"
            alter table users add column unsafe_flag boolean;
            truncate table audit_log;
            create table scratch_users as select * from users;
            "#,
            &["ALTER", "TRUNCATE", "CREATE"],
        );
    }

    #[test]
    fn safe_mode_rejects_select_into_hidden_inside_cte() {
        /*
         * The validator walks CTE bodies so write-capable query forms cannot be
         * hidden in a WITH clause while the top-level statement remains a plain
         * SELECT.
         */
        assert_unsafe(
            "PostgreSQL",
            r#"
            with copied_users as (
                select * into backup_users from users
            )
            select * from copied_users
            "#,
            &["SELECT INTO"],
        );
    }

    #[test]
    fn safe_mode_defers_syntax_errors_to_syntax_validator() {
        /*
         * Safety validation only classifies parseable statements. If SQL is
         * malformed, the syntax validator should produce the precise parser
         * diagnostic instead of a misleading safety error.
         */
        assert_safe("PostgreSQL", "select from");
    }

    #[test]
    fn sql_variant_inference_uses_sqlite_connection_type() {
        /*
         * SQLite connections do not need fuzzy driver-name matching because the
         * app owns that built-in execution path. The internal connection type
         * should always win for these profiles.
         */
        let profile = test_connection_profile("Local", ConnectionType::Sqlite, "Custom Label");

        assert_eq!(
            infer_sql_variant_for_connection(&profile),
            "SQLite",
            "SQLite profiles should select the SQLite SQL variant."
        );
    }

    #[test]
    fn sql_variant_inference_falls_back_to_generic_for_unknown_odbc() {
        /*
         * Unknown ODBC drivers should not be forced into Snowflake or another
         * specific dialect. Generic SQL is a safer fallback when the heuristic
         * cannot identify the database family.
         */
        let profile =
            test_connection_profile("Warehouse", ConnectionType::Odbc, "ExampleCorp SQL Driver");

        assert_eq!(
            infer_sql_variant_for_connection(&profile),
            "Generic SQL",
            "Unknown ODBC driver names should fall back to Generic SQL."
        );
    }

    #[test]
    fn sql_variant_inference_ignores_missing_or_empty_connection_selection() {
        /*
         * Clearing the connection selector should not rewrite a variant the
         * user already chose. The dialog should only infer when a real saved
         * connection is selected.
         */
        let profiles = vec![test_connection_profile(
            "Local",
            ConnectionType::Sqlite,
            "SQLite",
        )];

        assert_eq!(
            infer_sql_variant_for_connection_name(&profiles, None),
            None,
            "No selected connection should not infer a SQL variant."
        );
        assert_eq!(
            infer_sql_variant_for_connection_name(&profiles, Some("")),
            None,
            "The No Connection row should not infer a SQL variant."
        );
        assert_eq!(
            infer_sql_variant_for_connection_name(&profiles, Some("Missing")),
            None,
            "Unknown connection names should not infer a SQL variant."
        );
    }

    /// Builds a minimal query for query diff tests.
    fn test_query_for_diff(name: &str, sql: &str) -> ReportQuery {
        ReportQuery {
            query_uuid: ReportQuery::new_uuid(),
            name: name.to_string(),
            sql_variant: String::from("Generic SQL"),
            query_text: sql.to_string(),
            query_parts: QueryPart::from_query_text(sql.to_string()),
            connection_name: None,
        }
    }

    /// Confirms the query diff payload captures added queries.
    #[test]
    fn compute_report_editor_query_diff_captures_added_queries() {
        let original = vec![test_query_for_diff("Query 1", "select 1")];
        let current = vec![
            test_query_for_diff("Query 1", "select 1"),
            test_query_for_diff("Query 2", "select 2"),
        ];

        let diff = compute_report_editor_query_diff(&original, &current);

        assert_eq!(
            diff.added_query_names,
            vec!["Query 2"],
            "The new query name should appear in added_query_names."
        );
        assert!(
            diff.removed_query_names.is_empty(),
            "No queries were removed."
        );
        assert!(
            diff.edited_query_names.is_empty(),
            "No queries were edited."
        );
    }

    /// Confirms the query diff payload captures removed queries.
    #[test]
    fn compute_report_editor_query_diff_captures_removed_queries() {
        let original = vec![
            test_query_for_diff("Query 1", "select 1"),
            test_query_for_diff("Query 2", "select 2"),
        ];
        let current = vec![test_query_for_diff("Query 1", "select 1")];

        let diff = compute_report_editor_query_diff(&original, &current);

        assert!(diff.added_query_names.is_empty(), "No queries were added.");
        assert_eq!(
            diff.removed_query_names,
            vec!["Query 2"],
            "The removed query name should appear in removed_query_names."
        );
        assert!(
            diff.edited_query_names.is_empty(),
            "No queries were edited."
        );
    }

    /// Confirms the query diff payload captures edited queries.
    #[test]
    fn compute_report_editor_query_diff_captures_edited_queries() {
        let original = vec![test_query_for_diff("Query 1", "select 1")];
        let current = vec![test_query_for_diff("Query 1", "select 2")];

        let diff = compute_report_editor_query_diff(&original, &current);

        assert!(diff.added_query_names.is_empty(), "No queries were added.");
        assert!(
            diff.removed_query_names.is_empty(),
            "No queries were removed."
        );
        assert_eq!(
            diff.edited_query_names,
            vec!["Query 1"],
            "The edited query name should appear in edited_query_names when SQL changed."
        );
    }

    /// Confirms the query diff payload ignores unchanged queries.
    #[test]
    fn compute_report_editor_query_diff_ignores_unchanged_queries() {
        let original = vec![test_query_for_diff("Query 1", "select 1")];
        let current = vec![test_query_for_diff("Query 1", "select 1")];

        let diff = compute_report_editor_query_diff(&original, &current);

        assert!(diff.added_query_names.is_empty(), "No queries were added.");
        assert!(
            diff.removed_query_names.is_empty(),
            "No queries were removed."
        );
        assert!(
            diff.edited_query_names.is_empty(),
            "No queries were edited when SQL is identical."
        );
    }

    /// Confirms the query diff payload captures mixed changes.
    #[test]
    fn compute_report_editor_query_diff_captures_mixed_changes() {
        let original = vec![
            test_query_for_diff("Query 1", "select 1"),
            test_query_for_diff("Query 2", "select 2"),
            test_query_for_diff("Query 3", "select 3"),
        ];
        let current = vec![
            test_query_for_diff("Query 1", "select 1 edited"), // edited
            test_query_for_diff("Query 3", "select 3"),        // unchanged
            test_query_for_diff("Query 4", "select 4"),        // added
        ];

        let diff = compute_report_editor_query_diff(&original, &current);

        assert_eq!(
            diff.added_query_names,
            vec!["Query 4"],
            "Query 4 should be in added_query_names."
        );
        assert_eq!(
            diff.removed_query_names,
            vec!["Query 2"],
            "Query 2 should be in removed_query_names."
        );
        assert_eq!(
            diff.edited_query_names,
            vec!["Query 1"],
            "Query 1 should be in edited_query_names."
        );
    }

    /// Confirms the query diff payload is cloned correctly.
    #[test]
    fn report_editor_query_diff_is_clonable() {
        let original = vec![test_query_for_diff("Query 1", "select 1")];
        let current = vec![test_query_for_diff("Query 2", "select 2")];

        let diff = compute_report_editor_query_diff(&original, &current);
        let cloned = diff.clone();

        assert_eq!(diff, cloned, "The cloned diff should equal the original.");
    }

    /// Confirms the query diff payload implements Debug.
    #[test]
    fn report_editor_query_diff_implements_debug() {
        let original = vec![test_query_for_diff("Query 1", "select 1")];
        let current = vec![test_query_for_diff("Query 2", "select 2")];

        let diff = compute_report_editor_query_diff(&original, &current);
        let debug_str = format!("{:?}", diff);

        assert!(
            debug_str.contains("added_query_names"),
            "Debug output should include added_query_names."
        );
        assert!(
            debug_str.contains("removed_query_names"),
            "Debug output should include removed_query_names."
        );
        assert!(
            debug_str.contains("edited_query_names"),
            "Debug output should include edited_query_names."
        );
    }

    /// Confirms the UUID diff keeps added queries in current order.
    #[test]
    fn compute_report_editor_query_diff_by_uuid_preserves_added_order() {
        let original = vec![test_query_for_diff("Query 1", "select 1")];
        let added_one = ReportQuery {
            query_uuid: uuid::Uuid::new_v4(),
            name: "Query 2".to_string(),
            sql_variant: "Generic SQL".to_string(),
            query_text: "select 2".to_string(),
            query_parts: QueryPart::from_query_text("select 2".to_string()),
            connection_name: None,
        };
        let added_two = ReportQuery {
            query_uuid: uuid::Uuid::new_v4(),
            name: "Query 3".to_string(),
            sql_variant: "Generic SQL".to_string(),
            query_text: "select 3".to_string(),
            query_parts: QueryPart::from_query_text("select 3".to_string()),
            connection_name: None,
        };
        let current = vec![original[0].clone(), added_one.clone(), added_two.clone()];

        let diff = compute_report_editor_query_diff_by_uuid(&original, &current);

        assert_eq!(
            diff.added_query_uuids,
            vec![added_one.query_uuid, added_two.query_uuid],
            "Added UUIDs should follow the current slice order."
        );
    }

    /// Confirms the UUID diff keeps removed queries in original order.
    #[test]
    fn compute_report_editor_query_diff_by_uuid_preserves_removed_order() {
        let removed_one = test_query_for_diff("Query 1", "select 1");
        let removed_two = ReportQuery {
            query_uuid: uuid::Uuid::new_v4(),
            name: "Query 2".to_string(),
            sql_variant: "Generic SQL".to_string(),
            query_text: "select 2".to_string(),
            query_parts: QueryPart::from_query_text("select 2".to_string()),
            connection_name: None,
        };
        let original = vec![removed_one.clone(), removed_two.clone()];
        let current = vec![];

        let diff = compute_report_editor_query_diff_by_uuid(&original, &current);

        assert_eq!(
            diff.removed_query_uuids,
            vec![removed_one.query_uuid, removed_two.query_uuid],
            "Removed UUIDs should follow the original slice order."
        );
    }

    /// Confirms the UUID diff keeps edited queries in current order.
    #[test]
    fn compute_report_editor_query_diff_by_uuid_preserves_edited_order() {
        let original_one = test_query_for_diff("Query 1", "select 1");
        let original_two = ReportQuery {
            query_uuid: uuid::Uuid::new_v4(),
            name: "Query 2".to_string(),
            sql_variant: "Generic SQL".to_string(),
            query_text: "select 2".to_string(),
            query_parts: QueryPart::from_query_text("select 2".to_string()),
            connection_name: None,
        };
        let current_one = ReportQuery {
            query_uuid: original_one.query_uuid,
            name: original_one.name.clone(),
            sql_variant: original_one.sql_variant.clone(),
            query_text: "select 1 edited".to_string(),
            query_parts: QueryPart::from_query_text("select 1 edited".to_string()),
            connection_name: None,
        };
        let current_two = ReportQuery {
            query_uuid: original_two.query_uuid,
            name: original_two.name.clone(),
            sql_variant: original_two.sql_variant.clone(),
            query_text: "select 2 edited".to_string(),
            query_parts: QueryPart::from_query_text("select 2 edited".to_string()),
            connection_name: None,
        };
        let original = vec![original_one, original_two];
        let current = vec![current_one.clone(), current_two.clone()];

        let diff = compute_report_editor_query_diff_by_uuid(&original, &current);

        assert_eq!(
            diff.edited_query_uuids,
            vec![current_one.query_uuid, current_two.query_uuid],
            "Edited UUIDs should follow the current slice order."
        );
    }
}
