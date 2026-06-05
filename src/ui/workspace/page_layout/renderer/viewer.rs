use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::state::PageLayoutV1;
use crate::ui::workspace::page_layout::common::layout_adapter::{page_size_points, PageSetSummary};
use crate::ui::workspace::page_layout::renderer::render_plan::{
    derive_page_render_plan, render_plan_pages,
};

const DEFAULT_VISIBLE_ROWS: usize = 3;
const PAGE_TILES_PER_ROW: usize = 5;
const PAGE_TILE_WIDTH_PX: i32 = 168;
const TILE_GAP_PX: i32 = 12;
const PREVIEW_MARGIN_PX: i32 = 20;
const ZOOM_MIN_PERCENT: f64 = 25.0;
const ZOOM_MAX_PERCENT: f64 = 500.0;
const ZOOM_CUSTOM_DEFAULT_PERCENT: f64 = 100.0;

static VIEWER_CSS: OnceLock<()> = OnceLock::new();

/// User-facing zoom presets for the page-layout preview shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewerZoomPreset {
    /// Lets the user choose an exact zoom percentage.
    Custom,
    /// Fits the current page set width into the available viewer width.
    FitWidth,
    /// Fits a single page into the available viewer width.
    FitPage,
    /// Fits the visible page-set grid into the available viewer area.
    FitSet,
}

impl ViewerZoomPreset {
    /// Returns the dropdown label used to present this preset.
    fn label(self) -> &'static str {
        match self {
            Self::Custom => "Custom",
            Self::FitWidth => "Fit Width",
            Self::FitPage => "Fit Page",
            Self::FitSet => "Fit Set",
        }
    }

    /// Converts one dropdown selection index into a zoom preset.
    fn from_index(index: u32) -> Self {
        match index {
            1 => Self::FitWidth,
            2 => Self::FitPage,
            3 => Self::FitSet,
            _ => Self::Custom,
        }
    }

    /// Returns the dropdown index for this preset.
    fn to_index(self) -> u32 {
        match self {
            Self::Custom => 0,
            Self::FitWidth => 1,
            Self::FitPage => 2,
            Self::FitSet => 3,
        }
    }
}

/// Stores the preview shell zoom state.
#[derive(Clone, Debug)]
struct ViewerZoomState {
    preset: ViewerZoomPreset,
    custom_zoom_percent: f64,
}

impl Default for ViewerZoomState {
    /// Starts the preview in a neutral custom zoom state.
    fn default() -> Self {
        Self {
            preset: ViewerZoomPreset::Custom,
            custom_zoom_percent: ZOOM_CUSTOM_DEFAULT_PERCENT,
        }
    }
}

/// Builds the renderer preview shell for all page sets in the active report.
pub(crate) fn build(
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_title: &str,
    on_edit_page_layout: Rc<dyn Fn()>,
) -> gtk::Widget {
    install_viewer_css();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.add_css_class("page-layout-renderer-viewer");

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.add_css_class("page-layout-renderer-viewer-scroller");

    let content = gtk::Box::new(gtk::Orientation::Vertical, 20);
    content.set_hexpand(true);
    content.set_vexpand(true);
    content.set_margin_top(16);
    content.set_margin_bottom(20);
    content.set_margin_start(PREVIEW_MARGIN_PX);
    content.set_margin_end(PREVIEW_MARGIN_PX);
    scroller.set_child(Some(&content));

    let visible_rows_by_page_set = Rc::new(RefCell::new(HashMap::<String, usize>::new()));
    let zoom_state = Rc::new(RefCell::new(ViewerZoomState::default()));
    let page_sets_for_refresh = page_sets.clone();
    let report_title = report_title.to_string();
    let rebuild = {
        let content = content.clone();
        let visible_rows_by_page_set = visible_rows_by_page_set.clone();
        let zoom_state = zoom_state.clone();
        let page_sets = page_sets_for_refresh.clone();
        let report_title = report_title.clone();
        let scroller = scroller.clone();
        Rc::new(move || {
            let snapshot = page_sets.borrow().clone();
            rebuild_viewer_sections(
                &content,
                &scroller,
                &snapshot,
                report_title.as_str(),
                &visible_rows_by_page_set,
                &zoom_state,
            );
        })
    };
    let toolbar = build_toolbar(
        &report_title,
        on_edit_page_layout,
        zoom_state.clone(),
        rebuild.clone(),
    );
    root.append(&toolbar);
    root.append(&scroller);

    rebuild();
    root.upcast()
}

