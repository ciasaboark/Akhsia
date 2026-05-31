use std::fs;
use std::path::{Path, PathBuf};

use relm4::gtk::glib;
use serde::{Deserialize, Serialize};

use crate::state::{
    QueryPart, ReportAssetsV1, ReportDefinition, ReportLayout, ReportLayoutV5, ReportPreview,
    ReportPrompt, ReportQuery,
};

const CURRENT_REPORT_FORMAT_VERSION: u32 = 5;

/// Writes the newest `.akh` file format to disk for the supplied report.
pub(crate) fn save_report(
    path: &Path,
    report: &ReportDefinition,
    preview: Option<PersistedReportPreview<'_>>,
) -> Result<(), String> {
    let stored_report = AkhFileV5 {
        format_version: CURRENT_REPORT_FORMAT_VERSION,
        created_with: CreatedWith {
            app_name: String::from("Akhsia"),
            app_version: String::from(env!("CARGO_PKG_VERSION")),
        },
        report: ReportBodyV5 {
            title: report.title.clone(),
            description: report.description.clone(),
            author: report.author.clone(),
            safe_mode: report.safe_mode,
            queries: report.queries_for_storage(),
            selected_schema: report.selected_schema.clone(),
            layout: report.layout,
            prompts: if report.prompts.is_empty() {
                None
            } else {
                Some(report.prompts.clone())
            },
            assets: ReportAssetsV1::default(),
        },
        last_run: None,
        preview: preview.map(StoredPreview::from),
    };

    let json = serde_json::to_string_pretty(&stored_report)
        .map_err(|error| format!("Unable to serialize report as JSON: {error}"))?;
    fs::write(path, json)
        .map_err(|error| format!("Unable to write report file {}: {error}", path.display()))
}

/// Describes a PNG preview that should be embedded into a saved report.
pub(crate) struct PersistedReportPreview<'a> {
    /// Pixel width of the embedded PNG.
    pub(crate) width: i32,
    /// Pixel height of the embedded PNG.
    pub(crate) height: i32,
    /// Encoded PNG bytes.
    pub(crate) png_bytes: &'a [u8],
}

impl<'a> PersistedReportPreview<'a> {
    /// Builds a persisted preview payload from a runtime report preview.
    pub(crate) fn from_report_preview(preview: &'a ReportPreview) -> Option<Self> {
        if preview.disk_png.is_empty() {
            return None;
        }

        Some(Self {
            width: preview.disk_width,
            height: preview.disk_height,
            png_bytes: preview.disk_png.as_slice(),
        })
    }
}

/// Imports a `.akh` file and upgrades it into the current in-memory report model.
pub(crate) fn import_report(path: &Path) -> Result<ReportDefinition, String> {
    let json = fs::read_to_string(path)
        .map_err(|error| format!("Unable to read report file {}: {error}", path.display()))?;
    let raw_value: serde_json::Value = serde_json::from_str(&json)
        .map_err(|error| format!("Unable to parse report file {}: {error}", path.display()))?;
    let format_version = raw_value
        .get("format_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| String::from("Report file is missing an integer format_version."))?;

    match format_version {
        1 => import_report_v1(raw_value)
            .map_err(|error| legacy_upgrade_error(path, format_version, error)),
        2 => import_report_v2(raw_value)
            .map_err(|error| legacy_upgrade_error(path, format_version, error)),
        3 => import_report_v3(raw_value)
            .map_err(|error| legacy_upgrade_error(path, format_version, error)),
        4 => import_report_v4(raw_value),
        5 => import_report_v5(raw_value),
        _ => Err(format!(
            "Report format version {format_version} is not supported by this build."
        )),
    }
}

/// Formats a legacy upgrade failure with the source file and starting version.
fn legacy_upgrade_error(path: &Path, format_version: u64, reason: String) -> String {
    format!(
        "Error opening file {}. Unable to upgrade legacy v{format_version} to the current format: {reason}",
        path.display()
    )
}

/// Returns the path that should actually be written after normalizing the extension.
pub(crate) fn normalize_report_path(path: &Path) -> PathBuf {
    if path
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case("akh"))
    {
        return path.to_path_buf();
    }

    path.with_extension("akh")
}

/// Stores the newest persisted report file payload.
#[derive(Serialize)]
struct StoredReportV4 {
    /// Declares which on-disk schema this file follows.
    format_version: u32,
    /// Identifies the app version that wrote this file.
    created_with: CreatedWith,
    /// Stores the user-authored report definition.
    report: StoredReportBodyV4,
    /// Reserves space for future execution metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    last_run: Option<StoredLastRun>,
    /// Reserves space for future embedded preview images.
    #[serde(skip_serializing_if = "Option::is_none")]
    preview: Option<StoredPreview>,
}

/// Imports report format version 1 into the current in-memory report model.
fn import_report_v1(raw_value: serde_json::Value) -> Result<ReportDefinition, String> {
    let stored_report: StoredReportV1Imported = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v1 report file: {error}"))?;

    let v2 = open_akh_v1_to_v2(stored_report)?;
    let v3 = open_akh_v2_to_v3(v2)?;
    let v4 = open_akh_v3_to_v4(v3)?;
    open_akh_v4_current(v4)
}

