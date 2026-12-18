//! The Windows calls the helper needs: waiting for the program to exit, and scheduling a file to be replaced or removed at
//! the next restart, for files that another process still has open.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MOVEFILE_REPLACE_EXISTING, MoveFileExW};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::core::{HRESULT, PCWSTR};

use crate::swap::Scheduler;

/// The restart-time scheduler: Windows runs these moves at the next boot, before most programs start.
pub struct RestartScheduler;

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

fn win_error(error: windows::core::Error) -> io::Error {
    io::Error::other(error.to_string())
}

impl Scheduler for RestartScheduler {
    fn replace_at_restart(&mut self, source: &Path, target: &Path) -> io::Result<()> {
        let source = wide(source);
        let target = wide(target);
        // SAFETY: both buffers are null-terminated and live for the duration of the call.
        unsafe {
            MoveFileExW(
                PCWSTR(source.as_ptr()),
                PCWSTR(target.as_ptr()),
                MOVEFILE_DELAY_UNTIL_REBOOT | MOVEFILE_REPLACE_EXISTING,
            )
        }
        .map_err(win_error)
    }

    fn remove_at_restart(&mut self, path: &Path) -> io::Result<()> {
        let path = wide(path);
        // SAFETY: the buffer is null-terminated and lives for the duration of the call. A null destination removes the file.
        unsafe { MoveFileExW(PCWSTR(path.as_ptr()), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT) }.map_err(win_error)
    }
}

/// Waits until the process has exited. Returns false if it is still running when the time is up. A process id that no
/// longer exists counts as exited: Akhsia may have closed before the helper started waiting.
pub fn wait_for_exit(process_id: u32, timeout: Duration) -> io::Result<bool> {
    // SAFETY: the handle is closed below, on every path.
    unsafe {
        let handle = match OpenProcess(PROCESS_SYNCHRONIZE, false, process_id) {
            Ok(handle) => handle,
            Err(error) if error.code() == HRESULT::from_win32(ERROR_INVALID_PARAMETER.0) => return Ok(true),
            Err(error) => return Err(win_error(error)),
        };
        let millis = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
        let exited = WaitForSingleObject(handle, millis) == WAIT_OBJECT_0;
        let _ = CloseHandle(handle);
        Ok(exited)
    }
}
