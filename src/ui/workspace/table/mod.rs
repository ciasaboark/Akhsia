use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::gio;
use relm4::gtk::glib;
use relm4::gtk::pango;
use relm4::gtk::prelude::*;

use super::WorkspaceInput;
use super::common::ReportViewCapabilities;
use crate::app_settings::{
    NullDisplayMode, TableMinimapMode, TableTextStylePreference, TextStyleConfig,
};
use crate::state::{
    QueryResult, ReportSelection, ResultCell, TableSelectionMode, TextAlignmentV1,
    apply_table_selection, column_is_selected, data_cell_is_selected, header_cell_is_selected,
    next_column_gutter_selection, next_select_all_target, row_is_selected,
    selection_to_clipboard_text,
};

mod canvas_view;
mod grid;
mod minimap;
mod query_tabs;

pub(crate) use canvas_view::{apply_zoom_percent, set_zoom_reporter, zoom_with_wheel};
pub(crate) use query_tabs::build_query_tab_bar;

/// Capability declaration owned by the digital-first table layout.
pub(crate) const CAPABILITIES: ReportViewCapabilities = ReportViewCapabilities {
    supports_copy: true,
    supports_zoom: true,
    supports_selection: true,
    supports_select_all: true,
    supports_minimap: true,
    ..ReportViewCapabilities::NONE
};

/// Number of leading rows that should always be considered for column sizing.
const COLUMN_WIDTH_LEADING_ROW_SAMPLE: usize = 250;
/// Fraction of the remaining rows to sample for approximate column sizing.
const COLUMN_WIDTH_REMAINING_ROW_SAMPLE_PERCENT: usize = 5;
/// Extra pixel padding added to sampled text widths for cell chrome and spacing.
const COLUMN_WIDTH_PADDING_PX: i32 = 24;
/// Minimum width kept for very short columns so headers and cells stay readable.
const COLUMN_MIN_WIDTH_PX: i32 = 72;
/// Width of the synthetic row-selector gutter at the left edge of the table.
const ROW_SELECTOR_WIDTH_PX: i32 = 28;
/// Header hit area used to select a whole column without disturbing row recycling.
const COLUMN_SELECTOR_HIT_HEIGHT_PX: f64 = 28.0;
/// Top strip inside each header cell that selects the whole column body.
const HEADER_GUTTER_HIT_HEIGHT_PX: f64 = 8.0;
/// Lowest font point size accepted by generated table CSS.
const TABLE_STYLE_MIN_FONT_SIZE_PT: f64 = 1.0;
/// Highest font point size accepted by generated table CSS.
const TABLE_STYLE_MAX_FONT_SIZE_PT: f64 = 256.0;

/// Stores one row rendered by the virtualized digital-first table view.
#[derive(Clone, Debug)]
struct ResultRowObject {
    /// Ordered display cell values shown in the current query result row.
    values: Vec<String>,
}

/// Identifies what kind of table view cell one visible label represents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TableCellRole {
    /// Narrow synthetic selector cell used to select a whole row.
    RowSelector,
    /// Normal result-set data cell.
    Data,
}

/// Tracks one visible/recycled table cell label so selection CSS can refresh.
#[derive(Clone)]
struct TableCellBinding {
    /// Full cell container that should receive selection CSS classes.
    container: gtk::Box,
    /// Current row index assigned by the list item bind callback.
    row: Rc<Cell<usize>>,
    /// Result-set column index for data cells.
    column: usize,
    /// Cell role used to interpret row/column coordinates.
    role: TableCellRole,
}

/// Builds the table view for one structured query result.
pub(super) fn build_result_widget(
    query_result: &QueryResult,
    zoom_percent: f64,
    null_display: NullDisplayMode,
    header_style: &TableTextStylePreference,
    body_style: &TableTextStylePreference,
    show_minimap: bool,
    minimap_mode: TableMinimapMode,
    minimap_show_diff: bool,
    minimap_diff_sensitivity: f64,
    selected_elements: &[ReportSelection],
    input_sender: relm4::Sender<WorkspaceInput>,
) -> gtk::Widget {
    // The old widget based table stays reachable while the new view is being finished.
    if std::env::var_os("AKHSIA_NATIVE_TABLE").is_some() {
        return build_native_result_widget(
            query_result, zoom_percent, null_display, header_style, body_style, show_minimap, minimap_mode,
            minimap_show_diff, minimap_diff_sensitivity, selected_elements, input_sender,
        );
    }
    canvas_view::build(
        query_result, zoom_percent, null_display, header_style, body_style, show_minimap, minimap_mode,
        minimap_show_diff, minimap_diff_sensitivity, selected_elements, input_sender,
    )
}

