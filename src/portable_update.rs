//! Installs a newer portable release in place.
//!
//! The portable release is a zip of the program files. Its manifest is `latest-portable.json`, beside the NSIS manifest,
//! and names the zip and its minisign signature. The steps are:
//!
//! 1. read the manifest, and stop if its version is not newer than this copy,
//! 2. download the zip, and check its signature against the key built into the program,
//! 3. record the attempt in the loop guard, as the installer path does,
//! 4. unpack the zip into `update-staging` inside the install folder, and ask the updater helper to check it,
//! 5. start the updater helper, which replaces the program files once this copy has exited, and exit.
//!
//! The helper, not this program, changes the install. Startup runs the helper's recovery when an interrupted update
//! left a journal behind.

use std::fs::{self, File};
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use base64::Engine;
use cargo_packager_updater::semver::Version;
use minisign_verify::{PublicKey, Signature};
use relm4::tokio::runtime::Handle;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::app_settings::UpdateAction;
use crate::application_database::updates::ATTEMPT_LIMIT;
use crate::application_services::SharedDatabase;

/// The public key the release is signed with, as base64 of the minisign key file.
const PUBLIC_KEY: &str = include_str!("../packaging/update/akhsia-update.pub");
/// The release server's portable manifest.
const MANIFEST_URL: &str = "https://apps.phobotic.io/akhsia/releases/latest-portable.json";
/// Overrides the manifest address, for testing against a local server.
const MANIFEST_OVERRIDE: &str = "AKHSIA_PORTABLE_UPDATE_URL";
/// A release larger than this is refused rather than downloaded.
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;
const STAGING: &str = "update-staging";
const HELPER: &str = "akhsia-updater.exe";
const MARKER: &str = "update-start.marker";
const JOURNAL: &str = "update-backup/journal.txt";

#[derive(Deserialize)]
struct Manifest {
    version: String,
    url: String,
    /// The minisign signature file of the zip, as base64.
    signature: String,
}

/// The folder the program runs from, which is the portable install.
fn install_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|error| format!("cannot find the program folder: {error}"))?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "cannot find the program folder".to_owned())
}

/// A command that runs without a console window, for the helper.
fn helper_command(install: &Path) -> Command {
    let mut command = Command::new(install.join(HELPER));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW
        command.creation_flags(0x0800_0000);
    }
    command
}

/// The newer portable release's version, if there is one. Nothing is downloaded.
pub fn available_version() -> Result<Option<String>, String> {
    let (_, running, offered) = read_manifest()?;
    Ok((offered > running).then(|| offered.to_string()))
}

/// Reads the manifest and compares its version with this copy's.
fn read_manifest() -> Result<(Manifest, Version, Version), String> {
    let manifest_url = std::env::var(MANIFEST_OVERRIDE).unwrap_or_else(|_| MANIFEST_URL.to_owned());
    let manifest: Manifest = fetch_manifest(&manifest_url)?;
    let running = Version::parse(env!("CARGO_PKG_VERSION")).map_err(|error| format!("this program's version: {error}"))?;
    let offered = Version::parse(&manifest.version)
        .map_err(|error| format!("the manifest's version {:?}: {error}", manifest.version))?;
    Ok((manifest, running, offered))
}

