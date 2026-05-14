use serde::{Deserialize, Serialize};

/// Identifies which runtime execution path should be used for a saved connection.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ConnectionType {
    /// Uses the application's built-in SQLite support.
    Sqlite,
    /// Uses the ODBC driver manager and a selected external driver.
    #[default]
    Odbc,
}

/// Stores one user-managed connection profile for a supported database connection.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct ConnectionProfile {
    /// Stable in-memory identifier for the connection profile.
    pub(crate) id: u64,
    /// User-facing name shown in connection lists and prompts.
    pub(crate) name: String,
    /// Optional description to help distinguish similar connections.
    pub(crate) description: Option<String>,
    /// Internal connection category used to choose the execution backend.
    #[serde(default)]
    pub(crate) connection_type: ConnectionType,
    /// Selected ODBC driver description.
    pub(crate) driver_name: String,
    /// Provider-specific connection fields collected from the user.
    pub(crate) fields: Vec<ConnectionFieldValue>,
}

impl ConnectionProfile {
    /// Returns the connection type implied by the selected driver name.
    pub(crate) fn inferred_connection_type(driver_name: &str) -> ConnectionType {
        if driver_name.eq_ignore_ascii_case("SQLite") {
            ConnectionType::Sqlite
        } else {
            ConnectionType::Odbc
        }
    }

    /// Recomputes the internal connection type from the current driver selection.
    pub(crate) fn sync_connection_type_from_driver(&mut self) {
        /*
         * The UI exposes drivers rather than a raw connection-type toggle, so
         * the internal execution path should always follow the selected driver.
         */
        self.connection_type = Self::inferred_connection_type(&self.driver_name);
    }
}

/// Stores one editable field in a connection profile.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct ConnectionFieldValue {
    /// Stable key used to interpret the field when building connection strings.
    pub(crate) key: String,
    /// User-facing label shown in forms.
    pub(crate) label: String,
    /// Current string value entered by the user.
    pub(crate) value: String,
    /// Indicates whether the field must be filled before the profile can be used.
    pub(crate) required: bool,
    /// Indicates whether the editor should mask this field while the app is running.
    #[serde(default)]
    pub(crate) mask_in_ui: bool,
    /// Indicates whether this field must be stripped from exported connection definitions.
    #[serde(default)]
    pub(crate) exclude_from_export: bool,
}