/// Builds the widget based table renderer for one structured query result.
fn build_native_result_widget(
    query_result: &QueryResult,
    zoom_percent: f64,
    null_display: NullDisplayMode,
    header_style: &TableTextStylePreference,
    body_style: &TableTextStylePreference,
    show_minimap: bool,
    minimap_mode: TableMinimapMode,
    minimap_show_diff: bool,
    minimap_diff_sensitivity: f64,
    selected_elements: &[ReportSelection],
    input_sender: relm4::Sender<WorkspaceInput>,
) -> gtk::Widget {
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_policy(gtk::PolicyType::Always, gtk::PolicyType::Always);
    scroller.set_overlay_scrolling(false);

    if query_result.columns.is_empty() {
        scroller.set_child(Some(&build_placeholder_label(
            "The query completed without returning a result set.",
        )));
        return scroller.upcast();
    }

    let sampled_column_widths = measure_sampled_column_widths(
        &scroller,
        query_result,
        zoom_percent,
        null_display,
        body_style,
    );
    let selected_elements = Rc::new(RefCell::new(selected_elements.to_vec()));
    let anchor = Rc::new(RefCell::new(selected_elements.borrow().last().cloned()));
    let cell_bindings = Rc::new(RefCell::new(Vec::<TableCellBinding>::new()));

    let row_store = gio::ListStore::new::<glib::BoxedAnyObject>();
    for row in &query_result.rows {
        row_store.append(&glib::BoxedAnyObject::new(ResultRowObject {
            values: row
                .values
                .iter()
                .map(|value| table_cell_display_text(value, null_display))
                .collect(),
        }));
    }

    /*
     * Use NoSelection so GTK never paints its own selected row background.
     * All row/cell/column state is tracked in AppState and rendered through
     * our CSS classes, which keeps recycled rows from inheriting stale state.
     */
    let selection_model = gtk::NoSelection::new(Some(row_store.clone()));
    let column_view = gtk::ColumnView::new(Some(selection_model.clone()));
    column_view.set_hexpand(true);
    column_view.set_vexpand(true);
    column_view.add_css_class("digital-first-view");
    column_view.set_show_row_separators(false);
    column_view.set_single_click_activate(false);
    apply_table_runtime_css(
        &column_view,
        query_result.columns.len(),
        zoom_percent,
        header_style,
        body_style,
    );

    column_view.append_column(&build_row_selector_column(
        column_view.clone(),
        selected_elements.clone(),
        anchor.clone(),
        cell_bindings.clone(),
        input_sender.clone(),
    ));

    for (column_index, column) in query_result.columns.iter().enumerate() {
        let result_column = build_result_column(
            column_view.clone(),
            column.name.as_str(),
            column_index,
            sampled_column_widths[column_index],
            selected_elements.clone(),
            anchor.clone(),
            cell_bindings.clone(),
            input_sender.clone(),
        );
        column_view.append_column(&result_column);
    }
    refresh_header_selection_styles(&column_view, &selected_elements.borrow());
    {
        let column_view = column_view.clone();
        let selected_elements = selected_elements.clone();
        glib::idle_add_local_once(move || {
            refresh_header_selection_styles(&column_view, &selected_elements.borrow());
        });
    }
    install_column_header_selection(
        &column_view,
        sampled_column_widths.clone(),
        selected_elements.clone(),
        anchor.clone(),
        cell_bindings.clone(),
        input_sender.clone(),
    );

    install_table_copy_shortcut(&scroller, query_result, selected_elements.clone());
    refresh_table_selection_styles(&cell_bindings, &selected_elements.borrow());

    if show_minimap {
        let minimap_tiles = Rc::new(minimap::table_tiles(
            query_result,
            &sampled_column_widths,
            null_display,
        ));
        column_view
            .set_margin_end(minimap::MINIMAP_WIDTH_PX + minimap::MINIMAP_SCROLLBAR_MARGIN_PX);
        scroller.set_child(Some(&column_view));
        build_minimap_overlay(
            &scroller,
            &column_view,
            minimap_mode,
            minimap_show_diff,
            minimap_diff_sensitivity,
            minimap_tiles,
        )
        .upcast()
    } else {
        scroller.set_child(Some(&column_view));
        scroller.upcast()
    }
}

/// Overlays the minimap rail over reserved space inside the normal scroller.
fn build_minimap_overlay(
    scroller: &gtk::ScrolledWindow,
    column_view: &gtk::ColumnView,
    minimap_mode: TableMinimapMode,
    minimap_show_diff: bool,
    minimap_diff_sensitivity: f64,
    minimap_tiles: Rc<minimap::MinimapTileSet>,
) -> gtk::Overlay {
    /*
     * Keep GtkScrolledWindow's native scrollbar and adjustment behavior intact.
     * The table content reserves blank space on the right, while this overlay
     * paints the minimap into that space without becoming part of the scrolled
     * table widget tree.
     */
    let overlay = gtk::Overlay::new();
    overlay.set_hexpand(true);
    overlay.set_vexpand(true);
    overlay.set_child(Some(scroller));

    let horizontal_adjustment = scroller.hadjustment();
    let vertical_adjustment = scroller.vadjustment();
    /*
     * Force the virtualized ColumnView to share the ScrolledWindow adjustment
     * objects. If GTK keeps separate adjustment instances, minimap clicks can
     * move one offset while native wheel input later resumes from the other.
     */
    column_view.set_hadjustment(Some(&horizontal_adjustment));
    column_view.set_vadjustment(Some(&vertical_adjustment));
    let minimap = minimap::build(
        minimap_mode,
        &horizontal_adjustment,
        &vertical_adjustment,
        minimap_show_diff,
        minimap_diff_sensitivity,
        minimap_tiles,
    );
    overlay.add_overlay(&minimap);

    overlay
}

