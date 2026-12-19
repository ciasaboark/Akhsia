use std::path::{Path, PathBuf};

use relm4::gtk::glib;
use serde::{Deserialize, Serialize};

use crate::akh_wrapper::{RecoveryConfigV1, read_unversioned_akh, write_v1_akh};
use crate::image_support::{get_image_dimensions, image_source_hash};
use crate::state::default_page_report::build_default_page_layout_for_queries;
use crate::state::report_layout_validation::validate_report_for_save;
use crate::state::{
    ImageSourceV1, PageObjectKindV1, QueryPart, ReportAssetsV1, ReportAttachmentKindV1,
    ReportAttachmentV1, ReportAttachmentsV1, ReportDefinition, ReportLayout, ReportLayoutV5,
    ReportPreview, ReportPrompt, ReportQuery, TableLayoutV1,
};

/// Version 8 has the same file structure as version 7. What changed is how a page widget is saved:
/// the fields every widget has, its `type`, and a `config` that the widget owns and versions.
const CURRENT_REPORT_FORMAT_VERSION: u32 = 8;

/// Cleans up unreferenced attachments from the report.
pub(crate) fn cleanup_unreferenced_attachments(report: &ReportDefinition) -> ReportAttachmentsV1 {
    let mut referenced_hashes = Vec::new();
    if let Some(layout) = &report.page_layout {
        // A widget this build does not know may use embedded files, and there is no way to tell
        // which, so none are removed while there is one.
        if layout.objects.iter().any(|object| object.kind.is_unknown()) {
            return report.attachments.clone();
        }
        for object in &layout.objects {
            if let PageObjectKindV1::ImageFrame(image_frame) = &object.kind {
                if let ImageSourceV1::Embedded { attachment_hash } = &image_frame.source {
                    referenced_hashes.push(attachment_hash.clone());
                }
            }
        }
    }

    let mut cleaned = ReportAttachmentsV1::default();
    for hash in referenced_hashes {
        if let Some(attachment) = report.attachments.attachments.get(&hash) {
            cleaned.attachments.insert(hash, attachment.clone());
        }
    }

    cleaned
}

/// Migrates legacy image frames and assets into the attachment-backed image source model.
fn normalize_legacy_image_sources(report: &mut ReportDefinition) {
    let Some(layout) = &mut report.page_layout else {
        return;
    };

    let assets = report.assets.clone();
    let mut attachments = report.attachments.clone();
    let mut migrated_asset_ids = Vec::new();

    for object in &mut layout.objects {
        let PageObjectKindV1::ImageFrame(image_frame) = &mut object.kind else {
            continue;
        };

        let Some(legacy_asset_id) = image_frame.asset_id.clone() else {
            continue;
        };

        let Some(asset) = assets.find_image(&legacy_asset_id) else {
            continue;
        };

        let bytes = glib::base64_decode(&asset.data_base64);
        let attachment_hash = image_source_hash(&bytes);
        if !attachments.attachments.contains_key(&attachment_hash) {
            let (width, height) = get_image_dimensions(&bytes)
                .ok()
                .map(|(width, height)| (Some(width), Some(height)))
                .unwrap_or((None, None));
            attachments.attachments.insert(
                attachment_hash.clone(),
                ReportAttachmentV1 {
                    source_hash: attachment_hash.clone(),
                    kind: ReportAttachmentKindV1::Image,
                    mime_type: asset.mime_type.clone(),
                    width,
                    height,
                    data_base64: asset.data_base64.clone(),
                    original_filename: asset.original_filename.clone(),
                    source_file_hash: None,
                    added_ms: None,
                },
            );
        }

        image_frame.source = ImageSourceV1::Embedded { attachment_hash };
        image_frame.asset_id = None;
        migrated_asset_ids.push(legacy_asset_id);
    }

    for asset_id in migrated_asset_ids {
        report.assets.images.remove(&asset_id);
    }
    report.attachments = attachments;
}

/// Writes the newest `.akh` file format to disk for the supplied report.
pub(crate) fn save_report(
    path: &Path,
    report: &ReportDefinition,
    preview: Option<PersistedReportPreview<'_>>,
) -> Result<(), String> {
    // A report may have been given its title since it was opened.
    crate::redaction::remember_name(&report.title);
    let cleaned_attachments = cleanup_unreferenced_attachments(report);

    let validation_errors = validate_report_for_save(&report.page_layout, &cleaned_attachments);
    if !validation_errors.is_empty() {
        crate::crash_reporting::report("report.save", "validation");
        let error_messages: Vec<String> = validation_errors
            .iter()
            .map(|e| format!("{}: {}", e.field, e.message))
            .collect();
        return Err(format!(
            "Report validation failed before save: {}",
            error_messages.join("; ")
        ));
    }

    let stored_report = AkhFileV7 {
        format_version: CURRENT_REPORT_FORMAT_VERSION,
        created_with: CreatedWith {
            app_name: String::from("Akhsia"),
            app_version: String::from(env!("CARGO_PKG_VERSION")),
        },
        report: ReportBodyV7 {
            title: report.title.clone(),
            description: report.description.clone(),
            author: report.author.clone(),
            safe_mode: report.safe_mode,
            queries: report.queries_for_storage(),
            selected_schema: report.selected_schema.clone(),
            layout: saved_layout_for_report(report),
            prompts: if report.prompts.is_empty() {
                None
            } else {
                Some(report.prompts.clone())
            },
            assets: report.assets.clone(),
            attachments: cleaned_attachments,
        },
        last_run: None,
        preview: preview.map(StoredPreview::from),
    };

    let json = serde_json::to_string_pretty(&stored_report)
        .map_err(|error| {
            crate::crash_reporting::report("report.save", "serialize");
            format!("Unable to serialize report as JSON: {error}")
        })?;
    write_v1_akh(path, json.as_bytes(), RecoveryConfigV1::default())
        .map_err(|error| match error {
            crate::akh_wrapper::WrapperError::Io => format!(
                "The file could not be written. Check that the folder and file are writable and the disk has free space ({}).",
                path.display()
            ),
            other => {
                crate::crash_reporting::report("report.save", &format!("{other:?}"));
                format!("Unable to write report file {}: {other:?}", path.display())
            }
        })
}

/// Returns the v5 layout payload to persist for the supplied report definition.
fn saved_layout_for_report(report: &ReportDefinition) -> ReportLayoutV5 {
    match report.layout {
        ReportLayout::Table => ReportLayoutV5::Table(TableLayoutV1::default()),
        ReportLayout::Page => {
            if let Some(mut page_layout) = report.page_layout.clone() {
                // Remember which page set was showing so reopening lands on it.
                if let Some(id) = crate::ui::workspace::page_layout::common::layout_adapter::last_page_set_id()
                    && page_layout.page_definitions.iter().any(|page| page.id == id)
                {
                    page_layout.last_page_set_id = Some(id);
                }
                return ReportLayoutV5::Page(page_layout);
            }

            // New page-layout reports start with no page sets; the user adds them.
            ReportLayoutV5::Page(crate::state::PageLayoutV1::default())
        }
    }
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
    /// Builds a persisted preview payload from the picture drawn of a report for saving.
    pub(crate) fn from_saved(preview: &'a crate::ui::workspace::page_layout::renderer::report_preview::SavedPreview) -> Self {
        Self {
            width: preview.width as i32,
            height: preview.height as i32,
            png_bytes: preview.png.as_slice(),
        }
    }
}

/// Imports a `.akh` file and upgrades it into the current in-memory report model.
pub(crate) fn import_report(path: &Path) -> Result<ReportDefinition, String> {
    import_report_with_version(path).map(|(report, _)| report)
}

/// The version of the report file format that this build writes.
pub(crate) const fn current_report_format_version() -> u32 {
    CURRENT_REPORT_FORMAT_VERSION
}

