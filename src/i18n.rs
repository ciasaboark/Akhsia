#[cfg(not(any(windows, target_os = "macos")))]
use gettextrs::{LocaleCategory, setlocale};
use gettextrs::{bindtextdomain, pgettext, textdomain};
use std::path::PathBuf;

/// Runtime gettext domain for Akhsia user-facing strings.
const TEXT_DOMAIN: &str = env!("AKHSIA_GETTEXT_DOMAIN");

/// Build-time locale directory generated from the checked-in PO catalogs.
const BUILD_LOCALE_DIR: &str = env!("AKHSIA_LOCALE_DIR");

/// Initializes gettext lookup for user-facing UI strings.
pub(crate) fn initialize() {
    /*
     * An empty locale asks gettext to use the host process locale. If no matching
     * catalog exists, gettext falls back to the source strings.
     */
    if !initialize_system_locale() {
        log::warn!("unable to initialize the system locale");
    }

    if let Some(locale_dir) = locate_locale_dir() {
        if let Err(error) = bindtextdomain(TEXT_DOMAIN, &locale_dir) {
            log::warn!(
                "unable to bind gettext domain '{}' to '{}': {}",
                TEXT_DOMAIN,
                locale_dir.display(),
                error
            );
        }
    } else {
        log::warn!("unable to locate gettext locale directory");
    }

    if let Err(error) = textdomain(TEXT_DOMAIN) {
        log::warn!(
            "unable to set gettext text domain '{}': {}",
            TEXT_DOMAIN,
            error
        );
    }
}

/// Uses Windows and Darwin's LC_ALL value instead of gettext-rs's Linux value (6).
/// Passing the Unix category to the MSVC CRT invokes its fatal invalid-argument
/// handler before the application can create a window.
#[cfg(any(windows, target_os = "macos"))]
fn initialize_system_locale() -> bool {
    unsafe extern "C" {
        /// Initializes or queries the locale in the C runtime linked by Rust.
        fn setlocale(
            category: std::ffi::c_int,
            locale: *const std::ffi::c_char,
        ) -> *mut std::ffi::c_char;
    }

    // Windows and Darwin define LC_ALL as zero. The empty, NUL-terminated string asks
    // the CRT for the user's default locale; we only inspect the returned pointer.
    unsafe { !setlocale(0, c"".as_ptr()).is_null() }
}

/// Uses gettext's locale categories on platforms where they match the C runtime.
#[cfg(not(any(windows, target_os = "macos")))]
fn initialize_system_locale() -> bool {
    setlocale(LocaleCategory::LcAll, "").is_some()
}

/// Translates a contextual UI string.
#[allow(dead_code)]
pub(crate) fn trc(context: &str, text: &str) -> String {
    pgettext(context, text)
}

/// Finds the runtime locale directory.
fn locate_locale_dir() -> Option<PathBuf> {
    crate::platform::resource_directory("locale", std::path::Path::new(BUILD_LOCALE_DIR))
}

#[cfg(all(test, any(windows, target_os = "macos")))]
mod tests {
    /// Exercise the actual CRT call: using gettext-rs's LC_ALL value aborts
    /// the process rather than returning an ordinary error on MSVC Windows.
    #[test]
    fn system_locale_initialization_uses_a_valid_windows_category() {
        assert!(
            super::initialize_system_locale(),
            "The Windows CRT should accept its native LC_ALL category and default locale."
        );
    }
}
