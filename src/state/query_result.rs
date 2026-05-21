/// Stores one column returned by the current query result set.
#[derive(Clone, Debug)]
pub(crate) struct ResultColumn {
    /// Display label for the result column.
    pub(crate) name: String,
}

/// Stores one row returned by the current query result set.
#[derive(Clone, Debug)]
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
#[derive(Clone, Debug)]
pub(crate) struct QueryResult {
    /// Ordered result columns returned by the database.
    pub(crate) columns: Vec<ResultColumn>,
    /// Materialized result rows for the currently loaded dataset.
    pub(crate) rows: Vec<ResultRow>,
    /// Total row count known for the current result payload.
    pub(crate) row_count: usize,
}
