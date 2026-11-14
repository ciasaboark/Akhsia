//! Inspector controls for column formats, column arrangement and table borders.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::child::{QueryTableChildKindV1, QueryTableChildSelectionV1, update_query_table_frame};
use crate::state::column_format::ColumnFormatV1;
use crate::state::{
    EditHistory, LengthV1, PageObjectV1, QueryTableFrameObjectV1, StrokeDashV1, StrokeV1,
    TableBordersV1,
};
use crate::ui::workspace::page_layout::common::color::{
    hex_from_rgba, new_color_button, rgba_from_hex,
};
use crate::ui::workspace::page_layout::editor::PageEditorEdit;
use crate::ui::workspace::page_layout::editor::color_section::background_color_row;
use crate::ui::workspace::page_layout::editor::inspector::field_label;
use crate::ui::icon_dialog::{CHANGE_QUERY_ARTWORK, IconDialog, build_icon_dialog, dialog_question, dialog_text};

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

const FORMAT_KINDS: [&str; 5] = ["General", "Number", "Currency", "Percent", "Date"];

/// Splits a format into the control values: kind index, decimals, thousands, text.
fn format_control_values(format: &ColumnFormatV1) -> (u32, u8, bool, String) {
    match format {
        ColumnFormatV1::General => (0, 2, true, String::new()),
        ColumnFormatV1::Number { decimals, thousands } => (1, *decimals, *thousands, String::new()),
        ColumnFormatV1::Currency { symbol, decimals } => (2, *decimals, true, symbol.clone()),
        ColumnFormatV1::Percent { decimals } => (3, *decimals, false, String::new()),
        ColumnFormatV1::Date { pattern } => (4, 2, false, pattern.clone()),
    }
}

/// Builds a format from the control values.
fn format_from_control_values(kind: u32, decimals: u8, thousands: bool, text: &str) -> ColumnFormatV1 {
    match kind {
        1 => ColumnFormatV1::Number { decimals, thousands },
        2 => ColumnFormatV1::Currency {
            symbol: if text.is_empty() { "$".to_string() } else { text.to_string() },
            decimals,
        },
        3 => ColumnFormatV1::Percent { decimals },
        4 => ColumnFormatV1::Date {
            pattern: if text.is_empty() { "yyyy-MM-dd".to_string() } else { text.to_string() },
        },
        _ => ColumnFormatV1::General,
    }
}

