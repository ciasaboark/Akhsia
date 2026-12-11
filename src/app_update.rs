//! Checks the Akhsia release server for a newer version.
//!
//! Two kinds of program use this:
//!
//! - An AppImage (`APPIMAGE` is set by the AppImage runtime to the file that is running) is replaced in place. The
//!   download is verified against the public key built into the program before anything is installed, and a failed
//!   check leaves the installed copy unchanged.
//! - An installed Windows build (the NSIS installer) downloads the newer setup program and runs it. Before it runs, the
//!   download is verified against the public key built into the program, using the detached signature in the release
//!   manifest. A setup program that is unsigned, signed with another key, or changed after signing is never run.
//! - A Windows portable build (the `portable_config` feature) cannot replace itself. It only looks for a newer version
//!   and records it in the log, so that a later version can be offered to the user. Nothing is downloaded.
//!
//! `AKHSIA_UPDATE_URL` replaces the release server's address. It exists for testing against a local server.

use cargo_packager_updater::{Config, Update, UpdaterBuilder, semver::Version, url::Url};

/// The public key that release files are signed with, as cargo-packager writes it (base64 of the minisign file).
const UPDATE_PUBLIC_KEY: &str = include_str!("../packaging/update/akhsia-update.pub");

/// The release server's manifest.
const UPDATE_MANIFEST_URL: &str = "https://apps.phobotic.io/akhsia/releases/latest.json";

/// Starts the check on its own thread, so that startup does not wait for the network. Does nothing for other builds.
pub fn start_background_check() {
    if std::env::var_os("APPIMAGE").is_some() {
        spawn("update-install", check_and_install);
    } else if cfg!(all(windows, not(feature = "portable_config"))) {
        spawn("update-install", check_and_install);
    } else if cfg!(all(windows, feature = "portable_config")) {
        spawn("update-check", check_only);
    }
}

fn spawn(name: &str, check: fn() -> Result<(), Box<dyn std::error::Error>>) {
    let spawned = std::thread::Builder::new().name(name.into()).spawn(move || {
        if let Err(error) = check() {
            log::warn!("Update check failed: {error}");
        }
    });
    if let Err(error) = spawned {
        log::warn!("Unable to start the update check: {error}");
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

fn check_and_install() -> Result<(), Box<dyn std::error::Error>> {
    let Some(update) = latest_update()? else {
        log::info!("Akhsia is up to date");
        return Ok(());
    };
    log::info!("Installing Akhsia {} in place of {}", update.version, update.current_version);
    update.download_and_install()?;
    log::info!("Akhsia {} is installed and runs the next time it starts", update.version);
    Ok(())
}

fn check_only() -> Result<(), Box<dyn std::error::Error>> {
    match latest_update()? {
        Some(update) => log::info!("Akhsia {} is available from {}", update.version, update.download_url),
        None => log::info!("Akhsia is up to date"),
    }
    Ok(())
}
