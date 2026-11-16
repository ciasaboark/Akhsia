//! Inspector controls for column formats, column arrangement and table borders.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::child::{QueryTableChildKindV1, QueryTableChildSelectionV1, update_query_table_frame};
use crate::formatting::{ColumnDataFormatV1, TemporalKind};
use crate::ui::format_preferences::{
    boolean_format_group, duration_format_group, number_format_group, string_format_group,
    temporal_format_group,
};
use crate::ui::workspace::page_layout::editor::color_section::colors_section;
use crate::ui::workspace::page_layout::editor::panel_rows::{card_row, choice_row, spin_row};
use crate::state::{
    EditHistory, LengthV1, PageObjectV1, QueryTableFrameObjectV1, StrokeDashV1, StrokeV1,
    TableBordersV1,
};
use crate::ui::workspace::page_layout::editor::PageEditorEdit;
use crate::ui::workspace::page_layout::editor::color_section::background_color_row;
use crate::ui::confirmation_dialog::{ConfirmationDialog, build_confirmation};
use adw::prelude::*;

/// Everything needed to edit the selected table and redraw the canvas.
#[derive(Clone)]
pub(crate) struct TableEditContext {
    pub(crate) objects: Rc<RefCell<Vec<PageObjectV1>>>,
    pub(crate) history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    pub(crate) history_changed: Rc<dyn Fn(bool, bool, bool)>,
    pub(crate) objects_changed: Rc<dyn Fn()>,
    pub(crate) object_id: String,
    pub(crate) canvas: gtk::DrawingArea,
}

impl TableEditContext {
    /// Applies one recorded edit to the table and redraws.
    fn update(&self, change: impl FnOnce(&mut QueryTableFrameObjectV1)) {
        update_query_table_frame(
            &self.objects,
            &self.history,
            &self.history_changed,
            &self.objects_changed,
            &self.object_id,
            change,
        );
        self.canvas.queue_draw();
    }
}

/// The data types a column can be set to; Autodetect comes first.
const DATA_TYPES: [&str; 8] = ["Autodetect", "Number", "Date", "Time", "Date-Time", "Duration", "Boolean", "String"];

/// The format a freshly chosen data type starts with: its type, inheriting the application format.
fn data_format_for_type(index: u32) -> ColumnDataFormatV1 {
    match index {
        1 => ColumnDataFormatV1::Number { format: None },
        2 => ColumnDataFormatV1::Date { format: None },
        3 => ColumnDataFormatV1::Time { format: None },
        4 => ColumnDataFormatV1::DateTime { format: None },
        5 => ColumnDataFormatV1::Duration { format: None },
        6 => ColumnDataFormatV1::Boolean { format: None },
        7 => ColumnDataFormatV1::String { format: None },
        _ => ColumnDataFormatV1::Autodetect,
    }
}

/// The row of the data type list a column's format selects.
fn data_type_index(format: &ColumnDataFormatV1) -> u32 {
    match format {
        ColumnDataFormatV1::Autodetect => 0,
        ColumnDataFormatV1::Number { .. } => 1,
        ColumnDataFormatV1::Date { .. } => 2,
        ColumnDataFormatV1::Time { .. } => 3,
        ColumnDataFormatV1::DateTime { .. } => 4,
        ColumnDataFormatV1::Duration { .. } => 5,
        ColumnDataFormatV1::Boolean { .. } => 6,
        ColumnDataFormatV1::String { .. } => 7,
    }
}

/// Builds the Format card for a data type, reporting each change as a complete column format.
///
/// Its first choice, Default, inherits the application's format for the type.
fn format_group_for(format: &ColumnDataFormatV1, apply: Rc<dyn Fn(ColumnDataFormatV1)>) -> Option<adw::PreferencesGroup> {
    let description = "";
    Some(match format {
        ColumnDataFormatV1::Autodetect => return None,
        ColumnDataFormatV1::Number { format } => number_format_group(
            "Format",
            description,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::Number { format })),
        ),
        ColumnDataFormatV1::Date { format } => temporal_format_group(
            "Format",
            description,
            TemporalKind::Date,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::Date { format })),
        ),
        ColumnDataFormatV1::Time { format } => temporal_format_group(
            "Format",
            description,
            TemporalKind::Time,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::Time { format })),
        ),
        ColumnDataFormatV1::DateTime { format } => temporal_format_group(
            "Format",
            description,
            TemporalKind::DateTime,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::DateTime { format })),
        ),
        ColumnDataFormatV1::Duration { format } => duration_format_group(
            "Format",
            description,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::Duration { format })),
        ),
        ColumnDataFormatV1::Boolean { format } => boolean_format_group(
            "Format",
            description,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::Boolean { format })),
        ),
        ColumnDataFormatV1::String { format } => string_format_group(
            "Format",
            description,
            format.as_ref(),
            true,
            Rc::new(move |format| apply(ColumnDataFormatV1::String { format })),
        ),
    })
}

