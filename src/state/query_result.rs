use super::query_table_column_matching::{ColumnValueTypeV1, CurrentQueryColumnV1};

/// Stores one column returned by the current query result set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResultColumn {
    /// Display label for the result column.
    pub(crate) name: String,
    /// Normalized SELECT expression this column reads, when the SQL could be analysed.
    pub(crate) source: Option<String>,
}

impl ResultColumn {
    /// Converts one raw result column into the richer metadata shape used by
    /// the query-table reconciliation helpers.
    pub(crate) fn to_current_query_column(&self, index: usize) -> CurrentQueryColumnV1 {
        CurrentQueryColumnV1::new(
            self.source.clone(),
            self.name.clone(),
            index,
            ColumnValueTypeV1::Unknown,
        )
    }
}

/// Stores one row returned by the current query result set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResultRow {
    /// Column values preserving whether the database returned SQL NULL.
    pub(crate) values: Vec<ResultCell>,
}

/// Stores one cell returned by the current query result set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResultCell {
    /// Renderable text when the database returned a non-null value.
    pub(crate) text: Option<String>,
}

impl ResultCell {
    /// Builds a cell containing a non-null database value.
    pub(crate) fn value(text: String) -> Self {
        Self { text: Some(text) }
    }

    /// Builds a cell representing SQL NULL.
    pub(crate) fn null() -> Self {
        Self { text: None }
    }

    /// Returns the legacy literal text used when nulls should stay visible.
    pub(crate) fn text_or_null(&self) -> &str {
        self.text.as_deref().unwrap_or("NULL")
    }
}

/// Stores the runtime data returned by executing a report query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QueryResult {
    /// Ordered result columns returned by the database.
    pub(crate) columns: Vec<ResultColumn>,
    /// Materialized result rows for the currently loaded dataset.
    pub(crate) rows: Vec<ResultRow>,
    /// Total row count known for the current result payload.
    pub(crate) row_count: usize,
}

impl QueryResult {
    /// Returns the current result columns in the richer metadata shape used by
    /// the query-table matching helpers.
    pub(crate) fn current_query_columns(&self) -> Vec<CurrentQueryColumnV1> {
        self.columns
            .iter()
            .enumerate()
            .map(|(index, column)| column.to_current_query_column(index))
            .collect()
    }
}
