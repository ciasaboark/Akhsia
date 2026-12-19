use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use relm4::gtk::glib;
use serde::{Deserialize, Serialize};

use crate::state::{
    ConnectionFieldValue, ConnectionProfile, ConnectionSchema, ConnectionSchemaSource,
    ConnectionType,
};

const CURRENT_CONNECTION_SCHEMA_VERSION: u32 = 3;

/// Exports one sanitized connection definition to the newest `.akc` file format.
pub(crate) fn export_connection(path: &Path, connection: &ConnectionProfile) -> Result<(), String> {
    let stored_connection = build_export_file(connection)?;

    let json = serde_json::to_string_pretty(&stored_connection)
        .map_err(|error| format!("Unable to serialize connection export: {error}"))?;
    fs::write(path, json).map_err(|error| {
        format!(
            "Unable to write connection export {}: {error}",
            path.display()
        )
    })
}

/// Whether a field of a connection holds something secret or personal: whatever is masked on screen or left out of
/// an exported connection.
pub(crate) fn is_sensitive_field(field: &ConnectionFieldValue) -> bool {
    let key = field.key.to_ascii_lowercase();
    let keyword = crate::odbc_properties::property_keyword(field);
    // The names are checked as well as the flags, for connections saved before there were flags.
    field.mask_in_ui
        || field.exclude_from_export
        || key == "user"
        || key == "private_key_file"
        || ["password", "secret", "token"].iter().any(|part| key.contains(part))
        || keyword.is_some_and(|keyword| crate::odbc_properties::sensitive_keyword(keyword) || keyword.eq_ignore_ascii_case("uid") || keyword.eq_ignore_ascii_case("user"))
}

/// Tells the log of the secrets in `profiles`, so that they are replaced wherever they turn up, and what is sent away of
/// their names. User names are left to the patterns that find them by name, as a short one would replace parts of
/// ordinary words.
pub(crate) fn remember_connections(profiles: &[ConnectionProfile]) {
    for profile in profiles {
        crate::redaction::remember_name(&profile.name);
    }
    for field in profiles.iter().flat_map(|profile| &profile.fields) {
        let key = field.key.to_ascii_lowercase();
        let keyword = crate::odbc_properties::property_keyword(field).map(str::to_ascii_lowercase);
        let names_user = key == "user" || matches!(keyword.as_deref(), Some("uid" | "user"));
        if is_sensitive_field(field) && !names_user && key != "private_key_file" {
            crate::redaction::remember(&field.value);
        }
    }
}

/// Builds the newest export payload for one connection after applying sanitization rules.
fn build_export_file(connection: &ConnectionProfile) -> Result<StoredAkcFileV3, String> {
    Ok(StoredAkcFileV3 {
        schema_version: CURRENT_CONNECTION_SCHEMA_VERSION,
        exported_at: export_timestamp()?,
        created_with: CreatedWith {
            app_name: String::from("Akhsia"),
            app_version: String::from(env!("CARGO_PKG_VERSION")),
        },
        connection: StoredConnectionV3 {
            name: connection.name.clone(),
            description: connection.description.clone(),
            connection_type: connection.connection_type,
            driver_name: connection.driver_name.clone(),
            fields: connection
                .fields
                .iter()
                .filter(|field| !field.exclude_from_export && !(
                    crate::odbc_properties::property_keyword(field).is_some_and(|keyword| {
                        field.mask_in_ui || crate::odbc_properties::sensitive_keyword(keyword)
                    })
                ))
                .map(StoredConnectionFieldV1::from)
                .collect(),
            allow_writes: connection.allow_writes,
            supports_schemas: connection.supports_schemas,
            schemas: connection
                .schemas
                .iter()
                .map(StoredConnectionSchemaV3::from)
                .collect(),
            schemas_fetched: connection.schemas_fetched,
        },
    })
}