/// Imports report format version 2 into the current in-memory report model.
fn import_report_v2(raw_value: serde_json::Value) -> Result<ReportDefinition, String> {
    let stored_report: StoredReportV2Imported = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v2 report file: {error}"))?;

    let v3 = open_akh_v2_to_v3(stored_report)?;
    let v4 = open_akh_v3_to_v4(v3)?;
    open_akh_v4_current(v4)
}

/// Imports report format version 3 into the current in-memory report model.
fn import_report_v3(raw_value: serde_json::Value) -> Result<ReportDefinition, String> {
    let stored_report: StoredReportV3Imported = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v3 report file: {error}"))?;

    let v4 = open_akh_v3_to_v4(stored_report)?;
    open_akh_v4_current(v4)
}

/// Imports report format version 4 into the current in-memory report model.
fn import_report_v4(raw_value: serde_json::Value) -> Result<ReportDefinition, String> {
    let stored_report: StoredReportV4Imported = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v4 report file: {error}"))?;
    open_akh_v4_current(stored_report)
}

/// Imports report format version 5 into the current in-memory report model.
fn import_report_v5(raw_value: serde_json::Value) -> Result<ReportDefinition, String> {
    let stored_report: AkhFileV5 = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v5 report file: {error}"))?;
    open_akh_v5_current(stored_report)
}

/// Upgrades an importable v1 report payload to the v2 persisted shape.
fn open_akh_v1_to_v2(
    stored_report: StoredReportV1Imported,
) -> Result<StoredReportV2Imported, String> {
    if stored_report.report.sql_variant.trim().is_empty() {
        return Err(String::from("v1 report is missing its sql_variant."));
    }
    if stored_report.report.query_text.trim().is_empty() {
        return Err(String::from("v1 report is missing its query_text."));
    }

    Ok(StoredReportV2Imported {
        format_version: 2,
        report: StoredReportBodyV2Imported {
            title: stored_report.report.title,
            description: stored_report.report.description,
            author: stored_report.report.author,
            sql_variant: stored_report.report.sql_variant,
            query_text: stored_report.report.query_text,
            safe_mode: stored_report.report.safe_mode,
            connection_name: stored_report.report.connection_name,
            layout: ReportLayout::Table,
            zoom_percent: stored_report.report.zoom_percent,
            prompts: Vec::new(),
        },
    })
}

/// Upgrades an importable v2 report payload to the v3 persisted shape.
fn open_akh_v2_to_v3(
    stored_report: StoredReportV2Imported,
) -> Result<StoredReportV3Imported, String> {
    if stored_report.report.sql_variant.trim().is_empty() {
        return Err(String::from("v2 report is missing its sql_variant."));
    }
    if stored_report.report.query_text.trim().is_empty() {
        return Err(String::from("v2 report is missing its query_text."));
    }

    Ok(StoredReportV3Imported {
        format_version: 3,
        report: StoredReportBodyV3Imported {
            title: stored_report.report.title,
            description: stored_report.report.description,
            author: stored_report.report.author,
            sql_variant: stored_report.report.sql_variant,
            query_text: stored_report.report.query_text.clone(),
            query_parts: QueryPart::from_query_text(stored_report.report.query_text),
            safe_mode: stored_report.report.safe_mode,
            connection_name: stored_report.report.connection_name,
            selected_schema: None,
            layout: stored_report.report.layout,
            zoom_percent: stored_report.report.zoom_percent,
            prompts: stored_report.report.prompts,
        },
    })
}

/// Upgrades an importable v3 report payload to the v4 persisted shape.
fn open_akh_v3_to_v4(
    stored_report: StoredReportV3Imported,
) -> Result<StoredReportV4Imported, String> {
    if stored_report.report.sql_variant.trim().is_empty() {
        return Err(String::from("v3 report is missing its sql_variant."));
    }
    if stored_report.report.query_text.trim().is_empty() {
        return Err(String::from("v3 report is missing its query_text."));
    }
    if stored_report.report.query_parts.is_empty() {
        return Err(String::from("v3 report is missing its query_parts."));
    }

    let query_parts = QueryPart::normalize_reserved_schema_tokens(stored_report.report.query_parts);
    let query = ReportQuery::default_from_legacy(
        stored_report.report.sql_variant,
        stored_report.report.query_text,
        query_parts,
        stored_report.report.connection_name,
    );

    Ok(StoredReportV4Imported {
        format_version: 4,
        report: StoredReportBodyV4Imported {
            title: stored_report.report.title,
            description: stored_report.report.description,
            author: stored_report.report.author,
            safe_mode: stored_report.report.safe_mode,
            queries: vec![query],
            selected_schema: stored_report.report.selected_schema,
            layout: stored_report.report.layout,
            zoom_percent: stored_report.report.zoom_percent,
            prompts: stored_report.report.prompts,
        },
    })
}

