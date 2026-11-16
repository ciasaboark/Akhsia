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
#[derive(Clone, Debug, FromQueryResult)]
pub(crate) struct RunRecord {
    pub(crate) id: String,
    pub(crate) job_id: String,
    pub(crate) job_name: String,
    pub(crate) revision: i64,
    pub(crate) scheduled_at: i64,
    pub(crate) status: String,
    pub(crate) snapshot_id: Option<String>,
    pub(crate) configuration_json: Option<String>,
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
        let since = crate::scheduler::missed_since(
            job.last_enabled_at
                .ok_or("Enabled schedule has no enable timestamp")?,
            job.last_run_at,
        )
        .max(job.checkpoint_at.unwrap_or(i64::MIN));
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
            configuration.catch_up_selection,
            catch_up,
            available,
        )?;
        let priority = if catch_up {
            QueuePriority::CatchUp
        } else {
            QueuePriority::Due
        } as i32;
        let mut added = 0;
        for at in occurrences {
            added += transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
                "INSERT INTO scheduled_runs(id,job_id,revision,scheduled_at,priority,status,snapshot_id,configuration_json,job_name) SELECT ?,id,revision,?,?,'queued',snapshot_id,configuration_json,name FROM scheduled_jobs WHERE id = ? AND revision = ? AND enabled = 1 ON CONFLICT(job_id,revision,scheduled_at) DO NOTHING",
                [uuid::Uuid::new_v4().to_string().into(), at.into(), priority.into(), job.id.clone().into(), job.revision.into()],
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

    /// Queues explicit user work even if automatic scheduling or this schedule is disabled.
    pub(crate) async fn run_now(&self, job_id: &str, now: i64) -> Result<(), String> {
        let result = self.connection.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
            "INSERT INTO scheduled_runs(id,job_id,revision,scheduled_at,priority,status,snapshot_id,configuration_json,job_name) SELECT ?,id,revision,?,2,'queued',snapshot_id,configuration_json,name FROM scheduled_jobs WHERE id = ? ON CONFLICT(job_id,revision,scheduled_at) DO UPDATE SET priority = 2 WHERE status = 'queued'",
            [uuid::Uuid::new_v4().to_string().into(), now.into(), job_id.into()],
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
        self.connection.query_all_raw(Statement::from_string(DbBackend::Sqlite,
            "SELECT * FROM scheduled_runs WHERE status <> 'queued' ORDER BY COALESCE(started_at,finished_at,scheduled_at) DESC LIMIT 200",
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
