//! The table layout's view: the result drawn on a canvas, with selection, column and row
//! resizing, and zoom from the wheel, the keyboard and pinch gestures.
//!
//! The grid is drawn on a viewport-sized area underneath a scroller that only provides the scroll
//! range and the input, so the table can be any size at any zoom.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};

use relm4::gtk;
use relm4::gtk::{gio, glib};
use relm4::gtk::prelude::*;

use super::super::zoom_bar::{ZoomActions, ZoomBar, ZoomMode};
use super::WorkspaceInput;
use super::strips::{Painted, Strips, snapped};
use super::grid::{fit_column_width, fit_row_height, BASE_HEADER_HEIGHT, BASE_ROW_HEIGHT, GridHit, GridLayout, GridPainter, GridStyle, MAX_ZOOM, MIN_ZOOM, parse_hex_color, style_override};
use crate::app_settings::{TableMinimapMode, TableTextStylePreference};
use crate::formatting::FormatSettings;
use super::CellFormats;
use crate::state::{
    QueryResult, ReportSelection, TableSelectionMode, apply_table_selection, next_column_gutter_selection,
    ClipboardCopyJob, CopyKind, column_is_selected, data_cell_is_selected, header_cell_is_selected, next_select_all_target,
    row_is_selected,
};

/// How much one Ctrl + wheel notch changes the zoom.
const WHEEL_ZOOM_STEP: f64 = 1.1;
/// How much one key press changes the zoom.
const KEY_ZOOM_STEP: f64 = 1.2;

/// Column and row sizes the user set, kept while the view is rebuilt (a refresh, a tab switch).
type SizeMemory = HashMap<u64, (Vec<f64>, (f64, f64))>;

/// How the table layout is zoomed: how that was chosen and, unless it fits the window, the level.
#[derive(Clone, Copy)]
struct TableZoom {
    mode: ZoomMode,
    factor: f64,
}

const DEFAULT_ZOOM: TableZoom = TableZoom { mode: ZoomMode::Actual, factor: 1.0 };

/// Room kept to the right of a table that is zoomed to fit: the scrollbar, and a margin so the
/// last column's right edge can still be grabbed to resize it.
const FIT_RESERVE_PX: f64 = 40.0;

thread_local! {
    /// Every live table view, so zoom commands from outside can reach them.
    static VIEWS: RefCell<Vec<Weak<TableCanvas>>> = const { RefCell::new(Vec::new()) };
    /// The zoom of each report's table layout. A report starts at 100% when it is loaded.
    static ZOOMS: RefCell<HashMap<u64, TableZoom>> = RefCell::new(HashMap::new());
    /// The report whose table layout is being built or shown.
    static ACTIVE_REPORT: Cell<u64> = const { Cell::new(0) };
    /// The zoom controls of the table layout on screen.
    static ZOOM_BAR: RefCell<Option<Weak<ZoomBar>>> = const { RefCell::new(None) };
    /// Whether the header row stays at the top while rows scroll.
    static FREEZE_HEADER: Cell<bool> = const { Cell::new(true) };
    static SHOW_ROW_NUMBERS: Cell<bool> = const { Cell::new(false) };
    static ALTERNATE_ROWS: Cell<bool> = const { Cell::new(false) };
    static SIZES: RefCell<SizeMemory> = RefCell::new(HashMap::new());
}

/// Says which report the table views built next belong to.
pub(crate) fn begin_report(report_id: u64) {
    ACTIVE_REPORT.with(|active| active.set(report_id));
}

fn zoom_state() -> TableZoom {
    let report = ACTIVE_REPORT.with(Cell::get);
    ZOOMS.with(|zooms| zooms.borrow().get(&report).copied().unwrap_or(DEFAULT_ZOOM))
}

/// Remembers how the table layout is zoomed and shows it on the zoom controls.
fn store_zoom(mode: ZoomMode, factor: f64) {
    let report = ACTIVE_REPORT.with(Cell::get);
    ZOOMS.with(|zooms| zooms.borrow_mut().insert(report, TableZoom { mode, factor }));
    show_zoom_mode(mode);
}

fn show_zoom_mode(mode: ZoomMode) {
    if let Some(bar) = ZOOM_BAR.with(|slot| slot.borrow().as_ref().and_then(Weak::upgrade)) {
        bar.set_mode(mode);
    }
}

fn all_views() -> Vec<Rc<TableCanvas>> {
    VIEWS.with(|views| views.borrow().iter().filter_map(Weak::upgrade).collect())
}

/// Builds the toolbar above the table layout: the report title and the zoom controls.
pub(crate) fn build_toolbar(report_title: &str) -> gtk::Box {
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    toolbar.set_margin_start(12);
    toolbar.set_margin_end(12);
    toolbar.set_margin_top(8);
    toolbar.set_margin_bottom(8);
    let title = gtk::Label::new(Some(report_title));
    title.add_css_class("heading");
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title.set_xalign(0.0);
    toolbar.append(&title);
    toolbar.append(&gtk::Separator::new(gtk::Orientation::Vertical));

    let actions = ZoomActions {
        zoom_in: Rc::new(|| {
            if let Some(view) = showing_view() {
                view.zoom_by(KEY_ZOOM_STEP, None);
            }
        }),
        zoom_out: Rc::new(|| {
            if let Some(view) = showing_view() {
                view.zoom_by(1.0 / KEY_ZOOM_STEP, None);
            }
        }),
        actual: Rc::new(choose_actual_zoom),
        fit: Rc::new(|| {
            store_zoom(ZoomMode::Fit, zoom_state().factor);
            apply_zoom_everywhere();
        }),
        custom: Rc::new(|percent| {
            store_zoom(ZoomMode::Custom, percent / 100.0);
            apply_zoom_everywhere();
        }),
        current_percent: Rc::new(|| {
            showing_view().map_or(zoom_state().factor * 100.0, |view| view.state.borrow().layout.zoom() * 100.0)
        }),
        range: (MIN_ZOOM * 100.0, MAX_ZOOM * 100.0),
        fit_tooltip: "Zoom to fit the available width",
    };
    let bar = ZoomBar::new(actions, zoom_state().mode);
    toolbar.append(bar.widget());
    ZOOM_BAR.with(|slot| *slot.borrow_mut() = Some(Rc::downgrade(&bar)));
    crate::ui::toolbar_dividers::keep_dividers_single(&toolbar);
    // The controls live as long as the toolbar does.
    unsafe {
        toolbar.set_data("zoom-bar", bar);
    }
    toolbar
}

fn apply_zoom_everywhere() {
    for view in all_views() {
        view.apply_zoom_state();
    }
}

fn choose_actual_zoom() {
    store_zoom(ZoomMode::Actual, 1.0);
    apply_zoom_everywhere();
}

/// Zooms the table that is showing for one Ctrl + wheel turn; returns false when none is.
pub(crate) fn zoom_with_wheel(delta_y: f64) -> bool {
    let Some(view) = showing_view() else { return false };
    let factor = if delta_y < 0.0 { WHEEL_ZOOM_STEP } else { 1.0 / WHEEL_ZOOM_STEP };
    view.zoom_by(factor, view.pointer_anchor());
    true
}

/// Pins the header band to the top of every table view while the rows scroll under it.
///
/// Off by default; View > Freeze Headers switches it for every table and for tables built later.
pub(crate) fn set_freeze_header(enabled: bool) {
    FREEZE_HEADER.with(|flag| flag.set(enabled));
    let views: Vec<Rc<TableCanvas>> = VIEWS.with(|views| views.borrow().iter().filter_map(Weak::upgrade).collect());
    for view in views {
        view.state.borrow_mut().freeze_header = enabled;
        view.paint.queue_draw();
    }
}

/// Copies the selection of the table that is showing; returns whether there was one to copy.
pub(crate) fn copy_selection(kind: CopyKind) -> bool {
    showing_view().is_some_and(|view| view.copy_selection(kind))
}

/// The menu's entries for copying.
const COPY_ACTIONS: [(&str, CopyKind); 3] =
    [("copy", CopyKind::Plain), ("copy-with-formatting", CopyKind::WithFormatting), ("copy-raw-values", CopyKind::RawValues)];

/// The menu of the table: what the shortcuts and the Edit menu do too.
fn menu_model() -> gio::Menu {
    let entry = |menu: &gio::Menu, label: &str, action: &str, keys: Option<&str>| {
        let item = gio::MenuItem::new(Some(label), Some(action));
        if let Some(keys) = keys {
            item.set_attribute_value("accel", Some(&keys.to_variant()));
        }
        menu.append_item(&item);
    };
    let select = gio::Menu::new();
    entry(&select, "_All", "table.select-all", Some("<Primary>a"));
    entry(&select, "All (with _Headers)", "table.select-all-with-headers", Some("<Primary><Shift>a"));
    let copy_as = gio::Menu::new();
    entry(&copy_as, "With _Formatting", "table.copy-with-formatting", Some("<Primary><Shift>c"));
    entry(&copy_as, "_Raw Values", "table.copy-raw-values", None);
    let menu = gio::Menu::new();
    menu.append_submenu(Some("_Select"), &select);
    entry(&menu, "_Copy", "table.copy", Some("<Primary>c"));
    menu.append_submenu(Some("Copy _As"), &copy_as);
    menu
}

