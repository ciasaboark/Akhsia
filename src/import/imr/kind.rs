//! Cognos IMR report-kind and metadata detection.

use crate::import::imr::ImrDocument;
use crate::import::imr::common::{TITLE_STOP_WORDS, contains_sql_signal};

/// Describes whether an IMR report appears to be SQL-backed or catalog-backed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ImrReportKind {
    /// The report has embedded SQL that can become the Akhsia query.
    EmbeddedSql,
    /// The report appears to be built from catalog entries without embedded SQL.
    CatalogEntries,
}

/// Determines which import path should be used for the parsed IMR document.
pub(super) fn determine_report_kind(document: &ImrDocument) -> ImrReportKind {
    let has_sql = document
        .normalized_sql_blocks
        .iter()
        .chain(document.sql_blocks.iter())
        .any(|sql| contains_sql_signal(sql));
    if has_sql {
        ImrReportKind::EmbeddedSql
    } else {
        ImrReportKind::CatalogEntries
    }
}

/// Extracts the catalog and original report path from ReportHeader text.
pub(super) fn parse_report_header(document: &mut ImrDocument, header_text: &str) {
    for line in header_text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let lowered = line.to_ascii_lowercase();
        if lowered.ends_with(".cat") {
            document.catalog_path = Some(line.to_string());
        } else if lowered.ends_with(".imrg") {
            document.original_report_path = Some(line.to_string());
        }
    }
}

/// Finds the best report title from the printable Contents text.
pub(super) fn find_report_title(contents_text: &str) -> Option<String> {
    let lines: Vec<_> = contents_text.lines().map(str::trim).collect();
    for (index, line) in lines.iter().enumerate() {
        if *line != "Title" {
            continue;
        }
        for candidate in lines.iter().skip(index + 1).take(5) {
            if !candidate.is_empty()
                && !TITLE_STOP_WORDS.contains(candidate)
                && !candidate.starts_with("At")
            {
                return Some(candidate.trim_start_matches('&').trim().to_string());
            }
        }
    }
    None
}
