use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use directories::BaseDirs;

use crate::app_settings::AppSettings;
use crate::build_info;

/// Stable application identifier used by the Linux desktop metadata.
pub(crate) const APP_ID: &str = "io.phobotic.akhsia";
/// Human-readable application name used in desktop metadata.
pub(crate) const APP_NAME: &str = "Akhsia";
/// Desktop entry summary shown in launchers and menus.
pub(crate) const APP_COMMENT: &str = "Create and run Akhsia report files";
/// Custom MIME type used for Akhsia report files.
pub(crate) const MIME_TYPE: &str = "application/vnd.akhsia.akh";
/// File type icon name used for `.akh` files.
pub(crate) const MIME_ICON_NAME: &str = "io.phobotic.akhsia-report";
/// Application icon name used by the desktop entry.
pub(crate) const APP_ICON_NAME: &str = APP_ID;
/// Desktop file name written by the integration command.
pub(crate) const DESKTOP_FILE_NAME: &str = "io.phobotic.akhsia.desktop";
/// MIME XML file name written by the integration command.
pub(crate) const MIME_XML_FILE_NAME: &str = "application-vnd.akhsia.akh.xml";

const APP_ICON_32: &[u8] = include_bytes!("../packaging/icons/32x32.png");
const APP_ICON_128: &[u8] = include_bytes!("../packaging/icons/128x128.png");
const APP_ICON_256: &[u8] = include_bytes!("../packaging/icons/256x256.png");

/// Summary of a desktop integration installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DesktopIntegrationInstallResult {
    /// UTC timestamp recorded after installation.
    pub last_ran_utc: String,
    /// Absolute path of the written desktop file.
    pub desktop_file_path: PathBuf,
    /// Absolute path of the written MIME XML file.
    pub mime_file_path: PathBuf,
    /// Non-fatal warnings emitted by cache refresh commands.
    pub warnings: Vec<String>,
}

/// Errors returned by the AppImage desktop integration workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DesktopIntegrationError {
    /// The current build is not an AppImage build.
    NotAppImageBuild,
    /// The current process does not expose the AppImage path.
    MissingAppImagePath,
    /// The user home directory could not be resolved.
    MissingHomeDirectory,
    /// A required file operation failed.
    Io(String),
    /// A required external command is missing or failed.
    CommandFailed { command: String, message: String },
}

impl std::fmt::Display for DesktopIntegrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAppImageBuild => write!(
                f,
                "desktop integration is only available in AppImage builds"
            ),
            Self::MissingAppImagePath => write!(f, "the APPIMAGE environment variable is missing"),
            Self::MissingHomeDirectory => write!(f, "unable to resolve the user home directory"),
            Self::Io(message) => f.write_str(message),
            Self::CommandFailed { command, message } => {
                write!(f, "{command} failed: {message}")
            }
        }
    }
}

impl std::error::Error for DesktopIntegrationError {}

/// Returns true when the current binary was built for AppImage distribution.
pub(crate) fn is_appimage_build() -> bool {
    build_info::is_appimage_release_target()
}

/// Returns whether the app should offer desktop integration to the user.
pub(crate) fn should_offer_desktop_integration(settings: &AppSettings) -> bool {
    is_appimage_build() && settings.desktop_integration.last_ran_utc.is_none()
}

/// Returns whether the current app already has recorded desktop integration state.
pub(crate) fn has_desktop_integration(settings: &AppSettings) -> bool {
    settings.desktop_integration.last_ran_utc.is_some()
}