/// Checks for a newer portable release and acts on it as `action` says. `Notify` only reports the release. `Install`
/// installs it, and the program then exits so that the updater can replace its files; an error is returned otherwise.
pub fn check_and_install(database: &SharedDatabase, runtime: &Handle, action: UpdateAction) -> Result<(), String> {
    if action == UpdateAction::Ignore {
        return Ok(());
    }
    let (manifest, running, offered) = read_manifest()?;
    let running_text: &str = env!("CARGO_PKG_VERSION");
    if offered <= running {
        log::info!("Akhsia is up to date");
        return Ok(());
    }
    let offered_text = offered.to_string();
    // A version that the updater just rolled back is not tried again, or the same failure would repeat at every start.
    if rolled_back_version().as_deref() == Some(offered_text.as_str()) {
        log::warn!("Akhsia {offered_text} was rolled back after it failed to start, so it is not installed again");
        return Ok(());
    }
    crate::app_update::announce_found(&offered_text, action);
    if action == UpdateAction::Notify {
        log::info!("Akhsia {offered} is available; this copy is {running_text}. It was not installed.");
        return Ok(());
    }

    let install = install_dir()?;
    let bytes = download(&manifest.url, crate::app_update::announce_progress(&offered_text))?;
    crate::app_update::announce_stage(&offered_text, 2, crate::app_update::PORTABLE_STEPS, "Verifying signature");
    verify(&bytes, &manifest.signature)?;
    let sha256 = sha256_hex(&bytes);

    // The same loop guard as the installer path: a release that keeps failing to change the running version stops.
    let attempts = runtime
        .block_on(async { database.lock().await.update_attempt_count(running_text, &offered_text, &sha256).await })
        .map_err(|error| error.to_string())?;
    if attempts >= ATTEMPT_LIMIT {
        let detail = format!("{attempts} earlier attempts from {running_text} did not change the running version");
        runtime
            .block_on(async {
                database
                    .lock()
                    .await
                    .record_update_blocked(running_text, &offered_text, &sha256, &detail)
                    .await
            })
            .map_err(|error| error.to_string())?;
        return Err(format!("Akhsia {offered_text} was not installed: {detail}"));
    }

    let staging = install.join(STAGING);
    crate::app_update::announce_stage(&offered_text, 3, crate::app_update::PORTABLE_STEPS, "Extracting archive");
    unpack(&bytes, &staging)?;
    crate::app_update::announce_stage(&offered_text, 4, crate::app_update::PORTABLE_STEPS, "Installing update");
    check_with_helper(&install, &staging)?;

    runtime
        .block_on(async { database.lock().await.record_update_attempt(running_text, &offered_text, &sha256).await })
        .map_err(|error| error.to_string())?;
    log::info!(
        "Installing Akhsia {offered_text} in place of {running_text} (attempt {} from {running_text}, SHA-256 {sha256})",
        attempts + 1
    );
    start_helper(&install, &staging, &offered_text)?;
    // The helper replaces the files once this process has gone. It waits for the restart, which the notice counts down
    // to; nothing else in the program may write to the program files before then.
    crate::app_update::announce_restart(&offered_text, crate::app_update::PORTABLE_STEPS);
    Ok(())
}

/// The version the updater last rolled back, if it recorded one.
fn rolled_back_version() -> Option<String> {
    let path = install_dir().ok()?.join("logs").join("rolled-back.txt");
    std::fs::read_to_string(path).ok().map(|text| text.trim().to_owned())
}

/// Undoes an update that was interrupted, before the program starts. Runs only when a journal is present.
pub fn recover_interrupted_update() {
    let Ok(install) = install_dir() else {
        return;
    };
    if !install.join(JOURNAL).exists() {
        return;
    }
    log::warn!("An earlier update did not finish; undoing it before starting");
    match helper_command(&install).arg("--recover").arg("--target").arg(&install).status() {
        Ok(status) if status.success() => log::info!("The interrupted update was undone"),
        // The update that is still running finishes the job, so this is not an error.
        Ok(status) if status.code() == Some(3) => log::info!("An update is still finishing; it is left to finish"),
        Ok(status) => log::error!("The interrupted update could not be undone: the updater exited with {status}"),
        Err(error) => log::error!("The interrupted update could not be undone: {error}"),
    }
}

fn fetch_manifest(url: &str) -> Result<Manifest, String> {
    let mut response = ureq::get(url)
        .config()
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .call()
        .map_err(|error| format!("could not reach the release server: {error}"))?;
    response
        .body_mut()
        .read_json::<Manifest>()
        .map_err(|error| format!("the release manifest could not be read: {error}"))
}

