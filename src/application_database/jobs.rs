//! Typed job persistence and the lifecycle of scheduler-owned frozen reports.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use sea_orm::{
    ActiveValue::Set, DbBackend, IntoActiveModel, QueryOrder, TransactionTrait, entity::prelude::*,
};

use super::ApplicationDatabase;

/// SeaORM mapping for saved schedule definitions and reconciliation checkpoints.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "scheduled_jobs")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub name: String,
    pub snapshot_id: String,
    /// Original selected file location, retained only as provenance.
    pub source_path: Option<String>,
    /// UTC timestamp when this retained snapshot was imported.
    pub imported_at: Option<i64>,
    /// Title read from the exact retained copy, independent of the editable job name.
    pub report_title: Option<String>,
    /// Filename portion of the original selected path.
    pub source_filename: Option<String>,
    /// Algorithm-qualified digest of the retained file bytes, e.g. BLAKE3:<hex>.
    pub file_hash: Option<String>,
    pub revision: i64,
    pub enabled: bool,
    pub last_enabled_at: Option<i64>,
    pub last_run_at: Option<i64>,
    pub checkpoint_at: Option<i64>,
    pub configuration_json: String,
    pub last_status: Option<String>,
    pub last_result: Option<String>,
    /// Most recent successful export survives detailed log retention and later failed runs.
    pub last_outputs_json: Option<String>,
    /// Lifetime number of started attempts, independent of retained history.
    pub run_count: i64,
}

/// Relations are enforced by the initial schema, including cascading run/event deletion.
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

/// Reports cleanup progress without treating individual filesystem failures as fatal.
#[derive(Debug, Default)]
pub(crate) struct SnapshotCleanup {
    pub(crate) removed: usize,
    pub(crate) failures: Vec<String>,
}

/// Only a new recurrence starts a new occurrence namespace. Queued runs retain their inputs.
fn timing_changed(old: &str, new: &serde_json::Value) -> Result<bool, String> {
    let old: serde_json::Value = serde_json::from_str(old).map_err(|e| e.to_string())?;
    Ok(match (old.get("schedule"), new.get("schedule")) {
        (Some(previous), Some(next)) => previous != next,
        _ => old != *new,
    })
}

impl ApplicationDatabase {
    /// Saves run/export/schedule options without unnecessarily copying the frozen report.
    pub(crate) async fn update_job_options(
        &mut self,
        id: &str,
        name: &str,
        configuration: &serde_json::Value,
        now: i64,
    ) -> Result<(), String> {
        if name.trim().is_empty() {
            return Err("Schedule name cannot be blank.".into());
        }
        let transaction = self.connection.begin().await.map_err(|e| e.to_string())?;
        let mut job = Entity::find_by_id(id)
            .one(&transaction)
            .await
            .map_err(|e| e.to_string())?
            .ok_or("The schedule no longer exists.")?
            .into_active_model();
        job.name = Set(name.trim().into());
        let timing_changed = timing_changed(job.configuration_json.as_ref(), configuration)?;
        job.configuration_json = Set(configuration.to_string());
        if timing_changed {
            job.revision = Set(job
                .revision
                .as_ref()
                .checked_add(1)
                .ok_or("Schedule revision overflow")?);
            job.checkpoint_at = Set(Some(now));
        }
        job.update(&transaction).await.map_err(|e| e.to_string())?;
        if timing_changed { cancel_waiting(&transaction, id, now).await?; }
        transaction.commit().await.map_err(|e| e.to_string())
    }
    /// Lists definitions through SeaORM; failures must never become an empty job list.
    pub(crate) async fn jobs(&self) -> Result<Vec<Model>, String> {
        Entity::find()
            .order_by_asc(Column::Name)
            .all(&self.connection)
            .await
            .map_err(|error| error.to_string())
    }

