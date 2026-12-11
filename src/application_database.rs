//! Owns the internal database and its process-wide exclusion lock.

pub(crate) mod assistant;
pub(crate) mod jobs;
pub(crate) mod runs;
pub(crate) mod history_search;
pub(crate) mod templates;
pub(crate) mod updates;

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use sea_orm::{
    ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbBackend, DbErr, Statement,
    TransactionTrait,
};
use sea_orm_migration::prelude::*;

/// Holds the database open together with the OS lock that permits its use.
/// Callers must close the pool before releasing ownership of the data directory.
pub(crate) struct ApplicationDatabase {
    connection: DatabaseConnection,
    directory: PathBuf,
    _ownership: File,
}

impl ApplicationDatabase {
    /// Resolves persistent application data separately from preferences and caches.
    pub(crate) fn data_directory() -> Result<PathBuf, String> {
        if cfg!(feature = "portable_config") {
            return crate::app_settings::preferences_file_path().and_then(|path| {
                path.parent()
                    .map(|p| p.join("data"))
                    .ok_or_else(|| "No portable application directory".to_owned())
            });
        }
        directories::ProjectDirs::from("com", "Akhsia", "Akhsia")
            .map(|dirs| dirs.data_local_dir().to_path_buf())
            .ok_or_else(|| "Unable to resolve the application data directory".to_owned())
    }

