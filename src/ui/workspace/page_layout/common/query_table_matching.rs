use crate::state::query_table_column_matching::{ColumnValueTypeV1, CurrentQueryColumnV1};
use crate::state::{QueryColumnSourceV1, QueryTableColumnV1};

/// Result of matching a saved query table column against current query output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum QueryColumnMatchV1 {
    /// The saved column maps to a current query output index.
    Matched { current_index: usize },
    /// No safe current query output match was found.
    Missing,
}

/// Builds a deterministic runtime key for one current query result column.
///
/// The key is stable across refreshes when the driver exposes a stable
/// `source_id`, and otherwise falls back to the current result name so the
/// widget can still preserve per-column styling when the query changes only a
/// little.
pub(crate) fn stable_query_column_key(column: &CurrentQueryColumnV1) -> String {
    if let Some(source_id) = column
        .source_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return format!("source:{source_id}");
    }

    let name = column.name.trim();
    if !name.is_empty() {
        return format!("name:{name}");
    }

    format!("field:{}", column.index + 1)
}

/// Converts one current query result column into a saved query-table column.
pub(crate) fn saved_query_table_column_from_current(
    current: &CurrentQueryColumnV1,
) -> QueryTableColumnV1 {
    let display_name = if current.name.trim().is_empty() {
        format!("Field {}", current.index + 1)
    } else {
        current.name.clone()
    };
    let stable_id = stable_query_column_key(current);
    let mut column = QueryTableColumnV1::field(stable_id, display_name.clone(), display_name);
    column.source = QueryColumnSourceV1::Field {
        source_id: current.source_id.clone(),
        name: if current.name.trim().is_empty() {
            format!("Field {}", current.index + 1)
        } else {
            current.name.clone()
        },
    };
    column.last_seen_index = Some(current.index);
    column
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
            if let Some(source_id) = source_id
                && let Some(current) = current_columns
                    .iter()
                    .find(|current| current.source_id.as_deref() == Some(source_id.as_str()))
            {
                return QueryColumnMatchV1::Matched {
                    current_index: current.index,
                };
            }

            name
        }
    };

    if let Some(last_seen_name) = column.last_seen_name.as_deref()
        && let Some(current) = current_columns
            .iter()
            .find(|current| current.name == last_seen_name)
    {
        return QueryColumnMatchV1::Matched {
            current_index: current.index,
        };
    }

    if let Some(original_name) = column.original_name.as_deref()
        && let Some(current) = current_columns
            .iter()
            .find(|current| current.name == original_name)
    {
        return QueryColumnMatchV1::Matched {
            current_index: current.index,
        };
    }

    if let Some(current) = current_columns
        .iter()
        .find(|current| current.name == *field_name)
    {
        return QueryColumnMatchV1::Matched {
            current_index: current.index,
        };
    }

    if let Some(last_seen_index) = column.last_seen_index
        && let Some(current) = current_columns.get(last_seen_index)
        && value_types_compatible(None, &current.value_type)
    {
        // Index matching is the weakest fallback, so keep it conservative once saved
        // type metadata is available in a later layout model.
        return QueryColumnMatchV1::Matched {
            current_index: current.index,
        };
    }

    QueryColumnMatchV1::Missing
}

/// Returns the style shared by every column, or `None` when the columns differ or are empty.
fn uniform_style(
    columns: &[QueryTableColumnV1],
    select: impl Fn(&QueryTableColumnV1) -> &crate::app_settings::TableTextStylePreference,
) -> Option<crate::app_settings::TableTextStylePreference> {
    let first = select(columns.first()?);
    columns
        .iter()
        .all(|column| select(column) == first)
        .then(|| first.clone())
}

