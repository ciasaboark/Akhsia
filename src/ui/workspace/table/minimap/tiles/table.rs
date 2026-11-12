use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::app_settings::NullDisplayMode;
use crate::state::{QueryResult, ResultCell};

use super::{MinimapCellTone, MinimapTileCell, MinimapTileRow, MinimapTileSet};

/// Conservative fallback character width for minimap text-width estimates.
const APPROXIMATE_CHARACTER_WIDTH_PX: f64 = 7.0;
/// Horizontal padding excluded from the pseudo-text width inside each table cell.
const APPROXIMATE_CELL_HORIZONTAL_PADDING_PX: f64 = 12.0;

/// Builds a minimap tile set from the structured rows returned by a table query.
pub(in crate::ui::workspace::table::minimap) fn generate(
    query_result: &QueryResult,
    column_widths: &[i32],
    null_display: NullDisplayMode,
) -> MinimapTileSet {
    if query_result.columns.is_empty() || query_result.rows.is_empty() {
        return MinimapTileSet::empty();
    }

    let widths: Vec<f64> = query_result
        .columns
        .iter()
        .enumerate()
        .map(|(index, _)| column_widths.get(index).copied().unwrap_or(72).max(1) as f64)
        .collect();
    let rows = query_result
        .rows
        .iter()
        .map(|row| MinimapTileRow {
            cells: query_result
                .columns
                .iter()
                .enumerate()
                .map(|(index, _)| {
                    let column_width = widths.get(index).copied().unwrap_or(72.0);
                    row.values
                        .get(index)
                        .map(|cell| cell_tile(cell, null_display, column_width))
                        .unwrap_or_else(|| empty_cell())
                })
                .collect(),
        })
        .collect();

    MinimapTileSet {
        column_widths: widths,
        rows,
    }
}

/// Builds one minimap tile cell from one query result cell.
fn cell_tile(
    cell: &ResultCell,
    null_display: NullDisplayMode,
    column_width: f64,
) -> MinimapTileCell {
    let tone = cell_tone(cell, null_display);
    let display_text = cell_display_text(cell, null_display);
    let text_width = display_text
        .map(|text| approximate_text_width(text, column_width))
        .unwrap_or(0.0);
    let value_fingerprint = display_text.map(value_fingerprint).unwrap_or(0);

    MinimapTileCell {
        tone,
        text_width,
        value_fingerprint,
        display_text: display_text.map(str::to_owned),
    }
}

/// Classifies a query result cell into a coarse visual minimap tone.
fn cell_tone(cell: &ResultCell, null_display: NullDisplayMode) -> MinimapCellTone {
    let Some(value) = &cell.text else {
        /*
         * If the user chooses to display SQL NULL as the literal text "NULL",
         * the full table still distinguishes nulls. The minimap only needs to
         * communicate whether the cell contributes visible structure, so blank
         * nulls remain empty while literal nulls read like normal text.
         */
        return match null_display {
            NullDisplayMode::Blank => MinimapCellTone::Empty,
            NullDisplayMode::LiteralNull => MinimapCellTone::Text,
        };
    };

    if value.is_empty() {
        MinimapCellTone::Empty
    } else if looks_numeric(value) {
        MinimapCellTone::Numeric
    } else {
        MinimapCellTone::Text
    }
}

/// Returns the display text represented by one minimap tile.
fn cell_display_text(cell: &ResultCell, null_display: NullDisplayMode) -> Option<&str> {
    match (&cell.text, null_display) {
        (Some(value), _) if !value.is_empty() => Some(value.as_str()),
        (None, NullDisplayMode::LiteralNull) => Some("NULL"),
        _ => None,
    }
}

/// Estimates one cell's text width in the same coordinate space as table columns.
fn approximate_text_width(text: &str, column_width: f64) -> f64 {
    /*
     * The minimap does not need exact glyph metrics, but the pseudo-text block
     * should preserve relative text length. Cap the estimate to the usable
     * cell width so long values do not bleed into the next column.
     */
    let usable_width = (column_width - APPROXIMATE_CELL_HORIZONTAL_PADDING_PX).max(1.0);
    (text.chars().count() as f64 * APPROXIMATE_CHARACTER_WIDTH_PX).clamp(1.0, usable_width)
}

/// Builds a blank minimap tile cell.
fn empty_cell() -> MinimapTileCell {
    MinimapTileCell {
        tone: MinimapCellTone::Empty,
        text_width: 0.0,
        value_fingerprint: 0,
        display_text: None,
    }
}