/// Converts a current v4 persisted payload into the in-memory report model.
fn open_akh_v4_current(stored_report: StoredReportV4Imported) -> Result<ReportDefinition, String> {
    if stored_report.report.queries.is_empty() {
        return Err(String::from("Imported report is missing its queries."));
    }

    let mut queries = Vec::with_capacity(stored_report.report.queries.len());
    for query in stored_report.report.queries {
        if query.name.trim().is_empty() {
            return Err(String::from(
                "Imported report contains a query without a name.",
            ));
        }
        if query.sql_variant.trim().is_empty() {
            return Err(format!(
                "Imported report query '{}' is missing its sql_variant.",
                query.name
            ));
        }
        if query.query_text.trim().is_empty() {
            return Err(format!(
                "Imported report query '{}' is missing its query_text.",
                query.name
            ));
        }
        if query.query_parts.is_empty() {
            return Err(format!(
                "Imported report query '{}' is missing its query_parts.",
                query.name
            ));
        }

        queries.push(ReportQuery {
            name: query.name,
            sql_variant: query.sql_variant,
            query_text: query.query_text,
            query_parts: QueryPart::normalize_reserved_schema_tokens(query.query_parts),
            connection_name: query.connection_name,
        });
    }

    let title = if stored_report.report.title.trim().is_empty() {
        String::from("Untitled Report")
    } else {
        stored_report.report.title
    };

    let first_query = queries
        .first()
        .expect("v4 import validated at least one query")
        .clone();

    Ok(ReportDefinition {
        title,
        description: stored_report.report.description,
        author: stored_report.report.author,
        sql_variant: first_query.sql_variant.clone(),
        query_text: first_query.query_text.clone(),
        query_parts: first_query.query_parts.clone(),
        safe_mode: stored_report.report.safe_mode,
        connection_name: first_query.connection_name.clone(),
        queries,
        selected_schema: stored_report.report.selected_schema,
        layout: stored_report.report.layout,
        zoom_percent: stored_report.report.zoom_percent,
        prompts: stored_report.report.prompts,
    })
}

/// Converts a current v5 persisted payload into the in-memory report model.
fn open_akh_v5_current(stored_report: AkhFileV5) -> Result<ReportDefinition, String> {
    let report = stored_report.report;
    if report.queries.is_empty() {
        return Err(String::from("Imported report is missing its queries."));
    }

    let mut queries = Vec::with_capacity(report.queries.len());
    for query in report.queries {
        if query.name.trim().is_empty() {
            return Err(String::from(
                "Imported report contains a query without a name.",
            ));
        }
        if query.sql_variant.trim().is_empty() {
            return Err(format!(
                "Imported report query '{}' is missing its sql_variant.",
                query.name
            ));
        }
        if query.query_text.trim().is_empty() {
            return Err(format!(
                "Imported report query '{}' is missing its query_text.",
                query.name
            ));
        }
        if query.query_parts.is_empty() {
            return Err(format!(
                "Imported report query '{}' is missing its query_parts.",
                query.name
            ));
        }

        queries.push(ReportQuery {
            name: query.name,
            sql_variant: query.sql_variant,
            query_text: query.query_text,
            query_parts: QueryPart::normalize_reserved_schema_tokens(query.query_parts),
            connection_name: query.connection_name,
        });
    }

    let title = if report.title.trim().is_empty() {
        String::from("Untitled Report")
    } else {
        report.title
    };

    let first_query = queries
        .first()
        .expect("v5 import validated at least one query")
        .clone();

    Ok(ReportDefinition {
        title,
        description: report.description,
        author: report.author,
        sql_variant: first_query.sql_variant.clone(),
        query_text: first_query.query_text.clone(),
        query_parts: first_query.query_parts.clone(),
        safe_mode: report.safe_mode,
        connection_name: first_query.connection_name.clone(),
        queries,
        selected_schema: report.selected_schema,
        layout: report.layout,
        zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
        prompts: report.prompts.unwrap_or_default(),
    })
}

/// Stores metadata about which application build wrote the file.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CreatedWith {
    /// User-facing application name.
    app_name: String,
    /// Semantic version for migration debugging.
    app_version: String,
}

/// Stores the newest persisted report file payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct AkhFileV5 {
    /// Declares which on-disk schema this file follows.
    format_version: u32,
    /// Identifies the app version that wrote this file.
    created_with: CreatedWith,
    /// Stores the user-authored report definition.
    report: ReportBodyV5,
    /// Reserves space for future execution metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    last_run: Option<serde_json::Value>,
    /// Reserves space for future embedded preview images.
    #[serde(skip_serializing_if = "Option::is_none")]
    preview: Option<StoredPreview>,
}

/// Stores the v5 saveable report body contents.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReportBodyV5 {
    /// Human-readable report title.
    pub(crate) title: String,
    /// Optional user-authored description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    /// Optional user-authored author or owner information.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) author: Option<String>,
    /// Whether the report editor should prevent unsafe SQL statements.
    pub(crate) safe_mode: bool,
    /// Ordered named queries stored in this report.
    pub(crate) queries: Vec<ReportQuery>,
    /// Saved schema name used by the reserved schema query token.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) selected_schema: Option<String>,
    /// Saved workspace layout engine used when reopening the report.
    pub(crate) layout: ReportLayoutV5,
    /// Prompt variables defined for the report query.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) prompts: Option<Vec<ReportPrompt>>,
    /// Embedded assets for the report.
    #[serde(default, skip_serializing_if = "ReportAssetsV1::is_empty")]
    pub(crate) assets: ReportAssetsV1,
}

