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
            assert!(!database.claim(&run.id, 101).await.unwrap(), "Duplicate claims must not increment the run counter");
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
            assert_eq!(job.run_count, 2);
            database.run_now(&job.id, 105 + 31 * 86400).await.unwrap();
            let queued = database.next_waiting(true, 105 + 31 * 86400).await.unwrap().unwrap();
            assert!(database.cancel_queued(&queued.id, 106 + 31 * 86400).await.unwrap());
            assert_eq!(database.jobs().await.unwrap()[0].run_count, 2);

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

/// Every minute remains due across repeated polling, manual execution, and process restart.
#[test]
fn minute_interval_dispatch_survives_manual_runs_and_restart() {
    relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
        let directory = std::env::temp_dir().join(format!("akhsia-minute-dispatch-{}", uuid::Uuid::new_v4()));
        let mut database = ApplicationDatabase::open(&directory).await.unwrap();
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/report_file_v5_page_layout.akh");
        let mut configuration = crate::scheduler::configuration::test_configuration(directory.clone());
        configuration.schedule = crate::scheduler::recurrence::ScheduleRule::Interval { seconds: 60, anchor: 100 };
        let job = database.create_job("Every minute", &source, &serde_json::to_value(configuration).unwrap(), true, 220).await.unwrap();
        for at in [280, 340, 400] {
            let current = database.jobs().await.unwrap().remove(0);
            assert_eq!(database.reconcile_job(&current, at, false).await.unwrap(), 1);
            let current = database.jobs().await.unwrap().remove(0);
            assert_eq!(database.reconcile_job(&current, at, false).await.unwrap(), 0);
            let run = database.next_waiting(true, at).await.unwrap().unwrap();
            assert_eq!(run.scheduled_at, at);
            assert_eq!(run.enqueued_at, Some(at));
            assert!(database.claim(&run.id, at).await.unwrap());
            database.finish_run(&run.id, "completed", "Exported", &[], at + 1).await.unwrap();
        }
        database.run_now(&job.id, 410).await.unwrap();
        let manual = database.next_waiting(true, 410).await.unwrap().unwrap();
        assert_eq!(manual.enqueued_at, Some(410));
        assert!(database.claim(&manual.id, 410).await.unwrap());
        database.finish_run(&manual.id, "completed", "Manual", &[], 411).await.unwrap();
        database.close().await.unwrap();
        let mut database = ApplicationDatabase::open(&directory).await.unwrap();
        let current = database.jobs().await.unwrap().remove(0);
        assert_eq!(database.reconcile_job(&current, 460, false).await.unwrap(), 1);
        assert_eq!(database.next_waiting(true, 460).await.unwrap().unwrap().scheduled_at, 460);
        database.close().await.unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    });
}
/// Cascades must be enforced by SQLite itself, including deletion outside job APIs.
#[test]
fn database_foreign_keys_cascade_runs_and_events() {
    relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
        let directory = std::env::temp_dir().join(format!("akhsia-cascades-{}", uuid::Uuid::new_v4()));
        let mut database = ApplicationDatabase::open(&directory).await.unwrap();
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/report_file_v5_page_layout.akh");
        let config = serde_json::to_value(crate::scheduler::configuration::test_configuration(directory.clone())).unwrap();
        let mut runs = Vec::new();
        let mut jobs = Vec::new();
        for name in ["First", "Second"] {
            let job = database.create_job(name, &source, &config, true, 100).await.unwrap();
            database.run_now(&job.id, 101).await.unwrap();
            let run = database.next_waiting(true, 101).await.unwrap().unwrap();
            assert!(database.claim(&run.id, 101).await.unwrap());
            database.finish_run(&run.id, "completed", "Done", &[], 102).await.unwrap();
            jobs.push(job.id); runs.push(run.id);
        }
        // Delete directly: a manual application-side DELETE sequence could
        // conceal missing or disabled foreign keys, so deliberately bypass it.
        database.connection.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite, "DELETE FROM scheduled_jobs WHERE id = ?", [jobs[0].clone().into()])).await.unwrap();
        assert!(database.run_record(&runs[0]).await.unwrap().is_none());
        assert!(database.run_record(&runs[1]).await.unwrap().is_some());
        let count = database.connection.query_one_raw(Statement::from_sql_and_values(DbBackend::Sqlite, "SELECT COUNT(*) AS count FROM scheduled_run_events WHERE run_id = ?", [runs[0].clone().into()])).await.unwrap().unwrap();
        assert_eq!(count.try_get::<i64>("", "count").unwrap(), 0);
        database.connection.execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite, "DELETE FROM scheduled_runs WHERE id = ?", [runs[1].clone().into()])).await.unwrap();
        let count = database.connection.query_one_raw(Statement::from_string(DbBackend::Sqlite, "SELECT COUNT(*) AS count FROM scheduled_run_events")).await.unwrap().unwrap();
        assert_eq!(count.try_get::<i64>("", "count").unwrap(), 0);
        assert_eq!(database.jobs().await.unwrap().len(), 1, "Deleting a run must not delete its owning schedule");
        assert!(database.connection.execute_unprepared("INSERT INTO scheduled_run_events(run_id,recorded_at,level,message) VALUES ('missing',1,'test','orphan')").await.is_err());
        assert!(database.connection.execute_unprepared("INSERT INTO scheduled_runs(id,job_id,revision,scheduled_at,priority,status) VALUES ('orphan','missing',1,1,0,'queued')").await.is_err());
        database.close().await.unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    });
}

