//! Checks the Akhsia release server for a newer AppImage and installs it.
//!
//! Only an AppImage can be replaced in place, so the check runs only when the program was started from one: the
//! AppImage runtime sets `APPIMAGE` to the file that is running. The download is verified against the public key
//! built into the program before anything is installed, and a failed check leaves the installed copy unchanged.
//!
//! `AKHSIA_UPDATE_URL` replaces the release server's address. It exists for testing against a local server.

use cargo_packager_updater::{Config, UpdaterBuilder, semver::Version, url::Url};

/// The public key that release files are signed with, as cargo-packager writes it (base64 of the minisign file).
const UPDATE_PUBLIC_KEY: &str = include_str!("../packaging/update/akhsia-update.pub");

/// The release server's manifest.
const UPDATE_MANIFEST_URL: &str = "https://apps.phobotic.io/akhsia/releases/latest.json";

/// Starts the check on its own thread, so that startup does not wait for the network.
pub fn start_background_check() {
    if std::env::var_os("APPIMAGE").is_none() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("update-check".into())
        .spawn(|| {
            if let Err(error) = check_and_install() {
                log::warn!("Update check failed: {error}");
            }
        });
    if let Err(error) = spawned {
        log::warn!("Unable to start the update check: {error}");
    }
}

fn check_and_install() -> Result<(), Box<dyn std::error::Error>> {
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
    let Some(update) = updater.check()? else {
        log::info!("Akhsia is up to date");
        return Ok(());
    };
    log::info!("Installing Akhsia {} in place of {}", update.version, update.current_version);
    update.download_and_install()?;
    log::info!("Akhsia {} is installed and runs the next time it starts", update.version);
    Ok(())
}
