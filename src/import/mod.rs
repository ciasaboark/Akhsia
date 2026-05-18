//! Cognos report import support.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

pub(crate) mod imr;
pub(crate) mod iqd;
mod prompt_conversion;

pub(crate) use prompt_conversion::convert_imported_prompts;

/// Identifies the supported Cognos source formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImportSourceKind {
    /// Cognos Impromptu Query Definition text export.
    Iqd,
    /// Cognos Impromptu Report OLE compound document.
    Imr,
}

impl ImportSourceKind {
    /// Returns a human-readable label for comments and UI.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Iqd => "Cognos IQD",
            Self::Imr => "Cognos Impromptu IMR",
        }
    }
}

/// Stores one user-facing issue detected while importing a Cognos report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ImportWarning {
    /// No executable SQL could be extracted from the source file.
    NoUsableSql,
    /// Catalog entries were detected and included as SQL comments.
    CatalogEntriesDetected,
    /// Report prompts were detected and included as SQL comments.
    PromptsDetected,
    /// Some detected prompts could not be converted into Akhsia prompt definitions.
    UnsupportedPromptsDetected,
}

/// Describes one Cognos prompt detected during IMR import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ImportedPrompt {
    /// Internal prompt variable name when it could be extracted.
    pub(crate) name: String,
    /// User-facing prompt label from the report.
    pub(crate) label: String,
    /// Optional stored/default prompt value.
    pub(crate) value: Option<String>,
    /// Inferred type such as date, number, string, or unknown.
    pub(crate) prompt_type: String,
    /// Database-specific Cognos type when it could be extracted.
    pub(crate) database_type: Option<String>,
    /// Prompt source kind such as type-in, file picklist, or catalog picklist.
    pub(crate) source_kind: Option<String>,
    /// Source file or catalog path used by picklist prompts.
    pub(crate) source_path: Option<String>,
    /// Sort order stored by Cognos for picklist prompts when known.
    pub(crate) sort_order: Option<String>,
    /// Generic SQL marker token found in the imported SQL, when it could be mapped.
    pub(crate) sql_token: Option<String>,
    /// Reason this prompt was not converted into an Akhsia prompt.
    pub(crate) import_warning: Option<String>,
}

/// Stores the structured output of a pure Cognos import parser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ImportedReportDraft {
    /// Best available title extracted from the source file.
    pub(crate) title: Option<String>,
    /// Description to seed the Akhsia report.
    pub(crate) description: String,
    /// SQL text to seed the Akhsia query editor, including import comments.
    pub(crate) sql: String,
    /// Source format used by the parser.
    pub(crate) source_kind: ImportSourceKind,
    /// Issues that the confirmation UI should show before creating a report.
    pub(crate) warnings: Vec<ImportWarning>,
    /// Catalog entries extracted from IMR files when available.
    pub(crate) catalog_entries: Vec<String>,
    /// Prompt metadata extracted from IMR files when available.
    pub(crate) prompts: Vec<ImportedPrompt>,
    /// Akhsia prompt definitions converted from supported imported prompts.
    pub(crate) converted_prompts: Vec<crate::state::ReportPrompt>,
}

/// Stores normalized source context used while formatting imported reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ImportContext {
    /// Original file name shown in SQL comments and descriptions.
    pub(crate) file_name: String,
    /// User-facing import timestamp string.
    pub(crate) imported_at: String,
}

impl ImportContext {
    /// Builds import context for one source path and already-formatted timestamp.
    pub(crate) fn new(path: &Path, imported_at: String) -> Self {
        Self {
            file_name: path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("unknown")
                .to_string(),
            imported_at,
        }
    }
}

/// Detects the supported Cognos import type from a file extension.
pub(crate) fn source_kind_for_path(path: &Path) -> Option<ImportSourceKind> {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("iqd") => Some(ImportSourceKind::Iqd),
        Some("imr") => Some(ImportSourceKind::Imr),
        _ => None,
    }
}

/// Imports one supported Cognos report file into an Akhsia report draft.
pub(crate) fn import_cognos_report_from_path(
    path: &Path,
    imported_at: String,
) -> Result<ImportedReportDraft, String> {
    let context = ImportContext::new(path, imported_at);
    match source_kind_for_path(path) {
        Some(ImportSourceKind::Iqd) => iqd::import_iqd_from_path(path, &context),
        Some(ImportSourceKind::Imr) => imr::import_imr_from_path(path, &context),
        None => Err(format!(
            "Unsupported import file type for {}. Choose an .imr or .iqd file.",
            path.display()
        )),
    }
}

/// Imports one Cognos report while converting unexpected parser panics into errors.
pub(crate) fn safely_import_cognos_report_from_path(
    path: &Path,
    imported_at: String,
) -> Result<ImportedReportDraft, String> {
    let file_name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("unknown")
        .to_string();
    catch_import_panic(&file_name, || {
        import_cognos_report_from_path(path, imported_at)
    })
}

/// Runs an importer and formats normal errors and panic payloads for the UI.
fn catch_import_panic<T>(
    file_name: &str,
    importer: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    match catch_unwind(AssertUnwindSafe(importer)) {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(format!("Error importing {file_name}: {error}")),
        Err(payload) => Err(format!(
            "Error importing {file_name}: {}",
            panic_payload_message(payload.as_ref())
        )),
    }
}

