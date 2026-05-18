//! Cognos IQD import parser.

use std::fs;
use std::path::Path;

use super::{
    ImportContext, ImportSourceKind, ImportWarning, ImportedReportDraft, format_import_sql,
    imported_description, placeholder_sql_for_missing_query,
};

/// Stores raw fields parsed from a Cognos IQD text file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct IqdDocument {
    /// Database name from the IQD header.
    pub(crate) database: Option<String>,
    /// Datasource path/name from the IQD header.
    pub(crate) datasource_name: Option<String>,
    /// Query title from the IQD header.
    pub(crate) title: Option<String>,
    /// SQL body captured between BEGIN SQL and END SQL.
    pub(crate) sql: Option<String>,
    /// Output column labels listed by the IQD file.
    pub(crate) columns: Vec<String>,
}

/// Imports one IQD file from disk.
pub(crate) fn import_iqd_from_path(
    path: &Path,
    context: &ImportContext,
) -> Result<ImportedReportDraft, String> {
    let bytes = fs::read(path)
        .map_err(|error| format!("Unable to read IQD file {}: {error}", path.display()))?;
    let text = decode_latin1(&bytes);
    Ok(import_iqd_text(&text, context))
}

/// Imports one IQD document from text into an Akhsia report draft.
pub(crate) fn import_iqd_text(text: &str, context: &ImportContext) -> ImportedReportDraft {
    let document = parse_iqd_text(text);
    let mut warnings = Vec::new();
    let sql_body = match document
        .sql
        .as_deref()
        .map(str::trim)
        .filter(|sql| !sql.is_empty())
    {
        Some(sql) if classify_iqd_sql(sql).is_usable() => sql.to_string(),
        Some(_) | None => {
            warnings.push(ImportWarning::NoUsableSql);
            placeholder_sql_for_missing_query(context)
        }
    };

    let sql = format_import_sql(
        context,
        ImportSourceKind::Iqd,
        &warnings,
        &[],
        &[],
        &sql_body,
    );

    ImportedReportDraft {
        title: document.title.filter(|title| !title.trim().is_empty()),
        description: imported_description(context),
        sql,
        source_kind: ImportSourceKind::Iqd,
        warnings,
        catalog_entries: Vec::new(),
        prompts: Vec::new(),
        converted_prompts: Vec::new(),
    }
}

/// Parses one line-oriented Cognos IQD text file.
pub(crate) fn parse_iqd_text(text: &str) -> IqdDocument {
    let mut document = IqdDocument::default();
    let mut sql_lines = Vec::new();
    let mut in_sql = false;

    for raw_line in text.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line == "BEGIN SQL" {
            in_sql = true;
            continue;
        }
        if line == "END SQL" {
            in_sql = false;
            continue;
        }
        if in_sql {
            sql_lines.push(line.to_string());
            continue;
        }

        let Some((prefix, value)) = line.split_once(',') else {
            continue;
        };
        match prefix {
            "DATABASE" => document.database = non_empty(value),
            "DATASOURCENAME" => document.datasource_name = non_empty(value),
            "TITLE" => document.title = non_empty(value),
            "COLUMN" => {
                if let Some((_ordinal, column_name)) = value.split_once(',') {
                    if let Some(column_name) = non_empty(column_name) {
                        document.columns.push(column_name);
                    }
                }
            }
            _ => {}
        }
    }

    let sql = sql_lines.join("\n").trim().to_string();
    document.sql = (!sql.is_empty()).then_some(sql);
    document
}

/// Classifies whether an IQD SQL block is usable enough to seed a report.
fn classify_iqd_sql(sql_text: &str) -> IqdSqlQuality {
    let stripped = sql_text.trim();
    if stripped.is_empty() {
        return IqdSqlQuality::Missing;
    }
    if stripped.eq_ignore_ascii_case("not available.") {
        return IqdSqlQuality::NotAvailable;
    }
    let lowered = stripped.to_ascii_lowercase();
    if lowered.starts_with("select from qss.") {
        return IqdSqlQuality::QssWrapper;
    }
    if contains_sql_signal(stripped) {
        return IqdSqlQuality::Usable;
    }
    IqdSqlQuality::Degraded
}

/// Describes how useful an IQD SQL block is for import.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IqdSqlQuality {
    /// SQL block was absent.
    Missing,
    /// IQD explicitly reported unavailable SQL.
    NotAvailable,
    /// IQD contains a Cognos QSS wrapper instead of executable SQL.
    QssWrapper,
    /// SQL-like text is present.
    Usable,
    /// Text exists but does not look like SQL.
    Degraded,
}

impl IqdSqlQuality {
    /// Returns whether this quality can seed a report query.
    fn is_usable(self) -> bool {
        self == Self::Usable
    }
}

/// Returns whether text has the minimum shape of a select query.
fn contains_sql_signal(sql_text: &str) -> bool {
    let lowered = sql_text.to_ascii_lowercase();
    lowered.contains("select") && lowered.contains("from")
}

/// Converts a possibly empty CSV-ish field into an owned string.
fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Decodes bytes using the single-byte Latin-1 mapping used by the Python importer.
fn decode_latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| char::from(*byte)).collect()
}

#[cfg(test)]
mod tests {
    use super::{ImportContext, ImportWarning, import_iqd_text, parse_iqd_text};

    /// Builds stable import context for parser tests.
    fn test_context() -> ImportContext {
        ImportContext {
            file_name: String::from("Sample.iqd"),
            imported_at: String::from("2026-05-14 4:25 PM"),
        }
    }

    #[test]
    fn parses_iqd_metadata_and_sql_block() {
        /*
         * IQD files are line-oriented exports. This test verifies that metadata,
         * output columns, and SQL are read without relying on any GTK or file IO.
         */
        let document = parse_iqd_text(
            "COGNOS QUERY\nDATABASE,Exceed\nTITLE,My Report\nBEGIN SQL\nselect *\nfrom users\nEND SQL\nCOLUMN,0,id\n",
        );

        assert_eq!(document.database.as_deref(), Some("Exceed"));
        assert_eq!(document.title.as_deref(), Some("My Report"));
        assert_eq!(document.sql.as_deref(), Some("select *\nfrom users"));
        assert_eq!(document.columns, vec![String::from("id")]);
    }

    #[test]
    fn imports_iqd_with_comment_header() {
        /*
         * The import draft should be ready for the query editor: the SQL body is
         * preserved and the metadata comments explain where the SQL came from.
         */
        let draft = import_iqd_text(
            "TITLE,My Report\nBEGIN SQL\nselect * from users\nEND SQL\n",
            &test_context(),
        );

        assert_eq!(draft.title.as_deref(), Some("My Report"));
        assert!(draft.sql.contains("-- Imported from: Sample.iqd"));
        assert!(draft.sql.contains("select * from users"));
        assert!(draft.warnings.is_empty());
    }

    #[test]
    fn imports_iqd_without_sql_as_placeholder() {
        /*
         * A malformed or incomplete IQD should still produce a draft the user
         * can review, but it must clearly warn that no usable SQL was found.
         */
        let draft = import_iqd_text(
            "TITLE,No SQL\nBEGIN SQL\nNot available.\nEND SQL\n",
            &test_context(),
        );

        assert_eq!(draft.warnings, vec![ImportWarning::NoUsableSql]);
        assert!(
            draft
                .sql
                .contains("select 'Unable to import SQL from Sample.iqd' as warning_text")
        );
    }
}
