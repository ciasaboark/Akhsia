//! Durable occurrence reconciliation, run auditing, recovery, and history retention.

#[cfg(test)]
#[path = "runs_tests.rs"]
mod tests;

use super::{ApplicationDatabase, jobs::Model};
use crate::scheduler::{
    QueuePriority, configuration::JobConfiguration, recurrence::missed_occurrences,
};
use sea_orm::{ConnectionTrait, DbBackend, FromQueryResult, Statement, TransactionTrait};

/// Immutable occurrence input plus the current persisted lifecycle/audit fields.
#[derive(Clone, Debug, PartialEq, FromQueryResult)]
pub(crate) struct RunRecord {
    pub(crate) id: String,
    pub(crate) job_id: String,
    pub(crate) job_name: String,
    pub(crate) report_title: Option<String>,
    pub(crate) source_filename: Option<String>,
    pub(crate) revision: i64,
    pub(crate) scheduled_at: i64,
    pub(crate) status: String,
    pub(crate) snapshot_id: Option<String>,
    pub(crate) configuration_json: Option<String>,
    /// Actual queue insertion time, distinct from the scheduled occurrence.
    pub(crate) enqueued_at: Option<i64>,
    pub(crate) started_at: Option<i64>,
    pub(crate) finished_at: Option<i64>,
    pub(crate) prompt_values_json: Option<String>,
    pub(crate) outputs_json: Option<String>,
    pub(crate) result: Option<String>,
}

