//! Registers the distributed font files before any report or widget is laid out.

use pango::prelude::*;
use std::path::Path;

/// Loads bundled fonts into the default PangoCairo font map shared by GTK and
/// report rendering on the main thread. Failures are returned to startup rather
/// than silently changing pagination through font substitution.
pub(crate) fn initialize() -> Result<(), String> {
    let directory =
        crate::platform::resource_directory("fonts", Path::new(env!("AKHSIA_BUNDLED_FONT_DIR")))
            .ok_or_else(|| String::from("Bundled font directory is missing."))?;
    let map = pangocairo::FontMap::default();
    load_directory(&map, &directory)
}

/// Windows-only stopgap: Pango's DirectWrite backend rebuilds its whole font
/// collection (and leaks memory) on every `add_font_file` call, so registering all
/// ~170 bundled files takes minutes and several GB. Until that is resolved, only
/// these files are registered on Windows. Set `AKHSIA_LOAD_ALL_FONTS=1` to load
/// everything for testing.
#[cfg(windows)]
const WINDOWS_FONT_ALLOWLIST: &[&str] = &["Montserrat-VariableFont_wght.ttf", "Caudex-Regular.ttf"];

/// Reports whether a font file should be registered on this platform.
fn should_load(path: &Path) -> bool {
    #[cfg(windows)]
    {
        if std::env::var_os("AKHSIA_LOAD_ALL_FONTS").is_none() {
            return path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| WINDOWS_FONT_ALLOWLIST.contains(&name));
        }
    }
    let _ = path;
    true
}

/// Visits font families recursively while ignoring license and documentation files.
fn load_directory(map: &pango::FontMap, directory: &Path) -> Result<(), String> {
    let mut entries = std::fs::read_dir(directory)
        .map_err(|error| format!("Cannot read bundled fonts: {error}"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Cannot inspect bundled fonts: {error}"))?;
    entries.sort();
    for path in entries {
        if path.is_dir() {
            load_directory(map, &path)?;
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                ["ttf", "otf", "ttc"]
                    .iter()
                    .any(|supported| extension.eq_ignore_ascii_case(supported))
            })
        {
            if !should_load(&path) {
                continue;
            }
            map.add_font_file(&path)
                .map_err(|error| format!("Cannot load bundled font {}: {error}", path.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// Loading the actual distributed files catches invalid assets and unsupported
    /// font-map backends; checking that a known family appears verifies registration.
    #[gtk4::test]
    fn bundled_families_are_registered() {
        super::initialize().expect("The packaged font assets must load successfully.");
        use pango::prelude::*;
        let families = pangocairo::FontMap::default().list_families();
        assert!(families.iter().any(|family| family.name() == "Montserrat"));
    }
}