/// Installs the per-user desktop metadata required for AppImage integration.
pub(crate) fn install_desktop_integration()
-> Result<DesktopIntegrationInstallResult, DesktopIntegrationError> {
    if !is_appimage_build() {
        return Err(DesktopIntegrationError::NotAppImageBuild);
    }

    let appimage_path = current_appimage_path()?;
    let home_dir = BaseDirs::new()
        .map(|dirs| dirs.home_dir().to_path_buf())
        .ok_or(DesktopIntegrationError::MissingHomeDirectory)?;

    let data_root = home_dir.join(".local/share");
    let applications_dir = data_root.join("applications");
    let mime_packages_dir = data_root.join("mime/packages");
    let icons_root = data_root.join("icons/hicolor");

    fs::create_dir_all(&applications_dir).map_err(|error| {
        DesktopIntegrationError::Io(format!(
            "unable to create {}: {error}",
            applications_dir.display()
        ))
    })?;
    fs::create_dir_all(&mime_packages_dir).map_err(|error| {
        DesktopIntegrationError::Io(format!(
            "unable to create {}: {error}",
            mime_packages_dir.display()
        ))
    })?;

    for (size, bytes) in icon_sources() {
        let app_icon_dir = icons_root.join(format!("{size}x{size}/apps"));
        let mime_icon_dir = icons_root.join(format!("{size}x{size}/mimetypes"));
        fs::create_dir_all(&app_icon_dir).map_err(|error| {
            DesktopIntegrationError::Io(format!(
                "unable to create {}: {error}",
                app_icon_dir.display()
            ))
        })?;
        fs::create_dir_all(&mime_icon_dir).map_err(|error| {
            DesktopIntegrationError::Io(format!(
                "unable to create {}: {error}",
                mime_icon_dir.display()
            ))
        })?;

        fs::write(app_icon_dir.join(format!("{APP_ICON_NAME}.png")), bytes).map_err(|error| {
            DesktopIntegrationError::Io(format!("unable to write app icon: {error}"))
        })?;
        fs::write(mime_icon_dir.join(format!("{MIME_ICON_NAME}.png")), bytes).map_err(|error| {
            DesktopIntegrationError::Io(format!("unable to write MIME icon: {error}"))
        })?;
    }

    let mime_xml_path = mime_packages_dir.join(MIME_XML_FILE_NAME);
    fs::write(&mime_xml_path, mime_xml_contents()).map_err(|error| {
        DesktopIntegrationError::Io(format!(
            "unable to write {}: {error}",
            mime_xml_path.display()
        ))
    })?;

    let desktop_file_path = applications_dir.join(DESKTOP_FILE_NAME);
    fs::write(&desktop_file_path, desktop_file_contents(&appimage_path)).map_err(|error| {
        DesktopIntegrationError::Io(format!(
            "unable to write {}: {error}",
            desktop_file_path.display()
        ))
    })?;

    let mut warnings = Vec::new();
    warnings.extend(run_best_effort_command(
        "update-mime-database",
        &[data_root.to_str().ok_or_else(|| {
            DesktopIntegrationError::Io(String::from("unable to format mime database path"))
        })?],
    ));
    warnings.extend(run_best_effort_command(
        "update-desktop-database",
        &[applications_dir.to_str().ok_or_else(|| {
            DesktopIntegrationError::Io(String::from("unable to format desktop database path"))
        })?],
    ));
    warnings.extend(run_best_effort_command(
        "gtk-update-icon-cache",
        &[
            "-f",
            "-t",
            icons_root.to_str().ok_or_else(|| {
                DesktopIntegrationError::Io(String::from("unable to format icon cache path"))
            })?,
        ],
    ));

    let last_ran_utc = current_utc_timestamp()?;
    Ok(DesktopIntegrationInstallResult {
        last_ran_utc,
        desktop_file_path,
        mime_file_path: mime_xml_path,
        warnings,
    })
}

/// Sets Akhsia as the default application for `.akh` files.
pub(crate) fn set_default_for_akh() -> Result<(), DesktopIntegrationError> {
    if !is_appimage_build() {
        return Err(DesktopIntegrationError::NotAppImageBuild);
    }

    let desktop_file_path = desktop_file_path();
    let status = Command::new("xdg-mime")
        .arg("default")
        .arg(desktop_file_path)
        .arg(MIME_TYPE)
        .status()
        .map_err(|error| DesktopIntegrationError::CommandFailed {
            command: String::from("xdg-mime"),
            message: error.to_string(),
        })?;

    if !status.success() {
        return Err(DesktopIntegrationError::CommandFailed {
            command: String::from("xdg-mime"),
            message: String::from("xdg-mime default returned a non-zero exit status"),
        });
    }

    Ok(())
}

