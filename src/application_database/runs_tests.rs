//! Persistent reconciliation/recovery regressions using real SQLite application databases.
use super::*;

/// A failed run and monthly history pruning must not erase the last successful export.
#[test]
fn latest_successful_output_survives_failures_and_retention() {
    relm4::tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(async {
            let directory = std::env::temp_dir()
                .join(format!("akhsia-output-summary-{}", uuid::Uuid::new_v4()));
            let mut database = ApplicationDatabase::open(&directory).await.unwrap();
            let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/report_file_v5_page_layout.akh");
            let configuration =
                crate::scheduler::configuration::test_configuration(directory.clone());
            let job = database
                .create_job(
                    "Output summary",
                    &source,
                    &serde_json::to_value(configuration).unwrap(),
                    true,
                    100,
                )
                .await
                .unwrap();
            database.run_now(&job.id, 101).await.unwrap();
            let run = database.next_waiting(true, 101).await.unwrap().unwrap();
            assert!(database.claim(&run.id, 101).await.unwrap());
            let output = directory.join("successful.csv");
            database
                .finish_run(&run.id, "completed", "Exported", &[output.clone()], 102)
                .await
                .unwrap();
            // Failure updates the status, but must leave the previous useful reveal
            // target intact instead of replacing it with an empty output list.
            database.run_now(&job.id, 103).await.unwrap();
            let failed = database.next_waiting(true, 103).await.unwrap().unwrap();
            assert!(database.claim(&failed.id, 103).await.unwrap());
            database
                .finish_run(&failed.id, "failed", "Connection unavailable", &[], 104)
                .await
                .unwrap();
        // Advance reconciliation past the manual occurrences first. Retention
        // intentionally protects identities ahead of the checkpoint against replay.
        let current = database.jobs().await.unwrap().remove(0);
        database.reconcile_job(&current, 105, false).await.unwrap();
        database.prune_history(104 + 31 * 86400).await.unwrap();
            assert!(database.history().await.unwrap().is_empty());
            let job = database.jobs().await.unwrap().remove(0);
            assert_eq!(job.last_status.as_deref(), Some("failed"));
            assert_eq!(
                serde_json::from_str::<Vec<std::path::PathBuf>>(
                    job.last_outputs_json.as_deref().unwrap()
                )
                .unwrap(),
                vec![output]
            );
            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
}

/// Restart reconciliation cannot add another batch beyond the report's catch-up cap.
#[test]
fn backlog_cap_checkpoints_enable_boundaries_and_recovery() {
    relm4::tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(async {
            let directory =
                std::env::temp_dir().join(format!("akhsia-reconcile-{}", uuid::Uuid::new_v4()));
            let mut database = ApplicationDatabase::open(&directory).await.unwrap();
            let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/report_file_v5_page_layout.akh");
            let configuration =
                crate::scheduler::configuration::test_configuration(directory.clone());
            let job = database
                .create_job(
                    "Example",
                    &source,
                    &serde_json::to_value(configuration).unwrap(),
                    true,
                    100,
                )
                .await
                .unwrap();
            assert_eq!(database.reconcile_job(&job, 6000, true).await.unwrap(), 50);
            let rows = database.queued().await.unwrap();
            assert_eq!(rows.len(), 50);
            assert_eq!(rows[0].scheduled_at, 3060);
            database.cancel_queued(&rows[0].run_id, 6001).await.unwrap();
            database.close().await.unwrap();
            let mut database = ApplicationDatabase::open(&directory).await.unwrap();
            let job = database.jobs().await.unwrap().remove(0);
            // The cancelled occurrence and persisted checkpoint both survive restart.
            // There must be no replacement 50-run batch or resurrected cancellation.
            assert_eq!(database.reconcile_job(&job, 6000, true).await.unwrap(), 0);
            assert_eq!(database.queued().await.unwrap().len(), 49);
            database
                .set_job_enabled(&job.id, false, 6010)
                .await
                .unwrap();
            database.set_job_enabled(&job.id, true, 9000).await.unwrap();
            let job = database.jobs().await.unwrap().remove(0);
            assert_eq!(database.reconcile_job(&job, 9060, false).await.unwrap(), 1);
            assert!(
                database.next_waiting(true, 9000).await.unwrap().is_none(),
                "Clock rollback must not dispatch queued future occurrences early"
            );
            let run = database.next_waiting(true, 9060).await.unwrap().unwrap();
            assert_eq!(run.scheduled_at, 9060);
            assert!(!database.claim(&run.id, 9000).await.unwrap());
            assert!(database.claim(&run.id, 9061).await.unwrap());
            database
                .record_prompts(
                    &run.id,
                    &std::collections::HashMap::from([("date".into(), "2026-11-15".into())]),
                )
                .await
                .unwrap();
            database.recover_interrupted(9062).await.unwrap();
            let recovered = database.run_record(&run.id).await.unwrap().unwrap();
            assert_eq!(recovered.status, "interrupted");
            assert!(recovered.prompt_values_json.unwrap().contains("2026-11-15"));
            database.prune_history(9062 + 31 * 86400).await.unwrap();
            assert!(database.run_record(&run.id).await.unwrap().is_none());
            assert_eq!(
                database.jobs().await.unwrap()[0].last_status.as_deref(),
                Some("interrupted")
            );
            database.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        });
}
