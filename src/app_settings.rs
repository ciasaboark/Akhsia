use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::state::ConnectionProfile;

/// Stores the persisted application settings payload.
#[derive(Debug, Default, Deserialize, Serialize)]
struct AppSettingsFile {
    /// Stores the saved DSN-less connection definitions.
    #[serde(default)]
    connection_profiles: Vec<ConnectionProfile>,
}

/// Loads the saved connection profiles from the per-user settings file.
pub(crate) fn load_connection_profiles() -> Result<Vec<ConnectionProfile>, String> {
    let Some(settings_path) = settings_file_path() else {
        return Ok(Vec::new());
    };

    if !settings_path.exists() {
        return Ok(Vec::new());
    }

    let json = fs::read_to_string(&settings_path).map_err(|error| {
        format!(
            "Unable to read application settings from {}: {error}",
            settings_path.display()
        )
    })?;
    let settings: AppSettingsFile = serde_json::from_str(&json).map_err(|error| {
        format!(
            "Unable to parse application settings from {}: {error}",
            settings_path.display()
        )
    })?;

    Ok(settings
        .connection_profiles
        .into_iter()
        .map(|mut profile| {
            profile.sync_connection_type_from_driver();
            profile
        })
        .collect())
}

/// Saves the current connection profiles to the per-user settings file.
pub(crate) fn save_connection_profiles(
    connection_profiles: &[ConnectionProfile],
) -> Result<(), String> {
    let Some(settings_path) = settings_file_path() else {
        return Err(String::from(
            "Unable to resolve the per-user application settings directory.",
        ));
    };
    let Some(settings_dir) = settings_path.parent() else {
        return Err(format!(
            "Unable to determine the parent directory for {}.",
            settings_path.display()
        ));
    };

    fs::create_dir_all(settings_dir).map_err(|error| {
        format!(
            "Unable to create the application settings directory {}: {error}",
            settings_dir.display()
        )
    })?;

    let settings = AppSettingsFile {
        connection_profiles: connection_profiles.to_vec(),
    };
    let json = serde_json::to_string_pretty(&settings)
        .map_err(|error| format!("Unable to serialize application settings: {error}"))?;
    fs::write(&settings_path, json).map_err(|error| {
        format!(
            "Unable to write application settings to {}: {error}",
            settings_path.display()
        )
    })
}

/// Returns the JSON settings file path used by the application.
fn settings_file_path() -> Option<PathBuf> {
    /*
     * Use the platform-specific config directory so saved connections live in
     * the normal per-user settings area instead of beside the executable.
     */
    let project_dirs = ProjectDirs::from("com", "Akhsia", "Akhsia")?;
    Some(project_dirs.config_dir().join("settings.json"))
}