/// Imports a `.akc` file and upgrades it to the current in-memory connection model.
pub(crate) fn import_connection(path: &Path) -> Result<ConnectionProfile, String> {
    let json = fs::read_to_string(path)
        .map_err(|error| format!("Unable to read connection file {}: {error}", path.display()))?;
    let raw_value: serde_json::Value = serde_json::from_str(&json).map_err(|error| {
        format!(
            "Unable to parse connection file {}: {error}",
            path.display()
        )
    })?;
    let schema_version = raw_value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| String::from("Connection file is missing an integer schema_version."))?;

    match schema_version {
        1 => import_akc_v1(raw_value),
        2 => import_akc_v2(raw_value),
        3 => import_akc_v3(raw_value),
        _ => Err(format!(
            "Connection schema version {schema_version} is not supported by this build."
        )),
    }
}

/// Imports schema version 1 and returns the current in-memory connection model.
fn import_akc_v1(raw_value: serde_json::Value) -> Result<ConnectionProfile, String> {
    let stored_connection: StoredAkcFileV1 = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v1 connection file: {error}"))?;
    validate_imported_connection(&stored_connection.connection)?;

    Ok(ConnectionProfile {
        id: 0,
        name: stored_connection.connection.name,
        description: stored_connection.connection.description,
        connection_type: ConnectionType::Odbc,
        driver_name: stored_connection.connection.driver_name,
        fields: stored_connection
            .connection
            .fields
            .into_iter()
            .map(ConnectionFieldValue::from)
            .collect(),
        allow_writes: false,
        supports_schemas: false,
        schemas: Vec::new(),
        schemas_fetched: false,
    })
}

/// Imports schema version 2 and returns the current in-memory connection model.
fn import_akc_v2(raw_value: serde_json::Value) -> Result<ConnectionProfile, String> {
    let stored_connection: StoredAkcFileV2 = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v2 connection file: {error}"))?;
    validate_imported_connection(&stored_connection.connection)?;

    Ok(ConnectionProfile {
        id: 0,
        name: stored_connection.connection.name,
        description: stored_connection.connection.description,
        connection_type: stored_connection.connection.connection_type,
        driver_name: stored_connection.connection.driver_name,
        fields: stored_connection
            .connection
            .fields
            .into_iter()
            .map(ConnectionFieldValue::from)
            .collect(),
        allow_writes: false,
        supports_schemas: false,
        schemas: Vec::new(),
        schemas_fetched: false,
    })
}

/// Imports schema version 3 and returns the current in-memory connection model.
fn import_akc_v3(raw_value: serde_json::Value) -> Result<ConnectionProfile, String> {
    let stored_connection: StoredAkcFileV3 = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v3 connection file: {error}"))?;
    validate_imported_connection(&stored_connection.connection)?;

    Ok(ConnectionProfile {
        id: 0,
        name: stored_connection.connection.name,
        description: stored_connection.connection.description,
        connection_type: stored_connection.connection.connection_type,
        driver_name: stored_connection.connection.driver_name,
        fields: stored_connection
            .connection
            .fields
            .into_iter()
            .map(ConnectionFieldValue::from)
            .collect(),
        allow_writes: stored_connection.connection.allow_writes,
        supports_schemas: stored_connection.connection.supports_schemas,
        schemas: stored_connection
            .connection
            .schemas
            .into_iter()
            .map(ConnectionSchema::from)
            .collect(),
        schemas_fetched: stored_connection.connection.schemas_fetched,
    })
}

/// Returns a normalized `.akc` export path for the requested connection name.
pub(crate) fn normalize_connection_export_path(path: &Path, connection_name: &str) -> PathBuf {
    let base_path = if path.file_name().is_none() {
        path.join(default_connection_export_filename(connection_name))
    } else {
        path.to_path_buf()
    };

    if base_path
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case("akc"))
    {
        base_path
    } else {
        base_path.with_extension("akc")
    }
}

/// Returns the default export filename for a connection.
pub(crate) fn default_connection_export_filename(connection_name: &str) -> String {
    let sanitized = sanitize_connection_filename_stem(connection_name);
    if sanitized.is_empty() {
        String::from("connection.akc")
    } else {
        format!("{sanitized}.akc")
    }
}