    /// Acquires ownership before opening SQLite or performing any migrations.
    pub(crate) async fn open(directory: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
        let ownership = acquire_ownership(directory)?;
        let path = directory.join("application.sqlite");
        let existing_data = path
            .metadata()
            .map(|metadata| metadata.len() > 0)
            .unwrap_or(false);
        // Explicit creation permits read/write mode without enabling SQLite's
        // create-on-connect option for every subsequently opened pool handle.
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|e| e.to_string())?;
        let mut options = ConnectOptions::new(sqlite_url(&path)?);
        options.max_connections(1).sqlx_logging(false);
        // Enforce cascades on every physical connection, including replacements.
        options.map_sqlx_sqlite_opts(|options| options.foreign_keys(true));
        let connection = Database::connect(options)
            .await
            .map_err(|e| e.to_string())?;
        let upgrade = async {
            if existing_data {
                backup_before_upgrade(&connection, directory).await?;
            }
            migrate(&connection).await
        }
        .await;
        if let Err(error) = upgrade {
            connection.close().await.map_err(|e| e.to_string())?;
            return Err(format!("Unable to migrate application database: {error}"));
        }
        assistant::protect_files(directory);
        Ok(Self {
            connection,
            directory: directory.to_path_buf(),
            _ownership: ownership,
        })
    }

    /// Provides a borrowed pool while this owner retains its exclusion lock.
    pub(crate) fn connection(&self) -> &DatabaseConnection {
        &self.connection
    }

    /// Persists a waiting occurrence once, retaining cancelled occurrences as tombstones.
    pub(crate) async fn enqueue(
        &self,
        run_id: &str,
        job_id: &str,
        revision: i64,
        scheduled_at: i64,
        priority: crate::scheduler::QueuePriority,
    ) -> Result<bool, DbErr> {
        let result = self.connection.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO scheduled_runs(id, job_id, revision, scheduled_at, priority, status, snapshot_id, configuration_json, job_name, report_title, source_filename, enqueued_at) SELECT ?, ?, ?, ?, ?, 'queued', snapshot_id, configuration_json, name, report_title, source_filename, CAST(strftime('%s','now') AS INTEGER) FROM scheduled_jobs WHERE id = ? AND revision = ? AND enabled = 1 ON CONFLICT(job_id, revision, scheduled_at) DO NOTHING",
            [run_id.into(), job_id.into(), revision.into(), scheduled_at.into(),
                (priority as i32).into(), job_id.into(), revision.into()],
        )).await?;
        Ok(result.rows_affected() == 1)
    }

    /// Atomically claims work; a cancelled occurrence can never be dispatched.
    pub(crate) async fn claim(&self, run_id: &str, started_at: i64) -> Result<bool, DbErr> {
        let transaction = self.connection.begin().await?;
        let result = transaction.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "UPDATE scheduled_runs SET status = 'running', started_at = ? WHERE id = ? AND status = 'queued' AND (priority = 2 OR scheduled_at <= ?) AND EXISTS (SELECT 1 FROM scheduled_jobs WHERE scheduled_jobs.id = scheduled_runs.job_id AND scheduled_jobs.revision = scheduled_runs.revision AND (enabled = 1 OR scheduled_runs.priority = 2)) AND NOT EXISTS (SELECT 1 FROM scheduled_runs AS active WHERE active.job_id = scheduled_runs.job_id AND active.status = 'running')",
            [started_at.into(), run_id.into(), started_at.into()],
        )).await?;
        let claimed = result.rows_affected() == 1;
        if claimed {
            // Count starts atomically with the claim: retries cannot double-count,
            // and a later crash or history cleanup cannot erase this attempt.
            transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
                "UPDATE scheduled_jobs SET run_count = run_count + 1 WHERE id = (SELECT job_id FROM scheduled_runs WHERE id = ?)",
                [run_id.into()],
            )).await?;
            transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
                "INSERT INTO scheduled_run_events(run_id,recorded_at,level,message) VALUES (?,?,'started','Report run started.')",
                [run_id.into(), started_at.into()],
            )).await?;
        }
        transaction.commit().await?;
        Ok(claimed)
    }

    /// Cancels waiting work without changing its parent schedule or sibling runs.
    pub(crate) async fn cancel_queued(&self, run_id: &str, at: i64) -> Result<bool, DbErr> {
        let transaction = self.connection.begin().await?;
        let result = transaction.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "UPDATE scheduled_runs SET status = 'cancelled', finished_at = ? WHERE id = ? AND status = 'queued'",
            [at.into(), run_id.into()],
        )).await?;
        let cancelled = result.rows_affected() == 1;
        if cancelled {
            transaction.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite,
                "INSERT INTO scheduled_run_events(run_id,recorded_at,level,message) VALUES (?,?,'cancelled','Queued occurrence cancelled by the user.')",
                [run_id.into(), at.into()],
            )).await?;
        }
        transaction.commit().await?;
        Ok(cancelled)
    }

    /// Rebuilds the dispatch index from durable state, ignoring obsolete job revisions.
    pub(crate) async fn queued(&self) -> Result<Vec<crate::scheduler::QueuedOccurrence>, DbErr> {
        let rows = self.connection.query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT scheduled_runs.id, scheduled_jobs.name AS job_name, scheduled_at, priority FROM scheduled_runs JOIN scheduled_jobs ON scheduled_jobs.id = scheduled_runs.job_id AND scheduled_jobs.revision = scheduled_runs.revision WHERE status = 'queued' AND (enabled = 1 OR priority = 2) ORDER BY priority DESC, scheduled_at, scheduled_runs.id",
        )).await?;
        rows.into_iter()
            .map(|row| {
                let priority: i32 = row.try_get("", "priority")?;
                let priority = match priority {
                    0 => crate::scheduler::QueuePriority::CatchUp,
                    1 => crate::scheduler::QueuePriority::Due,
                    2 => crate::scheduler::QueuePriority::Manual,
                    _ => return Err(DbErr::Custom("Invalid persisted queue priority".into())),
                };
                Ok(crate::scheduler::QueuedOccurrence {
                    run_id: row.try_get("", "id")?,
                    job_name: row.try_get("", "job_name")?,
                    scheduled_at: row.try_get("", "scheduled_at")?,
                    priority,
                })
            })
            .collect()
    }

    /// Waits for the pool to close before releasing the process ownership lock.
    pub(crate) async fn close(self) -> Result<(), DbErr> {
        self.connection.close().await?;
        // A concurrent fork may briefly hold a duplicate descriptor until exec.
        // Explicit unlock makes immediate restart independent of that descriptor.
        self._ownership.unlock().map_err(|error| DbErr::Custom(error.to_string()))
    }
}

