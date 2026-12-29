//! Report execution shared by automatic scheduling and Run Now.

#[cfg(test)]
#[path = "runner_tests.rs"]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use super::configuration::{JobConfiguration, ScheduledExport};
use crate::query_execution::{
    ApprovedQuery, ConnectionManager, QueryCancellation, ReportExecutionUpdate,
    build_executable_query_for_query,
};
use crate::state::{ConnectionProfile, QueryResult, ReportDefinition};

/// Cancels the run and its currently dispatched query without granting SQL authority.
#[derive(Clone, Default)]
pub(crate) struct RunControl {
    cancelled: Arc<AtomicBool>,
    query: Arc<Mutex<Option<QueryCancellation>>>,
}
impl RunControl {
    /// Requests cancellation even while a backend is connecting or streaming rows.
    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(query) = self.query.lock().expect("Run cancellation mutex").as_ref() {
            query.cancel();
        }
    }
    /// Checks cancellation at query and file-publication boundaries.
    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// One preflighted query and its runtime connection settings, held only in memory.
struct PreparedQuery {
    index: usize,
    profile: ConnectionProfile,
    query: ApprovedQuery,
}

/// Entire report preflighted before opening a single database connection.
pub(crate) struct PreparedRun {
    report: ReportDefinition,
    pub(crate) values: HashMap<String, String>,
    queries: Vec<PreparedQuery>,
    configuration: JobConfiguration,
    snapshot_path: PathBuf,
    filename: String,
    /// How long preparing the run took, for analytics.
    prepare_duration: std::time::Duration,
}

/// Resolves prompts and checks all queries against both saved and actual backend dialects.
pub(crate) fn prepare(
    snapshot_path: &Path,
    configuration: JobConfiguration,
    scheduled_at: i64,
    profiles: &[ConnectionProfile],
) -> Result<PreparedRun, String> {
    let started = std::time::Instant::now();
    let prepared = prepare_run(snapshot_path, configuration, scheduled_at, profiles);
    let duration = started.elapsed();
    match prepared {
        Ok(mut prepared) => {
            prepared.prepare_duration = duration;
            Ok(prepared)
        }
        Err(error) => {
            // A run that fails here never gets to `execute`, so it is told of here.
            crate::analytics::track(
                "schedule_run_finished",
                serde_json::json!({
                    "source": "scheduled",
                    "result": "failed",
                    "stage": "prepare",
                    "duration_ms": crate::analytics::millis(duration),
                    "prepare_ms": crate::analytics::millis(duration),
                }),
            );
            Err(error)
        }
    }
}

/// Does the work of [`prepare`].
fn prepare_run(
    snapshot_path: &Path,
    configuration: JobConfiguration,
    scheduled_at: i64,
    profiles: &[ConnectionProfile],
) -> Result<PreparedRun, String> {
    configuration.validate()?;
    let mut report = crate::report_storage::import_report(snapshot_path)?;
    report.queries = report.queries_for_storage();
    apply_schema_override(&mut report, configuration.schema.as_deref(), profiles)?;
    let validation = crate::prompt_validation::validate_report_prompts(&report);
    if let Some(blocker) =
        crate::prompt_validation::validate_prompt_references(&report, &validation)
    {
        return Err(blocker.message());
    }
    let values = crate::ui::blueprint::prompt_dialog::scheduled_values::resolve(
        &crate::app::used_prompts(&report),
        &configuration.prompts,
        scheduled_at,
    )?;
    let filename = configuration.output.prepare(&report, scheduled_at)?;
    let mut queries = Vec::new();
    for (index, query) in report.queries.iter().enumerate() {
        let name = query
            .connection_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .or(report.connection_name.as_deref())
            .ok_or_else(|| format!("Query {} has no selected connection.", query.name))?;
        let profile = profiles
            .iter()
            .find(|profile| profile.name == name)
            .ok_or_else(|| format!("Connection {name} no longer exists."))?;
        let executable = build_executable_query_for_query(&report, query, &values);
        if !crate::ui::sql_execution_review_reasons(&query.sql_variant, &executable.sql).is_empty()
        {
            return Err(format!(
                "Query {} did not pass the SQL safety check. No queries were run.",
                query.name
            ));
        }
        let dialect = crate::query_execution::target_sql_dialect(profile).ok_or_else(|| {
            format!("Cannot establish the SQL safety dialect for connection {name}.")
        })?;
        let approved = ApprovedQuery::read_only(executable, dialect)
            .map_err(|error| format!("Query {}: {error} No queries were run.", query.name))?;
        queries.push(PreparedQuery {
            index,
            profile: profile.clone(),
            query: approved,
        });
    }
    if queries.is_empty() {
        return Err("The frozen report contains no queries.".into());
    }
    Ok(PreparedRun {
        report,
        values,
        queries,
        configuration,
        snapshot_path: snapshot_path.to_path_buf(),
        filename,
        prepare_duration: std::time::Duration::ZERO,
    })
}

/// Resolves an explicit schema only from the current primary managed connection's enabled schemas.
pub(crate) fn apply_schema_override(
    report: &mut ReportDefinition,
    schema: Option<&str>,
    profiles: &[ConnectionProfile],
) -> Result<(), String> {
    let Some(schema) = schema else { return Ok(()) };
    let name = report
        .connection_name
        .as_deref()
        .filter(|name| !name.is_empty())
        .or_else(|| {
            report
                .queries
                .first()
                .and_then(|query| query.connection_name.as_deref())
        });
    let profile = profiles
        .iter()
        .find(|profile| Some(profile.name.as_str()) == name)
        .ok_or("The report connection no longer exists. Set Run Options again.")?;
    if !profile.supports_schemas
        || !profile
            .schemas
            .iter()
            .any(|entry| entry.enabled && entry.name == schema)
    {
        return Err(format!(
            "Schema {schema} is no longer available for connection {}. Set Run Options again.",
            profile.name
        ));
    }
    report.selected_schema = Some(schema.to_owned());
    Ok(())
}