/// Sanitizes a connection name into a safe filename stem.
fn sanitize_connection_filename_stem(connection_name: &str) -> String {
    connection_name
        .chars()
        .filter(|character| {
            !matches!(
                character,
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
            )
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Validates that an imported connection contains the minimum required structure.
fn validate_imported_connection(connection: &impl ImportedConnectionView) -> Result<(), String> {
    if connection.name().trim().is_empty() {
        return Err(String::from("Imported connection is missing a name."));
    }
    if connection.driver_name().trim().is_empty() {
        return Err(String::from(
            "Imported connection is missing a driver name.",
        ));
    }

    let mut seen_keys = HashSet::new();
    for field in connection.fields() {
        if field.key.trim().is_empty() {
            return Err(String::from(
                "Imported connection contains a field with an empty key.",
            ));
        }
        if !seen_keys.insert(field.key.clone()) {
            return Err(format!(
                "Imported connection contains a duplicate field key: {}",
                field.key
            ));
        }
        if field.label.trim().is_empty() {
            return Err(format!(
                "Imported connection field {} is missing a display label.",
                field.key
            ));
        }
    }

    Ok(())
}

/// Returns the export timestamp in ISO-8601 form.
fn export_timestamp() -> Result<String, String> {
    let datetime = glib::DateTime::now_local()
        .or_else(|_| glib::DateTime::now_utc())
        .map_err(|error| format!("Unable to determine the current export timestamp: {error}"))?;
    datetime
        .format_iso8601()
        .map(|value| value.to_string())
        .map_err(|error| format!("Unable to format the current export timestamp: {error}"))
}

/// Stores the newest `.akc` file payload.
#[derive(Debug, Deserialize, Serialize)]
struct StoredAkcFileV1 {
    /// Declares which connection schema this file follows.
    schema_version: u32,
    /// Records when the connection was exported.
    exported_at: String,
    /// Identifies the application build that created the export.
    created_with: CreatedWith,
    /// Stores the portable connection definition.
    connection: StoredConnectionV1,
}

/// Stores the newest `.akc` file payload.
#[derive(Debug, Deserialize, Serialize)]
struct StoredAkcFileV2 {
    /// Declares which connection schema this file follows.
    schema_version: u32,
    /// Records when the connection was exported.
    exported_at: String,
    /// Identifies the application build that created the export.
    created_with: CreatedWith,
    /// Stores the portable connection definition.
    connection: StoredConnectionV2,
}

/// Stores the newest `.akc` file payload.
#[derive(Debug, Deserialize, Serialize)]
struct StoredAkcFileV3 {
    /// Declares which connection schema this file follows.
    schema_version: u32,
    /// Records when the connection was exported.
    exported_at: String,
    /// Identifies the application build that created the export.
    created_with: CreatedWith,
    /// Stores the portable connection definition.
    connection: StoredConnectionV3,
}

/// Stores metadata about which application build wrote the export file.
#[derive(Debug, Deserialize, Serialize)]
struct CreatedWith {
    /// User-facing application name.
    app_name: String,
    /// Semantic version for migration debugging.
    app_version: String,
}

/// Stores the portable connection definition for schema version 1.
#[derive(Debug, Deserialize, Serialize)]
struct StoredConnectionV1 {
    /// User-facing connection name.
    name: String,
    /// Optional connection description.
    #[serde(default)]
    description: Option<String>,
    /// Selected ODBC driver description.
    driver_name: String,
    /// Portable connection fields retained after export sanitization.
    #[serde(default)]
    fields: Vec<StoredConnectionFieldV1>,
}

/// Stores the portable connection definition for schema version 2.
#[derive(Debug, Deserialize, Serialize)]
struct StoredConnectionV2 {
    /// User-facing connection name.
    name: String,
    /// Optional connection description.
    #[serde(default)]
    description: Option<String>,
    /// Internal execution backend used by the current build.
    connection_type: ConnectionType,
    /// Selected driver description shown in the UI.
    driver_name: String,
    /// Portable connection fields retained after export sanitization.
    #[serde(default)]
    fields: Vec<StoredConnectionFieldV1>,
}

/// Stores the portable connection definition for schema version 3.
#[derive(Debug, Deserialize, Serialize)]
struct StoredConnectionV3 {
    /// User-facing connection name.
    name: String,
    /// Optional connection description.
    #[serde(default)]
    description: Option<String>,
    /// Internal execution backend used by the current build.
    connection_type: ConnectionType,
    /// Selected driver description shown in the UI.
    driver_name: String,
    /// Portable connection fields retained after export sanitization.
    #[serde(default)]
    fields: Vec<StoredConnectionFieldV1>,
    /// Whether sessions opened from the imported definition may write; absent means read-only.
    #[serde(default)]
    allow_writes: bool,
    /// Whether this connection should expose schema selection features.
    #[serde(default)]
    supports_schemas: bool,
    /// User-added and database-discovered schema entries.
    #[serde(default)]
    schemas: Vec<StoredConnectionSchemaV3>,
    /// Indicates whether schema discovery had already been attempted.
    #[serde(default)]
    schemas_fetched: bool,
}

/// Exposes the common fields shared by importable connection schema versions.
trait ImportedConnectionView {
    fn name(&self) -> &str;
    fn driver_name(&self) -> &str;
    fn fields(&self) -> &[StoredConnectionFieldV1];
}

impl ImportedConnectionView for StoredConnectionV1 {
    fn name(&self) -> &str {
        &self.name
    }

    fn driver_name(&self) -> &str {
        &self.driver_name
    }

    fn fields(&self) -> &[StoredConnectionFieldV1] {
        &self.fields
    }
}

impl ImportedConnectionView for StoredConnectionV2 {
    fn name(&self) -> &str {
        &self.name
    }

    fn driver_name(&self) -> &str {
        &self.driver_name
    }

    fn fields(&self) -> &[StoredConnectionFieldV1] {
        &self.fields
    }
}

impl ImportedConnectionView for StoredConnectionV3 {
    fn name(&self) -> &str {
        &self.name
    }

    fn driver_name(&self) -> &str {
        &self.driver_name
    }

    fn fields(&self) -> &[StoredConnectionFieldV1] {
        &self.fields
    }
}

/// Stores one portable connection field entry for schema version 1.
#[derive(Debug, Deserialize, Serialize)]
struct StoredConnectionFieldV1 {
    /// Stable field key.
    key: String,
    /// User-facing field label.
    label: String,
    /// Stored field value.
    value: String,
    /// Indicates whether the field is required in the current model.
    required: bool,
    /// Indicates whether the UI should mask the field when editing locally.
    #[serde(default)]
    mask_in_ui: bool,
    /// Indicates whether the field should be omitted when exporting again.
    #[serde(default)]
    exclude_from_export: bool,
}

impl From<&ConnectionFieldValue> for StoredConnectionFieldV1 {
    /// Converts one in-memory field into the portable export representation.
    fn from(field: &ConnectionFieldValue) -> Self {
        Self {
            key: field.key.clone(),
            label: field.label.clone(),
            value: field.value.clone(),
            required: field.required,
            mask_in_ui: field.mask_in_ui,
            exclude_from_export: field.exclude_from_export,
        }
    }
}

impl From<StoredConnectionFieldV1> for ConnectionFieldValue {
    /// Converts one imported field into the current in-memory model.
    fn from(field: StoredConnectionFieldV1) -> Self {
        Self {
            key: field.key,
            label: field.label,
            value: field.value,
            required: field.required,
            mask_in_ui: field.mask_in_ui,
            exclude_from_export: field.exclude_from_export,
        }
    }
}

/// Stores one schema entry for schema version 3 connection exports.
#[derive(Debug, Deserialize, Serialize)]
struct StoredConnectionSchemaV3 {
    /// Database-specific schema name.
    name: String,
    /// Whether this schema is enabled for report schema pickers.
    #[serde(default)]
    enabled: bool,
    /// Whether the schema was user-added or database-discovered.
    #[serde(default)]
    source: ConnectionSchemaSource,
    /// Optional name shown in the UI in place of the real name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    alias: Option<String>,
}

impl From<&ConnectionSchema> for StoredConnectionSchemaV3 {
    /// Converts one in-memory schema entry into the portable export representation.
    fn from(schema: &ConnectionSchema) -> Self {
        Self {
            name: schema.name.clone(),
            enabled: schema.enabled,
            source: schema.source,
            alias: schema.alias.clone(),
        }
    }
}

impl From<StoredConnectionSchemaV3> for ConnectionSchema {
    /// Converts one imported schema entry into the current in-memory model.
    fn from(schema: StoredConnectionSchemaV3) -> Self {
        Self {
            name: schema.name,
            enabled: schema.enabled,
            source: schema.source,
            alias: schema.alias,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Additional properties retain their literal identity and privacy rules through export/import.
    #[test]
    fn custom_properties_round_trip_and_secrets_never_export() {
        let mut profile = sample_connection();
        for (key, value, masked, excluded) in [
            ("Vendor.MixedCase", " space;value} ", false, false),
            ("CustomCredential", "credential-value", false, false),
            ("UnusualPrivateValue", "marked-secret", true, false),
            ("LocalOnly", "local-value", false, true),
        ] {
            profile.fields.push(ConnectionFieldValue {
                key: format!("odbc_property:{key}"), label: key.to_string(), value: value.to_string(),
                required: false, mask_in_ui: masked, exclude_from_export: excluded,
            });
        }
        // Even imported metadata that forgot exclude_from_export must not leak
        // a masked custom field or a recognizable credential into portable files.
        let exported = serde_json::to_value(build_export_file(&profile).unwrap()).unwrap();
        let text = exported.to_string();
        for secret in ["credential-value", "marked-secret", "local-value"] { assert!(!text.contains(secret)); }
        let restored = import_akc_v3(exported).unwrap();
        let custom = restored.fields.iter().find(|field| field.key == "odbc_property:Vendor.MixedCase").unwrap();
        assert_eq!(custom.value, " space;value} ");
        // Local settings use ordinary field serialization, so secrets remain
        // available locally and keep their privacy flags after restarting.
        let local: ConnectionProfile = serde_json::from_value(serde_json::to_value(&profile).unwrap()).unwrap();
        assert_eq!(local.fields.len(), profile.fields.len());
    }

    /// Portable definitions must preserve an explicit write choice. Legacy v3 files without
    /// the added field must still import read-only, without requiring a schema-version bump.
    #[test]
    fn access_mode_survives_connection_export_and_legacy_import_defaults_read_only() {
        let mut profile = sample_connection();
        profile.allow_writes = true;
        let mut value = serde_json::to_value(build_export_file(&profile).unwrap()).unwrap();
        assert!(import_akc_v3(value.clone()).unwrap().allow_writes);
        value["connection"].as_object_mut().unwrap().remove("allow_writes");
        assert!(!import_akc_v3(value).unwrap().allow_writes);
    }

    /// Builds a representative connection profile with both safe and sensitive fields.
    fn sample_connection() -> ConnectionProfile {
        ConnectionProfile {
            id: 42,
            name: String::from("Production Reporting"),
            description: Some(String::from("Primary reporting database")),
            connection_type: ConnectionType::Odbc,
            driver_name: String::from("SnowflakeDSIIDriver"),
            fields: vec![
                ConnectionFieldValue {
                    key: String::from("server"),
                    label: String::from("Server"),
                    value: String::from("xy12345.snowflakecomputing.com"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: false,
                },
                ConnectionFieldValue {
                    key: String::from("database"),
                    label: String::from("Database"),
                    value: String::from("ANALYTICS"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: false,
                },
                ConnectionFieldValue {
                    key: String::from("user"),
                    label: String::from("User Name"),
                    value: String::from("report_user"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: true,
                },
                ConnectionFieldValue {
                    key: String::from("password"),
                    label: String::from("Password"),
                    value: String::from("super-secret-password"),
                    required: true,
                    mask_in_ui: true,
                    exclude_from_export: true,
                },
                ConnectionFieldValue {
                    key: String::from("token"),
                    label: String::from("OAuth Token"),
                    value: String::from("secret-token"),
                    required: true,
                    mask_in_ui: true,
                    exclude_from_export: true,
                },
                ConnectionFieldValue {
                    key: String::from("private_key_file"),
                    label: String::from("Private Key File"),
                    value: String::from("/home/user/.keys/reporting-key.p8"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: true,
                },
            ],
            allow_writes: false,
            supports_schemas: true,
            schemas: vec![ConnectionSchema {
                name: String::from("PUBLIC"),
                enabled: true,
                source: ConnectionSchemaSource::User,
                alias: None,
            }],
            schemas_fetched: true,
        }
    }

    #[test]
    fn schema_aliases_are_exported_and_a_file_without_them_still_loads() {
        let mut connection = sample_connection();
        connection.schemas[0].alias = Some("Sales".to_string());
        let exported = serde_json::to_value(build_export_file(&connection).unwrap()).unwrap();
        assert_eq!(exported["connection"]["schemas"][0]["alias"], "Sales");

        // A schema with no alias writes nothing, and an older file without the field reads as none.
        connection.schemas[0].alias = None;
        let exported = serde_json::to_value(build_export_file(&connection).unwrap()).unwrap();
        assert!(exported["connection"]["schemas"][0].get("alias").is_none());
        let old: StoredConnectionSchemaV3 = serde_json::from_str(r#"{"name":"PUBLIC","enabled":true}"#).unwrap();
        assert_eq!(ConnectionSchema::from(old).alias, None);
    }

    #[test]
    fn export_payload_excludes_sensitive_fields() {
        /*
         * The export file is the shareable form of a connection. It must never
         * leak passwords, tokens, usernames, or machine-specific key paths
         * even if those values are present in the local settings model.
         */
        let connection = sample_connection();
        let export_file = build_export_file(&connection)
            .expect("Connection export payload should build cleanly for the sample test fixture.");

        let exported_keys: Vec<&str> = export_file
            .connection
            .fields
            .iter()
            .map(|field| field.key.as_str())
            .collect();

        assert!(
            exported_keys.contains(&"server"),
            "Expected the export payload to retain non-sensitive server information."
        );
        assert!(
            exported_keys.contains(&"database"),
            "Expected the export payload to retain non-sensitive database information."
        );
        assert!(
            !exported_keys.contains(&"user"),
            "Export payload leaked the username field. Exported connections must not include usernames."
        );
        assert!(
            !exported_keys.contains(&"password"),
            "Export payload leaked the password field. Exported connections must not include passwords."
        );
        assert!(
            !exported_keys.contains(&"token"),
            "Export payload leaked the token field. Exported connections must not include tokens."
        );
        assert!(
            !exported_keys.contains(&"private_key_file"),
            "Export payload leaked the private key file path. Exported connections must not include machine-specific key paths."
        );
    }

    #[test]
    fn export_json_does_not_contain_sensitive_values() {
        /*
         * Filtering the field list is necessary but not sufficient. This test
         * double-checks the final serialized JSON so a future refactor cannot
         * accidentally reintroduce a secret somewhere else in the export blob.
         */
        let connection = sample_connection();
        let export_file = build_export_file(&connection)
            .expect("Connection export payload should build cleanly for JSON verification.");
        let json = serde_json::to_string(&export_file)
            .expect("Connection export payload should serialize to JSON for verification.");

        assert!(
            !json.contains("report_user"),
            "Serialized export JSON leaked the username. Exported connections must strip usernames."
        );
        assert!(
            !json.contains("super-secret-password"),
            "Serialized export JSON leaked the password value. Exported connections must strip secret values."
        );
        assert!(
            !json.contains("secret-token"),
            "Serialized export JSON leaked the token value. Exported connections must strip tokens."
        );
        assert!(
            !json.contains("/home/user/.keys/reporting-key.p8"),
            "Serialized export JSON leaked the private key file path. Exported connections must strip machine-specific secret paths."
        );
        assert!(
            json.contains("xy12345.snowflakecomputing.com"),
            "Serialized export JSON lost the expected non-sensitive server information."
        );
    }

    #[test]
    fn export_payload_uses_v3_and_includes_schemas() {
        /*
         * Schema selection is part of the portable connection definition in v3.
         * This test keeps the export schema version and the serialized schema
         * list tied together so future changes do not silently drop that data.
         */
        let connection = sample_connection();
        let export_file = build_export_file(&connection)
            .expect("Connection export payload should build cleanly with schemas.");

        assert_eq!(
            export_file.schema_version, 3,
            "Connection exports should use schema version 3 after schema metadata was added."
        );
        assert_eq!(
            export_file.connection.schemas.len(),
            1,
            "The sample connection's enabled schema should be included in v3 exports."
        );
        assert_eq!(
            export_file.connection.schemas[0].name, "PUBLIC",
            "The exported schema entry should retain the schema name."
        );
    }

    #[test]
    fn v1_import_defaults_missing_connection_type_to_odbc() {
        /*
         * Version 1 exports predate the connection_type field entirely, so the
         * importer must explicitly backfill ODBC instead of failing or leaving
         * the profile in an unusable partially-upgraded state.
         */
        let raw_value = serde_json::json!({
            "schema_version": 1,
            "exported_at": "2026-05-13T12:00:00Z",
            "created_with": {
                "app_name": "Akhsia",
                "app_version": "0.1.0"
            },
            "connection": {
                "name": "Legacy Connection",
                "description": "Imported from v1",
                "driver_name": "SnowflakeDSIIDriver",
                "fields": []
            }
        });

        let imported_connection = import_akc_v1(raw_value)
            .expect("Version 1 connection imports should still upgrade into the current model.");

        assert_eq!(
            imported_connection.connection_type,
            ConnectionType::Odbc,
            "Version 1 connection imports should default their missing connection_type to odbc."
        );
        assert!(
            imported_connection.schemas.is_empty(),
            "Version 1 connection imports should upgrade with an empty schema list."
        );
    }

    #[test]
    fn v2_import_requires_connection_type_field() {
        /*
         * Version 2 is the first schema where connection_type is part of the
         * contract, so omitting it should fail loudly rather than guessing and
         * potentially running the wrong execution backend.
         */
        let raw_value = serde_json::json!({
            "schema_version": 2,
            "exported_at": "2026-05-13T12:00:00Z",
            "created_with": {
                "app_name": "Akhsia",
                "app_version": "0.1.0"
            },
            "connection": {
                "name": "Broken Connection",
                "description": null,
                "driver_name": "SQLite",
                "fields": []
            }
        });

        let import_error = import_akc_v2(raw_value)
            .expect_err("Version 2 imports without connection_type should be rejected.");

        assert!(
            import_error.contains("v2 connection file"),
            "The v2 import failure should come from decoding the missing connection_type field."
        );
    }

    #[test]
    fn v2_import_defaults_schema_fields_to_empty() {
        /*
         * Version 2 exports predate schema selection. The v2 importer should
         * remain strict about connection_type while still upgrading into the
         * v3 in-memory model with no schema entries.
         */
        let raw_value = serde_json::json!({
            "schema_version": 2,
            "exported_at": "2026-05-13T12:00:00Z",
            "created_with": {
                "app_name": "Akhsia",
                "app_version": "0.1.0"
            },
            "connection": {
                "name": "SQLite Legacy",
                "description": null,
                "connection_type": "sqlite",
                "driver_name": "SQLite",
                "fields": []
            }
        });

        let imported_connection = import_akc_v2(raw_value)
            .expect("Version 2 imports with connection_type should still be supported.");

        assert!(
            imported_connection.schemas.is_empty(),
            "Version 2 connection imports should upgrade with an empty schema list."
        );
        assert!(
            !imported_connection.schemas_fetched,
            "Version 2 connection imports should not claim schemas were discovered."
        );
    }

    #[test]
    fn v3_import_restores_schema_metadata() {
        /*
         * Version 3 files can carry both manually-added and database-discovered
         * schema entries. Import should preserve the enabled state and source
         * so the manage-schemas UI can continue from the exported settings.
         */
        let raw_value = serde_json::json!({
            "schema_version": 3,
            "exported_at": "2026-05-13T12:00:00Z",
            "created_with": {
                "app_name": "Akhsia",
                "app_version": "0.1.0"
            },
            "connection": {
                "name": "Snowflake",
                "description": null,
                "connection_type": "odbc",
                "driver_name": "SnowflakeDSIIDriver",
                "fields": [],
                "schemas": [
                    {
                        "name": "PUBLIC",
                        "enabled": true,
                        "source": "user"
                    },
                    {
                        "name": "INFORMATION_SCHEMA",
                        "enabled": false,
                        "source": "found"
                    }
                ],
                "schemas_fetched": true
            }
        });

        let imported_connection =
            import_akc_v3(raw_value).expect("Version 3 imports should restore schema metadata.");

        assert_eq!(
            imported_connection.schemas.len(),
            2,
            "Version 3 imports should retain all exported schema entries."
        );
        assert!(
            imported_connection.schemas_fetched,
            "Version 3 imports should retain whether discovery had already been attempted."
        );
        assert_eq!(
            imported_connection.schemas[1].source,
            ConnectionSchemaSource::Found,
            "Version 3 imports should retain the source of discovered schemas."
        );
    }
}