/// Backs up only when a validated migration history indicates a pending upgrade.
async fn backup_before_upgrade(
    connection: &DatabaseConnection,
    directory: &Path,
) -> Result<(), DbErr> {
    use sea_orm_migration::MigrationStatus;
    let migrations = Migrator::get_migration_with_status_read_only(connection).await?;
    if !migrations
        .iter()
        .any(|migration| migration.status() == MigrationStatus::Pending)
    {
        return Ok(());
    }
    let backups = directory.join("backups");
    std::fs::create_dir_all(&backups).map_err(|e| DbErr::Custom(e.to_string()))?;
    let backup = backups.join(format!(
        "application-before-upgrade-{}.sqlite",
        uuid::Uuid::new_v4()
    ));
    let filename = backup
        .to_str()
        .ok_or_else(|| DbErr::Custom("Backup path is not valid Unicode".into()))?;
    // VACUUM INTO produces a consistent SQLite snapshot, including WAL contents;
    // copying the main database file alone is not sufficient for that guarantee.
    connection
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "VACUUM INTO ?",
            [filename.into()],
        ))
        .await?;
    Ok(())
}

/// Quotes URL metacharacters so a data directory cannot change connection options.
fn sqlite_url(path: &Path) -> Result<String, String> {
    let path = path
        .to_str()
        .ok_or("Application database path is not valid Unicode")?;
    let mut url = String::from("sqlite://");
    for byte in path.bytes() {
        /*
         * ':' and '\' must be quoted too. sea-orm validates the string with a
         * strict URL parser first, which reads an unquoted Windows path such as
         * `C:\Users\...` as host "C" plus an invalid port. sqlx percent-decodes
         * the remainder, so the original filename is still recovered.
         */
        if byte.is_ascii_alphanumeric() || b"/-_.".contains(&byte) {
            url.push(char::from(byte));
        } else {
            use std::fmt::Write;
            write!(&mut url, "%{byte:02X}").expect("Writing to a String cannot fail");
        }
    }
    Ok(url)
}

/// Acquires a real OS lock; stale files are harmless and must not be unlinked.
fn acquire_ownership(directory: &Path) -> Result<File, String> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("application.lock"))
        .map_err(|e| e.to_string())?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => {
            Err("Akhsia is already running with this application database.".to_owned())
        }
        Err(TryLockError::Error(error)) => {
            Err(format!("Unable to lock application database: {error}"))
        }
    }
}

/// Applies schema and migration history atomically, rejecting unknown versions.
async fn migrate(connection: &DatabaseConnection) -> Result<(), DbErr> {
    let transaction = connection.begin().await?;
    // SeaORM validates the migration history. Keeping its history writes in the
    // same explicit transaction as SQLite DDL prevents partial upgrades.
    Migrator::up(&transaction, None).await?;
    transaction.commit().await
}

/// Central ordered migration list for all application-owned data.
struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    /// One migration for each branch that changes the schema, so a release only runs the steps an
    /// existing installation can actually need. A branch edits its own migration while it is in
    /// development; developers reset their local database when that happens.
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(InitialSchema), Box::new(TemplatesSchema), Box::new(assistant::AssistantSchema), Box::new(assistant::AssistantChanges), Box::new(assistant::AssistantKinds), Box::new(assistant::AssistantAzureOpenAi), Box::new(updates::UpdateAttempts)]
    }
}

/// Establishes persistent jobs and occurrence records for reconciliation.
struct InitialSchema;

