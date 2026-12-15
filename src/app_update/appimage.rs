//! Installing an update into an AppImage.
//!
//! The new AppImage is written beside the running one and renamed over it, which is atomic: the file is either the old
//! version or the new one, never a part of either. The running copy keeps going from the old file, which stays readable
//! until it exits, so the new version only runs after a restart. The user can restart at once or put it off until the
//! next launch.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::notices::{self, Restart};
use super::package::InstallStep;

/// How long the relauncher waits for this copy to exit before it gives up, in tenths of a second.
#[cfg(unix)]
const RELAUNCH_PATIENCE_TENTHS: u32 = 300;

/// Nothing needs preparing: the download is the AppImage. The returned step writes it in place and counts down to
/// the restart.
pub(crate) fn prepare(version: &str, bytes: Vec<u8>, steps: usize) -> Result<Option<InstallStep>, String> {
    let target = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .ok_or_else(|| "the AppImage file that is running is not known".to_owned())?;
    let version = version.to_owned();
    Ok(Some(Box::new(move || {
        notices::announce_stage(&version, 3, steps, "Installing update");
        replace(&target, &bytes)?;
        log::info!("Akhsia {version} is installed at {}", target.display());
        notices::announce_restart(
            &version,
            Restart { steps, can_wait: true, before_quit: Some(relaunch_after_exit) },
        );
        Ok(())
    })))
}

/// Writes `bytes` beside `target`, with its permissions, and renames the new file over it.
fn replace(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let folder = target.parent().ok_or_else(|| format!("{} has no folder", target.display()))?;
    let name = target.file_name().ok_or_else(|| format!("{} has no file name", target.display()))?;
    let permissions = fs::metadata(target)
        .map_err(|error| format!("cannot read {}: {error}", target.display()))?
        .permissions();
    let mut temporary_name = std::ffi::OsString::from(".");
    temporary_name.push(name);
    temporary_name.push(".update");
    let temporary = folder.join(temporary_name);
    let written = (|| {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::set_permissions(&temporary, permissions)?;
        fs::rename(&temporary, target)
    })();
    if let Err(error) = written {
        let _ = fs::remove_file(&temporary);
        return Err(format!("cannot write the new version to {}: {error}", folder.display()));
    }
    Ok(())
}

/// Starts a shell that waits for this process to exit and then runs the AppImage file, which now holds the new version.
///
/// The new copy must not start while this one runs: it would find this copy's instance lock, hand its launch to it,
/// and exit. A child process outlives its parent on Linux, so no double fork is needed. The shell gets its own process
/// group so that a terminal closing does not take it down, and no standard streams, so it holds nothing open.
///
/// The AppImage runtime of this copy set variables that point into its mount, which goes away when this copy exits.
/// Those entries are taken out, and the new copy's runtime sets its own. For the same reason the shell does not start
/// in this copy's working directory, and inherits no file handles: the runtime keeps a pipe open in this copy and
/// unmounts once it closes, and the new copy would otherwise hold the old mount until it exits.
#[cfg(unix)]
fn relaunch_after_exit() {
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
    let start_in = std::env::var_os("OWD")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .filter(|dir| dir.is_dir())
        .unwrap_or_else(|| PathBuf::from("/"));
    command.current_dir(start_in);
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

#[cfg(not(unix))]
fn relaunch_after_exit() {}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh, empty folder for one test.
    fn folder(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("akhsia-appimage-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_new_file_replaces_the_old_with_its_permissions() {
        let folder = folder("replace");
        let target = folder.join("akhsia.AppImage");
        fs::write(&target, b"old version").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&target, fs::Permissions::from_mode(0o751)).unwrap();
        }
        replace(&target, b"new version").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new version");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o751);
        }
        let left: Vec<_> = fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(left.len(), 1, "only the AppImage is left: {left:?}");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_missing_file_is_not_created() {
        let folder = folder("missing");
        let target = folder.join("missing.AppImage");
        assert!(replace(&target, b"new version").is_err());
        assert!(!target.exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}
