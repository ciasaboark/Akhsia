//! Registers Akhsia with Windows for the current user: the `.akh` file type, and the thumbnail handler that makes
//! Explorer show the preview of a report as the icon of its file.
//!
//! The installer does this itself (`packaging/windows-installer.nsi` writes the same keys). A portable copy offers it as two
//! switches in Preferences instead, so that nothing is written to the registry unless the user asks. Everything is
//! written under `HKCU\Software\Classes`, so no administrator rights are needed, and each switch can be turned off
//! again.
//!
//! The class id of the handler is fixed in `crates/akhsia-thumbnail-windows`; keep the three places in step.

use std::io;
use std::path::{Path, PathBuf};

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

/// The class id of the thumbnail handler in `akhsia_thumbnail.dll`.
const THUMBNAIL_CLSID: &str = "{B7E3C5A2-4D18-4F6B-9A3E-2C8F51D07E96}";
/// The shell extension that Explorer asks for the thumbnail of a file type.
const THUMBNAIL_SHELL_EXTENSION: &str = "{E357FCCD-A995-4576-B01F-234630154E96}";
/// The file name of the handler, beside the executable.
const THUMBNAIL_DLL: &str = "akhsia_thumbnail.dll";
/// The name that the `.akh` type is registered under.
const FILE_TYPE: &str = "Akhsia.Report";
/// The value that asks Windows to draw a drop shadow around the thumbnail. The shadow is drawn by Windows, in the style
/// of the user's theme, and not by the thumbnail handler: Microsoft asks that handlers do not draw adornments.
const TREATMENT_DROP_SHADOW: u32 = 1;

/// Where registrations are made. In the application this is the user's own classes; a test points it at a scratch key
/// so that it never touches the real file associations.
pub(crate) struct Registry {
    /// The key that holds `CLSID`, the file types and the extensions, below `HKEY_CURRENT_USER`.
    classes: String,
    /// Whether to tell Explorer that associations changed. Only the real registry needs it.
    notify_explorer: bool,
}

impl Registry {
    /// The current user's file associations.
    pub(crate) fn user() -> Self {
        Self { classes: String::from(r"Software\Classes"), notify_explorer: true }
    }

    #[cfg(test)]
    fn scratch(classes: &str) -> Self {
        Self { classes: classes.to_string(), notify_explorer: false }
    }

    fn key(&self, path: &str) -> String {
        format!(r"{}\{path}", self.classes)
    }

    fn open(&self, path: &str) -> Option<RegKey> {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(self.key(path), KEY_READ).ok()
    }

    fn default_value(&self, path: &str) -> Option<String> {
        self.open(path)?.get_value::<String, _>("").ok()
    }