/// Builds the page-layout preview toolbar and its zoom controls popup.
fn build_toolbar(
    _report_title: &str,
    on_edit_page_layout: Rc<dyn Fn()>,
    zoom_state: Rc<RefCell<ViewerZoomState>>,
    rebuild: Rc<dyn Fn()>,
) -> gtk::Box {
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    toolbar.set_hexpand(true);
    toolbar.set_margin_top(10);
    toolbar.set_margin_bottom(10);
    toolbar.set_margin_start(16);
    toolbar.set_margin_end(16);
    toolbar.add_css_class("page-layout-renderer-toolbar");

    let title = gtk::Label::new(Some("Report Preview"));
    title.add_css_class("title-3");
    title.add_css_class("page-layout-renderer-toolbar-title");
    title.set_xalign(0.0);
    title.set_hexpand(false);
    toolbar.append(&title);

    let zoom_button = build_zoom_button(zoom_state.clone(), rebuild);
    toolbar.append(&zoom_button);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    toolbar.append(&spacer);

    let edit_button = gtk::Button::with_label("Edit Page Layout");
    edit_button.add_css_class("suggested-action");
    edit_button.connect_clicked(move |_| on_edit_page_layout());
    toolbar.append(&edit_button);

    toolbar
}

/// Builds the zoom icon button and its attached settings popup.
fn build_zoom_button(
    zoom_state: Rc<RefCell<ViewerZoomState>>,
    rebuild: Rc<dyn Fn()>,
) -> gtk::MenuButton {
    let zoom_button = gtk::MenuButton::new();
    zoom_button.set_has_frame(false);
    zoom_button.set_tooltip_text(Some("Zoom"));
    zoom_button.add_css_class("flat");
    zoom_button.set_child(Some(&gtk::Image::from_icon_name("zoom-original-symbolic")));
    zoom_button.set_popover(Some(&build_zoom_popover(zoom_state, rebuild)));
    zoom_button
}

/// Builds the zoom configuration popover used by the toolbar.
fn build_zoom_popover(
    zoom_state: Rc<RefCell<ViewerZoomState>>,
    rebuild: Rc<dyn Fn()>,
) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.set_autohide(true);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.set_width_request(320);

    let dropdown = gtk::DropDown::from_strings(&[
        ViewerZoomPreset::Custom.label(),
        ViewerZoomPreset::FitWidth.label(),
        ViewerZoomPreset::FitPage.label(),
        ViewerZoomPreset::FitSet.label(),
    ]);
    dropdown.set_hexpand(true);
    content.append(&dropdown);

    let scale = gtk::Scale::with_range(
        gtk::Orientation::Horizontal,
        ZOOM_MIN_PERCENT,
        ZOOM_MAX_PERCENT,
        1.0,
    );
    scale.set_hexpand(true);
    scale.set_draw_value(false);
    content.append(&scale);

    let zoom_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let zoom_label = gtk::Label::new(Some("Zoom"));
    zoom_label.set_xalign(0.0);
    zoom_row.append(&zoom_label);

    let zoom_entry = gtk::SpinButton::with_range(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT, 1.0);
    zoom_entry.set_digits(0);
    zoom_entry.set_hexpand(true);
    zoom_row.append(&zoom_entry);
    content.append(&zoom_row);

    let syncing = Rc::new(RefCell::new(false));
    let apply_zoom_ui = {
        let zoom_state = zoom_state.clone();
        let dropdown = dropdown.clone();
        let scale = scale.clone();
        let zoom_entry = zoom_entry.clone();
        let syncing = syncing.clone();
        Rc::new(move || {
            let state = zoom_state.borrow();
            syncing.replace(true);
            dropdown.set_selected(state.preset.to_index());
            zoom_entry.set_value(state.custom_zoom_percent);
            scale.set_value(state.custom_zoom_percent);
            let use_custom = matches!(state.preset, ViewerZoomPreset::Custom);
            scale.set_visible(use_custom);
            zoom_entry.set_sensitive(use_custom);
            syncing.replace(false);
        })
    };

    let apply_zoom_ui_for_show = apply_zoom_ui.clone();
    popover.connect_show(move |_| {
        apply_zoom_ui_for_show();
    });

    {
        let zoom_state = zoom_state.clone();
        let apply_zoom_ui = apply_zoom_ui.clone();
        let rebuild = rebuild.clone();
        let syncing = syncing.clone();
        dropdown.connect_selected_notify(move |dropdown| {
            if *syncing.borrow() {
                return;
            }

            {
                let mut state = zoom_state.borrow_mut();
                state.preset = ViewerZoomPreset::from_index(dropdown.selected());
            }
            apply_zoom_ui();
            rebuild();
        });
    }

    {
        let zoom_state = zoom_state.clone();
        let apply_zoom_ui = apply_zoom_ui.clone();
        let rebuild = rebuild.clone();
        let syncing = syncing.clone();
        scale.connect_value_changed(move |scale| {
            if *syncing.borrow() {
                return;
            }

            {
                let mut state = zoom_state.borrow_mut();
                state.custom_zoom_percent = scale.value().clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT);
                state.preset = ViewerZoomPreset::Custom;
            }
            apply_zoom_ui();
            rebuild();
        });
    }

    {
        let zoom_state = zoom_state.clone();
        let apply_zoom_ui = apply_zoom_ui.clone();
        let rebuild = rebuild.clone();
        let syncing = syncing.clone();
        zoom_entry.connect_value_changed(move |entry| {
            if *syncing.borrow() {
                return;
            }

            {
                let mut state = zoom_state.borrow_mut();
                state.custom_zoom_percent = entry.value().clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT);
                state.preset = ViewerZoomPreset::Custom;
            }
            apply_zoom_ui();
            rebuild();
        });
    }

    popover.set_child(Some(&content));
    popover
}

