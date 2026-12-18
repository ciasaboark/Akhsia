//! Replaces the program files of a portable Akhsia install with a newer version, and starts the new version.
//!
//! Akhsia unpacks a verified update into a staging folder inside the install, starts this program, and exits. This
//! program then:
//!
//! 1. takes the update lock, and undoes any update that an earlier run left unfinished,
//! 2. checks the staged update, before it changes anything,
//! 3. waits for Akhsia to exit,
//! 4. replaces each program file, recording every change in a journal first,
//! 5. starts the new `Akhsia.exe` with the marker path in `AKHSIA_UPDATE_MARKER`, and waits for it to write the marker,
//! 6. commits the update. If the new version does not start, undoes the update from the journal and starts the old one.
//!
//! Only program files are replaced. The data, logs and settings of the install are never changed. Each run appends to
//! `logs\updater.log`, and writes the outcome to `logs\update-result.txt`.

mod lock;
mod swap;

#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

#[cfg(not(windows))]
mod platform {
    use std::io;
    use std::path::Path;
    use std::time::Duration;

    use crate::swap::Scheduler;

    /// Not available off Windows: the helper only runs for Windows portable installs.
    pub struct RestartScheduler;

    impl Scheduler for RestartScheduler {
        fn replace_at_restart(&mut self, _source: &Path, _target: &Path) -> io::Result<()> {
            Err(io::Error::other("Windows only"))
        }
        fn remove_at_restart(&mut self, _path: &Path) -> io::Result<()> {
            Err(io::Error::other("Windows only"))
        }
    }

    pub fn wait_for_exit(_process_id: u32, _timeout: Duration) -> io::Result<bool> {
        Err(io::Error::other("Windows only"))
    }
}

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use platform::RestartScheduler;

/// How long Akhsia has to close before the update is abandoned.
const EXIT_TIMEOUT: Duration = Duration::from_secs(60);
/// How long the new version has to write its start marker. A cold start of the app can take a while.
const START_TIMEOUT: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(250);
/// The exit code of a recovery that found an update still running. The program treats it as normal.
const BUSY_EXIT: i32 = 3;

struct Arguments {
    target: PathBuf,
    /// Only undo an interrupted update, then stop. Used when the app finds a journal at startup.
    recover_only: bool,
    wait_pid: u32,
    staging: PathBuf,
    marker: PathBuf,
    version: String,
}

fn parse() -> Result<Arguments, String> {
    let mut values = HashMap::new();
    let mut recover_only = false;
    let mut args = std::env::args().skip(1);
    while let Some(name) = args.next() {
        if name == "--recover" {
            recover_only = true;
            continue;
        }
        let value = args.next().ok_or_else(|| format!("{name} needs a value"))?;
        values.insert(name, value);
    }
    let take = |name: &str| values.get(name).cloned().ok_or_else(|| format!("{name} is required"));
    let target = PathBuf::from(take("--target")?);
    if recover_only {
        return Ok(Arguments {
            target,
            recover_only,
            wait_pid: 0,
            staging: PathBuf::new(),
            marker: PathBuf::new(),
            version: String::new(),
        });
    }
    Ok(Arguments {
        target,
        recover_only,
        wait_pid: take("--wait-pid")?
            .parse()
            .map_err(|_| "--wait-pid must be a process id".to_owned())?,
        staging: PathBuf::from(take("--staging")?),
        marker: PathBuf::from(take("--marker")?),
        version: take("--version")?,
    })
}

/// Appends timestamped lines to the updater's log.
struct Log {
    file: Option<fs::File>,
}

impl Log {
    fn open(path: &Path) -> Self {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let file = fs::OpenOptions::new().create(true).append(true).open(path).ok();
        Self { file }
    }

    fn line(&mut self, message: &str) {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        if let Some(file) = self.file.as_mut() {
            let _ = writeln!(file, "{seconds} {message}");
        }
    }
}

/// The environment variable that gives the new version the path of its start marker. It is not an argument, because a
/// path among the arguments is read as a file to open.
pub const MARKER_VARIABLE: &str = "AKHSIA_UPDATE_MARKER";

fn start_program_with_marker(target: &Path, marker: &Path) -> std::io::Result<Child> {
    Command::new(target.join(swap::PROGRAM_NAME)).env(MARKER_VARIABLE, marker).current_dir(target).spawn()
}

fn start_program(target: &Path, extra: &[&str]) -> std::io::Result<Child> {
    Command::new(target.join(swap::PROGRAM_NAME))
        .args(extra)
        .current_dir(target)
        .spawn()
}

/// Records the version that was rolled back. The program does not install that version again at its next start.
fn record_rollback(arguments: &Arguments) {
    let logs = arguments.target.join("logs");
    let _ = fs::create_dir_all(&logs);
    let _ = fs::write(logs.join("rolled-back.txt"), format!("{}\n", arguments.version));
}

/// Logs the old files that could not be removed yet. They are retried at the next start, so these are warnings.
fn log_warnings(log: &mut Log, warnings: &[String]) {
    for warning in warnings {
        log.line(&format!("WARNING: an old file was left behind, and will be removed later: {warning}"));
    }
}

/// Undoes the update from its journal, after the new version failed to start, and starts the old version again. The
/// returned message is the reason the update failed, with a note when the files could not all be restored.
fn roll_back(arguments: &Arguments, log: &mut Log, scheduler: &mut dyn swap::Scheduler, reason: String) -> String {
    record_rollback(arguments);
    match swap::recover(&arguments.target, scheduler) {
        Ok((_, warnings)) => {
            log.line("the previous files are back in place");
            log_warnings(log, &warnings);
            if let Err(error) = start_program(&arguments.target, &[]) {
                log.line(&format!("could not start the previous version: {error}"));
            }
            reason
        }
        Err(error) => {
            // Starting the old version on half-restored files would be worse than not starting anything.
            log.line(&format!("the previous files could not all be restored: {error}"));
            format!("{reason}. The previous files could not all be restored, so the install was left as it is: {error}")
        }
    }
}