/// Imports a `.akh` file like [`import_report`], and also says which version of the file format it was written in,
/// before it was upgraded.
pub(crate) fn import_report_with_version(path: &Path) -> Result<(ReportDefinition, u64), String> {
    let wrapped = read_unversioned_akh(path).map_err(|error| {
        if matches!(error, crate::akh_wrapper::WrapperError::PayloadHashMismatch) {
            crate::crash_reporting::report("report.open.corrupt", "payload_hash_mismatch");
        }
        format!("Unable to read report file {}: {error:?}", path.display())
    })?;
    // The header flag, not the extension, says what the file is.
    if wrapped.flags & crate::akh_wrapper::AKH_FLAG_TEMPLATE != 0 {
        return Err(format!(
            "{} is a page set template, not a report. Add it to a report from the page sets view.",
            path.display()
        ));
    }
    let json = std::str::from_utf8(&wrapped.payload)
        .map_err(|error| format!("Report file {} is not valid UTF-8: {error}", path.display()))?;
    let json = json.strip_prefix('\u{feff}').unwrap_or(json);
    let raw_value: serde_json::Value = serde_json::from_str(json)
        .map_err(|error| format!("Unable to parse report file {}: {error}", path.display()))?;
    let format_version = raw_value
        .get("format_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| String::from("Report file is missing an integer format_version."))?;

    let report = match format_version {
        1 => import_report_v1(raw_value)
            .map_err(|error| legacy_upgrade_error(path, format_version, error)),
        2 => import_report_v2(raw_value)
            .map_err(|error| legacy_upgrade_error(path, format_version, error)),
        3 => import_report_v3(raw_value)
            .map_err(|error| legacy_upgrade_error(path, format_version, error)),
        4 => import_report_v4(raw_value),
        5 => import_report_v5(raw_value),
        6 => import_report_v6(raw_value),
        // Version 7 widgets keep their settings among the fields every widget has. Those are not
        // read, so a version 7 widget keeps its place and starts from its default settings.
        7 | 8 => import_report_v7(raw_value),
        _ => {
            // How often people meet a file from a newer version, and which.
            crate::crash_reporting::report("report.open.unsupported_version", &format!("v{format_version}"));
            Err(format!(
                "Report format version {format_version} is not supported by this build."
            ))
        }
    }?;

    // The schema token is represented by QueryPart::SelectedSchema, not by a
    // user-entered prompt. Remove legacy definitions before exposing the report
    // to the rest of the application so they cannot be shown or saved again.
    let mut report = report;
    remove_reserved_schema_prompts(&mut report);
    Ok((report, format_version))
}

/// Removes legacy user prompts whose names are now reserved by the schema token.
fn remove_reserved_schema_prompts(report: &mut ReportDefinition) {
    report
        .prompts
        .retain(|prompt| !prompt.variable_name.eq_ignore_ascii_case("schema"));
}

/// Formats a legacy upgrade failure with the source file and starting version.
fn legacy_upgrade_error(path: &Path, format_version: u64, reason: String) -> String {
    crate::crash_reporting::report("report.open.upgrade", &format!("v{format_version}"));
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

/// Converts a ReportBodyV6 to ReportBodyV5 for v5 import compatibility.
impl From<ReportBodyV6> for ReportBodyV5 {
    fn from(v6: ReportBodyV6) -> Self {
        Self {
            title: v6.title,
            description: v6.description,
            author: v6.author,
            safe_mode: v6.safe_mode,
            queries: v6.queries,
            selected_schema: v6.selected_schema,
            layout: v6.layout,
            prompts: v6.prompts,
            assets: v6.assets,
            attachments: v6.attachments,
        }
    }
}

/// Converts a ReportBodyV7 to ReportBodyV5 for current import compatibility.
impl From<ReportBodyV7> for ReportBodyV5 {
    fn from(v7: ReportBodyV7) -> Self {
        Self {
            title: v7.title,
            description: v7.description,
            author: v7.author,
            safe_mode: v7.safe_mode,
            queries: v7.queries,
            selected_schema: v7.selected_schema,
            layout: v7.layout,
            prompts: v7.prompts,
            assets: v7.assets,
            attachments: v7.attachments,
        }
    }
}

/// Imports report format version 6 into the current in-memory report model.
fn import_report_v6(raw_value: serde_json::Value) -> Result<ReportDefinition, String> {
    let stored_report: AkhFileV6 = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v6 report file: {error}"))?;
    let report_body_v5: ReportBodyV5 = ReportBodyV5::from(stored_report.report);
    open_akh_v5_current(AkhFileV5 {
        format_version: stored_report.format_version,
        created_with: stored_report.created_with,
        report: report_body_v5,
        last_run: stored_report.last_run,
        preview: stored_report.preview,
    })
}

/// Imports report format version 7 into the current in-memory report model.
fn import_report_v7(raw_value: serde_json::Value) -> Result<ReportDefinition, String> {
    let stored_report: AkhFileV7 = serde_json::from_value(raw_value)
        .map_err(|error| format!("Unable to decode v7 report file: {error}"))?;
    let report_body_v5: ReportBodyV5 = ReportBodyV5::from(stored_report.report);
    open_akh_v5_current(AkhFileV5 {
        format_version: stored_report.format_version,
        created_with: stored_report.created_with,
        report: report_body_v5,
        last_run: stored_report.last_run,
        preview: stored_report.preview,
    })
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
            attachments: ReportAttachmentsV1::default(),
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
            attachments: stored_report.report.attachments,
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
            query_uuid: query.query_uuid,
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
        page_layout: None,
        assets: ReportAssetsV1::default(),
        attachments: stored_report.report.attachments.clone(),
        zoom_percent: stored_report.report.zoom_percent,
        prompts: stored_report.report.prompts,
    })
}

/// Converts a current v5 persisted payload into the in-memory report model.
fn open_akh_v5_current(stored_report: AkhFileV5) -> Result<ReportDefinition, String> {
    let mut report = stored_report.report;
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
            query_uuid: query.query_uuid,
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
    let (layout, page_layout) = match report.layout {
        ReportLayoutV5::Table(_) => (ReportLayout::Table, None),
        ReportLayoutV5::Page(page_layout) => (ReportLayout::Page, Some(page_layout)),
    };

    let mut report_definition = ReportDefinition {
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
        layout,
        page_layout,
        assets: report.assets,
        attachments: report.attachments,
        zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
        prompts: report.prompts.unwrap_or_default(),
    };
    normalize_legacy_image_sources(&mut report_definition);
    Ok(report_definition)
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

/// Stores the newest persisted report file payload (v6).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct AkhFileV6 {
    /// Declares which on-disk schema this file follows.
    format_version: u32,
    /// Identifies the app version that wrote this file.
    created_with: CreatedWith,
    /// Stores the user-authored report definition.
    report: ReportBodyV6,
    /// Reserves space for future execution metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    last_run: Option<serde_json::Value>,
    /// Reserves space for future embedded preview images.
    #[serde(skip_serializing_if = "Option::is_none")]
    preview: Option<StoredPreview>,
}

/// Stores the newest persisted report file payload (v7).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct AkhFileV7 {
    /// Declares which on-disk schema this file follows.
    format_version: u32,
    /// Identifies the app version that wrote this file.
    created_with: CreatedWith,
    /// Stores the user-authored report definition.
    report: ReportBodyV7,
    /// Reserves space for future execution metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    last_run: Option<serde_json::Value>,
    /// Reserves space for future embedded preview images.
    #[serde(skip_serializing_if = "Option::is_none")]
    preview: Option<StoredPreview>,
}

/// Stores the v6 saveable report body contents (with attachments).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReportBodyV6 {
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
    /// Embedded attachments for the report.
    #[serde(default, skip_serializing_if = "ReportAttachmentsV1::is_empty")]
    pub(crate) attachments: ReportAttachmentsV1,
}