/// Appends the Data Type card, and the Format card for an explicit type, for the selected columns.
///
/// The type defaults to Autodetect. An explicit type adds a Format card whose first choice,
/// Default, inherits the application's format for that type.
pub(crate) fn append_column_format_controls(
    root: &gtk::Box,
    context: &TableEditContext,
    selection: &QueryTableChildSelectionV1,
    initial: &ColumnDataFormatV1,
) {
    let type_group = adw::PreferencesGroup::builder().title("Data").build();
    let type_row = choice_row("Data Type", &DATA_TYPES, data_type_index(initial));
    type_group.add(&type_row);
    root.append(&type_group);
    let format_slot = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&format_slot);

    let apply: Rc<dyn Fn(ColumnDataFormatV1)> = {
        let context = context.clone();
        let indices = selection.column_indices.clone();
        Rc::new(move |format| {
            let indices = indices.clone();
            context.update(move |table| {
                for index in &indices {
                    if let Some(column) = table.table.columns.get_mut(*index) {
                        column.format = format.clone();
                    }
                }
            });
        })
    };
    let rebuild: Rc<dyn Fn(&ColumnDataFormatV1)> = {
        let (format_slot, apply) = (format_slot.clone(), apply.clone());
        Rc::new(move |format| {
            while let Some(child) = format_slot.first_child() {
                format_slot.remove(&child);
            }
            if let Some(group) = format_group_for(format, apply.clone()) {
                format_slot.append(&group);
            }
        })
    };
    rebuild(initial);
    let current = Rc::new(std::cell::Cell::new(data_type_index(initial)));
    type_row.connect_selected_notify(move |row| {
        // Setting the model reports the selection again; only a different type is a change.
        if row.selected() == current.get() {
            return;
        }
        current.set(row.selected());
        let format = data_format_for_type(row.selected());
        apply(format.clone());
        rebuild(&format);
    });
}

/// Appends the footer buttons that apply a style to every column and shift the selected column.
pub(crate) fn append_column_arrangement_controls(
    root: &gtk::Box,
    context: &TableEditContext,
    selection: &QueryTableChildSelectionV1,
    go_to_table: Rc<dyn Fn()>,
) {
    let label = match selection.kind {
        QueryTableChildKindV1::HeaderCell => "Apply Style to Whole Header",
        QueryTableChildKindV1::Column => "Apply Style to All Body Columns",
    };
    let apply_all = gtk::Button::with_label(label);
    apply_all.set_tooltip_text(Some("Copy this style to every column"));
    let apply_context = context.clone();
    let apply_selection = selection.clone();
    apply_all.connect_clicked(move |_| {
        let Some(source) = apply_selection.column_indices.first().copied() else { return };
        let kind = apply_selection.kind.clone();
        apply_context.update(move |table| {
            let Some(column) = table.table.columns.get(source) else { return };
            let style = match kind {
                QueryTableChildKindV1::HeaderCell => column.header_style.clone(),
                QueryTableChildKindV1::Column => column.body_style.clone(),
            };
            for column in &mut table.table.columns {
                match kind {
                    QueryTableChildKindV1::HeaderCell => column.header_style = style.clone(),
                    QueryTableChildKindV1::Column => column.body_style = style.clone(),
                }
            }
        });
    });
    root.append(&apply_all);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.set_homogeneous(true);
    for (label, step) in [("Shift Left", -1isize), ("Shift Right", 1isize)] {
        let button = gtk::Button::with_label(label);
        button.set_tooltip_text(Some("Move the column one place over"));
        let context = context.clone();
        let selection = selection.clone();
        let go_to_table = go_to_table.clone();
        button.connect_clicked(move |_| {
            let Some(index) = selection.column_indices.first().copied() else { return };
            context.update(|table| move_visible_column(&mut table.table.columns, index, step));
            go_to_table();
        });
        row.append(&button);
    }
    root.append(&row);

}