impl MigrationName for InitialSchema {
    /// Uses a stable identity independent of Rust type/module renames.
    fn name(&self) -> &str {
        "m20261115_000001_scheduler"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for InitialSchema {
    /// Creates the initial application schema inside the caller's transaction.
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for sql in [
            "CREATE TABLE scheduled_jobs (id TEXT PRIMARY KEY NOT NULL, name TEXT NOT NULL, snapshot_id TEXT NOT NULL, source_path TEXT, imported_at INTEGER, report_title TEXT, source_filename TEXT, file_hash TEXT, revision INTEGER NOT NULL DEFAULT 1, enabled INTEGER NOT NULL DEFAULT 0 CHECK(enabled IN (0,1)), last_enabled_at INTEGER, last_run_at INTEGER, checkpoint_at INTEGER, configuration_json TEXT NOT NULL, last_status TEXT, last_result TEXT, last_outputs_json TEXT, run_count INTEGER NOT NULL DEFAULT 0 CHECK(run_count >= 0))",
            "CREATE TABLE scheduled_runs (id TEXT PRIMARY KEY NOT NULL, job_id TEXT NOT NULL REFERENCES scheduled_jobs(id) ON DELETE CASCADE, revision INTEGER NOT NULL, scheduled_at INTEGER NOT NULL, priority INTEGER NOT NULL, status TEXT NOT NULL CHECK(status IN ('queued','running','completed','failed','cancelled','interrupted','skipped')), snapshot_id TEXT, configuration_json TEXT, job_name TEXT NOT NULL DEFAULT 'Deleted schedule', report_title TEXT, source_filename TEXT, enqueued_at INTEGER, started_at INTEGER, finished_at INTEGER, prompt_values_json TEXT, outputs_json TEXT, result TEXT, UNIQUE(job_id, revision, scheduled_at))",
            "CREATE INDEX scheduled_runs_queue ON scheduled_runs(status, priority DESC, scheduled_at)",
            "CREATE TABLE scheduled_run_events (id INTEGER PRIMARY KEY AUTOINCREMENT, run_id TEXT NOT NULL REFERENCES scheduled_runs(id) ON DELETE CASCADE, recorded_at INTEGER NOT NULL, level TEXT NOT NULL, message TEXT NOT NULL)",
            "CREATE INDEX scheduled_run_events_retention ON scheduled_run_events(recorded_at)",
            "CREATE INDEX scheduled_runs_job ON scheduled_runs(job_id)",
            "CREATE INDEX scheduled_run_events_run ON scheduled_run_events(run_id)",
        ] {
            manager.get_connection().execute_unprepared(sql).await?;
        }
        Ok(())
    }

    /// Reverts only this revision; normal startup never downgrades a database.
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for table in ["scheduled_run_events", "scheduled_runs", "scheduled_jobs"] {
            manager
                .get_connection()
                .execute_unprepared(&format!("DROP TABLE {table}"))
                .await?;
        }
        Ok(())
    }
}

/// Catalogs the user's templates. The files are `<id>.akt`, kept next to this database.
struct TemplatesSchema;

