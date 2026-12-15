//! Checks the Akhsia release server for a newer version.
//!
//! What a copy of the program does depends on how it was installed:
//!
//! - An AppImage (`APPIMAGE` is set by the AppImage runtime to the file that is running) is replaced in place. Only an
//!   AppImage release is accepted. The running copy keeps going from the old file, then counts down to a restart into
//!   the new one, which the user can put off until the next launch.
//! - An installed Windows build (the NSIS setup program) downloads the newer setup program and runs it. Only an NSIS
//!   release is accepted.
//! - A Windows portable build (the `portable_config` feature) cannot replace itself. It only looks for a newer version
//!   and records it in the log. Nothing is downloaded.
//!
//! Before anything is installed, the download is verified against the public key built into the program, using the
//! detached signature in the release manifest. A download that is unsigned, signed with another key, or changed after
//! signing is never run. Each failure is logged with the reason.
//!
//! Every install attempt is recorded in the application database before the installer starts. When the same download
//! has already been attempted from the same running version too many times, further attempts are refused and logged.
//! A restart is not a new attempt by itself: the count is kept in the database, so it survives the restart that the
//! installer makes. Once the program runs the offered version, its attempts are marked installed.
//!
//! Debug builds do not check for updates at all.
//!
//! `AKHSIA_UPDATE_URL` replaces the release server's address. It exists for testing against a local server.

use std::cell::Cell;
use std::sync::OnceLock;
use std::time::Duration;

use cargo_packager_updater::{Config, Update, UpdateFormat, UpdaterBuilder, semver::Version, url::Url};
use relm4::tokio::runtime::Handle;
use sha2::{Digest, Sha256};

use crate::app_settings::UpdateAction;
use crate::application_database::updates::ATTEMPT_LIMIT;
use crate::application_services::SharedDatabase;
use crate::ui::notifications::{self, Notice, NoticeAction, NoticeKind, NoticeProgress};

/// How long the "Checking for updates" notice shows before the check starts, so that it can be seen. It applies to
/// every check, startup and Check now alike.
const CHECK_DELAY: Duration = Duration::from_secs(2);

/// How long after startup the "Checking for updates" notice appears, so the window is up and settled first.
const NOTICE_DELAY_SECONDS: u32 = 3;

/// The notification shown while the startup check runs. It is taken down when the check ends.
const CHECK_ID: &str = "update-check";
/// The notification offering a release that was found but not installed.
const AVAILABLE_ID: &str = "update-available";
/// The notification that shows the download of a release, and its progress.
const DOWNLOAD_ID: &str = "update-download";
/// Progress is shown every this many bytes, so the stack is not redrawn for every chunk of a download.
const PROGRESS_STEP: u64 = 1024 * 1024;
/// The version being installed, while its install runs. A failure is reported only when this is set, so a check that
/// found nothing to install and then failed is only logged.
static PENDING_INSTALL: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// What a check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    /// This copy is the newest release.
    UpToDate,
    /// A newer release exists, with this version.
    Available(String),
    /// The check could not be completed, and the reason.
    Failed(String),
}

/// The database and runtime that the checks use. Set once, when the database opens at startup.
static CONTEXT: OnceLock<(SharedDatabase, Handle)> = OnceLock::new();

/// The public key that release files are signed with, as cargo-packager writes it (base64 of the minisign file).
const UPDATE_PUBLIC_KEY: &str = include_str!("../packaging/update/akhsia-update.pub");

/// The release server's manifest.
const UPDATE_MANIFEST_URL: &str = "https://apps.phobotic.io/akhsia/releases/latest.json";

/// The package this copy of the program was installed from. It decides which updates the copy looks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PackageSource {
    AppImage,
    NsisSetup,
    Portable,
    Other,
}

impl PackageSource {
    fn detect() -> Self {
        if std::env::var_os("APPIMAGE").is_some() {
            Self::AppImage
        } else if cfg!(all(windows, feature = "portable_config")) {
            Self::Portable
        } else if cfg!(windows) {
            Self::NsisSetup
        } else {
            Self::Other
        }
    }