/// Adds currently returned query columns that are not represented by saved table columns.
pub(crate) fn refresh_query_table_columns(
    saved_columns: &mut Vec<QueryTableColumnV1>,
    current_columns: &[CurrentQueryColumnV1],
) {
    // A new column looks like the existing ones when they all share one style.
    let uniform_header = uniform_style(saved_columns, |column| &column.header_style);
    let uniform_body = uniform_style(saved_columns, |column| &column.body_style);

    for saved in saved_columns.iter_mut() {
        if let Some(current_index) = matched_current_index(saved, current_columns) {
            saved.last_seen_index = Some(current_index);
            if let Some(current) = current_columns.get(current_index) {
                reconcile_saved_query_table_column(saved, current);
            }
        }
    }

    for current in current_columns {
        let has_saved_match = saved_columns.iter().any(|saved| {
            matches!(
                matched_current_index(saved, current_columns),
                Some(current_index) if current_index == current.index
            )
        });

        if !has_saved_match {
            let mut added = saved_query_table_column_from_current(current);
            if let Some(style) = &uniform_header {
                added.header_style = style.clone();
            }
            if let Some(style) = &uniform_body {
                added.body_style = style.clone();
            }
            saved_columns.push(added);
        }
    }
}

/// Returns a reconciled copy of the saved and current query-table columns.
pub(crate) fn reconcile_query_table_columns(
    saved_columns: &[QueryTableColumnV1],
    current_columns: &[CurrentQueryColumnV1],
) -> Vec<QueryTableColumnV1> {
    let mut reconciled_columns = saved_columns.to_vec();
    refresh_query_table_columns(&mut reconciled_columns, current_columns);
    reconciled_columns
}

/// Returns the best current result index for one saved query-table column.
fn matched_current_index(
    saved: &QueryTableColumnV1,
    current_columns: &[CurrentQueryColumnV1],
) -> Option<usize> {
    let stable_key_match = current_columns
        .iter()
        .find(|current| stable_query_column_key(current) == saved.id);
    if let Some(current) = stable_key_match {
        return Some(current.index);
    }

    match match_query_column(saved, current_columns) {
        QueryColumnMatchV1::Matched { current_index } => Some(current_index),
        QueryColumnMatchV1::Missing => None,
    }
}