/// Returns the text one table cell should display for the current null preference.
fn table_cell_display_text(cell: &ResultCell, null_display: NullDisplayMode) -> String {
    match (&cell.text, null_display) {
        (Some(value), _) => value.clone(),
        (None, NullDisplayMode::LiteralNull) => String::from("NULL"),
        (None, NullDisplayMode::Blank) => String::new(),
    }
}

/// Builds the virtualized row-selector column.
fn build_row_selector_column(
    column_view: gtk::ColumnView,
    selected_elements: Rc<RefCell<Vec<ReportSelection>>>,
    anchor: Rc<RefCell<Option<ReportSelection>>>,
    cell_bindings: Rc<RefCell<Vec<TableCellBinding>>>,
    input_sender: relm4::Sender<WorkspaceInput>,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    let setup_selected_elements = selected_elements.clone();
    let setup_anchor = anchor.clone();
    let setup_cell_bindings = cell_bindings.clone();
    let setup_input_sender = input_sender.clone();
    let setup_column_view = column_view.clone();
    factory.connect_setup(move |_, list_item| {
        let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let cell = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        cell.set_width_request(ROW_SELECTOR_WIDTH_PX);
        cell.set_hexpand(true);
        cell.set_vexpand(true);
        cell.set_halign(gtk::Align::Fill);
        cell.set_valign(gtk::Align::Fill);
        cell.add_css_class("table-result-cell");
        set_widget_cursor(&cell, "right-arrow");

        let label = gtk::Label::new(Some("›"));
        label.set_xalign(0.5);
        label.set_hexpand(true);
        label.add_css_class("table-row-selector-cell");
        cell.append(&label);

        let row = Rc::new(Cell::new(0));
        setup_cell_bindings.borrow_mut().push(TableCellBinding {
            container: cell.clone(),
            row: row.clone(),
            column: 0,
            role: TableCellRole::RowSelector,
        });

        install_selection_click_handler(
            &cell,
            move || ReportSelection::Row { row: row.get() },
            setup_selected_elements.clone(),
            setup_anchor.clone(),
            setup_cell_bindings.clone(),
            setup_input_sender.clone(),
            setup_column_view.clone(),
        );
        list_item.set_child(Some(&cell));
    });
    let bind_selected_elements = selected_elements.clone();
    let bind_cell_bindings = cell_bindings.clone();
    factory.connect_bind(move |_, list_item| {
        let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let row_index = list_item.position() as usize;
        let cell = list_item
            .child()
            .and_downcast::<gtk::Box>()
            .expect("Row selector cells should always be boxes.");
        update_binding_row(&bind_cell_bindings, &cell, row_index);
        let selection = bind_selected_elements.borrow();
        set_selection_class(&cell, row_is_selected(&selection, row_index));
    });

    let column = gtk::ColumnViewColumn::new(Some("◢"), Some(factory.clone()));
    column.set_fixed_width(ROW_SELECTOR_WIDTH_PX);
    column.set_resizable(false);
    column.set_expand(false);
    column
}

/// Builds one virtualized `ColumnViewColumn` that preserves query-returned order.
fn build_result_column(
    column_view: gtk::ColumnView,
    title: &str,
    column_index: usize,
    fixed_width: i32,
    selected_elements: Rc<RefCell<Vec<ReportSelection>>>,
    anchor: Rc<RefCell<Option<ReportSelection>>>,
    cell_bindings: Rc<RefCell<Vec<TableCellBinding>>>,
    input_sender: relm4::Sender<WorkspaceInput>,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    let setup_selected_elements = selected_elements.clone();
    let setup_anchor = anchor.clone();
    let setup_cell_bindings = cell_bindings.clone();
    let setup_input_sender = input_sender.clone();
    let setup_column_view = column_view.clone();
    factory.connect_setup(move |_, list_item| {
        let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let cell = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        cell.set_width_request(fixed_width);
        cell.set_hexpand(true);
        cell.set_vexpand(true);
        cell.set_halign(gtk::Align::Fill);
        cell.set_valign(gtk::Align::Fill);
        cell.add_css_class("table-result-cell");

        let label = gtk::Label::new(None);
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.set_single_line_mode(true);
        label.add_css_class("monospace");
        cell.append(&label);

        let row = Rc::new(Cell::new(0));
        setup_cell_bindings.borrow_mut().push(TableCellBinding {
            container: cell.clone(),
            row: row.clone(),
            column: column_index,
            role: TableCellRole::Data,
        });

        install_selection_click_handler(
            &cell,
            move || ReportSelection::DataCell {
                row: row.get(),
                column: column_index,
            },
            setup_selected_elements.clone(),
            setup_anchor.clone(),
            setup_cell_bindings.clone(),
            setup_input_sender.clone(),
            setup_column_view.clone(),
        );
        list_item.set_child(Some(&cell));
    });
    let bind_selected_elements = selected_elements.clone();
    let bind_cell_bindings = cell_bindings.clone();
    factory.connect_bind(move |_, list_item| {
        let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(item) = list_item.item() else {
            return;
        };
        let row_index = list_item.position() as usize;
        let row_object = item
            .downcast::<glib::BoxedAnyObject>()
            .expect("ColumnView rows should always be stored as BoxedAnyObject values.");
        let row = row_object.borrow::<ResultRowObject>();
        let cell_text = row.values.get(column_index).cloned().unwrap_or_default();
        let cell = list_item
            .child()
            .and_downcast::<gtk::Box>()
            .expect("ColumnView cell children should always be boxes.");
        let label = cell
            .first_child()
            .and_downcast::<gtk::Label>()
            .expect("ColumnView cell boxes should always contain labels.");

        update_binding_row(&bind_cell_bindings, &cell, row_index);
        label.set_text(&cell_text);

        let selection = bind_selected_elements.borrow();
        set_selection_class(
            &cell,
            data_cell_is_selected(&selection, row_index, column_index),
        );
    });

    let column = gtk::ColumnViewColumn::new(Some(title), Some(factory.clone()));
    column.set_fixed_width(fixed_width);
    column.set_resizable(true);
    column.set_expand(false);
    column
}

