//! Application-lifetime scheduler with durable reconciliation and one active report at a time.

use super::{
    configuration::JobConfiguration,
    runner::{self, RunControl},
};
use crate::app_settings::PreferenceStore;
use crate::application_database::runs::RunRecord;
use crate::application_services::SharedDatabase;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

/// Lifecycle messages delivered to the GTK thread for user notifications.
#[derive(Debug)]
pub(crate) enum SchedulerEvent {
    Started {
        id: String,
        name: String,
    },
    Finished {
        id: String,
        name: String,
        status: String,
        message: String,
        outputs: Vec<PathBuf>,
    },
}

/// Allows application exit and the history window to cancel active work thread-safely.
#[derive(Clone, Default)]
pub(crate) struct SchedulerControl {
    stop: Arc<AtomicBool>,
    active: Arc<Mutex<Option<(String, RunControl)>>>,
}
impl SchedulerControl {
    /// Publishes cancellation before preparation or notifications can expose a running job.
    fn begin(&self, id: &str) -> RunControl {
        let run = RunControl::default();
        *self.active.lock().expect("Scheduler control mutex") = Some((id.to_owned(), run.clone()));
        // Exit can race with claiming/preparing work. Recheck after publication
        // so either stop() sees this handle or this check observes its stop flag.
        if self.stop.load(Ordering::SeqCst) {
            run.cancel();
        }
        run
    }

    /// Cancels the named active occurrence without affecting future occurrences.
    pub(crate) fn cancel(&self, id: &str) {
        if let Some((active_id, control)) = self
            .active
            .lock()
            .expect("Scheduler control mutex")
            .as_ref()
        {
            if id == active_id {
                control.cancel();
            }
        }
    }
    /// Stops new dispatch immediately and revokes any active query/export request.
    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some((_, control)) = self
            .active
            .lock()
            .expect("Scheduler control mutex")
            .as_ref()
        {
            control.cancel();
        }
    }
}

/// A dedicated worker communicates completion without making runtime shutdown wait on ODBC.
struct ActiveRun {
    record: RunRecord,
    control: RunControl,
    result: mpsc::Receiver<Result<Vec<PathBuf>, String>>,
}