    fn set_default(&self, path: &str, value: &str) -> io::Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(self.key(path))?;
        key.set_value("", &value)
    }

    /// Removes a key and everything below it. A key that is not there is already removed.
    fn remove(&self, path: &str) -> io::Result<()> {
        match RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(self.key(path)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    fn finish(&self) {
        if self.notify_explorer {
            notify_associations_changed();
        }
    }

    /// The handler DLL that is registered, if any.
    pub(crate) fn thumbnail_dll(&self) -> Option<PathBuf> {
        let extension = self.default_value(&format!(r".akh\ShellEx\{THUMBNAIL_SHELL_EXTENSION}"))?;
        if !extension.eq_ignore_ascii_case(THUMBNAIL_CLSID) {
            return None;
        }
        self.default_value(&format!(r"CLSID\{THUMBNAIL_CLSID}\InprocServer32")).map(PathBuf::from)
    }

    /// Whether Windows is asked to draw a drop shadow around the thumbnails of `.akh` files.
    fn drop_shadow_requested(&self) -> bool {
        self.open(".akh").and_then(|key| key.get_value::<u32, _>("Treatment").ok()) == Some(TREATMENT_DROP_SHADOW)
    }

    /// Registers the handler `dll` for `.akh` files, or removes the registration.
    pub(crate) fn set_thumbnails(&self, dll: Option<&Path>) -> io::Result<()> {
        match dll {
            Some(dll) => {
                let server = format!(r"CLSID\{THUMBNAIL_CLSID}\InprocServer32");
                self.set_default(&format!(r"CLSID\{THUMBNAIL_CLSID}"), "Akhsia thumbnail handler")?;
                self.set_default(&server, &dll.to_string_lossy())?;
                let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(self.key(&server))?;
                key.set_value("ThreadingModel", &"Apartment")?;
                self.set_default(&format!(r".akh\ShellEx\{THUMBNAIL_SHELL_EXTENSION}"), THUMBNAIL_CLSID)?;
                // Microsoft describes the value as part of the program id of the associated program; the extension's
                // own key is what applies whichever program opens the files, so both are written.
                for path in [".akh", FILE_TYPE] {
                    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(self.key(path))?;
                    key.set_value("Treatment", &TREATMENT_DROP_SHADOW)?;
                }
            }
            None => {
                for path in [".akh", FILE_TYPE] {
                    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(self.key(path), winreg::enums::KEY_SET_VALUE) {
                        // A value that is not there is already removed.
                        let _ = key.delete_value("Treatment");
                    }
                }
                self.remove(&format!(r".akh\ShellEx\{THUMBNAIL_SHELL_EXTENSION}"))?;
                // The extension's other handlers, if it has any, are not ours to remove.
                if let Some(shell_ex) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(self.key(r".akh\ShellEx")).ok() {
                    if shell_ex.enum_keys().next().is_none() {
                        self.remove(r".akh\ShellEx")?;
                    }
                }
                self.remove(&format!(r"CLSID\{THUMBNAIL_CLSID}"))?;
            }
        }
        self.finish();
        Ok(())
    }

    /// The program that `.akh` files are registered to open with, if any.
    pub(crate) fn file_type_command(&self) -> Option<String> {
        self.default_value(&format!(r"{FILE_TYPE}\shell\open\command"))
    }

    /// Whether Akhsia is offered for `.akh` files ("Open with").
    pub(crate) fn file_type_registered(&self) -> bool {
        self.file_type_command().is_some()
            && self
                .open(r".akh\OpenWithProgids")
                .is_some_and(|key| key.get_raw_value(FILE_TYPE).is_ok())
    }

    /// Registers `executable` as a program that opens `.akh` files, or removes the registration. Windows decides the
    /// default program itself, from the user's choice in Settings; this makes Akhsia one of the choices.
    pub(crate) fn set_file_type(&self, executable: Option<&Path>) -> io::Result<()> {
        match executable {
            Some(executable) => {
                self.set_default(FILE_TYPE, "Akhsia Report")?;
                self.set_default(&format!(r"{FILE_TYPE}\shell\open\command"), &open_command(executable))?;
                let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(self.key(r".akh\OpenWithProgids"))?;
                key.set_value(FILE_TYPE, &"")?;
            }
            None => {
                self.remove(FILE_TYPE)?;
                if let Some(key) = RegKey::predef(HKEY_CURRENT_USER)
                    .open_subkey_with_flags(self.key(r".akh\OpenWithProgids"), winreg::enums::KEY_SET_VALUE)
                    .ok()
                {
                    // A value that is not there is already removed.
                    let _ = key.delete_value(FILE_TYPE);
                }
            }
        }
        self.finish();
        Ok(())
    }
}

/// The command that opens a report: the program and the file, both quoted for paths with spaces.
fn open_command(executable: &Path) -> String {
    format!("\"{}\" \"%1\"", executable.display())
}

/// Tells Explorer that file associations changed, so that it asks for icons and thumbnails again.
fn notify_associations_changed() {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHChangeNotify(event: i32, flags: u32, item1: *const core::ffi::c_void, item2: *const core::ffi::c_void);
    }
    const SHCNE_ASSOCCHANGED: i32 = 0x0800_0000;
    // SAFETY: an association change takes no items, so both pointers are null.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, 0, std::ptr::null(), std::ptr::null()) };
}

/// The handler DLL that is installed beside this program, if it is there. A development build does not have one.
pub(crate) fn bundled_thumbnail_dll() -> Option<PathBuf> {
    let dll = std::env::current_exe().ok()?.parent()?.join(THUMBNAIL_DLL);
    dll.is_file().then_some(dll)
}

/// Registers the handler that is installed beside this program, or removes the registration.
pub(crate) fn set_thumbnails(enabled: bool) -> Result<(), String> {
    let registry = Registry::user();
    if enabled {
        let dll = bundled_thumbnail_dll().ok_or_else(|| format!("{THUMBNAIL_DLL} was not found beside Akhsia.exe"))?;
        registry.set_thumbnails(Some(&dll))
    } else {
        registry.set_thumbnails(None)
    }
    .map_err(|error| error.to_string())
}

/// Registers this program for `.akh` files, or removes the registration.
pub(crate) fn set_file_type(enabled: bool) -> Result<(), String> {
    let registry = Registry::user();
    if enabled {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        registry.set_file_type(Some(&executable))
    } else {
        registry.set_file_type(None)
    }
    .map_err(|error| error.to_string())
}

/// Whether the thumbnail handler of this copy of Akhsia is registered.
pub(crate) fn thumbnails_enabled() -> bool {
    Registry::user().thumbnail_dll().is_some()
}

/// Whether this copy of Akhsia is registered for `.akh` files.
pub(crate) fn file_type_enabled() -> bool {
    Registry::user().file_type_registered()
}

/// Brings registrations that the user turned on back in line with where this copy of Akhsia now is.
///
/// A portable folder can be moved or copied. A registration that still names the old place would stop working, or
/// open an old copy, so it is pointed at this one. Nothing is registered that was not already.
pub(crate) fn repair_registrations() {
    let registry = Registry::user();
    repair_thumbnail(&registry, bundled_thumbnail_dll());
    if let (Some(command), Ok(executable)) = (registry.file_type_command(), std::env::current_exe()) {
        if registry.file_type_registered() && command != open_command(&executable) {
            let _ = registry.set_file_type(Some(&executable));
        }
    }
}