    /// The release format this source installs, as the manifest names it. A portable build installs nothing.
    fn release_format(self) -> Option<UpdateFormat> {
        match self {
            Self::AppImage => Some(UpdateFormat::AppImage),
            Self::NsisSetup => Some(UpdateFormat::Nsis),
            Self::Portable | Self::Other => None,
        }
    }
}

/// Records that the running version is installed, then starts the update check on its own thread, so that startup does
/// not wait for the network. Called once the database is open, in the primary process only.
pub fn start_background_check(database: crate::application_services::SharedDatabase, runtime: Handle) {
    let running = env!("CARGO_PKG_VERSION");
    let marked = runtime.block_on(async { database.lock().await.mark_update_installed(running).await });
    match marked {
        Ok(0) => {}
        Ok(count) => log::info!("Akhsia {running} is the version an earlier update installed; {count} attempt(s) marked installed"),
        Err(error) => log::warn!("Unable to record the installed update: {error}"),
    }
    if cfg!(debug_assertions) {
        log::info!("Update check skipped: this is a debug build");
        return;
    }
    // Nothing runs at startup when the user has turned the check off, or has chosen to ignore updates.
    let settings = crate::app_settings::PreferenceStore::open_or_default().settings().updates.clone();
    if !settings.check_at_startup {
        log::info!("Update check at startup is turned off");
        return;
    }
    let action = settings.action();
    if action == UpdateAction::Ignore {
        return;
    }
    let _ = CONTEXT.set((database.clone(), runtime.clone()));
    // The notice waits until the window has been up for a few seconds. The check then starts after CHECK_DELAY, so the
    // notice is on screen before anything runs.
    relm4::gtk::glib::timeout_add_seconds_local_once(NOTICE_DELAY_SECONDS, move || {
        announce_checking();
        match PackageSource::detect() {
            source @ (PackageSource::AppImage | PackageSource::NsisSetup) => {
                spawn("update-install", move || check_and_install(source, &database, &runtime, action));
            }
            PackageSource::Portable => {
                spawn("update-portable", move || {
                    crate::portable_update::check_and_install(&database, &runtime, action).map_err(Into::into)
                });
            }
            PackageSource::Other => {}
        }
    });
}

/// Looks for a newer version now, whatever the startup setting. Reports the result through `on_done`, on the thread the
/// check ran on. Nothing is installed.
pub fn check_now(on_done: impl FnOnce(CheckOutcome) + Send + 'static) {
    announce_checking();
    let spawned = std::thread::Builder::new().name("update-check-now".into()).spawn(move || {
        std::thread::sleep(CHECK_DELAY);
        let outcome = match PackageSource::detect() {
            PackageSource::Portable => match crate::portable_update::available_version() {
                Ok(Some(version)) => CheckOutcome::Available(version),
                Ok(None) => CheckOutcome::UpToDate,
                Err(message) => CheckOutcome::Failed(message),
            },
            PackageSource::AppImage | PackageSource::NsisSetup => match latest_update() {
                Ok(Some(update)) => CheckOutcome::Available(update.version.to_string()),
                Ok(None) => CheckOutcome::UpToDate,
                Err(error) => CheckOutcome::Failed(error.to_string()),
            },
            PackageSource::Other => CheckOutcome::Failed("Updates are not available for this build.".to_owned()),
        };
        end_check();
        on_done(outcome);
    });
    if let Err(error) = spawned {
        log::warn!("Unable to start the update check: {error}");
        end_check();
    }
}