/// Swaps a visible column with the next visible column in the given direction.
pub(crate) fn move_visible_column(
    columns: &mut [crate::state::QueryTableColumnV1],
    index: usize,
    step: isize,
) {
    if index >= columns.len() {
        return;
    }
    let mut target = index as isize + step;
    while target >= 0 && (target as usize) < columns.len() && !columns[target as usize].visible {
        target += step;
    }
    if target < 0 || target as usize >= columns.len() {
        return;
    }
    columns.swap(index, target as usize);
}

/// Appends the "Borders" card: one expandable row per border, with its color, width and style.
pub(crate) fn append_borders_controls(
    root: &gtk::Box,
    context: &TableEditContext,
    borders: &TableBordersV1,
) {
    let group = adw::PreferencesGroup::builder().title("Borders").build();
    type Accessor = fn(&mut TableBordersV1) -> &mut Option<StrokeV1>;
    let rows: [(&str, &Option<StrokeV1>, Accessor); 4] = [
        ("Outer", &borders.outer, |b| &mut b.outer),
        ("Between columns", &borders.between_columns, |b| &mut b.between_columns),
        ("Header / body", &borders.header_body, |b| &mut b.header_body),
        ("Between rows", &borders.between_rows, |b| &mut b.between_rows),
    ];
    for (label, current, accessor) in rows {
        let expander = adw::ExpanderRow::builder()
            .title(label)
            .show_enable_switch(true)
            .enable_expansion(current.is_some())
            .build();
        let stroke = current.clone().unwrap_or_else(|| StrokeV1 {
            color: "#6b7280".to_string(),
            width: LengthV1::points(0.75),
            ..StrokeV1::default()
        });
        let color = crate::ui::blueprint::color_setting_row::AkhColorSettingRow::configured(
            "Color",
            false,
            false,
            Some(&stroke.color),
        );
        let width = spin_row("Width (pt)", crate::state::length_to_points(stroke.width), 0.25, 8.0, 0.25, 2);
        let dash = choice_row(
            "Style",
            &["Solid", "Dashed", "Dotted"],
            match stroke.dash {
                StrokeDashV1::Solid => 0,
                StrokeDashV1::Dashed => 1,
                StrokeDashV1::Dotted => 2,
            },
        );
        expander.add_row(&card_row(&color));
        expander.add_row(&width);
        expander.add_row(&dash);

        let state = Rc::new(RefCell::new((stroke.color.clone(), stroke.width)));
        let apply = {
            let (expander, color, width, dash) = (expander.clone(), color.clone(), width.clone(), dash.clone());
            let context = context.clone();
            let _ = &state;
            Rc::new(move || {
                let value = expander.enables_expansion().then(|| StrokeV1 {
                    color: color.hex().unwrap_or_else(|| "#6b7280".to_string()),
                    width: LengthV1::points(width.value()),
                    dash: match dash.selected() {
                        1 => StrokeDashV1::Dashed,
                        2 => StrokeDashV1::Dotted,
                        _ => StrokeDashV1::Solid,
                    },
                    ..StrokeV1::default()
                });
                context.update(move |table| *accessor(&mut table.table.borders) = value);
            })
        };
        {
            let apply = apply.clone();
            expander.connect_enable_expansion_notify(move |_| apply());
        }
        {
            let apply = apply.clone();
            color.connect_hex_changed(move |_| apply());
        }
        {
            let apply = apply.clone();
            width.connect_value_notify(move |_| apply());
        }
        dash.connect_selected_notify(move |_| apply());
        group.add(&expander);
    }
    root.append(&group);
}

/// Appends the fill behind the whole table, which stays transparent until a color is picked.
pub(crate) fn append_table_background_controls(
    root: &gtk::Box,
    context: &TableEditContext,
    background_color: Option<&str>,
) {
    let background = background_color_row(background_color);
    let context = context.clone();
    background.connect_hex_changed(move |value| {
        context.update(move |table| table.table.background_color = value);
    });
    root.append(&colors_section(&[&background]));
}

/// Re-binds a table to another query: per-column styling is dropped and columns are rebuilt
/// from the new query's fields, then sized to fit their header text and data.
///
/// Borders, the header height and the widget's size are kept.
pub(crate) fn rebind_table_to_query(
    table: &mut QueryTableFrameObjectV1,
    query: &crate::ui::workspace::page_layout::common::layout_adapter::AvailableQuery,
    table_width: f64,
    table_height: f64,
) {
    use crate::ui::workspace::page_layout::common::query_table_matching::reconcile_query_table_columns;
    use crate::ui::workspace::page_layout::renderer::cairo_draw::{
        measure_column_fit_width, measure_header_fit_height,
    };
    table.query_id = query.uuid.to_string();
    let current = query
        .result
        .as_ref()
        .map(|result| result.current_query_columns())
        .unwrap_or_default();
    table.table.columns = reconcile_query_table_columns(&[], &current);
    for column in &mut table.table.columns {
        column.width = 100.0;
    }
    for index in 0..table.table.columns.len() {
        let width = measure_column_fit_width(table, table_width, index, query.result.as_deref());
        table.table.columns[index].width = width;
    }
    // A header that was made taller stays within what the new widths need.
    let fitted = measure_header_fit_height(table, table_height);
    table.table.header_height = table.table.header_height.min(fitted.max(crate::state::DEFAULT_TABLE_HEADER_HEIGHT_POINTS));
}

