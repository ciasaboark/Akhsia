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
    },
}

impl ExecutionState {
    /// Returns whether the workspace should show an execution overlay.
    pub(crate) fn shows_overlay(&self) -> bool {
        matches!(self, Self::Running { .. } | Self::Failed { .. })
    }
}