/// Installs the newest version now, as the user asked from the Updates page. The program exits when the install starts.
/// The result is reported through `on_done` only when it fails.
pub fn install_now(on_done: impl FnOnce(CheckOutcome) + Send + 'static) {
    let Some((database, runtime)) = CONTEXT.get().cloned() else {
        on_done(CheckOutcome::Failed("The update service has not started.".to_owned()));
        return;
    };
    let spawned = std::thread::Builder::new().name("update-install-now".into()).spawn(move || {
        let result: Result<(), Box<dyn std::error::Error>> = match PackageSource::detect() {
            source @ (PackageSource::AppImage | PackageSource::NsisSetup) => {
                check_and_install(source, &database, &runtime, UpdateAction::Install)
            }
            PackageSource::Portable => {
                crate::portable_update::check_and_install(&database, &runtime, UpdateAction::Install).map_err(Into::into)
            }
            PackageSource::Other => Err("Updates are not available for this build.".into()),
        };
        if let Err(error) = result {
            let message = error.to_string();
            announce_failed(&message);
            on_done(CheckOutcome::Failed(message));
        }
    });
    if let Err(error) = spawned {
        log::warn!("Unable to start the update: {error}");
    }
}

fn spawn(name: &str, check: impl FnOnce() -> Result<(), Box<dyn std::error::Error>> + Send + 'static) {
    let spawned = std::thread::Builder::new().name(name.into()).spawn(move || {
        std::thread::sleep(CHECK_DELAY);
        match check() {
            Ok(()) => end_check(),
            Err(error) => {
                let message = error.to_string();
                log::warn!("Update check failed: {message}. {}", explain(&message));
                announce_failed(&message);
            }
        }
    });
    if let Err(error) = spawned {
        log::warn!("Unable to start the update check: {error}");
    }
}

/// The likely reason for a failure, in terms of what the user can check.
fn explain(message: &str) -> &'static str {
    let lower = message.to_ascii_lowercase();
    if lower.contains("signature") || lower.contains("minisign") {
        "The download is not signed by the key built into this program, or it changed after it was signed. It was not run."
    } else if lower.contains("respond") || lower.contains("could not fetch") || lower.contains("network") {
        "The release server could not be reached, or it did not return a release. Check the network connection and the server address."
    } else if lower.contains("json") || lower.contains("version") {
        "The release server's manifest could not be read. The server may be serving the wrong file."
    } else {
        "The update could not be completed. The log above has the details."
    }
}