/// Future cancellations survive restart and prevent exactly one scheduled occurrence.
#[test]
fn upcoming_cancellation_is_durable_and_does_not_disable_schedule() {
    relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
        let directory = std::env::temp_dir().join(format!("akhsia-upcoming-cancel-{}", uuid::Uuid::new_v4()));
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/report_file_v5_page_layout.akh");
        let mut database = ApplicationDatabase::open(&directory).await.unwrap();
        let mut configuration = crate::scheduler::configuration::test_configuration(directory.clone());
        configuration.schedule = crate::scheduler::recurrence::ScheduleRule::DailyInterval { minutes: 1, timezone: Some("UTC".into()) };
        let job = database.create_job("UAT cancellation", &source, &serde_json::to_value(configuration).unwrap(), true, 100).await.unwrap();
        assert!(database.cancel_upcoming(&job.id, job.revision, 181, 110).await.is_err(), "An arbitrary timestamp must not become a cancellation tombstone");
        assert!(database.cancel_upcoming(&job.id, job.revision + 1, 180, 110).await.is_err(), "Stale UI revisions must not cancel a changed schedule");
        assert!(database.cancel_upcoming(&job.id, job.revision, 180, 180).await.is_err(), "Already-due occurrences belong to Active Jobs");
        database.cancel_upcoming(&job.id, job.revision, 180, 110).await.unwrap();
        database.close().await.unwrap();
        let mut database = ApplicationDatabase::open(&directory).await.unwrap();
        assert_eq!(database.cancelled_upcoming(111).await.unwrap().len(), 1);
        let current = database.jobs().await.unwrap().remove(0);
        assert!(current.enabled);
        assert_eq!(database.reconcile_job(&current, 180, false).await.unwrap(), 1, "Only the uncancelled 120-second occurrence should queue");
        let active = database.active_runs().await.unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].scheduled_at, 120);
        assert!(database.claim(&active[0].id, 180).await.unwrap());
        // Even during clock rollback, a running occurrence must never be
        // overwritten by the future-cancel path's conflict handler.
        assert!(database.cancel_upcoming(&job.id, job.revision, 120, 110).await.is_err());
        assert_eq!(database.run_record(&active[0].id).await.unwrap().unwrap().status, "running");
        let cancelled = database.history().await.unwrap().into_iter().find(|run| run.scheduled_at == 180).unwrap();
        assert_eq!(cancelled.status, "cancelled");
        assert_eq!(cancelled.enqueued_at, None, "Pre-cancelled work was never enqueued for execution");
        database.close().await.unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    });
}

