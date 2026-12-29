use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use super::{
    EditHistory, ExecutionState, QueryPageSetReconciliationResultV1, QueryResult, ReportDefinition,
    ReportEdit, ReportSelection,
};
use crate::prompt_validation::PromptValidationStatus;
use crate::query_execution::{ExecutableQuery, QueryExecutionBatchViewModelV1};

/// Default runtime zoom applied when an open report has not been adjusted.
pub(crate) const DEFAULT_RUNTIME_ZOOM_PERCENT: f64 = 100.0;

/// Everything that decides what a query returns, apart from the data itself. A result whose inputs are still the current
/// ones does not have to be fetched again when the report is edited.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct QueryRunInputs {
    /// The final SQL and its parameters, with the schema and the prompt answers filled in.
    pub(crate) query: ExecutableQuery,
    /// The SQL dialect of the query.
    pub(crate) sql_variant: String,
    /// Identifies the database, or nothing when the connection is not defined.
    pub(crate) target: Option<String>,
}

/// Stores runtime state for one named query tab within an open report.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct OpenReportQueryState {
    /// Query index in the report definition at the time this state was created.
    pub(crate) query_index: usize,
    /// The query this state belongs to. A report from an old file has one query without an identifier.
    pub(crate) query_uuid: Option<uuid::Uuid>,
    /// What the current result was fetched with.
    pub(crate) result_inputs: Option<Arc<QueryRunInputs>>,
    /// What the query was last asked to run with, until that run succeeds. It stays when the run fails or is cancelled.
    pub(crate) unfinished_inputs: Option<Arc<QueryRunInputs>>,
    /// When the current result was fetched.
    pub(crate) last_refreshed_at: Option<SystemTime>,
    /// Current result set for this query tab during this application session.
    pub(crate) current_result: Option<Arc<QueryResult>>,
    /// Query-local execution state reserved for per-tab scheduling.
    pub(crate) execution_state: ExecutionState,
    /// Query-local table selection used once result tabs are rendered independently.
    pub(crate) selection: Vec<ReportSelection>,
}

impl OpenReportQueryState {
    /// Creates empty runtime state for one report query.
    fn new(query_index: usize, query_uuid: Option<uuid::Uuid>) -> Self {
        Self {
            query_index,
            query_uuid,
            result_inputs: None,
            unfinished_inputs: None,
            last_refreshed_at: None,
            current_result: None,
            execution_state: ExecutionState::Idle,
            selection: Vec::new(),
        }
    }

    /// Notes that the query is about to run with these inputs.
    pub(crate) fn begin_run(&mut self, inputs: QueryRunInputs) {
        self.unfinished_inputs = Some(Arc::new(inputs));
    }

    /// Stores the result of the run that was begun last.
    pub(crate) fn finish_run(&mut self, result: Arc<QueryResult>) {
        self.current_result = Some(result);
        self.result_inputs = self.unfinished_inputs.take();
        self.last_refreshed_at = Some(SystemTime::now());
    }

    /// Returns whether the query has to run to have a result for `inputs`.
    pub(crate) fn needs_run(&self, inputs: &QueryRunInputs) -> bool {
        self.current_result.is_none()
            || self.unfinished_inputs.is_some()
            // Without a known database there is no telling whether the result still belongs to it.
            || inputs.target.is_none()
            || self.result_inputs.as_deref() != Some(inputs)
    }
}

/// Where a report stands in getting its data on screen.
///
/// The "no data" card is shown only once the user has backed out, so a report that is on its way
/// to showing data (being checked, asking for prompts, fetching) never flashes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DataLoadStage {
    /// The report was just loaded and nothing has been decided yet.
    #[default]
    NotStarted,
    /// Checking whether prompt values are needed and whether anything blocks the run.
    Checking,
    /// The prompt dialog is open.
    PromptShowing,
    /// A fetch has been started.
    Fetching,
    /// The prompt was closed without running, or the fetch was cancelled, and there is no data.
    BackedOut,
}

