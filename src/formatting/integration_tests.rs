//! Tests that every path which shows or writes a cell uses the same formatting, and that the
//! column types are settled once, when a result is complete.

use super::*;
use crate::app_settings::NullDisplayMode;
use crate::state::{
    ClipboardCopyJob, CopyKind, QueryResult, QueryTableColumnV1, ReportSelection, ResultCell, ResultColumn, ResultRow,
};
use crate::ui::workspace::page_layout::common::column_text::{body_cell_text, column_formatter};
use crate::ui::workspace::table::CellFormats;

type Grid = Vec<Vec<String>>;

/// A result with one column of every kind of value; only `id` has a type from the database.
fn fixture() -> QueryResult {
    let names = ["id", "name", "price", "ordered", "shipped", "took", "active", "code", "note"];
    let mut columns: Vec<ResultColumn> = names.iter().map(|name| ResultColumn::new(name.to_string(), None)).collect();
    columns[0].kind = DataKind::Number;
    let row = |cells: [Option<&str>; 9]| ResultRow {
        values: cells.iter().map(|cell| cell.map_or_else(ResultCell::null, |text| ResultCell::value(text.to_string()))).collect(),
    };
    QueryResult {
        columns,
        rows: vec![
            row([Some("1"), Some("  widget  "), Some("1234.5"), Some("2024-03-05"), Some("2024-03-05 14:07:09+02:00"), Some("36:05:00"), Some("true"), Some("00123"), Some("first")]),
            row([Some("2"), Some("GADGET"), Some("99"), Some("2024-12-25"), Some("2024-12-25 08:00:00"), Some("00:45:10"), Some("false"), Some("00456"), None]),
            row([Some("3"), None, Some("-0.005"), Some("2023-01-02"), None, Some("1 day 02:03:04"), Some("true"), Some("07890"), Some("")]),
        ].into(),
        row_count: 3,
    }
}

/// Application formats that change the look of every kind of value, and blank out nulls.
fn app_formats() -> FormatSettings {
    FormatSettings {
        numbers: NumberFormat { mode: NumberMode::Number, template: "#,##0.00".into(), currency: "USD".into(), ..NumberFormat::default() },
        dates: TemporalFormat::Preset { pattern: "MMM D, YYYY".into() },
        date_times: TemporalFormat::Custom { pattern: "YYYY-MM-DD HH:mm Z".into() },
        durations: DurationFormat { mode: DurationMode::Preset, template: "hh:mm:ss".into(), ..DurationFormat::default() },
        booleans: BooleanFormat::YesNo,
        strings: StringFormat { case: StringCase::Title, trim: true },
        null_display: NullDisplayMode::Blank,
        ..FormatSettings::default()
    }
}

/// What Table Layout shows.
fn table_layout_grid(result: &QueryResult, settings: &FormatSettings) -> Grid {
    let formats = CellFormats::new(result, settings);
    result
        .rows
        .iter()
        .map(|row| row.values.iter().enumerate().map(|(column, cell)| formats.text(cell, column).into_owned()).collect())
        .collect()
}

/// What a Page Layout table shows, with `overrides` for the columns that have a local format.
fn page_grid(result: &QueryResult, settings: &FormatSettings, overrides: &[(usize, ColumnDataFormatV1)]) -> Grid {
    let columns: Vec<QueryTableColumnV1> = result
        .columns
        .iter()
        .enumerate()
        .map(|(index, info)| {
            let mut column = QueryTableColumnV1::field(format!("c{index}"), info.name.clone(), info.name.clone());
            column.last_seen_index = Some(index);
            if let Some((_, format)) = overrides.iter().find(|(column, _)| *column == index) {
                column.format = format.clone();
            }
            column
        })
        .collect();
    let formatters: Vec<ColumnFormatter> =
        columns.iter().enumerate().map(|(index, column)| column_formatter(settings, column, index, Some(result))).collect();
    result
        .rows
        .iter()
        .map(|row| columns.iter().enumerate().map(|(index, column)| body_cell_text(column, index, row, &formatters[index]).into_owned()).collect())
        .collect()
}

/// What copying every cell puts on the clipboard.
fn copied_grid(result: &QueryResult, kind: CopyKind, settings: &FormatSettings) -> Grid {
    let formatters = result.column_formatters(settings);
    let mut job = ClipboardCopyJob::new(result, &[ReportSelection::All], kind, &formatters).expect("something to copy");
    while !job.step(result, 1) {}
    job.finish().expect("text").split('\n').map(|line| line.split('\t').map(str::to_string).collect()).collect()
}

