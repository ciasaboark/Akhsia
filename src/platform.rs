//! Platform conventions shared by custom widgets and resource consumers.

/// Sets bundled GTK data locations before GLib caches its default search paths.
/// No environment changes occur after GTK initialization or worker creation.
pub(crate) fn initialize_runtime() -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let directory = executable
        .parent()
        .ok_or("Executable has no parent directory")?;
    let resources =
        if cfg!(target_os = "macos") && directory.file_name().is_some_and(|name| name == "MacOS") {
            directory
                .parent()
                .ok_or("Bundle has no Contents directory")?
                .join("Resources")
        } else {
            directory.to_path_buf()
        };
    let share = resources.join("share");
    if share.is_dir() {
        let mut paths = vec![share.clone()];
        if let Some(existing) = std::env::var_os("XDG_DATA_DIRS") {
            paths.extend(std::env::split_paths(&existing));
        }
        let paths = std::env::join_paths(paths).map_err(|error| error.to_string())?;
        relm4::gtk::glib::setenv("XDG_DATA_DIRS", paths, true)
            .map_err(|error| error.to_string())?;
        let schemas = share.join("glib-2.0/schemas");
        if schemas.is_dir() {
            relm4::gtk::glib::setenv("GSETTINGS_SCHEMA_DIR", schemas, true)
                .map_err(|error| error.to_string())?;
        }
    }
    let modules = resources.join("modules/gio/modules");
    if modules.is_dir() {
        relm4::gtk::glib::setenv("GIO_EXTRA_MODULES", modules, true)
            .map_err(|error| error.to_string())?;
    }
    let template = resources.join("loaders.cache.in");
    if template.is_file() {
        let contents = resources
            .parent()
            .ok_or("Bundle resources have no parent")?;
        let cache = std::fs::read_to_string(template)
            .map_err(|error| error.to_string())?
            .replace(
                "@AKHSIA_CONTENTS@",
                &escape_gdk_pixbuf_cache_path(&contents.to_string_lossy()),
            );
        let base = directories::ProjectDirs::from("com", "Akhsia", "Akhsia")
            .ok_or("No user cache directory")?;
        std::fs::create_dir_all(base.cache_dir()).map_err(|error| error.to_string())?;
        // Content-addressing prevents relocated or upgraded bundles from sharing
        // a stale cache and allows multiple installations in the same user profile.
        let path = base.cache_dir().join(format!(
            "loaders-{}.cache",
            blake3::hash(cache.as_bytes()).to_hex()
        ));
        publish_cache(&path, cache.as_bytes()).map_err(|error| error.to_string())?;
        relm4::gtk::glib::setenv("GDK_PIXBUF_MODULE_FILE", path, true)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Publishes a complete cache by renaming a uniquely named sibling file. Readers
/// never see an in-progress write. The caller's content-addressed filename means
/// concurrent publishers always agree on the bytes. Existing truncated caches
/// from an interrupted older build are repaired rather than trusted indefinitely.
fn publish_cache(path: &std::path::Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if std::fs::read(path).is_ok_and(|existing| existing == contents) {
        return Ok(());
    }
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| {
        file.write_all(contents)?;
        file.sync_all()?;
        // Close before rename for Windows, where an open file can prevent moving it.
        drop(file);
        match std::fs::rename(&temporary, path) {
            Ok(()) => Ok(()),
            // Another process may have published the same cache while we wrote
            // ours. Accept only a complete matching file, not merely its existence.
            Err(_) if std::fs::read(path).is_ok_and(|existing| existing == contents) => Ok(()),
            Err(error) => Err(error),
        }
    })();
    // Also remove partial temporary files on write/sync/rename failures.
    let _ = std::fs::remove_file(temporary);
    result
}

/// Finds packaged resources before consulting the development build directory.
/// macOS bundles keep resources outside Contents/MacOS; flat installations keep
/// them beside the executable. This lookup never depends on the working directory.
pub(crate) fn resource_directory(
    name: &str,
    development: &std::path::Path,
) -> Option<std::path::PathBuf> {
    let executable = std::env::current_exe().ok()?;
    resource_directory_at(&executable, name, development)
}

/// Resolves resource candidates independently of the running executable for tests.
fn resource_directory_at(
    executable: &std::path::Path,
    name: &str,
    development: &std::path::Path,
) -> Option<std::path::PathBuf> {
    let directory = executable.parent()?;
    let bundle = (directory.file_name()? == "MacOS")
        .then(|| {
            directory
                .parent()
                .map(|parent| parent.join("Resources").join(name))
        })
        .flatten();
    // Linux packages place resources under usr/lib/<executable>, including
    // within AppImage mounts. Resolve from the executable, not developer paths.
    let linux_package = if directory.file_name()? == "bin" {
        Some(
            directory
                .parent()?
                .join("lib")
                .join(executable.file_name()?)
                .join(name),
        )
    } else {
        None
    };
    [
        bundle,
        Some(directory.join(name)),
        linux_package,
        Some(development.to_path_buf()),
    ]
    .into_iter()
    .flatten()
    .find(|path| path.is_dir())
}

