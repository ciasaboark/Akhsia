use std::fs;
use std::path::{Path, PathBuf};

use relm4::gtk::glib;
use serde::{Deserialize, Serialize};

use crate::state::{QueryPart, ReportDefinition, ReportLayout, ReportPreview, ReportPrompt};

const CURRENT_REPORT_FORMAT_VERSION: u32 = 3;

/// Writes the newest `.akh` file format to disk for the supplied report.
pub(crate) fn save_report(
    path: &Path,
    report: &ReportDefinition,
    preview: Option<PersistedReportPreview<'_>>,
) -> Result<(), String> {
    let stored_report = StoredReportV3 {
        format_version: CURRENT_REPORT_FORMAT_VERSION,
        created_with: CreatedWith {
            app_name: "Akhsia",
            app_version: env!("CARGO_PKG_VERSION"),
        },
        report: StoredReportBody {
            title: report.title.clone(),
            description: report.description.clone(),
            author: report.author.clone(),
            sql_variant: report.sql_variant.clone(),
            query_text: report.query_text.clone(),
            query_parts: report.query_parts.clone(),
            safe_mode: report.safe_mode,
            connection_name: report.connection_name.clone(),
            selected_schema: report.selected_schema.clone(),
            layout: report.layout,
            prompts: report.prompts.clone(),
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
        1 => import_report_v1(raw_value),
        2 => import_report_v2(raw_value),
        3 => import_report_v3(raw_value),
        _ => Err(format!(
            "Report format version {format_version} is not supported by this build."
        )),
    }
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
struct StoredReportV3 {
    /// Declares which on-disk schema this file follows.
    format_version: u32,
    /// Identifies the app version that wrote this file.
    created_with: CreatedWith<'static>,
    /// Stores the user-authored report definition.
    report: StoredReportBody,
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

    if stored_report.report.sql_variant.trim().is_empty() {
        return Err(String::from("Imported report is missing its sql_variant."));
    }
    if stored_report.report.query_text.trim().is_empty() {
        return Err(String::from("Imported report is missing its query_text."));
    }

    let title = if stored_report.report.title.trim().is_empty() {
        String::from("Untitled Report")
    } else {
        stored_report.report.title
    };

    Ok(ReportDefinition {
        title,
        description: stored_report.report.description,
        author: stored_report.report.author,
        sql_variant: stored_report.report.sql_variant,
        query_text: stored_report.report.query_text.clone(),
        query_parts: QueryPart::from_query_text(stored_report.report.query_text),
        safe_mode: stored_report.report.safe_mode,
        connection_name: stored_report.report.connection_name,
        selected_schema: None,
        layout: ReportLayout::Table,
        zoom_percent: stored_report.report.zoom_percent,
        prompts: Vec::new(),
    })
}

/// Imports report format version 2 into the current in-memory report model.
fn import_report_v2(raw_value: serde_json::Value) -> Result<ReportDefinition, String> {
    let stored_report: StoredReportV2Imported = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v2 report file: {error}"))?;

    if stored_report.report.sql_variant.trim().is_empty() {
        return Err(String::from("Imported report is missing its sql_variant."));
    }
    if stored_report.report.query_text.trim().is_empty() {
        return Err(String::from("Imported report is missing its query_text."));
    }

    let title = if stored_report.report.title.trim().is_empty() {
        String::from("Untitled Report")
    } else {
        stored_report.report.title
    };

    Ok(ReportDefinition {
        title,
        description: stored_report.report.description,
        author: None,
        sql_variant: stored_report.report.sql_variant,
        query_text: stored_report.report.query_text.clone(),
        query_parts: QueryPart::from_query_text(stored_report.report.query_text),
        safe_mode: stored_report.report.safe_mode,
        connection_name: stored_report.report.connection_name,
        selected_schema: None,
        layout: stored_report.report.layout,
        zoom_percent: stored_report.report.zoom_percent,
        prompts: stored_report.report.prompts,
    })
}

/// Imports report format version 3 into the current in-memory report model.
fn import_report_v3(raw_value: serde_json::Value) -> Result<ReportDefinition, String> {
    let stored_report: StoredReportV3Imported = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v3 report file: {error}"))?;

    if stored_report.report.sql_variant.trim().is_empty() {
        return Err(String::from("Imported report is missing its sql_variant."));
    }
    if stored_report.report.query_text.trim().is_empty() {
        return Err(String::from("Imported report is missing its query_text."));
    }
    if stored_report.report.query_parts.is_empty() {
        return Err(String::from("Imported report is missing its query_parts."));
    }

    let title = if stored_report.report.title.trim().is_empty() {
        String::from("Untitled Report")
    } else {
        stored_report.report.title
    };

    Ok(ReportDefinition {
        title,
        description: stored_report.report.description,
        author: stored_report.report.author,
        sql_variant: stored_report.report.sql_variant,
        query_text: stored_report.report.query_text,
        query_parts: QueryPart::normalize_reserved_schema_tokens(stored_report.report.query_parts),
        safe_mode: stored_report.report.safe_mode,
        connection_name: stored_report.report.connection_name,
        selected_schema: stored_report.report.selected_schema,
        layout: stored_report.report.layout,
        zoom_percent: stored_report.report.zoom_percent,
        prompts: stored_report.report.prompts,
    })
}

/// Stores metadata about which application build wrote the file.
#[derive(Serialize)]
struct CreatedWith<'a> {
    /// User-facing application name.
    app_name: &'a str,
    /// Semantic version for migration debugging.
    app_version: &'a str,
}

/// Stores the actual saveable report contents.
#[derive(Serialize)]
struct StoredReportBody {
    /// Human-readable report title.
    title: String,
    /// Optional user-authored description.
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    /// Optional user-authored author or owner information.
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    /// SQL dialect associated with the report.
    sql_variant: String,
    /// SQL text that will be edited and run by the application.
    query_text: String,
    /// Structured SQL parts that distinguish prompt references from plain text.
    query_parts: Vec<QueryPart>,
    /// Whether the report editor should prevent unsafe SQL statements.
    safe_mode: bool,
    /// Saved connection name used to look up the preferred runtime connection.
    #[serde(skip_serializing_if = "Option::is_none")]
    connection_name: Option<String>,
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

/// Reserves the future structure for non-sensitive execution metadata.
#[derive(Serialize)]
struct StoredLastRun {}

/// Stores one embedded preview image for report switchers and file pickers.
#[derive(Serialize)]
struct StoredPreview {
    /// MIME type for the encoded preview payload.
    mime_type: &'static str,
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
            mime_type: "image/png",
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
    use super::{PersistedReportPreview, import_report_v1, import_report_v2, save_report};
    use crate::state::{
        PromptDataType, PromptStringConfig, QueryPart, ReportDefinition, ReportLayout,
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
            json["report"]["query_parts"][1]["variable_name"], "customer_name",
            "Saved v3 reports should preserve structured prompt query parts."
        );
        assert_eq!(
            QueryPart::render(&report.query_parts),
            "select ??customer_name??",
            "Structured query parts should render back into the editor-visible prompt syntax."
        );
    }
}
