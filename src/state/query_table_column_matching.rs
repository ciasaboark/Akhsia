use super::report_layout::{QueryColumnSourceV1, QueryTableColumnV1};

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

/// Result of matching a saved query table column against current query output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum QueryColumnMatchV1 {
    /// The saved column maps to a current query output index.
    Matched { current_index: usize },
    /// No safe current query output match was found.
    Missing,
}

/// Matches a saved query table column to the current query result metadata.
pub(crate) fn match_query_column(
    column: &QueryTableColumnV1,
    current_columns: &[CurrentQueryColumnV1],
) -> QueryColumnMatchV1 {
    let field_name = match &column.source {
        QueryColumnSourceV1::Expression { .. } => {
            // Expressions are report-defined, so they do not map to a query result column.
            return QueryColumnMatchV1::Matched { current_index: 0 };
        }
        QueryColumnSourceV1::Field { source_id, name } => {
            if let Some(source_id) = source_id {
                if let Some(current) = current_columns
                    .iter()
                    .find(|current| current.source_id.as_deref() == Some(source_id.as_str()))
                {
                    return QueryColumnMatchV1::Matched {
                        current_index: current.index,
                    };
                }
            }

            name
        }
    };

    if let Some(last_seen_name) = column.last_seen_name.as_deref() {
        if let Some(current) = current_columns
            .iter()
            .find(|current| current.name == last_seen_name)
        {
            return QueryColumnMatchV1::Matched {
                current_index: current.index,
            };
        }
    }

    if let Some(original_name) = column.original_name.as_deref() {
        if let Some(current) = current_columns
            .iter()
            .find(|current| current.name == original_name)
        {
            return QueryColumnMatchV1::Matched {
                current_index: current.index,
            };
        }
    }

    if let Some(current) = current_columns
        .iter()
        .find(|current| current.name == *field_name)
    {
        return QueryColumnMatchV1::Matched {
            current_index: current.index,
        };
    }

    if let Some(last_seen_index) = column.last_seen_index {
        if let Some(current) = current_columns.get(last_seen_index) {
            // Index matching is the weakest fallback, so keep it conservative once saved
            // type metadata is available in a later layout model.
            if value_types_compatible(None, &current.value_type) {
                return QueryColumnMatchV1::Matched {
                    current_index: current.index,
                };
            }
        }
    }

    QueryColumnMatchV1::Missing
}

/// Adds currently returned query columns that are not represented by saved table columns.
pub(crate) fn refresh_query_table_columns(
    saved_columns: &mut Vec<QueryTableColumnV1>,
    current_columns: &[CurrentQueryColumnV1],
) {
    for saved in saved_columns.iter_mut() {
        if let QueryColumnMatchV1::Matched { current_index } =
            match_query_column(saved, current_columns)
        {
            saved.last_seen_index = Some(current_index);
        }
    }

    for current in current_columns {
        let has_saved_match = saved_columns.iter().any(|saved| {
            matches!(
                match_query_column(saved, current_columns),
                QueryColumnMatchV1::Matched { current_index } if current_index == current.index
            )
        });

        if !has_saved_match {
            let mut column = QueryTableColumnV1::field(
                current.name.clone(),
                current.name.clone(),
                current.name.clone(),
            );
            column.source = QueryColumnSourceV1::Field {
                source_id: current.source_id.clone(),
                name: current.name.clone(),
            };
            column.last_seen_index = Some(current.index);
            saved_columns.push(column);
        }
    }
}