/// Returns the suggested install status text for the preferences page.
pub(crate) fn integration_status_text(settings: &AppSettings) -> String {
    if let Some(timestamp) = &settings.desktop_integration.last_ran_utc {
        format!(
            "Desktop integration was last installed at {timestamp}.\nDesktop file: {}\nMIME file: {}",
            settings
                .desktop_integration
                .desktop_file_path
                .as_deref()
                .unwrap_or("not recorded"),
            settings
                .desktop_integration
                .mime_file_path
                .as_deref()
                .unwrap_or("not recorded"),
        )
    } else {
        String::from(
            "Desktop integration has not been installed yet. Installing it will create a desktop file, MIME registration, and icons in the user's home directory.",
        )
    }
}

/// Returns the AppImage path that should be embedded into the desktop file.
fn current_appimage_path() -> Result<PathBuf, DesktopIntegrationError> {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .ok_or(DesktopIntegrationError::MissingAppImagePath)
}

/// Returns the desktop file path name that should be used for default-app registration.
fn desktop_file_path() -> &'static str {
    DESKTOP_FILE_NAME
}

/// Returns the current UTC timestamp in the same format used by build metadata.
fn current_utc_timestamp() -> Result<String, DesktopIntegrationError> {
    let timestamp = relm4::gtk::glib::DateTime::now_utc().map_err(|_| {
        DesktopIntegrationError::Io(String::from("unable to resolve current UTC time"))
    })?;
    timestamp
        .format("%Y-%m-%dT%H:%M:%SZ")
        .map(|value| value.to_string())
        .map_err(|error| DesktopIntegrationError::Io(format!("unable to format UTC time: {error}")))
}

/// Returns the MIME XML payload for the Akhsia report file type.
fn mime_xml_contents() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n  <mime-type type=\"{MIME_TYPE}\">\n    <comment>Akhsia report file</comment>\n    <glob pattern=\"*.akh\"/>\n  </mime-type>\n</mime-info>\n"
    )
}

/// Returns the desktop entry contents with the current AppImage path embedded.
fn desktop_file_contents(appimage_path: &Path) -> String {
    let exec_path = escape_desktop_exec_value(appimage_path);
    format!(
        "[Desktop Entry]\nType=Application\nName={APP_NAME}\nComment={APP_COMMENT}\nExec={exec_path} %f\nIcon={APP_ICON_NAME}\nTerminal=false\nCategories=Office;Development;\nMimeType={MIME_TYPE};\nStartupNotify=true\n"
    )
}

/// Escapes a path for use in the desktop entry Exec field.
fn escape_desktop_exec_value(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "\\\\")
        .replace(' ', "\\s")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
}

/// Returns the icon bytes paired with their target size.
fn icon_sources() -> [(u32, &'static [u8]); 3] {
    [(32, APP_ICON_32), (128, APP_ICON_128), (256, APP_ICON_256)]
}

/// Runs one optional cache-update command and converts failures into warnings.
fn run_best_effort_command(command: &str, args: &[&str]) -> Vec<String> {
    let status = Command::new(command).args(args).status();
    match status {
        Ok(status) if status.success() => Vec::new(),
        Ok(status) => vec![format!(
            "{command} exited with status {}",
            status
                .code()
                .map_or_else(|| String::from("unknown"), |code| code.to_string())
        )],
        Err(error) => vec![format!(
            "{command} is unavailable or failed to start: {error}"
        )],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_target_detection_uses_appimage_substring() {
        assert_eq!(
            super::is_appimage_build(),
            build_info::is_appimage_release_target()
        );
    }

    #[test]
    fn desktop_file_contents_embeds_appimage_path_and_mime_type() {
        let contents = desktop_file_contents(Path::new("/tmp/Akhsia.AppImage"));
        assert!(contents.contains("Exec=/tmp/Akhsia.AppImage %f"));
        assert!(contents.contains("MimeType=application/vnd.akhsia.akh;"));
        assert!(contents.contains("Icon=io.phobotic.akhsia"));
    }

    #[test]
    fn mime_xml_contents_declares_akh_glob() {
        let xml = mime_xml_contents();
        assert!(xml.contains("application/vnd.akhsia.akh"));
        assert!(xml.contains("*.akh"));
    }
}
