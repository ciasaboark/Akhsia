use std::cell::RefCell;
use std::rc::Rc;

use crate::app_settings::TableTextStylePreference;
use crate::state::{
    EditHistory, PageObjectKindV1, PageObjectV1, QueryTableColumnV1, QueryTableFrameObjectV1,
};
use crate::ui::workspace::page_layout::editor::selection::{SelectionState, SelectionTargetV1};
use crate::ui::workspace::page_layout::editor::{PageEditorEdit, record_page_editor_edit};

/// Identifies which nested query-table child type is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum QueryTableChildKindV1 {
    /// Header cell styling target.
    HeaderCell,
    /// Body column styling target.
    Column,
}

impl QueryTableChildKindV1 {
    /// Returns the UI label for one nested query-table child type.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::HeaderCell => "Header Cell",
            Self::Column => "Column",
        }
    }
}

/// Stores the selected query-table child scope for one widget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QueryTableChildSelectionV1 {
    /// Child kind that is currently being edited.
    pub(crate) kind: QueryTableChildKindV1,
    /// Stable column indices selected in display order.
    pub(crate) column_indices: Vec<usize>,
}

/// Updates one selected query-table object and returns the before/after snapshots if it changed.
pub(crate) fn update_query_table_frame_without_recording<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    update: F,
) -> Option<(String, QueryTableFrameObjectV1, QueryTableFrameObjectV1)>
where
    F: FnOnce(&mut QueryTableFrameObjectV1),
{
    let mut objects = objects.borrow_mut();
    let object = objects.iter_mut().find(|object| object.id == object_id)?;
    let page_id = object.page_id.clone();
    if let PageObjectKindV1::QueryTable(query_table) = &mut object.kind {
        let before = query_table.clone();
        update(query_table);
        if before != *query_table {
            return Some((page_id, before, query_table.clone()));
        }
    }
    None
}

/// Updates one selected query-table object and records the edit if it changed.
pub(crate) fn update_query_table_frame<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut QueryTableFrameObjectV1),
{
    let edit = update_query_table_frame_without_recording(objects, object_id, update);
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateQueryTable {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
}

/// Replaces the query-table payload while leaving the shared object frame unchanged.
pub(crate) fn set_query_table_frame_snapshot(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    query_table: QueryTableFrameObjectV1,
) {
    let mut objects = objects.borrow_mut();
    if let Some(object) = objects.iter_mut().find(|object| object.id == object_id)
        && matches!(object.kind, PageObjectKindV1::QueryTable(_))
    {
        object.kind = PageObjectKindV1::QueryTable(query_table);
    }
}

/// Returns the selected child scope for one query table, if the selection is nested.
pub(crate) fn query_table_child_selection(
    selection_state: &SelectionState,
    widget_id: &str,
) -> Option<QueryTableChildSelectionV1> {
    let mut kind = None;
    let mut column_indices = Vec::new();

    for target in selection_state.selected_targets() {
        let SelectionTargetV1::SubComponent {
            widget_id: target_widget_id,
            component_id,
        } = target
        else {
            continue;
        };
        if target_widget_id != widget_id {
            continue;
        }
        let Some((group, index_text)) = component_id.split_once(':') else {
            continue;
        };
        let Ok(index) = index_text.parse::<usize>() else {
            continue;
        };
        let current_kind = match group {
            "header" => QueryTableChildKindV1::HeaderCell,
            "column" => QueryTableChildKindV1::Column,
            _ => continue,
        };
        kind.get_or_insert(current_kind);
        if kind == Some(current_kind) {
            column_indices.push(index);
        }
    }

    let kind = kind?;
    if column_indices.is_empty() {
        return None;
    }
    Some(QueryTableChildSelectionV1 {
        kind,
        column_indices,
    })
}

/// Returns the table column style preference for one query-table child type.
fn query_table_column_style(
    column: &QueryTableColumnV1,
    kind: QueryTableChildKindV1,
) -> &TableTextStylePreference {
    match kind {
        QueryTableChildKindV1::HeaderCell => &column.header_style,
        QueryTableChildKindV1::Column => &column.body_style,
    }
}

/// Returns the table column style preference for one query-table child type, mutably.
fn query_table_column_style_mut(
    column: &mut QueryTableColumnV1,
    kind: QueryTableChildKindV1,
) -> &mut TableTextStylePreference {
    match kind {
        QueryTableChildKindV1::HeaderCell => &mut column.header_style,
        QueryTableChildKindV1::Column => &mut column.body_style,
    }
}

/// Applies one query-table child edit to every selected column in the current scope.
pub(crate) fn update_query_table_child_styles(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    selection: &QueryTableChildSelectionV1,
    update: impl Fn(&mut TableTextStylePreference) + Clone,
) {
    let selected_indices = selection.column_indices.clone();
    update_query_table_frame(
        objects,
        history,
        history_changed,
        objects_changed,
        object_id,
        move |query_table| {
            for index in &selected_indices {
                let Some(column) = query_table.table.columns.get_mut(*index) else {
                    continue;
                };
                let style = query_table_column_style_mut(column, selection.kind);
                style.enabled = true;
                update(style);
            }
        },
    );
}

/// Returns the stored style values for all selected query-table child columns.
pub(crate) fn query_table_child_style_values(
    query_table: &QueryTableFrameObjectV1,
    selection: &QueryTableChildSelectionV1,
) -> Vec<Option<TableTextStylePreference>> {
    selection
        .column_indices
        .iter()
        .map(|index| {
            query_table
                .table
                .columns
                .get(*index)
                .map(|column| query_table_column_style(column, selection.kind).clone())
        })
        .collect()
}

/// Returns the stored header labels for all selected query-table child columns.
pub(crate) fn query_table_child_label_values(
    query_table: &QueryTableFrameObjectV1,
    selection: &QueryTableChildSelectionV1,
) -> Vec<Option<String>> {
    selection
        .column_indices
        .iter()
        .map(|index| {
            query_table
                .table
                .columns
                .get(*index)
                .map(|column| column.label.clone())
        })
        .collect()
}

/// Returns the child-label text shown in the breadcrumb and selection tree.
pub(crate) fn query_table_child_kind_label(selected_targets: &[SelectionTargetV1]) -> &'static str {
    for target in selected_targets {
        let SelectionTargetV1::SubComponent { component_id, .. } = target else {
            continue;
        };
        let Some((group, _)) = component_id.split_once(':') else {
            continue;
        };
        return match group {
            "header" => QueryTableChildKindV1::HeaderCell.label(),
            "column" => QueryTableChildKindV1::Column.label(),
            _ => "Child Component",
        };
    }
    "Child Component"
}

