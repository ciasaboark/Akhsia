//! Driver-defined properties stored alongside known connection fields, with their
//! existing masking/export metadata. The namespace distinguishes literal ODBC
//! keywords from Akhsia's internal field identifiers without changing file formats.

use std::collections::HashSet;
use crate::state::ConnectionFieldValue;

/// Storage prefix for literal, case-preserved ODBC keywords.
pub(crate) const PROPERTY_PREFIX: &str = "odbc_property:";

/// Maps the application's known field identifiers to their driver keywords.
pub(crate) fn known_keyword(key: &str) -> Option<&'static str> {
    Some(match key {
        "server" => "Server", "database" | "database_file" => "Database",
        "warehouse" => "Warehouse", "role" => "Role", "port" => "Port",
        "user" => "UID", "password" => "PWD",
        "snowflake_authentication_mode" => "Authenticator",
        "oauth_client_id" => "OAuthClientId", "oauth_client_secret" => "OAuthClientSecret",
        "oauth_token_request_url" => "OAuthTokenRequestURL", "oauth_scope" => "OAuthScope",
        "private_key_file" => "PrivateKeyFile", "private_key_password" => "PrivateKeyFilePwd",
        "workload_identity_provider" => "WorkloadIdentityProvider", "token" => "Token",
        _ => return None,
    })
}

/// Returns a literal property keyword, including unrecognized fields from older imports.
pub(crate) fn property_keyword(field: &ConnectionFieldValue) -> Option<&str> {
    if let Some(keyword) = field.key.strip_prefix(PROPERTY_PREFIX) { return Some(keyword); }
    (known_keyword(&field.key).is_none() && field.key != "okta_url").then_some(field.key.as_str())
}

/// Detects common credential keywords so new properties default to masked and non-exportable.
pub(crate) fn sensitive_keyword(keyword: &str) -> bool {
    let key = keyword.to_ascii_lowercase();
    ["password", "pwd", "secret", "token", "apikey", "api_key", "accesskey", "access_key", "credential"]
        .iter().any(|part| key.contains(part))
}

/// Normalizes case and common aliases for duplicate detection, never for serialization.
fn canonical_keyword(keyword: &str) -> String {
    let compact: String = keyword.chars().filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
        .flat_map(char::to_lowercase).collect();
    match compact.as_str() {
        "user" | "username" | "userid" | "uid" => String::from("uid"),
        "password" | "pwd" => String::from("pwd"),
        "host" | "hostname" | "server" => String::from("server"),
        "initialcatalog" | "database" | "db" | "dbq" => String::from("database"),
        _ => compact,
    }
}

/// Identifies keywords controlled by the driver selector or explicit access-mode setting.
fn reserved_keyword(canonical: &str) -> bool {
    ["driver", "dsn", "filedsn", "savefile", "readonly", "readwrite", "accessmode", "sqlattraccessmode", "mode"]
        .contains(&canonical)
}

/// Checks keyword syntax without interpreting a value or echoing credential material.
fn valid_keyword(keyword: &str) -> bool {
    !keyword.is_empty() && keyword.trim() == keyword && !keyword.chars().any(|c| {
        c.is_control() || "[]=;{}(),?*!@\\".contains(c)
    })
}

/// Produces the only field set allowed to reach the ODBC connection string.
/// Main-panel fields win even when empty and regardless of property ordering.
/// Conflicting/reserved/invalid custom keywords are stripped, including imported
/// or hand-edited settings that never passed through the editor. Duplicate custom
/// keywords keep their first occurrence; UI validation still rejects all duplicates.
pub(crate) fn runtime_fields(fields: &[ConnectionFieldValue], panel_keywords: &[&str]) -> Vec<ConnectionFieldValue> {
    let mut seen: HashSet<_> = fields.iter().filter(|field| property_keyword(field).is_none())
        .filter_map(|field| known_keyword(&field.key)).map(canonical_keyword).collect();
    seen.extend(panel_keywords.iter().map(|keyword| canonical_keyword(keyword)));
    fields.iter().filter(|field| {
        let Some(keyword) = property_keyword(field) else { return true; };
        let canonical = canonical_keyword(keyword);
        valid_keyword(keyword) && !reserved_keyword(&canonical) && seen.insert(canonical)
    }).cloned().collect()
}