/// Converts common panic payload shapes into a stable user-facing message.
fn panic_payload_message(payload: &(dyn Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else if let Some(message) = payload.downcast_ref::<&'static str>() {
        (*message).to_string()
    } else {
        String::from("unexpected importer failure")
    }
}

/// Formats the standard description for imported Cognos reports.
pub(crate) fn imported_description(context: &ImportContext) -> String {
    format!(
        "Imported from {}\n{}",
        context.file_name, context.imported_at
    )
}

/// Builds a safe SQL placeholder when no usable SQL could be extracted.
pub(crate) fn placeholder_sql_for_missing_query(context: &ImportContext) -> String {
    format!(
        "select 'Unable to import SQL from {}' as warning_text",
        context.file_name.replace('\'', "''")
    )
}

/// Formats import metadata and warnings as SQL line comments.
pub(crate) fn format_import_sql(
    context: &ImportContext,
    source_kind: ImportSourceKind,
    warnings: &[ImportWarning],
    catalog_entries: &[String],
    prompts: &[ImportedPrompt],
    sql_body: &str,
) -> String {
    let mut lines = vec![
        format!("-- Imported from: {}", context.file_name),
        format!("-- Imported at: {}", context.imported_at),
        format!("-- Source type: {}", source_kind.label()),
    ];

    if !warnings.is_empty() {
        lines.push(String::from("-- Import warnings:"));
        for warning in warnings {
            lines.push(format!("-- - {}", warning_text(warning)));
        }
    }

    if !catalog_entries.is_empty() {
        lines.push(String::from("--"));
        lines.push(String::from("-- Catalog entries:"));
        for entry in catalog_entries {
            lines.push(format!("-- - {entry}"));
        }
    }

    if !prompts.is_empty() {
        lines.push(String::from("--"));
        lines.push(String::from("-- Prompts:"));
        for (index, prompt) in prompts.iter().enumerate() {
            if index > 0 {
                lines.push(String::from("--"));
            }
            lines.push(format!("-- - Name: {}", prompt.name));
            lines.push(format!("--   Label: {}", prompt.label));
            lines.push(format!("--   Type: {}", prompt.prompt_type));
            if let Some(database_type) = &prompt.database_type {
                lines.push(format!("--   Database type: {database_type}"));
            }
            if let Some(source_kind) = &prompt.source_kind {
                lines.push(format!("--   Source: {source_kind}"));
            }
            if let Some(source_path) = &prompt.source_path {
                lines.push(format!("--   Source path: {source_path}"));
            }
            if let Some(sort_order) = &prompt.sort_order {
                lines.push(format!("--   Sort order: {sort_order}"));
            }
            if let Some(value) = &prompt.value {
                lines.push(format!("--   Default value: {value}"));
            }
            if let Some(sql_token) = &prompt.sql_token {
                lines.push(format!("--   SQL token: {sql_token}"));
            }
            if let Some(import_warning) = &prompt.import_warning {
                lines.push(format!("--   Import warning: {import_warning}"));
            }
        }
    }

    lines.push(String::new());
    lines.push(sql_body.trim().to_string());
    lines.join("\n")
}

/// Returns the display text for one import warning.
pub(crate) fn warning_text(warning: &ImportWarning) -> String {
    match warning {
        ImportWarning::NoUsableSql => String::from("Unable to import usable SQL from this report."),
        ImportWarning::CatalogEntriesDetected => {
            String::from("Cognos catalog entries were detected and included as SQL comments.")
        }
        ImportWarning::PromptsDetected => {
            String::from("Cognos prompts were detected and converted where possible.")
        }
        ImportWarning::UnsupportedPromptsDetected => {
            String::from("Some Cognos prompts could not be converted into Akhsia prompts.")
        }
    }
}

/// Returns the default Akhsia title for an imported source path.
pub(crate) fn fallback_title_from_path(path: &Path) -> String {
    path.file_stem()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("Imported Report")
        .to_string()
}

/// Stores data needed by the GTK confirmation step.
#[derive(Clone, Debug)]
pub(crate) struct PendingImport {
    /// Source path selected by the user.
    pub(crate) source_path: PathBuf,
    /// Imported report draft produced by the pure parser.
    pub(crate) draft: ImportedReportDraft,
}

#[cfg(test)]
mod tests {
    use super::catch_import_panic;

    #[test]
    fn safe_import_wrapper_formats_regular_import_errors() {
        /*
         * The GTK import callback displays whatever error string the importer
         * returns. Prefixing the selected file name keeps unsupported or
         * unreadable source files actionable for the user.
         */
        let error = catch_import_panic("Broken.imr", || {
            Err::<(), _>(String::from("unable to read Contents stream"))
        })
        .expect_err("The wrapper should preserve regular importer errors.");

        assert_eq!(
            error,
            "Error importing Broken.imr: unable to read Contents stream"
        );
    }

    #[test]
    fn safe_import_wrapper_converts_panics_to_errors() {
        /*
         * Parser bugs must not unwind through GTK signal trampolines. That
         * path aborts the process, so every import UI entry point should call
         * through this wrapper before showing the confirmation dialog.
         */
        let error = catch_import_panic("Stress.imr", || -> Result<(), String> {
            panic!("synthetic parser panic")
        })
        .expect_err("The wrapper should convert panics into import errors.");

        assert_eq!(error, "Error importing Stress.imr: synthetic parser panic");
    }
}