/// Installs whole-column selection on the ColumnView header hit area.
fn install_column_header_selection(
    column_view: &gtk::ColumnView,
    column_widths: Vec<i32>,
    selected_elements: Rc<RefCell<Vec<ReportSelection>>>,
    anchor: Rc<RefCell<Option<ReportSelection>>>,
    cell_bindings: Rc<RefCell<Vec<TableCellBinding>>>,
    input_sender: relm4::Sender<WorkspaceInput>,
) {
    let motion = gtk::EventControllerMotion::new();
    motion.set_propagation_phase(gtk::PropagationPhase::Capture);
    let motion_column_widths = column_widths.clone();
    motion.connect_motion(move |controller, x, y| {
        let Some(widget) = controller.widget() else {
            return;
        };

        if y <= COLUMN_SELECTOR_HIT_HEIGHT_PX {
            if x < f64::from(ROW_SELECTOR_WIDTH_PX) {
                set_widget_cursor(&widget, "pointer");
            } else if y <= HEADER_GUTTER_HIT_HEIGHT_PX
                && column_from_view_x(x, &motion_column_widths).is_some()
            {
                set_widget_cursor(&widget, "down-arrow");
            } else if column_from_view_x(x, &motion_column_widths).is_some() {
                set_widget_cursor(&widget, "pointer");
            } else {
                widget.set_cursor(None);
            }
        } else {
            widget.set_cursor(None);
        }
    });
    column_view.add_controller(motion);

    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_PRIMARY);
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let header_column_view = column_view.clone();
    click.connect_pressed(move |gesture, _, x, y| {
        if y > COLUMN_SELECTOR_HIT_HEIGHT_PX {
            return;
        }

        let is_corner_click = x < f64::from(ROW_SELECTOR_WIDTH_PX);
        let modifiers = gesture.current_event_state();
        if is_corner_click {
            println!(
                "table header gutter click: x={x:.1}, y={y:.1}, synthetic gutter column index=0"
            );
        }
        let next_selection = if is_corner_click {
            vec![next_select_all_target(&selected_elements.borrow())]
        } else {
            let Some(column) = column_from_view_x(x, &column_widths) else {
                return;
            };
            log_header_click(&header_column_view, x, y, column);
            let target = if y <= HEADER_GUTTER_HIT_HEIGHT_PX {
                ReportSelection::Column { column }
            } else {
                ReportSelection::HeaderCell { row: 0, column }
            };
            let mode = if modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
                TableSelectionMode::Extend
            } else if modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
                TableSelectionMode::Toggle
            } else {
                TableSelectionMode::Replace
            };

            if y <= HEADER_GUTTER_HIT_HEIGHT_PX && matches!(mode, TableSelectionMode::Replace) {
                let selection = next_column_gutter_selection(&selected_elements.borrow(), column);
                *anchor.borrow_mut() = Some(target);
                selection
            } else {
                let selection = apply_table_selection(
                    &selected_elements.borrow(),
                    anchor.borrow().as_ref(),
                    target.clone(),
                    mode,
                );
                if !matches!(mode, TableSelectionMode::Extend) {
                    *anchor.borrow_mut() = Some(target);
                }
                selection
            }
        };
        if is_corner_click {
            *anchor.borrow_mut() = Some(
                if matches!(
                    next_selection.first(),
                    Some(ReportSelection::AllWithHeaders)
                ) {
                    ReportSelection::AllWithHeaders
                } else {
                    ReportSelection::All
                },
            );
        }
        *selected_elements.borrow_mut() = next_selection.clone();
        refresh_table_selection_styles(&cell_bindings, &next_selection);
        refresh_header_selection_styles(&header_column_view, &next_selection);
        input_sender.emit(WorkspaceInput::SelectReportElements(next_selection));
    });
    column_view.add_controller(click);
}

/// Maps one ColumnView x coordinate to a result-set column index.
fn column_from_view_x(x: f64, column_widths: &[i32]) -> Option<usize> {
    let mut offset = f64::from(ROW_SELECTOR_WIDTH_PX);
    if x < offset {
        return None;
    }

    for (column_index, width) in column_widths.iter().enumerate() {
        offset += f64::from(*width);
        if x < offset {
            return Some(column_index);
        }
    }

    None
}