/// Releases connection workers on every success, failure, or cancellation path.
struct JobConnections(ConnectionManager);
impl Drop for JobConnections {
    /// Scheduled ownership ends when the run finishes, independently of open GUI reports.
    fn drop(&mut self) {
        self.0.retain_report_connections(&Default::default());
    }
}

/// Runs preflighted requests through the existing managed connection/authentication path.
pub(crate) fn execute(prepared: PreparedRun, control: RunControl) -> Result<Vec<PathBuf>, String> {
    let started = std::time::Instant::now();
    let query_count = prepared.queries.len();
    let prepare = prepared.prepare_duration;
    let mut steps = RunSteps::default();
    let result = execute_prepared(prepared, control, &mut steps);
    crate::analytics::track(
        "schedule_run_finished",
        serde_json::json!({
            "source": "scheduled",
            "result": match &result {
                Ok(_) => "ok",
                Err(message) if message == "Run cancelled." => "cancelled",
                Err(_) => "failed",
            },
            "duration_ms": crate::analytics::millis(started.elapsed() + prepare),
            "prepare_ms": crate::analytics::millis(prepare),
            "queries_ms": crate::analytics::millis(steps.queries.iter().map(|query| query.duration).sum()),
            "query_durations_ms": steps.queries.iter().map(|query| crate::analytics::millis(query.duration)).collect::<Vec<_>>(),
            "query_row_counts": steps.queries.iter().map(|query| query.rows).collect::<Vec<_>>(),
            "output_ms": steps.output.map(crate::analytics::millis),
            "query_count": query_count,
            "file_count": result.as_ref().map_or(0, Vec::len),
            "stage": if result.is_ok() { "done" } else { steps.stage() },
        }),
    );
    result
}

/// How long each step of a run took, as far as the run got.
#[derive(Default)]
struct RunSteps {
    /// Each query that was run to its end.
    queries: Vec<QueryStep>,
    /// Writing the output files, if the run got that far.
    output: Option<std::time::Duration>,
    /// All queries were run.
    queries_done: bool,
}

/// One query of a run.
struct QueryStep {
    duration: std::time::Duration,
    rows: usize,
}

impl RunSteps {
    /// Where a run that failed was when it did.
    fn stage(&self) -> &'static str {
        if self.queries_done { "output" } else { "queries" }
    }
}

/// Does the work of [`execute`].
fn execute_prepared(prepared: PreparedRun, control: RunControl, steps: &mut RunSteps) -> Result<Vec<PathBuf>, String> {
    let PreparedRun {
        report,
        values: _,
        queries,
        configuration,
        snapshot_path,
        filename,
        prepare_duration: _,
    } = prepared;
    let connections = JobConnections(ConnectionManager::default());
    let profiles: Vec<_> = queries.iter().map(|query| query.profile.clone()).collect();
    let mut results: Vec<Option<Arc<QueryResult>>> = vec![None; report.queries.len()];
    for prepared in queries {
        let query_started = std::time::Instant::now();
        if control.is_cancelled() {
            return Err("Run cancelled.".into());
        }
        *control.query.lock().expect("Run cancellation mutex") =
            Some(prepared.query.cancellation_handle());
        // Cancellation can race installation of the current query handle.
        if control.is_cancelled() {
            control.cancel();
            return Err("Run cancelled.".into());
        }
        let receiver = connections.0.enqueue_report_execution(
            0,
            0,
            prepared.profile.name.clone(),
            prepared.index,
            prepared.profile,
            prepared.query,
        );
        let mut result = QueryResult {
            columns: Vec::new(),
            rows: Vec::new().into(),
            row_count: 0,
        };
        loop {
            if control.is_cancelled() {
                return Err("Run cancelled.".into());
            }
            let event = match receiver.recv_timeout(Duration::from_millis(100)) {
                Ok(event) => event,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => {
                    crate::crash_reporting::report("scheduler.query_worker_stopped", "disconnected");
                    return Err("Query worker stopped before returning results.".into());
                }
            };
            match event.update {
                ReportExecutionUpdate::Started { columns } => {
                    result = QueryResult::started(columns)
                }
                ReportExecutionUpdate::RowsChunk { rows, rows_read } => {
                    result.push_chunk(rows, rows_read)
                }
                ReportExecutionUpdate::Succeeded { row_count, .. } => {
                    result.row_count = row_count;
                    break;
                }
                ReportExecutionUpdate::Failed { message, .. } => return Err(message),
                ReportExecutionUpdate::QueryCancelled => return Err("Run cancelled.".into()),
                _ => (),
            }
        }
        steps.queries.push(QueryStep { duration: query_started.elapsed(), rows: result.row_count });
        results[prepared.index] = Some(Arc::new(result.finish()));
        *control.query.lock().expect("Run cancellation mutex") = None;
    }
    if control.is_cancelled() {
        return Err("Run cancelled.".into());
    }
    steps.queries_done = true;
    let output_started = std::time::Instant::now();
    let written = configuration.output.execute(
        &filename,
        &report,
        &profiles,
        &results,
        &snapshot_path,
        &control,
    );
    steps.output = Some(output_started.elapsed());
    written
}
