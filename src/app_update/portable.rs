//! Installing an update into a Windows portable folder.
//!
//! The portable release is a zip of the program files. Once it is downloaded and verified:
//!
//! 1. it is unpacked into `update-staging` inside the install folder, and the updater helper is asked to check it,
//! 2. the attempt is recorded in the loop guard,
//! 3. the helper is started; it replaces the program files once this copy has exited, and starts the new version.
//!
//! The helper, not this program, changes the install. Startup runs the helper's recovery when an interrupted update
//! left a journal behind.

use std::fs::{self, File};
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::notices::{self, Restart};
use super::package::InstallStep;

const STAGING: &str = "update-staging";
const HELPER: &str = "akhsia-updater.exe";
const MARKER: &str = "update-start.marker";
#[cfg(all(windows, feature = "portable_config"))]
const JOURNAL: &str = "update-backup/journal.txt";

/// The folder the program runs from, which is the portable install.
fn install_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|error| format!("cannot find the program folder: {error}"))?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "cannot find the program folder".to_owned())
}

/// A command that runs without a console window, for the helper.
fn helper_command(install: &Path) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(install.join(HELPER));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW
        command.creation_flags(0x0800_0000);
    }
    command
}

/// Whether `version` may be installed: not when the updater just rolled it back, or the same failure would repeat at
/// every start.
pub(crate) fn accepts(version: &str) -> bool {
    if rolled_back_version().as_deref() == Some(version) {
        log::warn!("Akhsia {version} was rolled back after it failed to start, so it is not installed again");
        return false;
    }
    true
}

/// The version the updater last rolled back, if it recorded one.
fn rolled_back_version() -> Option<String> {
    let path = install_dir().ok()?.join("logs").join("rolled-back.txt");
    fs::read_to_string(path).ok().map(|text| text.trim().to_owned())
}

/// Unpacks the verified zip and has the helper check it. The returned step starts the helper and counts down to the
/// restart.
pub(crate) fn prepare(version: &str, bytes: Vec<u8>, steps: usize) -> Result<Option<InstallStep>, String> {
    let install = install_dir()?;
    let staging = install.join(STAGING);
    notices::announce_stage(version, 3, steps, "Extracting archive");
    unpack(&bytes, &staging)?;
    notices::announce_stage(version, 4, steps, "Installing update");
    check_with_helper(&install, &staging)?;
    let version = version.to_owned();
    Ok(Some(Box::new(move || {
        start_helper(&install, &staging, &version)?;
        // The helper replaces the files once this process has gone. It waits for the restart, which the notice counts
        // down to; nothing else in the program may write to the program files before then.
        notices::announce_restart(&version, Restart { steps, can_wait: false, before_quit: None });
        Ok(())
    })))
}

/// Undoes an update that was interrupted, before the program starts. Runs only when a journal is present.
#[cfg(all(windows, feature = "portable_config"))]
pub(crate) fn recover_interrupted_update() {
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

/// Unpacks the zip into the staging folder. An entry that would land outside that folder, or that is a link, stops the
/// unpacking.
fn unpack(bytes: &[u8], staging: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(staging);
    fs::create_dir_all(staging).map_err(|error| format!("could not create the update folder: {error}"))?;
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|error| format!("the release is not a readable zip: {error}"))?;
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