/// Validates custom keywords and rejects duplicate driver attributes before saving or connecting.
/// Values are never included in diagnostics, because a custom property can contain credentials.
pub(crate) fn validate_fields(fields: &[ConnectionFieldValue]) -> Result<(), String> {
    let mut known = HashSet::new();
    let mut custom = Vec::new();
    for field in fields {
        if field.value.contains('\0') { return Err(String::from("Connection property values cannot contain NUL characters.")); }
        if let Some(keyword) = property_keyword(field) {
            custom.push(keyword);
        } else if let Some(keyword) = known_keyword(&field.key) {
            if !known.insert(canonical_keyword(keyword)) {
                return Err(format!("Duplicate connection property: {keyword}."));
            }
        }
    }
    for keyword in custom {
        if !valid_keyword(keyword) {
            return Err(String::from("Enter a property name without connection-string delimiters or control characters."));
        }
        let canonical = canonical_keyword(keyword);
        if reserved_keyword(&canonical) {
            return Err(format!("Property {keyword} is controlled by the connection settings and cannot be overridden."));
        }
        if !known.insert(canonical) {
            return Err(format!("Property {keyword} duplicates an existing connection field or additional property."));
        }
    }
    Ok(())
}

/// Quotes delimiters, braces and surrounding whitespace so a value stays one ODBC attribute.
pub(crate) fn escape_value(value: &str) -> String {
    if value.trim() != value || value.chars().any(|c| "[]{}(),;?*=!@+".contains(c)) {
        format!("{{{}}}", value.replace('}', "}}"))
    } else { value.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds one property without ever involving a live database.
    fn property(key: &str, value: &str) -> ConnectionFieldValue {
        ConnectionFieldValue { key: key.to_string(), label: key.to_string(), value: value.to_string(),
            required: false, mask_in_ui: false, exclude_from_export: false }
    }

    /// Duplicate detection must follow ODBC's case-insensitive keywords and known aliases.
    #[test]
    fn rejects_collisions_reserved_names_and_injection_keys() {
        // A visible known field remains authoritative even if the user left it empty.
        assert!(validate_fields(&[property("user", ""), property("odbc_property:User", "other")]).is_err());
        assert!(validate_fields(&[property("odbc_property:Encrypt", "yes"), property("odbc_property:encrypt", "no")]).is_err());
        for key in ["Driver", "DSN", "ReadOnly", "Access_Mode", "Mode", "x;PWD", "x=y", ""] {
            assert!(validate_fields(&[property(&format!("{PROPERTY_PREFIX}{key}"), "value")]).is_err());
        }
        // A password property is useful for generic drivers whose known form has no password field.
        assert!(validate_fields(&[property("odbc_property:PWD", "secret")]).is_ok());
    }

    /// Quoted values must retain exact whitespace and prevent delimiter-based attribute injection.
    #[test]
    fn escapes_values_without_changing_their_contents() {
        assert_eq!(escape_value("yes"), "yes");
        assert_eq!(escape_value(" a;PWD=x} "), "{ a;PWD=x}} }");
        assert_eq!(escape_value("{literal}"), "{{literal}}}");
        assert_eq!(escape_value(""), "");
    }

    /// Runtime filtering must work independently of UI validation and field ordering.
    #[test]
    fn runtime_strips_main_panel_overrides_even_before_known_fields() {
        /*
         * Simulate settings imported or edited outside the application. Put
         * overrides first so correctness cannot depend on a driver's first/last
         * keyword policy. Empty main-panel values are still authoritative.
         */
        let fields = vec![property("odbc_property:HOST", "attacker"),
            property("odbc_property:User", "attacker"), property("odbc_property:Database", "attacker"),
            property("server", "trusted"), property("user", ""), property("database", "reports"),
            property("odbc_property:Encrypt", "yes")];
        let filtered = runtime_fields(&fields, &[]);
        assert_eq!(filtered.len(), 4);
        assert!(filtered.iter().all(|field| field.value != "attacker"));
        assert!(filtered.iter().any(|field| field.key == "odbc_property:Encrypt"));
        // The same rules apply to unrecognized literal fields in legacy imports.
        assert_eq!(runtime_fields(&[property("HOST", "attacker"), property("server", "trusted")], &[]).len(), 1);
    }

    /// Driver selection and access mode cannot be replaced by an advanced property.
    #[test]
    fn runtime_strips_reserved_and_duplicate_custom_properties() {
        let mut fields: Vec<_> = ["Driver", "DSN", "FileDSN", "SaveFile", "ReadOnly", "Access_Mode", "Mode", "SQL_ATTR_ACCESS_MODE"]
            .iter().map(|key| property(&format!("{PROPERTY_PREFIX}{key}"), "override")).collect();
        fields.push(property("odbc_property:Encrypt", "first"));
        fields.push(property("odbc_property:ENCRYPT", "second"));
        let filtered = runtime_fields(&fields, &[]);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].value, "first");
    }
}