/// Stores the v4 saveable report contents.
#[derive(Serialize)]
struct StoredReportBodyV4 {
    /// Human-readable report title.
    title: String,
    /// Optional user-authored description.
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    /// Optional user-authored author or owner information.
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    /// Whether the report editor should prevent unsafe SQL statements.
    safe_mode: bool,
    /// Ordered named queries stored in this report.
    queries: Vec<ReportQuery>,
    /// Saved schema name used by the reserved schema query token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    selected_schema: Option<String>,
    /// Saved workspace layout engine used when reopening the report.
    layout: ReportLayout,
    /// Prompt variables defined for the report query.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    prompts: Vec<ReportPrompt>,
}

/// Stores the importable v1 report file payload.
#[derive(Deserialize)]
struct StoredReportV1Imported {
    /// Declares which on-disk schema this file follows.
    format_version: u32,
    /// Stores the user-authored report definition.
    report: StoredReportBodyImported,
}

/// Stores the importable v2 report file payload.
#[derive(Deserialize)]
struct StoredReportV2Imported {
    /// Declares which on-disk schema this file follows.
    format_version: u32,
    /// Stores the user-authored report definition.
    report: StoredReportBodyV2Imported,
}

/// Stores the importable v3 report file payload.
#[derive(Deserialize)]
struct StoredReportV3Imported {
    /// Declares which on-disk schema this file follows.
    format_version: u32,
    /// Stores the user-authored report definition.
    report: StoredReportBodyV3Imported,
}

/// Stores the importable v4 report file payload.
#[derive(Deserialize)]
struct StoredReportV4Imported {
    /// Declares which on-disk schema this file follows.
    format_version: u32,
    /// Stores the user-authored report definition.
    report: StoredReportBodyV4Imported,
}

/// Stores the importable report body for schema version 1.
#[derive(Deserialize)]
struct StoredReportBodyImported {
    /// Human-readable report title.
    title: String,
    /// Optional user-authored description.
    #[serde(default)]
    description: Option<String>,
    /// Optional user-authored author or owner information.
    #[serde(default)]
    author: Option<String>,
    /// SQL dialect associated with the report.
    sql_variant: String,
    /// SQL text that will be edited and run by the application.
    query_text: String,
    /// Whether the report editor should prevent unsafe SQL statements.
    #[serde(default = "default_safe_mode")]
    safe_mode: bool,
    /// Saved connection name used to look up the preferred runtime connection.
    #[serde(default)]
    connection_name: Option<String>,
    /// Saved document zoom percentage.
    #[serde(default = "default_zoom_percent")]
    zoom_percent: f64,
}

/// Stores the importable report body for schema version 2.
#[derive(Deserialize)]
struct StoredReportBodyV2Imported {
    /// Human-readable report title.
    title: String,
    /// Optional user-authored description.
    #[serde(default)]
    description: Option<String>,
    /// Optional user-authored author or owner information preserved by staged upgrades.
    #[serde(default)]
    author: Option<String>,
    /// SQL dialect associated with the report.
    sql_variant: String,
    /// SQL text that will be edited and run by the application.
    query_text: String,
    /// Whether the report editor should prevent unsafe SQL statements.
    #[serde(default = "default_safe_mode")]
    safe_mode: bool,
    /// Saved connection name used to look up the preferred runtime connection.
    #[serde(default)]
    connection_name: Option<String>,
    /// Saved workspace layout engine.
    layout: ReportLayout,
    /// Saved document zoom percentage.
    #[serde(default = "default_zoom_percent")]
    zoom_percent: f64,
    /// Prompt variables defined for the report query.
    #[serde(default)]
    prompts: Vec<ReportPrompt>,
}

/// Stores the importable report body for schema version 3.
#[derive(Deserialize)]
struct StoredReportBodyV3Imported {
    /// Human-readable report title.
    title: String,
    /// Optional user-authored description.
    #[serde(default)]
    description: Option<String>,
    /// Optional user-authored author or owner information.
    #[serde(default)]
    author: Option<String>,
    /// SQL dialect associated with the report.
    sql_variant: String,
    /// SQL text that will be edited and run by the application.
    query_text: String,
    /// Structured SQL parts that distinguish prompt references from plain text.
    query_parts: Vec<QueryPart>,
    /// Whether the report editor should prevent unsafe SQL statements.
    #[serde(default = "default_safe_mode")]
    safe_mode: bool,
    /// Saved connection name used to look up the preferred runtime connection.
    #[serde(default)]
    connection_name: Option<String>,
    /// Saved schema name used by the reserved schema query token.
    #[serde(default)]
    selected_schema: Option<String>,
    /// Saved workspace layout engine.
    layout: ReportLayout,
    /// Saved document zoom percentage.
    #[serde(default = "default_zoom_percent")]
    zoom_percent: f64,
    /// Prompt variables defined for the report query.
    #[serde(default)]
    prompts: Vec<ReportPrompt>,
}

