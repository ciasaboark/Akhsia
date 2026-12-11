//! Checks the Akhsia release server for a newer version.
//!
//! What a copy of the program does depends on how it was installed:
//!
//! - An AppImage (`APPIMAGE` is set by the AppImage runtime to the file that is running) is replaced in place. Only an
//!   AppImage release is accepted.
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

use std::sync::Arc;

use cargo_packager_updater::{Config, Update, UpdateFormat, UpdaterBuilder, semver::Version, url::Url};
use relm4::tokio::{runtime::Handle, sync::Mutex};
use sha2::{Digest, Sha256};

use crate::application_database::ApplicationDatabase;
use crate::application_database::updates::ATTEMPT_LIMIT;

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
    match PackageSource::detect() {
        source @ (PackageSource::AppImage | PackageSource::NsisSetup) => {
            spawn("update-install", move || check_and_install(source, &database, &runtime));
        }
        PackageSource::Portable => spawn("update-check", check_only),
        PackageSource::Other => {}
    }
}

fn spawn(name: &str, check: impl FnOnce() -> Result<(), Box<dyn std::error::Error>> + Send + 'static) {
    let spawned = std::thread::Builder::new().name(name.into()).spawn(move || {
        if let Err(error) = check() {
            let message = error.to_string();
            log::warn!("Update check failed: {message}. {}", explain(&message));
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
    database: &crate::application_services::SharedDatabase,
    runtime: &Handle,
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

    let running = env!("CARGO_PKG_VERSION");
    let offered = update.version.to_string();
    // The signature is checked here, before anything is recorded or run.
    let bytes = update.download()?;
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
        return Ok(());
    }

    // Recorded before the installer runs, because installing ends this process.
    runtime.block_on(async {
        database.lock().await.record_update_attempt(running, &offered, &sha256).await
    })?;
    log::info!("Installing Akhsia {offered} in place of {running} (attempt {} from {running}, SHA-256 {sha256})", attempts + 1);
    update.install(bytes)?;
    Ok(())
}

fn check_only() -> Result<(), Box<dyn std::error::Error>> {
    match latest_update()? {
        Some(update) => log::info!("Akhsia {} is available from {}", update.version, update.download_url),
        None => log::info!("Akhsia is up to date"),
    }
    Ok(())
}
