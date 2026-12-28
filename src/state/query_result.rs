use super::query_table_column_matching::{ColumnValueTypeV1, CurrentQueryColumnV1};
use std::borrow::Cow;
use std::ops::Deref;
use std::sync::Arc;

use crate::formatting::{ColumnFormatter, DataKind, FormatSettings};

/// Stores one column returned by the current query result set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResultColumn {
    /// Display label for the result column.
    pub(crate) name: String,
    /// Normalized SELECT expression this column reads, when the SQL could be analysed.
    pub(crate) source: Option<String>,
    /// The kind of values in the column: what the database reports, or, once the result is
    /// complete, what the values themselves show. `Unknown` only while a result is still arriving
    /// or when the result was never run (samples and tests), in which case formatting inspects
    /// the values instead.
    pub(crate) kind: DataKind,
}

impl ResultColumn {
    /// Builds a column whose value kind is not known.
    pub(crate) fn new(name: String, source: Option<String>) -> Self {
        Self { name, source, kind: DataKind::Unknown }
    }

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

    /// Returns the text to show or write for this cell of the given column.
    ///
    /// The cell is formatted when there is a formatter for its column; with none, the raw text
    /// is used and null reads `NULL`.
    pub(crate) fn display_text<'a>(&'a self, formatters: &[ColumnFormatter], column: usize) -> Cow<'a, str> {
        match formatters.get(column) {
            Some(formatter) => formatter.text(self.text.as_deref()),
            None => Cow::Borrowed(self.text_or_null()),
        }
    }
}

/// The rows of a query result. Copies share the rows, so handing a result to a page, a table or a thread costs nothing
/// however long it is; the rows are only copied when one of the holders adds to them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ResultRows(Arc<Vec<ResultRow>>);

impl ResultRows {
    /// Adds rows at the end.
    pub(crate) fn extend(&mut self, rows: Vec<ResultRow>) {
        Arc::make_mut(&mut self.0).extend(rows);
    }

    /// Whether both hold the very same rows, not just equal ones.
    #[cfg(test)]
    pub(crate) fn shares_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Deref for ResultRows {
    type Target = Vec<ResultRow>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<'a> IntoIterator for &'a ResultRows {
    type Item = &'a ResultRow;
    type IntoIter = std::slice::Iter<'a, ResultRow>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl From<Vec<ResultRow>> for ResultRows {
    fn from(rows: Vec<ResultRow>) -> Self {
        Self(Arc::new(rows))
    }
}

impl FromIterator<ResultRow> for ResultRows {
    fn from_iter<I: IntoIterator<Item = ResultRow>>(rows: I) -> Self {
        Self::from(rows.into_iter().collect::<Vec<_>>())
    }
}

/// Stores the runtime data returned by executing a report query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QueryResult {
    /// Ordered result columns returned by the database.
    pub(crate) columns: Vec<ResultColumn>,
    /// Materialized result rows for the currently loaded dataset.
    pub(crate) rows: ResultRows,
    /// Total row count known for the current result payload.
    pub(crate) row_count: usize,
}

impl QueryResult {
    /// Starts the result of a query that has begun returning rows: its columns, with the types
    /// the database reported, and no rows yet.
    pub(crate) fn started(columns: Vec<ResultColumn>) -> Self {
        Self { columns, rows: ResultRows::default(), row_count: 0 }
    }

    /// Adds the next chunk of rows; `rows_read` is how many rows the query has returned so far.
    pub(crate) fn push_chunk(&mut self, rows: Vec<ResultRow>, rows_read: usize) {
        self.row_count = rows_read;
        self.rows.extend(rows);
    }

    /// Completes the result: columns the database gave no type for get the type their values
    /// show, decided once from the whole result and kept with it.
    ///
    /// Waiting for the whole result matters: the first rows of a column can all look like numbers
    /// while a later row does not, and a type inferred too early would then change.
    pub(crate) fn finish(mut self) -> Self {
        self.infer_unknown_column_kinds();
        self
    }

    /// Fills in the kind of every column that has none, from the column's values.
    pub(crate) fn infer_unknown_column_kinds(&mut self) {
        let kinds: Vec<DataKind> = (0..self.columns.len())
            .map(|index| match self.columns[index].kind {
                DataKind::Unknown => crate::formatting::infer::infer_kind(
                    self.rows.iter().filter_map(|row| row.values.get(index)?.text.as_deref()),
                ),
                known => known,
            })
            .collect();
        for (column, kind) in self.columns.iter_mut().zip(kinds) {
            column.kind = kind;
        }
    }

    /// Resolves one formatter per column from the application's default formats alone.
    pub(crate) fn column_formatters(&self, settings: &FormatSettings) -> Vec<ColumnFormatter> {
        self.columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let samples = self.rows.iter().filter_map(|row| row.values.get(index)?.text.as_deref());
                ColumnFormatter::resolve(settings, None, column.kind, samples)
            })
            .collect()
    }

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