/// Stores the runtime state for one report currently opened in the application.
#[derive(Clone, Debug)]
pub(crate) struct OpenReportState {
    /// Stable in-memory identifier used to refer to the loaded report.
    pub(crate) id: u64,
    /// Counts the changes made from outside the report's view, which has to be rebuilt to show them.
    pub(crate) outside_revision: u64,
    /// The persisted report definition currently being edited or viewed.
    pub(crate) report: ReportDefinition,
    /// The switch number at which the report was last viewed, from the app state's count; 0 when it was not viewed yet.
    pub(crate) last_viewed: u64,
    /// Tracks the currently selected connection name for this open report session.
    pub(crate) active_connection_name: Option<String>,
    /// Tracks the schema selected for the reserved schema query token.
    pub(crate) active_schema_name: Option<String>,
    /// Tracks the most recent in-flight execution token for stale-result filtering.
    pub(crate) active_execution_token: Option<u64>,
    /// Tracks the known on-disk file path when the report has been saved before.
    pub(crate) file_path: Option<PathBuf>,
    /// Indicates whether the open report has unsaved in-memory changes.
    pub(crate) dirty: bool,
    /// Tracks unsaved changes made outside the active view's undo/redo history.
    model_dirty: bool,
    /// Tracks whether the active view history is away from its saved revision.
    view_history_dirty: bool,
    /// Active query tab index within the table/page report view.
    pub(crate) active_query_index: usize,
    /// Runtime state for each named query in report order.
    pub(crate) query_states: Vec<OpenReportQueryState>,
    /// Stores the unsaved table/page zoom for this application session.
    pub(crate) runtime_zoom_percent: f64,
    /// Tracks the runtime execution status of the report query.
    pub(crate) execution_state: ExecutionState,
    /// Tracks how far the report has got in showing its data.
    pub(crate) data_load_stage: DataLoadStage,
    /// Stores runtime prompt values entered during this application session.
    pub(crate) prompt_values: HashMap<String, String>,
    /// Stores runtime prompt validation state keyed by variable name.
    pub(crate) prompt_validation: HashMap<String, PromptValidationStatus>,
    /// Stores in-memory undo/redo entries for edits made during this session.
    #[allow(dead_code)]
    pub(crate) edit_history: EditHistory<ReportEdit>,
    /// Mirrors whether the active report view currently has an undoable edit.
    pub(crate) can_undo: bool,
    /// Mirrors whether the active report view currently has a redoable edit.
    pub(crate) can_redo: bool,
    /// Stores the result of the last page-set reconciliation for debugging/testing.
    pub(crate) query_page_set_reconciliation_result: Option<QueryPageSetReconciliationResultV1>,
    /// Stores the batch view model while a multi-query execution is running.
    pub(crate) query_execution_batch_state: Option<QueryExecutionBatchViewModelV1>,
}

impl OpenReportState {
    /// Builds an open-report state with query runtime slots initialized.
    pub(crate) fn new(
        id: u64,
        report: ReportDefinition,
        active_connection_name: Option<String>,
        active_schema_name: Option<String>,
        file_path: Option<PathBuf>,
        dirty: bool,
        prompt_validation: HashMap<String, PromptValidationStatus>,
    ) -> Self {
        let query_states = Self::initial_query_states(&report);
        Self {
            id,
            last_viewed: 0,
            report,
            active_connection_name,
            active_schema_name,
            active_execution_token: None,
            file_path,
            dirty,
            model_dirty: dirty,
            outside_revision: 0,
            view_history_dirty: false,
            active_query_index: 0,
            query_states,
            runtime_zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            execution_state: ExecutionState::Idle,
            data_load_stage: DataLoadStage::NotStarted,
            prompt_values: HashMap::new(),
            prompt_validation,
            edit_history: EditHistory::default(),
            can_undo: false,
            can_redo: false,
            query_page_set_reconciliation_result: None,
            query_execution_batch_state: None,
        }
    }