/// Returns whether saved and current column value types are safe to match.
fn value_types_compatible(saved: Option<&ColumnValueTypeV1>, current: &ColumnValueTypeV1) -> bool {
    match saved {
        None | Some(ColumnValueTypeV1::Unknown) => true,
        Some(_) if *current == ColumnValueTypeV1::Unknown => true,
        Some(saved) => saved == current,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ColumnValueTypeV1, CurrentQueryColumnV1, QueryColumnMatchV1, match_query_column,
        refresh_query_table_columns,
    };
    use crate::state::report_layout::{QueryColumnSourceV1, QueryTableColumnV1};

    #[test]
    fn current_query_column_new_preserves_identity_index_and_type() {
        let column = CurrentQueryColumnV1::new(
            Some("source-1".to_string()),
            "amount".to_string(),
            2,
            ColumnValueTypeV1::Number,
        );

        assert_eq!(column.source_id, Some("source-1".to_string()));
        assert_eq!(column.name, "amount");
        assert_eq!(column.index, 2);
        assert_eq!(column.value_type, ColumnValueTypeV1::Number);
    }

    #[test]
    fn match_query_column_prefers_source_id_over_name() {
        let mut column = QueryTableColumnV1::field(
            "saved-amount".to_string(),
            "amount".to_string(),
            "Amount".to_string(),
        );
        column.source = QueryColumnSourceV1::Field {
            source_id: Some("stable-id".to_string()),
            name: "amount".to_string(),
        };
        let current_columns = vec![
            CurrentQueryColumnV1::new(
                Some("other-id".to_string()),
                "amount".to_string(),
                1,
                ColumnValueTypeV1::Number,
            ),
            CurrentQueryColumnV1::new(
                Some("stable-id".to_string()),
                "renamed_amount".to_string(),
                4,
                ColumnValueTypeV1::Number,
            ),
        ];

        /*
         * Source IDs are more stable than display names. This assertion makes sure
         * a renamed source column still wins over a same-name column from another
         * source, even when the same-name column appears first.
         */
        assert_eq!(
            match_query_column(&column, &current_columns),
            QueryColumnMatchV1::Matched { current_index: 4 }
        );
    }

    #[test]
    fn match_query_column_uses_name_when_source_id_is_missing() {
        let column = QueryTableColumnV1::field(
            "saved-amount".to_string(),
            "amount".to_string(),
            "Amount".to_string(),
        );
        let current_columns = vec![CurrentQueryColumnV1::new(
            None,
            "amount".to_string(),
            3,
            ColumnValueTypeV1::Number,
        )];

        /*
         * Some data sources do not provide stable source IDs. In that case, the
         * matcher must still preserve existing reports by falling back to the
         * field name stored with the saved column.
         */
        assert_eq!(
            match_query_column(&column, &current_columns),
            QueryColumnMatchV1::Matched { current_index: 3 }
        );
    }

    #[test]
    fn match_query_column_uses_last_seen_name_before_original_name() {
        let mut column = QueryTableColumnV1::field(
            "saved-current".to_string(),
            "current_name".to_string(),
            "Current".to_string(),
        );
        column.last_seen_name = Some("last_name".to_string());
        column.original_name = Some("original_name".to_string());
        let current_columns = vec![
            CurrentQueryColumnV1::new(
                None,
                "original_name".to_string(),
                1,
                ColumnValueTypeV1::Text,
            ),
            CurrentQueryColumnV1::new(None, "last_name".to_string(), 5, ColumnValueTypeV1::Text),
        ];

        /*
         * The last-seen name reflects the most recent successful match. It should
         * beat the original import name so that an already-renamed column does not
         * snap back to an older source column when both names are present.
         */
        assert_eq!(
            match_query_column(&column, &current_columns),
            QueryColumnMatchV1::Matched { current_index: 5 }
        );
    }

    #[test]
    fn match_query_column_uses_last_seen_index_when_identity_does_not_match() {
        let mut column = QueryTableColumnV1::field(
            "saved-old".to_string(),
            "old_name".to_string(),
            "Old".to_string(),
        );
        column.last_seen_name = None;
        column.original_name = None;
        column.last_seen_index = Some(2);
        let current_columns = vec![
            CurrentQueryColumnV1::new(None, "first".to_string(), 0, ColumnValueTypeV1::Text),
            CurrentQueryColumnV1::new(None, "second".to_string(), 1, ColumnValueTypeV1::Text),
            CurrentQueryColumnV1::new(None, "renamed".to_string(), 2, ColumnValueTypeV1::Text),
        ];

        /*
         * This is the final preservation fallback for a renamed source without
         * stable identity metadata. The test removes all name matches so the
         * assertion proves the saved index path is the one doing the work.
         */
        assert_eq!(
            match_query_column(&column, &current_columns),
            QueryColumnMatchV1::Matched { current_index: 2 }
        );
    }

    #[test]
    fn match_query_column_returns_missing_when_last_seen_index_is_out_of_range() {
        let mut column = QueryTableColumnV1::field(
            "saved-old".to_string(),
            "old_name".to_string(),
            "Old".to_string(),
        );
        column.last_seen_name = None;
        column.original_name = None;
        column.last_seen_index = Some(99);
        let current_columns = vec![CurrentQueryColumnV1::new(
            None,
            "only_current_column".to_string(),
            0,
            ColumnValueTypeV1::Text,
        )];

        /*
         * A stale index must not silently wrap or clamp to another column. Missing
         * is safer because the UI can later surface that the saved column could
         * not be matched to the current query result.
         */
        assert_eq!(
            match_query_column(&column, &current_columns),
            QueryColumnMatchV1::Missing
        );
    }

    #[test]
    fn refresh_query_table_columns_appends_new_current_columns_after_saved_columns() {
        let mut saved_columns = vec![QueryTableColumnV1::field(
            "amount".to_string(),
            "amount".to_string(),
            "amount".to_string(),
        )];
        let current_columns = vec![
            CurrentQueryColumnV1::new(None, "amount".to_string(), 0, ColumnValueTypeV1::Number),
            CurrentQueryColumnV1::new(None, "tax".to_string(), 1, ColumnValueTypeV1::Number),
        ];

        /*
         * Refresh should preserve the saved user column order and only append
         * current query columns that are not already represented. This protects
         * user-edited saved columns from being shuffled during a query refresh.
         */
        refresh_query_table_columns(&mut saved_columns, &current_columns);

        assert_eq!(saved_columns.len(), 2);
        assert_eq!(saved_columns[0].label, "amount");
        assert_eq!(saved_columns[1].label, "tax");
        assert!(saved_columns[1].visible);
        assert_eq!(saved_columns[1].last_seen_index, Some(1));
    }

    #[test]
    fn refresh_query_table_columns_updates_last_seen_index_without_renaming_saved_column() {
        let mut saved_column = QueryTableColumnV1::field(
            "amount-column".to_string(),
            "old_amount".to_string(),
            "Amount $".to_string(),
        );
        saved_column.source = QueryColumnSourceV1::Field {
            source_id: Some("stable-id".to_string()),
            name: "old_amount".to_string(),
        };
        saved_column.visible = false;
        saved_column.last_seen_index = Some(8);
        let mut saved_columns = vec![saved_column];
        let current_columns = vec![CurrentQueryColumnV1::new(
            Some("stable-id".to_string()),
            "new_amount".to_string(),
            2,
            ColumnValueTypeV1::Number,
        )];

        /*
         * A refresh should update the internal match metadata without overwriting
         * user-facing table choices. The saved label and visibility are user
         * edits, while last_seen_index is maintenance data.
         */
        refresh_query_table_columns(&mut saved_columns, &current_columns);

        assert_eq!(saved_columns.len(), 1);
        assert_eq!(saved_columns[0].label, "Amount $");
        assert!(!saved_columns[0].visible);
        assert_eq!(saved_columns[0].last_seen_index, Some(2));
    }
}