impl ApplicationDatabase {
    /// Enqueues a bounded backlog and advances its checkpoint in the same transaction.
    pub(crate) async fn reconcile_job(
        &mut self,
        job: &Model,
        now: i64,
        catch_up: bool,
    ) -> Result<usize, String> {
        if !job.enabled {
            return Ok(0);
        }
        let configuration: JobConfiguration =
            serde_json::from_str(&job.configuration_json).map_err(|e| e.to_string())?;
        configuration.validate()?;
        // Completion time is audit data: a slow or manual run can finish after a
        // different occurrence became due. Only reconciliation covers that interval.
        let since = job.last_enabled_at.ok_or("Enabled schedule has no enable timestamp")?
            .max(job.checkpoint_at.unwrap_or(i64::MIN));
        let catch_up = catch_up || now.saturating_sub(since) > 10;
        if now <= since {
            return Ok(0);
        }
        let transaction = self.connection.begin().await.map_err(|e| e.to_string())?;
        let queued = transaction.query_one_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "SELECT COUNT(*) AS count FROM scheduled_runs WHERE job_id = ? AND priority = 0 AND status IN ('queued','running')",
            [job.id.clone().into()],
        )).await.map_err(|e| e.to_string())?.ok_or("Missing backlog count")?;
        let count: i64 = queued.try_get("", "count").map_err(|e| e.to_string())?;
        let available = if catch_up {
            crate::scheduler::MAX_MISSED_OCCURRENCES.saturating_sub(count.max(0) as usize)
        } else {
            crate::scheduler::MAX_MISSED_OCCURRENCES
        };
        let occurrences = missed_occurrences(
            &configuration.schedule,
            since,
            now,
            configuration.missed,
            Some(crate::scheduler::configuration::CatchUpSelection::Newest),
            catch_up,
            available,
        )?;
        // A cancelled or already serviced occurrence must not suppress an older
        // eligible export just because both would use the same filename.
        let occurrences = if catch_up && !occurrences.is_empty() && configuration.avoid_output_collisions {
            let existing = transaction.query_all_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
                "SELECT scheduled_at FROM scheduled_runs WHERE job_id=? AND revision=? AND scheduled_at BETWEEN ? AND ?",
                [job.id.clone().into(), job.revision.into(), occurrences[0].into(), occurrences[occurrences.len()-1].into()],
            )).await.map_err(|e| e.to_string())?;
            let serviced = existing.into_iter().map(|row| row.try_get::<i64>("", "scheduled_at"))
                .collect::<Result<std::collections::HashSet<_>, _>>().map_err(|e| e.to_string())?;
            let occurrences = occurrences.into_iter().filter(|at| !serviced.contains(at)).collect();
            // Schema tokens use the saved override or retained report selection,
            // exactly as execution does. An unreadable snapshot remains a run
            // failure rather than being silently omitted from the queue.
            let report = self
                .snapshot_path(&job.snapshot_id)
                .ok()
                .and_then(|path| crate::report_storage::import_report(&path).ok());
            let schema = configuration
                .schema
                .as_deref()
                .or_else(|| report.as_ref().and_then(|r| r.selected_schema.as_deref()));
            configuration.unique_catch_up_outputs(occurrences, schema)
        } else {
            occurrences
        };
        let priority = if catch_up {
            QueuePriority::CatchUp
        } else {
            QueuePriority::Due
        } as i32;
        let mut added = 0;
        for at in occurrences {
            added += transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
                "INSERT INTO scheduled_runs(id,job_id,revision,scheduled_at,priority,status,snapshot_id,configuration_json,job_name,report_title,source_filename,enqueued_at) SELECT ?,id,revision,?,?,'queued',snapshot_id,configuration_json,name,report_title,source_filename,? FROM scheduled_jobs WHERE id = ? AND revision = ? AND enabled = 1 ON CONFLICT(job_id,revision,scheduled_at) DO NOTHING",
                [uuid::Uuid::new_v4().to_string().into(), at.into(), priority.into(), now.into(), job.id.clone().into(), job.revision.into()],
            )).await.map_err(|e| e.to_string())?.rows_affected() as usize;
        }
        transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "UPDATE scheduled_jobs SET checkpoint_at = ? WHERE id = ? AND revision = ? AND enabled = 1 AND COALESCE(checkpoint_at, -9223372036854775808) < ?",
            [now.into(), job.id.clone().into(), job.revision.into(), now.into()],
        )).await.map_err(|e| e.to_string())?;
        transaction.commit().await.map_err(|e| e.to_string())?;
        Ok(added)
    }

    /// Fetches priority-ordered work while skipping jobs that already have an active run.
    pub(crate) async fn next_waiting(
        &self,
        automatic_enabled: bool,
        now: i64,
    ) -> Result<Option<RunRecord>, String> {
        let row = self.connection.query_one_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "SELECT r.* FROM scheduled_runs r JOIN scheduled_jobs j ON j.id = r.job_id AND j.revision = r.revision WHERE r.status = 'queued' AND (j.enabled = 1 OR r.priority = 2) AND (? OR r.priority = 2) AND (r.priority = 2 OR r.scheduled_at <= ?) AND NOT EXISTS (SELECT 1 FROM scheduled_runs active WHERE active.job_id = r.job_id AND active.status = 'running') ORDER BY r.priority DESC, r.scheduled_at, r.id LIMIT 1", [automatic_enabled.into(), now.into()],
        )).await.map_err(|e| e.to_string())?;
        row.map(|row| RunRecord::from_query_result(&row, "").map_err(|e| e.to_string()))
            .transpose()
    }

    /// Returns all active work independently of history pagination.
    pub(crate) async fn active_runs(&self) -> Result<Vec<RunRecord>, String> {
        self.connection.query_all_raw(Statement::from_string(DbBackend::Sqlite,
            "SELECT r.* FROM scheduled_runs r JOIN scheduled_jobs j ON j.id=r.job_id AND j.revision=r.revision WHERE r.status IN ('queued','running') AND (j.enabled=1 OR r.priority=2) ORDER BY CASE r.status WHEN 'running' THEN 0 ELSE 1 END,r.priority DESC,r.scheduled_at,r.id"))
            .await.map_err(|error| error.to_string())?.iter().map(|row| RunRecord::from_query_result(row, "").map_err(|error| error.to_string())).collect()
    }
    /// Retrieves durable cancellation tombstones for future occurrences in the displayed window.
    pub(crate) async fn cancelled_upcoming(&self, at: i64) -> Result<Vec<RunRecord>, String> {
        self.connection.query_all_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "SELECT * FROM scheduled_runs WHERE status='cancelled' AND scheduled_at>? AND scheduled_at<=?", [at.into(), at.saturating_add(86400).into()]))
            .await.map_err(|error| error.to_string())?.iter().map(|row| RunRecord::from_query_result(row, "").map_err(|error| error.to_string())).collect()
    }
    /// Cancels one future occurrence atomically; never cancels an already-started run.
    pub(crate) async fn cancel_upcoming(&mut self, job_id: &str, revision: i64, scheduled_at: i64, at: i64) -> Result<(), String> {
        if scheduled_at <= at { return Err("This occurrence is already due. Cancel it from Active Jobs.".into()); }
        let transaction = self.connection.begin().await.map_err(|error| error.to_string())?;
        let job = transaction.query_one_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "SELECT configuration_json FROM scheduled_jobs WHERE id=? AND revision=? AND enabled=1", [job_id.into(), revision.into()]))
            .await.map_err(|error| error.to_string())?.ok_or("The schedule changed. Refresh and try again.")?;
        let json: String = job.try_get("", "configuration_json").map_err(|error| error.to_string())?;
        let config: JobConfiguration = serde_json::from_str(&json).map_err(|error| error.to_string())?;
        if config.schedule.previous_at(scheduled_at)? != Some(scheduled_at) { return Err("This time is not a scheduled occurrence.".into()); }
        let row = transaction.query_one_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "INSERT INTO scheduled_runs(id,job_id,revision,scheduled_at,priority,status,snapshot_id,configuration_json,job_name,report_title,source_filename,finished_at,result) SELECT ?,id,revision,?,1,'cancelled',snapshot_id,configuration_json,name,report_title,source_filename,?,'Upcoming occurrence cancelled by the user.' FROM scheduled_jobs WHERE id=? AND revision=? AND enabled=1 ON CONFLICT(job_id,revision,scheduled_at) DO UPDATE SET status='cancelled',finished_at=excluded.finished_at,result=excluded.result WHERE scheduled_runs.status='queued' RETURNING id",
            [uuid::Uuid::new_v4().to_string().into(), scheduled_at.into(), at.into(), job_id.into(), revision.into()]))
            .await.map_err(|error| error.to_string())?.ok_or("This occurrence has already started or been cancelled.")?;
        let run_id: String = row.try_get("", "id").map_err(|error| error.to_string())?;
        transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "INSERT INTO scheduled_run_events(run_id,recorded_at,level,message) VALUES (?,?,'cancelled','Upcoming occurrence cancelled by the user.')", [run_id.into(), at.into()]))
            .await.map_err(|error| error.to_string())?;
        transaction.commit().await.map_err(|error| error.to_string())
    }

    /// Queues explicit user work even if automatic scheduling or this schedule is disabled.
    pub(crate) async fn run_now(&self, job_id: &str, now: i64) -> Result<(), String> {
        let result = self.connection.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "INSERT INTO scheduled_runs(id,job_id,revision,scheduled_at,priority,status,snapshot_id,configuration_json,job_name,report_title,source_filename,enqueued_at) SELECT ?,id,revision,?,2,'queued',snapshot_id,configuration_json,name,report_title,source_filename,? FROM scheduled_jobs WHERE id = ? ON CONFLICT(job_id,revision,scheduled_at) DO UPDATE SET priority = 2 WHERE status = 'queued'",
            [uuid::Uuid::new_v4().to_string().into(), now.into(), now.into(), job_id.into()],
        )).await.map_err(|e| e.to_string())?;
        if result.rows_affected() == 0 {
            return Err("The schedule no longer exists or this occurrence already ran.".into());
        }
        Ok(())
    }

    /// Resolves a stable notification/history action target without trusting a supplied path.
    pub(crate) async fn run_record(&self, id: &str) -> Result<Option<RunRecord>, String> {
        self.connection
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT * FROM scheduled_runs WHERE id = ?",
                [id.into()],
            ))
            .await
            .map_err(|e| e.to_string())?
            .map(|row| RunRecord::from_query_result(&row, "").map_err(|e| e.to_string()))
            .transpose()
    }

    /// Records concrete prompt values before query execution begins.
    pub(crate) async fn record_prompts(
        &self,
        run_id: &str,
        values: &std::collections::HashMap<String, String>,
    ) -> Result<(), String> {
        self.connection.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "UPDATE scheduled_runs SET prompt_values_json = ? WHERE id = ? AND status = 'running'",
            [serde_json::to_string(values).map_err(|e| e.to_string())?.into(), run_id.into()],
        )).await.map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Completes a run and preserves its latest summary even after detailed history expires.
    pub(crate) async fn finish_run(
        &self,
        run_id: &str,
        status: &str,
        result: &str,
        outputs: &[std::path::PathBuf],
        now: i64,
    ) -> Result<(), String> {
        if !matches!(status, "completed" | "failed" | "cancelled") {
            return Err("Invalid terminal run status".into());
        }
        let transaction = self.connection.begin().await.map_err(|e| e.to_string())?;
        let completed = transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "UPDATE scheduled_runs SET status = ?, result = ?, outputs_json = ?, finished_at = ? WHERE id = ? AND status = 'running'",
            [status.into(), result.into(), serde_json::to_string(outputs).map_err(|e| e.to_string())?.into(), now.into(), run_id.into()],
        )).await.map_err(|e| e.to_string())?;
        if completed.rows_affected() != 1 {
            return Err("Run is no longer active.".into());
        }
        transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "UPDATE scheduled_jobs SET last_run_at = ?, last_status = ?, last_result = ?, last_outputs_json = COALESCE(?, last_outputs_json) WHERE id = (SELECT job_id FROM scheduled_runs WHERE id = ?)",
            [now.into(), status.into(), result.into(), if status == "completed" && !outputs.is_empty() { Some(serde_json::to_string(outputs).map_err(|e| e.to_string())?) } else { None }.into(), run_id.into()],
        )).await.map_err(|e| e.to_string())?;
        transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "INSERT INTO scheduled_run_events(run_id,recorded_at,level,message) VALUES (?,?,?,?)",
            [run_id.into(), now.into(), status.into(), result.into()],
        )).await.map_err(|e| e.to_string())?;
        transaction.commit().await.map_err(|e| e.to_string())
    }

    /// Records interrupted work after a crash; external side effects are never retried blindly.
    pub(crate) async fn recover_interrupted(&self, now: i64) -> Result<(), String> {
        let transaction = self.connection.begin().await.map_err(|e| e.to_string())?;
        transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "UPDATE scheduled_jobs SET last_status = 'interrupted', last_result = 'Akhsia stopped before this run completed.' WHERE id IN (SELECT job_id FROM scheduled_runs WHERE status = 'running')", [],
        )).await.map_err(|e| e.to_string())?;
        transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "UPDATE scheduled_runs SET status = 'interrupted', finished_at = ?, result = 'Akhsia stopped before this run completed.' WHERE status = 'running'", [now.into()],
        )).await.map_err(|e| e.to_string())?;
        transaction.commit().await.map_err(|e| e.to_string())
    }

    /// Loads bounded recent history independently of whether the parent schedule still exists.
    pub(crate) async fn history(&self) -> Result<Vec<RunRecord>, String> {
        self.search_history(&super::history_search::HistorySearch::default(), None, 200).await
    }

    /// Fetches a stable older page; retained for callers without search criteria.
    pub(crate) async fn history_before(&self, before: i64, before_id: &str, limit: u64) -> Result<Vec<RunRecord>, String> {
        self.search_history(&super::history_search::HistorySearch::default(), Some((before, before_id)), limit).await
    }

    /// Filters before pagination, using captured report metadata and an independent exact ID scope.
    pub(crate) async fn search_history(&self, search: &super::history_search::HistorySearch, before: Option<(i64, &str)>, limit: u64) -> Result<Vec<RunRecord>, String> {
        let (mut conditions, mut values) = search.conditions();
        if let Some((at, id)) = before {
            conditions.push_str(" AND (COALESCE(started_at,finished_at,scheduled_at) < ? OR (COALESCE(started_at,finished_at,scheduled_at) = ? AND id < ?))");
            values.extend([at.into(), at.into(), id.to_owned().into()]);
        }
        values.push((limit.min(i64::MAX as u64) as i64).into());
        self.connection.query_all_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            format!("SELECT * FROM scheduled_runs WHERE {conditions} ORDER BY COALESCE(started_at,finished_at,scheduled_at) DESC, id DESC LIMIT ?"), values,
        )).await.map_err(|e| e.to_string())?.into_iter()
            .map(|row| RunRecord::from_query_result(&row, "").map_err(|e| e.to_string())).collect()
    }

    /// Prunes one month of logs and finished history without losing reconciliation tombstones.
    pub(crate) async fn prune_history(&self, now: i64) -> Result<(), String> {
        let cutoff = now
            .checked_sub(30 * 86400)
            .ok_or("Retention cutoff overflow")?;
        let transaction = self.connection.begin().await.map_err(|e| e.to_string())?;
        transaction
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "DELETE FROM scheduled_run_events WHERE recorded_at < ?",
                [cutoff.into()],
            ))
            .await
            .map_err(|e| e.to_string())?;
        transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "DELETE FROM scheduled_runs WHERE status NOT IN ('queued','running') AND finished_at < ? AND NOT EXISTS (SELECT 1 FROM scheduled_jobs j WHERE j.id = scheduled_runs.job_id AND j.revision = scheduled_runs.revision AND j.enabled = 1 AND COALESCE(j.checkpoint_at,j.last_enabled_at,0) < scheduled_runs.scheduled_at)", [cutoff.into()],
        )).await.map_err(|e| e.to_string())?;
        transaction.commit().await.map_err(|e| e.to_string())
    }
}
