//! Minimal platform adapters for atomic publication without replacing an existing output.

use std::{io, path::Path};

/// Uses the platform's non-replacing rename flag with lifetime-checked C strings.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) fn rename_exclusive(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let source = std::ffi::CString::new(source.as_os_str().as_bytes())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let destination = std::ffi::CString::new(destination.as_os_str().as_bytes())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    #[cfg(target_os = "linux")]
    unsafe extern "C" {
        /// Linux ABI: AT_FDCWD=-100; RENAME_NOREPLACE=1.
        fn renameat2(
            old_dir: i32,
            source: *const std::ffi::c_char,
            new_dir: i32,
            destination: *const std::ffi::c_char,
            flags: u32,
        ) -> i32;
    }
    #[cfg(target_os = "macos")]
    unsafe extern "C" {
        /// Darwin ABI: RENAME_EXCL=4, available since macOS 10.12.
        fn renamex_np(
            source: *const std::ffi::c_char,
            destination: *const std::ffi::c_char,
            flags: u32,
        ) -> i32;
    }
    // Safety: both owned C strings live through this synchronous call. The
    // caller supplies absolute sibling paths, so no directory handle is borrowed.
    #[cfg(target_os = "linux")]
    let result = unsafe { renameat2(-100, source.as_ptr(), -100, destination.as_ptr(), 1) };
    // Safety: the pointers are valid NUL-terminated strings, and EXCL prevents replacement.
    #[cfg(target_os = "macos")]
    let result = unsafe { renamex_np(source.as_ptr(), destination.as_ptr(), 4) };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Uses Unicode paths and deliberately omits Windows' replace-existing flag.
#[cfg(target_os = "windows")]
pub(super) fn rename_exclusive(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        /// Moves sibling paths atomically; zero flags forbid replacing existing files.
        fn MoveFileExW(source: *const u16, destination: *const u16, flags: u32) -> i32;
    }
    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    // Safety: both arrays are owned NUL-terminated UTF-16 paths valid for the call.
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0) } != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Retains conservative no-replace publication on other supported Unix targets.
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub(super) fn rename_exclusive(source: &Path, destination: &Path) -> io::Result<()> {
    std::fs::hard_link(source, destination)
}