/// What an export writes, read back from the file.
fn exported_grid(name: &str, result: &QueryResult, settings: &FormatSettings, raw_values: bool) -> Grid {
    let path = std::env::temp_dir().join(format!("akhsia-integration-{name}-{}.csv", std::process::id()));
    let options = crate::export::CsvExportOptions { raw_values, ..crate::export::CsvExportOptions::default() };
    crate::export::csv::export_query_result_to_csv(&path, result, &options, settings).expect("the export is written");
    let mut reader = csv::ReaderBuilder::new().has_headers(true).from_path(&path).expect("the export reads back");
    let grid = reader.records().map(|record| record.expect("a row").iter().map(str::to_string).collect()).collect();
    let _ = std::fs::remove_file(&path);
    grid
}

#[test]
fn table_layout_pages_copy_and_export_show_the_same_text_for_the_same_settings() {
    let (result, settings) = (fixture(), app_formats());
    let expected: Grid = vec![
        vec!["1.00", "Widget", "1,234.50", "Mar 5, 2024", "2024-03-05 14:07 +02:00", "36:05:00", "Yes", "00123", "First"],
        vec!["2.00", "Gadget", "99.00", "Dec 25, 2024", "2024-12-25 08:00 ", "00:45:10", "No", "00456", ""],
        vec!["3.00", "", "-0.01", "Jan 2, 2023", "", "26:03:04", "Yes", "07890", ""],
    ]
    .into_iter()
    .map(|row| row.into_iter().map(str::to_string).collect())
    .collect();

    let table = table_layout_grid(&result, &settings);
    assert_eq!(table, expected, "Table Layout");
    assert_eq!(page_grid(&result, &settings, &[]), expected, "Page Layout");
    assert_eq!(copied_grid(&result, CopyKind::Plain, &settings), expected, "copy");
    assert_eq!(copied_grid(&result, CopyKind::WithFormatting, &settings), expected, "copy with formatting");
    assert_eq!(exported_grid("same-text", &result, &settings, false), expected, "export");
}

#[test]
fn a_local_override_changes_only_its_own_column_and_only_in_page_layout() {
    let (result, settings) = (fixture(), app_formats());
    let euro = ColumnDataFormatV1::Number {
        format: Some(NumberFormat { mode: NumberMode::Currency, template: "#.##0,00".into(), currency: "EUR".into(), ..NumberFormat::default() }),
    };
    let table = table_layout_grid(&result, &settings);
    let page = page_grid(&result, &settings, &[(2, euro)]);
    for (table_row, page_row) in table.iter().zip(&page) {
        for column in (0..table_row.len()).filter(|column| *column != 2) {
            assert_eq!(table_row[column], page_row[column], "column {column} has no override");
        }
    }
    assert_eq!(page[0][2], "1.234,50\u{a0}€");
    assert_eq!(table[0][2], "1,234.50", "Table Layout uses the application formats alone");
}

#[test]
fn raw_values_skip_every_format_in_copy_and_export() {
    let (result, settings) = (fixture(), app_formats());
    let raw_export = exported_grid("raw", &result, &settings, true);
    assert_eq!(raw_export[0], ["1", "  widget  ", "1234.5", "2024-03-05", "2024-03-05 14:07:09+02:00", "36:05:00", "true", "00123", "first"]);
    assert_eq!(raw_export[1][8], "NULL", "raw export keeps the original null text");
    let raw_copy = copied_grid(&result, CopyKind::RawValues, &settings);
    assert_eq!(raw_copy[2][2], "-0.005");
    assert_eq!(raw_copy[0][6], "true");
}

