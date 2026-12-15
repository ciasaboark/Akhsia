//! Keeps Akhsia up to date from the release server.
//!
//! Every package goes through one pipeline:
//!
//! 1. read the release manifest (`latest.json`, see [`manifest`]) and find this package's file in it,
//! 2. stop if the release is not newer, or if the user only wants to hear about it (the "Update available" notice),
//! 3. download the file, with its progress shown,
//! 4. check its signature against the public key built into the program; a file that is unsigned, signed with another
//!    key, or changed after signing is never written anywhere or run,
//! 5. check the loop guard: when the same file has already been tried from the same running version too many times,
//!    it is refused,
//! 6. let the package get the update ready ([`package::Package::prepare`]),
//! 7. record the attempt, then let the package put the update in place and restart.
//!
//! Only step 6 and 7 differ between packages: an AppImage replaces its file and relaunches itself, the NSIS setup
//! program runs after a countdown the user can cancel, and a portable folder hands the files to the updater helper.
//! [`package`] says how to add another, such as a macOS app bundle.
//!
//! The attempts are kept in the application database, so the count survives the restart that an install makes. Once
//! the program runs the offered version, its attempts are marked installed.
//!
//! Debug builds do not check at startup. `AKHSIA_UPDATE_URL` replaces the manifest's address, for testing against a
//! local server.

mod appimage;
mod manifest;
mod notices;
mod nsis;
mod package;
mod portable;
mod transfer;

use std::sync::OnceLock;
use std::time::Duration;

use relm4::tokio::runtime::Handle;
use semver::Version;

use crate::app_settings::UpdateAction;
use crate::application_database::updates::ATTEMPT_LIMIT;
use crate::application_services::SharedDatabase;
use manifest::{Offer, PackageFile};
use package::Package;

pub(crate) use notices::open_changelog;
#[cfg(all(windows, feature = "portable_config"))]
pub(crate) use portable::recover_interrupted_update;

/// The release server's manifest.
const MANIFEST_URL: &str = "https://apps.phobotic.io/akhsia/releases/latest.json";
/// Replaces [`MANIFEST_URL`], for testing against a local server.
const MANIFEST_OVERRIDE: &str = "AKHSIA_UPDATE_URL";
/// How long the "Checking for updates" notice shows before the check starts, so that it can be seen. It applies to
/// every check, startup and Check now alike.
const CHECK_DELAY: Duration = Duration::from_secs(2);
/// How long after startup the "Checking for updates" notice appears, so the window is up and settled first.
const NOTICE_DELAY_SECONDS: u32 = 3;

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

/// Records that the running version is installed, then starts the update check on its own thread, so that startup does
/// not wait for the network. Called once the database is open, in the primary process only.
pub fn start_background_check(database: SharedDatabase, runtime: Handle) {
    let running = env!("CARGO_PKG_VERSION");
    let marked = runtime.block_on(async { database.lock().await.mark_update_installed(running).await });
    match marked {
        Ok(0) => {}
        Ok(count) => log::info!("Akhsia {running} is the version an earlier update installed; {count} attempt(s) marked installed"),
        Err(error) => log::warn!("Unable to record the installed update: {error}"),
    }
    let _ = CONTEXT.set((database, runtime));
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
    let Some(package) = Package::detect() else {
        log::info!("Update check skipped: this copy was not installed from a package that can update itself");
        return;
    };
    // The notice waits until the window has been up for a few seconds. The check then starts after CHECK_DELAY, so the
    // notice is on screen before anything runs.
    relm4::gtk::glib::timeout_add_seconds_local_once(NOTICE_DELAY_SECONDS, move || {
        notices::announce_checking();
        spawn("update-check", move || {
            std::thread::sleep(CHECK_DELAY);
            match update(package, action) {
                Ok(()) => notices::end_check(),
                Err(message) => {
                    log::warn!("Update check failed: {message}. {}", explain(&message));
                    notices::announce_failed(&message);
                }
            }
        });
    });
}

/// Looks for a newer version now, whatever the startup setting. Reports the result through `on_done`, on the thread the
/// check ran on. Nothing is installed.
pub fn check_now(on_done: impl FnOnce(CheckOutcome) + Send + 'static) {
    notices::announce_checking();
    spawn("update-check-now", move || {
        std::thread::sleep(CHECK_DELAY);
        let outcome = match Package::detect() {
            None => CheckOutcome::Failed("Updates are not available for this build.".to_owned()),
            Some(package) => match newer_release(package) {
                Ok(Some((version, _))) => CheckOutcome::Available(version.to_string()),
                Ok(None) => CheckOutcome::UpToDate,
                Err(message) => CheckOutcome::Failed(message),
            },
        };
        notices::end_check();
        on_done(outcome);
    });
}