fn copy_progress_text(done: usize, total: usize) -> String {
    format!("Copied {done} of {total} rows")
}

pub(crate) fn freeze_header() -> bool {
    FREEZE_HEADER.with(Cell::get)
}

/// Shows or hides the row numbers in the gutter of every table view.
pub(crate) fn set_show_row_numbers(enabled: bool) {
    SHOW_ROW_NUMBERS.with(|flag| flag.set(enabled));
    let views: Vec<Rc<TableCanvas>> = VIEWS.with(|views| views.borrow().iter().filter_map(Weak::upgrade).collect());
    for view in views {
        view.apply_row_numbers();
    }
}

/// Whether the gutter shows row numbers.
pub(crate) fn show_row_numbers() -> bool {
    SHOW_ROW_NUMBERS.with(Cell::get)
}

/// Turns the alternating row background on or off for every table view, redrawing them when it
/// changes. It is the "Alternate background colors" preference.
pub(crate) fn set_alternate_rows(enabled: bool) {
    if ALTERNATE_ROWS.with(|flag| flag.replace(enabled)) == enabled {
        return;
    }
    for view in all_views() {
        view.paint.queue_draw();
    }
}

fn alternate_rows() -> bool {
    ALTERNATE_ROWS.with(Cell::get)
}

#[derive(Clone, Copy)]
enum Direction {
    Right,
    Down,
}

thread_local! {
    static GUTTER_CURSORS: RefCell<Option<(Option<gtk::gdk::Cursor>, Option<gtk::gdk::Cursor>)>> = const { RefCell::new(None) };
}

/// Returns the arrow cursor for a gutter: it points the way the selected data lies.
fn gutter_cursor(direction: Direction) -> Option<gtk::gdk::Cursor> {
    GUTTER_CURSORS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let (right, down) = cache.get_or_insert_with(|| (draw_arrow_cursor(Direction::Right), draw_arrow_cursor(Direction::Down)));
        match direction {
            Direction::Right => right.clone(),
            Direction::Down => down.clone(),
        }
    })
}

/// Draws a dark arrow with a light outline into a cursor image.
fn draw_arrow_cursor(direction: Direction) -> Option<gtk::gdk::Cursor> {
    const SIZE: i32 = 24;
    let mut surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, SIZE, SIZE).ok()?;
    {
        let cr = gtk::cairo::Context::new(&surface).ok()?;
        if matches!(direction, Direction::Down) {
            // Draw the right arrow turned a quarter.
            cr.translate(f64::from(SIZE), 0.0);
            cr.rotate(std::f64::consts::FRAC_PI_2);
        }
        cr.move_to(3.0, 9.5);
        cr.line_to(13.0, 9.5);
        cr.line_to(13.0, 4.0);
        cr.line_to(21.0, 12.0);
        cr.line_to(13.0, 20.0);
        cr.line_to(13.0, 14.5);
        cr.line_to(3.0, 14.5);
        cr.close_path();
        cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
        cr.set_line_width(3.0);
        cr.set_line_join(gtk::cairo::LineJoin::Round);
        let _ = cr.stroke_preserve();
        cr.set_source_rgba(0.08, 0.08, 0.08, 1.0);
        let _ = cr.fill();
    }
    surface.flush();
    let stride = surface.stride() as usize;
    let data = surface.data().ok()?.to_vec();
    let texture = gtk::gdk::MemoryTexture::new(
        SIZE,
        SIZE,
        gtk::gdk::MemoryFormat::B8g8r8a8Premultiplied,
        &glib::Bytes::from_owned(data),
        stride,
    );
    // The arrow's tip is what points at things.
    let (x, y) = if matches!(direction, Direction::Right) { (21, 12) } else { (12, 21) };
    Some(gtk::gdk::Cursor::from_texture(&texture, x, y, None))
}

/// Where a pinch zooms around, in the coordinates of the widget the gesture is on.
///
/// Fingers on a touchscreen give a center between them. A touchpad pinch has no touch points and
/// may report no position or (0, 0), so the pointer is asked for instead.
pub(crate) fn pinch_anchor(gesture: &gtk::GestureZoom, tracked_pointer: Option<(f64, f64)>) -> Option<(f64, f64)> {
    let center = gesture.bounding_box_center().filter(|(x, y)| x.abs() + y.abs() > 0.5);
    if gesture.sequences().len() >= 2 && center.is_some() {
        return center;
    }
    let on_widget = gesture.widget().and_then(|widget| pointer_position(&widget));
    on_widget.or(tracked_pointer).or(center)
}

/// Asks the pointer device where it is, in a widget's coordinates; `None` when it is elsewhere.
fn pointer_position(widget: &gtk::Widget) -> Option<(f64, f64)> {
    let pointer = widget.display().default_seat()?.pointer()?;
    let (surface, x, y) = pointer.surface_at_position();
    surface?;
    let native = widget.native()?;
    let (offset_x, offset_y) = native.surface_transform();
    let point = native.compute_point(widget, &gtk::graphene::Point::new((x - offset_x) as f32, (y - offset_y) as f32))?;
    Some((f64::from(point.x()), f64::from(point.y())))
}

fn showing_view() -> Option<Rc<TableCanvas>> {
    VIEWS.with(|views| views.borrow().iter().filter_map(Weak::upgrade).find(|view| view.paint.is_mapped()))
}

/// What is being dragged to resize a column or a row.
#[derive(Clone, Copy)]
enum ResizeKind {
    Column { index: usize, left_side: bool },
    /// Every body row. `multiple` is how many row heights lie between the grid's top and the
    /// dragged edge, so the edge follows the pointer.
    Rows { multiple: f64, top_side: bool },
    Header,
}

#[derive(Clone, Copy)]
struct ResizeDrag {
    kind: ResizeKind,
    /// The size at 100% zoom when the drag began.
    start_size: f64,
}

/// What a rubber-band drag selects.
#[derive(Clone, Copy, PartialEq)]
enum BandKind {
    /// Whatever header and data cells the rectangle touches.
    Cells,
    Columns,
    Rows,
}

/// A selection being dragged out with the pointer. Points are in content coordinates.
struct Band {
    kind: BandKind,
    anchor: ReportSelection,
    start: (f64, f64),
    current: (f64, f64),
    last: Option<ReportSelection>,
    /// The cells the rectangle covered last time: first and last column and row, and whether it
    /// touches the header and the body.
    cells_key: Option<(usize, usize, usize, usize, bool, bool)>,
    moved: bool,
}

/// How far the pointer must move before a press becomes a rubber band, in pixels.
const BAND_START_DISTANCE_PX: f64 = 4.0;

struct CanvasState {
    /// Set by a double click that fitted a column or row, so the drag that press also starts
    /// cannot put the old size back.
    ignore_drag: bool,
    /// The rubber band being dragged, if any.
    band: Option<Band>,
    layout: GridLayout,
    selection: Vec<ReportSelection>,
    anchor: Option<ReportSelection>,
    /// Keep the header band at the top of the view while rows scroll under it.
    freeze_header: bool,
    /// Show row numbers in the gutter.
    show_row_numbers: bool,
    /// Where the pointer last was, in viewport pixels.
    pointer: (f64, f64),
    resize: Option<ResizeDrag>,
    /// Column widths that fit their content, at 100% zoom; double-clicking an edge returns to them.
    fit_widths: Vec<f64>,
    /// Empty space after the last column, left for the minimap.
    right_margin: f64,
}

struct TableCanvas {
    state: RefCell<CanvasState>,
    result: Rc<QueryResult>,
    formats: CellFormats,
    style: GridStyle,
    /// The parts of the table that are drawn already.
    strips: RefCell<Strips>,
    /// Whether strips are being drawn ahead of the scrolling.
    drawing_ahead: Cell<bool>,
    size_key: u64,
    scroller: gtk::ScrolledWindow,
    /// Gives the scroller its scroll range; nothing is drawn on it, but it takes the input.
    spacer: gtk::DrawingArea,
    /// The grid, drawn at the size of the viewport underneath the scroller.
    paint: gtk::DrawingArea,
    input_sender: relm4::Sender<WorkspaceInput>,
    suppress_scroll_redraw: Cell<bool>,
    /// The overlay the table and the copy popup sit in.
    overlay: RefCell<Option<gtk::Overlay>>,
    /// Where the scroll position is headed after a zoom, until the scroller catches up. A pinch
    /// zooms many times before it does, and each step must start from where the last one left off.
    pending_scroll: Cell<Option<(f64, f64)>>,
    scroll_scheduled: Cell<bool>,
    /// The copy under way, if any.
    copying: RefCell<Option<Rc<CopyRun>>>,
    /// What the entries of the menu do.
    menu_actions: RefCell<Option<gio::SimpleActionGroup>>,
}