/// Appends the "Query" drop-down that binds the table to a report query.
///
/// Changing the query asks first, because per-column styling is lost. "No query assigned" is a
/// choice of its own: it clears the reference, and the table then shows no data. A stored query
/// that no longer exists is reported in red and the selector falls back to "No query assigned".
pub(crate) fn append_query_binding_controls(
    root: &gtk::Box,
    context: &TableEditContext,
    current_query_id: &str,
) {
    use crate::ui::workspace::page_layout::common::layout_adapter::available_queries;
    let queries = available_queries();
    if queries.is_empty() {
        return;
    }
    let group = adw::PreferencesGroup::builder().title("Query").build();
    let current_query = crate::state::parse_query_id(current_query_id);
    let exists = queries.iter().any(|query| Some(query.uuid) == current_query);
    if !current_query_id.trim().is_empty() && !exists {
        group.set_description(Some("Assigned query no longer exists"));
        group.add_css_class("error");
    }
    // The first entry stands for a table that has no query.
    let mut names: Vec<&str> = vec!["No query assigned"];
    names.extend(queries.iter().map(|query| query.name.as_str()));
    let current_index_for_row = queries
        .iter()
        .position(|query| Some(query.uuid) == current_query)
        .map_or(0, |position| position + 1);
    let drop = choice_row("Query", &names, current_index_for_row as u32);
    let current_index = queries
        .iter()
        .position(|query| Some(query.uuid) == current_query)
        .map_or(0, |position| position + 1);
    drop.set_tooltip_text(Some("The report query this table shows"));
    let reverting = Rc::new(std::cell::Cell::new(false));
    let selected = Rc::new(std::cell::Cell::new(current_index));
    {
        let context = context.clone();
        let reverting = reverting.clone();
        let selected = selected.clone();
        drop.connect_selected_notify(move |drop| {
            if reverting.get() {
                return;
            }
            let new_index = drop.selected() as usize;
            let previous = selected.get();
            if new_index == previous {
                return;
            }
            let Some(query) = new_index.checked_sub(1).and_then(|index| queries.get(index)).cloned() else {
                // "No query assigned": clear the reference and redraw straight away.
                selected.set(0);
                context.update(|table| table.query_id = String::new());
                crate::ui::workspace::page_layout::editor::request_sidebar_refresh();
                return;
            };
            let (table_width, table_height) = context
                .objects
                .borrow()
                .iter()
                .find(|object| object.id == context.object_id)
                .map(|object| {
                    let rect = object.top_left_rect();
                    (crate::state::length_to_points(rect.width), crate::state::length_to_points(rect.height))
                })
                .unwrap_or((540.0, 360.0));
            let revert = {
                let drop = drop.clone();
                let reverting = reverting.clone();
                move || {
                    reverting.set(true);
                    drop.set_selected(previous as u32);
                    reverting.set(false);
                }
            };
            let query_name = query.name.clone();
            let apply = {
                let context = context.clone();
                let selected = selected.clone();
                move || {
                    selected.set(new_index);
                    let query = query.clone();
                    context.update(move |table| rebind_table_to_query(table, &query, table_width, table_height));
                    crate::ui::workspace::page_layout::editor::request_sidebar_refresh();
                }
            };
            // An unbound table has no styling to lose, so it binds without asking.
            if previous == 0 {
                apply();
                return;
            }
            let Some(parent) = drop.root().and_then(|root| root.downcast::<gtk::Window>().ok()) else {
                revert();
                return;
            };
            build_change_query_dialog(&parent, &query_name, apply, revert).window.present();
        });
    }
    group.add(&drop);
    root.append(&group);
}