/// Points a registered thumbnail handler at the copy beside this program. Without such a copy (a development build,
/// for example), a registration is kept only while the handler it names still exists; otherwise Explorer would keep
/// trying to load a missing DLL, so the registration is removed.
fn repair_thumbnail(registry: &Registry, bundled: Option<PathBuf>) {
    let Some(registered) = registry.thumbnail_dll() else {
        return;
    };
    match bundled {
        // A registration made before the shadow was asked for gets it too.
        Some(bundled) => {
            if registered != bundled || !registry.drop_shadow_requested() {
                let _ = registry.set_thumbnails(Some(&bundled));
            }
        }
        None if !registered.is_file() => {
            let _ = registry.set_thumbnails(None);
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch registry that is removed afterwards, so the test never touches the real associations.
    struct Scratch(String);

    impl Scratch {
        fn new(name: &str) -> (Self, Registry) {
            let root = format!(r"Software\Akhsia-test\{}-{name}", std::process::id());
            (Self(root.clone()), Registry::scratch(&root))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.0);
            let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey(r"Software\Akhsia-test");
        }
    }

    #[test]
    fn the_thumbnail_handler_is_registered_and_removed() {
        let (_scratch, registry) = Scratch::new("thumbnails");
        assert_eq!(registry.thumbnail_dll(), None);
        let dll = Path::new(r"C:\Apps\Akhsia Portable\akhsia_thumbnail.dll");
        registry.set_thumbnails(Some(dll)).unwrap();
        assert_eq!(registry.thumbnail_dll().as_deref(), Some(dll));
        let server = registry.open(&format!(r"CLSID\{THUMBNAIL_CLSID}\InprocServer32")).unwrap();
        assert_eq!(server.get_value::<String, _>("ThreadingModel").unwrap(), "Apartment");
        // Windows is asked to draw the shadow around the thumbnail.
        for path in [".akh", FILE_TYPE] {
            assert_eq!(registry.open(path).unwrap().get_value::<u32, _>("Treatment").unwrap(), TREATMENT_DROP_SHADOW, "{path}");
        }

        // Registering again from another place replaces the path rather than adding a second one.
        let moved = Path::new(r"D:\Moved\akhsia_thumbnail.dll");
        registry.set_thumbnails(Some(moved)).unwrap();
        assert_eq!(registry.thumbnail_dll().as_deref(), Some(moved));

        registry.set_thumbnails(None).unwrap();
        assert_eq!(registry.thumbnail_dll(), None);
        assert!(registry.open(&format!(r"CLSID\{THUMBNAIL_CLSID}")).is_none());
        assert!(registry.open(r".akh\ShellEx").is_none(), "the empty extension key is removed too");
        for path in [".akh", FILE_TYPE] {
            let still = registry.open(path).is_some_and(|key| key.get_value::<u32, _>("Treatment").is_ok());
            assert!(!still, "the shadow is no longer asked for on {path}");
        }
        registry.set_thumbnails(None).unwrap();
    }

    #[test]
    fn the_handlers_of_other_programs_are_left_alone() {
        let (_scratch, registry) = Scratch::new("others");
        registry.set_default(r".akh\ShellEx\{00000000-0000-0000-0000-000000000001}", "{other}").unwrap();
        registry.set_thumbnails(Some(Path::new(r"C:\a\akhsia_thumbnail.dll"))).unwrap();
        registry.set_thumbnails(None).unwrap();
        assert_eq!(registry.default_value(r".akh\ShellEx\{00000000-0000-0000-0000-000000000001}").as_deref(), Some("{other}"));
    }

    #[test]
    fn a_thumbnail_registration_whose_handler_is_gone_is_removed_when_there_is_no_copy_to_point_at() {
        let (_scratch, registry) = Scratch::new("stale-thumbnails");
        let missing = Path::new(r"C:\Akhsia-does-not-exist\akhsia_thumbnail.dll");
        registry.set_thumbnails(Some(missing)).unwrap();
        repair_thumbnail(&registry, None);
        assert_eq!(registry.thumbnail_dll(), None, "a registration to a missing DLL is removed");
    }

    #[test]
    fn a_thumbnail_registration_whose_handler_exists_is_kept_when_there_is_no_copy_to_point_at() {
        let (_scratch, registry) = Scratch::new("kept-thumbnails");
        let present = std::env::current_exe().unwrap();
        registry.set_thumbnails(Some(&present)).unwrap();
        repair_thumbnail(&registry, None);
        assert_eq!(registry.thumbnail_dll().as_deref(), Some(present.as_path()));
        registry.set_thumbnails(None).unwrap();
    }

    #[test]
    fn the_file_type_is_registered_and_removed() {
        let (_scratch, registry) = Scratch::new("file-type");
        assert!(!registry.file_type_registered());
        let executable = Path::new(r"C:\Apps\Akhsia Portable\Akhsia.exe");
        registry.set_file_type(Some(executable)).unwrap();
        assert!(registry.file_type_registered());
        assert_eq!(registry.file_type_command().unwrap(), r#""C:\Apps\Akhsia Portable\Akhsia.exe" "%1""#);

        registry.set_file_type(None).unwrap();
        assert!(!registry.file_type_registered());
        assert!(registry.file_type_command().is_none());
        registry.set_file_type(None).unwrap();
    }
}