/// Appends the data-format controls for the selected columns.
pub(crate) fn append_column_format_controls(
    root: &gtk::Box,
    context: &TableEditContext,
    selection: &QueryTableChildSelectionV1,
    initial: &ColumnFormatV1,
) {
    root.append(&field_label("Data Format"));
    let (kind, decimals, thousands, text) = format_control_values(initial);
    let kind_drop = gtk::DropDown::from_strings(&FORMAT_KINDS);
    kind_drop.set_selected(kind);
    let decimals_spin = gtk::SpinButton::with_range(0.0, 10.0, 1.0);
    decimals_spin.set_value(f64::from(decimals));
    decimals_spin.set_tooltip_text(Some("Decimal places"));
    let thousands_check = gtk::CheckButton::with_label("Thousands separator");
    thousands_check.set_active(thousands);
    let text_entry = gtk::Entry::new();
    text_entry.set_text(&text);
    text_entry.set_tooltip_text(Some(
        "Currency symbol, or a date pattern using yyyy, MM, MMM, MMMM, dd, HH, mm, ss",
    ));

    let refresh_visibility = {
        let (decimals_spin, thousands_check, text_entry, kind_drop) = (
            decimals_spin.clone(),
            thousands_check.clone(),
            text_entry.clone(),
            kind_drop.clone(),
        );
        Rc::new(move || {
            let kind = kind_drop.selected();
            decimals_spin.set_visible(matches!(kind, 1..=3));
            thousands_check.set_visible(kind == 1);
            text_entry.set_visible(matches!(kind, 2 | 4));
            text_entry.set_placeholder_text(Some(if kind == 2 { "Symbol, e.g. $" } else { "Pattern, e.g. MM/dd/yyyy" }));
        })
    };
    refresh_visibility();

    let apply = {
        let (kind_drop, decimals_spin, thousands_check, text_entry) = (
            kind_drop.clone(),
            decimals_spin.clone(),
            thousands_check.clone(),
            text_entry.clone(),
        );
        let context = context.clone();
        let selection = selection.clone();
        let refresh_visibility = refresh_visibility.clone();
        Rc::new(move || {
            refresh_visibility();
            let format = format_from_control_values(
                kind_drop.selected(),
                decimals_spin.value() as u8,
                thousands_check.is_active(),
                text_entry.text().as_str(),
            );
            let indices = selection.column_indices.clone();
            context.update(move |table| {
                for index in &indices {
                    if let Some(column) = table.table.columns.get_mut(*index) {
                        column.format = format.clone();
                    }
                }
            });
        })
    };
    {
        let apply = apply.clone();
        kind_drop.connect_selected_notify(move |_| apply());
    }
    {
        let apply = apply.clone();
        decimals_spin.connect_value_changed(move |_| apply());
    }
    {
        let apply = apply.clone();
        thousands_check.connect_toggled(move |_| apply());
    }
    text_entry.connect_changed(move |_| apply());

    root.append(&kind_drop);
    root.append(&decimals_spin);
    root.append(&thousands_check);
    root.append(&text_entry);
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

/// Appends the four border editors for the table.
pub(crate) fn append_borders_controls(
    root: &gtk::Box,
    context: &TableEditContext,
    borders: &TableBordersV1,
) {
    root.append(&field_label("Borders"));
    type Accessor = fn(&mut TableBordersV1) -> &mut Option<StrokeV1>;
    let rows: [(&str, &Option<StrokeV1>, Accessor); 4] = [
        ("Outer", &borders.outer, |b| &mut b.outer),
        ("Between columns", &borders.between_columns, |b| &mut b.between_columns),
        ("Header / body", &borders.header_body, |b| &mut b.header_body),
        ("Between rows", &borders.between_rows, |b| &mut b.between_rows),
    ];
    for (label, current, accessor) in rows {
        let enabled = gtk::CheckButton::with_label(label);
        enabled.set_active(current.is_some());
        let stroke = current.clone().unwrap_or_else(|| StrokeV1 {
            color: "#6b7280".to_string(),
            width: LengthV1::points(0.75),
            ..StrokeV1::default()
        });
        let color = crate::ui::workspace::page_layout::common::color::new_color_button(false);
        color.set_rgba(&rgba_from_hex(&stroke.color));
        let width = gtk::SpinButton::with_range(0.25, 8.0, 0.25);
        width.set_digits(2);
        width.set_value(crate::state::length_to_points(stroke.width));
        width.set_tooltip_text(Some("Width in points"));
        let dash = gtk::DropDown::from_strings(&["Solid", "Dashed", "Dotted"]);
        dash.set_selected(match stroke.dash {
            StrokeDashV1::Solid => 0,
            StrokeDashV1::Dashed => 1,
            StrokeDashV1::Dotted => 2,
        });

        let apply = {
            let (enabled, color, width, dash) =
                (enabled.clone(), color.clone(), width.clone(), dash.clone());
            let context = context.clone();
            Rc::new(move || {
                let value = enabled.is_active().then(|| StrokeV1 {
                    color: hex_from_rgba(&color.rgba()),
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
            enabled.connect_toggled(move |_| apply());
        }
        {
            let apply = apply.clone();
            color.connect_rgba_notify(move |_| apply());
        }
        {
            let apply = apply.clone();
            width.connect_value_changed(move |_| apply());
        }
        dash.connect_selected_notify(move |_| apply());

        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        enabled.set_hexpand(true);
        row.append(&enabled);
        row.append(&color);
        row.append(&width);
        row.append(&dash);
        root.append(&row);
    }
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
    root.append(&background);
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
    root.append(&field_label("Query"));
    let current_query = crate::state::parse_query_id(current_query_id);
    let exists = queries.iter().any(|query| Some(query.uuid) == current_query);
    if !current_query_id.trim().is_empty() && !exists {
        let warning = gtk::Label::new(Some("Assigned query no longer exists"));
        warning.add_css_class("error");
        warning.set_xalign(0.0);
        root.append(&warning);
    }
    // The first entry stands for a table that has no query.
    let mut names: Vec<&str> = vec!["No query assigned"];
    names.extend(queries.iter().map(|query| query.name.as_str()));
    let drop = gtk::DropDown::from_strings(&names);
    let current_index = queries
        .iter()
        .position(|query| Some(query.uuid) == current_query)
        .map_or(0, |position| position + 1);
    drop.set_selected(current_index as u32);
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
    root.append(&drop);
}

/// Builds the table-query confirmation. Cancel and other dismissals restore the query selector;
/// only Change Query applies the new binding and its associated styling reset.
fn build_change_query_dialog(
    parent: &gtk::Window,
    query_name: &str,
    on_change: impl Fn() + 'static,
    on_cancel: impl Fn() + 'static,
) -> IconDialog {
    let dialog = build_icon_dialog(Some(parent), "Change Query", CHANGE_QUERY_ARTWORK);
    let question = dialog_question("");
    question.set_markup(&format!(
        "Change this table’s query to <b>{}</b>?",
        gtk::glib::markup_escape_text(query_name),
    ));
    dialog.content.append(&question);
    dialog.content.append(&dialog_text(
        "Styling applied to individual header cells and columns will be removed. Columns will be resized to fit the new data.",
    ));
    dialog.content.append(&dialog_text("Table borders and the widget’s size will be kept."));

    let change = gtk::Button::with_label("Change Query");
    change.add_css_class("suggested-action");
    dialog.actions.append(&change);
    let changing = Rc::new(Cell::new(false));
    let resolved = Cell::new(false);
    let changing_for_button = changing.clone();
    let window = dialog.window.clone();
    change.connect_clicked(move |_| {
        changing_for_button.set(true);
        window.close();
    });
    // Every close path must resolve the pending selector choice exactly once.
    dialog.window.connect_close_request(move |_| {
        if !resolved.replace(true) {
            if changing.get() {
                on_change();
            } else {
                on_cancel();
            }
        }
        gtk::glib::Propagation::Proceed
    });
    dialog
}

#[cfg(test)]
mod tests {
    use super::{move_visible_column, rebind_table_to_query};
    use relm4::gtk;

    /// Names may contain markup characters. Confirming must apply the change once, whereas
    /// Cancel or a window dismissal must restore the original query without applying anything.
    #[gtk::test]
    fn change_query_confirmation_resolves_only_the_chosen_action() {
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
            let question = dialog.content.first_child().unwrap().downcast::<gtk::Label>().unwrap();
            assert_eq!(question.label(), "Change this table’s query to <b>Sales &lt;2026&gt; &amp; Orders</b>?");
            match action {
                0 => dialog.cancel.emit_clicked(),
                1 => dialog.actions.first_child().unwrap().downcast::<gtk::Button>().unwrap().emit_clicked(),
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
                ResultColumn { name: "id".into(), source: None },
                ResultColumn { name: "a_rather_long_description".into(), source: None },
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
