//! Cognos IMR import parser.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use super::{ImportContext, ImportedPrompt, ImportedReportDraft};

mod catalog;
mod common;
mod kind;
mod prompts;
mod report;
mod sql;

const STREAMS_TO_SCAN: [&str; 4] = ["Contents", "ReportHeader", "SnapshotData", "SnapshotHeader"];

/// Stores the extracted stream text and bytes needed by the IMR parser.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ImrStreams {
    /// Printable strings extracted from the Contents stream.
    pub(crate) contents_text: String,
    /// Raw bytes extracted from the Contents stream.
    pub(crate) contents_bytes: Vec<u8>,
    /// Printable strings extracted from the ReportHeader stream.
    pub(crate) report_header_text: String,
    /// Printable strings extracted from the SnapshotData stream.
    pub(crate) snapshot_text: String,
}

/// Stores structured fields extracted from an IMR report.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ImrDocument {
    /// Best report title found in the contents stream.
    pub(crate) title: Option<String>,
    /// Catalog path extracted from the report header.
    pub(crate) catalog_path: Option<String>,
    /// Original report path extracted from the report header.
    pub(crate) original_report_path: Option<String>,
    /// Raw SQL blocks found from printable stream text.
    pub(crate) sql_blocks: Vec<String>,
    /// SQL blocks rebuilt from bytes with prompt placeholders.
    pub(crate) normalized_sql_blocks: Vec<String>,
    /// Catalog entries used when no SQL is embedded.
    pub(crate) catalog_entries: Vec<String>,
    /// Prompt definitions extracted from the report.
    pub(crate) prompts: Vec<ImportedPrompt>,
}

/// Imports one IMR file from disk.
pub(crate) fn import_imr_from_path(
    path: &Path,
    context: &ImportContext,
) -> Result<ImportedReportDraft, String> {
    let streams = read_imr_streams(path)?;
    Ok(import_imr_streams(&streams, context))
}

/// Imports already-extracted IMR streams into an Akhsia report draft.
pub(crate) fn import_imr_streams(
    streams: &ImrStreams,
    context: &ImportContext,
) -> ImportedReportDraft {
    let document = parse_imr_streams(streams);
    report::build_import_draft(document, context)
}

/// Parses text and bytes extracted from the supported IMR streams.
pub(crate) fn parse_imr_streams(streams: &ImrStreams) -> ImrDocument {
    let mut document = ImrDocument {
        title: kind::find_report_title(&streams.contents_text),
        ..ImrDocument::default()
    };

    kind::parse_report_header(&mut document, &streams.report_header_text);
    document.sql_blocks = sql::find_sql_blocks(&streams.contents_text);
    let sql_regions = sql::locate_sql_regions(&document.sql_blocks, &streams.contents_bytes);
    document.prompts = prompts::find_prompts(&streams.contents_text, &streams.contents_bytes);
    prompts::assign_prompt_slots(&mut document.prompts, &sql_regions);
    document.normalized_sql_blocks = sql::normalize_sql_blocks(&document.prompts, &sql_regions);

    if kind::determine_report_kind(&document) == kind::ImrReportKind::CatalogEntries {
        document.catalog_entries = catalog::find_catalog_entries(&streams.contents_text);
    }

    document
}

/// Reads the supported OLE streams from an IMR compound document.
fn read_imr_streams(path: &Path) -> Result<ImrStreams, String> {
    let mut compound = cfb::open(path)
        .map_err(|error| format!("Unable to open IMR file {}: {error}", path.display()))?;

    let contents_bytes = read_stream_bytes(&mut compound, "Contents").unwrap_or_default();
    let contents_text = common::printable_strings(&contents_bytes, 3).join("\n");
    let report_header_text = read_stream_bytes(&mut compound, "ReportHeader")
        .map(|bytes| common::printable_strings(&bytes, 3).join("\n"))
        .unwrap_or_default();
    let snapshot_text = read_stream_bytes(&mut compound, "SnapshotData")
        .map(|bytes| common::printable_strings(&bytes, 3).join("\n"))
        .unwrap_or_default();

    /*
     * Touch all known streams so future parser work can add fields without
     * changing the OLE access path. Missing streams are normal in older files.
     */
    for stream_name in STREAMS_TO_SCAN {
        let _ = compound.open_stream(stream_name);
    }

    Ok(ImrStreams {
        contents_text,
        contents_bytes,
        report_header_text,
        snapshot_text,
    })
}

