/// Stores one column returned by the current query result set.
#[derive(Clone, Debug)]
pub(crate) struct ResultColumn {
    /// Display label for the result column.
    pub(crate) name: String,
}

/// Stores one row returned by the current query result set.
#[derive(Clone, Debug)]
pub(crate) struct ResultRow {
    /// Column values rendered as strings for the current proof-of-concept UI.
    pub(crate) values: Vec<String>,
}

/// Stores the runtime data returned by executing a report query.
#[derive(Clone, Debug)]
pub(crate) struct QueryResult {
    /// Ordered result columns returned by the database.
    pub(crate) columns: Vec<ResultColumn>,
    /// Materialized result rows for the currently loaded dataset.
    pub(crate) rows: Vec<ResultRow>,
    /// Total row count known for the current result payload.
    pub(crate) row_count: usize,
}