/// Polls clocks and persistent definitions so saves/re-enables reconcile without stale timers.
pub(crate) async fn run(
    database: SharedDatabase,
    control: SchedulerControl,
    events: mpsc::Sender<SchedulerEvent>,
) {
    let start = now();
    if let Err(error) = database.lock().await.recover_interrupted(start).await {
        log::error!("Scheduler recovery failed: {error}");
        crate::crash_reporting::report("scheduler.recovery", "failed");
        return;
    }
    let mut active: Option<ActiveRun> = None;
    let mut previous: Option<(i64, Instant)> = None;
    let mut last_maintenance = Instant::now()
        .checked_sub(Duration::from_secs(3600))
        .unwrap_or_else(Instant::now);
    let mut configuration_errors = HashSet::new();
    loop {
        let at = now();
        let active_id = active.as_ref().map(|run| run.record.id.clone());
        if let Some(id) = active_id {
            // Schedule deletion cascades its run record. Revoke the detached
            // worker before it can continue publishing output for a deleted job.
            if matches!(database.lock().await.run_record(&id).await, Ok(None)) {
                if let Some(run) = active.take() { run.control.cancel(); }
                *control.active.lock().expect("Scheduler control mutex") = None;
            }
        }
        if let Some(run) = active.as_ref() {
            let completed = match run.result.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Disconnected) => {
                    crate::crash_reporting::report("scheduler.report_worker_stopped", "disconnected");
                    Some(Err("Report worker stopped unexpectedly.".into()))
                }
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = completed {
                let run = active.take().expect("Active run exists");
                let (status, message, outputs) = match result {
                    Ok(outputs) => (
                        "completed",
                        if outputs.is_empty() {
                            "Existing output skipped.".to_owned()
                        } else {
                            "Report exported successfully.".to_owned()
                        },
                        outputs,
                    ),
                    Err(error) => (
                        if run.control.is_cancelled() {
                            "cancelled"
                        } else {
                            "failed"
                        },
                        error,
                        Vec::new(),
                    ),
                };
                finish(
                    &database,
                    &events,
                    &run.record,
                    status,
                    &message,
                    outputs,
                    at,
                )
                .await;
                *control.active.lock().expect("Scheduler control mutex") = None;
            }
        }
        if control.stop.load(Ordering::SeqCst) {
            if let Some(run) = active.take() {
                run.control.cancel();
                finish(
                    &database,
                    &events,
                    &run.record,
                    "cancelled",
                    "Application closed before the run finished.",
                    Vec::new(),
                    at,
                )
                .await;
            }
            *control.active.lock().expect("Scheduler control mutex") = None;
            break;
        }
        let settings = match PreferenceStore::open() {
            Ok(store) => store.settings().clone(),
            Err(error) => {
                log::error!("Scheduler cannot read application settings: {error}");
                crate::crash_reporting::report("scheduler.settings", "unreadable");
                relm4::tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
        };
        let catch_up = previous.as_ref().is_none_or(|(last, instant)| {
            at.saturating_sub(*last) > 10 || instant.elapsed() > Duration::from_secs(10)
        });
        if settings.scheduler.enabled {
            let mut database = database.lock().await;
            match database.jobs().await {
                Ok(jobs) => {
                    for job in jobs {
                        if let Err(error) = database.reconcile_job(&job, at, catch_up).await {
                            if configuration_errors.insert((job.id.clone(), job.revision)) {
                                log::error!("Schedule {} could not reconcile: {error}", job.name);
                                crate::crash_reporting::report("scheduler.reconcile", "failed");
                            }
                        }
                    }
                }
                Err(error) => {
                    log::error!("Scheduler cannot load schedules: {error}");
                    crate::crash_reporting::report("scheduler.load_schedules", "failed");
                }
            }
            previous = Some((at, Instant::now()));
        } else {
            previous = None;
        }
        if active.is_none() {
            let selected = database
                .lock()
                .await
                .next_waiting(settings.scheduler.enabled, at)
                .await;
            match selected {
                Ok(Some(record)) => {
                    // Publish before the transaction can expose a running row
                    // to History, covering cancellation throughout preparation.
                    let run_control = control.begin(&record.id);
                    let claimed = database.lock().await.claim(&record.id, at).await;
                    if !matches!(claimed, Ok(true)) {
                        *control.active.lock().expect("Scheduler control mutex") = None;
                        continue;
                    }
                    let _ = events.send(SchedulerEvent::Started {
                        id: record.id.clone(),
                        name: record.job_name.clone(),
                    });
                    let preparation = (|| {
                        if run_control.is_cancelled() {
                            return Err("Run cancelled.".to_owned());
                        }
                        let configuration: JobConfiguration = serde_json::from_str(
                            record
                                .configuration_json
                                .as_deref()
                                .ok_or("Run options are missing")?,
                        )
                        .map_err(|e| e.to_string())?;
                        let id = record
                            .snapshot_id
                            .as_deref()
                            .ok_or("Report snapshot is missing")?;
                        Ok::<_, String>((id.to_owned(), configuration))
                    })();
                    let prepared = match preparation {
                        Ok((id, configuration)) => {
                            let path = database.lock().await.snapshot_path(&id);
                            path.and_then(|path| {
                                runner::prepare(
                                    &path,
                                    configuration,
                                    record.scheduled_at,
                                    &settings.connection_profiles,
                                )
                            })
                        }
                        Err(error) => Err(error),
                    };
                    match prepared {
                        Ok(prepared) => {
                            let recorded = database
                                .lock()
                                .await
                                .record_prompts(&record.id, &prepared.values)
                                .await;
                            if let Err(error) = recorded {
                                finish(
                                    &database,
                                    &events,
                                    &record,
                                    if run_control.is_cancelled() {
                                        "cancelled"
                                    } else {
                                        "failed"
                                    },
                                    &error,
                                    Vec::new(),
                                    at,
                                )
                                .await;
                                *control.active.lock().expect("Scheduler control mutex") = None;
                                continue;
                            }
                            log::info!("Started the scheduled run of \"{}\"", record.job_name);
                            let (sender, receiver) = mpsc::channel();
                            let worker_control = run_control.clone();
                            std::thread::spawn(move || {
                                let result = runner::execute(prepared, worker_control);
                                let _ = sender.send(result);
                            });
                            active = Some(ActiveRun {
                                record,
                                control: run_control,
                                result: receiver,
                            });
                        }
                        Err(error) => {
                            finish(
                                &database,
                                &events,
                                &record,
                                if run_control.is_cancelled() {
                                    "cancelled"
                                } else {
                                    "failed"
                                },
                                &error,
                                Vec::new(),
                                at,
                            )
                            .await;
                            *control.active.lock().expect("Scheduler control mutex") = None;
                        }
                    }
                }
                Ok(None) => (),
                Err(error) => {
                    log::error!("Scheduler cannot load waiting work: {error}");
                    crate::crash_reporting::report("scheduler.load_waiting", "failed");
                }
            }
        }
        if last_maintenance.elapsed() >= Duration::from_secs(3600) {
            let mut database = database.lock().await;
            if let Err(error) = database.prune_history(at).await {
                log::error!("Scheduler history cleanup failed: {error}");
                crate::crash_reporting::report("scheduler.history_cleanup", "failed");
            }
            match database.cleanup_snapshots().await {
                Ok(result) => {
                    for error in result.failures {
                        log::warn!("Report snapshot cleanup: {error}");
                    }
                }
                Err(error) => log::warn!("Report snapshot cleanup was skipped: {error}"),
            }
            last_maintenance = Instant::now();
        }
        relm4::tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Persists completion before emitting a user-visible lifecycle event.
async fn finish(
    database: &SharedDatabase,
    events: &mpsc::Sender<SchedulerEvent>,
    record: &RunRecord,
    status: &str,
    message: &str,
    outputs: Vec<PathBuf>,
    at: i64,
) {
    match status {
        "completed" => {
            let written: Vec<String> = outputs.iter().map(|output| output.display().to_string()).collect();
            log::info!("The scheduled run of \"{}\" finished ({status}): {}", record.job_name, written.join(", "));
        }
        "cancelled" => log::info!("The scheduled run of \"{}\" was cancelled", record.job_name),
        _ => log::warn!("The scheduled run of \"{}\" ended {status}: {message}", record.job_name),
    }
    if let Err(error) = database
        .lock()
        .await
        .finish_run(&record.id, status, message, &outputs, at)
        .await
    {
        log::error!("Unable to record run result: {error}");
        crate::crash_reporting::report("scheduler.record_result", "failed");
        return;
    }
    let _ = events.send(SchedulerEvent::Finished {
        id: record.id.clone(),
        name: record.job_name.clone(),
        status: status.into(),
        message: message.into(),
        outputs,
    });
}

/// Returns UTC epoch seconds; failure is fatal rather than backfilling from timestamp zero.
pub(crate) fn now() -> i64 {
    relm4::gtk::glib::DateTime::now_utc()
        .expect("System time must be valid")
        .to_unix()
}

#[cfg(test)]
mod tests {
    use super::SchedulerControl;

    /// Cancellation must latch before any query handle or worker exists.
    #[test]
    fn cancellation_during_preparation_is_retained_and_scoped_to_the_run() {
        let control = SchedulerControl::default();
        let first = control.begin("first");
        // History can expose a claimed job while its frozen report is still
        // being read. There is deliberately no database query to cancel yet.
        control.cancel("different");
        assert!(
            !first.is_cancelled(),
            "Other run IDs must not revoke this attempt"
        );
        control.cancel("first");
        assert!(
            first.is_cancelled(),
            "Preparation-time cancellation must reach the future worker"
        );
        let second = control.begin("second");
        control.cancel("first");
        assert!(
            !second.is_cancelled(),
            "A previous occurrence must not cancel its successor"
        );
    }

    /// Exit must cover both sides of publishing the preparation cancellation handle.
    #[test]
    fn shutdown_before_or_during_preparation_revokes_the_run() {
        let stopped = SchedulerControl::default();
        stopped.stop();
        assert!(
            stopped.begin("late").is_cancelled(),
            "Dispatch after a stop request must remain revoked"
        );
        let preparing = SchedulerControl::default();
        let run = preparing.begin("preparing");
        preparing.stop();
        assert!(
            run.is_cancelled(),
            "Exit while preparing must revoke the published handle"
        );
    }
}