/// Updates the stored header labels for every selected query-table child column.
pub(crate) fn update_query_table_child_labels(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    selection: &QueryTableChildSelectionV1,
    update: impl Fn(&mut String) + Clone,
) {
    if !matches!(selection.kind, QueryTableChildKindV1::HeaderCell) {
        return;
    }

    let selected_indices = selection.column_indices.clone();
    update_query_table_frame(
        objects,
        history,
        history_changed,
        objects_changed,
        object_id,
        move |query_table| {
            for index in &selected_indices {
                let Some(column) = query_table.table.columns.get_mut(*index) else {
                    continue;
                };
                update(&mut column.label);
            }
        },
    );
}

/// Restores one hidden query-table column to the far right of the visible list.
pub(crate) fn restore_hidden_query_table_column_to_far_right(
    query_table: &mut QueryTableFrameObjectV1,
    column_id: &str,
) -> bool {
    let Some(current_index) = query_table
        .table
        .columns
        .iter()
        .position(|candidate| candidate.id == column_id)
    else {
        return false;
    };

    let mut restored = query_table.table.columns.remove(current_index);
    restored.visible = true;
    query_table.table.columns.push(restored);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{LengthV1, PageObjectKindV1, RectV1};

    /// Confirms the breadcrumb helper uses the query-table child kind.
    #[test]
    fn query_table_child_kind_label_reports_header_and_column_labels() {
        let header_target = SelectionTargetV1::SubComponent {
            widget_id: "query_table".to_string(),
            component_id: "header:2".to_string(),
        };
        let column_target = SelectionTargetV1::SubComponent {
            widget_id: "query_table".to_string(),
            component_id: "column:4".to_string(),
        };

        assert_eq!(
            query_table_child_kind_label(&[header_target]),
            "Header Cell"
        );
        assert_eq!(query_table_child_kind_label(&[column_target]), "Column");
    }

    /// Confirms the hidden column restore helper moves the column to the far right.
    #[test]
    fn restore_hidden_query_table_column_to_far_right_appends_the_column() {
        let mut query_table = QueryTableFrameObjectV1 {
            query_name: "Sales".to_string(),
            query_uuid: None,
            table: crate::state::QueryTableObjectV1 {
header_height:  crate::state::DEFAULT_TABLE_HEADER_HEIGHT_POINTS, row_height: crate::state::DEFAULT_TABLE_ROW_HEIGHT_POINTS,
borders: Default::default(), background_color: None,
                columns: vec![
                    {
                        let mut column = QueryTableColumnV1::field(
                            "A".to_string(),
                            "a".to_string(),
                            "Alpha".to_string(),
                        );
                        column.visible = true;
                        column
                    },
                    {
                        let mut column = QueryTableColumnV1::field(
                            "B".to_string(),
                            "b".to_string(),
                            "Beta".to_string(),
                        );
                        column.visible = false;
                        column
                    },
                    {
                        let mut column = QueryTableColumnV1::field(
                            "C".to_string(),
                            "c".to_string(),
                            "Gamma".to_string(),
                        );
                        column.visible = true;
                        column
                    },
                ],
            },
        };
        let hidden_column_id = query_table.table.columns[1].id.clone();

        assert!(restore_hidden_query_table_column_to_far_right(
            &mut query_table,
            &hidden_column_id,
        ));
        assert!(query_table.table.columns[2].visible);
        assert_eq!(query_table.table.columns[2].id, hidden_column_id);
    }

    /// Confirms the child-label helper returns the current visible header labels.
    #[test]
    fn query_table_child_label_values_returns_selected_labels() {
        let query_table = QueryTableFrameObjectV1 {
            query_name: "Sales".to_string(),
            query_uuid: None,
            table: crate::state::QueryTableObjectV1 {
header_height:  crate::state::DEFAULT_TABLE_HEADER_HEIGHT_POINTS, row_height: crate::state::DEFAULT_TABLE_ROW_HEIGHT_POINTS,
borders: Default::default(), background_color: None,
                columns: vec![
                    QueryTableColumnV1::field(
                        "A".to_string(),
                        "a".to_string(),
                        "Alpha".to_string(),
                    ),
                    QueryTableColumnV1::field("B".to_string(), "b".to_string(), "Beta".to_string()),
                ],
            },
        };
        let selection = QueryTableChildSelectionV1 {
            kind: QueryTableChildKindV1::HeaderCell,
            column_indices: vec![0, 1],
        };

        assert_eq!(
            query_table_child_label_values(&query_table, &selection),
            vec![Some(String::from("Alpha")), Some(String::from("Beta"))]
        );
    }

    /// Confirms the child-label update helper writes every selected header label.
    #[test]
    fn update_query_table_child_labels_applies_header_updates_to_selected_columns() {
        let objects = Rc::new(RefCell::new(vec![PageObjectV1::new(
            "table".to_string(),
            "page".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(120.0),
                LengthV1::points(80.0),
            ),
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                query_name: "Sales".to_string(),
                query_uuid: None,
                table: crate::state::QueryTableObjectV1 {
header_height:  crate::state::DEFAULT_TABLE_HEADER_HEIGHT_POINTS, row_height: crate::state::DEFAULT_TABLE_ROW_HEIGHT_POINTS,
borders: Default::default(), background_color: None,
                    columns: vec![
                        QueryTableColumnV1::field(
                            "A".to_string(),
                            "a".to_string(),
                            "Alpha".to_string(),
                        ),
                        QueryTableColumnV1::field(
                            "B".to_string(),
                            "b".to_string(),
                            "Beta".to_string(),
                        ),
                    ],
                },
            }),
        )]));
        let history = Rc::new(RefCell::new(EditHistory::new(8)));
        let history_changed: Rc<dyn Fn(bool, bool, bool)> = Rc::new(|_, _, _| {});
        let objects_changed: Rc<dyn Fn()> = Rc::new(|| {});
        let selection = QueryTableChildSelectionV1 {
            kind: QueryTableChildKindV1::HeaderCell,
            column_indices: vec![0, 1],
        };

        update_query_table_child_labels(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            "table",
            &selection,
            |label| label.push_str(" Updated"),
        );

        let objects = objects.borrow();
        let PageObjectKindV1::QueryTable(query_table) = &objects[0].kind else {
            panic!("expected a query table");
        };
        assert_eq!(query_table.table.columns[0].label, "Alpha Updated");
        assert_eq!(query_table.table.columns[1].label, "Beta Updated");
    }
}