/// Stores the importable report body for schema version 4.
#[derive(Deserialize)]
struct StoredReportBodyV4Imported {
    /// Human-readable report title.
    title: String,
    /// Optional user-authored description.
    #[serde(default)]
    description: Option<String>,
    /// Optional user-authored author or owner information.
    #[serde(default)]
    author: Option<String>,
    /// Whether the report editor should prevent unsafe SQL statements.
    #[serde(default = "default_safe_mode")]
    safe_mode: bool,
    /// Ordered named queries stored in this report.
    queries: Vec<ReportQuery>,
    /// Saved schema name used by the reserved schema query token.
    #[serde(default)]
    selected_schema: Option<String>,
    /// Saved workspace layout engine.
    layout: ReportLayout,
    /// Saved document zoom percentage.
    #[serde(default = "default_zoom_percent")]
    zoom_percent: f64,
    /// Prompt variables defined for the report query.
    #[serde(default)]
    prompts: Vec<ReportPrompt>,
}

/// Reserves the future structure for non-sensitive execution metadata.
#[derive(Serialize)]
struct StoredLastRun {}

/// Stores one embedded preview image for report switchers and file pickers.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredPreview {
    /// MIME type for the encoded preview payload.
    mime_type: String,
    /// Pixel width of the embedded preview image.
    width: i32,
    /// Pixel height of the embedded preview image.
    height: i32,
    /// Base64-encoded PNG payload.
    data_base64: String,
}

impl From<PersistedReportPreview<'_>> for StoredPreview {
    /// Converts runtime PNG bytes into the JSON-safe saved representation.
    fn from(value: PersistedReportPreview<'_>) -> Self {
        Self {
            mime_type: String::from("image/png"),
            width: value.width,
            height: value.height,
            data_base64: glib::base64_encode(value.png_bytes).to_string(),
        }
    }
}

/// Returns the default persisted zoom for older or malformed reports.
fn default_zoom_percent() -> f64 {
    ReportDefinition::DEFAULT_ZOOM_PERCENT
}

