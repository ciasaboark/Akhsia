//! Replaces the program files of a portable install with the files of a newer version, and can undo that replacement.
//!
//! Every change is written to a journal in `update-backup\journal.txt` before it is made, and the journal is flushed to
//! disk. If the process stops at any point (a crash, a power cut, a killed helper), the next run reads the journal and
//! undoes what it recorded, in reverse order. Each undo step is safe to repeat, so an undo that is itself interrupted
//! can be run again.
//!
//! Files that another process holds open cannot be replaced now. Their new copy is queued to replace the old one at
//! the next restart, and the old copy is kept so that a rollback can queue it back. The rollback's queued restore comes
//! after the queued replacement, so it is the last change made at restart.
//!
//! The data, logs, settings and the update's own state are never replaced: `is_reserved` refuses any update that
//! contains them.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::thread;
use std::time::Duration;

/// The program the install starts.
pub const PROGRAM_NAME: &str = "Akhsia.exe";
/// This helper. An update does not replace it yet.
pub const UPDATER_NAME: &str = "akhsia-updater.exe";
/// The folder, inside the install, that holds the journal and the old files.
pub const BACKUP_DIR: &str = "update-backup";

const JOURNAL: &str = "journal.txt";
const COMMITTED: &str = "committed";
const NEW_SUFFIX: &str = ".update-new";
const RESTORE_SUFFIX: &str = ".restore";
const TEMP_SUFFIX: &str = ".tmp";
/// Written after an undo has finished, so that a later run only removes the old files and does not undo them again.
const UNDONE: &str = "undone";
/// The Windows error for a file that another process has open in a way that forbids the change.
const ERROR_SHARING_VIOLATION: i32 = 32;
/// How many times a file that is in use is tried before it is reported.
const REMOVE_ATTEMPTS: u32 = 3;
/// How many times a restore is tried while a file is held by another process: waits of 1 to 5 seconds, about 15 in all.
const BUSY_ATTEMPTS: u32 = 6;
/// The wait before the second attempt. The wait before the third is twice this.
const REMOVE_BACKOFF: Duration = Duration::from_secs(1);

/// Folders whose contents an update never replaces. The comparison ignores case, as Windows does.
const RESERVED_FOLDERS: [&str; 4] = ["data", "logs", BACKUP_DIR, "update-staging"];
/// Files at the top of the install that an update never replaces: the user's settings, and the update's own files.
const RESERVED_FILES: [&str; 4] = ["preferences.json", "settings.json", "update.lock", "update-result.txt"];

/// Queues file operations for the next restart, for files that cannot be changed now.
pub trait Scheduler {
    /// Queues `source` to replace `target` at the next restart.
    fn replace_at_restart(&mut self, source: &Path, target: &Path) -> io::Result<()>;
    /// Queues `path` to be removed at the next restart.
    fn remove_at_restart(&mut self, path: &Path) -> io::Result<()>;
}

/// True when a file in an update would replace something that belongs to the install's data, logs or settings, or the
/// update's own state.
pub fn is_reserved(relative: &Path) -> bool {
    // A name ending in the staging suffix would collide with a copy the updater makes, at any depth.
    if relative.to_string_lossy().to_ascii_lowercase().ends_with(NEW_SUFFIX) {
        return true;
    }
    let mut parts = relative.components();
    let first = match parts.next() {
        Some(Component::Normal(name)) => name.to_string_lossy().to_ascii_lowercase(),
        // Absolute paths, drive prefixes and `..` are never allowed.
        _ => return true,
    };
    if parts.next().is_some() {
        RESERVED_FOLDERS.contains(&first.as_str())
    } else {
        RESERVED_FILES.contains(&first.as_str())
    }
}

/// Every file under `root`, relative to `root`, in a stable order. A link is refused: an update does not follow links.
pub fn list_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    collect(root, Path::new(""), &mut files)?;
    files.sort();
    Ok(files)
}

fn collect(root: &Path, relative: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(root.join(relative))? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let child = relative.join(entry.file_name());
        if file_type.is_symlink() {
            return Err(io::Error::other(format!("{} is a link, which an update does not follow", child.display())));
        }
        if file_type.is_dir() {
            collect(root, &child, files)?;
        } else {
            files.push(child);
        }
    }
    Ok(())
}

