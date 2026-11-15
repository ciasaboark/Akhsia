/// Identifies one action button that can be shown on an execution error card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ExecutionErrorAction {
    /// Reopen the query editor for the active report.
    EditQuery,
    /// Open the prompt manager for the active report.
    ManagePrompts,
    /// Open the connection manager for the active connection.
    ManageConnections,
    /// Retry the active report execution.
    Retry,
}

/// A cause of a failed fetch that the error itself identifies, without reading its text.
///
/// It is set only where the cause is known from a structured source: an ODBC SQLSTATE class, or
/// whether a SQLite database file exists. An error with no such source has no kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FailureKind {
    /// The database could not be reached, or the connection dropped or timed out.
    Network,
    /// The connection's database file does not exist.
    DatabaseFileMissing,
}

/// Tracks the runtime execution status of an open report.
#[derive(Clone, Debug)]
pub(crate) enum ExecutionState {
    /// No query is currently running and no execution has completed this session.
    Idle,
    /// A query is actively running for the report.
    Running {
        /// Short overlay headline shown to the user while work is in progress.
        headline: String,
        /// Detailed status text describing the current execution step.
        detail: String,
    },
    /// The last execution completed successfully.
    Succeeded {
        /// Number of rows returned by the successful execution.
        row_count: usize,
        /// Total duration of the execution in milliseconds.
        duration_ms: u64,
    },
    /// The last execution failed and returned an error.
    Failed {
        /// Short overlay headline shown alongside the failure details.
        headline: String,
        /// User-facing error message for the failed execution.
        message: String,
        /// Action buttons that should be shown on the error card.
        actions: Vec<ExecutionErrorAction>,
        /// What the failure is known to be, when its source says so.
        kind: Option<FailureKind>,
    },
}

impl ExecutionState {
    /// Returns whether the workspace should show an execution overlay.
    pub(crate) fn shows_overlay(&self) -> bool {
        matches!(self, Self::Running { .. } | Self::Failed { .. })
    }
}