/// Returns the modifier used for standard editing and selection gestures.
pub(crate) fn primary_modifier() -> relm4::gtk::gdk::ModifierType {
    if cfg!(target_os = "macos") {
        relm4::gtk::gdk::ModifierType::META_MASK
    } else {
        relm4::gtk::gdk::ModifierType::CONTROL_MASK
    }
}

/// Escapes a bundle path for insertion into GdkPixbuf's quoted cache entries.
pub(crate) fn escape_gdk_pixbuf_cache_path(path: &str) -> String {
    path.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

#[cfg(test)]
mod tests {
    /// Simultaneous launches must expose only a complete cache, and each writer
    /// must clean up its own sibling file even when another writer wins the race.
    #[test]
    fn concurrent_cache_publishers_never_expose_partial_content() {
        use std::sync::{
            Arc, Barrier,
            atomic::{AtomicBool, Ordering},
        };
        let directory = std::env::temp_dir().join(format!("akhsia-cache-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("loaders.cache");
        let contents = vec![b'x'; 256 * 1024];
        let barrier = Arc::new(Barrier::new(9));
        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let reader = scope.spawn(|| {
                barrier.wait();
                while !done.load(Ordering::Acquire) {
                    match std::fs::read(&path) {
                        Ok(bytes) => assert_eq!(
                            bytes, contents,
                            "Readers must never observe a partial cache."
                        ),
                        Err(error) => assert_eq!(error.kind(), std::io::ErrorKind::NotFound),
                    }
                    std::thread::yield_now();
                }
            });
            let writers: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        super::publish_cache(&path, &contents)
                    })
                })
                .collect();
            let results: Vec<_> = writers.into_iter().map(|writer| writer.join()).collect();
            done.store(true, Ordering::Release);
            reader.join().unwrap();
            for result in results {
                result
                    .unwrap()
                    .expect("Concurrent cache publication should succeed.");
            }
        });
        assert_eq!(std::fs::read(&path).unwrap(), contents);
        assert_eq!(
            std::fs::read_dir(&directory).unwrap().count(),
            1,
            "Temporary files must be removed."
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// A partial file left by the previous direct-write implementation must be
    /// replaced, and a failed publication must not leave temporary files behind.
    #[test]
    fn cache_publication_repairs_truncated_files_and_cleans_up_failures() {
        let directory =
            std::env::temp_dir().join(format!("akhsia-cache-repair-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("loaders.cache");
        std::fs::write(&path, b"partial").unwrap();
        super::publish_cache(&path, b"complete cache").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"complete cache");
        let blocked = directory.join("blocked");
        std::fs::create_dir(&blocked).unwrap();
        assert!(super::publish_cache(&blocked, b"cannot replace a directory").is_err());
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 2);
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// A relocated bundle must use its own assets even when a stale development
    /// directory exists. The same resolver must support a flat Windows layout.
    #[test]
    fn packaged_resources_take_precedence_over_development_files() {
        let root = std::env::temp_dir().join(format!("akhsia-resources-{}", uuid::Uuid::new_v4()));
        let development = root.join("build/fonts");
        let bundled = root.join("Akhsia.app/Contents/Resources/fonts");
        let flat = root.join("windows/fonts");
        let appimage = root.join("AppDir/usr/lib/akhsia/fonts");
        for directory in [&development, &bundled, &flat, &appimage] {
            std::fs::create_dir_all(directory).unwrap();
        }
        assert_eq!(
            super::resource_directory_at(
                &root.join("Akhsia.app/Contents/MacOS/akhsia"),
                "fonts",
                &development
            ),
            Some(bundled)
        );
        assert_eq!(
            super::resource_directory_at(&root.join("windows/Akhsia.exe"), "fonts", &development),
            Some(flat)
        );
        assert_eq!(
            super::resource_directory_at(
                &root.join("AppDir/usr/bin/akhsia"),
                "fonts",
                &development
            ),
            Some(appimage)
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Cache strings quote module filenames, so bundle roots containing quote
    /// or backslash characters must be escaped before placeholder substitution.
    #[test]
    fn cache_paths_escape_quoted_string_characters() {
        assert_eq!(
            super::escape_gdk_pixbuf_cache_path("C:\\Users\\A \"B\""),
            "C:\\\\Users\\\\A \\\"B\\\""
        );
    }
}