/// Exact scope, captured metadata, and bound search terms must work before pagination.
#[test]
fn history_search_filters_before_pagination_and_preserves_report_metadata() {
    relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
        use crate::application_database::history_search::HistorySearch;
        let directory = std::env::temp_dir().join(format!("akhsia-history-search-{}", uuid::Uuid::new_v4()));
        let mut database = ApplicationDatabase::open(&directory).await.unwrap();
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/report_file_v5_page_layout.akh");
        let config = serde_json::to_value(crate::scheduler::configuration::test_configuration(directory.clone())).unwrap();
        let first = database.create_job("UAT Same Name", &source, &config, true, 100).await.unwrap();
        let second = database.create_job("UAT Same Name", &source, &config, true, 100).await.unwrap();
        for (id, at, status, message) in [(&first.id, 101, "failed", "Connection refused"), (&first.id, 102, "completed", "Wrote export"), (&second.id, 103, "failed", "Connection refused")] {
            database.run_now(id, at).await.unwrap();
            let run = database.next_waiting(true, at).await.unwrap().unwrap();
            database.claim(&run.id, at).await.unwrap();
            database.finish_run(&run.id, status, message, &[], at + 1).await.unwrap();
        }
        // Two identically named schedules must remain distinct when following the detail link.
        let scope = HistorySearch::parse("", Some(first.id.clone())).unwrap();
        let page = database.search_history(&scope, None, 1).await.unwrap();
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].status, "completed");
        let cursor = page[0].started_at.or(page[0].finished_at).unwrap_or(page[0].scheduled_at);
        let older = database.search_history(&scope, Some((cursor, &page[0].id)), 1).await.unwrap();
        assert_eq!(older.len(), 1);
        assert_eq!(older[0].job_id, first.id);
        assert_eq!(older[0].status, "failed");
        // Filtering before LIMIT finds the older failure rather than filtering an unrelated first page.
        let query = HistorySearch::parse("status:FAILED result:\"connection refused\"", Some(first.id.clone())).unwrap();
        assert_eq!(database.search_history(&query, None, 1).await.unwrap()[0].id, older[0].id);
        assert!(database.search_history(&HistorySearch::parse("result:\"%' OR 1=1\"", None).unwrap(), None, 200).await.unwrap().is_empty());
        let filename = first.source_filename.as_ref().unwrap();
        let query = HistorySearch::parse(&format!("report:\"{filename}\""), None).unwrap();
        assert_eq!(database.search_history(&query, None, 200).await.unwrap().len(), 3);
        // Replacing schedule metadata cannot rewrite what an already recorded occurrence used.
        database.connection.execute_unprepared("UPDATE scheduled_jobs SET report_title='Replacement', source_filename='replacement.akh'").await.unwrap();
        let captured = database.search_history(&query, None, 200).await.unwrap();
        assert_eq!(captured.len(), 3);
        assert_eq!(captured[0].source_filename.as_ref(), Some(filename));
        assert_eq!(captured[0].report_title, first.report_title);
        database.close().await.unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    });
}

/// A saved report replacement must preserve pending, completed and pre-cancelled occurrences.
#[test]
fn editing_inputs_preserves_occurrences_across_clock_rollback_and_restart() {
    relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
        let directory = std::env::temp_dir().join(format!("akhsia-clock-{}", uuid::Uuid::new_v4()));
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/report_file_v5_page_layout.akh");
        let mut db = ApplicationDatabase::open(&directory).await.unwrap();
        let mut config = serde_json::to_value(crate::scheduler::configuration::test_configuration(directory.clone())).unwrap();
        let job = db.create_job("Original", &source, &config, true, 119).await.unwrap();
        db.cancel_upcoming(&job.id, job.revision, 240, 119).await.unwrap();
        assert_eq!(db.reconcile_job(&job, 120, false).await.unwrap(), 1);
        config["prompts"] = serde_json::json!({"location":{"kind":"fixed","value":"West"}});
        db.update_job_options(&job.id, "Renamed", &config, 181).await.unwrap();
        let changed = db.replace_job_report(&job.id, None, &source, &config, 182).await.unwrap();
        assert_eq!(changed.revision, job.revision);
        assert_eq!(changed.checkpoint_at, Some(120));
        // Cleanup between edit and dispatch must retain the frozen inputs of the queued run.
        db.cleanup_snapshots().await.unwrap();
        assert!(db.snapshot_path(&job.snapshot_id).unwrap().is_file());
        let queued = db.next_waiting(true, 182).await.unwrap().unwrap();
        assert_eq!(queued.snapshot_id.as_ref(), Some(&job.snapshot_id));
        db.claim(&queued.id, 182).await.unwrap();
        db.finish_run(&queued.id, "completed", "Done", &[], 201).await.unwrap();
        db.close().await.unwrap();
        let mut db = ApplicationDatabase::open(&directory).await.unwrap();
        // Completion at 201 did not service the 180 occurrence. The 240 cancellation still applies.
        assert_eq!(db.reconcile_job(&changed, 300, true).await.unwrap(), 2);
        let mut times: Vec<_> = db.active_runs().await.unwrap().into_iter().map(|r| r.scheduled_at).collect();
        times.sort();
        assert_eq!(times, [180, 300]);
        let current = db.jobs().await.unwrap().remove(0);
        for at in [119, 120, 180, 240, 300] {
            assert_eq!(db.reconcile_job(&current, at, false).await.unwrap(), 0);
        }
        db.close().await.unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    });
}