/// Reads one named stream from an open IMR compound file.
fn read_stream_bytes(
    compound: &mut cfb::CompoundFile<File>,
    stream_name: &str,
) -> Result<Vec<u8>, String> {
    let mut stream = compound
        .open_stream(stream_name)
        .map_err(|error| format!("Unable to open IMR stream {stream_name}: {error}"))?;
    let mut bytes = Vec::new();
    stream
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Unable to read IMR stream {stream_name}: {error}"))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        ImportContext, ImrStreams, import_imr_from_path, import_imr_streams, parse_imr_streams,
    };
    use crate::import::ImportWarning;
    use crate::import::imr::prompts::infer_prompt_type;

    /// Builds stable import context for parser tests.
    fn test_context() -> ImportContext {
        ImportContext {
            file_name: String::from("Sample.imr"),
            imported_at: String::from("2026-05-14 4:25 PM"),
        }
    }

    #[test]
    fn imports_imr_with_embedded_sql() {
        /*
         * IMR reports can store readable SQL directly in the Contents stream.
         * The import should preserve that SQL and add the standard header.
         */
        let streams = ImrStreams {
            contents_text: String::from("Title\nInventory Report\nselect id\nfrom users\n"),
            contents_bytes: b"Title\0Inventory Report\0select id\nfrom users\nAtFormObj".to_vec(),
            ..ImrStreams::default()
        };
        let draft = import_imr_streams(&streams, &test_context());

        assert_eq!(draft.title.as_deref(), Some("Inventory Report"));
        assert!(draft.sql.contains("-- Source type: Cognos Impromptu IMR"));
        assert!(draft.sql.contains("select id\nfrom users"));
        assert!(draft.warnings.is_empty());
    }

    #[test]
    fn imports_imr_catalog_entries_when_sql_is_missing() {
        /*
         * Catalog-backed reports may not expose SQL at all. The importer should
         * still create a useful placeholder report with catalog paths in
         * comments so the user can rebuild the query manually.
         */
        let streams = ImrStreams {
            contents_text: String::from("\\INTERNAL USE ONLY\\Inventory\\Iprod\\Prod Id\n"),
            ..ImrStreams::default()
        };
        let draft = import_imr_streams(&streams, &test_context());

        assert!(draft.warnings.contains(&ImportWarning::NoUsableSql));
        assert!(
            draft
                .warnings
                .contains(&ImportWarning::CatalogEntriesDetected)
        );
        assert!(
            draft
                .sql
                .contains("-- - \\INTERNAL USE ONLY\\Inventory\\Iprod\\Prod Id")
        );
        assert!(
            draft
                .sql
                .contains("select 'Unable to import SQL from Sample.imr' as warning_text")
        );
    }

    #[test]
    fn parses_imr_prompt_text_for_comments() {
        /*
         * Prompt support is not implemented in Akhsia yet, but imports should
         * expose prompt metadata as comments so the user knows what must be
         * manually replaced in the SQL.
         */
        let streams = ImrStreams {
            contents_text: String::from(
                "AtTypeInPrompt\nWHSE_ID\nEnter warehouse ID\n5\nselect id\nfrom users\n",
            ),
            contents_bytes: b"select id\nfrom users\nAtFormObj".to_vec(),
            ..ImrStreams::default()
        };
        let document = parse_imr_streams(&streams);

        assert_eq!(document.prompts.len(), 1);
        assert_eq!(document.prompts[0].name, "WHSE_ID");
        assert_eq!(document.prompts[0].value.as_deref(), Some("5"));
    }

    #[test]
    fn parses_compact_type_in_prompt_records_from_bytes() {
        /*
         * Cognos often stores prompt labels as length-prefixed strings that
         * look like punctuation when viewed through `strings`. This test uses
         * the same compact shape seen in Catchweight Order Details so a future
         * cleanup does not accidentally revert to line-based parsing.
         */
        let streams = ImrStreams {
            contents_bytes: prompt_bytes(&[
                (
                    "order",
                    "Order Number (optional, 0 for all orders)",
                    Some("0"),
                ),
                ("product", "Product Number (optional, blank for all)", None),
                ("assignment", "Assignment (optional, 0 for all)", Some("0")),
                ("route", "Route (0 for all)", Some("0")),
                ("associate", "Associate (0 for all)", Some("0")),
            ]),
            ..ImrStreams::default()
        };
        let document = parse_imr_streams(&streams);
        let names: Vec<_> = document
            .prompts
            .iter()
            .map(|prompt| prompt.name.as_str())
            .collect();

        assert_eq!(
            names,
            vec!["order", "product", "assignment", "route", "associate"],
            "The importer should recover every compact prompt record instead of only the first easy name/label pair."
        );
        assert_eq!(document.prompts[0].prompt_type, "number");
        assert_eq!(document.prompts[1].prompt_type, "string");
    }

    #[test]
    fn stops_byte_prompt_scan_before_sql_projection_text() {
        /*
         * Scheduled Appointments exposed a failure mode where prompt parsing
         * continued into the SELECT list and invented prompts named after SQL
         * columns. The parser must treat SQL as a hard boundary even when
         * later SQL lines look like plausible name/label pairs.
         */
        let mut contents_bytes = prompt_bytes(&[
            ("start_time", "Start Time", Some("2017-03-21 18:00:00.000")),
            ("Start Day", "Start Day", Some("2018-01-01 16:00:00")),
            ("end_day", "End Day", Some("2018-01-02 08:00:00")),
        ]);
        contents_bytes.extend_from_slice(
            b"\nSELECT\n    ivend.vend_name,\n    sum(ipod.qty_ord / ipod.unit_ship_cse) as qty_ord\nFROM iapt\n",
        );

        let streams = ImrStreams {
            contents_bytes,
            ..ImrStreams::default()
        };
        let document = parse_imr_streams(&streams);
        let names: Vec<_> = document
            .prompts
            .iter()
            .map(|prompt| prompt.name.as_str())
            .collect();

        assert_eq!(
            names,
            vec!["start_time", "Start Day", "end_day"],
            "SQL projection lines should never be interpreted as additional prompt records."
        );
        assert_eq!(document.prompts[0].prompt_type, "datetime");
        assert_eq!(
            document.prompts[0].value.as_deref(),
            Some("2017-03-21 18:00:00.000")
        );
    }

    #[test]
    fn parses_catalog_picklist_prompt_records_from_bytes() {
        /*
         * Allocation reports can define catalog picklist prompts between
         * type-in prompts and SQL. The current prompt model does not yet store
         * catalog-column details, but the prompt name and label still need to
         * be preserved so the import comments explain what Cognos found.
         */
        let mut contents_bytes = prompt_bytes(&[
            ("start_date", "Beginning Date", Some("4/20/2016")),
            ("end_date", "Ending Date", Some("1/1/2099")),
        ]);
        contents_bytes.extend_from_slice(b"AtCatalogPickListPrompt");
        append_prompt_record(
            &mut contents_bytes,
            "change_only",
            "Show Changes Only?",
            None,
            0x03,
            0x1a,
            0x21,
        );
        append_prompt_record(
            &mut contents_bytes,
            "order",
            "Order (optional, 0 for all)",
            Some("0"),
            0x02,
            0x1a,
            0x26,
        );
        contents_bytes.extend_from_slice(b"\nSELECT * FROM sp_alloc_log\n");

        let streams = ImrStreams {
            contents_bytes,
            ..ImrStreams::default()
        };
        let document = parse_imr_streams(&streams);
        let names: Vec<_> = document
            .prompts
            .iter()
            .map(|prompt| prompt.name.as_str())
            .collect();

        assert_eq!(
            names,
            vec!["start_date", "end_date", "change_only", "order"],
            "Prompt scanning should collect type-in and catalog picklist records without producing duplicates."
        );
        assert_eq!(document.prompts[0].value.as_deref(), Some("4/20/2016"));
        assert_eq!(document.prompts[0].prompt_type, "date");
    }

    #[test]
    fn prompt_type_inference_ignores_user_entered_name_and_label_text() {
        /*
         * Cognos prompt variable names and descriptions are free-form user
         * text. A user can name a string prompt "start_date" or write "number"
         * in the prompt message, so Akhsia must not treat either field as a
         * reliable data-type source.
         */
        assert_eq!(
            infer_prompt_type(None, None),
            "unknown",
            "Missing Cognos type bytes and missing default values should not be guessed from prompt text."
        );

        /*
         * Numeric default values are still data values, not descriptions. This
         * check guards the allowed fallback path while keeping free-form text
         * out of the decision.
         */
        assert_eq!(
            infer_prompt_type(Some("0"), None),
            "number",
            "Numeric default prompt values should still identify number prompts."
        );
    }

    #[test]
    fn compact_prompt_line_parser_handles_date_names() {
        let streams = ImrStreams {
            contents_text: String::from(
                "AtTypeInPrompt\ndate5Date prompt.  default value formatted as \"YYYY-MM-DD\"\n2026-05-15\n",
            ),
            ..ImrStreams::default()
        };
        let document = parse_imr_streams(&streams);

        assert_eq!(document.prompts.len(), 1);
        assert_eq!(document.prompts[0].name, "date");
        assert_eq!(document.prompts[0].value.as_deref(), Some("2026-05-15"));
    }

    #[test]
    fn imports_prompt_stress_report_without_panicking() {
        /*
         * `testing_report.imr` was created to exercise unusual Cognos prompt
         * types and previously exposed a parser panic from an invalid byte
         * slice. Importing an unknown prompt shape may produce incomplete
         * metadata, but it must never abort the GTK callback.
         */
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Impromptu/testing_report.imr");
        if !path.exists() {
            return;
        }

        let draft = import_imr_from_path(&path, &test_context())
            .expect("Prompt stress report should import without parser panics.");

        assert!(
            !draft.sql.trim().is_empty(),
            "The stress report import should return either extracted SQL or a safe placeholder query."
        );
        assert!(
            draft.sql.contains("-- - Name: file_picklist_string_asc\n--   Label: File picklist prompt\n--   Type: string"),
            "String prompt data types should be read from Cognos prompt config bytes, not prompt text."
        );
        assert!(
            draft.sql.contains("-- - Name: file_picklist_time\n--   Label: File picklist time ascending\n--   Type: time"),
            "Time prompts should not be collapsed into date-time prompts when Cognos record bytes identify the type."
        );
        assert!(
            draft.sql.contains("-- - Name: file_picklist_\n--   Label: File picklist interval ascending\n--   Type: interval"),
            "Interval prompts should be preserved as a distinct prompt type when Cognos record bytes identify the type."
        );
        assert!(
            draft.sql.contains("-- - Name: catalog_picklist_string\n--   Label: Catalog picklist, assignment type, ascending\n--   Type: string"),
            "Catalog picklist prompt types should come from the prompt record, not catalog path text."
        );
        assert!(
            !draft.sql.contains("-- - Name: \\Warehouse\\Warehouse ID"),
            "Catalog paths should be retained as metadata later, but should not become standalone prompts."
        );
    }

    #[test]
    fn imports_agent_prompt_stress_report_compact_prompts() {
        /*
         * `.agent/testing_report.imr` documents the prompt cases we are
         * reverse-engineering from Cognos. Several prompt definitions are
         * stored as compact `name<length-byte>label` printable strings, and a
         * previous parser pass mixed labels and names into a bogus prompt.
         */
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".agent/testing_report.imr");
        if !path.exists() {
            return;
        }

        let draft = import_imr_from_path(&path, &test_context())
            .expect("Agent prompt stress report should import without parser panics.");

        for expected_name in [
            "string_char_256",
            "string_char_75",
            "string_varchar_4096",
            "string_varchar_2013",
            "string_long_varchar_65535",
            "string_long_varchar_12345",
            "date",
            "time",
            "date_time",
            "interval",
            "file_picklist_string_source",
        ] {
            assert!(
                draft.sql.contains(&format!("-- - Name: {expected_name}")),
                "The importer should include compact prompt `{expected_name}` from the stress report."
            );
        }

        assert!(
            !draft.sql.contains("-- - Name: Number prompt for quad"),
            "Prompt fallback parsing should not create mixed name/label prompts from adjacent printable strings."
        );
        assert!(
            draft
                .sql
                .contains("--   Source path: P:\\tmp\\Catchweight Order Details"),
            "File picklist comments should include the absolute source file path when Cognos stores it."
        );
        assert!(
            draft.sql.contains(
                "--   Source path: \\Assignments\\Assignment Information\\Assignment Type"
            ),
            "Catalog picklist comments should include the full catalog path when Cognos stores it."
        );
    }

    /// Builds an IMR Contents byte slice with an AtTypeInPrompt section.
    fn prompt_bytes(records: &[(&str, &str, Option<&str>)]) -> Vec<u8> {
        let mut bytes = b"AtTypeInPrompt".to_vec();
        for (index, (name, label, value)) in records.iter().enumerate() {
            append_prompt_record(
                &mut bytes,
                name,
                label,
                *value,
                test_prompt_type_code(label, *value),
                0x1a,
                0x1c + (index as u8 * 2),
            );
        }
        bytes
    }

    /// Appends one minimal length-prefixed Cognos prompt record.
    fn append_prompt_record(
        bytes: &mut Vec<u8>,
        name: &str,
        label: &str,
        value: Option<&str>,
        type_code: u8,
        group: u8,
        slot: u8,
    ) {
        push_length_prefixed(bytes, name);
        push_length_prefixed(bytes, label);
        bytes.extend_from_slice(&[0x00, type_code, 0x00, 0x01, 0x00, 0x00, 0x01]);
        bytes.extend_from_slice(b"\0\0\0\x01\0\0\0");
        if let Some(value) = value {
            push_length_prefixed(bytes, value);
        }
        bytes.extend_from_slice(&[group, 0x80, slot, 0x80]);
    }

    /// Returns the Cognos type code needed by synthetic prompt records.
    fn test_prompt_type_code(label: &str, value: Option<&str>) -> u8 {
        if value.is_some_and(|value| value.contains(' ') && value.contains(':')) {
            0x06
        } else if value.is_some_and(|value| value.contains('/') || value.contains('-')) {
            0x04
        } else if value.is_none() && label.to_ascii_lowercase().contains("blank") {
            0x03
        } else if value
            .is_some_and(|value| value.chars().all(|character| character.is_ascii_digit()))
            || label.to_ascii_lowercase().contains("number")
        {
            0x02
        } else {
            0x03
        }
    }

    /// Appends one Pascal-style ASCII string to test bytes.
    fn push_length_prefixed(bytes: &mut Vec<u8>, value: &str) {
        bytes.push(value.len() as u8);
        bytes.extend_from_slice(value.as_bytes());
    }
}