/// Updates the tracked row for one recycled ColumnView cell.
fn update_binding_row(
    cell_bindings: &Rc<RefCell<Vec<TableCellBinding>>>,
    container: &gtk::Box,
    row_index: usize,
) {
    for binding in cell_bindings.borrow().iter() {
        if binding.container == *container {
            binding.row.set(row_index);
            return;
        }
    }
}

/// Installs a click handler for table cells whose row index changes as GTK recycles rows.
fn install_selection_click_handler<W, F>(
    widget: &W,
    target: F,
    selected_elements: Rc<RefCell<Vec<ReportSelection>>>,
    anchor: Rc<RefCell<Option<ReportSelection>>>,
    cell_bindings: Rc<RefCell<Vec<TableCellBinding>>>,
    input_sender: relm4::Sender<WorkspaceInput>,
    column_view: gtk::ColumnView,
) where
    W: IsA<gtk::Widget>,
    F: Fn() -> ReportSelection + 'static,
{
    let gesture = gtk::GestureClick::new();
    gesture.set_button(gtk::gdk::BUTTON_PRIMARY);
    gesture.connect_pressed(move |gesture, _, _, _| {
        let target = target();
        let modifiers = gesture.current_event_state();
        let mode = if modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
            TableSelectionMode::Extend
        } else if modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            TableSelectionMode::Toggle
        } else {
            TableSelectionMode::Replace
        };
        let next_selection = apply_table_selection(
            &selected_elements.borrow(),
            anchor.borrow().as_ref(),
            target.clone(),
            mode,
        );

        if !matches!(mode, TableSelectionMode::Extend) {
            *anchor.borrow_mut() = Some(target);
        }
        *selected_elements.borrow_mut() = next_selection.clone();
        refresh_table_selection_styles(&cell_bindings, &next_selection);
        refresh_header_selection_styles(&column_view, &next_selection);
        input_sender.emit(WorkspaceInput::SelectReportElements(next_selection));
    });
    widget.add_controller(gesture);
}

/// Refreshes CSS classes for all visible recycled table cells.
fn refresh_table_selection_styles(
    cell_bindings: &Rc<RefCell<Vec<TableCellBinding>>>,
    selection: &[ReportSelection],
) {
    for binding in cell_bindings.borrow().iter() {
        let is_selected = match binding.role {
            TableCellRole::RowSelector => row_is_selected(selection, binding.row.get()),
            TableCellRole::Data => {
                data_cell_is_selected(selection, binding.row.get(), binding.column)
                    || column_is_selected(selection, binding.column)
            }
        };
        set_selection_class(&binding.container, is_selected);
    }
}

/// Adds or removes the shared selected-table-cell CSS class.
fn set_selection_class<W: IsA<gtk::Widget>>(widget: &W, is_selected: bool) {
    if is_selected {
        widget.add_css_class("selected-report-cell");
    } else {
        widget.remove_css_class("selected-report-cell");
    }
}

/// Adds or removes per-column header selected styling on rendered header buttons.
fn refresh_header_selection_styles(column_view: &gtk::ColumnView, selection: &[ReportSelection]) {
    let result_column_count = column_view.columns().n_items().saturating_sub(1) as usize;

    // The first appended column is always the synthetic row-selector gutter.
    column_view.remove_css_class("header-offset-0");
    column_view.add_css_class("header-offset-1");

    let mut any_header_selected = false;
    for column_index in 0..result_column_count {
        let class_name = format!("selected-header-column-{column_index}");
        if header_cell_is_selected(selection, 0, column_index) {
            column_view.add_css_class(&class_name);
            any_header_selected = true;
        } else {
            column_view.remove_css_class(&class_name);
        }
    }

    if any_header_selected {
        column_view.add_css_class("headers-selected");
    } else {
        column_view.remove_css_class("headers-selected");
    }
}

/// Logs the hit-test column and the currently discoverable header widgets.
fn log_header_click(column_view: &gtk::ColumnView, x: f64, y: f64, column: usize) {
    let buttons = collect_header_buttons(column_view);
    let result_column_count = column_view.columns().n_items().saturating_sub(1) as usize;
    let has_corner_header = true;
    let gutter_offset = usize::from(has_corner_header);

    println!(
        "table header click: x={x:.1}, y={y:.1}, result column={column} (zero-based), result column count={result_column_count}, gutter header present={has_corner_header}"
    );
    for (header_index, button) in buttons.iter().enumerate() {
        println!(
            "  rendered header index={header_index}, mapped result column={:?}, text={:?}",
            header_index.checked_sub(gutter_offset),
            button.label()
        );
    }
}

/// Returns rendered header buttons in widget traversal order.
fn collect_header_buttons(column_view: &gtk::ColumnView) -> Vec<gtk::Button> {
    let mut buttons = Vec::new();
    collect_buttons_from_widget(column_view.upcast_ref(), &mut buttons);
    buttons
}