    /// Validates and freezes a report before atomically publishing its job definition.
    /// Exclusive access serializes snapshot publication with orphan cleanup.
    pub(crate) async fn create_job(
        &mut self,
        name: &str,
        source: &Path,
        configuration: &serde_json::Value,
        enabled: bool,
        now: i64,
    ) -> Result<Model, String> {
        if name.trim().is_empty() {
            return Err("Schedule name cannot be blank.".into());
        }
        let (snapshot_id, snapshot, report_title, file_hash) = self.freeze_report(source)?;
        let job = ActiveModel {
            id: Set(uuid::Uuid::new_v4().to_string()),
            name: Set(name.trim().into()),
            snapshot_id: Set(snapshot_id),
            source_path: Set(Some(absolute_source_path(source))),
            imported_at: Set(Some(now)),
            report_title: Set(Some(report_title)),
            source_filename: Set(source.file_name().map(|name| name.to_string_lossy().into_owned())),
            file_hash: Set(Some(file_hash)),
            revision: Set(1),
            enabled: Set(enabled),
            last_enabled_at: Set(enabled.then_some(now)),
            last_run_at: Set(None),
            checkpoint_at: Set(enabled.then_some(now)),
            configuration_json: Set(configuration.to_string()),
            last_status: Set(None),
            last_result: Set(None),
            last_outputs_json: Set(None),
            run_count: Set(0),
        };
        match job.insert(&self.connection).await {
            Ok(job) => Ok(job),
            Err(error) => {
                // A failed insert cannot leave a referenced file. If deletion
                // fails, the next successful guarded cleanup can retry it.
                let _ = std::fs::remove_file(snapshot);
                Err(error.to_string())
            }
        }
    }

    /// Changes enabled state and invalidates old waiting work in one transaction.
    pub(crate) async fn set_job_enabled(
        &mut self,
        id: &str,
        enabled: bool,
        now: i64,
    ) -> Result<(), String> {
        let transaction = self.connection.begin().await.map_err(|e| e.to_string())?;
        let mut job = Entity::find_by_id(id)
            .one(&transaction)
            .await
            .map_err(|e| e.to_string())?
            .ok_or("The schedule no longer exists.")?
            .into_active_model();
        if *job.enabled.as_ref() == enabled {
            return Ok(());
        }
        job.enabled = Set(enabled);
        job.revision = Set(job
            .revision
            .as_ref()
            .checked_add(1)
            .ok_or("Schedule revision overflow")?);
        if enabled {
            job.last_enabled_at = Set(Some(now));
            job.checkpoint_at = Set(Some(now));
        }
        job.update(&transaction).await.map_err(|e| e.to_string())?;
        cancel_waiting(&transaction, id, now).await?;
        transaction.commit().await.map_err(|e| e.to_string())
    }

    /// Replaces report/run options together, preserving caller-validated export settings.
    pub(crate) async fn replace_job_report(
        &mut self,
        id: &str,
        name: Option<&str>,
        source: &Path,
        configuration: &serde_json::Value,
        now: i64,
    ) -> Result<Model, String> {
        if name.is_some_and(|name| name.trim().is_empty()) {
            return Err("Schedule name cannot be blank.".into());
        }
        let (snapshot_id, snapshot, report_title, file_hash) = self.freeze_report(source)?;
        let result = async {
            let transaction = self.connection.begin().await.map_err(|e| e.to_string())?;
            let mut job = Entity::find_by_id(id)
                .one(&transaction)
                .await
                .map_err(|e| e.to_string())?
                .ok_or("The schedule no longer exists.")?
                .into_active_model();
            job.snapshot_id = Set(snapshot_id);
            job.source_path = Set(Some(absolute_source_path(source)));
            job.imported_at = Set(Some(now));
            job.report_title = Set(Some(report_title));
            job.source_filename = Set(source.file_name().map(|name| name.to_string_lossy().into_owned()));
            job.file_hash = Set(Some(file_hash));
            if let Some(name) = name {
                job.name = Set(name.trim().into());
            }
            let timing_changed = timing_changed(job.configuration_json.as_ref(), configuration)?;
            job.configuration_json = Set(configuration.to_string());
            if timing_changed {
                job.revision = Set(job
                    .revision
                    .as_ref()
                    .checked_add(1)
                    .ok_or("Schedule revision overflow")?);
                job.checkpoint_at = Set(Some(now));
            }
            let job = job.update(&transaction).await.map_err(|e| e.to_string())?;
            if timing_changed { cancel_waiting(&transaction, id, now).await?; }
            transaction.commit().await.map_err(|e| e.to_string())?;
            Ok(job)
        }
        .await;
        if result.is_err() {
            let _ = std::fs::remove_file(snapshot);
        }
        // Do not immediately unlink the old file: an active run can still be
        // reading it. Cleanup separately protects snapshots of running jobs.
        result
    }