impl MigrationName for TemplatesSchema {
    /// Uses a stable identity independent of Rust type/module renames.
    fn name(&self) -> &str {
        "m20261117_000002_templates"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for TemplatesSchema {
    /// Creates the template catalog inside the caller's transaction.
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for sql in [
            "CREATE TABLE templates (id TEXT PRIMARY KEY NOT NULL, revision INTEGER NOT NULL DEFAULT 1 CHECK(revision >= 1), format_version INTEGER NOT NULL, title TEXT NOT NULL CHECK(length(title) > 0), title_key TEXT NOT NULL CHECK(length(title_key) > 0), description TEXT NOT NULL DEFAULT '', author TEXT, page_size TEXT NOT NULL, orientation TEXT CHECK(orientation IN ('portrait','landscape')), file_hash TEXT NOT NULL, thumbnail BLOB, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER)",
            // A name belongs to one live template; a replaced template keeps its row, and its name is free.
            "CREATE UNIQUE INDEX templates_live_title ON templates(title_key) WHERE deleted_at IS NULL",
            "CREATE INDEX templates_live_updated ON templates(updated_at) WHERE deleted_at IS NULL",
            "CREATE INDEX templates_deleted ON templates(deleted_at) WHERE deleted_at IS NOT NULL",
        ] {
            manager.get_connection().execute_unprepared(sql).await?;
        }
        Ok(())
    }

    /// Reverts only this revision; normal startup never downgrades a database.
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.get_connection().execute_unprepared("DROP TABLE templates").await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Proves that ownership follows the OS lock rather than file existence.
    #[test]
    fn excludes_other_owners_and_allows_reopening() {
        let directory = std::env::temp_dir().join(format!("akhsia-owner-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let first = acquire_ownership(&directory).unwrap();
        // A second handle must lose even within one process. This exercises the
        // same exclusion primitive used by competing application instances.
        assert!(acquire_ownership(&directory).is_err());
        drop(first);
        // Keep the old file: a crash also leaves it behind, and must not require
        // manual cleanup before a new instance can own the database.
        drop(acquire_ownership(&directory).unwrap());
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Runs a lock probe in a fresh process, without initializing GTK or SQLite.
    #[test]
    fn ownership_child_probe() {
        let Some(directory) = std::env::var_os("AKHSIA_OWNERSHIP_PROBE") else {
            return;
        };
        let expected = std::env::var_os("AKHSIA_EXPECT_LOCK").is_some();
        assert_eq!(acquire_ownership(Path::new(&directory)).is_ok(), expected);
    }

    /// Ensures separate processes cannot both become the application database owner.
    #[test]
    fn excludes_a_second_process() {
        let directory =
            std::env::temp_dir().join(format!("akhsia-process-lock-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let owner = acquire_ownership(&directory).unwrap();
        let probe = |expect_lock: bool| {
            let mut command = std::process::Command::new(std::env::current_exe().unwrap());
            command
                .args([
                    "--exact",
                    "application_database::tests::ownership_child_probe",
                ])
                .env("AKHSIA_OWNERSHIP_PROBE", &directory)
                .env_remove("AKHSIA_EXPECT_LOCK");
            if expect_lock {
                command.env("AKHSIA_EXPECT_LOCK", "1");
            }
            let output = command.output().unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stdout)
            );
        };
        // A separate process must lose while the first owns the file; after
        // release, the same leftover lock file must allow ownership immediately.
        probe(false);
        drop(owner);
        probe(true);
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Exercises real SQLite migration history and repeat startup without GTK.
    #[test]
    fn creates_schema_and_reopens_without_reapplying() {
        let runtime = relm4::tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let directory =
                std::env::temp_dir().join(format!("akhsia-database-{}", uuid::Uuid::new_v4()));
            let database = ApplicationDatabase::open(&directory).await.unwrap();
            assert!(ApplicationDatabase::open(&directory).await.is_err());
            // The first startup must have committed both schema and history;
            // otherwise the second startup would fail on existing tables.
            assert_eq!(
                Migrator::get_applied_migrations(database.connection())
                    .await
                    .unwrap()
                    .len(),
                7
            );
            database.close().await.unwrap();
            let reopened = ApplicationDatabase::open(&directory).await.unwrap();
            reopened.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }

    /// Prevents special folder names from being interpreted as SQLite URL options.
    #[test]
    fn preserves_literal_database_paths() {
        relm4::tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(async {
                let directory =
                    std::env::temp_dir().join(format!("akhsia-é-{}-%23", uuid::Uuid::new_v4()));
                let database = ApplicationDatabase::open(&directory).await.unwrap();
                database.close().await.unwrap();
                // Percent sequences must survive literally rather than decoding to
                // a different directory and silently opening a different database.
                assert!(directory.join("application.sqlite").is_file());
                std::fs::remove_dir_all(directory).unwrap();
            });
    }

    /// Windows profile folders contain a drive letter, backslashes and often spaces
    /// ("C:\Users\Jane Doe\..."). The connection URL must survive all of them.
    #[test]
    fn opens_a_database_in_a_folder_with_spaces() {
        relm4::tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(async {
                let directory = std::env::temp_dir()
                    .join(format!("akhsia user with spaces {}", uuid::Uuid::new_v4()))
                    .join("Local Data");
                let database = ApplicationDatabase::open(&directory).await.unwrap();
                database.close().await.unwrap();
                assert!(directory.join("application.sqlite").is_file());
                std::fs::remove_dir_all(directory.parent().unwrap()).unwrap();
            });
    }

    /// Proves that failed schema changes and unknown future versions fail closed.
    #[test]
    fn migration_failure_rolls_back_and_future_history_is_rejected() {
        relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
            let database = Database::connect("sqlite::memory:").await.unwrap();
            // A conflicting table forces the migration to fail after creating
            // an earlier table. Both that table and history must be rolled back.
            database.execute_unprepared("CREATE TABLE scheduled_runs (conflict INTEGER)").await.unwrap();
            assert!(migrate(&database).await.is_err());
            assert!(!SchemaManager::new(&database).has_table("scheduled_jobs").await.unwrap());
            assert!(!SchemaManager::new(&database).has_table("seaql_migrations").await.unwrap());
            database.execute_unprepared("DROP TABLE scheduled_runs").await.unwrap();
            migrate(&database).await.unwrap();
            database.execute_unprepared("INSERT INTO seaql_migrations(version, applied_at) VALUES ('future_schema', 0)").await.unwrap();
            assert!(migrate(&database).await.is_err());
            database.close().await.unwrap();
        });
    }

    /// Exercises a real upgrade, a consistent pre-upgrade backup, and backup failure.
    #[test]
    fn upgrade_requires_a_successful_backup_and_retains_the_previous_schema() {
        relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
            let directory = std::env::temp_dir().join(format!("akhsia-upgrade-{}", uuid::Uuid::new_v4()));
            let database = ApplicationDatabase::open(&directory).await.unwrap();
            // An installation from before templates and the assistant has the first migration only, so the
            // later ones are pending.
            Migrator::down(database.connection(), Some(6)).await.unwrap();
            database.close().await.unwrap();
            // A backup location failure must prevent the upgrade entirely,
            // rather than changing schema and reporting the backup error later.
            std::fs::write(directory.join("backups"), b"blocked").unwrap();
            assert!(ApplicationDatabase::open(&directory).await.is_err());
            std::fs::remove_file(directory.join("backups")).unwrap();
            let database = ApplicationDatabase::open(&directory).await.unwrap();
            assert!(SchemaManager::new(database.connection()).has_table("templates").await.unwrap());
            assert!(SchemaManager::new(database.connection()).has_table("ai_changes").await.unwrap());
            database.close().await.unwrap();
            let backups: Vec<_> = std::fs::read_dir(directory.join("backups")).unwrap().map(|entry| entry.unwrap().path()).collect();
            assert_eq!(backups.len(), 1);
            // Inspect independently after closing the live pool. The backup
            // must contain the old schema, proving it preceded the upgrade.
            let backup = rusqlite::Connection::open_with_flags(&backups[0], rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
            let migrations: i64 = backup.query_row("SELECT COUNT(*) FROM seaql_migrations", [], |row| row.get(0)).unwrap();
            assert_eq!(migrations, 1, "only the earlier migration was applied");
            let tables: i64 = backup.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'templates'", [], |row| row.get(0)).unwrap();
            assert_eq!(tables, 0, "the backup has the schema from before the upgrade");
            drop(backup);
            ApplicationDatabase::open(&directory).await.unwrap().close().await.unwrap();
            assert_eq!(std::fs::read_dir(directory.join("backups")).unwrap().count(), 1, "Current schemas must not make a new backup on every startup");
            std::fs::remove_dir_all(directory).unwrap();
        });
    }

    /// Verifies durable cancellation and atomic claims using the actual schema.
    #[test]
    fn cancelled_occurrences_stay_cancelled_after_restart() {
        relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
            use crate::scheduler::QueuePriority::{CatchUp, Due};
            let directory = std::env::temp_dir().join(format!("akhsia-queue-{}", uuid::Uuid::new_v4()));
            let database = ApplicationDatabase::open(&directory).await.unwrap();
            database.connection().execute_unprepared("INSERT INTO scheduled_jobs(id,name,snapshot_id,enabled,configuration_json) VALUES ('job','Example','snapshot',1,'{}')").await.unwrap();
            assert!(database.enqueue("cancel-me", "job", 1, 10, CatchUp).await.unwrap());
            assert!(database.enqueue("run-me", "job", 1, 20, Due).await.unwrap());
            assert!(database.cancel_queued("cancel-me", 30).await.unwrap());
            assert!(!database.claim("cancel-me", 31).await.unwrap());
            database.close().await.unwrap();

            let database = ApplicationDatabase::open(&directory).await.unwrap();
            // Reconciliation must not resurrect the same logical occurrence,
            // even if it generates a different run UUID after a process restart.
            assert!(!database.enqueue("replacement", "job", 1, 10, CatchUp).await.unwrap());
            assert_eq!(database.queued().await.unwrap()[0].run_id, "run-me");
            assert!(database.claim("run-me", 40).await.unwrap());
            assert!(!database.cancel_queued("run-me", 41).await.unwrap());
            assert!(!database.claim("run-me", 42).await.unwrap());
            assert!(database.queued().await.unwrap().is_empty());
            // Old revisions and disabled schedules cannot be queued or claimed.
            assert!(!database.enqueue("old", "job", 0, 50, Due).await.unwrap());
            database.connection().execute_unprepared("UPDATE scheduled_jobs SET enabled = 0").await.unwrap();
            assert!(!database.enqueue("disabled", "job", 1, 60, Due).await.unwrap());
            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }
}