/// Installs the newest version now, as the user asked from the Updates page or the "Update available" notice. The
/// result is reported through `on_done` only when it fails.
pub fn install_now(on_done: impl FnOnce(CheckOutcome) + Send + 'static) {
    if CONTEXT.get().is_none() {
        on_done(CheckOutcome::Failed("The update service has not started.".to_owned()));
        return;
    }
    let Some(package) = Package::detect() else {
        on_done(CheckOutcome::Failed("Updates are not available for this build.".to_owned()));
        return;
    };
    spawn("update-install-now", move || {
        if let Err(message) = update(package, UpdateAction::Install) {
            log::warn!("Update failed: {message}. {}", explain(&message));
            notices::announce_failed(&message);
            on_done(CheckOutcome::Failed(message));
        }
    });
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(error) = std::thread::Builder::new().name(name.into()).spawn(work) {
        log::warn!("Unable to start the update check: {error}");
        notices::end_check();
    }
}

/// The release that is newer than this copy and has a file for `package`, if there is one.
fn newer_release(package: Package) -> Result<Option<(Version, PackageFile)>, String> {
    let url = std::env::var(MANIFEST_OVERRIDE).unwrap_or_else(|_| MANIFEST_URL.to_owned());
    let manifest = transfer::fetch_manifest(&url)?;
    let running =
        Version::parse(env!("CARGO_PKG_VERSION")).map_err(|error| format!("this program's version: {error}"))?;
    let key = package.manifest_key();
    Ok(match manifest.offer(&key, &running)? {
        Offer::UpToDate => None,
        Offer::NotForThisPackage(version) => {
            log::warn!("Akhsia {version} has no {key} release, so this copy is not updated");
            None
        }
        Offer::Newer(version, file) => Some((version, file)),
    })
}

/// The update pipeline: finds a newer release for `package` and acts on it as `action` says.
fn update(package: Package, action: UpdateAction) -> Result<(), String> {
    if action == UpdateAction::Ignore {
        return Ok(());
    }
    let Some((offered, file)) = newer_release(package)? else {
        log::info!("Akhsia is up to date");
        return Ok(());
    };
    let version = offered.to_string();
    let running = env!("CARGO_PKG_VERSION");
    if !package.accepts(&version) {
        return Ok(());
    }
    notices::announce_found(&version, action);
    if action == UpdateAction::Notify {
        log::info!("Akhsia {version} is available; this copy is {running}. It was not installed.");
        return Ok(());
    }
    let (database, runtime) = CONTEXT.get().cloned().ok_or_else(|| "the update service has not started".to_owned())?;
    let steps = package.steps();

    let bytes = transfer::download(&file.url, notices::announce_progress(&version))?;
    notices::announce_stage(&version, 2, steps, "Verifying signature");
    transfer::verify(&bytes, &file.signature)?;
    let sha256 = transfer::sha256_hex(&bytes);

    let attempts = runtime
        .block_on(async { database.lock().await.update_attempt_count(running, &version, &sha256).await })
        .map_err(|error| error.to_string())?;
    if attempts >= ATTEMPT_LIMIT {
        let detail = format!("{attempts} earlier attempts from {running} did not change the running version");
        runtime
            .block_on(async { database.lock().await.record_update_blocked(running, &version, &sha256, &detail).await })
            .map_err(|error| error.to_string())?;
        log::warn!(
            "Akhsia {version} has the SHA-256 {sha256}. It will not be tried again from {running}; a newer release, or a different file under this version, is tried again."
        );
        return Err(format!("Akhsia {version} was not installed: {detail}"));
    }

    let Some(install) = package.prepare(&version, bytes)? else {
        log::info!("The install of Akhsia {version} was cancelled");
        notices::end_install();
        return Ok(());
    };
    // Recorded before the install, because installing ends this process.
    runtime
        .block_on(async { database.lock().await.record_update_attempt(running, &version, &sha256).await })
        .map_err(|error| error.to_string())?;
    log::info!("Installing Akhsia {version} in place of {running} (attempt {} from {running}, SHA-256 {sha256})", attempts + 1);
    install()
}

/// The likely reason for a failure, in terms of what the user can check.
fn explain(message: &str) -> &'static str {
    let lower = message.to_ascii_lowercase();
    if lower.contains("signature") || lower.contains("public key") {
        "The download is not signed by the key built into this program, or it changed after it was signed. It was not run."
    } else if lower.contains("reach the release server") || lower.contains("download") {
        "The release server could not be reached, or it did not return a release. Check the network connection and the server address."
    } else if lower.contains("manifest") {
        "The release server's manifest could not be read. The server may be serving the wrong file."
    } else {
        "The update could not be completed. The log above has the details."
    }
}