    /// Returns the display title used by shell widgets.
    pub(crate) fn title(&self) -> &str {
        self.report.title.as_str()
    }

    /// Returns the connection name currently selected for this report session.
    pub(crate) fn active_connection_name(&self) -> Option<&str> {
        self.active_connection_name.as_deref()
    }

    /// Returns whether the report already has a concrete file path on disk.
    pub(crate) fn has_known_file_path(&self) -> bool {
        self.file_path.is_some()
    }

    /// Returns the known on-disk path when the report has already been saved.
    pub(crate) fn file_path(&self) -> Option<&Path> {
        self.file_path.as_deref()
    }

    /// Returns the filename that should be proposed in Save As dialogs.
    pub(crate) fn suggested_file_name(&self) -> String {
        if let Some(file_name) = self
            .file_path()
            .and_then(|path| path.file_name())
            .and_then(|value| value.to_str())
        {
            return file_name.to_string();
        }

        format!("{}.akh", self.report.title)
    }

    /// Stores a page layout changed from the page set list and marks the report as having unsaved
    /// changes. Those changes (a name, size, orientation, units, margins, order, a new or deleted
    /// page set) are not in the page editor's undo history, so nothing else would mark them.
    pub(crate) fn apply_page_set_edit(&mut self, page_layout: crate::state::PageLayoutV1) {
        self.set_page_layout_from_view(page_layout);
        self.mark_model_dirty();
    }

    /// Stores a page layout that the page-layout view put together from its page sets. The view leaves out which page set
    /// the report was saved with, so that is kept.
    pub(crate) fn set_page_layout_from_view(&mut self, mut page_layout: crate::state::PageLayoutV1) {
        page_layout.last_page_set_id = self.report.page_layout.take().and_then(|layout| layout.last_page_set_id);
        self.report.page_layout = Some(page_layout);
    }

    /// Marks the report dirty for a model edit that is not currently undoable.
    pub(crate) fn mark_model_dirty(&mut self) {
        self.model_dirty = true;
        self.refresh_dirty_flag();
    }

    /// Updates dirty state reported by the active undo/redo history.
    pub(crate) fn set_view_history_dirty(&mut self, is_dirty: bool) {
        self.view_history_dirty = is_dirty;
        self.refresh_dirty_flag();
    }

    /// Marks all current report state as saved after a successful write.
    pub(crate) fn mark_saved(&mut self) {
        self.model_dirty = false;
        self.view_history_dirty = false;
        self.edit_history.mark_saved();
        self.refresh_dirty_flag();
    }

    /// Recomputes the public dirty flag from its independent sources.
    fn refresh_dirty_flag(&mut self) {
        self.dirty = self.model_dirty || self.view_history_dirty || self.edit_history.is_dirty();
    }

    /// Returns the current runtime zoom clamped into the supported range.
    pub(crate) fn normalized_runtime_zoom_percent(&self) -> f64 {
        if !self.runtime_zoom_percent.is_finite() {
            return DEFAULT_RUNTIME_ZOOM_PERCENT;
        }

        self.runtime_zoom_percent.clamp(5.0, 500.0)
    }

    /// Returns the current result for the active query tab.
    pub(crate) fn active_query_result(&self) -> Option<&Arc<QueryResult>> {
        self.query_states
            .get(self.active_query_index)
            .and_then(|query_state| query_state.current_result.as_ref())
    }

    /// Returns when the active query tab's result was fetched.
    pub(crate) fn active_query_refreshed_at(&self) -> Option<SystemTime> {
        self.query_states
            .get(self.active_query_index)
            .and_then(|query_state| query_state.last_refreshed_at)
    }

    /// Replaces the result of the active query tab with a copy of itself.
    pub(crate) fn set_active_query_result(&mut self, result: Arc<QueryResult>) {
        if let Some(query_state) = self.query_states.get_mut(self.active_query_index) {
            query_state.current_result = Some(result);
        }
    }