/// A copy to the clipboard running a slice at a time between screen updates.
struct CopyRun {
    cancelled: Cell<bool>,
    /// The popup and its progress label, once it is showing.
    popup: RefCell<Option<(gtk::Frame, gtk::Label)>>,
    done: Cell<usize>,
    total: usize,
}

/// Builds the table view for one query result.
pub(super) fn build(
    query_result: &QueryResult,
    formats: &FormatSettings,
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
        scroller.set_child(Some(&super::build_placeholder_label(
            "The query completed without returning a result set.",
        )));
        return scroller.upcast();
    }

    let cell_formats = CellFormats::new(query_result, formats);
    // Widths that fit the content, measured once at 100%. Zoom only multiplies them.
    let fit_widths: Vec<f64> = super::measure_sampled_column_widths(&scroller, query_result, 100.0, &cell_formats, body_style)
        .into_iter()
        .map(f64::from)
        .collect();
    let size_key = {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for column in &query_result.columns {
            column.name.hash(&mut hasher);
        }
        hasher.finish()
    };
    // A table that fits the window finds its zoom once it has a size.
    let start = zoom_state();
    let start_zoom = if start.mode == ZoomMode::Fit { 1.0 } else { start.factor };
    let mut layout = GridLayout::new(fit_widths.clone(), query_result.rows.len(), start_zoom);
    if let Some((widths, rows)) = SIZES.with(|sizes| sizes.borrow().get(&size_key).cloned()) {
        layout.restore_sizes(widths, rows);
    }

    let paint = gtk::DrawingArea::new();
    paint.set_hexpand(true);
    paint.set_vexpand(true);
    paint.set_can_target(false);
    // Assistive tools see one grid with its size; the selection is announced as it changes.
    let spacer: gtk::DrawingArea = glib::Object::builder()
        .property("accessible-role", gtk::AccessibleRole::Grid)
        .build();
    let size = format!("{} rows, {} columns", query_result.rows.len(), query_result.columns.len());
    spacer.update_property(&[
        gtk::accessible::Property::Label("Query result table"),
        gtk::accessible::Property::Description(&size),
    ]);
    spacer.set_focusable(true);
    spacer.set_hexpand(true);
    spacer.set_vexpand(true);
    scroller.set_child(Some(&spacer));
    // The table is one widget to GTK, and would be scrolled to its top each time it gets the keyboard.
    if let Some(viewport) = scroller.child().and_downcast::<gtk::Viewport>() {
        viewport.set_scroll_to_focus(false);
    }

    // The minimap has a panel of its own beside the table, so the table needs no room for it.
    let right_margin = 0.0;
    let base_font = scroller
        .pango_context()
        .font_description()
        .unwrap_or_else(gtk::pango::FontDescription::new);
    let dark = relm4::adw::StyleManager::default().is_dark();
    {
        let paint = paint.downgrade();
        relm4::adw::StyleManager::default().connect_dark_notify(move |_| {
            if let Some(paint) = paint.upgrade() {
                paint.queue_draw();
            }
        });
    }
    let foreground = {
        let color = paint.color();
        (f64::from(color.red()), f64::from(color.green()), f64::from(color.blue()), f64::from(color.alpha()))
    };
    let style = GridStyle {
        foreground,
        background: if dark { (0.14, 0.14, 0.15, 1.0) } else { (1.0, 1.0, 1.0, 1.0) },
        selected_background: parse_hex_color("#b8eee6").unwrap_or(foreground),
        selected_foreground: parse_hex_color("#2b2f33").unwrap_or(foreground),
        header_selected_background: parse_hex_color("#006c66").unwrap_or(foreground),
        header_selected_foreground: (1.0, 1.0, 1.0, 1.0),
        base_font,
        header_style: style_override(header_style),
        body_style: style_override(body_style),
    };

    let canvas = Rc::new(TableCanvas {
        state: RefCell::new(CanvasState {
            layout,
            selection: selected_elements.to_vec(),
            anchor: selected_elements.last().cloned(),
            band: None,
            ignore_drag: false,
            freeze_header: freeze_header(),
            show_row_numbers: false,
            pointer: (0.0, 0.0),
            resize: None,
            fit_widths,
            right_margin,
        }),
        result: Rc::new(query_result.clone()),
        formats: cell_formats,
        style,
        strips: RefCell::new(Strips::default()),
        drawing_ahead: Cell::new(false),
        size_key,
        scroller: scroller.clone(),
        spacer: spacer.clone(),
        paint: paint.clone(),
        input_sender,
        overlay: RefCell::new(None),
        pending_scroll: Cell::new(None),
        scroll_scheduled: Cell::new(false),
        copying: RefCell::new(None),
        menu_actions: RefCell::new(None),
        suppress_scroll_redraw: Cell::new(false),
    });
    VIEWS.with(|views| {
        let mut views = views.borrow_mut();
        views.retain(|view| view.strong_count() > 0);
        views.push(Rc::downgrade(&canvas));
    });
    canvas.update_extent();
    if show_row_numbers() {
        canvas.apply_row_numbers();
    }

    {
        let canvas = canvas.clone();
        paint.set_draw_func(move |_, cr, _, _| canvas.draw(cr));
    }
    for adjustment in [scroller.hadjustment(), scroller.vadjustment()] {
        let paint = paint.clone();
        adjustment.connect_value_changed({
            let paint = paint.clone();
            move |_| paint.queue_draw()
        });
        adjustment.connect_changed(move |_| paint.queue_draw());
    }
    canvas.install_pointer_input();
    canvas.install_keyboard_input();
    // The table takes the keyboard when it appears, so copy and the zoom keys work at once. It does not take the keyboard
    // from anything else in the window: a report is rebuilt while it runs, and that must not move focus out of the
    // assistant's composer.
    spacer.connect_map(|spacer| {
        let spacer = spacer.clone();
        glib::idle_add_local_once(move || crate::ui::focus::take_keyboard_if_free(spacer.upcast_ref()));
    });

    let overlay = gtk::Overlay::new();
    overlay.set_hexpand(true);
    overlay.set_vexpand(true);
    overlay.set_child(Some(&paint));
    overlay.add_overlay(&scroller);
    canvas.install_pinch(&overlay);
    canvas.install_menu(&overlay);
    {
        // Keep the zoom that fits the window right as the window changes size, and when this
        // query's table is shown again.
        let weak = Rc::downgrade(&canvas);
        paint.connect_resize(move |_, _, _| {
            if let Some(canvas) = weak.upgrade()
                && zoom_state().mode == ZoomMode::Fit
            {
                canvas.apply_zoom_state();
            }
        });
        let weak = Rc::downgrade(&canvas);
        paint.connect_map(move |_| {
            if let Some(canvas) = weak.upgrade() {
                canvas.apply_zoom_state();
            }
        });
    }
    *canvas.overlay.borrow_mut() = Some(overlay.clone());
    let panel = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    panel.set_hexpand(true);
    panel.set_vexpand(true);
    if !show_minimap {
        panel.append(&overlay);
    }
    if show_minimap {
        let tiles = Rc::new(super::minimap::table_tiles(
            query_result,
            &canvas.state.borrow().fit_widths.iter().map(|width| width.round() as i32).collect::<Vec<_>>(),
            &canvas.formats,
        ));
        let minimap = super::minimap::build(
            minimap_mode,
            &scroller.hadjustment(),
            &scroller.vadjustment(),
            minimap_show_diff,
            minimap_diff_sensitivity,
            tiles,
        );
        // Clear of the table's scrollbar already, because it sits beside the table's panel.
        minimap.set_margin_end(0);
        // The minimap panel can be widened by dragging its divider; it keeps at least its width.
        panel.append(&crate::ui::workspace::split_panel::split_with_side_panel(
            "table-minimap",
            &overlay,
            &minimap,
            true,
        ));
    }
    // The canvas lives as long as the widget does.
    unsafe {
        panel.set_data("table-canvas", canvas.clone());
    }
    panel.upcast()
}

impl TableCanvas {
    fn content_size(&self) -> (f64, f64) {
        let state = self.state.borrow();
        (state.layout.content_width() + state.right_margin, state.layout.content_height())
    }

    /// Gives the scroller the size of the whole grid and redraws.
    fn update_extent(&self) {
        let (width, height) = self.content_size();
        self.spacer.set_content_width(width.ceil().min(f64::from(i32::MAX)) as i32);
        self.spacer.set_content_height(height.ceil().min(f64::from(i32::MAX)) as i32);
        self.paint.queue_draw();
    }

    fn view_rect(&self) -> (f64, f64, f64, f64) {
        let (h, v) = (self.scroller.hadjustment(), self.scroller.vadjustment());
        (h.value(), v.value(), h.value() + h.page_size(), v.value() + v.page_size())
    }

