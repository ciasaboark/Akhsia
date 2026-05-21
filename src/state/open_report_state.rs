use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use super::{ExecutionState, QueryResult, ReportDefinition, ReportPreview};
use crate::prompt_validation::PromptValidationStatus;

/// Default runtime zoom applied when an open report has not been adjusted.
pub(crate) const DEFAULT_RUNTIME_ZOOM_PERCENT: f64 = 100.0;

/// Stores the runtime state for one report currently opened in the application.
#[derive(Clone, Debug)]
pub(crate) struct OpenReportState {
    /// Stable in-memory identifier used to refer to the loaded report.
    pub(crate) id: u64,
    /// The persisted report definition currently being edited or viewed.
    pub(crate) report: ReportDefinition,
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
    /// Stores the current query results returned during this application session.
    pub(crate) current_result: Option<Arc<QueryResult>>,
    /// Stores the unsaved table/page zoom for this application session.
    pub(crate) runtime_zoom_percent: f64,
    /// Records when the current result set was last fetched successfully.
    pub(crate) last_refreshed_at: Option<SystemTime>,
    /// Tracks the runtime execution status of the report query.
    pub(crate) execution_state: ExecutionState,
    /// Stores the latest captured screenshot-like preview for this open report.
    pub(crate) preview: Option<ReportPreview>,
    /// Stores runtime prompt values entered during this application session.
    pub(crate) prompt_values: HashMap<String, String>,
    /// Stores runtime prompt validation state keyed by variable name.
    pub(crate) prompt_validation: HashMap<String, PromptValidationStatus>,
}

impl OpenReportState {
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

    /// Returns the current runtime zoom clamped into the supported range.
    pub(crate) fn normalized_runtime_zoom_percent(&self) -> f64 {
        if !self.runtime_zoom_percent.is_finite() {
            return DEFAULT_RUNTIME_ZOOM_PERCENT;
        }

        self.runtime_zoom_percent.clamp(5.0, 500.0)
    }
}
