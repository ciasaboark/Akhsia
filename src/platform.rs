//! Platform conventions shared by custom widgets and resource consumers.

/// Sets bundled GTK data locations before GLib caches its default search paths.
/// No environment changes occur after GTK initialization or worker creation.
pub(crate) fn initialize_runtime() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if clears_appimage_theme(std::env::var_os("APPIMAGE").is_some(), std::env::var_os("APPIMAGE_GTK_THEME").is_some()) {
        relm4::gtk::glib::unsetenv("GTK_THEME");
    }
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

/// Whether to remove the `GTK_THEME` that the AppImage's GTK start-up hook (from linuxdeploy-plugin-gtk) sets. The hook
/// forces GTK's own Adwaita theme, which replaces libadwaita's stylesheet: text on cards turns white and the accent
/// colour is lost. Without it, the AppImage follows the desktop's light or dark setting as the other builds do. A
/// person who sets `APPIMAGE_GTK_THEME` chose that theme, and keeps it; the hook does not export that name, so it
/// reaches Akhsia only when the person set it.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn clears_appimage_theme(in_appimage: bool, theme_chosen: bool) -> bool {
    in_appimage && !theme_chosen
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

/// The longest path, in characters, that Windows takes without the `\\?\` prefix (`MAX_PATH`, which counts the end).
const WINDOWS_MAX_PLAIN_PATH: usize = 260;

/// The plain form of a Windows extended-length path, as a person writes it: `\\?\C:\Users\me` is `C:\Users\me`, and
/// `\\?\UNC\server\share\x` is `\\server\share\x`. `None` when the text is not an extended-length path, or when it
/// cannot be written plainly: a path of 260 characters or more, or one with a name that only the extended form allows,
/// such as one that ends in a dot or a space, or is a device name like `CON`.
///
/// This works on the text, so that it can be tested on every system.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn simplify_extended_path(text: &str) -> Option<String> {
    let rest = text.strip_prefix(r"\\?\")?;
    let (plain, names) = if let Some(unc) = rest.strip_prefix(r"UNC\") {
        // The server and the share are not names of files, and are left as they are.
        let mut parts = unc.splitn(3, '\\');
        let (server, share, below) = (parts.next()?, parts.next()?, parts.next().unwrap_or(""));
        if server.is_empty() || share.is_empty() {
            return None;
        }
        (format!(r"\\{unc}"), below.to_string())
    } else {
        let bytes = rest.as_bytes();
        let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
        if !drive || (bytes.len() > 2 && bytes[2] != b'\\') {
            return None;
        }
        (rest.to_string(), rest[2..].trim_start_matches('\\').to_string())
    };
    if plain.chars().count() >= WINDOWS_MAX_PLAIN_PATH {
        return None;
    }
    let plain_name = |name: &str| {
        if name.is_empty() {
            return true;
        }
        let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
        !(device
            || name.ends_with('.')
            || name.ends_with(' ')
            || name.contains(['<', '>', ':', '"', '|', '?', '*', '/']))
    };
    names.split('\\').all(plain_name).then_some(plain)
}

/// A path as a person writes it, for showing and for handing to other programs: without the `\\?\` that Windows
/// puts on the paths it makes absolute, when the path can be written without it. Other systems keep the path as it is.
pub(crate) fn simplify_path(path: &std::path::Path) -> std::path::PathBuf {
    #[cfg(windows)]
    if let Some(plain) = path.to_str().and_then(simplify_extended_path) {
        return std::path::PathBuf::from(plain);
    }
    path.to_path_buf()
}

/// The kinds of address [`open_uri`] opens: web pages and local files. Anything else is refused, so that nothing that
/// reaches it can start a program by its address.
const OPENABLE_SCHEMES: [&str; 3] = ["http", "https", "file"];

/// Whether `uri` is of a kind [`open_uri`] opens.
fn is_openable(uri: &str) -> bool {
    uri.split_once(':').is_some_and(|(scheme, _)| OPENABLE_SCHEMES.iter().any(|allowed| scheme.eq_ignore_ascii_case(allowed)))
}

/// Asks the system to open a web page or a `file:` address with the user's default application, such as the browser
/// for a web page. On Linux GIO does it; on Windows and macOS the system's own call does, as GIO on Windows needs a
/// helper program that is not installed with Akhsia.
pub(crate) fn open_uri(uri: &str) -> Result<(), String> {
    if !is_openable(uri) {
        log::warn!("Refused to open {uri}: only web and file addresses are opened");
        return Err(format!("{uri} is not a web or file address."));
    }
    launch(uri).inspect_err(|error| log::warn!("Unable to open {uri}: {error}"))
}