/// Builds a stable process-local fingerprint for one displayed cell value.
fn value_fingerprint(value: &str) -> u64 {
    /*
     * The diff minimap only needs to know that grouped values changed; it does
     * not need a persisted or cryptographic hash. DefaultHasher gives a cheap
     * deterministic-enough fingerprint within one app run without adding a
     * dependency.
     */
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Returns true when a cell string looks like a database numeric value.
fn looks_numeric(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty() && trimmed.parse::<f64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::{MinimapCellTone, cell_tone, generate};
    use crate::app_settings::NullDisplayMode;
    use crate::state::{QueryResult, ResultCell, ResultColumn, ResultRow};

    #[test]
    fn table_tile_generator_preserves_column_order_and_widths() {
        /*
         * The minimap is a structural overview of tabular data. It needs the
         * same column order as the query result, otherwise the minimap would
         * show visual bands that do not line up with the table the user sees.
         */
        let result = QueryResult {
            columns: vec![
                ResultColumn { name: "id".into(), source: None },
                ResultColumn {
                    name: "name".into(),
                    source: None,
                },
            ],
            rows: vec![ResultRow {
                values: vec![
                    ResultCell::value("7".into()),
                    ResultCell::value("alpha".into()),
                ],
            }],
            row_count: 1,
        };

        let tiles = generate(&result, &[80, 140], NullDisplayMode::Blank);

        assert_eq!(tiles.column_widths, vec![80.0, 140.0]);
        assert_eq!(tiles.rows[0].cells[0].tone, MinimapCellTone::Numeric);
        assert_eq!(tiles.rows[0].cells[1].tone, MinimapCellTone::Text);
    }

    #[test]
    fn table_tile_generator_tracks_relative_text_widths() {
        /*
         * The minimap renderer draws pseudo-text strokes, not full-cell blocks.
         * This test protects the generator from collapsing every non-empty
         * value to the same visual width, which would make SQL result rows
         * look less structured than the real table.
         */
        let result = QueryResult {
            columns: vec![ResultColumn {
                name: "description".into(),
                source: None,
            }],
            rows: vec![
                ResultRow {
                    values: vec![ResultCell::value("abc".into())],
                },
                ResultRow {
                    values: vec![ResultCell::value("abcdefghijkl".into())],
                },
            ],
            row_count: 2,
        };

        let tiles = generate(&result, &[200], NullDisplayMode::Blank);

        assert!(tiles.rows[1].cells[0].text_width > tiles.rows[0].cells[0].text_width);
    }

    #[test]
    fn table_tile_generator_tracks_value_fingerprints_for_equal_width_text() {
        /*
         * The diff minimap must detect value changes even when two cells have
         * the same displayed length. Without a content fingerprint, rows like
         * "east" and "west" would look unchanged to the overlay scorer.
         */
        let result = QueryResult {
            columns: vec![ResultColumn {
                name: "region".into(),
                source: None,
            }],
            rows: vec![
                ResultRow {
                    values: vec![ResultCell::value("east".into())],
                },
                ResultRow {
                    values: vec![ResultCell::value("west".into())],
                },
            ],
            row_count: 2,
        };

        let tiles = generate(&result, &[200], NullDisplayMode::Blank);

        assert_eq!(
            tiles.rows[0].cells[0].text_width,
            tiles.rows[1].cells[0].text_width
        );
        assert_ne!(
            tiles.rows[0].cells[0].value_fingerprint,
            tiles.rows[1].cells[0].value_fingerprint
        );
    }

    #[test]
    fn table_tile_generator_caps_text_width_to_cell_width() {
        /*
         * Extremely long values are common in report output. The minimap tile
         * should represent that the cell is full, but it should not let the
         * pseudo-text stroke spill into neighboring columns.
         */
        let result = QueryResult {
            columns: vec![ResultColumn {
                name: "description".into(),
                source: None,
            }],
            rows: vec![ResultRow {
                values: vec![ResultCell::value(
                    "this is much longer than the visible cell".into(),
                )],
            }],
            row_count: 1,
        };

        let tiles = generate(&result, &[30], NullDisplayMode::Blank);

        assert_eq!(tiles.rows[0].cells[0].text_width, 18.0);
    }

    #[test]
    fn table_tile_generator_treats_blank_nulls_as_empty_tiles() {
        /*
         * Users can choose to render SQL NULL as a blank table cell. The
         * minimap should respect that display choice, because otherwise a
         * mostly-null report would look more visually dense than the table.
         */
        assert_eq!(
            cell_tone(&ResultCell::null(), NullDisplayMode::Blank),
            MinimapCellTone::Empty
        );
    }

    #[test]
    fn table_tile_generator_treats_literal_nulls_as_visible_text_tiles() {
        /*
         * If the table itself is showing "NULL", the minimap should show that
         * the cell contributes visible content. This keeps the overview aligned
         * with the selected null display preference.
         */
        assert_eq!(
            cell_tone(&ResultCell::null(), NullDisplayMode::LiteralNull),
            MinimapCellTone::Text
        );
    }
}