/// Returns the default safe-mode setting for older report files.
fn default_safe_mode() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::{
        PersistedReportPreview, ReportBodyV5, StoredReportBodyImported, StoredReportBodyV2Imported,
        StoredReportV1Imported, StoredReportV2Imported, import_report_v1, import_report_v2,
        import_report_v3, import_report_v4, import_report_v5, open_akh_v1_to_v2, open_akh_v2_to_v3,
        save_report,
    };
    use crate::state::{
        PromptDataType, PromptStringConfig, QueryPart, ReportAssetsV1, ReportDefinition,
        ReportLayout, ReportLayoutV5, ReportQuery,
    };

    /// Confirms legacy v1 reports default into the table renderer.
    #[test]
    fn imports_v1_reports_with_table_layout_default() {
        /*
         * The layout field was introduced in v2, so older report files need a
         * deterministic fallback instead of failing open.
         */
        let imported = import_report_v1(serde_json::json!({
            "format_version": 1,
            "report": {
                "title": "Legacy",
                "sql_variant": "Generic",
                "query_text": "select 1"
            }
        }))
        .expect("v1 report import should succeed and default to table layout.");

        assert_eq!(
            imported.layout,
            ReportLayout::Table,
            "Legacy reports should reopen in the table renderer by default."
        );
        assert_eq!(
            imported.query_parts,
            QueryPart::from_query_text(String::from("select 1")),
            "Legacy v1 SQL should be wrapped in one structured text query part."
        );
        assert_eq!(
            imported.queries.len(),
            1,
            "Legacy v1 reports should be upgraded into exactly one named query."
        );
        assert_eq!(
            imported.queries[0].name,
            ReportDefinition::DEFAULT_QUERY_NAME,
            "The upgraded v1 query should use the default numbered query name."
        );
    }

    /// Confirms a v1 payload upgrades exactly one schema step to v2.
    #[test]
    fn upgrades_v1_payload_to_v2_payload() {
        /*
         * The migration pipeline must make forward progress one version at a
         * time. If a migration accidentally returns the same version, a future
         * loop-based upgrader could get stuck trying the same step forever.
         */
        let upgraded = open_akh_v1_to_v2(StoredReportV1Imported {
            format_version: 1,
            report: StoredReportBodyImported {
                title: String::from("Legacy"),
                description: Some(String::from("Old description")),
                author: Some(String::from("Original Author")),
                sql_variant: String::from("Generic SQL"),
                query_text: String::from("select 1"),
                safe_mode: true,
                connection_name: Some(String::from("Warehouse")),
                zoom_percent: 125.0,
            },
        })
        .expect("A valid v1 payload should upgrade to v2.");

        assert_eq!(
            upgraded.format_version, 2,
            "The v1 upgrader must return the next format version exactly."
        );
        assert_eq!(
            upgraded.report.layout,
            ReportLayout::Table,
            "v1 reports should gain the v2 table-layout default during upgrade."
        );
        assert_eq!(
            upgraded.report.author.as_deref(),
            Some("Original Author"),
            "Staged upgrades should preserve v1 author data even though disk v2 did not require it."
        );
    }

    /// Confirms a v2 payload upgrades exactly one schema step to v3.
    #[test]
    fn upgrades_v2_payload_to_v3_payload() {
        /*
         * v3 introduced structured query parts. The v2 upgrader should derive
         * those parts from the plain query text and advance exactly one version.
         */
        let upgraded = open_akh_v2_to_v3(StoredReportV2Imported {
            format_version: 2,
            report: StoredReportBodyV2Imported {
                title: String::from("Prompt Report"),
                description: None,
                author: None,
                sql_variant: String::from("SQLite"),
                query_text: String::from("select 1"),
                safe_mode: true,
                connection_name: None,
                layout: ReportLayout::Table,
                zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
                prompts: Vec::new(),
            },
        })
        .expect("A valid v2 payload should upgrade to v3.");

        assert_eq!(
            upgraded.format_version, 3,
            "The v2 upgrader must return the next format version exactly."
        );
        assert_eq!(
            upgraded.report.query_parts,
            QueryPart::from_query_text(String::from("select 1")),
            "v2 SQL text should become v3 structured text query parts."
        );
    }

    /// Confirms staged upgrades fail before advancing malformed payloads.
    #[test]
    fn staged_upgrade_rejects_invalid_payload_before_next_version() {
        /*
         * Invalid source payloads should fail at the migration that understands
         * that source version. Returning a partially upgraded payload would
         * make the final error harder to diagnose and could hide bad files.
         */
        let result = open_akh_v2_to_v3(StoredReportV2Imported {
            format_version: 2,
            report: StoredReportBodyV2Imported {
                title: String::from("Broken"),
                description: None,
                author: None,
                sql_variant: String::from("SQLite"),
                query_text: String::new(),
                safe_mode: true,
                connection_name: None,
                layout: ReportLayout::Table,
                zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
                prompts: Vec::new(),
            },
        });

        assert!(
            result.is_err(),
            "The v2 upgrader should reject missing query text instead of producing malformed v3."
        );
    }

    /// Confirms v2 report files require the explicit layout field.
    #[test]
    fn rejects_v2_reports_without_layout() {
        /*
         * Once the layout became part of the v2 contract, silently guessing it
         * would hide malformed files and make migration bugs harder to spot.
         */
        let imported = import_report_v2(serde_json::json!({
            "format_version": 2,
            "report": {
                "title": "Broken",
                "sql_variant": "Generic",
                "query_text": "select 1"
            }
        }));

        assert!(
            imported.is_err(),
            "A v2 report without a layout field should be rejected."
        );
    }

    /// Confirms v3 reports are upgraded into one named query.
    #[test]
    fn imports_v3_reports_as_default_query() {
        /*
         * Format v3 stored one query directly on the report body. The v4
         * in-memory model should preserve that SQL but wrap it as a named
         * query so the editor and result tabs have a stable label.
         */
        let imported = import_report_v3(serde_json::json!({
            "format_version": 3,
            "report": {
                "title": "Single Query",
                "sql_variant": "SQLite",
                "query_text": "select * from ??schema??.device_log",
                "query_parts": [
                    { "kind": "text", "value": "select * from " },
                    { "kind": "selected_schema" },
                    { "kind": "text", "value": ".device_log" }
                ],
                "safe_mode": true,
                "connection_name": "Local",
                "selected_schema": "main",
                "layout": "table"
            }
        }))
        .expect("v3 report import should upgrade to the current in-memory model.");

        assert_eq!(imported.queries.len(), 1);
        assert_eq!(
            imported.queries[0].name,
            ReportDefinition::DEFAULT_QUERY_NAME
        );
        assert_eq!(imported.queries[0].sql_variant, "SQLite");
        assert_eq!(
            imported.queries[0].connection_name.as_deref(),
            Some("Local")
        );
        assert!(
            imported.queries[0]
                .query_parts
                .iter()
                .any(|part| matches!(part, QueryPart::SelectedSchema)),
            "The v3 structured schema token should survive the numbered-query upgrade."
        );
    }

    /// Confirms v4 reports can store more than one named query.
    #[test]
    fn imports_v4_reports_with_multiple_queries() {
        /*
         * Multi-query reports are order-sensitive because result tabs mirror
         * the query list. Verify the importer preserves both query names and
         * ordering while also filling the temporary legacy fields from the
         * first query.
         */
        let imported = import_report_v4(serde_json::json!({
            "format_version": 4,
            "report": {
                "title": "Multi Query",
                "safe_mode": true,
                "layout": "table",
                "queries": [
                    {
                        "name": "Default",
                        "sql_variant": "SQLite",
                        "query_text": "select 1",
                        "query_parts": [{ "kind": "text", "value": "select 1" }],
                        "connection_name": "Local"
                    },
                    {
                        "name": "Audit",
                        "sql_variant": "SQLite",
                        "query_text": "select 2",
                        "query_parts": [{ "kind": "text", "value": "select 2" }],
                        "connection_name": "Local"
                    }
                ]
            }
        }))
        .expect("v4 report import should support multiple named queries.");

        assert_eq!(imported.queries.len(), 2);
        assert_eq!(imported.queries[0].name, "Default");
        assert_eq!(imported.queries[1].name, "Audit");
        assert_eq!(
            imported.query_text, "select 1",
            "Compatibility fields should mirror the first query until the runtime is fully multi-query aware."
        );
    }

    /// Confirms v4 import tolerates duplicate query names from external files.
    #[test]
    fn imports_v4_reports_with_duplicate_query_names() {
        /*
         * A .akh file may have been edited by hand or generated by another
         * tool. Loading should be permissive so the user can repair the report
         * in Akhsia, while the report editor remains responsible for blocking
         * Apply Changes until the duplicate names are fixed.
         */
        let imported = import_report_v4(serde_json::json!({
            "format_version": 4,
            "report": {
                "title": "Duplicate Names",
                "safe_mode": true,
                "layout": "table",
                "queries": [
                    {
                        "name": "Default",
                        "sql_variant": "SQLite",
                        "query_text": "select 1",
                        "query_parts": [{ "kind": "text", "value": "select 1" }],
                        "connection_name": "Local"
                    },
                    {
                        "name": "Default",
                        "sql_variant": "SQLite",
                        "query_text": "select 2",
                        "query_parts": [{ "kind": "text", "value": "select 2" }],
                        "connection_name": "Local"
                    }
                ]
            }
        }))
        .expect(
            "v4 report import should allow duplicate query names so the editor can repair them.",
        );

        assert_eq!(
            imported
                .queries
                .iter()
                .map(|query| query.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Default", "Default"],
            "The importer should preserve duplicate names rather than silently renaming them."
        );
    }

    /// Confirms v5 reports load through the current import path.
    #[test]
    fn imports_v5_reports_with_table_layout_and_prompts() {
        /*
         * A2 makes v5 the active save format, so the load dispatcher needs a
         * matching direct path for v5 files. This covers the current table
         * layout while later tasks add richer page-specific defaults.
         */
        let imported = import_report_v5(serde_json::json!({
            "format_version": 5,
            "created_with": {
                "app_name": "Akhsia",
                "app_version": "0.1.0"
            },
            "report": {
                "title": "Saved V5",
                "safe_mode": true,
                "layout": "table",
                "queries": [
                    {
                        "name": "Default",
                        "sql_variant": "SQLite",
                        "query_text": "select ??customer_name??",
                        "query_parts": [
                            { "kind": "text", "value": "select " },
                            { "kind": "prompt", "variable_name": "customer_name" }
                        ],
                        "connection_name": "Local"
                    }
                ],
                "prompts": [
                    {
                        "variable_name": "customer_name",
                        "prompt_message": "Customer Name",
                        "data_type": { "kind": "string" }
                    }
                ]
            }
        }))
        .expect("v5 report import should support the active table report shape.");

        assert_eq!(imported.layout, ReportLayout::Table);
        assert_eq!(imported.queries.len(), 1);
        assert_eq!(
            imported.prompts.len(),
            1,
            "The v5 importer should preserve optional report prompt definitions."
        );
        assert_eq!(
            imported.query_text, "select ??customer_name??",
            "Compatibility fields should still mirror the first imported query."
        );
    }

    /// Confirms saved reports include the optional embedded preview payload.
    #[test]
    fn saves_report_preview_when_available() {
        /*
         * Report previews are generated independently from report definition
         * edits, so the save path needs to embed the runtime PNG payload when
         * it is present without changing the report model itself.
         */
        let path = std::env::temp_dir().join(format!(
            "akhsia-report-preview-test-{}.akh",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("System clock should be after UNIX epoch for temp filenames.")
                .as_nanos()
        ));
        let report = ReportDefinition {
            title: String::from("Preview Test"),
            description: None,
            author: None,
            sql_variant: String::from("Generic"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: Vec::new(),
            selected_schema: None,
            layout: ReportLayout::Table,
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        save_report(
            &path,
            &report,
            Some(PersistedReportPreview {
                width: 2,
                height: 1,
                png_bytes: b"png",
            }),
        )
        .expect("Saving a report with a preview should succeed.");

        let json_text =
            std::fs::read_to_string(&path).expect("Saved report should be readable as JSON text.");
        let _ = std::fs::remove_file(&path);
        let json: serde_json::Value =
            serde_json::from_str(&json_text).expect("Saved report should be valid JSON.");

        assert_eq!(
            json["format_version"], 5,
            "Saving should write the new v5 report format."
        );
        assert_eq!(
            json["preview"]["mime_type"], "image/png",
            "Saved previews should declare the PNG MIME type."
        );
        assert_eq!(
            json["preview"]["width"], 2,
            "Saved previews should record the thumbnail width."
        );
        assert_eq!(
            json["preview"]["data_base64"], "cG5n",
            "Saved previews should store JSON-safe base64 image bytes."
        );
    }

    /// Confirms report prompt definitions are saved with the report body.
    #[test]
    fn saves_report_prompts_when_available() {
        /*
         * Prompt edits are applied immediately to the in-memory report model,
         * so the normal report save path must persist the prompt definition
         * without needing a separate prompt-specific save routine.
         */
        let path = std::env::temp_dir().join(format!(
            "akhsia-report-prompt-test-{}.akh",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("System clock should be after UNIX epoch for temp filenames.")
                .as_nanos()
        ));
        let report = ReportDefinition {
            title: String::from("Prompt Test"),
            description: None,
            author: Some(String::from("Report Author")),
            sql_variant: String::from("Generic"),
            query_text: String::from("select %customer_name%"),
            query_parts: vec![
                QueryPart::Text {
                    value: String::from("select "),
                },
                QueryPart::Prompt {
                    variable_name: String::from("customer_name"),
                },
            ],
            safe_mode: true,
            connection_name: None,
            queries: Vec::new(),
            selected_schema: None,
            layout: ReportLayout::Table,
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: vec![crate::state::ReportPrompt {
                variable_name: String::from("customer_name"),
                prompt_message: String::from("Customer Name"),
                help_text: Some(String::from("Enter a customer name fragment.")),
                data_type: PromptDataType::String(PromptStringConfig {
                    default_value: Some(String::from("Acme")),
                    min_length: Some(2),
                    max_length: Some(40),
                }),
            }],
        };

        save_report(&path, &report, None).expect("Saving a report with prompts should succeed.");

        let json_text =
            std::fs::read_to_string(&path).expect("Saved report should be readable as JSON text.");
        let _ = std::fs::remove_file(&path);
        let json: serde_json::Value =
            serde_json::from_str(&json_text).expect("Saved report should be valid JSON.");

        assert_eq!(
            json["report"]["author"], "Report Author",
            "Saved reports should preserve optional author information from the Info tab."
        );
        assert_eq!(
            json["report"]["prompts"][0]["variable_name"], "customer_name",
            "Saved prompts should preserve the SQL variable name."
        );
        assert_eq!(
            json["report"]["prompts"][0]["help_text"], "Enter a customer name fragment.",
            "Saved prompts should preserve the new help-text field."
        );
        assert_eq!(
            json["report"]["prompts"][0]["data_type"]["kind"], "string",
            "Saved prompts should preserve the selected prompt data type."
        );
        assert_eq!(
            json["report"]["queries"][0]["query_parts"][1]["variable_name"], "customer_name",
            "Saved v5 reports should preserve structured prompt query parts inside the first query."
        );
        assert_eq!(
            QueryPart::render(&report.query_parts),
            "select ??customer_name??",
            "Structured query parts should render back into the editor-visible prompt syntax."
        );
    }

    /// Confirms save_report writes multiple query definitions in v5 shape.
    #[test]
    fn saves_v5_reports_with_multiple_queries() {
        /*
         * The v5 file format keeps the multi-query body while adding the page
         * layout fields. This test protects query ordering and query-local
         * connection/dialect fields on the active save path.
         */
        let path = std::env::temp_dir().join(format!(
            "akhsia-report-multi-query-test-{}.akh",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("System clock should be after UNIX epoch for temp filenames.")
                .as_nanos()
        ));
        let report = ReportDefinition {
            title: String::from("Multi Query Save"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: Some(String::from("Local")),
            queries: vec![
                ReportQuery {
                    name: String::from("Query 1"),
                    sql_variant: String::from("SQLite"),
                    query_text: String::from("select 1"),
                    query_parts: QueryPart::from_query_text(String::from("select 1")),
                    connection_name: Some(String::from("Local")),
                },
                ReportQuery {
                    name: String::from("Audit"),
                    sql_variant: String::from("Generic SQL"),
                    query_text: String::from("select 2"),
                    query_parts: QueryPart::from_query_text(String::from("select 2")),
                    connection_name: Some(String::from("Warehouse")),
                },
            ],
            selected_schema: None,
            layout: ReportLayout::Table,
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        save_report(&path, &report, None).expect("Saving a multi-query report should succeed.");

        let json_text =
            std::fs::read_to_string(&path).expect("Saved report should be readable as JSON text.");
        let _ = std::fs::remove_file(&path);
        let json: serde_json::Value =
            serde_json::from_str(&json_text).expect("Saved report should be valid JSON.");

        assert_eq!(json["format_version"], 5);
        assert_eq!(json["report"]["queries"][0]["name"], "Query 1");
        assert_eq!(json["report"]["queries"][1]["name"], "Audit");
        assert_eq!(
            json["report"]["queries"][1]["connection_name"], "Warehouse",
            "Each saved query should preserve its own preferred connection."
        );
    }

    /// Confirms the v5 report body keeps table reports compact.
    #[test]
    fn serializes_empty_v5_assets_as_absent_table_layout() {
        /*
         * This test serializes the body directly to pin down the persistence
         * rules for simple table reports: table layout must be representable,
         * and an empty asset map should not add noisy JSON.
         */
        let body = ReportBodyV5 {
            title: String::from("Table Report"),
            description: None,
            author: None,
            safe_mode: true,
            queries: vec![ReportQuery {
                name: String::from("Query 1"),
                sql_variant: String::from("SQLite"),
                query_text: String::from("select 1"),
                query_parts: QueryPart::from_query_text(String::from("select 1")),
                connection_name: None,
            }],
            selected_schema: None,
            layout: ReportLayoutV5::Table,
            prompts: None,
            assets: ReportAssetsV1::default(),
        };

        let json =
            serde_json::to_value(body).expect("The v5 report body should serialize to JSON.");

        assert_eq!(
            json["layout"], "table",
            "Existing table reports should have an explicit v5 table layout."
        );
        assert!(
            json.get("assets").is_none(),
            "Empty v5 assets should be omitted so table-only reports stay compact."
        );
    }
}