/// Downloads the release. `progress` is told each chunk as it arrives, with the total size when the server gives one.
fn download(url: &str, progress: impl Fn(usize, Option<u64>)) -> Result<Vec<u8>, String> {
    use std::io::Read;

    let mut response = ureq::get(url)
        .config()
        .timeout_global(Some(Duration::from_secs(900)))
        .build()
        .call()
        .map_err(|error| format!("could not download the release: {error}"))?;
    let total = response.body().content_length();
    let mut reader = response.body_mut().with_config().limit(MAX_DOWNLOAD).reader();
    let mut bytes = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let read = reader.read(&mut chunk).map_err(|error| format!("the release download failed: {error}"))?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..read]);
        progress(read, total);
    }
    Ok(bytes)
}

/// Checks the zip against the built-in key. A zip that is unsigned, signed by another key, or changed after signing is
/// refused before anything is unpacked.
fn verify(bytes: &[u8], signature_base64: &str) -> Result<(), String> {
    let key_text = decode_base64(PUBLIC_KEY.trim())?;
    let key = PublicKey::decode(&key_text).map_err(|error| format!("the built-in public key cannot be read: {error}"))?;
    let signature_text = decode_base64(signature_base64.trim())?;
    let signature = Signature::decode(&signature_text)
        .map_err(|error| format!("the release signature cannot be read: {error}"))?;
    key.verify(bytes, &signature, true)
        .map_err(|error| format!("the release signature does not match, so the release was not installed: {error}"))
}

fn decode_base64(text: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(text)
        .map_err(|error| format!("base64 could not be decoded: {error}"))?;
    String::from_utf8(bytes).map_err(|error| format!("base64 is not text: {error}"))
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Unpacks the zip into the staging folder. An entry that would land outside that folder, or that is a link, stops the
/// unpacking.
fn unpack(bytes: &[u8], staging: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(staging);
    fs::create_dir_all(staging).map_err(|error| format!("could not create the update folder: {error}"))?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| format!("the release is not a readable zip: {error}"))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("the release zip could not be read: {error}"))?;
        let Some(relative) = entry.enclosed_name() else {
            return Err(format!("the release has an unsafe file name: {}", entry.name()));
        };
        // Unix mode bits are kept by zip tools. A link would point outside the update, so it is refused.
        if entry.unix_mode().is_some_and(|mode| mode & 0o170000 == 0o120000) {
            return Err(format!("the release contains a link, which is not allowed: {}", entry.name()));
        }
        let target = staging.join(&relative);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|error| format!("could not create a folder: {error}"))?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("could not create a folder: {error}"))?;
        }
        let mut file = File::create(&target).map_err(|error| format!("could not write {}: {error}", target.display()))?;
        io::copy(&mut entry, &mut file).map_err(|error| format!("could not write {}: {error}", target.display()))?;
        file.sync_all().map_err(|error| format!("could not save {}: {error}", target.display()))?;
    }
    Ok(())
}

/// Asks the helper whether the unpacked update can be installed. The program has not changed anything yet, so a refusal
/// leaves the running copy as it is.
fn check_with_helper(install: &Path, staging: &Path) -> Result<(), String> {
    let output = helper_command(install)
        .arg("--check")
        .arg("--staging")
        .arg(staging)
        .output()
        .map_err(|error| format!("the updater could not be run: {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("the update was refused: {}", text.strip_prefix("refused ").unwrap_or(&text)))
    }
}

/// Starts the helper that replaces the files, and waits for nothing: it waits for this process to exit.
fn start_helper(install: &Path, staging: &Path, version: &str) -> Result<(), String> {
    helper_command(install)
        .arg("--target")
        .arg(install)
        .arg("--wait-pid")
        .arg(std::process::id().to_string())
        .arg("--staging")
        .arg(staging)
        .arg("--marker")
        .arg(install.join(MARKER))
        .arg("--version")
        .arg(version)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("the updater could not be started: {error}"))
}