/// Stores the v7 saveable report body contents, including query UUIDs.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReportBodyV7 {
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
    /// Embedded attachments for the report.
    #[serde(default, skip_serializing_if = "ReportAttachmentsV1::is_empty")]
    pub(crate) attachments: ReportAttachmentsV1,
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
    /// Embedded attachments for the report.
    #[serde(default, skip_serializing_if = "ReportAttachmentsV1::is_empty")]
    pub(crate) attachments: ReportAttachmentsV1,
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
    /// Embedded attachments for the report (v6+).
    #[serde(default)]
    attachments: ReportAttachmentsV1,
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
    /// Embedded attachments for the report (v6+).
    #[serde(default)]
    attachments: ReportAttachmentsV1,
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
    use std::fs;

    use super::{
        AkhFileV5, CreatedWith, PersistedReportPreview, ReportBodyV5, StoredReportBodyImported,
        StoredReportBodyV2Imported, StoredReportV1Imported, StoredReportV2Imported,
        cleanup_unreferenced_attachments, import_report_v1, import_report_v2, import_report_v3,
        import_report_v4, import_report_v5, open_akh_v1_to_v2, open_akh_v2_to_v3,
        remove_reserved_schema_prompts, save_report, saved_layout_for_report,
    };
    use crate::akh_wrapper::read_unversioned_akh;
    use crate::state::{
        FrameOriginV1, ImageFrameObjectV1, ImageLinkPathV1, ImagePathRootV1, ImageSourceV1, InsetsV1,
        LengthUnitV1, LengthV1, LineObjectV1, PageDefinitionV1, PageFrameV1, PageLayoutV1,
        PageObjectKindV1, PageObjectV1, PageOrientationV1, PageSetupV1, PaperSizeV1,
        PromptDataType, PromptStringConfig, QueryColumnSourceV1, QueryPart, QueryTableColumnV1,
        QueryTableFrameObjectV1, QueryTableObjectV1, RectV1, ReportAssetsV1,
        ReportAttachmentKindV1, ReportAttachmentV1, ReportAttachmentsV1, ReportDefinition,
        ReportLayout, ReportLayoutV5, ReportPrompt, ReportQuery, StrokeV1, TableLayoutV1,
        TextAlignmentV1, TextFrameObjectV1, TextOverflowModeV1, TextRenderContextV1, TextRunV1,
        TextStyleV1, length_to_points,
    };

    /// A template is not a report: the header flag says so, whatever the file is called.
    #[test]
    fn a_template_file_is_refused_as_a_report() {
        let path = std::env::temp_dir().join(format!("akhsia-template-as-report-{}.akh", std::process::id()));
        crate::akh_wrapper::write_v1_akh_with_flags(
            &path,
            br#"{"format_version": 7, "report": {}}"#,
            crate::akh_wrapper::RecoveryConfigV1::default(),
            crate::akh_wrapper::AKH_FLAG_TEMPLATE,
        )
        .expect("the file is written");
        let error = super::import_report(&path).expect_err("a template is not a report");
        assert!(error.contains("page set template"), "{error}");
        let _ = fs::remove_file(&path);
    }

    /// Reads a saved `.akh` file through the wrapper layer and parses the inner JSON payload.
    fn saved_report_json_value(path: &std::path::Path) -> serde_json::Value {
        /*
         * The save path now writes wrapped `.akh` files, so tests must verify
         * the inner report payload instead of assuming the file is raw JSON.
         */
        let wrapped = read_unversioned_akh(path)
            .expect("Saved report should be readable through the wrapper layer.");
        serde_json::from_slice(&wrapped.payload)
            .expect("The wrapped report payload should decode as JSON.")
    }

    /// Confirms opening cleanup removes only legacy prompts named schema.
    #[test]
    fn removes_reserved_schema_prompt_from_loaded_report() {
        /*
         * The schema token is now represented structurally in query_parts. A
         * legacy prompt with that name must disappear from the in-memory copy,
         * while ordinary report prompts remain available to the user.
         */
        let mut report = ReportDefinition {
            title: String::from("Test"),
            description: None,
            author: None,
            sql_variant: String::from("Generic SQL"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: Vec::new(),
            selected_schema: None,
            layout: ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: vec![
                ReportPrompt {
                    variable_name: String::from("schema"),
                    prompt_message: String::from("Legacy schema"),
                    help_text: None,
                    data_type: PromptDataType::String(PromptStringConfig {
                        default_value: None,
                        min_length: None,
                        max_length: None,
                    }),
                },
                ReportPrompt {
                    variable_name: String::from("customer_id"),
                    prompt_message: String::from("Customer ID"),
                    help_text: None,
                    data_type: PromptDataType::String(PromptStringConfig {
                        default_value: None,
                        min_length: None,
                        max_length: None,
                    }),
                },
            ],
        };

        remove_reserved_schema_prompts(&mut report);

        assert_eq!(
            report
                .prompts
                .iter()
                .map(|prompt| prompt.variable_name.as_str())
                .collect::<Vec<_>>(),
            vec!["customer_id"],
            "Only the legacy reserved prompt should be removed during report loading."
        );
    }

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

    /// Confirms table reports continue saving as table layout payloads.
    #[test]
    fn saved_layout_for_report_keeps_table_reports_as_table_layout() {
        /*
         * The page-layout default builder should only affect page reports. Table
         * reports are the existing stable behavior, so their persisted layout
         * must remain the tagged table variant.
         */
        let report = ReportDefinition {
            title: String::from("Table Report"),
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
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        assert!(matches!(
            saved_layout_for_report(&report),
            ReportLayoutV5::Table(_)
        ));
    }

    /// Confirms page reports save the default page layout for the first query.
    #[test]
    fn saved_layout_for_report_builds_page_layout_from_first_query_name() {
        /*
         * Page reports can still be created before the editor has produced a
         * concrete page layout. In that case, saving should preserve the old
         * deterministic default layout behavior.
         */
        let report = ReportDefinition {
            title: String::from("Page Report"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: vec![ReportQuery {
                query_uuid: ReportQuery::new_uuid(),
                name: String::from("sales"),
                sql_variant: String::from("SQLite"),
                query_text: String::from("select 1"),
                query_parts: QueryPart::from_query_text(String::from("select 1")),
                connection_name: None,
            }],
            selected_schema: None,
            layout: ReportLayout::Page,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        let ReportLayoutV5::Page(page_layout) = saved_layout_for_report(&report) else {
            panic!("Page reports should save a page layout payload.");
        };

        // New page-layout reports start empty; the user adds page sets.
        assert!(page_layout.page_definitions.is_empty());
        assert!(page_layout.objects.is_empty());
    }

    /// Confirms edited page layouts are saved instead of regenerated defaults.
    #[test]
    fn saved_layout_for_report_uses_concrete_page_layout_when_present() {
        let mut page_layout = PageLayoutV1 {
            layout_version: 1,
            page_setup: PageSetupV1::default_letter_portrait(),
            page_definitions: vec![PageDefinitionV1::new_default(
                String::from("custom-page"),
                String::from("Edited Page"),
            )],
            objects: Vec::new(),
        last_page_set_id: None,
};
        page_layout.objects.push(PageObjectV1::new(
            String::from("edited-title"),
            String::from("custom-page"),
            RectV1::new(
                LengthV1::points(11.0),
                LengthV1::points(12.0),
                LengthV1::points(200.0),
                LengthV1::points(40.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal(String::from("Edited"))),
        ));
        let report = ReportDefinition {
            title: String::from("Page Report"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: vec![ReportQuery {
                query_uuid: ReportQuery::new_uuid(),
                name: String::from("sales"),
                sql_variant: String::from("SQLite"),
                query_text: String::from("select 1"),
                query_parts: QueryPart::from_query_text(String::from("select 1")),
                connection_name: None,
            }],
            selected_schema: None,
            layout: ReportLayout::Page,
            page_layout: Some(page_layout),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        /*
         * The editor writes concrete page objects into ReportDefinition. Save
         * must use that model exactly, otherwise edited frames appear dirty in
         * the UI but disappear from the .akh file.
         */
        let ReportLayoutV5::Page(saved_layout) = saved_layout_for_report(&report) else {
            panic!("Page reports should save a page layout payload.");
        };

        assert_eq!(saved_layout.page_definitions[0].id, "custom-page");
        assert_eq!(saved_layout.objects.len(), 1);
        assert_eq!(saved_layout.objects[0].id, "edited-title");
    }

    /// Confirms page sets keep their own setup and query, and the last viewed page set, across save and open.
    #[test]
    fn page_layout_round_trips_page_set_setup_query_and_last_viewed_page_set() {
        use crate::state::{PageOrientationV1, PaperSizeV1};
        let mut tabloid = PageDefinitionV1::new_default("page-1".to_string(), "Wide".to_string());
        tabloid.setup = Some(PageSetupV1 {
            paper_size: PaperSizeV1::Tabloid,
            orientation: PageOrientationV1::Landscape,
            ..PageSetupV1::default()
        });
        tabloid.query_id = Some("0f0f0f0f-0000-4000-8000-000000000001".to_string());
        let mut a4 = PageDefinitionV1::new_default("page-2".to_string(), "A4".to_string());
        a4.setup = Some(PageSetupV1 {
            paper_size: PaperSizeV1::A4,
            ..PageSetupV1::default()
        });
        a4.query_id = Some("0f0f0f0f-0000-4000-8000-000000000001".to_string());
        let page_layout = PageLayoutV1 {
            page_definitions: vec![tabloid, a4],
            last_page_set_id: Some("page-2".to_string()),
            ..PageLayoutV1::default()
        };
        let report = ReportDefinition {
            title: String::from("Round Trip"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: vec![ReportQuery {
                query_uuid: ReportQuery::new_uuid(),
                name: String::from("sales"),
                sql_variant: String::from("SQLite"),
                query_text: String::from("select 1"),
                query_parts: QueryPart::from_query_text(String::from("select 1")),
                connection_name: None,
            }],
            selected_schema: None,
            layout: ReportLayout::Page,
            page_layout: Some(page_layout.clone()),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };
        let path = std::env::temp_dir().join(format!(
            "akhsia-roundtrip-{}.akh",
            std::process::id()
        ));

        save_report(&path, &report, None).expect("saving should succeed");
        let reopened = super::import_report(&path).expect("reopening should succeed");
        let _ = fs::remove_file(&path);

        assert_eq!(reopened.layout, ReportLayout::Page, "the last view must be restored");
        let reopened_layout = reopened.page_layout.expect("page layout should be restored");
        assert_eq!(reopened_layout.page_definitions, page_layout.page_definitions);
        assert_eq!(reopened_layout.last_page_set_id.as_deref(), Some("page-2"));
    }

    /// Confirms a table-view report reopens in the table view.
    #[test]
    fn table_view_is_restored_when_a_report_is_reopened() {
        let report = ReportDefinition {
            title: String::from("Table View"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: Vec::new(),
            selected_schema: None,
            layout: ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };
        let path = std::env::temp_dir().join(format!("akhsia-table-view-{}.akh", std::process::id()));
        save_report(&path, &report, None).expect("saving should succeed");
        let reopened = super::import_report(&path).expect("reopening should succeed");
        let _ = fs::remove_file(&path);
        assert_eq!(reopened.layout, ReportLayout::Table);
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

    /// Confirms the committed v5 page-layout fixture preserves its object graph.
    #[test]
    fn loads_v5_page_layout_fixture_with_page_objects() {
        /*
         * Deserialize the fixture as AkhFileV5 directly so this test can pin
         * the persisted page object graph independently from import upgrade
         * behavior.
         */
        let json_text = fs::read_to_string("tests/fixtures/report_file_v5_page_layout.akh")
            .expect("The v5 page layout fixture should be readable.");
        let fixture: AkhFileV5 =
            serde_json::from_str(&json_text).expect("The v5 page layout fixture should decode.");

        let ReportLayoutV5::Page(page_layout) = fixture.report.layout else {
            panic!("The v5 page layout fixture should store a page layout.");
        };

        assert_eq!(page_layout.layout_version, 1);
        assert_eq!(page_layout.page_definitions.len(), 1);
        assert_eq!(page_layout.objects.len(), 4);
        assert!(
            page_layout.objects.iter().any(|object| {
                matches!(
                    &object.kind,
                    PageObjectKindV1::QueryTable(query_table)
                        if query_table.query_id.is_empty() && query_table.table.columns.is_empty()
                )
            }),
            "The fixture's widgets keep their kind, but their settings, saved beside the fields every \
             widget has, are not read, so the table starts empty."
        );
        assert!(
            page_layout.objects.iter().any(|object| {
                matches!(
                    &object.kind,
                    PageObjectKindV1::TextFrame(text_frame) if text_frame.runs.is_empty()
                )
            }),
            "The fixture's text frame keeps its kind and starts with no text."
        );
        assert!(
            page_layout
                .objects
                .iter()
                .all(|object| !object.load_info.has_warnings()),
            "The older format's widgets reset without a note."
        );
    }

    /// Confirms v5 imports keep the concrete page layout available for editing.
    #[test]
    fn imports_v5_page_layout_fixture_into_report_definition() {
        let json_text = fs::read_to_string("tests/fixtures/report_file_v5_page_layout.akh")
            .expect("The v5 page layout fixture should be readable.");
        let imported =
            import_report_v5(serde_json::from_str(&json_text).expect("fixture should parse"))
                .expect("The v5 page layout fixture should import.");

        assert_eq!(imported.layout, ReportLayout::Page);
        let page_layout = imported
            .page_layout
            .expect("Page layout imports should preserve concrete page layout data.");
        assert_eq!(page_layout.page_definitions.len(), 1);
        assert_eq!(page_layout.objects.len(), 4);
    }

    /// Confirms page workspace reports save a concrete default page layout.
    #[test]
    fn saving_page_workspace_report_writes_default_page_layout() {
        /*
         * Some page reports can exist before the page editor has emitted an
         * editable layout. The save path is responsible for materializing the
         * deterministic default page layout for those older in-memory states.
         */
        let path = std::env::temp_dir().join(format!(
            "akhsia-page-workspace-save-test-{}.akh",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("System clock should be after UNIX epoch for temp filenames.")
                .as_nanos()
        ));
        let report = ReportDefinition {
            title: String::from("Sales Page"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select * from sales"),
            query_parts: QueryPart::from_query_text(String::from("select * from sales")),
            safe_mode: true,
            connection_name: None,
            queries: vec![ReportQuery {
                query_uuid: ReportQuery::new_uuid(),
                name: String::from("sales"),
                sql_variant: String::from("SQLite"),
                query_text: String::from("select * from sales"),
                query_parts: QueryPart::from_query_text(String::from("select * from sales")),
                connection_name: None,
            }],
            selected_schema: None,
            layout: ReportLayout::Page,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        save_report(&path, &report, None).expect("Saving a page report should succeed.");

        let json = saved_report_json_value(&path);
        let _ = fs::remove_file(&path);
        let saved_file: AkhFileV5 =
            serde_json::from_value(json).expect("Saved page report should decode as v5.");

        let ReportLayoutV5::Page(page_layout) = saved_file.report.layout else {
            panic!("A page workspace report should save a page layout payload.");
        };

        assert!(
            page_layout.page_definitions.is_empty() && page_layout.objects.is_empty(),
            "A new saved page report should contain no page sets."
        );
    }

    /// Confirms saving a page workspace report writes the edited layout payload.
    #[test]
    fn saving_page_workspace_report_writes_concrete_page_layout() {
        /*
         * The page editor updates ReportDefinition::page_layout in memory as
         * objects are moved or edited. Saving must serialize that exact layout
         * instead of replacing the user's edits with a regenerated default.
         */
        let path = std::env::temp_dir().join(format!(
            "akhsia-edited-page-workspace-save-test-{}.akh",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("System clock should be after UNIX epoch for temp filenames.")
                .as_nanos()
        ));
        let mut page_layout = PageLayoutV1 {
            layout_version: 1,
            page_setup: PageSetupV1::default_letter_portrait(),
            page_definitions: vec![PageDefinitionV1::new_default(
                String::from("edited-page"),
                String::from("Edited Page"),
            )],
            objects: Vec::new(),
        last_page_set_id: None,
};
        page_layout.objects.push(PageObjectV1::new(
            String::from("saved-edited-title"),
            String::from("edited-page"),
            RectV1::new(
                LengthV1::points(24.0),
                LengthV1::points(36.0),
                LengthV1::points(250.0),
                LengthV1::points(42.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal(String::from("Edited title"))),
        ));
        let report = ReportDefinition {
            title: String::from("Edited Sales Page"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select * from sales"),
            query_parts: QueryPart::from_query_text(String::from("select * from sales")),
            safe_mode: true,
            connection_name: None,
            queries: vec![ReportQuery {
                query_uuid: ReportQuery::new_uuid(),
                name: String::from("sales"),
                sql_variant: String::from("SQLite"),
                query_text: String::from("select * from sales"),
                query_parts: QueryPart::from_query_text(String::from("select * from sales")),
                connection_name: None,
            }],
            selected_schema: None,
            layout: ReportLayout::Page,
            page_layout: Some(page_layout),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        save_report(&path, &report, None).expect("Saving an edited page report should succeed.");

        let json = saved_report_json_value(&path);
        let _ = fs::remove_file(&path);
        let saved_file: AkhFileV5 =
            serde_json::from_value(json).expect("Saved edited page report should decode.");

        let ReportLayoutV5::Page(page_layout) = saved_file.report.layout else {
            panic!("An edited page workspace report should save a page layout payload.");
        };

        assert_eq!(
            page_layout.page_definitions[0].id, "edited-page",
            "The saved page definition should come from the edited in-memory layout."
        );
        assert!(
            page_layout
                .objects
                .iter()
                .any(|object| object.id == "saved-edited-title"),
            "The saved objects should include the edited text frame, not only generated defaults."
        );
        assert!(
            !page_layout
                .objects
                .iter()
                .any(|object| object.id == "report-title"),
            "The save path should not regenerate default objects when a concrete layout exists."
        );
    }

    /// Confirms legacy v5 table layout strings still deserialize as tables.
    #[test]
    fn loading_legacy_v5_table_layout_still_returns_table_layout() {
        /*
         * Early v5 drafts stored the report layout as the same simple string
         * used by older files. Keep accepting that shape so saved table drafts
         * from those builds do not break while page layouts use the newer
         * tagged object format.
         */
        let legacy_file: AkhFileV5 = serde_json::from_value(serde_json::json!({
            "format_version": 5,
            "created_with": {
                "app_name": "Akhsia",
                "app_version": "0.1.0"
            },
            "report": {
                "title": "Legacy Table Draft",
                "safe_mode": true,
                "layout": "table",
                "queries": [
                    {
                        "name": "Default",
                        "sql_variant": "SQLite",
                        "query_text": "select 1",
                        "query_parts": [{ "kind": "text", "value": "select 1" }],
                        "connection_name": null
                    }
                ]
            }
        }))
        .expect("A legacy v5 table layout string should deserialize as AkhFileV5.");

        let ReportLayoutV5::Table(table_layout) = legacy_file.report.layout else {
            panic!("A legacy v5 table layout string should deserialize as the table layout.");
        };

        assert_eq!(
            table_layout.layout_version, 1,
            "Legacy v5 table layout strings should receive the current table layout version."
        );
    }

    /// Confirms a page set's saved picture is written with the report and read back, and that a file
    /// without one, or with one that cannot be read, still opens.
    #[test]
    fn a_page_sets_picture_is_saved_with_the_report_and_read_back() {
        use crate::state::page_thumbnail::PageThumbnailV1;
        let path = std::env::temp_dir().join(format!("akhsia-page-thumbnail-test-{}.akh", uuid::Uuid::new_v4()));
        let mut layout = PageLayoutV1::default();
        let page = PageDefinitionV1::new_default(String::from("set-a"), String::from("Sales"));
        page.thumbnail.set(PageThumbnailV1 { fingerprint: String::from("f"), width: 4, height: 6, webp: vec![9, 8, 7] });
        layout.page_definitions = vec![page, PageDefinitionV1::new_default(String::from("set-b"), String::from("No picture"))];
        let report = ReportDefinition {
            title: String::from("Thumbnail Test"),
            description: None,
            author: None,
            sql_variant: String::from("Generic"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: Vec::new(),
            selected_schema: None,
            layout: ReportLayout::Page,
            page_layout: Some(layout),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };
        save_report(&path, &report, None).expect("the report is saved");
        let reopened = super::import_report(&path).expect("the report opens");
        let definitions = &reopened.page_layout.as_ref().unwrap().page_definitions;
        assert_eq!(definitions[0].thumbnail.get().map(|t| (t.fingerprint, t.width, t.height, t.webp)), Some((String::from("f"), 4, 6, vec![9, 8, 7])));
        assert!(definitions[1].thumbnail.is_empty(), "a page set without a picture stays without");
        let _ = fs::remove_file(&path);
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
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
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

        let json = saved_report_json_value(&path);
        let _ = std::fs::remove_file(&path);

        assert_eq!(
            json["format_version"], 8,
            "Saving should write the newest report format."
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
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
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

        let json = saved_report_json_value(&path);
        let _ = std::fs::remove_file(&path);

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
                    query_uuid: ReportQuery::new_uuid(),
                    name: String::from("Query 1"),
                    sql_variant: String::from("SQLite"),
                    query_text: String::from("select 1"),
                    query_parts: QueryPart::from_query_text(String::from("select 1")),
                    connection_name: Some(String::from("Local")),
                },
                ReportQuery {
                    query_uuid: ReportQuery::new_uuid(),
                    name: String::from("Audit"),
                    sql_variant: String::from("Generic SQL"),
                    query_text: String::from("select 2"),
                    query_parts: QueryPart::from_query_text(String::from("select 2")),
                    connection_name: Some(String::from("Warehouse")),
                },
            ],
            selected_schema: None,
            layout: ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        save_report(&path, &report, None).expect("Saving a multi-query report should succeed.");

        let json = saved_report_json_value(&path);
        let _ = std::fs::remove_file(&path);

        assert_eq!(json["format_version"], 8);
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
                query_uuid: ReportQuery::new_uuid(),
                name: String::from("Query 1"),
                sql_variant: String::from("SQLite"),
                query_text: String::from("select 1"),
                query_parts: QueryPart::from_query_text(String::from("select 1")),
                connection_name: None,
            }],
            selected_schema: None,
            layout: ReportLayoutV5::Table(TableLayoutV1::default()),
            prompts: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
        };

        let json =
            serde_json::to_value(body).expect("The v5 report body should serialize to JSON.");

        assert_eq!(
            json["layout"]["kind"], "table",
            "Existing table reports should have an explicit v5 table layout."
        );
        assert!(
            json.get("assets").is_none(),
            "Empty v5 assets should be omitted so table-only reports stay compact."
        );
    }

    /// Confirms a minimal v5 table file round-trips through serde.
    #[test]
    fn round_trips_v5_table_layout_file() {
        /*
         * A table report should use the v5 tagged layout shape without
         * accidentally carrying page-only fields. This protects the on-disk
         * split between the classic table renderer and the upcoming page
         * renderer while avoiding any query execution.
         */
        let file = AkhFileV5 {
            format_version: 5,
            created_with: CreatedWith {
                app_name: String::from("Akhsia"),
                app_version: String::from("0.1.0"),
            },
            report: ReportBodyV5 {
                title: String::from("Table Round Trip"),
                description: None,
                author: None,
                safe_mode: true,
                queries: vec![ReportQuery {
                    query_uuid: ReportQuery::new_uuid(),
                    name: String::from("Query 1"),
                    sql_variant: String::from("SQLite"),
                    query_text: String::from("select 1"),
                    query_parts: QueryPart::from_query_text(String::from("select 1")),
                    connection_name: None,
                }],
                selected_schema: None,
                layout: ReportLayoutV5::Table(TableLayoutV1::default()),
                prompts: None,
                assets: ReportAssetsV1::default(),
                attachments: ReportAttachmentsV1::default(),
            },
            last_run: None,
            preview: None,
        };

        let json = serde_json::to_value(&file).expect("A minimal v5 table file should serialize.");
        assert_eq!(
            json["report"]["layout"]["kind"], "table",
            "A v5 table layout should use the tagged table kind."
        );
        assert!(
            json["report"]["layout"].get("page_definitions").is_none(),
            "Table layouts should not serialize page definitions."
        );
        assert!(
            json["report"]["layout"].get("objects").is_none(),
            "Table layouts should not serialize page objects."
        );

        let round_tripped: AkhFileV5 =
            serde_json::from_value(json).expect("A serialized v5 table file should deserialize.");

        assert!(
            matches!(round_tripped.report.layout, ReportLayoutV5::Table(_)),
            "The v5 table layout should deserialize as the table variant."
        );
    }

    /// Confirms a minimal v5 page file round-trips through serde.
    #[test]
    fn round_trips_v5_minimal_page_layout_file() {
        /*
         * A page report needs enough persisted structure to describe the page
         * canvas before any renderer exists. Empty objects should stay omitted
         * so a blank page layout remains compact on disk.
         */
        let file = AkhFileV5 {
            format_version: 5,
            created_with: CreatedWith {
                app_name: String::from("Akhsia"),
                app_version: String::from("0.1.0"),
            },
            report: ReportBodyV5 {
                title: String::from("Page Round Trip"),
                description: None,
                author: None,
                safe_mode: true,
                queries: vec![ReportQuery {
                    query_uuid: ReportQuery::new_uuid(),
                    name: String::from("Query 1"),
                    sql_variant: String::from("SQLite"),
                    query_text: String::from("select 1"),
                    query_parts: QueryPart::from_query_text(String::from("select 1")),
                    connection_name: None,
                }],
                selected_schema: None,
                layout: ReportLayoutV5::Page(PageLayoutV1 {
                    layout_version: 1,
                    page_setup: PageSetupV1 {
                        margins: InsetsV1::all(LengthV1::inches(0.25)),
                        ..PageSetupV1::default()
                    },
                    page_definitions: vec![PageDefinitionV1 {
 setup: None,
 query_id: None,
                        id: String::from("page-1"),
                        name: String::from("Page 1"),
                        width: 612.0,
                        height: 792.0,
                        thumbnail: Default::default(),
                    }],
                    objects: Vec::new(),
                last_page_set_id: None,
}),
                prompts: None,
                assets: ReportAssetsV1::default(),
                attachments: ReportAttachmentsV1::default(),
            },
            last_run: None,
            preview: None,
        };

        let json = serde_json::to_value(&file).expect("A minimal v5 page file should serialize.");
        assert_eq!(
            json["report"]["layout"]["kind"], "page",
            "A v5 page layout should use the tagged page kind."
        );
        assert_eq!(
            json["report"]["layout"]["layout_version"], 1,
            "A v5 page layout should declare layout version 1."
        );
        assert!(
            json["report"]["layout"].get("objects").is_none(),
            "Empty page objects should be omitted from the saved layout."
        );

        let round_tripped: AkhFileV5 =
            serde_json::from_value(json).expect("A serialized v5 page file should deserialize.");
        let ReportLayoutV5::Page(page_layout) = round_tripped.report.layout else {
            panic!("The v5 page layout should deserialize as the page variant.");
        };

        assert_eq!(
            page_layout.page_definitions.len(),
            1,
            "The minimal page layout should preserve its one page definition."
        );
    }

    #[test]
    fn report_save_removes_unreferenced_attachments() {
        let mut attachments = ReportAttachmentsV1::default();
        attachments.attachments.insert(
            "referenced-hash".to_string(),
            ReportAttachmentV1 {
                source_hash: "referenced-hash".to_string(),
                kind: ReportAttachmentKindV1::Image,
                mime_type: "image/png".to_string(),
                width: None,
                height: None,
                data_base64: "referenced-data".to_string(),
                original_filename: None,
                source_file_hash: None,
                added_ms: None,
            },
        );
        attachments.attachments.insert(
            "unreferenced-hash".to_string(),
            ReportAttachmentV1 {
                source_hash: "unreferenced-hash".to_string(),
                kind: ReportAttachmentKindV1::Image,
                mime_type: "image/png".to_string(),
                width: None,
                height: None,
                data_base64: "unreferenced-data".to_string(),
                original_filename: None,
                source_file_hash: None,
                added_ms: None,
            },
        );

        let report = ReportDefinition {
            title: String::from("Cleanup Test"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: Vec::new(),
            selected_schema: None,
            layout: ReportLayout::Page,
            page_layout: Some(PageLayoutV1 {
                layout_version: 1,
                page_setup: PageSetupV1::default(),
                page_definitions: vec![PageDefinitionV1::new_default(
                    "page-1".to_string(),
                    "Page 1".to_string(),
                )],
                objects: vec![PageObjectV1::new(
                    "image-1".to_string(),
                    "page-1".to_string(),
                    RectV1::new(
                        LengthV1::points(1.0),
                        LengthV1::points(2.0),
                        LengthV1::points(100.0),
                        LengthV1::points(50.0),
                    ),
                    PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                        asset_id: None,
                        source: ImageSourceV1::Embedded {
                            attachment_hash: "referenced-hash".to_string(),
                        },
                        background_color: None,
                        opacity_percent: 100,
                        fit_mode: Default::default(),
                        render: Default::default(),
                    }),
                )],
            last_page_set_id: None,
}),
            assets: ReportAssetsV1::default(),
            attachments,
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        let cleaned = cleanup_unreferenced_attachments(&report);

        assert!(
            cleaned.attachments.contains_key("referenced-hash"),
            "Referenced attachment should be kept"
        );
        assert!(
            !cleaned.attachments.contains_key("unreferenced-hash"),
            "Unreferenced attachment should be removed"
        );
        assert_eq!(
            cleaned.attachments.len(),
            1,
            "Only one attachment should remain after cleanup"
        );
    }

    /// Reopening a version 6 file keeps its embedded attachments, so saving it again still validates.
    #[test]
    fn version_six_import_keeps_embedded_attachments() {
        let mut attachments = ReportAttachmentsV1::default();
        attachments.attachments.insert(
            "logo-hash".to_string(),
            ReportAttachmentV1 {
                source_hash: "logo-hash".to_string(),
                kind: ReportAttachmentKindV1::Image,
                mime_type: "image/png".to_string(),
                width: None,
                height: None,
                data_base64: "logo-data".to_string(),
                original_filename: None,
                source_file_hash: None,
                added_ms: None,
            },
        );
        let mut body = serde_json::json!({
            "title": "Version Six",
            "safe_mode": true,
            "queries": [],
            "layout": serde_json::to_value(ReportLayoutV5::default()).expect("layout should serialize"),
        });
        body["attachments"] = serde_json::to_value(&attachments).expect("attachments should serialize");
        let body_v6: super::ReportBodyV6 = serde_json::from_value(body).expect("v6 body should decode");

        let converted = super::ReportBodyV5::from(body_v6);

        assert!(converted.attachments.attachments.contains_key("logo-hash"));
    }

    #[test]
    fn multiple_widgets_can_share_one_embedded_attachment_without_duplicates() {
        let mut attachments = ReportAttachmentsV1::default();
        attachments.attachments.insert(
            "shared-hash".to_string(),
            ReportAttachmentV1 {
                source_hash: "shared-hash".to_string(),
                kind: ReportAttachmentKindV1::Image,
                mime_type: "image/png".to_string(),
                width: None,
                height: None,
                data_base64: "shared-data".to_string(),
                original_filename: None,
                source_file_hash: None,
                added_ms: None,
            },
        );

        let report = ReportDefinition {
            title: String::from("Deduplication Test"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: Vec::new(),
            selected_schema: None,
            layout: ReportLayout::Page,
            page_layout: Some(PageLayoutV1 {
                layout_version: 1,
                page_setup: PageSetupV1::default(),
                page_definitions: vec![PageDefinitionV1::new_default(
                    "page-1".to_string(),
                    "Page 1".to_string(),
                )],
                objects: vec![
                    PageObjectV1::new(
                        "image-1".to_string(),
                        "page-1".to_string(),
                        RectV1::new(
                            LengthV1::points(1.0),
                            LengthV1::points(2.0),
                            LengthV1::points(100.0),
                            LengthV1::points(50.0),
                        ),
                        PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                            asset_id: None,
                            source: ImageSourceV1::Embedded {
                                attachment_hash: "shared-hash".to_string(),
                            },
                            background_color: None,
                            opacity_percent: 100,
                            fit_mode: Default::default(),
                            render: Default::default(),
                        }),
                    ),
                    PageObjectV1::new(
                        "image-2".to_string(),
                        "page-1".to_string(),
                        RectV1::new(
                            LengthV1::points(101.0),
                            LengthV1::points(2.0),
                            LengthV1::points(100.0),
                            LengthV1::points(50.0),
                        ),
                        PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                            asset_id: None,
                            source: ImageSourceV1::Embedded {
                                attachment_hash: "shared-hash".to_string(),
                            },
                            background_color: None,
                            opacity_percent: 100,
                            fit_mode: Default::default(),
                            render: Default::default(),
                        }),
                    ),
                ],
            last_page_set_id: None,
}),
            assets: ReportAssetsV1::default(),
            attachments,
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        let cleaned = cleanup_unreferenced_attachments(&report);

        assert!(
            cleaned.attachments.contains_key("shared-hash"),
            "Shared attachment should be kept"
        );
        assert_eq!(
            cleaned.attachments.len(),
            1,
            "Multiple widgets sharing one attachment should result in only one attachment after cleanup"
        );
    }

    #[test]
    fn linked_images_are_not_removed_during_cleanup() {
        let mut attachments = ReportAttachmentsV1::default();
        attachments.attachments.insert(
            "embedded-hash".to_string(),
            ReportAttachmentV1 {
                source_hash: "embedded-hash".to_string(),
                kind: ReportAttachmentKindV1::Image,
                mime_type: "image/png".to_string(),
                width: None,
                height: None,
                data_base64: "embedded-data".to_string(),
                original_filename: None,
                source_file_hash: None,
                added_ms: None,
            },
        );

        let report = ReportDefinition {
            title: String::from("Linked Image Test"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: Vec::new(),
            selected_schema: None,
            layout: ReportLayout::Page,
            page_layout: Some(PageLayoutV1 {
                layout_version: 1,
                page_setup: PageSetupV1::default(),
                page_definitions: vec![PageDefinitionV1::new_default(
                    "page-1".to_string(),
                    "Page 1".to_string(),
                )],
                objects: vec![
                    PageObjectV1::new(
                        "embedded-image".to_string(),
                        "page-1".to_string(),
                        RectV1::new(
                            LengthV1::points(1.0),
                            LengthV1::points(2.0),
                            LengthV1::points(100.0),
                            LengthV1::points(50.0),
                        ),
                        PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                            asset_id: None,
                            source: ImageSourceV1::Embedded {
                                attachment_hash: "embedded-hash".to_string(),
                            },
                            background_color: None,
                            opacity_percent: 100,
                            fit_mode: Default::default(),
                            render: Default::default(),
                        }),
                    ),
                    PageObjectV1::new(
                        "linked-image".to_string(),
                        "page-1".to_string(),
                        RectV1::new(
                            LengthV1::points(101.0),
                            LengthV1::points(2.0),
                            LengthV1::points(100.0),
                            LengthV1::points(50.0),
                        ),
                        PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                            asset_id: None,
                            source: ImageSourceV1::Linked {
                                path: ImageLinkPathV1::Absolute {
                                    root: ImagePathRootV1::Posix,
                                    components: vec!["path".into(), "to".into(), "image.png".into()],
                                },
                            },
                            background_color: None,
                            opacity_percent: 100,
                            fit_mode: Default::default(),
                            render: Default::default(),
                        }),
                    ),
                ],
            last_page_set_id: None,
}),
            assets: ReportAssetsV1::default(),
            attachments,
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        let cleaned = cleanup_unreferenced_attachments(&report);

        assert!(
            cleaned.attachments.contains_key("embedded-hash"),
            "Embedded attachment should be kept"
        );
        assert_eq!(
            cleaned.attachments.len(),
            1,
            "Only the embedded attachment should remain"
        );
    }

    // --- Widgets saved as a type plus a versioned config ---

    /// A saved file's page objects, wherever the layout keeps them.
    fn objects_of(value: &mut serde_json::Value) -> Option<&mut Vec<serde_json::Value>> {
        match value {
            serde_json::Value::Object(map) => {
                if map.get("objects").is_some_and(serde_json::Value::is_array) {
                    return map.get_mut("objects").and_then(serde_json::Value::as_array_mut);
                }
                map.values_mut().find_map(objects_of)
            }
            serde_json::Value::Array(items) => items.iter_mut().find_map(objects_of),
            _ => None,
        }
    }

    fn temp_akh(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("akhsia-{name}-{}-{}.akh", std::process::id(), std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("the clock is after the epoch")
            .as_nanos()))
    }

    fn page_report(objects: Vec<PageObjectV1>) -> ReportDefinition {
        let mut layout = PageLayoutV1 {
            layout_version: 1,
            page_setup: PageSetupV1::default_letter_portrait(),
            page_definitions: vec![PageDefinitionV1::new_default(String::from("page-1"), String::from("Page"))],
            objects: Vec::new(),
            last_page_set_id: None,
        };
        layout.objects = objects;
        ReportDefinition {
            title: String::from("Widgets"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: vec![ReportQuery {
                query_uuid: ReportQuery::new_uuid(),
                name: String::from("q"),
                sql_variant: String::from("SQLite"),
                query_text: String::from("select 1"),
                query_parts: QueryPart::from_query_text(String::from("select 1")),
                connection_name: None,
            }],
            selected_schema: None,
            layout: ReportLayout::Page,
            page_layout: Some(layout),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        }
    }

    fn rect(x: f64) -> RectV1 {
        RectV1::new(LengthV1::points(x), LengthV1::points(10.0), LengthV1::points(100.0), LengthV1::points(20.0))
    }

    /// Saves a report with one widget, then writes the file back with `edit` applied to its JSON.
    fn file_with_edited_objects(
        name: &str,
        format_version: u64,
        edit: impl FnOnce(&mut Vec<serde_json::Value>),
    ) -> std::path::PathBuf {
        let path = temp_akh(name);
        let report = page_report(vec![PageObjectV1::new(
            String::from("w1"),
            String::from("page-1"),
            rect(5.0),
            PageObjectKindV1::Watermark(crate::state::WatermarkObjectV1::new()),
        )]);
        save_report(&path, &report, None).expect("the report is saved");
        let mut json = saved_report_json_value(&path);
        json["format_version"] = serde_json::json!(format_version);
        edit(objects_of(&mut json).expect("the file has page objects"));
        crate::akh_wrapper::write_v1_akh(
            &path,
            &serde_json::to_vec(&json).unwrap(),
            crate::akh_wrapper::RecoveryConfigV1::default(),
        )
        .expect("the edited file is written");
        path
    }

    #[test]
    fn a_saved_widget_has_a_type_and_a_versioned_config_and_reads_back_equal() {
        let path = temp_akh("widget-round-trip");
        let report = page_report(vec![
            PageObjectV1::new(
                String::from("a"),
                String::from("page-1"),
                rect(5.0),
                PageObjectKindV1::Watermark(crate::state::WatermarkObjectV1::new()),
            ),
            PageObjectV1::new(
                String::from("b"),
                String::from("page-1"),
                rect(50.0),
                PageObjectKindV1::TextFrame(TextFrameObjectV1::literal(String::from("Hello"))),
            ),
        ]);
        save_report(&path, &report, None).expect("saved");
        let mut json = saved_report_json_value(&path);
        assert_eq!(json["format_version"], 8);
        let objects = objects_of(&mut json).expect("objects");
        assert_eq!(objects[0]["type"], "watermark");
        assert_eq!(objects[0]["config"]["version"], 1);
        assert!(objects[0].get("kind").is_none() && objects[0].get("preset").is_none());
        let reloaded = super::import_report(&path).expect("reloads");
        let _ = fs::remove_file(&path);
        assert_eq!(reloaded.page_layout.unwrap().objects, report.page_layout.unwrap().objects);
    }

    #[test]
    fn a_version_7_widget_keeps_its_place_and_starts_from_default_settings() {
        let path = file_with_edited_objects("v7-widgets", 7, |objects| {
            let frame = objects[0]["frame"].clone();
            *objects = vec![
                serde_json::json!({ "id": "a", "page_id": "page-1", "frame": frame, "z_index": 3,
                    "kind": "watermark", "preset": "draft", "repeat": true }),
                serde_json::json!({ "id": "b", "page_id": "page-1", "frame": frame, "locked": true,
                    "kind": "text_frame", "runs": [{ "kind": "literal", "value": "old text" }] }),
            ];
        });
        let imported = super::import_report(&path).expect("a version 7 file still opens");
        let _ = fs::remove_file(&path);
        let objects = imported.page_layout.expect("a page layout").objects;
        assert_eq!(objects.len(), 2);
        assert_eq!((objects[0].id.as_str(), objects[0].z_index), ("a", 3));
        assert_eq!(objects[0].kind, PageObjectKindV1::Watermark(crate::state::WatermarkObjectV1::new()));
        assert!(objects[1].locked, "the host's own fields are kept");
        let PageObjectKindV1::TextFrame(text) = &objects[1].kind else { panic!("a text frame") };
        assert!(text.runs.is_empty(), "the old settings are not read");
        assert!(objects.iter().all(|object| !object.load_info.has_warnings()), "the reset is silent");
    }

    #[test]
    fn saving_a_version_7_report_never_writes_its_old_settings_back() {
        let path = file_with_edited_objects("v7-resave", 7, |objects| {
            let frame = objects[0]["frame"].clone();
            *objects = vec![serde_json::json!({
                "id": "b", "page_id": "page-1", "frame": frame, "kind": "text_frame",
                "runs": [{ "kind": "literal", "value": "old text to forget" }], "mystery": 1,
            })];
        });
        let imported = super::import_report(&path).expect("opens");
        save_report(&path, &imported, None).expect("saves");
        let mut json = saved_report_json_value(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(json["format_version"], 8);
        let text = json.to_string();
        assert!(!text.contains("old text to forget") && !text.contains("mystery"), "{text}");
        let object = &objects_of(&mut json).unwrap()[0];
        let mut keys: Vec<&str> = object.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["config", "frame", "id", "page_id", "type"]);
        assert_eq!(object["type"], "text_frame");
    }

    #[test]
    fn a_widget_from_a_newer_version_is_flagged_and_saved_in_this_versions_format() {
        let path = file_with_edited_objects("newer-widget", 8, |objects| {
            let frame = objects[0]["frame"].clone();
            *objects = vec![serde_json::json!({
                "id": "a", "page_id": "page-1", "frame": frame, "type": "watermark",
                "config": { "version": 7, "preset": "draft", "repeat": true, "added_later": { "x": 1 } },
            })];
        });
        let imported = super::import_report(&path).expect("opens");
        let layout = imported.page_layout.clone().expect("layout");
        assert!(layout.has_widgets_from_newer_version());
        assert_eq!(layout.objects[0].load_info.newer_version, Some(7));
        let PageObjectKindV1::Watermark(watermark) = &layout.objects[0].kind else { panic!("a watermark") };
        assert!(watermark.repeat, "the settings this version understands are kept");

        save_report(&path, &imported, None).expect("saves");
        let mut json = saved_report_json_value(&path);
        let _ = fs::remove_file(&path);
        let config = &objects_of(&mut json).unwrap()[0]["config"];
        assert_eq!(config["version"], 1, "written in the version this build understands");
        assert!(config.get("added_later").is_none(), "what it does not understand is dropped");
        assert_eq!(config["repeat"], true);
    }

    #[test]
    fn a_widget_of_an_unknown_type_survives_open_and_save_unchanged() {
        let widget = serde_json::json!({
            "id": "chart-1", "page_id": "page-1", "z_index": 2,
            "frame": {
                "origin": "top_left",
                "x": { "value": 1.0, "unit": "pt" }, "y": { "value": 2.0, "unit": "pt" },
                "width": { "value": 300.0, "unit": "pt" }, "height": { "value": 200.0, "unit": "pt" }
            },
            "type": "bar_chart",
            "config": { "version": 4, "series": [{ "field": "amount", "color": "#336699" }], "stacked": true },
        });
        let original = widget.clone();
        let path = file_with_edited_objects("unknown-widget", 8, move |objects| objects.push(widget));
        let imported = super::import_report(&path).expect("a file with an unknown widget opens");
        let layout = imported.page_layout.clone().expect("layout");
        assert_eq!(layout.objects.len(), 2, "the known widget is still there");
        assert!(layout.objects.iter().any(|object| object.kind.is_unknown()));
        assert!(!layout.has_widgets_from_newer_version(), "nothing is lost by saving an unknown widget");

        save_report(&path, &imported, None).expect("saves");
        let mut json = saved_report_json_value(&path);
        let _ = fs::remove_file(&path);
        let saved = objects_of(&mut json).unwrap().iter().find(|object| object["id"] == "chart-1").cloned();
        assert_eq!(saved, Some(original));
    }

    #[test]
    fn embedded_files_are_not_removed_while_an_unknown_widget_could_use_them() {
        let mut report = page_report(vec![PageObjectV1::new(
            String::from("chart"),
            String::from("page-1"),
            rect(0.0),
            PageObjectKindV1::Unknown(crate::state::UnknownWidgetV1 {
                type_name: String::from("picture_chart"),
                config: Some(serde_json::json!({ "version": 1, "image": "abc" })),
            }),
        )]);
        report.attachments.attachments.insert(
            String::from("abc"),
            crate::state::ReportAttachmentV1 {
                source_hash: String::from("abc"),
                kind: crate::state::ReportAttachmentKindV1::Image,
                mime_type: String::from("image/png"),
                width: Some(1),
                height: Some(1),
                data_base64: String::from("AAAA"),
                original_filename: None,
                source_file_hash: None,
                added_ms: None,
            },
        );
        assert_eq!(cleanup_unreferenced_attachments(&report).attachments.len(), 1);
        // With only known widgets, an unused file is still dropped.
        report.page_layout.as_mut().unwrap().objects.clear();
        assert!(cleanup_unreferenced_attachments(&report).attachments.is_empty());
    }

    #[test]
    fn a_report_with_a_widget_that_has_no_type_still_opens() {
        let path = file_with_edited_objects("no-type", 8, |objects| {
            let frame = objects[0]["frame"].clone();
            *objects = vec![serde_json::json!({ "id": "x", "page_id": "page-1", "frame": frame })];
        });
        let imported = super::import_report(&path).expect("opens");
        let _ = fs::remove_file(&path);
        assert!(imported.page_layout.unwrap().objects[0].kind.is_unknown());
    }

    #[test]
    fn version_9_files_are_still_refused_as_a_whole() {
        let path = file_with_edited_objects("format-9", 9, |_| {});
        let error = super::import_report(&path).expect_err("a newer file format is not read at all");
        let _ = fs::remove_file(&path);
        assert!(error.contains("not supported"), "{error}");
    }
    /// Builds a saved page report whose table has one column for each given format.
    fn report_with_column_formats(formats: Vec<crate::formatting::ColumnDataFormatV1>) -> ReportDefinition {
        let mut table = QueryTableObjectV1::new();
        for (index, format) in formats.into_iter().enumerate() {
            let mut column =
                QueryTableColumnV1::field(format!("col-{index}"), format!("c{index}"), format!("Column {index}"));
            column.format = format;
            table.columns.push(column);
        }
        page_report(vec![PageObjectV1::new(
            String::from("table"),
            String::from("page-1"),
            rect(5.0),
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 { query_id: String::from("q"), table }),
        )])
    }

    /// The saved JSON of every table column, in order.
    fn saved_columns(json: &mut serde_json::Value) -> Vec<&mut serde_json::Value> {
        fn walk<'a>(value: &'a mut serde_json::Value, found: &mut Vec<&'a mut serde_json::Value>) {
            match value {
                serde_json::Value::Object(map) if map.contains_key("label") && map.contains_key("width") => {
                    found.push(value);
                }
                serde_json::Value::Object(map) => map.values_mut().for_each(|child| walk(child, found)),
                serde_json::Value::Array(items) => items.iter_mut().for_each(|child| walk(child, found)),
                _ => {}
            }
        }
        let mut found = Vec::new();
        walk(json, &mut found);
        found
    }

    /// The format of each column of the first table in an opened report.
    fn opened_column_formats(report: &ReportDefinition) -> Vec<crate::formatting::ColumnDataFormatV1> {
        let layout = report.page_layout.as_ref().expect("a page report");
        let PageObjectKindV1::QueryTable(table) = &layout.objects[0].kind else { panic!("a query table") };
        table.table.columns.iter().map(|column| column.format.clone()).collect()
    }

    #[test]
    fn column_data_types_and_formats_survive_saving_and_opening() {
        use crate::formatting::{
            BooleanFormat, ColumnDataFormatV1, NumberFormat, NumberMode, StringCase, StringFormat, TemporalFormat,
        };
        let formats = vec![
            ColumnDataFormatV1::Autodetect,
            // Default (inherit) and a local format must stay different things in the file.
            ColumnDataFormatV1::Number { format: None },
            ColumnDataFormatV1::Number {
                format: Some(NumberFormat { mode: NumberMode::Currency, template: "#.##0,00".into(), currency: "EUR".into(), ..NumberFormat::default() }),
            },
            ColumnDataFormatV1::DateTime { format: Some(TemporalFormat::Custom { pattern: "YYYY-MM-DD Z".into() }) },
            ColumnDataFormatV1::Boolean { format: Some(BooleanFormat::YesNo) },
            ColumnDataFormatV1::String { format: Some(StringFormat { case: StringCase::Title, trim: true }) },
        ];
        let path = temp_akh("column-formats-round-trip");
        save_report(&path, &report_with_column_formats(formats.clone()), None).expect("saved");
        let reopened = super::import_report(&path).expect("reopens");
        let _ = fs::remove_file(&path);
        assert_eq!(opened_column_formats(&reopened), formats);
    }

    #[test]
    fn a_report_asking_for_an_unknown_data_type_or_format_opens_with_the_defaults() {
        use crate::formatting::{ColumnDataFormatV1, NumberFormat, NumberMode, StringCase, StringFormat};
        let path = temp_akh("unknown-column-formats");
        let known_number = ColumnDataFormatV1::Number {
            format: Some(NumberFormat { mode: NumberMode::Percentage, template: "0.0%".into(), currency: "USD".into(), ..NumberFormat::default() }),
        };
        save_report(
            &path,
            &report_with_column_formats(vec![
                ColumnDataFormatV1::Number { format: None },
                ColumnDataFormatV1::Date { format: None },
                ColumnDataFormatV1::String { format: Some(StringFormat { case: StringCase::Upper, trim: false }) },
                ColumnDataFormatV1::Duration { format: None },
                known_number.clone(),
            ]),
            None,
        )
        .expect("saved");

        // Edit the saved file the way a newer build, or a person, could have.
        let mut json = saved_report_json_value(&path);
        {
            let mut columns = saved_columns(&mut json);
            assert_eq!(columns.len(), 5, "the table's five columns are in the file");
            // The column's data type and format are saved together in its `format` field.
            // 0: a data type this build has never heard of.
            columns[0]["format"]["data_type"] = serde_json::json!("hologram");
            columns[0]["format"]["format"] = serde_json::json!({ "mode": "astral" });
            // 1: a known data type with a format type this build does not support.
            columns[1]["format"]["format"] = serde_json::json!({ "mode": "astral", "pattern": "x" });
            // 2: a known data type whose format has a value this build does not support.
            columns[2]["format"]["format"] = serde_json::json!({ "case": "sparkly", "trim": true });
            // 3: a known data type whose format is not even an object.
            columns[3]["format"]["format"] = serde_json::json!("hh:mm");
            // 4 is left alone: what is understood must be kept.
        }
        crate::akh_wrapper::write_v1_akh(
            &path,
            &serde_json::to_vec(&json).unwrap(),
            crate::akh_wrapper::RecoveryConfigV1::default(),
        )
        .expect("the edited file is written");

        let reopened = super::import_report(&path).expect("the report opens without an error");
        let _ = fs::remove_file(&path);
        assert_eq!(
            opened_column_formats(&reopened),
            vec![
                ColumnDataFormatV1::Autodetect,
                ColumnDataFormatV1::Date { format: None },
                ColumnDataFormatV1::String { format: None },
                ColumnDataFormatV1::Duration { format: None },
                known_number,
            ]
        );
    }
}
