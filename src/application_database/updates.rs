//! The record of each attempt to install an update, one row per attempt, so that a loop of installs that do not change the
//! running version can be recognised and stopped, and so that the history can be read back as a timeline.
//!
//! An attempt is keyed on the version that would be installed, the SHA-256 of the verified download, and the version
//! that was running when the attempt was made. A row becomes `installed` once the program runs the offered version.

use sea_orm::{ConnectionTrait, DbBackend, DbErr, Statement};
use sea_orm_migration::prelude::*;

use super::ApplicationDatabase;

/// How many attempts for the same download, from the same running version, are allowed before further attempts are
/// refused.
pub(crate) const ATTEMPT_LIMIT: i64 = 3;

/// The table that records every update attempt.
pub(super) struct UpdateAttempts;

impl MigrationName for UpdateAttempts {
    fn name(&self) -> &str {
        "m20261211_000007_update_attempts"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for UpdateAttempts {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for sql in [
            "CREATE TABLE update_attempts (id INTEGER PRIMARY KEY AUTOINCREMENT, attempted_at INTEGER NOT NULL, running_version TEXT NOT NULL, offered_version TEXT NOT NULL, sha256 TEXT NOT NULL, status TEXT NOT NULL CHECK(status IN ('attempted','installed','blocked')), detail TEXT NOT NULL DEFAULT '')",
            "CREATE INDEX update_attempts_key ON update_attempts(offered_version, sha256, running_version, status)",
        ] {
            manager.get_connection().execute_unprepared(sql).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP TABLE update_attempts")
            .await?;
        Ok(())
    }
}

/// One row of the update history, as read back for the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UpdateAttemptRecord {
    pub attempted_at: i64,
    pub running_version: String,
    pub offered_version: String,
    pub sha256: String,
    pub status: String,
    pub detail: String,
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The loop case: the same download keeps failing to change the version, so the count reaches the limit and the
    /// attempts after that are refused, while a different download under the same version starts again.
    #[test]
    fn repeated_attempts_for_one_download_reach_the_limit_and_a_new_download_starts_again() {
        let runtime = relm4::tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let directory = std::env::temp_dir().join(format!("akhsia-updates-{}", uuid::Uuid::new_v4()));
            let database = ApplicationDatabase::open(&directory).await.unwrap();

            assert_eq!(database.update_attempt_count("0.1.1", "0.1.2", "aa").await.unwrap(), 0);
            for expected in 1..=ATTEMPT_LIMIT {
                database.record_update_attempt("0.1.1", "0.1.2", "aa").await.unwrap();
                assert_eq!(database.update_attempt_count("0.1.1", "0.1.2", "aa").await.unwrap(), expected);
            }
            // A different file under the same version is not the same download.
            assert_eq!(database.update_attempt_count("0.1.1", "0.1.2", "bb").await.unwrap(), 0);
            // A different starting version is not the same attempt either.
            assert_eq!(database.update_attempt_count("0.1.0", "0.1.2", "aa").await.unwrap(), 0);

            database.record_update_blocked("0.1.1", "0.1.2", "aa", "limit reached").await.unwrap();
            // Blocked rows are kept for the timeline but do not count as attempts.
            assert_eq!(database.update_attempt_count("0.1.1", "0.1.2", "aa").await.unwrap(), ATTEMPT_LIMIT);

            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }

    /// Once the program runs the offered version, its attempts stop counting, and the history keeps every row in order.
    #[test]
    fn a_successful_install_marks_its_attempts_installed_and_the_history_keeps_them() {
        let runtime = relm4::tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let directory = std::env::temp_dir().join(format!("akhsia-updates-{}", uuid::Uuid::new_v4()));
            let database = ApplicationDatabase::open(&directory).await.unwrap();

            database.record_update_attempt("0.1.1", "0.1.2", "aa").await.unwrap();
            database.record_update_attempt("0.1.1", "0.1.2", "aa").await.unwrap();
            assert_eq!(database.mark_update_installed("0.1.2").await.unwrap(), 2);
            assert_eq!(database.update_attempt_count("0.1.1", "0.1.2", "aa").await.unwrap(), 0);

            let history = database.update_attempt_history(10).await.unwrap();
            assert_eq!(history.len(), 2);
            assert!(history.iter().all(|row| row.status == "installed" && row.offered_version == "0.1.2"));

            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }

    /// Marking installed does nothing while the program still runs its old version: a loop leaves rows counting.
    #[test]
    fn an_install_that_leaves_the_old_version_running_keeps_counting() {
        let runtime = relm4::tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let directory = std::env::temp_dir().join(format!("akhsia-updates-{}", uuid::Uuid::new_v4()));
            let database = ApplicationDatabase::open(&directory).await.unwrap();

            database.record_update_attempt("0.1.1", "0.1.2", "aa").await.unwrap();
            assert_eq!(database.mark_update_installed("0.1.1").await.unwrap(), 0);
            assert_eq!(database.update_attempt_count("0.1.1", "0.1.2", "aa").await.unwrap(), 1);

            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }
}

impl ApplicationDatabase {
    /// How many attempts with this download, from this running version, are recorded as not yet installed.
    pub(crate) async fn update_attempt_count(
        &self,
        running_version: &str,
        offered_version: &str,
        sha256: &str,
    ) -> Result<i64, DbErr> {
        let row = self
            .connection()
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT COUNT(*) AS attempts FROM update_attempts WHERE running_version = ? AND offered_version = ? AND sha256 = ? AND status = 'attempted'",
                [running_version.into(), offered_version.into(), sha256.into()],
            ))
            .await?;
        match row {
            Some(row) => row.try_get("", "attempts"),
            None => Ok(0),
        }
    }

    /// Records that an install is about to start. Written before the installer runs, because the program exits then.
    pub(crate) async fn record_update_attempt(
        &self,
        running_version: &str,
        offered_version: &str,
        sha256: &str,
    ) -> Result<(), DbErr> {
        self.connection()
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "INSERT INTO update_attempts(attempted_at, running_version, offered_version, sha256, status) VALUES (?, ?, ?, ?, 'attempted')",
                [now_seconds().into(), running_version.into(), offered_version.into(), sha256.into()],
            ))
            .await?;
        Ok(())
    }

    /// Records that an attempt was refused because the limit was reached.
    pub(crate) async fn record_update_blocked(
        &self,
        running_version: &str,
        offered_version: &str,
        sha256: &str,
        detail: &str,
    ) -> Result<(), DbErr> {
        self.connection()
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "INSERT INTO update_attempts(attempted_at, running_version, offered_version, sha256, status, detail) VALUES (?, ?, ?, ?, 'blocked', ?)",
                [now_seconds().into(), running_version.into(), offered_version.into(), sha256.into(), detail.into()],
            ))
            .await?;
        Ok(())
    }

    /// Marks every attempt for the version that is now running as installed. Returns how many rows changed.
    pub(crate) async fn mark_update_installed(&self, running_version: &str) -> Result<u64, DbErr> {
        let result = self
            .connection()
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "UPDATE update_attempts SET status = 'installed' WHERE offered_version = ? AND status = 'attempted'",
                [running_version.into()],
            ))
            .await?;
        Ok(result.rows_affected())
    }

    /// The most recent update attempts, newest first.
    pub(crate) async fn update_attempt_history(&self, limit: i64) -> Result<Vec<UpdateAttemptRecord>, DbErr> {
        let rows = self
            .connection()
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT attempted_at, running_version, offered_version, sha256, status, detail FROM update_attempts ORDER BY id DESC LIMIT ?",
                [limit.into()],
            ))
            .await?;
        rows.iter()
            .map(|row| {
                Ok(UpdateAttemptRecord {
                    attempted_at: row.try_get("", "attempted_at")?,
                    running_version: row.try_get("", "running_version")?,
                    offered_version: row.try_get("", "offered_version")?,
                    sha256: row.try_get("", "sha256")?,
                    status: row.try_get("", "status")?,
                    detail: row.try_get("", "detail")?,
                })
            })
            .collect()
    }
}