/// The newer version the release server offers, if there is one.
fn latest_update() -> Result<Option<Update>, Box<dyn std::error::Error>> {
    let endpoint = match std::env::var("AKHSIA_UPDATE_URL") {
        Ok(url) => Url::parse(&url)?,
        Err(_) => Url::parse(UPDATE_MANIFEST_URL)?,
    };
    let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let config = Config {
        endpoints: vec![endpoint],
        pubkey: UPDATE_PUBLIC_KEY.trim().to_string(),
        windows: None,
    };
    let updater = UpdaterBuilder::new(current, config).build()?;
    Ok(updater.check()?)
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn check_and_install(
    source: PackageSource,
    database: &SharedDatabase,
    runtime: &Handle,
    action: UpdateAction,
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(update) = latest_update()? else {
        log::info!("Akhsia is up to date");
        return Ok(());
    };
    let expected = source.release_format();
    let offered_format = update.format.to_string();
    if expected.map(|format| format.to_string()) != Some(offered_format.clone()) {
        log::warn!(
            "Akhsia {} is offered as a {offered_format} release, but this copy is installed from a {} package, so it was not installed",
            update.version,
            expected.map(|format| format.to_string()).unwrap_or_default()
        );
        return Ok(());
    }

    let offered = update.version.to_string();
    announce_found(&offered, action);
    if action == UpdateAction::Notify {
        log::info!("Akhsia {offered} is available; this copy is {}. It was not installed.", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let running = env!("CARGO_PKG_VERSION");
    // The signature is checked by the download, before anything is recorded or run. The download calls back once every
    // byte is in, just before it checks the signature.
    let verifying = offered.clone();
    let bytes = update.download_extended(announce_progress(&offered), move || {
        if source == PackageSource::AppImage {
            announce_stage(&verifying, 2, APPIMAGE_STEPS, "Verifying signature");
        }
    })?;
    let sha256 = sha256_hex(&bytes);

    let attempts = runtime.block_on(async {
        database.lock().await.update_attempt_count(running, &offered, &sha256).await
    })?;
    if attempts >= ATTEMPT_LIMIT {
        let detail = format!("{attempts} earlier attempts from {running} did not change the running version");
        runtime.block_on(async {
            database.lock().await.record_update_blocked(running, &offered, &sha256, &detail).await
        })?;
        log::warn!(
            "Akhsia {offered} was not installed: {detail}. The download has the SHA-256 {sha256}. It will not be tried again from {running}; a newer release, or a different file under this version, is tried again."
        );
        // Reported as a failure, as the portable path does, so the download notice gives way to the reason.
        return Err(format!("Akhsia {offered} was not installed: {detail}").into());
    }

    // The installer is an NSIS setup, which the user can back out of during the countdown. Other packages install at once.
    if source == PackageSource::NsisSetup && !wait_before_install(&offered) {
        log::info!("The install of Akhsia {offered} was cancelled, so it will not run");
        notifications::dismiss_from_any_thread(DOWNLOAD_ID);
        return Ok(());
    }

    // Recorded before the installer runs, because installing ends this process.
    runtime.block_on(async {
        database.lock().await.record_update_attempt(running, &offered, &sha256).await
    })?;
    log::info!("Installing Akhsia {offered} in place of {running} (attempt {} from {running}, SHA-256 {sha256})", attempts + 1);
    if source == PackageSource::AppImage {
        announce_stage(&offered, 3, APPIMAGE_STEPS, "Installing update");
    }
    update.install(bytes)?;
    // The installer ends this process on Windows. An AppImage is replaced while this copy keeps running from the old
    // file, so the new version starts at the restart, or at the next launch if the user puts the restart off.
    if source == PackageSource::AppImage {
        log::info!("Akhsia {offered} is installed at {}", std::env::var("APPIMAGE").unwrap_or_default());
        pending().take();
        announce_restart(&offered, APPIMAGE_STEPS);
    }
    Ok(())
}

/// How long the user has to back out of an installer that is ready to run.
const INSTALL_DELAY_SECONDS: u32 = 10;
const COUNTDOWN_WAITING: u8 = 0;
const COUNTDOWN_CANCELLED: u8 = 1;
const COUNTDOWN_INSTALL_NOW: u8 = 2;
static COUNTDOWN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(COUNTDOWN_WAITING);

/// Shows the countdown before an installer runs. Returns true when it should run: when the countdown ends, or when the
/// user chooses "Install now". Returns false when the user chooses "Cancel". Runs on the update thread.
fn wait_before_install(version: &str) -> bool {
    use std::sync::atomic::Ordering;
    COUNTDOWN.store(COUNTDOWN_WAITING, Ordering::SeqCst);
    let shown = version.to_owned();
    relm4::gtk::glib::MainContext::default().invoke(move || countdown_install(shown, INSTALL_DELAY_SECONDS));
    let deadline = std::time::Instant::now() + Duration::from_secs(u64::from(INSTALL_DELAY_SECONDS));
    loop {
        match COUNTDOWN.load(Ordering::SeqCst) {
            COUNTDOWN_CANCELLED => return false,
            COUNTDOWN_INSTALL_NOW => return true,
            _ => {}
        }
        if std::time::Instant::now() >= deadline {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn countdown_install(version: String, remaining: u32) {
    use std::sync::atomic::Ordering;
    if remaining == 0 || COUNTDOWN.load(Ordering::SeqCst) != COUNTDOWN_WAITING {
        return;
    }
    let shown = version.clone();
    notifications::show_from_any_thread(move || {
        Notice::new(NoticeKind::Info, format!("Installing Akhsia {shown} in {remaining} seconds"))
            .body("The download is verified. Cancel to keep the current version.")
            .id(DOWNLOAD_ID)
            .action(NoticeAction::new("Cancel", || COUNTDOWN.store(COUNTDOWN_CANCELLED, Ordering::SeqCst)).keeps_open())
            .action(NoticeAction::new("Install now", || COUNTDOWN.store(COUNTDOWN_INSTALL_NOW, Ordering::SeqCst)).suggested())
    });
    relm4::gtk::glib::timeout_add_seconds_local_once(1, move || countdown_install(version, remaining - 1));
}

/// The changelog page, built from CHANGELOG.md by the documentation site (docs/hooks/changelog.py).
const CHANGELOG_URL: &str = "https://apps.phobotic.io/akhsia/docs/changelog.html";

/// Opens the changelog.
pub(crate) fn open_changelog() {
    if let Err(error) = relm4::gtk::gio::AppInfo::launch_default_for_uri(
        CHANGELOG_URL,
        None::<&relm4::gtk::gio::AppLaunchContext>,
    ) {
        log::warn!("Unable to open the changelog: {error}");
    }
}

fn pending() -> std::sync::MutexGuard<'static, Option<String>> {
    PENDING_INSTALL.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Shows that a check is running. It is taken down by [`end_check`], [`announce_found`] or [`announce_failed`].
pub(crate) fn announce_checking() {
    notifications::show_from_any_thread(|| {
        Notice::new(NoticeKind::Info, "Checking for updates")
            .id(CHECK_ID)
            .not_closable()
            .progress(NoticeProgress::Pulsing)
    });
}

/// Takes down the notification that a check is running. Does nothing if it is gone already.
pub(crate) fn end_check() {
    notifications::dismiss_from_any_thread(CHECK_ID);
}

/// Shows that a newer version was found. With `Notify` it is offered, with a button that installs it. With `Install`
/// its download is shown, and then its progress, until the install starts the program's exit.
pub(crate) fn announce_found(version: &str, action: UpdateAction) {
    end_check();
    let version = version.to_owned();
    match action {
        UpdateAction::Ignore => {}
        UpdateAction::Notify => notifications::show_from_any_thread(move || {
            Notice::new(NoticeKind::Info, "Update available")
                .body(format!("A new version of Akhsia is available. Install version {version} now?"))
                .id(AVAILABLE_ID)
                .action(NoticeAction::new("View changelog", open_changelog).keeps_open())
                .action(NoticeAction::new("Install", || install_now(|_| {})).suggested())
        }),
        UpdateAction::Install => {
            *pending() = Some(version.clone());
            notifications::show_from_any_thread(move || {
                Notice::new(NoticeKind::Info, format!("Downloading Akhsia {version}"))
                    .body("Starting the download.")
                    .id(DOWNLOAD_ID)
                    .not_closable()
                    .progress(NoticeProgress::Pulsing)
            });
        }
    }
}

/// The progress callback for a download of `version`: it shows the download's size as it grows. Each chunk the
/// download reads is passed to it, with the total size when the server gives one.
pub(crate) fn announce_progress(version: &str) -> impl Fn(usize, Option<u64>) {
    let version = version.to_owned();
    let received = Cell::new(0u64);
    let reported = Cell::new(0u64);
    move |chunk, total| {
        let now = received.get() + chunk as u64;
        received.set(now);
        let finished = total.is_some_and(|total| now >= total);
        if !finished && now.saturating_sub(reported.get()) < PROGRESS_STEP {
            return;
        }
        reported.set(now);
        let (body, progress) = match total {
            Some(total) if total > 0 => (
                format!("{} of {}", megabytes(now), megabytes(total)),
                NoticeProgress::Fraction(now as f64 / total as f64),
            ),
            _ => (format!("{} downloaded", megabytes(now)), NoticeProgress::Pulsing),
        };
        let version = version.clone();
        notifications::show_from_any_thread(move || {
            Notice::new(NoticeKind::Info, format!("Downloading Akhsia {version}"))
                .body(body)
                .id(DOWNLOAD_ID)
                .not_closable()
                .progress(progress)
        });
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.0)
}

/// How many steps a portable install shows: download, verify, extract, install, restart.
pub(crate) const PORTABLE_STEPS: usize = 5;
/// How many steps an AppImage install shows: download, verify, install, restart.
const APPIMAGE_STEPS: usize = 4;
/// How long the countdown runs before the restart, unless the user asks for it sooner.
const RESTART_SECONDS: u32 = 10;
/// Set when the user puts the restart off, which stops the countdown.
static RESTART_DEFERRED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Set once the restart has begun, so that a second click or the end of the countdown does not start it again.
static RESTARTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Shows one step of an install that is not a download, as "Step n of `steps`".
pub(crate) fn announce_stage(version: &str, step: usize, steps: usize, text: &'static str) {
    let version = version.to_owned();
    notifications::show_from_any_thread(move || {
        Notice::new(NoticeKind::Info, format!("Installing Akhsia {version}"))
            .body(format!("Step {step} of {steps}: {text}"))
            .id(DOWNLOAD_ID)
            .not_closable()
            .progress(NoticeProgress::Pulsing)
    });
}

/// Starts the restart that the installed update needs. It counts down on the notice, and the user can restart at once.
/// On Windows, restarting ends this copy, and the updater then replaces the program files and starts the new version.
/// An AppImage is already replaced, so the user may also put the restart off: the new version starts at the next launch.
pub(crate) fn announce_restart(version: &str, steps: usize) {
    let version = version.to_owned();
    RESTART_DEFERRED.store(false, std::sync::atomic::Ordering::SeqCst);
    relm4::gtk::glib::MainContext::default().invoke(move || countdown_restart(version, steps, RESTART_SECONDS));
}

fn countdown_restart(version: String, steps: usize, remaining: u32) {
    if RESTART_DEFERRED.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    if remaining == 0 {
        restart_now();
        return;
    }
    let shown = version.clone();
    let can_wait = PackageSource::detect() == PackageSource::AppImage;
    notifications::show_from_any_thread(move || {
        let notice = Notice::new(NoticeKind::Success, format!("Akhsia {shown} is installed"))
            .body(format!(
                "Step {steps} of {steps}: restarting in {remaining} {}.",
                if remaining == 1 { "second" } else { "seconds" }
            ))
            .id(DOWNLOAD_ID);
        let notice = if can_wait {
            notice.action(NoticeAction::new("Later", || {
                RESTART_DEFERRED.store(true, std::sync::atomic::Ordering::SeqCst);
                log::info!("The restart into the new version was put off until the next launch");
            }))
        } else {
            notice
        };
        notice.action(NoticeAction::new("Restart now", restart_now).suggested())
    });
    relm4::gtk::glib::timeout_add_seconds_local_once(1, move || countdown_restart(version, steps, remaining - 1));
}

/// Ends this copy through GTK, so that its session bus connection is closed cleanly. On Windows the updater waits for
/// this copy to exit, then replaces the program files and starts the new version. An AppImage has no updater, so a
/// relauncher is started first. If GTK has not finished quitting after a few seconds, the process ends anyway, so
/// nothing is left waiting.
fn restart_now() {
    if RESTARTING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    if PackageSource::detect() == PackageSource::AppImage {
        relaunch_appimage_after_exit();
    }
    relm4::gtk::prelude::ApplicationExt::quit(&relm4::main_application());
    relm4::gtk::glib::timeout_add_seconds_local_once(5, || std::process::exit(0));
}

/// How long the relauncher waits for this copy to exit before it gives up, in tenths of a second.
const RELAUNCH_PATIENCE_TENTHS: u32 = 300;

/// Starts a shell that waits for this process to exit and then runs the AppImage file, which now holds the new version.
///
/// The new copy must not start while this one runs: it would find this copy's instance lock, hand its launch to it,
/// and exit. A child process outlives its parent on Linux, so no double fork is needed. The shell gets its own process
/// group so that a terminal closing does not take it down, and no standard streams, so it holds nothing open. The
/// instance lock is not inherited, because Rust opens files close-on-exec.
///
/// The AppImage runtime of this copy set variables that point into its mount, which goes away when this copy exits.
/// Those entries are taken out, and the new copy's runtime sets its own. For the same reason the shell does not start
/// in this copy's working directory.
#[cfg(unix)]
fn relaunch_appimage_after_exit() {
    use std::os::unix::process::CommandExt;
    let Some(appimage) = std::env::var_os("APPIMAGE") else {
        return;
    };
    let script = r#"i=0; while kill -0 "$1" 2>/dev/null && [ "$i" -lt "$2" ]; do sleep 0.1; i=$((i+1)); done; exec "$3""#;
    let mut command = std::process::Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(script)
        .arg("akhsia-relaunch")
        .arg(std::process::id().to_string())
        .arg(RELAUNCH_PATIENCE_TENTHS.to_string())
        .arg(&appimage)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0);
    // The AppImage's launcher changes into its own mount, and a working directory there would keep the old mount busy
    // after this copy exits. The relauncher starts where the user launched the program (`OWD`, set by the runtime).
    let start_in = std::env::var_os("OWD")
        .or_else(|| std::env::var_os("HOME"))
        .map(std::path::PathBuf::from)
        .filter(|dir| dir.is_dir())
        .unwrap_or_else(|| std::path::PathBuf::from("/"));
    command.current_dir(start_in);
    // The AppImage runtime keeps a pipe open in this copy and unmounts once it closes. Handles that are not
    // close-on-exec would pass it to the relauncher, and on to the new copy, so the old mount would stay until the new
    // copy exits. Every handle above the standard streams is closed before the shell runs.
    // SAFETY: the closure runs in the forked child before exec, and only makes system calls that are safe there.
    unsafe {
        command.pre_exec(|| {
            close_inherited_handles();
            Ok(())
        });
    }
    for name in ["APPDIR", "APPIMAGE", "ARGV0", "OWD"] {
        command.env_remove(name);
    }
    if let Some(appdir) = std::env::var_os("APPDIR").and_then(|dir| dir.into_string().ok()).filter(|dir| !dir.is_empty())
    {
        for (name, value) in std::env::vars() {
            if !value.contains(&appdir) {
                continue;
            }
            let kept: Vec<&str> = value.split(':').filter(|part| !part.starts_with(&appdir)).collect();
            if kept.iter().all(|part| part.is_empty()) {
                command.env_remove(&name);
            } else {
                command.env(&name, kept.join(":"));
            }
        }
    }
    match command.spawn() {
        Ok(child) => log::info!("Started the relauncher (process {}) for {}", child.id(), appimage.to_string_lossy()),
        Err(error) => log::warn!("Unable to start the relauncher, so the new version starts at the next launch: {error}"),
    }
}

/// Closes every file handle from 3 up, in a child between fork and exec. Uses close_range where the kernel has it
/// (Linux 5.9 and later), and otherwise closes each handle up to the process's limit. Neither allocates.
#[cfg(unix)]
fn close_inherited_handles() {
    // SAFETY: close_range and close only release handles in this (child) process.
    unsafe {
        #[cfg(target_os = "linux")]
        if libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 0u32) == 0 {
            return;
        }
        let limit = match libc::sysconf(libc::_SC_OPEN_MAX) {
            limit if limit > 3 => limit.min(65_536) as libc::c_int,
            _ => 1024,
        };
        for handle in 3..limit {
            libc::close(handle);
        }
    }
}

#[cfg(not(unix))]
fn relaunch_appimage_after_exit() {}

/// Reports a failed check or install. Only an install that was announced shows an error; a check that failed before
/// anything was found is logged alone, so that a missing network does not show a notice at every start.
pub(crate) fn announce_failed(message: &str) {
    end_check();
    let Some(version) = pending().take() else {
        return;
    };
    notifications::dismiss_from_any_thread(DOWNLOAD_ID);
    let message = message.to_owned();
    notifications::show_from_any_thread(move || {
        Notice::new(NoticeKind::Error, format!("Akhsia {version} was not installed"))
            .body(message)
            .transient(Duration::from_secs(20))
    });
}