/// Asks the system to open a file with its default application, or a folder in the file manager.
pub(crate) fn open_path(path: &std::path::Path) -> Result<(), String> {
    use relm4::gtk::gio::prelude::FileExt;
    open_uri(&relm4::gtk::gio::File::for_path(path).uri())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn launch(uri: &str) -> Result<(), String> {
    use relm4::gtk::gio;
    gio::AppInfo::launch_default_for_uri(uri, None::<&gio::AppLaunchContext>).map_err(|error| error.to_string())
}

#[cfg(any(windows, target_os = "macos"))]
fn launch(uri: &str) -> Result<(), String> {
    use relm4::gtk::gio::prelude::FileExt;
    // A file is handed over as its path, which is what the system's call takes for one.
    let file = relm4::gtk::gio::File::for_uri(uri);
    let result = match file.uri_scheme().as_deref() {
        Some(scheme) if scheme.eq_ignore_ascii_case("file") => match file.path() {
            Some(path) => open::that_detached(path),
            None => return Err(format!("{uri} does not name a local file.")),
        },
        _ => open::that_detached(uri),
    };
    result.map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::simplify_extended_path as simplify;

    #[test]
    fn only_web_and_file_addresses_are_opened() {
        for uri in ["https://apps.phobotic.io/akhsia/", "http://localhost:8000/x", "file:///tmp/a%20b.akh", "HTTPS://EXAMPLE.COM"] {
            assert!(super::is_openable(uri), "{uri}");
        }
        for uri in ["javascript:alert(1)", "ms-settings:privacy", "smb://server/share", "akhsia:connections", r"C:\Windows\calc.exe", "calc.exe", ""] {
            assert!(!super::is_openable(uri), "{uri}");
            // Refused before anything is asked of the system.
            assert!(super::open_uri(uri).is_err(), "{uri}");
        }
    }

    #[test]
    fn a_drive_path_loses_its_extended_prefix() {
        assert_eq!(simplify(r"\\?\C:\Users\Jonathan Nelson\Documents\Report1 (9).xlsx").as_deref(), Some(r"C:\Users\Jonathan Nelson\Documents\Report1 (9).xlsx"));
        assert_eq!(simplify(r"\\?\d:\").as_deref(), Some(r"d:\"));
        assert_eq!(simplify(r"\\?\C:").as_deref(), Some("C:"));
    }

    #[test]
    fn a_network_path_becomes_a_plain_network_path() {
        assert_eq!(simplify(r"\\?\UNC\server\share\folder\file.csv").as_deref(), Some(r"\\server\share\folder\file.csv"));
        assert_eq!(simplify(r"\\?\UNC\server\share").as_deref(), Some(r"\\server\share"));
        assert_eq!(simplify(r"\\?\UNC\server"), None, "there is no share");
    }

    #[test]
    fn what_is_not_an_extended_path_is_left_alone() {
        for text in [r"C:\Users\me", r"\\server\share\x", r"/home/me", "", r"\\.\COM1", r"\\?\Volume{1234}\x", r"\\?\C:file"] {
            assert_eq!(simplify(text), None, "{text}");
        }
    }

    #[test]
    fn a_path_that_only_the_extended_form_can_hold_keeps_it() {
        let long = format!(r"\\?\C:\{}", "a".repeat(300));
        assert_eq!(simplify(&long), None, "too long for a plain path");
        let just_fits = format!(r"\\?\C:\{}", "a".repeat(250));
        assert!(simplify(&just_fits).is_some());
        for name in ["trailing.", "trailing ", "CON", "con.txt", "NUL", "COM1", "lpt9.log", "a:b", "what?", "a*b"] {
            assert_eq!(simplify(&format!(r"\\?\C:\dir\{name}")), None, "{name}");
        }
        // Names that only look like device names are fine.
        assert!(simplify(r"\\?\C:\dir\CONSOLE.txt").is_some());
        assert!(simplify(r"\\?\C:\dir\COM10").is_some());
    }

    /// Only Windows paths are changed. On other systems `\\?\C:\x` is an ordinary, if odd, file name.
    #[cfg(not(windows))]
    #[test]
    fn paths_are_never_changed_outside_windows() {
        for text in [r"\\?\C:\Users\me\file.xlsx", r"\\?\UNC\server\share\x", "/home/me/Report (1).xlsx", "relative/path"] {
            assert_eq!(super::simplify_path(std::path::Path::new(text)), std::path::PathBuf::from(text), "{text}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_path_made_absolute_by_windows_is_shown_plainly() {
        let canonical = std::env::temp_dir().canonicalize().unwrap();
        assert!(canonical.to_string_lossy().starts_with(r"\\?\"), "this is where the prefix comes from");
        let plain = super::simplify_path(&canonical);
        assert!(!plain.to_string_lossy().starts_with(r"\\?\"));
        assert_eq!(plain.canonicalize().unwrap(), canonical, "and it is the same place");
    }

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

    #[test]
    fn only_an_appimage_without_a_chosen_theme_loses_gtk_theme() {
        assert!(super::clears_appimage_theme(true, false));
        assert!(!super::clears_appimage_theme(true, true), "the person chose the theme");
        assert!(!super::clears_appimage_theme(false, false), "not an AppImage: GTK_THEME is the person's own");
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