    /// Replaces the active query result so recycled GTK cells re-bind selection state.
    pub(crate) fn replace_active_query_result_for_rebind(&mut self) -> Option<()> {
        let query_result = self.active_query_result()?.clone();
        let next_result = Arc::new((*query_result).clone());
        self.set_active_query_result(next_result);
        Some(())
    }

    /// Brings the runtime slots in line with the report's queries after those were added, removed, reordered or edited.
    /// Each query keeps its own result and selection wherever it has moved to, and the active tab stays with its query.
    pub(crate) fn sync_query_states_to_report(&mut self) {
        let active_uuid = self.query_states.get(self.active_query_index).and_then(|state| state.query_uuid);
        let mut previous = std::mem::take(&mut self.query_states);
        self.query_states = Self::initial_query_states(&self.report);
        for slot in &mut self.query_states {
            // A query without an identifier was the report's only one, and has become the first now that it has one.
            let found = previous
                .iter()
                .position(|state| state.query_uuid == slot.query_uuid)
                .or_else(|| previous.iter().position(|state| slot.query_index == 0 && state.query_uuid.is_none()));
            if let Some(found) = found {
                let (query_index, query_uuid) = (slot.query_index, slot.query_uuid);
                *slot = OpenReportQueryState { query_index, query_uuid, ..previous.remove(found) };
            }
        }
        if let Some(index) = active_uuid.and_then(|uuid| self.query_states.iter().position(|state| state.query_uuid == Some(uuid))) {
            self.active_query_index = index;
        }
        self.ensure_active_query_index_is_valid();
    }

    /// Resets stale active query indices to the first query tab.
    pub(crate) fn ensure_active_query_index_is_valid(&mut self) {
        let desired_len = self.query_states.len();
        if desired_len == 0 || self.active_query_index >= desired_len {
            self.active_query_index = 0;
        }
    }

    /// Returns initialized query runtime slots for the supplied report definition.
    fn initial_query_states(report: &ReportDefinition) -> Vec<OpenReportQueryState> {
        (0..Self::query_count_for_report(report))
            .map(|index| OpenReportQueryState::new(index, report.queries.get(index).map(|query| query.query_uuid)))
            .collect()
    }

    /// Returns the number of query runtime slots required by one report.
    fn query_count_for_report(report: &ReportDefinition) -> usize {
        report.queries.len().max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_RUNTIME_ZOOM_PERCENT, OpenReportState};
    use crate::state::{
        QueryPart, ReportAssetsV1, ReportAttachmentsV1, ReportDefinition, ReportLayout, ReportQuery,
    };
    use std::collections::HashMap;