/// Rebuilds the complete renderer preview shell in place.
fn rebuild_viewer_sections(
    content: &gtk::Box,
    scroller: &gtk::ScrolledWindow,
    page_sets: &[PageSetSummary],
    report_title: &str,
    visible_rows_by_page_set: &Rc<RefCell<HashMap<String, usize>>>,
    zoom_state: &Rc<RefCell<ViewerZoomState>>,
) {
    clear_box_children(content);

    let zoom_percent = resolve_zoom_percent(
        scroller,
        page_sets,
        report_title,
        zoom_state,
    );

    for (index, page_set) in page_sets.iter().enumerate() {
        let visible_rows = visible_rows_by_page_set
            .borrow()
            .get(&page_set.page_id)
            .copied()
            .unwrap_or(DEFAULT_VISIBLE_ROWS);
        let rebuild_again = {
            let content = content.clone();
            let visible_rows_by_page_set = visible_rows_by_page_set.clone();
            let zoom_state = zoom_state.clone();
            let scroller = scroller.clone();
            let page_sets = page_sets.to_vec();
            let report_title = report_title.to_string();
            Rc::new(move || {
                rebuild_viewer_sections(
                    &content,
                    &scroller,
                    &page_sets,
                    report_title.as_str(),
                    &visible_rows_by_page_set,
                    &zoom_state,
                );
            })
        };
        let section = build_page_set_section(page_set, report_title, visible_rows, zoom_percent, rebuild_again);
        content.append(&section);
        if index + 1 < page_sets.len() {
            content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        }
    }

    if page_sets.is_empty() {
        let empty = gtk::Label::new(Some("No page sets to render"));
        empty.set_margin_top(16);
        empty.set_margin_bottom(16);
        empty.set_xalign(0.0);
        empty.add_css_class("dim-label");
        content.append(&empty);
    }
}

