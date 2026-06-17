use crate::state::LengthV1;

/// Hard-coded typography and spacing defaults for query-table rendering.
///
/// The values stay in code so both the default page-set synthesizer and the
/// editor can use the same measurement rules before user-defined templates are
/// introduced.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QueryTableTypographyV1 {
    /// Header text size used for query-table labels.
    pub(crate) header_font_size_points: f64,
    /// Body text size used for query-table cell contents.
    pub(crate) body_font_size_points: f64,
    /// Vertical padding reserved around query-table rows.
    pub(crate) row_padding_points: f64,
    /// Horizontal padding reserved around query-table column text.
    pub(crate) column_padding_points: f64,
    /// Minimum usable width for a query-table column.
    pub(crate) minimum_column_width_points: f64,
}

/// Default query-table typography and spacing values used by shared rendering.
pub(crate) const DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1: QueryTableTypographyV1 =
    QueryTableTypographyV1 {
        header_font_size_points: 14.0,
        body_font_size_points: 10.0,
        row_padding_points: 4.0,
        column_padding_points: 10.0,
        minimum_column_width_points: 50.0,
    };

/// Returns the default query-table row height implied by the hard-coded typography.
pub(crate) fn default_query_table_row_height_points() -> f64 {
    let typography = DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1;
    LengthV1::points(typography.body_font_size_points + typography.row_padding_points * 2.0)
        .value
        .max(1.0)
}
