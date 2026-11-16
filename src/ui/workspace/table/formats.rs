//! The text Table Layout shows in each cell.
//!
//! Table Layout formats with the application's default formats alone; Page Layout adds
//! per-column overrides on top of the same [`ColumnFormatter`].

use std::borrow::Cow;

use crate::formatting::{ColumnFormatter, FormatSettings};
use crate::state::{QueryResult, ResultCell};

/// One formatter per result column, resolved once per result.
pub(crate) struct CellFormats {
    formatters: Vec<ColumnFormatter>,
}

impl CellFormats {
    /// Resolves a formatter for every column of the result.
    pub(crate) fn new(result: &QueryResult, settings: &FormatSettings) -> Self {
        Self { formatters: result.column_formatters(settings) }
    }

    /// Formats a result with the built-in defaults except for how nulls are shown.
    #[cfg(test)]
    pub(crate) fn for_null_display(result: &QueryResult, null_display: crate::app_settings::NullDisplayMode) -> Self {
        Self::new(result, &FormatSettings { null_display, ..FormatSettings::default() })
    }

    /// The formatter for every result column, in column order.
    pub(crate) fn formatters(&self) -> &[ColumnFormatter] {
        &self.formatters
    }

    /// The text shown for one cell of the given column.
    pub(crate) fn text<'a>(&self, cell: &'a ResultCell, column: usize) -> Cow<'a, str> {
        match self.formatters.get(column) {
            Some(formatter) => formatter.text(cell.text.as_deref()),
            None => Cow::Borrowed(cell.text.as_deref().unwrap_or("")),
        }
    }
}