/// Checks an update before anything in the install is changed. Returns the files to place. The updater itself is left
/// out, and the update must contain the program.
pub fn plan(staging: &Path) -> Result<Vec<PathBuf>, String> {
    let files = list_files(staging).map_err(|error| format!("could not read the update: {error}"))?;
    let mut planned = Vec::new();
    for file in files {
        let text = file.to_string_lossy().into_owned();
        if text.chars().any(|c| c == '\n' || c == '\r') {
            return Err(format!("the update contains a file name with a line break: {text:?}"));
        }
        if text.eq_ignore_ascii_case(UPDATER_NAME) {
            continue;
        }
        if is_reserved(&file) {
            return Err(format!("the update contains {text}, which belongs to the install and is not replaced"));
        }
        planned.push(file);
    }
    if !planned.iter().any(|file| file.to_string_lossy().eq_ignore_ascii_case(PROGRAM_NAME)) {
        return Err("the update does not contain Akhsia.exe".to_owned());
    }
    Ok(planned)
}

/// Writes the journal lines that let an interrupted change be undone.
struct Journal {
    file: File,
}

impl Journal {
    fn create(path: &Path) -> io::Result<Self> {
        // `create_new`: a journal that is already there belongs to an update that has not been undone or committed.
        let file = OpenOptions::new().write(true).create_new(true).open(path)?;
        Ok(Self { file })
    }

    fn record(&mut self, kind: &str, relative: &Path) -> io::Result<()> {
        self.line(&format!("{kind} {}", relative.display()))
    }

    fn line(&mut self, text: &str) -> io::Result<()> {
        writeln!(self.file, "{text}")?;
        self.file.sync_all()
    }
}

/// Applies the planned files. On an error, some files may already be changed: the caller must run [`recover`] to undo
/// them. The journal is left in place for that.
pub fn apply(staging: &Path, target: &Path, files: &[PathBuf], scheduler: &mut dyn Scheduler) -> Result<(), String> {
    let backup = target.join(BACKUP_DIR);
    fs::create_dir_all(&backup).map_err(|error| format!("could not create the backup folder: {error}"))?;
    let mut journal = Journal::create(&backup.join(JOURNAL))
        .map_err(|error| format!("could not write the update journal: {error}"))?;
    for relative in files {
        place(staging, target, &backup, relative, &mut journal, scheduler)
            .map_err(|error| format!("{}: {error}", relative.display()))?;
    }
    Ok(())
}

fn place(
    staging: &Path,
    target: &Path,
    backup: &Path,
    relative: &Path,
    journal: &mut Journal,
    scheduler: &mut dyn Scheduler,
) -> io::Result<()> {
    let source = staging.join(relative);
    let destination = target.join(relative);
    let saved = backup.join(relative);
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Some(parent) = saved.parent() {
        fs::create_dir_all(parent)?;
    }
    if !destination.exists() {
        journal.record("added", relative)?;
        fs::copy(&source, &destination)?;
        return Ok(());
    }
    journal.record("replaced", relative)?;
    match fs::rename(&destination, &saved) {
        Ok(()) => {
            fs::copy(&source, &destination)?;
            Ok(())
        }
        Err(_) => {
            // Another process has the file open. The old copy is kept for a rollback, and the new copy is queued.
            journal.record("scheduled", relative)?;
            copy_via_temp(&destination, &restore_path(backup, relative))?;
            let staged = with_suffix(&destination, NEW_SUFFIX);
            fs::copy(&source, &staged)?;
            scheduler.replace_at_restart(&staged, &destination)
        }
    }
}

/// Undoes one journal line. Each step can run again safely.
fn undo(target: &Path, backup: &Path, line: &str, scheduler: &mut dyn Scheduler) -> io::Result<()> {
    let Some((kind, rest)) = line.split_once(' ') else {
        return Err(io::Error::other(format!("unreadable journal line: {line}")));
    };
    let relative = Path::new(rest);
    let destination = target.join(relative);
    let saved = backup.join(relative);
    match kind {
        "added" => remove_if_exists(&destination),
        "replaced" => {
            // Without an old copy the rename never happened, so the destination is still the old file.
            // A copy that is still exiting may hold the new file, so the pair is tried again for a while. Each step can run
            // again safely.
            if saved.exists() {
                retry_busy(
                    || {
                        remove_if_exists(&destination)?;
                        fs::rename(&saved, &destination)
                    },
                    thread::sleep,
                )
            } else {
                Ok(())
            }
        }
        "scheduled" => {
            let restore = restore_path(backup, relative);
            if restore.exists() {
                scheduler.replace_at_restart(&restore, &destination)
            } else {
                Ok(())
            }
        }
        _ => Err(io::Error::other(format!("unknown journal entry: {line}"))),
    }
}

