//! Converts parsed IMR data into an Akhsia report draft.

use crate::import::imr::ImrDocument;
use crate::import::imr::common::contains_sql_signal;
use crate::import::{
    ImportContext, ImportSourceKind, ImportWarning, ImportedReportDraft, convert_imported_prompts,
    format_import_sql, imported_description, placeholder_sql_for_missing_query,
};

/// Builds an Akhsia report draft from parsed Cognos IMR document fields.
pub(super) fn build_import_draft(
    document: ImrDocument,
    context: &ImportContext,
) -> ImportedReportDraft {
    let mut warnings = Vec::new();

    if !document.catalog_entries.is_empty() {
        warnings.push(ImportWarning::CatalogEntriesDetected);
    }
    if !document.prompts.is_empty() {
        warnings.push(ImportWarning::PromptsDetected);
    }
    let converted_prompts = convert_imported_prompts(&document.prompts);
    if converted_prompts
        .annotated_imported_prompts
        .iter()
        .any(|prompt| prompt.import_warning.is_some())
    {
        warnings.push(ImportWarning::UnsupportedPromptsDetected);
    }

    let sql_body = document
        .normalized_sql_blocks
        .first()
        .or_else(|| document.sql_blocks.first())
        .map(String::as_str)
        .filter(|sql| contains_sql_signal(sql))
        .map(str::to_string);

    let sql_body = match sql_body {
        Some(sql) => sql,
        None => {
            warnings.insert(0, ImportWarning::NoUsableSql);
            placeholder_sql_for_missing_query(context)
        }
    };

    let sql = format_import_sql(
        context,
        ImportSourceKind::Imr,
        &warnings,
        &document.catalog_entries,
        &converted_prompts.annotated_imported_prompts,
        &sql_body,
    );

    ImportedReportDraft {
        title: document.title,
        description: imported_description(context),
        sql,
        source_kind: ImportSourceKind::Imr,
        warnings,
        catalog_entries: document.catalog_entries,
        prompts: converted_prompts.annotated_imported_prompts,
        converted_prompts: converted_prompts.prompts,
    }
}