    /// The part of the content in view, with its corner on a whole pixel of the screen.
    fn view_on_pixels(&self, scale: f64) -> (f64, f64, f64, f64) {
        let view = self.view_rect();
        let (left, top) = (snapped(view.0, scale), snapped(view.1, scale));
        (left, top, left + view.2 - view.0, top + view.3 - view.1)
    }

    /// The style in the colors of the theme.
    fn themed_style(&self) -> GridStyle {
        // Colors follow the theme at every paint, so a theme switch shows without a rebuild.
        let mut style = self.style.clone();
        if relm4::adw::StyleManager::default().is_dark() {
            style.foreground = (0.93, 0.93, 0.94, 1.0);
            style.background = (0.14, 0.14, 0.15, 1.0);
        } else {
            style.foreground = (0.12, 0.13, 0.14, 1.0);
            style.background = (1.0, 1.0, 1.0, 1.0);
        }
        style
    }

    fn painter<'a>(&'a self, state: &'a CanvasState, style: &'a GridStyle) -> GridPainter<'a> {
        GridPainter {
            layout: &state.layout,
            result: &self.result,
            formats: &self.formats,
            selection: &state.selection,
            style,
            freeze_header: state.freeze_header,
            show_row_numbers: state.show_row_numbers,
            alternate_rows: alternate_rows(),
        }
    }

    /// Goes on with the text once a paint is over: with what that paint left for later, or else ahead of the scrolling.
    fn draw_later(self: &Rc<Self>, painted: Painted) {
        let canvas = Rc::downgrade(self);
        if painted == Painted::WithBars {
            glib::idle_add_local_once(move || {
                if let Some(canvas) = canvas.upgrade() {
                    canvas.paint.queue_draw();
                }
            });
            return;
        }
        if self.drawing_ahead.replace(true) {
            return;
        }
        // One strip at a time, after everything else there is to do.
        glib::idle_add_local_full(glib::Priority::LOW, move || {
            let Some(canvas) = canvas.upgrade() else { return glib::ControlFlow::Break };
            let more = canvas.paint.is_mapped() && {
                let scale = f64::from(canvas.paint.scale_factor().max(1));
                let (state, style) = (canvas.state.borrow(), canvas.themed_style());
                canvas.strips.borrow_mut().draw_ahead(&canvas.painter(&state, &style), canvas.view_on_pixels(scale), scale)
            };
            if more {
                return glib::ControlFlow::Continue;
            }
            canvas.drawing_ahead.set(false);
            glib::ControlFlow::Break
        });
    }

    fn draw(self: &Rc<Self>, cr: &gtk::cairo::Context) {
        let state = self.state.borrow();
        let style = self.themed_style();
        let background = style.background;
        cr.set_source_rgba(background.0, background.1, background.2, background.3);
        let _ = cr.paint();
        super::grid::use_table_text(cr);
        let scale = f64::from(self.paint.scale_factor().max(1));
        let view = self.view_on_pixels(scale);
        // Nothing is drawn under the scrollbars.
        cr.rectangle(0.0, 0.0, view.2 - view.0, view.3 - view.1);
        cr.clip();
        cr.translate(-view.0, -view.1);
        let painter = self.painter(&state, &style);
        let painted = self.strips.borrow_mut().paint(&painter, cr, view, scale);
        painter.draw_header_band(cr, view);
        self.draw_later(painted);
        if let Some(band) = state.band.as_ref().filter(|band| band.moved) {
            let (x, y) = (band.start.0.min(band.current.0), band.start.1.min(band.current.1));
            let (width, height) = ((band.start.0 - band.current.0).abs(), (band.start.1 - band.current.1).abs());
            cr.rectangle(x, y, width, height);
            cr.set_source_rgba(0.10, 0.65, 1.0, 0.18);
            let _ = cr.fill_preserve();
            cr.set_source_rgba(0.10, 0.65, 1.0, 0.9);
            cr.set_line_width(1.0);
            let _ = cr.stroke();
        }
    }

    // ---- zoom ----

    /// Where zooming should stay put: the pointer, or the middle of the view.
    fn pointer_anchor(&self) -> Option<(f64, f64)> {
        let (h, v) = (self.scroller.hadjustment(), self.scroller.vadjustment());
        let (x, y) = self.state.borrow().pointer;
        let inside = x >= 0.0 && y >= 0.0 && x <= h.page_size() && y <= v.page_size();
        inside.then_some((x, y))
    }

    /// Zooms by a factor on the user's say-so: the zoom controls then show no choice.
    fn zoom_by(self: &Rc<Self>, factor: f64, anchor: Option<(f64, f64)>) {
        let zoom = self.state.borrow().layout.zoom() * factor;
        self.user_zoom(zoom, anchor);
    }

    /// Zooms to a level the user chose by hand, here and in the table's other query tabs.
    fn user_zoom(self: &Rc<Self>, zoom: f64, anchor: Option<(f64, f64)>) {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        store_zoom(ZoomMode::Manual, zoom);
        self.set_zoom(zoom, anchor);
        for view in all_views() {
            if !Rc::ptr_eq(&view, self) {
                view.apply_zoom_state();
            }
        }
    }

    /// Brings the gutter in line with the row numbers setting: wide enough for the largest number
    /// when they show, the plain selector width otherwise.
    fn apply_row_numbers(self: &Rc<Self>) {
        let enabled = show_row_numbers();
        {
            let mut state = self.state.borrow_mut();
            let width = if enabled {
                super::grid::row_number_gutter_width(&self.style, self.result.rows.len())
            } else {
                0.0
            };
            state.show_row_numbers = enabled;
            state.layout.set_selector_base(width);
        }
        self.update_extent();
        // A table sized to fit the window has a different natural width now.
        if zoom_state().mode == ZoomMode::Fit {
            self.apply_zoom_state();
        }
    }

    /// Brings the zoom in line with what the table layout's zoom controls say.
    fn apply_zoom_state(self: &Rc<Self>) {
        let state = zoom_state();
        let zoom = if state.mode == ZoomMode::Fit { self.fit_zoom() } else { state.factor };
        self.set_zoom(zoom, None);
    }

    /// The zoom at which the whole width of the table fits the view, less room for the scrollbar
    /// and for grabbing the last column's edge.
    fn fit_zoom(&self) -> f64 {
        let width = f64::from(self.paint.width());
        let state = self.state.borrow();
        let natural = state.layout.content_width() / state.layout.zoom();
        if width <= FIT_RESERVE_PX + 1.0 || natural <= 0.0 {
            return state.layout.zoom();
        }
        ((width - FIT_RESERVE_PX) / natural).clamp(MIN_ZOOM, MAX_ZOOM)
    }

    /// Sets the zoom, keeping the point under `anchor` (in viewport pixels) where it is.
    fn set_zoom(self: &Rc<Self>, zoom: f64, anchor: Option<(f64, f64)>) {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let old = self.state.borrow().layout.zoom();
        if (zoom - old).abs() < 1e-9 {
            return;
        }
        let (h, v) = (self.scroller.hadjustment(), self.scroller.vadjustment());
        let (anchor_x, anchor_y) = anchor.unwrap_or((h.page_size() / 2.0, v.page_size() / 2.0));
        let ratio = zoom / old;
        // Every size scales with the zoom, so a point of the grid moves by exactly the ratio.
        let (from_x, from_y) = self.pending_scroll.get().unwrap_or((h.value(), v.value()));
        let target_x = ((from_x + anchor_x) * ratio - anchor_x).max(0.0);
        let target_y = ((from_y + anchor_y) * ratio - anchor_y).max(0.0);
        self.pending_scroll.set(Some((target_x, target_y)));
        self.state.borrow_mut().layout.set_zoom(zoom);
        self.update_extent();
        if !self.scroll_scheduled.replace(true) {
            let canvas = self.clone();
            glib::idle_add_local_once(move || {
                canvas.scroll_scheduled.set(false);
                if let Some((x, y)) = canvas.pending_scroll.take() {
                    canvas.scroller.hadjustment().set_value(x);
                    canvas.scroller.vadjustment().set_value(y);
                }
                canvas.paint.queue_draw();
            });
        }
    }

    fn install_pinch(self: &Rc<Self>, overlay: &gtk::Overlay) {
        let pinch = gtk::GestureZoom::new();
        pinch.set_propagation_phase(gtk::PropagationPhase::Capture);
        let start = Rc::new(Cell::new(1.0_f64));
        {
            let canvas = self.clone();
            let start = start.clone();
            pinch.connect_begin(move |_, _| start.set(canvas.state.borrow().layout.zoom()));
        }
        {
            let canvas = self.clone();
            pinch.connect_scale_changed(move |gesture, scale| {
                let anchor = pinch_anchor(gesture, canvas.pointer_anchor());
                canvas.user_zoom(start.get() * scale, anchor);
            });
        }
        overlay.add_controller(pinch);
    }

    // ---- keyboard ----

    fn install_keyboard_input(self: &Rc<Self>) {
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let canvas = self.clone();
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            use gtk::gdk::Key;
            let control = modifiers.contains(crate::platform::primary_modifier());
            match key {
                Key::c | Key::C if control => {
                    let kind = if modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
                        CopyKind::WithFormatting
                    } else {
                        CopyKind::Plain
                    };
                    if canvas.copy_selection(kind) {
                        return glib::Propagation::Stop;
                    }
                    glib::Propagation::Proceed
                }
                Key::Menu => {
                    canvas.show_menu_from_keyboard();
                    glib::Propagation::Stop
                }
                Key::F10 if modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK) => {
                    canvas.show_menu_from_keyboard();
                    glib::Propagation::Stop
                }
                Key::plus | Key::equal | Key::KP_Add => {
                    canvas.zoom_by(KEY_ZOOM_STEP, canvas.pointer_anchor());
                    glib::Propagation::Stop
                }
                Key::minus | Key::KP_Subtract | Key::underscore => {
                    canvas.zoom_by(1.0 / KEY_ZOOM_STEP, canvas.pointer_anchor());
                    glib::Propagation::Stop
                }
                Key::_0 | Key::KP_0 => {
                    choose_actual_zoom();
                    glib::Propagation::Stop
                }
                Key::Up | Key::Down | Key::Left | Key::Right | Key::Page_Up | Key::Page_Down | Key::Home | Key::End
                    if !control =>
                {
                    canvas.scroll_with_key(key);
                    glib::Propagation::Stop
                }
                Key::Escape => {
                    // Escape cancels a resize that is under way.
                    if canvas.cancel_resize() {
                        return glib::Propagation::Stop;
                    }
                    glib::Propagation::Proceed
                }
                _ => glib::Propagation::Proceed,
            }
        });
        self.spacer.add_controller(keys);
    }

    /// Scrolls the table for an arrow, page, home or end key.
    fn scroll_with_key(&self, key: gtk::gdk::Key) {
        use gtk::gdk::Key;
        let (h, v) = (self.scroller.hadjustment(), self.scroller.vadjustment());
        let (row_step, column_step) = {
            let state = self.state.borrow();
            (state.layout.row_height(0).max(8.0), state.layout.base_column_width(0).max(8.0) * state.layout.zoom() * 0.5)
        };
        let move_by = |adjustment: &gtk::Adjustment, delta: f64| {
            let top = (adjustment.upper() - adjustment.page_size()).max(0.0);
            adjustment.set_value((adjustment.value() + delta).clamp(0.0, top));
        };
        match key {
            Key::Up => move_by(&v, -row_step),
            Key::Down => move_by(&v, row_step),
            Key::Left => move_by(&h, -column_step),
            Key::Right => move_by(&h, column_step),
            Key::Page_Up => move_by(&v, -v.page_size() * 0.9),
            Key::Page_Down => move_by(&v, v.page_size() * 0.9),
            Key::Home => v.set_value(0.0),
            Key::End => v.set_value((v.upper() - v.page_size()).max(0.0)),
            _ => {}
        }
    }

    // ---- pointer ----

    fn install_pointer_input(self: &Rc<Self>) {
        // Hovering: remember the pointer for zooming, and show what can be grabbed.
        let motion = gtk::EventControllerMotion::new();
        {
            let canvas = self.clone();
            motion.connect_motion(move |_, x, y| canvas.on_motion(x, y));
        }
        self.spacer.add_controller(motion);

        let click = gtk::GestureClick::new();
        click.set_button(gtk::gdk::BUTTON_PRIMARY);
        {
            let canvas = self.clone();
            click.connect_pressed(move |gesture, presses, x, y| {
                let _ = canvas.spacer.grab_focus();
                let hit = canvas.hit(x, y);
                canvas.state.borrow_mut().ignore_drag = false;
                if matches!(hit, GridHit::ColumnEdge { .. } | GridHit::RowEdge { .. } | GridHit::HeaderEdge) {
                    // A double click on an edge fits the column or row to its content.
                    if presses >= 2 {
                        canvas.reset_size(hit);
                        // The drag this press began remembered the old size; drop it, so the
                        // slightest movement cannot put that size back.
                        let mut state = canvas.state.borrow_mut();
                        state.resize = None;
                        state.ignore_drag = true;
                    }
                    return;
                }
                canvas.on_press(hit, gesture.current_event_state());
            });
        }
        self.spacer.add_controller(click);

        let drag = gtk::GestureDrag::new();
        drag.set_button(gtk::gdk::BUTTON_PRIMARY);
        {
            let canvas = self.clone();
            drag.connect_drag_begin(move |gesture, x, y| {
                if canvas.state.borrow().ignore_drag {
                    return;
                }
                let hit = canvas.hit(x, y);
                canvas.begin_resize(hit);
                if canvas.state.borrow().resize.is_none() {
                    canvas.begin_band(hit, (x, y), gesture.current_event_state());
                }
            });
        }
        {
            let canvas = self.clone();
            drag.connect_drag_update(move |_, dx, dy| {
                if canvas.state.borrow().resize.is_some() {
                    canvas.update_resize(dx, dy);
                } else {
                    canvas.update_band(dx, dy);
                }
            });
        }
        {
            let canvas = self.clone();
            drag.connect_drag_end(move |_, _, _| {
                canvas.finish_resize();
                canvas.finish_band();
                canvas.state.borrow_mut().ignore_drag = false;
            });
        }
        self.spacer.add_controller(drag);
    }

    fn hit(&self, x: f64, y: f64) -> GridHit {
        let state = self.state.borrow();
        state.layout.hit_test(x, self.height_in_grid(&state, y), &state.selection)
    }

    /// The cell at a point, for what has nothing to do with the edges that can be dragged.
    fn cell_at(&self, x: f64, y: f64) -> GridHit {
        let state = self.state.borrow();
        state.layout.cell_at(x, self.height_in_grid(&state, y))
    }

    /// Where a point is in the grid. A frozen header is drawn over the top of the view, wherever the rows have scrolled to.
    fn height_in_grid(&self, state: &CanvasState, y: f64) -> f64 {
        let top = self.scroller.vadjustment().value();
        if state.freeze_header && y >= top && y - top < state.layout.header_height() { y - top } else { y }
    }

    fn on_motion(&self, x: f64, y: f64) {
        let (h, v) = (self.scroller.hadjustment(), self.scroller.vadjustment());
        self.state.borrow_mut().pointer = (x - h.value(), y - v.value());
        if self.state.borrow().resize.is_some() {
            return;
        }
        // The gutters point the way the data they select lies.
        match self.hit(x, y) {
            GridHit::ColumnEdge { .. } => self.spacer.set_cursor_from_name(Some("col-resize")),
            GridHit::RowEdge { .. } | GridHit::HeaderEdge => self.spacer.set_cursor_from_name(Some("row-resize")),
            GridHit::Corner => self.spacer.set_cursor_from_name(Some("crosshair")),
            GridHit::ColumnStrip(_) => self.spacer.set_cursor(gutter_cursor(Direction::Down).as_ref()),
            GridHit::RowSelector(_) => self.spacer.set_cursor(gutter_cursor(Direction::Right).as_ref()),
            GridHit::HeaderCell(_) => self.spacer.set_cursor_from_name(Some("pointer")),
            _ => self.spacer.set_cursor(None),
        }
    }

    /// Applies a click on a part of the grid to the selection and tells the application.
    fn on_press(&self, hit: GridHit, modifiers: gtk::gdk::ModifierType) {
        let mode = if modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
            TableSelectionMode::Extend
        } else if modifiers.contains(crate::platform::primary_modifier()) {
            TableSelectionMode::Toggle
        } else {
            TableSelectionMode::Replace
        };
        let mut state = self.state.borrow_mut();
        let next = match hit {
            GridHit::Corner => {
                let next = next_select_all_target(&state.selection);
                state.anchor = Some(if matches!(next, ReportSelection::AllWithHeaders) {
                    ReportSelection::AllWithHeaders
                } else {
                    ReportSelection::All
                });
                vec![next]
            }
            GridHit::ColumnStrip(column) => {
                let target = ReportSelection::Column { column };
                if matches!(mode, TableSelectionMode::Replace) {
                    state.anchor = Some(target);
                    next_column_gutter_selection(&state.selection, column)
                } else {
                    self.apply(&mut state, target, mode)
                }
            }
            GridHit::HeaderCell(column) => self.apply(&mut state, ReportSelection::HeaderCell { row: 0, column }, mode),
            GridHit::RowSelector(row) => self.apply(&mut state, ReportSelection::Row { row }, mode),
            GridHit::DataCell { row, column } => self.apply(&mut state, ReportSelection::DataCell { row, column }, mode),
            _ => return,
        };
        drop(state);
        self.select(next);
    }

    /// Shows a selection and tells the application of it.
    fn select(&self, selection: Vec<ReportSelection>) {
        self.state.borrow_mut().selection = selection.clone();
        self.paint.queue_draw();
        self.announce_selection(&selection);
        self.input_sender.emit(WorkspaceInput::SelectReportElements(selection));
    }

    // ---- menu ----

    /// Sets up the menu for selecting and copying, and what its entries do.
    fn install_menu(self: &Rc<Self>, overlay: &gtk::Overlay) {
        let actions = gio::SimpleActionGroup::new();
        for (name, all) in [("select-all", ReportSelection::All), ("select-all-with-headers", ReportSelection::AllWithHeaders)] {
            let action = gio::SimpleAction::new(name, None);
            action.set_enabled(!self.result.rows.is_empty());
            let canvas = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(canvas) = canvas.upgrade() {
                    canvas.state.borrow_mut().anchor = Some(all.clone());
                    canvas.select(vec![all.clone()]);
                }
            });
            actions.add_action(&action);
        }
        for (name, kind) in COPY_ACTIONS {
            let action = gio::SimpleAction::new(name, None);
            let canvas = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(canvas) = canvas.upgrade() {
                    canvas.copy_selection(kind);
                }
            });
            actions.add_action(&action);
        }
        overlay.insert_action_group("table", Some(&actions));
        *self.menu_actions.borrow_mut() = Some(actions);

        let click = gtk::GestureClick::new();
        click.set_button(gtk::gdk::BUTTON_SECONDARY);
        let canvas = Rc::downgrade(self);
        click.connect_pressed(move |_, _, x, y| {
            if let Some(canvas) = canvas.upgrade() {
                let _ = canvas.spacer.grab_focus();
                canvas.select_for_menu(canvas.cell_at(x, y));
                canvas.show_menu(x, y);
            }
        });
        self.spacer.add_controller(click);
    }

    /// Selects what the menu was opened on, unless it is part of the selection already.
    fn select_for_menu(&self, hit: GridHit) {
        let is_selected = {
            let state = self.state.borrow();
            let selection = &state.selection;
            match hit {
                GridHit::Corner => selection.iter().any(|selected| matches!(selected, ReportSelection::All | ReportSelection::AllWithHeaders)),
                GridHit::ColumnStrip(column) => column_is_selected(selection, column),
                GridHit::HeaderCell(column) => header_cell_is_selected(selection, 0, column),
                GridHit::RowSelector(row) => row_is_selected(selection, row),
                GridHit::DataCell { row, column } => data_cell_is_selected(selection, row, column),
                // Nothing to select there.
                _ => true,
            }
        };
        if !is_selected {
            self.on_press(hit, gtk::gdk::ModifierType::empty());
        }
    }

    /// Opens the menu at the cell that was selected last, or as near to it as is in view.
    fn show_menu_from_keyboard(&self) {
        let (left, top, right, bottom) = {
            let (h, v) = (self.scroller.hadjustment(), self.scroller.vadjustment());
            (h.value(), v.value(), h.value() + h.page_size(), v.value() + v.page_size())
        };
        let (x, y) = {
            let state = self.state.borrow();
            let layout = &state.layout;
            let middle_of = |column: usize| (layout.column_left(column) + layout.column_right(column)) / 2.0;
            let header = layout.header_height() / 2.0;
            match state.selection.last() {
                Some(ReportSelection::DataCell { row, column }) => (middle_of(*column), layout.row_bottom(*row)),
                Some(ReportSelection::Row { row }) => (left, layout.row_bottom(*row)),
                Some(ReportSelection::Column { column } | ReportSelection::HeaderCell { column, .. }) => (middle_of(*column), header),
                Some(ReportSelection::All | ReportSelection::AllWithHeaders) | None => ((left + right) / 2.0, (top + bottom) / 2.0),
            }
        };
        self.show_menu(x.min(right).max(left), y.min(bottom).max(top));
    }

    /// Opens the menu at a point of the table.
    fn show_menu(&self, x: f64, y: f64) {
        let has_selection = !self.state.borrow().selection.is_empty();
        if let Some(actions) = self.menu_actions.borrow().as_ref() {
            for (name, _) in COPY_ACTIONS {
                if let Some(action) = actions.lookup_action(name).and_downcast::<gio::SimpleAction>() {
                    action.set_enabled(has_selection);
                }
            }
        }
        let popover = gtk::PopoverMenu::from_model_full(&menu_model(), gtk::PopoverMenuFlags::NESTED);
        popover.set_has_arrow(false);
        popover.set_halign(gtk::Align::Start);
        popover.set_position(gtk::PositionType::Bottom);
        #[allow(clippy::cast_possible_truncation)]
        popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        // On what takes the keyboard for the table, which has it back when the menu closes.
        popover.set_parent(&self.spacer);
        let spacer = self.spacer.clone();
        popover.connect_closed(move |popover| {
            // After the entry that closed it has done its work, which it finds through the table.
            let (popover, spacer) = (popover.clone(), spacer.clone());
            glib::idle_add_local_once(move || {
                popover.unparent();
                drop(spacer);
            });
        });
        popover.popup();
    }

    /// Tells assistive tools what is selected now.
    fn announce_selection(&self, selection: &[ReportSelection]) {
        // Only the AT-SPI and AccessKit backends implement announcements. GTK's fallback
        // ("test") context leaves that hook empty, so announcing through it calls a null
        // pointer and kills the process. That is what happens on Windows unless GTK was built
        // with AccessKit, so announce only when a real backend is in use.
        let backend_announces = self.spacer.at_context().type_().name() != "GtkTestATContext";
        if !backend_announces {
            return;
        }
        let name =|column: usize| self.result.columns.get(column).map_or_else(String::new, |c| c.name.clone());
        let text = match selection.last() {
            None => "Selection cleared".to_string(),
            Some(ReportSelection::All) => "Selected all data".to_string(),
            Some(ReportSelection::AllWithHeaders) => "Selected the whole table".to_string(),
            Some(ReportSelection::HeaderCell { column, .. }) => format!("Selected header {}", name(*column)),
            Some(ReportSelection::Column { column }) => format!("Selected column {}", name(*column)),
            Some(ReportSelection::Row { row }) => format!("Selected row {}", row + 1),
            Some(ReportSelection::DataCell { row, column }) => {
                let value = self
                    .result
                    .rows
                    .get(*row)
                    .and_then(|result_row| result_row.values.get(*column))
                    .map_or("", |cell| cell.text.as_deref().unwrap_or("empty"));
                format!("{}, row {}: {value}", name(*column), row + 1)
            }
        };
        self.spacer.announce(&text, gtk::AccessibleAnnouncementPriority::Medium);
    }

    fn apply(&self, state: &mut CanvasState, target: ReportSelection, mode: TableSelectionMode) -> Vec<ReportSelection> {
        let next = apply_table_selection(&state.selection, state.anchor.as_ref(), target.clone(), mode);
        if !matches!(mode, TableSelectionMode::Extend) {
            state.anchor = Some(target);
        }
        next
    }

    // ---- copying ----

    /// Starts copying the selection to the clipboard without blocking the window; returns
    /// whether there was anything to copy. A popup with the progress and a Cancel button shows
    /// if the copy takes longer than `COPY_PROGRESS_DELAY_MS`.
    fn copy_selection(self: &Rc<Self>, kind: CopyKind) -> bool {
        if self.copying.borrow().is_some() {
            return true;
        }
        let selection = self.state.borrow().selection.clone();
        let job = ClipboardCopyJob::new(&self.result, &selection, kind, self.formats.formatters());
        let Some(mut job) = job else { return false };
        let run = Rc::new(CopyRun {
            cancelled: Cell::new(false),
            popup: RefCell::new(None),
            done: Cell::new(0),
            total: job.total_rows(),
        });
        *self.copying.borrow_mut() = Some(run.clone());
        {
            let (canvas, run) = (self.clone(), run.clone());
            glib::timeout_add_local_once(std::time::Duration::from_millis(super::COPY_PROGRESS_DELAY_MS), move || {
                if canvas.copying.borrow().as_ref().is_some_and(|current| Rc::ptr_eq(current, &run)) {
                    canvas.show_copy_popup(&run);
                }
            });
        }
        let canvas = self.clone();
        glib::idle_add_local(move || {
            if run.cancelled.get() {
                canvas.end_copy(&run);
                return glib::ControlFlow::Break;
            }
            let started = std::time::Instant::now();
            let slice = std::time::Duration::from_millis(super::COPY_SLICE_MS);
            let mut finished = false;
            while started.elapsed() < slice && !finished {
                finished = job.step(&canvas.result, 256);
            }
            run.done.set(job.done_rows());
            if let Some((_, label)) = run.popup.borrow().as_ref() {
                label.set_text(&copy_progress_text(run.done.get(), run.total));
            }
            if !finished {
                return glib::ControlFlow::Continue;
            }
            if let Some(text) = job.take_text() {
                canvas.spacer.display().clipboard().set_text(&text);
            }
            canvas.end_copy(&run);
            glib::ControlFlow::Break
        });
        true
    }

    fn show_copy_popup(self: &Rc<Self>, run: &Rc<CopyRun>) {
        let Some(overlay) = self.overlay.borrow().clone() else { return };
        // The same card the other overlay dialogs use: rounded, with a title, a dimmed status line,
        // a separator and the button at the end.
        let card = gtk::Frame::new(None);
        card.add_css_class("card");
        card.add_css_class("akh-overlay-card");
        card.set_halign(gtk::Align::Center);
        card.set_valign(gtk::Align::Center);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
        for set in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
            set(content.upcast_ref(), 20);
        }
        content.set_width_request(360);
        let title = gtk::Label::new(Some("Copying data to clipboard"));
        title.add_css_class("title-2");
        title.set_halign(gtk::Align::Start);
        let progress = gtk::Label::new(Some(&copy_progress_text(run.done.get(), run.total)));
        progress.add_css_class("dimmed");
        progress.set_halign(gtk::Align::Start);
        let separator = gtk::Separator::new(gtk::Orientation::Horizontal);
        separator.set_margin_top(4);
        let cancel = gtk::Button::with_label("Cancel");
        cancel.set_halign(gtk::Align::End);
        {
            let run = run.clone();
            cancel.connect_clicked(move |_| run.cancelled.set(true));
        }
        content.append(&title);
        content.append(&progress);
        content.append(&separator);
        content.append(&cancel);
        card.set_child(Some(&content));
        overlay.add_overlay(&card);
        *run.popup.borrow_mut() = Some((card, progress));
    }

    fn end_copy(&self, run: &Rc<CopyRun>) {
        if let Some((popup, _)) = run.popup.borrow_mut().take()
            && let Some(overlay) = self.overlay.borrow().as_ref()
        {
            overlay.remove_overlay(&popup);
        }
        *self.copying.borrow_mut() = None;
    }

    // ---- rubber band ----

    /// Starts dragging out a selection from a press on a cell, header, column strip or row selector.
    fn begin_band(&self, hit: GridHit, start: (f64, f64), modifiers: gtk::gdk::ModifierType) {
        let held = gtk::gdk::ModifierType::SHIFT_MASK | crate::platform::primary_modifier();
        if modifiers.intersects(held) {
            return;
        }
        let (kind, anchor) = match hit {
            GridHit::DataCell { row, column } => (BandKind::Cells, ReportSelection::DataCell { row, column }),
            GridHit::HeaderCell(column) => (BandKind::Cells, ReportSelection::HeaderCell { row: 0, column }),
            GridHit::ColumnStrip(column) => (BandKind::Columns, ReportSelection::Column { column }),
            GridHit::RowSelector(row) => (BandKind::Rows, ReportSelection::Row { row }),
            _ => return,
        };
        self.state.borrow_mut().band = Some(Band { kind, anchor, start, current: start, last: None, cells_key: None, moved: false });
    }

    fn update_band(&self, dx: f64, dy: f64) {
        let mut state = self.state.borrow_mut();
        let Some(band) = state.band.as_ref() else { return };
        let current = (band.start.0 + dx, band.start.1 + dy);
        let moved = band.moved || dx.hypot(dy) >= BAND_START_DISTANCE_PX;
        if !moved {
            return;
        }
        let layout = &state.layout;
        // The pointer may leave the grid; the nearest cell stands in for it.
        let column = layout
            .column_at(current.0.clamp(layout.selector_width(), (layout.content_width() - 0.001).max(layout.selector_width())))
            .unwrap_or(0);
        let row = layout
            .row_at(current.1.clamp(layout.header_height(), (layout.content_height() - 0.001).max(layout.header_height())))
            .unwrap_or(0);
        let (left, right) = (band.start.0.min(current.0), band.start.0.max(current.0));
        let (top, bottom) = (band.start.1.min(current.1), band.start.1.max(current.1));
        let first_column = layout
            .column_at(left.clamp(layout.selector_width(), (layout.content_width() - 0.001).max(layout.selector_width())))
            .unwrap_or(0);
        let last_column = layout
            .column_at(right.clamp(layout.selector_width(), (layout.content_width() - 0.001).max(layout.selector_width())))
            .unwrap_or(0);
        let row_at = |y: f64| {
            layout
                .row_at(y.clamp(layout.header_height(), (layout.content_height() - 0.001).max(layout.header_height())))
                .unwrap_or(0)
        };
        let (first_row, last_row) = (row_at(top), row_at(bottom));
        let (kind, anchor, previous) = (band.kind, band.anchor.clone(), band.last.clone());
        let touches_header = top < layout.header_height();
        let touches_body = bottom >= layout.header_height() && layout.row_count() > 0;
        let key = (first_column, last_column, first_row, last_row, touches_header, touches_body);
        let (changed, next, last) = match kind {
            BandKind::Cells => {
                let changed = band.cells_key != Some(key);
                let mut cells = Vec::new();
                if touches_header {
                    cells.extend((first_column..=last_column).map(|column| ReportSelection::HeaderCell { row: 0, column }));
                }
                if touches_body {
                    for row in first_row..=last_row {
                        cells.extend((first_column..=last_column).map(|column| ReportSelection::DataCell { row, column }));
                    }
                }
                (changed, cells, None)
            }
            BandKind::Columns | BandKind::Rows => {
                let target = if kind == BandKind::Columns {
                    ReportSelection::Column { column: last_column }
                } else {
                    ReportSelection::Row { row: last_row }
                };
                let changed = previous.as_ref() != Some(&target);
                let next = apply_table_selection(&[], Some(&anchor), target.clone(), TableSelectionMode::Extend);
                (changed, next, Some(target))
            }
        };
        if let Some(band) = state.band.as_mut() {
            band.current = current;
            band.moved = true;
            band.cells_key = Some(key);
            band.last = last;
        }
        if changed {
            state.selection = next;
            state.anchor = Some(anchor);
        }
        drop(state);
        self.paint.queue_draw();
    }

    fn finish_band(&self) {
        let Some(band) = self.state.borrow_mut().band.take() else { return };
        self.paint.queue_draw();
        if band.moved {
            let selection = self.state.borrow().selection.clone();
            self.announce_selection(&selection);
            self.input_sender.emit(WorkspaceInput::SelectReportElements(selection));
        }
    }

    // ---- resizing ----

    fn begin_resize(&self, hit: GridHit) {
        let mut state = self.state.borrow_mut();
        let drag = match hit {
            GridHit::ColumnEdge { column, left_side } => ResizeDrag {
                kind: ResizeKind::Column { index: column, left_side },
                start_size: state.layout.base_column_width(column),
            },
            GridHit::RowEdge { row, top_side } => ResizeDrag {
                kind: ResizeKind::Rows { multiple: (if top_side { row } else { row + 1 }).max(1) as f64, top_side },
                start_size: state.layout.base_row_heights().1,
            },
            GridHit::HeaderEdge => ResizeDrag {
                kind: ResizeKind::Header,
                start_size: state.layout.base_row_heights().0,
            },
            _ => {
                state.resize = None;
                return;
            }
        };
        state.resize = Some(drag);
    }

    fn update_resize(&self, dx: f64, dy: f64) {
        {
            let mut state = self.state.borrow_mut();
            let Some(drag) = state.resize else { return };
            let zoom = state.layout.zoom();
            match drag.kind {
                ResizeKind::Column { index, left_side } => {
                    let delta = if left_side { -dx } else { dx } / zoom;
                    state.layout.set_base_column_width(index, drag.start_size + delta);
                }
                ResizeKind::Rows { multiple, top_side } => {
                    let delta = if top_side { -dy } else { dy } / zoom / multiple;
                    state.layout.set_base_body_row_height(drag.start_size + delta);
                }
                ResizeKind::Header => state.layout.set_base_header_height(drag.start_size + dy / zoom),
            }
        }
        self.update_extent();
    }

    fn finish_resize(self: &Rc<Self>) {
        let finished = self.state.borrow_mut().resize.take().is_some();
        if finished {
            self.remember_sizes();
            // A table that fits the window keeps fitting it after a column changed size.
            if zoom_state().mode == ZoomMode::Fit {
                self.apply_zoom_state();
            }
        }
    }

    /// Puts back the size a resize started from; returns whether one was under way.
    fn cancel_resize(&self) -> bool {
        let Some(drag) = self.state.borrow_mut().resize.take() else { return false };
        {
            let mut state = self.state.borrow_mut();
            match drag.kind {
                ResizeKind::Column { index, .. } => state.layout.set_base_column_width(index, drag.start_size),
                ResizeKind::Rows { .. } => state.layout.set_base_body_row_height(drag.start_size),
                ResizeKind::Header => state.layout.set_base_header_height(drag.start_size),
            }
        }
        self.update_extent();
        true
    }

    /// Returns a column to the width that fits its content, or the rows to the height that fits their text.
    fn reset_size(self: &Rc<Self>, hit: GridHit) {
        {
            let mut state = self.state.borrow_mut();
            match hit {
                // A column edge fits the column to its widest sampled content on one line.
                GridHit::ColumnEdge { column, .. } => {
                    let fit = fit_column_width(&self.result, &self.formats, &self.style, column)
                        .or_else(|| state.fit_widths.get(column).copied());
                    if let Some(fit) = fit {
                        state.layout.set_base_column_width(column, fit);
                    }
                }
                // A row edge fits the rows to their text at the columns' current widths.
                GridHit::RowEdge { .. } => {
                    let fit = fit_row_height(&state.layout, &self.result, &self.formats, &self.style, false);
                    state.layout.set_base_body_row_height(fit.unwrap_or(BASE_ROW_HEIGHT));
                }
                GridHit::HeaderEdge => {
                    let fit = fit_row_height(&state.layout, &self.result, &self.formats, &self.style, true);
                    state.layout.set_base_header_height(fit.unwrap_or(BASE_HEADER_HEIGHT));
                }
                _ => return,
            }
        }
        self.update_extent();
        self.remember_sizes();
        if zoom_state().mode == ZoomMode::Fit {
            self.apply_zoom_state();
        }
    }

    fn remember_sizes(&self) {
        let state = self.state.borrow();
        let sizes = (state.layout.base_column_widths().to_vec(), state.layout.base_row_heights());
        drop(state);
        SIZES.with(|memory| {
            memory.borrow_mut().insert(self.size_key, sizes);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ResultCell, ResultRow};

    fn table(rows: usize) -> (Rc<TableCanvas>, gtk::Widget, relm4::Receiver<WorkspaceInput>) {
        relm4::adw::init().unwrap();
        let columns = ["a", "b"].map(|name| crate::state::ResultColumn { name: name.into(), source: None, kind: crate::formatting::DataKind::Unknown }).to_vec();
        let mut result = QueryResult::started(columns);
        result.rows = (0..rows).map(|row| ResultRow { values: ["x", "y"].map(|name| ResultCell::value(format!("{name}{row}"))).to_vec() }).collect();
        result.row_count = rows;
        let (sender, receiver) = relm4::channel();
        let widget = build(&result, &FormatSettings::default(), &TableTextStylePreference::default(), &TableTextStylePreference::default(), false, TableMinimapMode::default(), false, 0.5, &[], sender);
        (all_views().pop().unwrap(), widget, receiver)
    }

    #[gtk::test]
    fn the_menu_keeps_a_selection_it_is_opened_in_and_else_selects_what_is_there() {
        let (canvas, _widget, _receiver) = table(3);
        let selected = || canvas.state.borrow().selection.clone();
        let cell = |row, column| ReportSelection::DataCell { row, column };
        canvas.select_for_menu(GridHit::DataCell { row: 1, column: 0 });
        assert_eq!(selected(), [cell(1, 0)]);
        canvas.select(vec![cell(0, 0), cell(1, 0), ReportSelection::Column { column: 1 }]);
        for hit in [GridHit::DataCell { row: 0, column: 0 }, GridHit::DataCell { row: 2, column: 1 }, GridHit::ColumnStrip(1), GridHit::Nothing] {
            canvas.select_for_menu(hit);
            assert_eq!(selected().len(), 3);
        }
        // On the edge of a selected row, which could be dragged there.
        canvas.select(vec![cell(1, 0)]);
        let (x, y) = {
            let layout = &canvas.state.borrow().layout;
            (layout.column_left(1) + 20.0, layout.row_bottom(1) - 1.0)
        };
        assert!(matches!(canvas.hit(x, y), GridHit::RowEdge { .. }));
        canvas.select_for_menu(canvas.cell_at(x, y));
        assert_eq!(selected(), [cell(1, 1)]);
        canvas.select_for_menu(GridHit::RowSelector(2));
        assert_eq!(selected(), [ReportSelection::Row { row: 2 }]);
        canvas.select_for_menu(GridHit::HeaderCell(0));
        assert_eq!(selected(), [ReportSelection::HeaderCell { row: 0, column: 0 }]);
        canvas.select_for_menu(GridHit::Corner);
        assert_eq!(selected(), [ReportSelection::All]);
        canvas.select_for_menu(GridHit::Corner);
        assert_eq!(selected(), [ReportSelection::All], "it does not go on to the headers");
    }

    #[gtk::test]
    fn the_entries_of_the_menu_select_and_copy() {
        let (canvas, widget, _receiver) = table(2);
        let window = gtk::Window::builder().child(&widget).default_width(400).default_height(300).build();
        window.present();
        let settle = || {
            let until = std::time::Instant::now() + std::time::Duration::from_millis(300);
            while std::time::Instant::now() < until {
                glib::MainContext::default().iteration(false);
            }
        };
        settle();
        let enabled = |name: &str| canvas.menu_actions.borrow().as_ref().unwrap().is_action_enabled(name);
        canvas.show_menu_from_keyboard();
        assert!(!enabled("copy") && !enabled("copy-raw-values") && enabled("select-all"));
        settle();
        let menu = || canvas.spacer.first_child().and_downcast::<gtk::PopoverMenu>();
        menu().unwrap().popdown();
        settle();
        assert!(menu().is_none() && canvas.spacer.has_focus(), "the keyboard is back in the table");
        let activate = |name: &str| canvas.spacer.activate_action(name, None).unwrap();
        let copied = || {
            settle();
            let got = Rc::new(RefCell::new(String::new()));
            let into = got.clone();
            canvas.spacer.clipboard().read_text_async(gio::Cancellable::NONE, move |text| {
                into.replace(text.ok().flatten().map(|text| text.to_string()).unwrap_or_default());
            });
            settle();
            got.take()
        };
        activate("table.select-all-with-headers");
        assert_eq!(canvas.state.borrow().selection, [ReportSelection::AllWithHeaders]);
        canvas.show_menu_from_keyboard();
        assert!(enabled("copy") && enabled("copy-with-formatting") && enabled("copy-raw-values"));
        activate("table.copy");
        assert_eq!(copied(), "a\tb\nx0\ty0\nx1\ty1");
        activate("table.select-all");
        activate("table.copy-raw-values");
        assert_eq!(copied(), "x0\ty0\nx1\ty1");
        window.destroy();
    }

    #[gtk::test]
    fn the_table_stays_where_it_is_scrolled_to_when_it_gets_the_keyboard() {
        let (canvas, widget, _receiver) = table(200);
        let other = gtk::Button::new();
        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.append(&other);
        column.append(&widget);
        let window = gtk::Window::builder().child(&column).default_width(400).default_height(300).build();
        window.present();
        let settle = || {
            let until = std::time::Instant::now() + std::time::Duration::from_millis(300);
            while std::time::Instant::now() < until {
                glib::MainContext::default().iteration(false);
            }
        };
        settle();
        other.grab_focus();
        canvas.scroller.vadjustment().set_value(1000.0);
        settle();
        canvas.spacer.grab_focus();
        settle();
        assert!(canvas.spacer.has_focus());
        assert_eq!(canvas.scroller.vadjustment().value(), 1000.0);
        window.destroy();
    }

    #[gtk::test]
    fn a_big_copy_is_complete_and_lets_the_window_go_on() {
        const ROWS: usize = 100_000;
        let (canvas, _widget, _receiver) = table(ROWS);
        canvas.select(vec![ReportSelection::All]);
        let turns = Rc::new(Cell::new(0));
        let ticking = {
            let turns = turns.clone();
            glib::timeout_add_local(std::time::Duration::from_millis(1), move || {
                turns.set(turns.get() + 1);
                glib::ControlFlow::Continue
            })
        };
        let started = std::time::Instant::now();
        assert!(canvas.copy_selection(CopyKind::Plain));
        while canvas.copying.borrow().is_some() && started.elapsed().as_secs() < 60 {
            glib::MainContext::default().iteration(true);
        }
        println!("MEASURED {ROWS} rows copied in {:?}, with {} turns for the window", started.elapsed(), turns.get());
        assert!(turns.get() > 0, "nothing else had a turn");
        ticking.remove();
        let copied = Rc::new(RefCell::new(None));
        let into = copied.clone();
        canvas.spacer.clipboard().read_text_async(gio::Cancellable::NONE, move |text| {
            into.replace(text.ok().flatten().map(|text| text.to_string()));
        });
        let started = std::time::Instant::now();
        while copied.borrow().is_none() && started.elapsed().as_secs() < 20 {
            glib::MainContext::default().iteration(false);
        }
        let copied = copied.take().unwrap();
        assert_eq!(copied.lines().count(), ROWS);
        assert!(copied.starts_with("x0\ty0\n") && copied.ends_with("x99999\ty99999"));
    }

    #[gtk::test]
    fn an_empty_table_has_nothing_to_select() {
        let (canvas, _widget, _receiver) = table(0);
        assert!(!canvas.menu_actions.borrow().as_ref().unwrap().is_action_enabled("select-all"));
    }
}