    /// Makes a deleted definition again under its old id, while the copy of its report is still there.
    pub(crate) async fn restore_job(&mut self, mut job: Model, now: i64) -> Result<(), String> {
        if !self.snapshot_path(&job.snapshot_id)?.is_file() {
            return Err("The copy of the job's report has been removed.".into());
        }
        job.revision = 1;
        job.last_enabled_at = job.enabled.then_some(now);
        job.checkpoint_at = job.enabled.then_some(now);
        let job = ActiveModel {
            id: Set(job.id),
            name: Set(job.name),
            snapshot_id: Set(job.snapshot_id),
            source_path: Set(job.source_path),
            imported_at: Set(job.imported_at),
            report_title: Set(job.report_title),
            source_filename: Set(job.source_filename),
            file_hash: Set(job.file_hash),
            revision: Set(job.revision),
            enabled: Set(job.enabled),
            last_enabled_at: Set(job.last_enabled_at),
            last_run_at: Set(None),
            checkpoint_at: Set(job.checkpoint_at),
            configuration_json: Set(job.configuration_json),
            last_status: Set(None),
            last_result: Set(None),
            last_outputs_json: Set(None),
            run_count: Set(0),
        };
        job.insert(&self.connection).await.map(drop).map_err(|error| error.to_string())
    }

    /// Deletes a definition and cascades through its runs and their lifecycle events.
    pub(crate) async fn delete_job(&mut self, id: &str, now: i64) -> Result<(), String> {
        let transaction = self.connection.begin().await.map_err(|e| e.to_string())?;
        cancel_waiting(&transaction, id, now).await?;
        Entity::delete_by_id(id)
            .exec(&transaction)
            .await
            .map_err(|e| e.to_string())?;
        transaction.commit().await.map_err(|e| e.to_string())
    }

    /// Resolves only canonical UUID snapshot identifiers, never caller-supplied paths.
    pub(crate) fn snapshot_path(&self, id: &str) -> Result<PathBuf, String> {
        let uuid = uuid::Uuid::parse_str(id).map_err(|_| "Invalid report snapshot identity")?;
        if uuid.to_string() != id {
            return Err("Invalid report snapshot identity".into());
        }
        Ok(self
            .directory
            .join("schedule/reports")
            .join(format!("{id}.akh")))
    }