/// Builds one page-set section in the preview shell.
fn build_page_set_section(
    page_set: &PageSetSummary,
    report_title: &str,
    visible_rows: usize,
    zoom_percent: f64,
    on_show_more: Rc<dyn Fn()>,
) -> gtk::Box {
    let section = gtk::Box::new(gtk::Orientation::Vertical, 12);
    section.add_css_class("page-layout-renderer-page-set");
    section.set_hexpand(true);

    let header = gtk::Box::new(gtk::Orientation::Vertical, 2);
    header.add_css_class("page-layout-renderer-page-set-header");
    header.set_hexpand(true);

    let title = gtk::Label::new(Some(&page_set.name));
    title.add_css_class("heading");
    title.add_css_class("page-layout-renderer-page-set-title");
    title.set_xalign(0.0);
    header.append(&title);

    let subtitle = gtk::Label::new(Some(&format!("Query: {}", page_set.query_name)));
    subtitle.add_css_class("dim-label");
    subtitle.set_xalign(0.0);
    header.append(&subtitle);
    section.append(&header);

    let page_labels = page_labels_for_page_set(page_set, report_title);
    let (page_width_pt, page_height_pt) = page_size_points(&page_set.setup, &page_set.page);
    let scale = zoom_percent.max(ZOOM_MIN_PERCENT) / 100.0;
    let page_width_px = (f64::from(PAGE_TILE_WIDTH_PX) * scale).round().max(1.0) as i32;
    let tile_height_px = ((page_height_pt / page_width_pt.max(1.0)) * f64::from(page_width_px))
        .round()
        .max(1.0) as i32;
    let visible_page_limit = visible_rows.max(1).saturating_mul(PAGE_TILES_PER_ROW);
    let page_labels_to_show = page_labels
        .iter()
        .take(visible_page_limit)
        .cloned()
        .collect::<Vec<_>>();
    let grid = build_page_grid(&page_labels_to_show, page_width_px, tile_height_px);
    section.append(&grid);

    let hidden_page_count = page_labels.len().saturating_sub(visible_page_limit);
    if hidden_page_count > 0 {
        let show_more = gtk::Button::with_label(&format!("+ {hidden_page_count} more pages"));
        show_more.add_css_class("flat");
        show_more.add_css_class("page-layout-renderer-more-pages");
        show_more.connect_clicked(move |_| on_show_more());
        section.append(&show_more);
    }

    section
}

/// Builds the 2D placeholder grid used by the renderer preview shell.
fn build_page_grid(page_labels: &[String], tile_width_px: i32, tile_height_px: i32) -> gtk::Widget {
    let grid = gtk::Box::new(gtk::Orientation::Vertical, 12);
    grid.set_hexpand(true);
    grid.add_css_class("page-layout-renderer-grid");

    for row in page_labels.chunks(PAGE_TILES_PER_ROW) {
        let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row_box.set_halign(gtk::Align::Center);
        row_box.set_hexpand(true);

        for label in row {
            row_box.append(&build_placeholder_page_tile(label, tile_width_px, tile_height_px));
        }

        grid.append(&row_box);
    }

    grid.upcast()
}

/// Builds one animated placeholder tile for a page in the preview shell.
fn build_placeholder_page_tile(label: &str, tile_width_px: i32, tile_height_px: i32) -> gtk::Frame {
    let tile = gtk::Frame::new(None);
    tile.add_css_class("page-layout-renderer-page");
    tile.add_css_class("page-layout-renderer-page-pulse-low");
    tile.set_width_request(tile_width_px);
    tile.set_height_request(tile_height_px);

    let overlay = gtk::Overlay::new();
    overlay.set_hexpand(true);
    overlay.set_vexpand(true);

    let page_shell = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page_shell.set_hexpand(true);
    page_shell.set_vexpand(true);
    overlay.set_child(Some(&page_shell));

    let spinner = gtk::Spinner::new();
    spinner.set_spinning(true);
    spinner.set_halign(gtk::Align::Center);
    spinner.set_valign(gtk::Align::Center);
    overlay.add_overlay(&spinner);

    let badge = gtk::Frame::new(None);
    badge.add_css_class("page-layout-renderer-page-number-badge");
    badge.set_halign(gtk::Align::Start);
    badge.set_valign(gtk::Align::End);
    badge.set_margin_bottom(8);
    badge.set_margin_start(8);

    let caption = gtk::Label::new(Some(label));
    caption.add_css_class("page-layout-renderer-page-number");
    badge.set_child(Some(&caption));
    overlay.add_overlay(&badge);

    tile.set_child(Some(&overlay));
    install_placeholder_pulse(&tile);
    tile
}

