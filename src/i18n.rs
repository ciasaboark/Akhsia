use gettextrs::{LocaleCategory, bindtextdomain, pgettext, setlocale, textdomain};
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
    setlocale(LocaleCategory::LcAll, "");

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

/// Translates a contextual UI string.
#[allow(dead_code)]
pub(crate) fn trc(context: &str, text: &str) -> String {
    pgettext(context, text)
}

/// Finds the runtime locale directory.
fn locate_locale_dir() -> Option<PathBuf> {
    /*
     * Packaged builds should place `locale/` beside the executable. Development
     * builds fall back to the build-generated target locale directory.
     */
    let executable_locale_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.join("locale")));

    [executable_locale_dir, Some(PathBuf::from(BUILD_LOCALE_DIR))]
        .into_iter()
        .flatten()
        .find(|path| path.is_dir())
}