/// Reconciles one saved query-table column against the current runtime result.
fn reconcile_saved_query_table_column(
    saved: &mut QueryTableColumnV1,
    current: &CurrentQueryColumnV1,
) {
    saved.id = stable_query_column_key(current);
    saved.source = QueryColumnSourceV1::Field {
        source_id: current.source_id.clone(),
        name: current.name.clone(),
    };
    saved.last_seen_name = Some(current.name.clone());
    saved.last_seen_index = Some(current.index);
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
        QueryColumnMatchV1, match_query_column, reconcile_query_table_columns,
        refresh_query_table_columns, saved_query_table_column_from_current,
        stable_query_column_key,
    };
    use crate::state::query_table_column_matching::{ColumnValueTypeV1, CurrentQueryColumnV1};
    use crate::state::{QueryColumnSourceV1, QueryTableColumnV1};

    #[test]
    fn derive_query_table_column_key_prefers_source_id_when_available() {
        let column = CurrentQueryColumnV1::new(
            Some("stable-id".to_string()),
            "amount".to_string(),
            3,
            ColumnValueTypeV1::Number,
        );

        assert_eq!(stable_query_column_key(&column), "source:stable-id");
    }

    #[test]
    fn derive_query_table_column_key_falls_back_to_name_when_source_id_is_missing() {
        let column =
            CurrentQueryColumnV1::new(None, "amount".to_string(), 3, ColumnValueTypeV1::Number);

        assert_eq!(stable_query_column_key(&column), "name:amount");
    }

    #[test]
    fn current_query_column_metadata_is_preserved_for_matching() {
        let current = CurrentQueryColumnV1::new(
            Some("stable-id".to_string()),
            "amount".to_string(),
            2,
            ColumnValueTypeV1::Date,
        );

        let saved = saved_query_table_column_from_current(&current);

        assert_eq!(saved.id, "source:stable-id");
        assert_eq!(saved.label, "amount");
        assert_eq!(
            saved.source,
            QueryColumnSourceV1::Field {
                source_id: Some("stable-id".to_string()),
                name: "amount".to_string(),
            }
        );
        assert_eq!(saved.last_seen_index, Some(2));
    }

    #[test]
    fn reconcile_query_table_columns_keeps_saved_columns_first() {
        let saved_first = CurrentQueryColumnV1::new(
            Some("stable-1".to_string()),
            "first".to_string(),
            0,
            ColumnValueTypeV1::Text,
        );
        let saved_second = CurrentQueryColumnV1::new(
            Some("stable-2".to_string()),
            "second".to_string(),
            1,
            ColumnValueTypeV1::Text,
        );
        let saved_columns = vec![
            saved_query_table_column_from_current(&saved_first),
            saved_query_table_column_from_current(&saved_second),
        ];
        let current_columns = vec![
            saved_first.clone(),
            saved_second.clone(),
            CurrentQueryColumnV1::new(
                Some("stable-3".to_string()),
                "third".to_string(),
                2,
                ColumnValueTypeV1::Text,
            ),
        ];

        let reconciled = reconcile_query_table_columns(&saved_columns, &current_columns);

        assert_eq!(reconciled.len(), 3);
        assert_eq!(reconciled[0].id, "source:stable-1");
        assert_eq!(reconciled[1].id, "source:stable-2");
        assert_eq!(reconciled[2].id, "source:stable-3");
    }

    #[test]
    fn reconcile_query_table_columns_appends_unmatched_columns_in_result_order() {
        let saved_columns = vec![saved_query_table_column_from_current(
            &CurrentQueryColumnV1::new(
                Some("stable-1".to_string()),
                "first".to_string(),
                0,
                ColumnValueTypeV1::Text,
            ),
        )];
        let current_columns = vec![
            CurrentQueryColumnV1::new(
                Some("stable-1".to_string()),
                "first".to_string(),
                0,
                ColumnValueTypeV1::Text,
            ),
            CurrentQueryColumnV1::new(None, "second".to_string(), 1, ColumnValueTypeV1::Text),
            CurrentQueryColumnV1::new(None, "third".to_string(), 2, ColumnValueTypeV1::Text),
        ];

        let reconciled = reconcile_query_table_columns(&saved_columns, &current_columns);

        assert_eq!(reconciled.len(), 3);
        assert_eq!(reconciled[0].id, "source:stable-1");
        assert_eq!(reconciled[1].label, "second");
        assert_eq!(reconciled[2].label, "third");
    }

    #[test]
    fn new_columns_inherit_a_uniform_header_and_body_style() {
        let mut styled = crate::app_settings::TableTextStylePreference::default();
        styled.enabled = true;
        styled.style.bold = true;
        let mut saved = Vec::new();
        for (index, name) in ["a", "b"].iter().enumerate() {
            let mut column = saved_query_table_column_from_current(&CurrentQueryColumnV1::new(
                None,
                name.to_string(),
                index,
                ColumnValueTypeV1::Text,
            ));
            column.header_style = styled.clone();
            saved.push(column);
        }
        let current = vec![
            CurrentQueryColumnV1::new(None, "a".to_string(), 0, ColumnValueTypeV1::Text),
            CurrentQueryColumnV1::new(None, "b".to_string(), 1, ColumnValueTypeV1::Text),
            CurrentQueryColumnV1::new(None, "c".to_string(), 2, ColumnValueTypeV1::Text),
        ];
        let reconciled = reconcile_query_table_columns(&saved, &current);
        assert_eq!(reconciled[2].header_style, styled);
        // Body styles were uniform (default) so the new column keeps the same default.
        assert_eq!(reconciled[2].body_style, reconciled[0].body_style);

        // Mixed header styles are not inherited.
        saved[1].header_style = crate::app_settings::TableTextStylePreference::default();
        let reconciled = reconcile_query_table_columns(&saved, &current);
        assert_ne!(reconciled[2].header_style, styled);
    }

    #[test]
    fn reconcile_query_table_columns_preserves_existing_styles_for_matched_columns() {
        let mut saved_column = saved_query_table_column_from_current(&CurrentQueryColumnV1::new(
            Some("stable-1".to_string()),
            "first".to_string(),
            0,
            ColumnValueTypeV1::Text,
        ));
        saved_column.header_style.enabled = true;
        saved_column.header_style.style.font_family = Some("Liberation Serif".to_string());
        saved_column.body_style.enabled = true;
        saved_column.body_style.style.size_pt = Some(11.0);
        saved_column.width = 222.0;
        let saved_columns = vec![saved_column.clone()];
        let current_columns = vec![CurrentQueryColumnV1::new(
            Some("stable-1".to_string()),
            "renamed".to_string(),
            0,
            ColumnValueTypeV1::Text,
        )];

        let reconciled = reconcile_query_table_columns(&saved_columns, &current_columns);

        assert_eq!(reconciled.len(), 1);
        assert_eq!(reconciled[0].header_style, saved_column.header_style);
        assert_eq!(reconciled[0].body_style, saved_column.body_style);
        assert_eq!(reconciled[0].width, 222.0);
        assert_eq!(reconciled[0].id, "source:stable-1");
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
            "saved-index".to_string(),
            "missing".to_string(),
            "Missing".to_string(),
        );
        column.last_seen_index = Some(2);
        let current_columns = vec![
            CurrentQueryColumnV1::new(None, "first".to_string(), 0, ColumnValueTypeV1::Text),
            CurrentQueryColumnV1::new(None, "second".to_string(), 1, ColumnValueTypeV1::Text),
            CurrentQueryColumnV1::new(None, "third".to_string(), 2, ColumnValueTypeV1::Text),
        ];

        /*
         * Saved index fallback is weaker than name matching, but it should still
         * keep a stable column attached when the query shape has stayed close
         * enough that the position remains trustworthy.
         */
        assert_eq!(
            match_query_column(&column, &current_columns),
            QueryColumnMatchV1::Matched { current_index: 2 }
        );
    }

    #[test]
    fn match_query_column_returns_missing_when_last_seen_index_is_out_of_range() {
        let mut column = QueryTableColumnV1::field(
            "saved-index".to_string(),
            "missing".to_string(),
            "Missing".to_string(),
        );
        column.last_seen_index = Some(9);
        let current_columns = vec![CurrentQueryColumnV1::new(
            None,
            "first".to_string(),
            0,
            ColumnValueTypeV1::Text,
        )];

        /*
         * When the query changed too much, the matcher should fail safely instead
         * of guessing and wiring the style onto the wrong column.
         */
        assert_eq!(
            match_query_column(&column, &current_columns),
            QueryColumnMatchV1::Missing
        );
    }

    #[test]
    fn refresh_query_table_columns_appends_new_current_columns_after_saved_columns() {
        let mut saved_columns = vec![saved_query_table_column_from_current(
            &CurrentQueryColumnV1::new(
                Some("stable-1".to_string()),
                "first".to_string(),
                0,
                ColumnValueTypeV1::Text,
            ),
        )];
        let current_columns = vec![
            CurrentQueryColumnV1::new(
                Some("stable-1".to_string()),
                "first".to_string(),
                0,
                ColumnValueTypeV1::Text,
            ),
            CurrentQueryColumnV1::new(
                Some("stable-2".to_string()),
                "second".to_string(),
                1,
                ColumnValueTypeV1::Text,
            ),
        ];

        refresh_query_table_columns(&mut saved_columns, &current_columns);

        assert_eq!(saved_columns.len(), 2);
        assert_eq!(saved_columns[1].id, "source:stable-2");
    }

    #[test]
    fn refresh_query_table_columns_updates_last_seen_index_without_renaming_saved_column() {
        let mut saved_columns = vec![saved_query_table_column_from_current(
            &CurrentQueryColumnV1::new(
                Some("stable-1".to_string()),
                "first".to_string(),
                0,
                ColumnValueTypeV1::Text,
            ),
        )];
        saved_columns[0].id = "custom-stable".to_string();
        let current_columns = vec![CurrentQueryColumnV1::new(
            Some("stable-1".to_string()),
            "renamed".to_string(),
            4,
            ColumnValueTypeV1::Text,
        )];

        refresh_query_table_columns(&mut saved_columns, &current_columns);

        assert_eq!(saved_columns[0].last_seen_index, Some(4));
        assert_eq!(saved_columns[0].label, "first");
    }
}
