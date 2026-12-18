//! A lock so that only one helper changes an install at a time. The lock file holds the process id of its owner. A lock
//! whose owner has exited is taken over.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// The held lock. It is released when dropped.
pub struct Lock {
    path: PathBuf,
}

/// True when a running process holds the lock. Nothing is taken or changed.
pub fn is_held(path: &Path, is_running: impl Fn(u32) -> bool) -> bool {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok())
        .is_some_and(is_running)
}

/// Takes the lock. `is_running` says whether a process id belongs to a running process.
pub fn acquire(path: &Path, is_running: impl Fn(u32) -> bool) -> Result<Lock, String> {
    for _ in 0..2 {
        match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(mut file) => {
                writeln!(file, "{}", std::process::id())
                    .and_then(|()| file.sync_all())
                    .map_err(|error| format!("could not write the update lock: {error}"))?;
                return Ok(Lock { path: path.to_path_buf() });
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                let owner = fs::read_to_string(path).ok().and_then(|text| text.trim().parse::<u32>().ok());
                match owner {
                    Some(pid) if is_running(pid) => {
                        return Err(format!("another update is already running (process {pid})"));
                    }
                    // The owner has exited, or the file is unreadable: it is left over from an earlier run.
                    _ => {
                        let _ = fs::remove_file(path);
                    }
                }
            }
            Err(error) => return Err(format!("could not take the update lock: {error}")),
        }
    }
    Err("could not take the update lock".to_owned())
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("akhsia-lock-{name}-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("update.lock");
        let _ = fs::remove_file(&path);
        path
    }

    #[test]
    fn a_second_helper_is_refused_while_the_owner_runs() {
        let path = file("refused");
        let _first = acquire(&path, |_| true).unwrap();

        assert!(acquire(&path, |_| true).is_err());
    }

    #[test]
    fn a_lock_left_by_an_exited_owner_is_taken_over() {
        let path = file("stale");
        fs::write(&path, "4242\n").unwrap();

        assert!(acquire(&path, |_| false).is_ok());
    }

    #[test]
    fn the_lock_is_released_when_dropped() {
        let path = file("released");
        drop(acquire(&path, |_| true).unwrap());

        assert!(!path.exists());
        assert!(acquire(&path, |_| true).is_ok());
    }
}
