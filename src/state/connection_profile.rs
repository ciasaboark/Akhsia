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
    /// Whether database sessions may write. Legacy profiles without this flag remain read-only.
    #[serde(default)]
    pub(crate) allow_writes: bool,
    /// Whether this connection should expose schema selection features.
    #[serde(default)]
    pub(crate) supports_schemas: bool,
    /// Schema entries the user can enable for reports using this connection.
    #[serde(default)]
    pub(crate) schemas: Vec<ConnectionSchema>,
    /// Indicates whether schema discovery has already been attempted for this connection.
    #[serde(default)]
    pub(crate) schemas_fetched: bool,
}

impl ConnectionProfile {
    /// Returns the access mode requested for sessions opened from this profile.
    pub(crate) fn access_mode_label(&self) -> &'static str {
        if self.allow_writes { "Allow writes" } else { "Read Only" }
    }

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

/// Identifies where one schema entry came from.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ConnectionSchemaSource {
    /// Schema name was added manually by the user.
    #[default]
    User,
    /// Schema name was discovered from the database connection.
    Found,
}

/// Stores one selectable schema name for a connection profile.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) struct ConnectionSchema {
    /// Database-specific schema name shown to the user.
    pub(crate) name: String,
    /// Whether this schema should be available in report-level schema pickers.
    #[serde(default)]
    pub(crate) enabled: bool,
    /// Records whether the entry was manually added or discovered.
    #[serde(default)]
    pub(crate) source: ConnectionSchemaSource,
    /// Optional friendlier name shown in place of `name` in the UI. The real name is still what
    /// goes into queries and reports; a blank alias is ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) alias: Option<String>,
}

impl ConnectionSchema {
    /// Returns the alias when it has any text once trimmed, otherwise the real name.
    pub(crate) fn display_name(&self) -> &str {
        self.alias
            .as_deref()
            .map(str::trim)
            .filter(|alias| !alias.is_empty())
            .unwrap_or(&self.name)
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

#[cfg(test)]
mod schema_alias_tests {
    /// Older saved profiles must never gain write permission simply because the application
    /// learned about a new flag. Explicit permission must survive serialization unchanged.
    #[test]
    fn access_mode_defaults_to_read_only_and_round_trips_explicit_permission() {
        let legacy = serde_json::json!({"id": 1, "name": "Legacy", "description": null,
            "driver_name": "SQLite", "fields": []});
        let mut profile: super::ConnectionProfile = serde_json::from_value(legacy).unwrap();
        assert!(!profile.allow_writes, "Missing access mode must remain read-only.");
        assert_eq!(profile.access_mode_label(), "Read Only");
        profile.allow_writes = true;
        let stored = serde_json::to_value(&profile).unwrap();
        let restored: super::ConnectionProfile = serde_json::from_value(stored).unwrap();
        assert!(restored.allow_writes);
        assert_eq!(restored.access_mode_label(), "Allow writes");
    }

    use super::{ConnectionSchema, ConnectionSchemaSource};

    fn schema(alias: Option<&str>) -> ConnectionSchema {
        ConnectionSchema {
            name: "SALES_2024".to_string(),
            enabled: true,
            source: ConnectionSchemaSource::User,
            alias: alias.map(str::to_string),
        }
    }

    #[test]
    fn an_alias_is_shown_in_place_of_the_schema_name_unless_it_is_blank() {
        assert_eq!(schema(Some("Sales")).display_name(), "Sales");
        assert_eq!(schema(Some("  Sales  ")).display_name(), "Sales");
        assert_eq!(schema(None).display_name(), "SALES_2024");
        assert_eq!(schema(Some("")).display_name(), "SALES_2024");
        assert_eq!(schema(Some("   ")).display_name(), "SALES_2024");
        // The real name is never replaced; only what is shown changes.
        assert_eq!(schema(Some("Sales")).name, "SALES_2024");
    }
}