/// Undoes an update that was not committed, using its journal. Returns whether an update was undone, and any warnings
/// about old files that could not be removed yet. An error
/// means some changes could not be undone; the journal is kept, so the next run tries again.
pub fn recover(target: &Path, scheduler: &mut dyn Scheduler) -> Result<(bool, Vec<String>), String> {
    let backup = target.join(BACKUP_DIR);
    let journal_path = backup.join(JOURNAL);
    let text = match fs::read_to_string(&journal_path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok((false, Vec::new())),
        Err(error) => return Err(format!("could not read the update journal: {error}")),
    };
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    if lines.contains(&COMMITTED) || lines.contains(&UNDONE) {
        // The update is finished, so nothing is undone again. Only the old files are removed. A rollback's queued
        // restores still need their copies, so those are kept.
        let warnings = discard(&backup, lines.contains(&UNDONE), scheduler)?;
        return Ok((false, warnings));
    }
    let mut failures = Vec::new();
    for line in lines.iter().rev() {
        if let Err(error) = undo(target, &backup, line, scheduler) {
            failures.push(format!("{line}: {error}"));
        }
    }
    if !failures.is_empty() {
        return Err(format!("some changes could not be undone, so the journal was kept: {}", failures.join("; ")));
    }
    // Recorded before anything is removed, so a leftover cleanup never undoes these changes a second time.
    append_line(&journal_path, UNDONE).map_err(|error| format!("could not record the undo: {error}"))?;
    // Queued restores still need their copies, so those are kept until the restart runs them.
    let warnings = discard(&backup, true, scheduler)?;
    Ok((true, warnings))
}

/// Commits an update once the new version has started. The journal records the commit before anything is removed, so
/// a removal that is interrupted is finished, not undone, at the next start.
pub fn commit(target: &Path, scheduler: &mut dyn Scheduler) -> Result<Vec<String>, String> {
    let backup = target.join(BACKUP_DIR);
    let journal_path = backup.join(JOURNAL);
    if journal_path.exists() {
        let mut journal = OpenOptions::new()
            .append(true)
            .open(&journal_path)
            .map_err(|error| format!("could not record the commit: {error}"))?;
        writeln!(journal, "{COMMITTED}")
            .and_then(|()| journal.sync_all())
            .map_err(|error| format!("could not record the commit: {error}"))?;
    }
    // The commit is recorded, so the new version is kept whatever happens now. A failure to remove old files is only a
    // warning, and the journal is kept so that the next run removes them.
    Ok(discard(&backup, false, scheduler).unwrap_or_else(|error| vec![error]))
}

/// Removes the old files and the journal. A file that stays in use is retried, then queued for removal at the next
/// restart, and is reported in the returned warnings. While any file is reported, the journal is kept, so the next run
/// tries again. When `keep_restores` is set, files still needed by a queued restore are kept.
fn discard(backup: &Path, keep_restores: bool, scheduler: &mut dyn Scheduler) -> Result<Vec<String>, String> {
    if !backup.exists() {
        return Ok(Vec::new());
    }
    let files = list_files(backup).map_err(|error| format!("could not read the backup folder: {error}"))?;
    let mut warnings = Vec::new();
    for file in files {
        if file == Path::new(JOURNAL) {
            continue;
        }
        if keep_restores && file.to_string_lossy().ends_with(RESTORE_SUFFIX) {
            continue;
        }
        let path = backup.join(&file);
        let Err(error) = remove_with_retries(&path, |path| fs::remove_file(path), thread::sleep) else {
            continue;
        };
        match scheduler.remove_at_restart(&path) {
            Ok(()) => warnings.push(format!(
                "{} could not be removed ({error}). It is queued for removal at the next restart.",
                path.display()
            )),
            Err(queue_error) => warnings.push(format!(
                "{} could not be removed ({error}), and could not be queued for removal at the next restart ({queue_error}).",
                path.display()
            )),
        }
    }
    if warnings.is_empty() {
        remove_if_exists(&backup.join(JOURNAL)).map_err(|error| format!("could not remove the journal: {error}"))?;
        remove_empty_folders(backup);
    }
    Ok(warnings)
}