    /// Builds a report definition with the requested number of named queries.
    fn report_with_query_count(query_count: usize) -> ReportDefinition {
        let queries = (0..query_count)
            .map(|index| ReportQuery {
                query_uuid: ReportQuery::new_uuid(),
                name: format!("Query {}", index + 1),
                sql_variant: String::from("Generic SQL"),
                query_text: format!("select {index}"),
                query_parts: QueryPart::from_query_text(format!("select {index}")),
                connection_name: None,
            })
            .collect();

        ReportDefinition {
            title: String::from("Runtime Test"),
            description: None,
            author: None,
            sql_variant: String::from("Generic SQL"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries,
            selected_schema: None,
            layout: ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: DEFAULT_RUNTIME_ZOOM_PERCENT,
            prompts: Vec::new(),
        }
    }

    /// Checks that switching to a different report records when each report was last viewed, and that showing the report
    /// already shown is not a switch.
    #[test]
    fn switching_reports_records_when_each_was_last_viewed() {
        let mut app = crate::state::AppState::default();
        app.loaded_reports.push(OpenReportState::new(1, report_with_query_count(1), None, None, None, false, HashMap::new()));
        app.loaded_reports.push(OpenReportState::new(2, report_with_query_count(1), None, None, None, false, HashMap::new()));

        app.show_report(1);
        app.show_report(2);
        app.show_report(1);
        app.show_report(1);

        let viewed = |id: u64| app.loaded_reports.iter().find(|report| report.id == id).map(|report| report.last_viewed).unwrap_or_default();
        assert!(viewed(1) > viewed(2), "report 1 was viewed last");
        assert_eq!(app.view_clock, 3, "the repeat of report 1 is not a switch");
    }

    /// Checks that opening a multi-query report creates one runtime slot per query.
    #[test]
    fn open_report_state_initializes_runtime_state_for_each_query() {
        /*
         * The table layout cannot safely grow per-query tabs later if the open
         * report only has one global result slot. Initialize the runtime state
         * in report-query order as soon as the report enters memory.
         */
        let report = report_with_query_count(3);
        let state = OpenReportState::new(1, report, None, None, None, false, HashMap::new());

        assert_eq!(
            state.query_states.len(),
            3,
            "Each saved query should have a matching runtime slot."
        );
        assert_eq!(
            state.active_query_index, 0,
            "Newly opened reports should start on the first query tab."
        );
    }

    /// Checks that legacy reports still receive one runtime slot.
    #[test]
    fn open_report_state_initializes_one_runtime_state_for_legacy_query_fields() {
        /*
         * Legacy reports upgraded in memory can briefly have empty query lists
         * during compatibility paths. The runtime still needs one slot so the
         * existing table renderer can display the legacy result.
         */
        let report = report_with_query_count(0);
        let state = OpenReportState::new(1, report, None, None, None, false, HashMap::new());

        assert_eq!(
            state.query_states.len(),
            1,
            "Compatibility reports with no query list should still allocate one runtime query state."
        );
    }

    /// Checks that runtime slots can be resized after query edits.
    #[test]
    fn open_report_state_syncs_query_states_after_query_list_changes() {
        /*
         * The report editor can add, delete, or reorder queries before the
         * workspace is rebuilt. Syncing the runtime slots keeps indices valid
         * and prevents stale active-tab indices after deleting the last tab.
         */
        let report = report_with_query_count(3);
        let mut state = OpenReportState::new(1, report, None, None, None, false, HashMap::new());
        state.active_query_index = 2;
        state.report.queries.truncate(1);

        state.sync_query_states_to_report();

        assert_eq!(
            state.query_states.len(),
            1,
            "Runtime query state should shrink when query definitions are deleted."
        );
        assert_eq!(
            state.active_query_index, 0,
            "The active query index should reset when it no longer points at an existing query."
        );
    }

    /// Checks that results, and the tab being viewed, stay with their query when queries are reordered and removed.
    #[test]
    fn results_and_the_active_tab_follow_their_query() {
        let mut state = OpenReportState::new(1, report_with_query_count(3), None, None, None, false, HashMap::new());
        for (index, slot) in state.query_states.iter_mut().enumerate() {
            slot.finish_run(std::sync::Arc::new(crate::state::QueryResult { columns: Vec::new(), rows: Vec::new().into(), row_count: index }));
        }
        let rows = |state: &OpenReportState| -> Vec<Option<usize>> {
            state.query_states.iter().map(|slot| slot.current_result.as_ref().map(|result| result.row_count)).collect()
        };
        state.active_query_index = 2;

        state.report.queries.reverse();
        state.sync_query_states_to_report();
        assert_eq!(rows(&state), [Some(2), Some(1), Some(0)]);
        assert_eq!(state.active_query_index, 0);

        state.report.queries.remove(1);
        state.report.queries.insert(0, report_with_query_count(1).queries.remove(0));
        state.sync_query_states_to_report();
        assert_eq!(rows(&state), [None, Some(2), Some(0)], "a new query starts without a result");
        assert_eq!(state.active_query_index, 1);
        assert_eq!(state.query_states.iter().map(|slot| slot.query_index).collect::<Vec<_>>(), [0, 1, 2]);
    }

    /// Checks that the one query of a report from an old file keeps its result when it is given an identifier.
    #[test]
    fn a_legacy_query_keeps_its_result_when_it_gets_an_identifier() {
        let mut state = OpenReportState::new(1, report_with_query_count(0), None, None, None, false, HashMap::new());
        state.query_states[0].current_result = Some(std::sync::Arc::new(crate::state::QueryResult { columns: Vec::new(), rows: Vec::new().into(), row_count: 7 }));
        state.report.queries = state.report.queries_for_storage();
        state.sync_query_states_to_report();
        assert_eq!(state.active_query_result().map(|result| result.row_count), Some(7));
        assert_eq!(state.query_states[0].query_uuid, Some(state.report.queries[0].query_uuid));
    }

    /// Checks that stale active query indices are normalized defensively.
    #[test]
    fn open_report_state_resets_invalid_active_query_index_to_first_query() {
        /*
         * The active query index is not currently persisted, but it likely will
         * be once query tabs become richer. A malformed or future .akh file
         * should not be able to leave the workspace pointing past the query
         * runtime slots.
         */
        let report = report_with_query_count(2);
        let mut state = OpenReportState::new(1, report, None, None, None, false, HashMap::new());
        state.active_query_index = 99;

        state.ensure_active_query_index_is_valid();

        assert_eq!(
            state.active_query_index, 0,
            "Invalid active query indices should be reset to the first query tab."
        );
    }

    /// Checks that view-history dirty state follows the saved revision.
    #[test]
    fn open_report_state_tracks_view_history_dirty_relative_to_last_save() {
        let report = report_with_query_count(1);
        let mut state = OpenReportState::new(1, report, None, None, None, false, HashMap::new());

        /*
         * This mirrors the user-visible flow: open clean, edit dirty, save
         * clean, undo back to the opened content dirty again, then save that
         * reverted state as the new clean baseline.
         */
        assert!(!state.dirty);

        state.set_view_history_dirty(true);
        assert!(state.dirty);

        state.mark_saved();
        assert!(!state.dirty);

        state.set_view_history_dirty(true);
        assert!(state.dirty);

        state.mark_saved();
        assert!(!state.dirty);
    }

    /// Checks that model dirty state is not cleared by a clean view history update.
    #[test]
    fn open_report_state_combines_model_and_view_history_dirty_sources() {
        let report = report_with_query_count(1);
        let mut state = OpenReportState::new(1, report, None, None, None, false, HashMap::new());

        /*
         * Query edits and prompt edits are not currently routed through the
         * page-editor history. A later clean page-history notification must not
         * accidentally hide those unsaved model changes from the window title
         * or close prompt.
         */
        state.mark_model_dirty();
        state.set_view_history_dirty(false);

        assert!(
            state.dirty,
            "A clean view history should not clear unrelated unsaved model edits."
        );
    }

    /// A change made from the page set list is an unsaved change, and a clean editor history, which
    /// the page editor reports when it opens, does not hide it.
    #[test]
    fn a_page_set_list_edit_marks_the_report_dirty_until_it_is_saved() {
        let report = report_with_query_count(1);
        let mut state = OpenReportState::new(1, report, None, None, None, false, HashMap::new());
        assert!(!state.dirty);

        let mut layout = crate::state::PageLayoutV1::default();
        layout.page_definitions = vec![crate::state::PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Renamed".to_string(),
        )];
        state.apply_page_set_edit(layout.clone());

        assert!(state.dirty, "renaming or resizing a page set is an unsaved change");
        assert_eq!(state.report.page_layout, Some(layout));

        state.set_view_history_dirty(false);
        assert!(state.dirty, "opening the editor later does not hide it");

        state.mark_saved();
        assert!(!state.dirty);
    }
}