/// A cancelled latest occurrence cannot consume a filename on behalf of an earlier eligible run.
#[test]
fn collision_filter_ignores_pre_cancelled_occurrences() {
    relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
        let directory = std::env::temp_dir().join(format!("akhsia-collision-{}", uuid::Uuid::new_v4()));
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/report_file_v5_page_layout.akh");
        let mut db = ApplicationDatabase::open(&directory).await.unwrap();
        let mut config = crate::scheduler::configuration::test_configuration(directory.clone());
        config.avoid_output_collisions = true;
        let job = db.create_job("Collision", &source, &serde_json::to_value(config).unwrap(), true, 100).await.unwrap();
        db.cancel_upcoming(&job.id, job.revision, 240, 101).await.unwrap();
        // All three candidates use the same name. Only 120 and 180 could write it.
        assert_eq!(db.reconcile_job(&job, 240, true).await.unwrap(), 1);
        assert_eq!(db.active_runs().await.unwrap()[0].scheduled_at, 180);
        db.close().await.unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    });
}

/// Reopening after a failed second insert must recover the entire interval for each missed-run policy.
#[test]
fn restart_after_insert_failure_preserves_checkpoint_and_missed_policy() {
    use crate::scheduler::configuration::MissedRunPolicy;
    relm4::tokio::runtime::Runtime::new().unwrap().block_on(async {
        for (policy, expected) in [
            (MissedRunPolicy::Skip, vec![]),
            (MissedRunPolicy::Latest, vec![240]),
            (MissedRunPolicy::All, vec![120, 180, 240]),
        ] {
            let directory = std::env::temp_dir().join(format!("akhsia-retry-{}", uuid::Uuid::new_v4()));
            let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/report_file_v5_page_layout.akh");
            let mut db = ApplicationDatabase::open(&directory).await.unwrap();
            let mut config = crate::scheduler::configuration::test_configuration(directory.clone());
            config.missed = policy;
            let job = db.create_job("Recovery", &source, &serde_json::to_value(config).unwrap(), true, 119).await.unwrap();
            if expected.len() == 3 {
                // Abort after the first insert succeeded. Neither that row nor a later checkpoint may survive.
                db.connection.execute_unprepared("CREATE TRIGGER reject_second BEFORE INSERT ON scheduled_runs WHEN NEW.scheduled_at=180 BEGIN SELECT RAISE(ABORT,'fixture failure'); END").await.unwrap();
                assert!(db.reconcile_job(&job, 241, false).await.unwrap_err().contains("fixture failure"));
            }
            db.close().await.unwrap();
            let mut db = ApplicationDatabase::open(&directory).await.unwrap();
            let current = db.jobs().await.unwrap().remove(0);
            assert_eq!(current.checkpoint_at, Some(119));
            assert!(db.active_runs().await.unwrap().is_empty());
            db.connection.execute_unprepared("DROP TRIGGER IF EXISTS reject_second").await.unwrap();

            // The manager can poll normally while this particular schedule has fallen behind.
            assert_eq!(db.reconcile_job(&current, 241, false).await.unwrap(), expected.len());
            let times: Vec<_> = db.active_runs().await.unwrap().into_iter().map(|r| r.scheduled_at).collect();
            assert_eq!(times, expected);
            assert_eq!(db.reconcile_job(&current, 241, true).await.unwrap(), 0);

            // Return to live polling. A new due occurrence takes priority over recovered jobs.
            let current = db.jobs().await.unwrap().remove(0);
            db.reconcile_job(&current, 299, false).await.unwrap();
            let current = db.jobs().await.unwrap().remove(0);
            assert_eq!(db.reconcile_job(&current, 300, false).await.unwrap(), 1);
            assert_eq!(db.next_waiting(true, 300).await.unwrap().unwrap().scheduled_at, 300);
            db.close().await.unwrap();
            std::fs::remove_dir_all(directory).unwrap();
        }
    });
}
