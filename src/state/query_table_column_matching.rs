/// Coarse query result value type used to avoid unsafe index-based column matches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ColumnValueTypeV1 {
    /// Text-like values.
    Text,
    /// Numeric values.
    Number,
    /// Boolean values.
    Boolean,
    /// Date or date/time values.
    Date,
    /// Value type is not known.
    Unknown,
}

/// Describes one column currently returned by a query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CurrentQueryColumnV1 {
    /// Optional stable source identifier from query metadata.
    pub(crate) source_id: Option<String>,
    /// Current result column name.
    pub(crate) name: String,
    /// Current result column index.
    pub(crate) index: usize,
    /// Coarse current result value type.
    pub(crate) value_type: ColumnValueTypeV1,
}

impl CurrentQueryColumnV1 {
    /// Creates a current query column metadata value.
    pub(crate) fn new(
        source_id: Option<String>,
        name: String,
        index: usize,
        value_type: ColumnValueTypeV1,
    ) -> Self {
        Self {
            source_id,
            name,
            index,
            value_type,
        }
    }
}

pub(crate) use crate::ui::workspace::page_layout::common::query_table_matching::{
    match_query_column, reconcile_query_table_columns, refresh_query_table_columns,
    saved_query_table_column_from_current, stable_query_column_key, QueryColumnMatchV1,
};