/// Starts the lightweight pulse animation used by placeholder tiles.
fn install_placeholder_pulse(tile: &gtk::Frame) {
    let weak_tile = tile.downgrade();
    glib::timeout_add_local(Duration::from_millis(500), move || {
        let Some(tile) = weak_tile.upgrade() else {
            return glib::ControlFlow::Break;
        };

        if tile.has_css_class("page-layout-renderer-page-pulse-low") {
            tile.remove_css_class("page-layout-renderer-page-pulse-low");
            tile.add_css_class("page-layout-renderer-page-pulse-high");
        } else {
            tile.remove_css_class("page-layout-renderer-page-pulse-high");
            tile.add_css_class("page-layout-renderer-page-pulse-low");
        }
        glib::ControlFlow::Continue
    });
}

/// Returns the page labels for one page set preview.
fn page_labels_for_page_set(page_set: &PageSetSummary, report_title: &str) -> Vec<String> {
    let layout = PageLayoutV1 {
        page_setup: page_set.setup.clone(),
        page_definitions: vec![page_set.page.clone()],
        objects: page_set.objects.clone(),
        ..PageLayoutV1::default()
    };
    let assets = page_set.assets.borrow();
    let attachments = page_set.attachments.borrow();
    let query_names = vec![page_set.query_name.clone()];
    let query_results = [page_set.query_result.as_ref()];
    let plan = derive_page_render_plan(
        report_title,
        &query_names,
        &layout,
        &assets,
        &attachments,
        page_set.report_file_path.as_deref(),
        &query_results,
    )
    .ok();

    let page_count = plan
        .map(|plan| render_plan_pages(&plan).len().max(1))
        .unwrap_or(1);
    page_number_labels(page_count)
}

/// Resolves the effective zoom percentage for the current preview state.
fn resolve_zoom_percent(
    scroller: &gtk::ScrolledWindow,
    page_sets: &[PageSetSummary],
    report_title: &str,
    zoom_state: &Rc<RefCell<ViewerZoomState>>,
) -> f64 {
    let state = zoom_state.borrow();
    let custom_zoom_percent = state.custom_zoom_percent.clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT);
    match state.preset {
        ViewerZoomPreset::Custom => custom_zoom_percent,
        ViewerZoomPreset::FitWidth => fit_width_zoom_percent(scroller),
        ViewerZoomPreset::FitPage => fit_page_zoom_percent(scroller, page_sets),
        ViewerZoomPreset::FitSet => fit_set_zoom_percent(scroller, page_sets, report_title),
    }
}

/// Calculates a zoom scale that makes one page card span the preview shell width.
fn fit_width_zoom_percent(scroller: &gtk::ScrolledWindow) -> f64 {
    let content_width = f64::from(scroller.width().max(1)) - f64::from(PREVIEW_MARGIN_PX * 2);
    (content_width.max(1.0) / f64::from(PAGE_TILE_WIDTH_PX) * 100.0)
        .clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT)
}

/// Calculates a zoom scale that keeps every page card fully visible within the preview shell.
fn fit_page_zoom_percent(
    scroller: &gtk::ScrolledWindow,
    page_sets: &[PageSetSummary],
) -> f64 {
    let Some(_) = page_sets.first() else {
        return ZOOM_CUSTOM_DEFAULT_PERCENT;
    };
    let content_width = f64::from(scroller.width().max(1)) - f64::from(PREVIEW_MARGIN_PX * 2);
    let content_height = f64::from(scroller.height().max(1)) - f64::from(PREVIEW_MARGIN_PX * 2);
    let mut zoom_percent = ZOOM_MAX_PERCENT;

    for page_set in page_sets {
        let (page_width_pt, page_height_pt) = page_size_points(&page_set.setup, &page_set.page);
        if page_width_pt <= 0.0 || page_height_pt <= 0.0 {
            continue;
        }

        let tile_height_at_base = f64::from(PAGE_TILE_WIDTH_PX) * page_height_pt / page_width_pt;
        let width_scale = content_width.max(1.0) / f64::from(PAGE_TILE_WIDTH_PX) * 100.0;
        let height_scale = if tile_height_at_base <= 1.0 {
            ZOOM_MAX_PERCENT
        } else {
            content_height.max(1.0) / tile_height_at_base * 100.0
        };
        zoom_percent = zoom_percent.min(width_scale.min(height_scale));
    }

    zoom_percent.clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT)
}

