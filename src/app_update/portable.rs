//! Installing an update into a Windows portable folder.
//!
//! The portable release is a zip of the program folder (`Akhsia/`). Once it is downloaded and verified:
//!
//! 1. the folder's contents are unpacked into `update-staging` inside the install folder, and the updater helper is
//!    asked to check them,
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
/// The program, which the updater requires at the top of the update.
const PROGRAM: &str = "Akhsia.exe";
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

/// Unpacks the zip into the staging folder, laid out like the install folder. An entry that would land outside that
/// folder, or that is a link, stops the unpacking.
///
/// The published zip keeps the program in one folder (`Akhsia\`), so a person can drag that folder out whole. The
/// install folder has the program at its top, so a folder that holds everything in the zip is left out.
fn unpack(bytes: &[u8], staging: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(staging);
    fs::create_dir_all(staging).map_err(|error| format!("could not create the update folder: {error}"))?;
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|error| format!("the release is not a readable zip: {error}"))?;
    let mut entries = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| format!("the release zip could not be read: {error}"))?;
        let Some(relative) = entry.enclosed_name() else {
            return Err(format!("the release has an unsafe file name: {}", entry.name()));
        };
        // Unix mode bits are kept by zip tools. A link would point outside the update, so it is refused.
        if entry.unix_mode().is_some_and(|mode| mode & 0o170000 == 0o120000) {
            return Err(format!("the release contains a link, which is not allowed: {}", entry.name()));
        }
        entries.push((relative, entry.is_dir()));
    }
    let top = single_top_folder(&entries);
    for (index, (relative, is_dir)) in entries.into_iter().enumerate() {
        let relative = match &top {
            Some(top) => relative.strip_prefix(top).map(Path::to_path_buf).unwrap_or_default(),
            None => relative,
        };
        // The top folder's own entry.
        if relative.as_os_str().is_empty() {
            continue;
        }
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("the release zip could not be read: {error}"))?;
        let target = staging.join(&relative);
        if is_dir {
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

/// The folder that every entry of the zip is in, if there is one. No file may sit beside it at the top of the zip, and
/// it must hold the program itself, which is what makes it the program folder rather than one of its subfolders.
fn single_top_folder(entries: &[(PathBuf, bool)]) -> Option<PathBuf> {
    let mut top: Option<&std::ffi::OsStr> = None;
    for (relative, is_dir) in entries {
        let mut components = relative.components();
        let first = components.next()?.as_os_str();
        // A file at the top of the zip means there is no folder to leave out.
        if components.next().is_none() && !is_dir {
            return None;
        }
        match top {
            Some(top) if top != first => return None,
            _ => top = Some(first),
        }
    }
    let top = PathBuf::from(top?);
    let holds_program = entries.iter().any(|(relative, is_dir)| {
        !is_dir
            && relative.parent() == Some(top.as_path())
            && relative.file_name().is_some_and(|name| name.eq_ignore_ascii_case(PROGRAM))
    });
    holds_program.then_some(top)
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

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// A zip of `files` (name and contents) and the folders named in `folders`, as written by zip tools.
    fn zip_of(folders: &[&str], files: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for folder in folders {
            writer.add_directory(*folder, options).unwrap();
        }
        for (name, contents) in files {
            writer.start_file(*name, options).unwrap();
            writer.write_all(contents.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    /// An empty folder to unpack into; removed by the caller.
    fn scratch() -> PathBuf {
        std::env::temp_dir().join(format!("akhsia-portable-unpack-{}", uuid::Uuid::new_v4()))
    }

    fn read(root: &Path, relative: &str) -> String {
        fs::read_to_string(root.join(relative)).unwrap()
    }

    /// The published zip: everything in an Akhsia folder, which the install folder does not have.
    #[test]
    fn the_program_folder_is_left_out() {
        let root = scratch();
        let staging = root.join("update-staging");
        let bytes = zip_of(
            &["Akhsia/", "Akhsia/lib/"],
            &[("Akhsia/Akhsia.exe", "new exe"), ("Akhsia/akhsia-updater.exe", "updater"), ("Akhsia/lib/a.dll", "dll")],
        );
        unpack(&bytes, &staging).unwrap();
        assert_eq!(read(&staging, "Akhsia.exe"), "new exe");
        assert_eq!(read(&staging, "akhsia-updater.exe"), "updater");
        assert_eq!(read(&staging, "lib/a.dll"), "dll");
        assert!(!staging.join("Akhsia").exists(), "no Akhsia folder inside the staging folder");
        fs::remove_dir_all(root).unwrap();
    }

    /// Zip tools don't always write folder entries.
    #[test]
    fn the_program_folder_is_left_out_without_folder_entries() {
        let root = scratch();
        let bytes = zip_of(&[], &[("Akhsia/lib/a.dll", "dll"), ("Akhsia/Akhsia.exe", "new exe")]);
        unpack(&bytes, &root).unwrap();
        assert_eq!(read(&root, "Akhsia.exe"), "new exe");
        assert_eq!(read(&root, "lib/a.dll"), "dll");
        fs::remove_dir_all(root).unwrap();
    }

    /// A zip with the files at its top is unpacked as it is.
    #[test]
    fn a_zip_with_the_files_at_its_top_is_kept_as_it_is() {
        let root = scratch();
        let bytes = zip_of(&["lib/"], &[("Akhsia.exe", "new exe"), ("lib/a.dll", "dll")]);
        unpack(&bytes, &root).unwrap();
        assert_eq!(read(&root, "Akhsia.exe"), "new exe");
        assert_eq!(read(&root, "lib/a.dll"), "dll");
        fs::remove_dir_all(root).unwrap();
    }

    /// A single folder without the program in it is not the program folder, so nothing is left out, and the updater's
    /// check reports that the program is missing.
    #[test]
    fn a_folder_without_the_program_is_kept() {
        let root = scratch();
        let bytes = zip_of(&[], &[("lib/a.dll", "dll"), ("lib/b.dll", "dll")]);
        unpack(&bytes, &root).unwrap();
        assert!(root.join("lib/a.dll").is_file());
        fs::remove_dir_all(root).unwrap();
    }

    /// Two folders at the top, or a file beside the folder, mean there is no single program folder.
    #[test]
    fn only_a_folder_that_holds_everything_is_left_out() {
        let file = |name: &str, is_dir| (PathBuf::from(name), is_dir);
        let program = file("Akhsia/Akhsia.exe", false);
        assert_eq!(single_top_folder(&[file("Akhsia", true), program.clone()]), Some(PathBuf::from("Akhsia")));
        assert_eq!(single_top_folder(&[program.clone(), file("Other/a.dll", false)]), None);
        assert_eq!(single_top_folder(&[program.clone(), file("readme.txt", false)]), None);
        assert_eq!(single_top_folder(&[file("Akhsia/AKHSIA.EXE", false)]), Some(PathBuf::from("Akhsia")));
        assert_eq!(single_top_folder(&[file("Akhsia/lib/Akhsia.exe", false)]), None);
        assert_eq!(single_top_folder(&[]), None);
    }

    /// Unpacks a real release zip the way an update does, so the result can be checked with
    /// `akhsia-updater --check --staging <folder>`.
    #[test]
    #[ignore = "Manual check of a real release zip; requires AKHSIA_PORTABLE_ZIP and AKHSIA_PORTABLE_STAGING"]
    fn unpacks_a_real_release_zip() {
        let zip = std::env::var_os("AKHSIA_PORTABLE_ZIP").expect("AKHSIA_PORTABLE_ZIP names the release zip");
        let staging = std::env::var_os("AKHSIA_PORTABLE_STAGING").expect("AKHSIA_PORTABLE_STAGING names a folder");
        unpack(&fs::read(zip).unwrap(), Path::new(&staging)).unwrap();
        assert!(Path::new(&staging).join(PROGRAM).is_file(), "the program is at the top of the staging folder");
    }

    /// Leaving the folder out does not loosen the safety checks.
    #[test]
    fn an_entry_outside_the_folder_is_still_refused() {
        let root = scratch();
        let bytes = zip_of(&[], &[("Akhsia/Akhsia.exe", "new exe"), ("../escape.txt", "no")]);
        let error = unpack(&bytes, &root).unwrap_err();
        assert!(error.contains("unsafe file name"), "{error}");
        assert!(!root.parent().unwrap().join("escape.txt").exists());
        let _ = fs::remove_dir_all(root);
    }
}