/// Recursively collects button descendants from one widget subtree.
fn collect_buttons_from_widget(widget: &gtk::Widget, buttons: &mut Vec<gtk::Button>) {
    if let Ok(button) = widget.clone().downcast::<gtk::Button>() {
        buttons.push(button);
        return;
    }

    let mut child = widget.first_child();
    while let Some(widget) = child {
        collect_buttons_from_widget(&widget, buttons);
        child = widget.next_sibling();
    }
}

/// Installs a local Ctrl+C handler for the table when global actions do not intercept it.
fn install_table_copy_shortcut(
    widget: &impl IsA<gtk::Widget>,
    query_result: &QueryResult,
    selected_elements: Rc<RefCell<Vec<ReportSelection>>>,
) {
    let key_controller = gtk::EventControllerKey::new();
    key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let query_result = query_result.clone();
    key_controller.connect_key_pressed(move |controller, key, _, modifiers| {
        if !modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK)
            || !matches!(key, gtk::gdk::Key::c | gtk::gdk::Key::C)
        {
            return glib::Propagation::Proceed;
        }

        let Some(text) = selection_to_clipboard_text(&query_result, &selected_elements.borrow())
        else {
            return glib::Propagation::Proceed;
        };
        if let Some(widget) = controller.widget() {
            widget.display().clipboard().set_text(&text);
            return glib::Propagation::Stop;
        }

        glib::Propagation::Proceed
    });
    widget.add_controller(key_controller);
}

/// Applies a hover cursor to one widget if the current platform theme provides it.
fn set_widget_cursor(widget: &impl IsA<gtk::Widget>, cursor_name: &str) {
    let resolved_name = match cursor_name {
        "right-arrow" => ["right_ptr", "default"],
        "down-arrow" => ["sb_down_arrow", "default"],
        _ => [cursor_name, "default"],
    };
    if let Some(cursor) = resolved_name
        .iter()
        .find_map(|name| gtk::gdk::Cursor::from_name(name, None))
    {
        widget.set_cursor(Some(&cursor));
    }
}

/// Measures approximate per-column widths from headers and sampled row content.
fn measure_sampled_column_widths(
    scroller: &gtk::ScrolledWindow,
    query_result: &QueryResult,
    zoom_percent: f64,
    null_display: NullDisplayMode,
    body_style: &TableTextStylePreference,
) -> Vec<i32> {
    let pango_context = scroller.create_pango_context();
    let layout = gtk::pango::Layout::new(&pango_context);
    if let Some(font_description) = measurement_font_description(body_style, zoom_percent) {
        layout.set_font_description(Some(&font_description));
    }
    let sampled_row_indices = sampled_row_indices(query_result.rows.len());
    let mut widths = Vec::with_capacity(query_result.columns.len());

    for (column_index, column) in query_result.columns.iter().enumerate() {
        /*
         * The table should prefer a horizontal scrollbar over squeezing text
         * into unreadable columns, so we size each column from representative
         * content before handing the view to GTK.
         */
        let mut max_width = measure_text_width(&layout, &column.name, zoom_percent, body_style);

        for &row_index in &sampled_row_indices {
            if let Some(value) = query_result.rows[row_index].values.get(column_index) {
                max_width = max_width.max(measure_text_width(
                    &layout,
                    &table_cell_display_text(value, null_display),
                    zoom_percent,
                    body_style,
                ));
            }
        }

        let scaled_padding = scale_table_dimension(COLUMN_WIDTH_PADDING_PX, zoom_percent);
        let scaled_min_width = scale_table_dimension(COLUMN_MIN_WIDTH_PX, zoom_percent);
        widths.push((max_width + scaled_padding).max(scaled_min_width));
    }

    widths
}

/// Returns the row indices used to approximate digital-first column widths.
fn sampled_row_indices(total_rows: usize) -> Vec<usize> {
    let leading_rows = total_rows.min(COLUMN_WIDTH_LEADING_ROW_SAMPLE);
    let mut indices: Vec<usize> = (0..leading_rows).collect();

    for row_index in leading_rows..total_rows {
        if should_sample_remaining_row(row_index) {
            indices.push(row_index);
        }
    }

    indices
}

/// Returns whether one post-leading row should participate in width sampling.
fn should_sample_remaining_row(row_index: usize) -> bool {
    /*
     * Use a deterministic multiplicative hash so the sample stays stable
     * across redraws without pulling in a random-number dependency.
     */
    row_index.wrapping_mul(1_103_515_245).wrapping_add(12_345) % 100
        < COLUMN_WIDTH_REMAINING_ROW_SAMPLE_PERCENT
}

/// Measures one string with the same font configuration used by table cells.
fn measure_text_width(
    layout: &gtk::pango::Layout,
    text: &str,
    zoom_percent: f64,
    body_style: &TableTextStylePreference,
) -> i32 {
    layout.set_text(text);
    let (width, _) = layout.pixel_size();
    if body_style.enabled && body_style.style.size_pt.is_some() {
        width
    } else {
        scale_table_dimension(width, zoom_percent)
    }
}