/// Removes a file. A file that another process holds open is tried again after a wait that grows each time, up to
/// `REMOVE_ATTEMPTS` tries. A file that is already gone counts as removed. Other errors are returned at once.
fn remove_with_retries(
    path: &Path,
    mut remove: impl FnMut(&Path) -> io::Result<()>,
    mut wait: impl FnMut(Duration),
) -> io::Result<()> {
    let mut attempt: u32 = 1;
    loop {
        match remove(path) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) if is_busy(&error) && attempt < REMOVE_ATTEMPTS => {
                wait(REMOVE_BACKOFF * attempt);
                attempt += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

/// Runs a file operation again while another process holds a file, waiting a little longer each time. About fifteen
/// seconds in all, so that a copy which is still exiting has time to let go.
fn retry_busy<T>(mut operation: impl FnMut() -> io::Result<T>, mut wait: impl FnMut(Duration)) -> io::Result<T> {
    let mut attempt: u32 = 1;
    loop {
        match operation() {
            Err(error) if is_busy(&error) && attempt < BUSY_ATTEMPTS => {
                wait(Duration::from_secs(u64::from(attempt)));
                attempt += 1;
            }
            result => return result,
        }
    }
}

/// True for the errors Windows gives while another process has the file: access denied, or a sharing violation.
fn is_busy(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied || error.raw_os_error() == Some(ERROR_SHARING_VIOLATION)
}

fn append_line(path: &Path, text: &str) -> io::Result<()> {
    let mut file = OpenOptions::new().append(true).open(path)?;
    writeln!(file, "{text}")?;
    file.sync_all()
}

/// Removes the folders under `dir` that are empty, deepest first, and `dir` itself when it is then empty.
fn remove_empty_folders(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                remove_empty_folders(&entry.path());
            }
        }
    }
    // Only succeeds when the folder is empty.
    let _ = fs::remove_dir(dir);
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

fn restore_path(backup: &Path, relative: &Path) -> PathBuf {
    with_suffix(&backup.join(relative), RESTORE_SUFFIX)
}