/// Calculates a zoom scale that makes the widest page-set row span the preview shell width.
fn fit_set_zoom_percent(
    scroller: &gtk::ScrolledWindow,
    page_sets: &[PageSetSummary],
    report_title: &str,
) -> f64 {
    let Some(_) = page_sets.first() else {
        return ZOOM_CUSTOM_DEFAULT_PERCENT;
    };
    let content_width = f64::from(scroller.width().max(1)) - f64::from(PREVIEW_MARGIN_PX * 2);
    let widest_columns = page_sets
        .iter()
        .map(|page_set| {
            let page_count = page_labels_for_page_set(page_set, report_title).len().max(1);
            page_count.min(PAGE_TILES_PER_ROW).max(1)
        })
        .max()
        .unwrap_or(1);
    let row_width = f64::from(PAGE_TILE_WIDTH_PX) * widest_columns as f64
        + f64::from(TILE_GAP_PX) * widest_columns.saturating_sub(1) as f64;
    if row_width <= 1.0 {
        return ZOOM_CUSTOM_DEFAULT_PERCENT;
    }

    (content_width.max(1.0) / row_width * 100.0).clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT)
}

/// Builds display labels for the preview grid, including row prefixes when the
/// preview wraps onto multiple rows.
fn page_number_labels(page_count: usize) -> Vec<String> {
    let page_count = page_count.max(1);
    let row_count = page_count.div_ceil(PAGE_TILES_PER_ROW).max(1);
    if row_count == 1 {
        return (1..=page_count).map(|index| index.to_string()).collect();
    }

    (0..page_count)
        .map(|index| {
            let row_index = index / PAGE_TILES_PER_ROW;
            let column_index = index % PAGE_TILES_PER_ROW;
            format!("{}{}", row_index + 1, excel_column_label(column_index))
        })
        .collect()
}

/// Returns an Excel-style column label for the preview grid.
fn excel_column_label(mut index: usize) -> String {
    let mut label = String::new();
    loop {
        let remainder = index % 26;
        label.insert(0, (b'A' + remainder as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    label
}

/// Removes all child widgets from one GTK box before rebuilding its contents.
fn clear_box_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Installs the CSS used by the page-layout renderer preview shell.
fn install_viewer_css() {
    VIEWER_CSS.get_or_init(|| {
        let Some(display) = gtk::gdk::Display::default() else {
            return;
        };

        let provider = gtk::CssProvider::new();
        provider.load_from_data(
            "
            .page-layout-renderer-viewer {
                background-image: none;
                background-color: @theme_base_color;
            }

            box.page-layout-renderer-toolbar {
                border-bottom: 1px solid alpha(@theme_fg_color, 0.12);
                background-color: alpha(@theme_base_color, 0.98);
            }

            label.page-layout-renderer-toolbar-title {
                font-weight: 700;
            }

            box.page-layout-renderer-page-set {
                padding-top: 4px;
            }

            box.page-layout-renderer-page-set-header {
                margin-bottom: 4px;
            }

            label.page-layout-renderer-page-set-title {
                font-weight: 700;
            }

            box.page-layout-renderer-grid {
                padding: 2px 0 4px 0;
            }

            frame.page-layout-renderer-page {
                background-image: none;
                border: 1px solid alpha(@theme_fg_color, 0.16);
                border-radius: 0;
                box-shadow: 0 3px 10px alpha(#000000, 0.12);
                transition: background-color 500ms ease-in-out;
            }

            frame.page-layout-renderer-page-pulse-low {
                background-color: #ffffff;
            }

            frame.page-layout-renderer-page-pulse-high {
                background-color: #eff1f3;
            }

            frame.page-layout-renderer-page-number-badge {
                background-image: none;
                background-color: alpha(#ffffff, 0.78);
                border: 1px solid alpha(@theme_fg_color, 0.18);
                border-radius: 0;
                padding: 2px 7px;
            }

            label.page-layout-renderer-page-number {
                font-weight: 700;
                color: alpha(@theme_fg_color, 0.82);
                font-size: 0.9em;
            }

            button.page-layout-renderer-more-pages {
                margin-top: 4px;
                font-weight: 700;
            }
            ",
        );
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
}