#[test]
fn a_type_reported_by_the_database_is_used_without_looking_at_the_values() {
    let settings = app_formats();
    let never_read = std::iter::from_fn(|| -> Option<&'static str> { panic!("the values were inspected") });
    let formatter = ColumnFormatter::resolve(&settings, None, DataKind::Number, never_read);
    assert_eq!(formatter.text(Some("5")), "5.00");
}

#[test]
fn finishing_a_result_settles_the_unknown_column_types_once() {
    let result = fixture();
    let settings = app_formats();
    let before = table_layout_grid(&result, &settings);
    let kinds_before: Vec<DataKind> = result.columns.iter().map(|column| column.kind).collect();
    assert_eq!(kinds_before[0], DataKind::Number);
    assert!(kinds_before[1..].iter().all(|kind| *kind == DataKind::Unknown));

    let finished = result.clone().finish();
    let kinds: Vec<DataKind> = finished.columns.iter().map(|column| column.kind).collect();
    assert_eq!(
        kinds,
        [
            DataKind::Number,
            DataKind::Text,
            DataKind::Number,
            DataKind::Date,
            DataKind::DateTime,
            DataKind::Duration,
            DataKind::Boolean,
            DataKind::Text,
            DataKind::Text,
        ]
    );
    assert_eq!(table_layout_grid(&finished, &settings), before, "caching the types changes nothing that is shown");

    // A type that is already known is never replaced, and finishing again changes nothing.
    assert_eq!(finished.clone().finish(), finished);
}

/// The rows of a column that looks numeric until a stray value turns up late.
fn quantity_rows(count: usize, stray_at: Option<usize>) -> Vec<ResultRow> {
    (0..count)
        .map(|index| ResultRow {
            values: vec![
                ResultCell::value((index + 1).to_string()),
                ResultCell::value(if Some(index) == stray_at { "n/a".to_string() } else { (index * 3).to_string() }),
                ResultCell::value(if index % 2 == 0 { "yes" } else { "no" }.to_string()),
            ],
        })
        .collect()
}

fn streamed_columns() -> Vec<ResultColumn> {
    let mut columns: Vec<ResultColumn> = ["id", "qty", "flag"].iter().map(|name| ResultColumn::new(name.to_string(), None)).collect();
    columns[0].kind = DataKind::Number;
    columns
}

#[test]
fn a_result_that_arrives_in_chunks_formats_like_one_that_arrives_whole() {
    let all_rows: Vec<ResultRow> = quantity_rows(100, None).into_iter().chain(quantity_rows(100, Some(50))).collect();

    let mut streamed = QueryResult::started(streamed_columns());
    streamed.push_chunk(quantity_rows(100, None), 100);

    // Part-way through, the column types are still what the database said; nothing is guessed yet.
    let kinds: Vec<DataKind> = streamed.columns.iter().map(|column| column.kind).collect();
    assert_eq!(kinds, [DataKind::Number, DataKind::Unknown, DataKind::Unknown]);
    // Inferring from the first chunk alone would have been wrong: the quantity looks numeric there.
    let first_chunk_quantities = streamed.rows.iter().filter_map(|row| row.values[1].text.as_deref());
    assert_eq!(infer::infer_kind(first_chunk_quantities), DataKind::Number);

    streamed.push_chunk(quantity_rows(100, Some(50)), 200);
    assert_eq!(streamed.row_count, 200);
    let streamed = streamed.finish();

    let mut whole = QueryResult::started(streamed_columns());
    whole.push_chunk(all_rows, 200);
    let whole = whole.finish();
    assert_eq!(streamed, whole, "the chunking is invisible in the finished result");

    // With every row in hand the stray value makes the column text, so it is formatted as text.
    let kinds: Vec<DataKind> = streamed.columns.iter().map(|column| column.kind).collect();
    assert_eq!(kinds, [DataKind::Number, DataKind::Text, DataKind::Boolean]);
    let settings = app_formats();
    assert_eq!(table_layout_grid(&streamed, &settings), table_layout_grid(&whole, &settings));
    let shown = table_layout_grid(&streamed, &settings);
    assert_eq!(shown[1][1], "3", "numbers in a text column are left alone");
    assert_eq!(shown[150][1], "N/A", "the column is text, so the application's string format applies");
    assert_eq!(shown[0][2], "Yes");
}

#[test]
fn a_late_stray_value_is_shown_as_it_came_when_the_sample_looked_numeric() {
    // Only the first 200 values decide the type, so a stray value after that is shown as it came.
    let mut result = QueryResult::started(streamed_columns());
    result.push_chunk(quantity_rows(300, Some(250)), 300);
    let result = result.finish();
    assert_eq!(result.columns[1].kind, DataKind::Number);
    let shown = table_layout_grid(&result, &app_formats());
    assert_eq!(shown[1][1], "3.00");
    assert_eq!(shown[250][1], "n/a");
}