/// Builds the table-query confirmation. Cancel and other dismissals restore the query selector;
/// only Change Query applies the new binding and its associated styling reset.
fn build_change_query_dialog(
    parent: &gtk::Window,
    query_name: &str,
    on_change: impl Fn() + 'static,
    on_cancel: impl Fn() + 'static,
) -> ConfirmationDialog {
    build_confirmation(Some(parent), &format!("Change this table’s query to {query_name}?"),
        "Styling applied to individual header cells and columns will be removed. Columns will be resized to fit the new data.\n\nTable borders and the widget’s size will be kept.",
        "Change Query", false, on_change, on_cancel)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use super::{move_visible_column, rebind_table_to_query};
    use relm4::gtk;

    /// Names may contain markup characters. Confirming must apply the change once, whereas
    /// Cancel or a window dismissal must restore the original query without applying anything.
    #[gtk::test]
    fn change_query_confirmation_resolves_only_the_chosen_action() {
        adw::init().unwrap();
        use super::*;
        let parent = gtk::Window::new();
        for action in [0, 1, 2] {
            let changed = Rc::new(Cell::new(0));
            let cancelled = Rc::new(Cell::new(0));
            let change_count = changed.clone();
            let cancel_count = cancelled.clone();
            let dialog = build_change_query_dialog(&parent, "Sales <2026> & Orders",
                move || change_count.set(change_count.get() + 1),
                move || cancel_count.set(cancel_count.get() + 1));
            dialog.window.present();
            assert_eq!(dialog.alert.heading().as_deref(), Some("Change this table’s query to Sales <2026> & Orders?"));
            match action {
                0 => crate::ui::confirmation_dialog::response_button(&dialog.window, "Cancel").emit_clicked(),
                1 => crate::ui::confirmation_dialog::response_button(&dialog.window, "Change Query").emit_clicked(),
                _ => dialog.window.close(),
            }
            assert_eq!(changed.get(), i32::from(action == 1));
            assert_eq!(cancelled.get(), i32::from(action != 1));
            assert!(!dialog.window.is_visible());
        }
    }

    #[test]
    fn rebinding_drops_column_styling_keeps_borders_and_refits_widths() {
        use crate::state::{QueryResult, QueryTableFrameObjectV1, QueryTableObjectV1, ResultCell, ResultColumn, ResultRow};
        use crate::ui::workspace::page_layout::common::layout_adapter::AvailableQuery;
        let mut table = QueryTableFrameObjectV1 {
            query_id: "ad4a2880-62d3-509e-a27f-80b890cda47a".to_string(),
            table: QueryTableObjectV1::new(),
        };
        let mut styled = QueryTableColumnV1::field("old".into(), "old".into(), "Custom label".into());
        styled.header_style.enabled = true;
        styled.width = 400.0;
        table.table.columns.push(styled);
        let borders = table.table.borders.clone();
        let result = QueryResult {
            columns: vec![
                ResultColumn::new("id".into(), None),
                ResultColumn::new("a_rather_long_description".into(), None),
            ],
            rows: vec![ResultRow { values: vec![ResultCell::value("1".into()), ResultCell::value("short".into())] }],
            row_count: 1,
        };
        let query = AvailableQuery {
            name: "New".to_string(),
            uuid: uuid::Uuid::new_v4(),
            result: Some(std::rc::Rc::new(result)),
            database_label: None,
        };
        rebind_table_to_query(&mut table, &query, 540.0, 360.0);
        assert_eq!(table.query_uuid(), Some(query.uuid));
        assert_eq!(table.table.columns.len(), 2);
        assert!(table.table.columns.iter().all(|column| !column.header_style.enabled && column.width < 400.0));
        assert!(table.table.columns[1].width > table.table.columns[0].width, "long header needs more room");
        assert_eq!(table.table.borders, borders);
    }
    use crate::state::QueryTableColumnV1;

    fn columns(visibility: &[bool]) -> Vec<QueryTableColumnV1> {
        visibility
            .iter()
            .enumerate()
            .map(|(index, visible)| {
                let mut column =
                    QueryTableColumnV1::field(format!("c{index}"), format!("f{index}"), format!("L{index}"));
                column.visible = *visible;
                column
            })
            .collect()
    }

    #[test]
    fn moving_a_column_skips_hidden_neighbors() {
        let mut columns = columns(&[true, false, true]);
        move_visible_column(&mut columns, 0, 1);
        let ids: Vec<&str> = columns.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["c2", "c1", "c0"]);
    }

    #[test]
    fn moving_past_the_ends_does_nothing() {
        let mut columns = columns(&[true, true]);
        move_visible_column(&mut columns, 0, -1);
        move_visible_column(&mut columns, 1, 1);
        let ids: Vec<&str> = columns.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["c0", "c1"]);
    }
}