    /// Removes only recognized unreferenced snapshots after all database reads succeed.
    pub(crate) async fn cleanup_snapshots(&mut self) -> Result<SnapshotCleanup, String> {
        let jobs = self.jobs().await?;
        let mut referenced: HashSet<String> = jobs.into_iter().map(|job| job.snapshot_id).collect();
        // Queued and running occurrences retain their original snapshot even if the user
        // replaces the report or deletes the parent job during execution.
        let active = self
            .connection
            .query_all_raw(sea_orm::Statement::from_string(
                DbBackend::Sqlite,
                "SELECT snapshot_id FROM scheduled_runs WHERE status IN ('queued','running')",
            ))
            .await
            .map_err(|e| e.to_string())?;
        for row in active {
            let id: Option<String> = row.try_get("", "snapshot_id").map_err(|e| e.to_string())?;
            let Some(id) = id else {
                // A legacy orphaned active run has unknown ownership. Deferring
                // cleanup is safer than guessing which report it might still use.
                return Ok(SnapshotCleanup::default());
            };
            referenced.insert(id);
        }
        // Reject malformed persisted identifiers before touching any files.
        for id in &referenced {
            self.snapshot_path(id)?;
        }
        let Some(folder) = self.snapshot_folder(false)? else {
            return Ok(SnapshotCleanup::default());
        };
        let mut result = SnapshotCleanup::default();
        for entry in std::fs::read_dir(folder).map_err(|e| e.to_string())? {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    result.failures.push(e.to_string());
                    continue;
                }
            };
            let path = entry.path();
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if !matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("akh" | "staged")
            ) || self.snapshot_path(id).is_err()
                || referenced.contains(id)
            {
                continue;
            }
            match entry.file_type() {
                // Never follow symlinks, recurse, or delete unrelated files.
                Ok(kind) if kind.is_file() => match std::fs::remove_file(&path) {
                    Ok(()) => result.removed += 1,
                    Err(e) => result.failures.push(format!("{}: {e}", path.display())),
                },
                Ok(_) => (),
                Err(e) => result.failures.push(e.to_string()),
            }
        }
        Ok(result)
    }

    /// Copies first, validates that exact copy, then publishes its UUID filename.
    fn freeze_report(&self, source: &Path) -> Result<(String, PathBuf, String, String), String> {
        let id = uuid::Uuid::new_v4().to_string();
        let destination = self.snapshot_path(&id)?;
        self.snapshot_folder(true)?.ok_or("No snapshot directory")?;
        let staged = destination.with_extension("staged");
        let result = (|| {
            let mut input = std::fs::File::open(source).map_err(|e| e.to_string())?;
            let mut output = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&staged)
                .map_err(|e| e.to_string())?;
            std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
            output.sync_all().map_err(|e| e.to_string())?;
            drop(output);
            let report = crate::report_storage::import_report(&staged)?;
            let mut hasher = blake3::Hasher::new();
            let mut retained = std::fs::File::open(&staged).map_err(|error| error.to_string())?;
            hasher.update_reader(&mut retained).map_err(|error| error.to_string())?;
            let file_hash = format!("BLAKE3:{}", hasher.finalize().to_hex());
            std::fs::rename(&staged, &destination).map_err(|e| e.to_string())?;
            Ok((id, destination, report.title, file_hash))
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(staged);
        }
        result
    }

    /// Checks every scheduler-owned path component before creating or enumerating it.
    fn snapshot_folder(&self, create: bool) -> Result<Option<PathBuf>, String> {
        let mut folder = self.directory.clone();
        for component in ["schedule", "reports"] {
            folder.push(component);
            match std::fs::symlink_metadata(&folder) {
                Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => (),
                Ok(_) => {
                    return Err(
                        "Snapshot directories must be regular directories, not symbolic links."
                            .into(),
                    );
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound && create => {
                    std::fs::create_dir(&folder).map_err(|e| e.to_string())?;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(error.to_string()),
            }
        }
        Ok(Some(folder))
    }
}

/// Invalidates waiting work without interrupting a running occurrence.
async fn cancel_waiting(
    transaction: &sea_orm::DatabaseTransaction,
    id: &str,
    now: i64,
) -> Result<(), String> {
    transaction.execute_raw(sea_orm::Statement::from_sql_and_values(DbBackend::Sqlite,
        "UPDATE scheduled_runs SET status = 'cancelled', finished_at = ? WHERE job_id = ? AND status = 'queued'",
        [now.into(), id.into()],
    )).await.map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler::QueuePriority;

    /// Creates an isolated copy of a real report, avoiding any user profiles/files.
    fn fixture(directory: &Path) -> PathBuf {
        std::fs::create_dir_all(directory).unwrap();
        let path = directory.join("original.akh");
        std::fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/report_file_v5_page_layout.akh"),
            &path,
        )
        .unwrap();
        path
    }

    /// Freezing, replacing, and deleting must never depend on the original file's lifetime.
    #[test]
    fn frozen_report_lifecycle_and_queue_invalidation() {
        relm4::tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(async {
                let directory =
                    std::env::temp_dir().join(format!("akhsia-snapshots-{}", uuid::Uuid::new_v4()));
                let source = fixture(&directory);
                let original = std::fs::read(&source).unwrap();
                let mut database = ApplicationDatabase::open(&directory).await.unwrap();
                let job = database
                    .create_job(
                        " Example ",
                        &source,
                        &serde_json::json!({"test": true}),
                        true,
                        100,
                    )
                    .await
                    .unwrap();
                assert_eq!(job.name, "Example");
                // Provenance describes the retained bytes, independently of the
                // editable schedule name and the original file's later lifetime.
                assert_eq!(job.source_path.as_deref(), Some(source.to_str().unwrap()));
                assert_eq!(job.source_filename.as_deref(), source.file_name().unwrap().to_str());
                assert_eq!(job.imported_at, Some(100));
                assert_eq!(job.report_title.as_deref(), Some(crate::report_storage::import_report(&source).unwrap().title.as_str()));
                assert_eq!(job.file_hash, Some(format!("BLAKE3:{}", blake3::hash(&original).to_hex())));
                let snapshot = database.snapshot_path(&job.snapshot_id).unwrap();
                // Editing and then deleting the source cannot affect the frozen bytes.
                std::fs::write(&source, b"changed original").unwrap();
                std::fs::remove_file(&source).unwrap();
                assert_eq!(std::fs::read(&snapshot).unwrap(), original);
                assert_eq!(database.cleanup_snapshots().await.unwrap().removed, 0);
                assert!(
                    database
                        .enqueue("old", &job.id, 1, 110, QueuePriority::Due)
                        .await
                        .unwrap()
                );
                database.set_job_enabled(&job.id, false, 120).await.unwrap();
                assert!(!database.claim("old", 121).await.unwrap());
                database.set_job_enabled(&job.id, true, 200).await.unwrap();
                let enabled = database.jobs().await.unwrap().remove(0);
                assert_eq!(enabled.last_enabled_at, Some(200));
                assert_eq!(enabled.checkpoint_at, Some(200));
                assert_eq!(enabled.revision, 3);
                fixture(&directory);
                let replacement = database
                    .replace_job_report(
                        &job.id,
                        Some("Replacement"),
                        &source,
                        &serde_json::json!({"new": true}),
                        210,
                    )
                    .await
                    .unwrap();
                assert_ne!(replacement.snapshot_id, job.snapshot_id);
                assert_eq!(replacement.revision, 4);
                assert_eq!(replacement.name, "Replacement");
                assert_eq!(replacement.imported_at, Some(210));
                // Identical bytes retain the same content hash even though
                // replacing the source generates a fresh snapshot UUID.
                assert_eq!(replacement.file_hash, job.file_hash);
                let replacement_bytes = std::fs::read(database.snapshot_path(&replacement.snapshot_id).unwrap()).unwrap();
                assert_eq!(replacement.file_hash, Some(format!("BLAKE3:{}", blake3::hash(&replacement_bytes).to_hex())));
                database.update_job_options(&job.id, "Renamed schedule", &serde_json::json!({"changed": true}), 211).await.unwrap();
                let updated = database.jobs().await.unwrap().remove(0);
                assert_eq!(updated.imported_at, replacement.imported_at);
                assert_eq!(updated.report_title, replacement.report_title);
                assert_eq!(updated.source_path, replacement.source_path);
                assert_eq!(updated.source_filename, replacement.source_filename);
                assert_eq!(updated.file_hash, replacement.file_hash);
                assert_eq!(database.cleanup_snapshots().await.unwrap().removed, 1);
                assert!(!snapshot.exists());
                database.delete_job(&job.id, 220).await.unwrap();
                assert!(database.jobs().await.unwrap().is_empty());
                assert_eq!(database.cleanup_snapshots().await.unwrap().removed, 1);
                database.close().await.unwrap();
                std::fs::remove_dir_all(directory).unwrap();
            });
    }

    /// A failed reference query must never be interpreted as every snapshot being orphaned.
    #[test]
    fn database_failure_prevents_cleanup_and_unrelated_files_are_preserved() {
        relm4::tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(async {
                let directory =
                    std::env::temp_dir().join(format!("akhsia-cleanup-{}", uuid::Uuid::new_v4()));
                let source = fixture(&directory);
                let mut database = ApplicationDatabase::open(&directory).await.unwrap();
                let job = database
                    .create_job("Example", &source, &serde_json::json!({}), false, 100)
                    .await
                    .unwrap();
                let snapshot = database.snapshot_path(&job.snapshot_id).unwrap();
                let orphan = database
                    .snapshot_path(&uuid::Uuid::new_v4().to_string())
                    .unwrap();
                std::fs::write(&orphan, b"unreferenced").unwrap();
                let unrelated = snapshot.parent().unwrap().join("notes.txt");
                std::fs::write(&unrelated, b"keep").unwrap();
                assert_eq!(database.cleanup_snapshots().await.unwrap().removed, 1);
                assert!(unrelated.exists());
                // Simulate a database/schema failure after a healthy startup. No
                // filesystem deletion is allowed once references cannot be loaded.
                std::fs::write(&orphan, b"keep on database failure").unwrap();
                database
                    .connection
                    .execute_unprepared("DROP TABLE scheduled_jobs")
                    .await
                    .unwrap();
                assert!(database.cleanup_snapshots().await.is_err());
                assert!(snapshot.exists());
                assert!(orphan.exists());
                database.close().await.unwrap();
                std::fs::remove_dir_all(directory).unwrap();
            });
    }

    /// Replacement retains active inputs; deleting a schedule removes its runs and snapshots.
    #[test]
    fn running_occurrence_keeps_its_snapshot_and_options() {
        relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
            let directory = std::env::temp_dir().join(format!("akhsia-running-snapshot-{}", uuid::Uuid::new_v4()));
            let source = fixture(&directory);
            let mut database = ApplicationDatabase::open(&directory).await.unwrap();
            let original_options = serde_json::json!({"prompt": "original"});
            let job = database.create_job("Example", &source, &original_options, true, 100).await.unwrap();
            database.enqueue("active", &job.id, 1, 110, QueuePriority::Due).await.unwrap();
            assert!(database.claim("active", 111).await.unwrap());
            database.replace_job_report(&job.id, None, &source, &serde_json::json!({"prompt": "replacement"}), 120).await.unwrap();
            let row = database.connection.query_one_raw(sea_orm::Statement::from_string(DbBackend::Sqlite,
                "SELECT snapshot_id, configuration_json FROM scheduled_runs WHERE id = 'active'"
            )).await.unwrap().unwrap();
            assert_eq!(row.try_get::<String>("", "snapshot_id").unwrap(), job.snapshot_id);
            assert_eq!(row.try_get::<String>("", "configuration_json").unwrap(), original_options.to_string());
            assert_eq!(database.cleanup_snapshots().await.unwrap().removed, 0);
            database.delete_job(&job.id, 130).await.unwrap();
            assert!(database.run_record("active").await.unwrap().is_none(), "Deleting the schedule must cascade to active history records too");
            assert_eq!(database.cleanup_snapshots().await.unwrap().removed, 2);
            assert!(!database.snapshot_path(&job.snapshot_id).unwrap().exists());
            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }

    /// A deleted definition can be made again only while the copy of its report is still there.
    #[test]
    fn a_deleted_job_is_restored_while_its_report_copy_lasts() {
        relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
            let directory = std::env::temp_dir().join(format!("akhsia-restored-job-{}", uuid::Uuid::new_v4()));
            let source = fixture(&directory);
            let mut database = ApplicationDatabase::open(&directory).await.unwrap();
            let job = database.create_job("Example", &source, &serde_json::json!({}), true, 100).await.unwrap();
            database.delete_job(&job.id, 110).await.unwrap();
            database.restore_job(job.clone(), 120).await.unwrap();
            let restored = database.jobs().await.unwrap().remove(0);
            assert_eq!((&restored.id, &restored.snapshot_id, restored.checkpoint_at), (&job.id, &job.snapshot_id, Some(120)));
            database.delete_job(&job.id, 130).await.unwrap();
            database.cleanup_snapshots().await.unwrap();
            assert!(database.restore_job(job, 140).await.is_err());
            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
    }

    /// Invalid inputs must not publish files or create partially configured schedules.
    #[test]
    fn rejects_invalid_report_and_path_identifiers() {
        relm4::tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(async {
                let directory = std::env::temp_dir()
                    .join(format!("akhsia-invalid-snapshot-{}", uuid::Uuid::new_v4()));
                let source = fixture(&directory);
                std::fs::write(&source, b"not a report").unwrap();
                let mut database = ApplicationDatabase::open(&directory).await.unwrap();
                assert!(
                    database
                        .create_job("Example", &source, &serde_json::json!({}), true, 100)
                        .await
                        .is_err()
                );
                assert!(database.jobs().await.unwrap().is_empty());
                assert!(database.snapshot_path("../../outside").is_err());
                assert_eq!(
                    std::fs::read_dir(directory.join("schedule/reports"))
                        .unwrap()
                        .count(),
                    0
                );
                database.close().await.unwrap();
                std::fs::remove_dir_all(directory).unwrap();
            });
    }

    /// Neither snapshot symlinks nor symlinked parent folders may escape cleanup scope.
    #[cfg(unix)]
    #[test]
    fn cleanup_and_freezing_do_not_follow_symbolic_links() {
        relm4::tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(async {
                let directory = std::env::temp_dir()
                    .join(format!("akhsia-snapshot-links-{}", uuid::Uuid::new_v4()));
                let source = fixture(&directory);
                let mut database = ApplicationDatabase::open(&directory).await.unwrap();
                let job = database
                    .create_job("Example", &source, &serde_json::json!({}), false, 100)
                    .await
                    .unwrap();
                let outside = directory.join("outside");
                std::fs::create_dir(&outside).unwrap();
                let target = outside.join("keep.txt");
                std::fs::write(&target, b"keep").unwrap();
                let link = database
                    .snapshot_path(&uuid::Uuid::new_v4().to_string())
                    .unwrap();
                std::os::unix::fs::symlink(&target, &link).unwrap();
                assert_eq!(database.cleanup_snapshots().await.unwrap().removed, 0);
                assert!(
                    std::fs::symlink_metadata(&link)
                        .unwrap()
                        .file_type()
                        .is_symlink()
                );
                database.delete_job(&job.id, 110).await.unwrap();
                assert_eq!(database.cleanup_snapshots().await.unwrap().removed, 1);
                std::fs::remove_file(link).unwrap();
                std::fs::remove_dir(directory.join("schedule/reports")).unwrap();
                std::fs::remove_dir(directory.join("schedule")).unwrap();
                std::os::unix::fs::symlink(&outside, directory.join("schedule")).unwrap();
                // Reject the parent before making a reports directory or copying
                // anything through it, not just after encountering a final-file link.
                assert!(database.cleanup_snapshots().await.is_err());
                assert!(
                    database
                        .create_job("Example", &source, &serde_json::json!({}), false, 120)
                        .await
                        .is_err()
                );
                assert!(!outside.join("reports").exists());
                assert_eq!(std::fs::read(target).unwrap(), b"keep");
                database.close().await.unwrap();
                std::fs::remove_dir_all(directory).unwrap();
            });
    }
}

/// Preserves the selected path as an absolute provenance value without changing symlink spelling.
fn absolute_source_path(source: &Path) -> String {
    if source.is_absolute() { source.to_path_buf() }
    else { std::env::current_dir().unwrap_or_default().join(source) }.to_string_lossy().into_owned()
}