/// Performs the update, or the recovery. Returns the message to record when it succeeds, or the reason it did not.
fn run(arguments: &Arguments, log: &mut Log) -> Result<String, String> {
    if !arguments.target.join(swap::PROGRAM_NAME).is_file() {
        return Err("the install folder has no Akhsia.exe, so nothing was changed".to_owned());
    }
    let is_running = |pid: u32| matches!(platform::wait_for_exit(pid, Duration::ZERO), Ok(false));
    let _lock = lock::acquire(&arguments.target.join("update.lock"), is_running)?;
    let mut scheduler = RestartScheduler;

    // An update that an earlier run did not finish is undone before anything else happens.
    let (undone, warnings) = swap::recover(&arguments.target, &mut scheduler)?;
    if undone {
        log.line("undid an update that did not finish");
    }
    log_warnings(log, &warnings);
    if arguments.recover_only {
        return Ok("recovery finished".to_owned());
    }

    // Everything that can refuse the update is checked before the install is changed.
    let files = swap::plan(&arguments.staging)?;
    if arguments.staging.join(swap::UPDATER_NAME).exists() {
        log.line("the update's copy of the updater is not used; the updater is not replaced yet");
    }

    log.line(&format!("waiting for process {} to exit", arguments.wait_pid));
    match platform::wait_for_exit(arguments.wait_pid, EXIT_TIMEOUT) {
        Ok(true) => {}
        Ok(false) => return Err("Akhsia did not close within a minute, so the update was not installed".to_owned()),
        Err(error) => return Err(format!("could not wait for Akhsia to close: {error}")),
    }

    log.line(&format!("replacing {} program files", files.len()));
    if let Err(error) = swap::apply(&arguments.staging, &arguments.target, &files, &mut scheduler) {
        log.line(&format!("could not replace a file: {error}"));
        return Err(roll_back(arguments, log, &mut scheduler, format!("could not replace a program file: {error}")));
    }

    let _ = fs::remove_file(&arguments.marker);
    log.line(&format!("starting Akhsia {}", arguments.version));
    let mut child = match start_program_with_marker(&arguments.target, &arguments.marker) {
        Ok(child) => child,
        Err(error) => {
            let reason = format!("could not start the new version: {error}");
            return Err(roll_back(arguments, log, &mut scheduler, reason));
        }
    };

    let started = Instant::now();
    loop {
        if arguments.marker.exists() {
            break;
        }
        if let Ok(Some(status)) = child.try_wait() {
            let reason = format!("the new version exited ({status}) before it started");
            return Err(roll_back(arguments, log, &mut scheduler, reason));
        }
        if started.elapsed() >= START_TIMEOUT {
            // The process is stopped and reaped before any file is restored, so that nothing it holds is still in use.
            let _ = child.kill();
            let _ = child.wait();
            let reason = format!(
                "the new version {} did not start within a minute, so the previous version was restored",
                arguments.version
            );
            return Err(roll_back(arguments, log, &mut scheduler, reason));
        }
        std::thread::sleep(POLL);
    }

    log.line("the new version started");
    match swap::commit(&arguments.target, &mut scheduler) {
        Ok(warnings) => log_warnings(log, &warnings),
        Err(error) => {
            // The new version is running, and the journal still lists the changes. Undoing them at the next start would
            // roll back a working version, so this is logged as an error for the user to see.
            log.line(&format!("ERROR: the update could not be committed, and may be undone at the next start: {error}"));
        }
    }
    let _ = fs::remove_dir_all(&arguments.staging);
    Ok(format!("installed {}", arguments.version))
}

fn main() {
    // `--check --staging <folder>`: tells the app whether an unpacked update can be installed, before the app exits.
    // Nothing is changed.
    if std::env::args().any(|argument| argument == "--check") {
        let staging = std::env::args().skip_while(|argument| argument != "--staging").nth(1);
        let Some(staging) = staging else {
            eprintln!("akhsia-updater: --check needs --staging");
            std::process::exit(2);
        };
        match swap::plan(Path::new(&staging)) {
            Ok(files) => {
                println!("ok {}", files.len());
                return;
            }
            Err(error) => {
                println!("refused {error}");
                std::process::exit(1);
            }
        }
    }
    let arguments = match parse() {
        Ok(arguments) => arguments,
        Err(error) => {
            eprintln!("akhsia-updater: {error}");
            std::process::exit(2);
        }
    };
    let mut log = Log::open(&arguments.target.join("logs").join("updater.log"));
    // A recovery started while an update is still running is left to that update. It is not an error, and it must not
    // overwrite the update's result.
    if arguments.recover_only
        && lock::is_held(&arguments.target.join("update.lock"), |pid| {
            matches!(platform::wait_for_exit(pid, Duration::ZERO), Ok(false))
        })
    {
        log.line("an update is still running, so recovery is left to it");
        std::process::exit(BUSY_EXIT);
    }
    let outcome = run(&arguments, &mut log);
    let result_path = arguments.target.join("logs").join("update-result.txt");
    let text = match &outcome {
        Ok(message) => format!("ok {message}\n"),
        Err(reason) => format!("failed {reason}\n"),
    };
    let _ = fs::create_dir_all(arguments.target.join("logs"));
    let _ = fs::write(&result_path, text);
    match outcome {
        Ok(message) => log.line(&message),
        Err(reason) => {
            log.line(&format!("failed: {reason}"));
            std::process::exit(1);
        }
    }
}