/// Builds the Pango font description used for column width measurement.
fn measurement_font_description(
    body_style: &TableTextStylePreference,
    zoom_percent: f64,
) -> Option<pango::FontDescription> {
    if !body_style.enabled {
        return None;
    }

    let style = &body_style.style;
    if style
        .font_family
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .is_empty()
        && style.size_pt.is_none()
        && !style.bold
        && !style.italic
    {
        return None;
    }

    let mut description = pango::FontDescription::new();
    if let Some(font_family) = style.font_family.as_deref().map(str::trim)
        && !font_family.is_empty()
    {
        description.set_family(font_family);
    }
    if let Some(size_pt) = style.size_pt.filter(|value| value.is_finite()) {
        let scaled_size = scaled_table_font_size_pt(size_pt, zoom_percent);
        description.set_size((scaled_size * f64::from(pango::SCALE)).round() as i32);
    }
    if style.bold {
        description.set_weight(pango::Weight::Bold);
    }
    if style.italic {
        description.set_style(pango::Style::Italic);
    }

    Some(description)
}

/// Scales one table dimension using the current unsaved runtime zoom level.
fn scale_table_dimension(value: i32, zoom_percent: f64) -> i32 {
    /*
     * We keep column sizing tied to the same zoom used by GTK CSS so larger
     * text receives wider fixed columns instead of being clipped immediately.
     */
    ((value as f64) * normalized_table_zoom_scale(zoom_percent)).ceil() as i32
}

/// Applies runtime-only table CSS for zoom and optional custom text styles.
fn apply_table_runtime_css(
    column_view: &gtk::ColumnView,
    column_count: usize,
    zoom_percent: f64,
    header_style: &TableTextStylePreference,
    body_style: &TableTextStylePreference,
) {
    column_view.add_css_class("digital-first-view-runtime-style");
    if body_style.enabled {
        column_view.add_css_class("custom-table-body");
    }
    if header_style.enabled {
        column_view.add_css_class("custom-table-header");
    }
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let font_percent = normalized_table_zoom_scale(zoom_percent) * 100.0;
    let mut css = format!(
        "
        columnview.digital-first-view-runtime-style {{
            font-size: {font_percent:.2}%;
        }}
        "
    );

    if header_style.enabled {
        css.push_str(&format!(
            "
            columnview.digital-first-view-runtime-style.custom-table-header header button,
            columnview.digital-first-view-runtime-style.custom-table-header header button label {{
                {}
            }}
            ",
            text_style_css(&header_style.style, Some(zoom_percent))
        ));
    }

    if body_style.enabled {
        css.push_str(&format!(
            "
            columnview.digital-first-view-runtime-style.custom-table-body box.table-result-cell,
            columnview.digital-first-view-runtime-style.custom-table-body box.table-result-cell label {{
                {}
            }}
            ",
            text_style_css(&body_style.style, Some(zoom_percent))
        ));
    }

    for column_index in 0..column_count {
        let result_header_position = column_index + 1;
        let result_header_position_with_corner = column_index + 2;
        css.push_str(&format!(
            "
            columnview.digital-first-view-runtime-style.header-offset-0.selected-header-column-{column_index} header button:nth-child({result_header_position}),
            columnview.digital-first-view-runtime-style.header-offset-0.selected-header-column-{column_index} header button:nth-child({result_header_position}) label,
            columnview.digital-first-view-runtime-style.header-offset-1.selected-header-column-{column_index} header button:nth-child({result_header_position_with_corner}),
            columnview.digital-first-view-runtime-style.header-offset-1.selected-header-column-{column_index} header button:nth-child({result_header_position_with_corner}) label {{
                background-image: none;
                background-color: #006c66;
                color: #ffffff;
            }}
            "
        ));
    }

    let provider = gtk::CssProvider::new();
    provider.load_from_data(&css);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// Builds CSS declarations for one stored text style preference.
fn text_style_css(style: &TextStyleConfig, zoom_percent: Option<f64>) -> String {
    let mut declarations = Vec::new();

    if let Some(font_family) = style.font_family.as_deref().map(str::trim)
        && !font_family.is_empty()
    {
        declarations.push(format!("font-family: {};", css_quoted_string(font_family)));
    }

    if let Some(size_pt) = style.size_pt.filter(|value| value.is_finite()) {
        let scaled_size = scaled_table_font_size_pt(size_pt, zoom_percent.unwrap_or(100.0));
        declarations.push(format!("font-size: {scaled_size:.2}pt;"));
    }

    declarations.push(format!(
        "font-weight: {};",
        if style.bold { "700" } else { "400" }
    ));
    declarations.push(format!(
        "font-style: {};",
        if style.italic { "italic" } else { "normal" }
    ));
    declarations.push(format!(
        "text-decoration-line: {};",
        if style.underline { "underline" } else { "none" }
    ));
    declarations.push(format!(
        "color: {};",
        css_color_or_fallback(&style.text_color, "#111111")
    ));
    declarations.push(format!(
        "background-color: {};",
        css_color_or_fallback(&style.background_color, "#ffffff")
    ));
    declarations.push(format!(
        "text-align: {};",
        match style.alignment {
            TextAlignmentV1::Left => "left",
            TextAlignmentV1::Center => "center",
            TextAlignmentV1::Right => "right",
        }
    ));

    declarations.join("\n")
}

/// Applies runtime zoom to one configured table font size and clamps bad values.
fn scaled_table_font_size_pt(size_pt: f64, zoom_percent: f64) -> f64 {
    (size_pt * normalized_table_zoom_scale(zoom_percent))
        .clamp(TABLE_STYLE_MIN_FONT_SIZE_PT, TABLE_STYLE_MAX_FONT_SIZE_PT)
}

/// Quotes a CSS string value without letting embedded punctuation escape it.
fn css_quoted_string(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// Returns a safe CSS color string, falling back when the stored value is malformed.
fn css_color_or_fallback(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    if is_simple_hex_color(trimmed) {
        trimmed.to_string()
    } else {
        fallback.to_string()
    }
}

/// Returns whether a color value is a compact #RGB, #RRGGBB, or #RRGGBBAA hex color.
fn is_simple_hex_color(value: &str) -> bool {
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };

    matches!(hex.len(), 3 | 6 | 8) && hex.chars().all(|character| character.is_ascii_hexdigit())
}

/// Converts a user-entered percentage into a bounded multiplier for table CSS.
fn normalized_table_zoom_scale(zoom_percent: f64) -> f64 {
    if !zoom_percent.is_finite() {
        return 1.0;
    }

    zoom_percent.clamp(5.0, 500.0) / 100.0
}

/// Builds a plain centered label for table-local empty states.
fn build_placeholder_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_halign(gtk::Align::Center);
    label.set_valign(gtk::Align::Center);
    label.set_hexpand(true);
    label.set_vexpand(true);
    label.add_css_class("dim-label");
    label
}