/// Copies a file so that a half-written copy never has the final name.
fn copy_via_temp(from: &Path, to: &Path) -> io::Result<()> {
    let temp = with_suffix(to, TEMP_SUFFIX);
    fs::copy(from, &temp)?;
    fs::rename(&temp, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records the scheduled operations instead of making them.
    #[derive(Default)]
    struct Recorder {
        calls: Vec<(&'static str, PathBuf, PathBuf)>,
    }

    impl Scheduler for Recorder {
        fn replace_at_restart(&mut self, source: &Path, target: &Path) -> io::Result<()> {
            self.calls.push(("replace", source.to_path_buf(), target.to_path_buf()));
            Ok(())
        }
        fn remove_at_restart(&mut self, path: &Path) -> io::Result<()> {
            self.calls.push(("remove", path.to_path_buf(), PathBuf::new()));
            Ok(())
        }
    }

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("akhsia-swap-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn write(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(root: &Path, relative: &str) -> String {
        fs::read_to_string(root.join(relative)).unwrap()
    }

    #[test]
    fn a_committed_update_replaces_program_files_and_keeps_data() {
        let root = folder("commit");
        let (staging, target) = (root.join("staging"), root.join("program"));
        write(&staging, "Akhsia.exe", "new exe");
        write(&staging, "lib/new.dll", "new lib");
        write(&target, "Akhsia.exe", "old exe");
        write(&target, "data/application.sqlite", "user data");
        write(&target, "logs/akhsia_rCURRENT.log", "old log");
        write(&target, "preferences.json", "prefs");
        let files = plan(&staging).unwrap();
        let mut scheduler = Recorder::default();

        apply(&staging, &target, &files, &mut scheduler).unwrap();
        commit(&target, &mut scheduler).unwrap();

        assert_eq!(read(&target, "Akhsia.exe"), "new exe");
        assert_eq!(read(&target, "lib/new.dll"), "new lib");
        assert_eq!(read(&target, "data/application.sqlite"), "user data");
        assert_eq!(read(&target, "logs/akhsia_rCURRENT.log"), "old log");
        assert_eq!(read(&target, "preferences.json"), "prefs");
        assert!(!target.join(BACKUP_DIR).join(JOURNAL).exists());
        assert!(scheduler.calls.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_failure_part_way_is_undone_by_recovery() {
        let root = folder("midway");
        let (staging, target) = (root.join("staging"), root.join("program"));
        write(&staging, "lib/new.dll", "new lib");
        write(&staging, "Akhsia.exe", "new exe");
        write(&target, "Akhsia.exe", "old exe");
        write(&target, "data/application.sqlite", "user data");
        // The third file is not in the staging folder, so placing it fails after the first two changed.
        let files = vec![PathBuf::from("lib/new.dll"), PathBuf::from("Akhsia.exe"), PathBuf::from("missing.dll")];
        let mut scheduler = Recorder::default();

        assert!(apply(&staging, &target, &files, &mut scheduler).is_err());
        assert!(recover(&target, &mut scheduler).unwrap().0);

        assert_eq!(read(&target, "Akhsia.exe"), "old exe");
        assert!(!target.join("lib/new.dll").exists());
        assert_eq!(read(&target, "data/application.sqlite"), "user data");
        assert!(!target.join(BACKUP_DIR).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_crash_before_commit_is_undone_by_recovery() {
        let root = folder("crash");
        let (staging, target) = (root.join("staging"), root.join("program"));
        write(&staging, "Akhsia.exe", "new exe");
        write(&staging, "lib/new.dll", "new lib");
        write(&target, "Akhsia.exe", "old exe");
        let files = plan(&staging).unwrap();
        let mut scheduler = Recorder::default();

        // Every file is in place, and the process stops before the commit is recorded.
        apply(&staging, &target, &files, &mut scheduler).unwrap();
        assert_eq!(read(&target, "Akhsia.exe"), "new exe");
        assert!(recover(&target, &mut scheduler).unwrap().0);

        assert_eq!(read(&target, "Akhsia.exe"), "old exe");
        assert!(!target.join("lib/new.dll").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_committed_journal_is_finished_not_undone() {
        let root = folder("committed-journal");
        let (staging, target) = (root.join("staging"), root.join("program"));
        write(&staging, "Akhsia.exe", "new exe");
        write(&target, "Akhsia.exe", "old exe");
        let files = plan(&staging).unwrap();
        let mut scheduler = Recorder::default();
        apply(&staging, &target, &files, &mut scheduler).unwrap();
        // The commit was recorded, but the removal of the old files was interrupted.
        let mut journal = OpenOptions::new().append(true).open(target.join(BACKUP_DIR).join(JOURNAL)).unwrap();
        writeln!(journal, "{COMMITTED}").unwrap();
        drop(journal);

        assert!(!recover(&target, &mut scheduler).unwrap().0);

        assert_eq!(read(&target, "Akhsia.exe"), "new exe");
        assert!(!target.join(BACKUP_DIR).join(JOURNAL).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_restore_waits_out_a_file_that_is_still_held() {
        let mut calls = 0;
        let mut waits = Vec::new();
        let result = retry_busy(
            || {
                calls += 1;
                if calls < 4 { Err(io::Error::from(io::ErrorKind::PermissionDenied)) } else { Ok(()) }
            },
            |wait| waits.push(wait),
        );
        assert!(result.is_ok());
        assert_eq!(calls, 4);
        assert_eq!(waits.len(), 3);
    }

    #[test]
    fn a_busy_file_is_retried_with_a_growing_wait() {
        let mut calls = 0;
        let mut waits = Vec::new();
        let result = remove_with_retries(
            Path::new("old.dll"),
            |_| {
                calls += 1;
                if calls < 3 { Err(io::Error::from(io::ErrorKind::PermissionDenied)) } else { Ok(()) }
            },
            |wait| waits.push(wait),
        );
        assert!(result.is_ok());
        assert_eq!(calls, 3);
        assert_eq!(waits, vec![Duration::from_secs(1), Duration::from_secs(2)]);
    }

    #[test]
    fn a_file_that_stays_busy_is_given_up_after_three_attempts() {
        let mut calls = 0;
        let mut waits = Vec::new();
        let result = remove_with_retries(
            Path::new("thumbnail.dll"),
            |_| {
                calls += 1;
                Err(io::Error::from(io::ErrorKind::PermissionDenied))
            },
            |wait| waits.push(wait),
        );
        assert!(result.is_err());
        assert_eq!(calls, REMOVE_ATTEMPTS);
        assert_eq!(waits, vec![Duration::from_secs(1), Duration::from_secs(2)]);
    }

    #[test]
    fn other_errors_and_missing_files_are_not_retried() {
        let mut calls = 0;
        let result = remove_with_retries(
            Path::new("a.dll"),
            |_| {
                calls += 1;
                Err(io::Error::from(io::ErrorKind::Other))
            },
            |_| panic!("no wait expected"),
        );
        assert!(result.is_err());
        assert_eq!(calls, 1);

        let result = remove_with_retries(Path::new("gone.dll"), |_| Err(io::Error::from(io::ErrorKind::NotFound)), |_| panic!("no wait expected"));
        assert!(result.is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn a_file_that_cannot_be_removed_is_reported_and_the_journal_is_kept() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = folder("stuck-file");
        let target = root.join("program");
        let backup = target.join(BACKUP_DIR);
        write(&target, "Akhsia.exe", "new exe");
        write(&backup, "stuck.dll", "old dll");
        fs::write(backup.join(JOURNAL), format!("{COMMITTED}\n")).unwrap();
        // Another process holds the file open without sharing it, so Windows refuses the removal.
        let stuck = backup.join("stuck.dll");
        let held = OpenOptions::new().read(true).share_mode(0).open(&stuck).unwrap();
        let mut scheduler = Recorder::default();

        let (undone, warnings) = recover(&target, &mut scheduler).unwrap();

        assert!(!undone);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("stuck.dll"));
        assert_eq!(scheduler.calls.len(), 1);
        assert!(backup.join(JOURNAL).exists());
        // The next run tries again, once the other process has let go.
        drop(held);
        let (_, warnings) = recover(&target, &mut Recorder::default()).unwrap();
        assert!(warnings.is_empty());
        assert!(!backup.join(JOURNAL).exists());
        assert_eq!(read(&target, "Akhsia.exe"), "new exe");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recovery_without_a_journal_leaves_the_install_alone() {
        let root = folder("no-journal");
        let target = root.join("program");
        write(&target, "Akhsia.exe", "current exe");
        write(&target, "update-backup/left-over.restore", "queued copy");
        let mut scheduler = Recorder::default();

        assert!(!recover(&target, &mut scheduler).unwrap().0);

        assert_eq!(read(&target, "Akhsia.exe"), "current exe");
        assert_eq!(read(&target, "update-backup/left-over.restore"), "queued copy");
        assert!(scheduler.calls.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_file_in_use_is_queued_for_restart_and_restored_on_rollback() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = folder("in-use");
        let (staging, target) = (root.join("staging"), root.join("program"));
        write(&staging, "Akhsia.exe", "new exe");
        write(&target, "Akhsia.exe", "old exe");
        // Read and write sharing, without delete sharing: a rename of this file fails, as it does for a file in use.
        let held = OpenOptions::new().read(true).share_mode(1 | 2).open(target.join("Akhsia.exe")).unwrap();
        let files = plan(&staging).unwrap();
        let mut scheduler = Recorder::default();

        apply(&staging, &target, &files, &mut scheduler).unwrap();
        assert_eq!(read(&target, "Akhsia.exe"), "old exe");
        assert_eq!(scheduler.calls.len(), 1);
        assert_eq!(scheduler.calls[0].0, "replace");
        assert_eq!(scheduler.calls[0].2, target.join("Akhsia.exe"));

        // The new version does not start, so the rollback queues the old copy after the new one.
        assert!(recover(&target, &mut scheduler).unwrap().0);
        assert_eq!(scheduler.calls.len(), 2);
        assert_eq!(scheduler.calls[1].0, "replace");
        assert_eq!(scheduler.calls[1].2, target.join("Akhsia.exe"));
        assert_eq!(fs::read_to_string(&scheduler.calls[1].1).unwrap(), "old exe");
        drop(held);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_update_that_would_replace_install_data_is_refused() {
        let names = [
            "data/application.sqlite",
            "Data/application.sqlite",
            "logs/akhsia_rCURRENT.log",
            "preferences.json",
            "settings.json",
            "update-backup/journal.txt",
            "update.lock",
            "update-result.txt",
            "lib/copy.update-new",
        ];
        for (index, name) in names.iter().enumerate() {
            let root = folder(&format!("reserved-{index}"));
            let staging = root.join("staging");
            write(&staging, "Akhsia.exe", "new exe");
            write(&staging, name, "unexpected");

            assert!(plan(&staging).is_err(), "{name} should be refused");
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn an_update_without_the_program_is_refused() {
        let root = folder("no-program");
        let staging = root.join("staging");
        write(&staging, "lib/new.dll", "new lib");

        assert!(plan(&staging).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_updater_is_not_replaced_by_an_update() {
        let root = folder("updater");
        let staging = root.join("staging");
        write(&staging, "Akhsia.exe", "new exe");
        write(&staging, "akhsia-updater.exe", "new updater");

        let files = plan(&staging).unwrap();

        assert_eq!(files, vec![PathBuf::from("Akhsia.exe")]);
        fs::remove_dir_all(root).unwrap();
    }
}