#[cfg(test)]
mod tests {
    use super::{
        COLUMN_WIDTH_LEADING_ROW_SAMPLE, css_color_or_fallback, css_quoted_string,
        sampled_row_indices, text_style_css,
    };
    use crate::app_settings::TextStyleConfig;
    use crate::state::TextAlignmentV1;

    #[test]
    fn sampled_row_indices_always_include_the_leading_rows() {
        /*
         * The first chunk of rows is the most likely place users will spot
         * unusually long identifiers immediately after a query finishes, so we
         * always include that leading range in the width scan.
         */
        let indices = sampled_row_indices(COLUMN_WIDTH_LEADING_ROW_SAMPLE + 50);

        assert_eq!(
            indices[..COLUMN_WIDTH_LEADING_ROW_SAMPLE],
            (0..COLUMN_WIDTH_LEADING_ROW_SAMPLE).collect::<Vec<_>>(),
            "Column width sampling should always include the first 250 rows in order."
        );
    }

    #[test]
    fn sampled_row_indices_are_stable_and_include_remaining_rows() {
        /*
         * The post-leading sample must be deterministic so column widths do not
         * visibly jump between refreshes for the same result set.
         */
        let first_run = sampled_row_indices(1_000);
        let second_run = sampled_row_indices(1_000);

        assert_eq!(
            first_run, second_run,
            "Column width sampling should be deterministic for the same row count."
        );
        assert!(
            first_run.len() > COLUMN_WIDTH_LEADING_ROW_SAMPLE,
            "Column width sampling should include part of the remaining rows beyond the initial 250."
        );
    }

    #[test]
    fn table_text_style_css_includes_font_color_and_background_options() {
        /*
         * Table styles are generated at runtime from user preferences. This
         * verifies that the CSS contains each configurable value and that font
         * sizes are multiplied by the current unsaved table zoom.
         */
        let style = TextStyleConfig {
            font_family: Some(String::from("Liberation Serif")),
            size_pt: Some(10.0),
            bold: true,
            italic: true,
            underline: true,
            text_color: String::from("#123456"),
            background_color: String::from("#abcdef"),
            alignment: TextAlignmentV1::Center,
        };

        let css = text_style_css(&style, Some(150.0));

        assert!(
            css.contains("font-family: \"Liberation Serif\";"),
            "The selected font family should be quoted into the generated CSS."
        );
        assert!(
            css.contains("font-size: 15.00pt;"),
            "The selected font size should be scaled by the current table zoom."
        );
        assert!(css.contains("font-weight: 700;"));
        assert!(css.contains("font-style: italic;"));
        assert!(css.contains("text-decoration-line: underline;"));
        assert!(css.contains("color: #123456;"));
        assert!(css.contains("background-color: #abcdef;"));
        assert!(css.contains("text-align: center;"));
    }

    #[test]
    fn table_text_style_css_falls_back_for_invalid_colors() {
        /*
         * Preferences are stored as editable JSON, so malformed color values
         * should fall back safely instead of producing broken table CSS.
         */
        assert_eq!(css_color_or_fallback("not-a-color", "#111111"), "#111111");
        assert_eq!(css_color_or_fallback("#abc", "#111111"), "#abc");
        assert_eq!(css_color_or_fallback("#aabbcc", "#111111"), "#aabbcc");
    }

    #[test]
    fn css_quoted_strings_escape_embedded_quotes_and_slashes() {
        /*
         * Font names come from the OS and can include punctuation. Escaping
         * keeps one odd font family name from breaking the whole CSS provider.
         */
        assert_eq!(
            css_quoted_string("Font \"Name\" \\ Demo"),
            "\"Font \\\"Name\\\" \\\\ Demo\""
        );
    }
}
