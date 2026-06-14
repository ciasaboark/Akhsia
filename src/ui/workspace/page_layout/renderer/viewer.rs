use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::workspace::page_layout::common::layout_adapter::PageSetSummary;
use crate::ui::workspace::page_layout::renderer::render_plan::{
    derive_page_render_plan, render_plan_pages,
};
use crate::ui::workspace::page_layout::renderer::viewer_card::{
    build_placeholder_page_tile, install_page_click_handler,
    PageThumbnailTileV1,
};
use crate::ui::workspace::page_layout::renderer::viewer_labels::page_labels_for_page_set;
use crate::ui::workspace::page_layout::renderer::viewer_navigation::{
    PreviewNavigationDirectionV1, build_rendered_page_order, install_preview_key_controller,
    move_focus_by_direction,
};
use crate::ui::workspace::page_layout::renderer::viewer_state::{
    PreviewCanvasStateV1, PreviewPageRefV1, PreviewZoomPresetV1,
};
use crate::ui::workspace::page_layout::renderer::viewer_thumbnail::ViewerThumbnailJobQueueV1;
use crate::ui::workspace::page_layout::renderer::viewer_viewport::ensure_focused_page_visible;
use crate::ui::workspace::page_layout::renderer::viewer_zoom::resolve_zoom_percent;

const DEFAULT_VISIBLE_ROWS: usize = 3;
const PAGE_TILES_PER_ROW: usize = 5;
const PREVIEW_MARGIN_PX: i32 = 20;
const ZOOM_MIN_PERCENT: f64 = 25.0;
const ZOOM_MAX_PERCENT: f64 = 500.0;

static VIEWER_CSS: OnceLock<()> = OnceLock::new();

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
    scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    scroller.set_propagate_natural_width(false);
    scroller.set_propagate_natural_height(false);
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
    let canvas_state = Rc::new(RefCell::new(PreviewCanvasStateV1::new()));
    let ordered_pages = Rc::new(RefCell::new(Vec::<PreviewPageRefV1>::new()));
    let page_widgets = Rc::new(RefCell::new(
        HashMap::<PreviewPageRefV1, Rc<PageThumbnailTileV1>>::new(),
    ));
    let thumbnail_jobs = Rc::new(RefCell::new(ViewerThumbnailJobQueueV1::new()));
    let page_sets_for_refresh = page_sets.clone();
    let report_title = report_title.to_string();
    let rebuild = {
        let content = content.clone();
        let visible_rows_by_page_set = visible_rows_by_page_set.clone();
        let canvas_state = canvas_state.clone();
        let ordered_pages = ordered_pages.clone();
        let page_widgets = page_widgets.clone();
        let thumbnail_jobs = thumbnail_jobs.clone();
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
                &canvas_state,
                &ordered_pages,
                &page_widgets,
                &thumbnail_jobs,
            );
        })
    };
    let toolbar = build_toolbar(
        &report_title,
        on_edit_page_layout,
        canvas_state.clone(),
        rebuild.clone(),
    );
    root.append(&toolbar);
    root.append(&scroller);

    rebuild();

    let canvas_state_clone = canvas_state.clone();
    let ordered_pages_clone = ordered_pages.clone();
    let refresh_clone = rebuild.clone();
    install_preview_key_controller(
        &scroller,
        canvas_state_clone,
        ordered_pages_clone,
        refresh_clone,
    );

    {
        let page_widgets = page_widgets.clone();
        let thumbnail_jobs = thumbnail_jobs.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(75), move || {
            let page_tiles = page_widgets.borrow();
            thumbnail_jobs
                .borrow_mut()
                .drain_completed_jobs(&*page_tiles);
            gtk::glib::ControlFlow::Continue
        });
    }

    root.upcast()
}

/// Builds the page-layout preview toolbar and its zoom controls popup.
fn build_toolbar(
    _report_title: &str,
    on_edit_page_layout: Rc<dyn Fn()>,
    canvas_state: Rc<RefCell<PreviewCanvasStateV1>>,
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

    let zoom_button = build_zoom_button(canvas_state.clone(), rebuild);
    toolbar.append(&zoom_button);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    toolbar.append(&spacer);

    let edit_button = gtk::Button::with_label("Edit Page Sets");
    edit_button.set_valign(gtk::Align::Center);
    edit_button.connect_clicked(move |_| on_edit_page_layout());
    toolbar.append(&edit_button);

    toolbar
}

/// Builds the zoom icon button and its attached settings popup.
fn build_zoom_button(
    canvas_state: Rc<RefCell<PreviewCanvasStateV1>>,
    rebuild: Rc<dyn Fn()>,
) -> gtk::MenuButton {
    let zoom_button = gtk::MenuButton::new();
    zoom_button.set_has_frame(false);
    zoom_button.set_tooltip_text(Some("Zoom"));
    zoom_button.add_css_class("flat");
    zoom_button.set_child(Some(&gtk::Image::from_icon_name("edit-find-symbolic")));
    zoom_button.set_popover(Some(&build_zoom_popover(canvas_state, rebuild)));
    zoom_button
}

/// Builds the zoom configuration popover used by the toolbar.
fn build_zoom_popover(
    canvas_state: Rc<RefCell<PreviewCanvasStateV1>>,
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
        PreviewZoomPresetV1::Custom.label(),
        PreviewZoomPresetV1::FitWidth.label(),
        PreviewZoomPresetV1::FitPage.label(),
        PreviewZoomPresetV1::FitSet.label(),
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
        let canvas_state = canvas_state.clone();
        let dropdown = dropdown.clone();
        let scale = scale.clone();
        let zoom_entry = zoom_entry.clone();
        let syncing = syncing.clone();
        Rc::new(move || {
            let state = canvas_state.borrow();
            syncing.replace(true);
            dropdown.set_selected(state.viewport.zoom_preset.to_index());
            zoom_entry.set_value(state.viewport.custom_zoom_percent);
            scale.set_value(state.viewport.custom_zoom_percent);
            let use_custom = matches!(state.viewport.zoom_preset, PreviewZoomPresetV1::Custom);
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
        let canvas_state = canvas_state.clone();
        let apply_zoom_ui = apply_zoom_ui.clone();
        let rebuild = rebuild.clone();
        let syncing = syncing.clone();
        dropdown.connect_selected_notify(move |dropdown| {
            if *syncing.borrow() {
                return;
            }

            {
                let mut state = canvas_state.borrow_mut();
                state.viewport.zoom_preset = PreviewZoomPresetV1::from_index(dropdown.selected());
            }
            apply_zoom_ui();
            rebuild();
        });
    }

    {
        let canvas_state = canvas_state.clone();
        let apply_zoom_ui = apply_zoom_ui.clone();
        let rebuild = rebuild.clone();
        let syncing = syncing.clone();
        scale.connect_value_changed(move |scale| {
            if *syncing.borrow() {
                return;
            }

            {
                let mut state = canvas_state.borrow_mut();
                state.viewport.custom_zoom_percent =
                    scale.value().clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT);
                state.viewport.zoom_preset = PreviewZoomPresetV1::Custom;
            }
            apply_zoom_ui();
            rebuild();
        });
    }

    {
        let canvas_state = canvas_state.clone();
        let apply_zoom_ui = apply_zoom_ui.clone();
        let rebuild = rebuild.clone();
        let syncing = syncing.clone();
        zoom_entry.connect_value_changed(move |entry| {
            if *syncing.borrow() {
                return;
            }

            {
                let mut state = canvas_state.borrow_mut();
                state.viewport.custom_zoom_percent =
                    entry.value().clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT);
                state.viewport.zoom_preset = PreviewZoomPresetV1::Custom;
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
    canvas_state: &Rc<RefCell<PreviewCanvasStateV1>>,
    ordered_pages: &Rc<RefCell<Vec<PreviewPageRefV1>>>,
    page_widgets: &Rc<RefCell<HashMap<PreviewPageRefV1, Rc<PageThumbnailTileV1>>>>,
    thumbnail_jobs: &Rc<RefCell<ViewerThumbnailJobQueueV1>>,
) {
    clear_box_children(content);

    let canvas_state_ref = canvas_state.borrow();
    let zoom_percent = resolve_zoom_percent(
        scroller,
        page_sets,
        report_title,
        &canvas_state_ref.viewport,
    );

    page_widgets.borrow_mut().clear();
    thumbnail_jobs.borrow_mut().reset();

    let ordered_pages_vec = collect_ordered_pages(page_sets, report_title);
    ordered_pages.replace(ordered_pages_vec);

    for (index, page_set) in page_sets.iter().enumerate() {
        let visible_rows = visible_rows_by_page_set
            .borrow()
            .get(&page_set.page_id)
            .copied()
            .unwrap_or(DEFAULT_VISIBLE_ROWS);
        let rebuild_again = {
            let content = content.clone();
            let visible_rows_by_page_set = visible_rows_by_page_set.clone();
            let canvas_state = canvas_state.clone();
            let ordered_pages = ordered_pages.clone();
            let page_widgets = page_widgets.clone();
            let thumbnail_jobs = thumbnail_jobs.clone();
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
                    &canvas_state,
                    &ordered_pages,
                    &page_widgets,
                    &thumbnail_jobs,
                );
            })
        };
        let section = build_page_set_section(
            page_set,
            report_title,
            visible_rows,
            zoom_percent,
            &canvas_state,
            rebuild_again.clone(),
            rebuild_again,
            &page_widgets,
            thumbnail_jobs,
        );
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

    let canvas_state_ref = canvas_state.borrow();
    if let Some(focused_page) = &canvas_state_ref.selection.focused_page {
        if let Some(tile) = page_widgets.borrow().get(focused_page) {
            let tile_widget: gtk::Widget = tile.frame().upcast();
            ensure_focused_page_visible(scroller, &tile_widget, &canvas_state_ref.viewport);
        }
    }
}

fn collect_ordered_pages(
    page_sets: &[PageSetSummary],
    report_title: &str,
) -> Vec<PreviewPageRefV1> {
    build_rendered_page_order(page_sets, report_title)
}

/// Builds one page-set section in the preview shell.
fn build_page_set_section(
    page_set: &PageSetSummary,
    report_title: &str,
    visible_rows: usize,
    zoom_percent: f64,
    canvas_state: &Rc<RefCell<PreviewCanvasStateV1>>,
    on_refresh: Rc<dyn Fn()>,
    on_show_more: Rc<dyn Fn()>,
    page_widgets: &Rc<RefCell<HashMap<PreviewPageRefV1, Rc<PageThumbnailTileV1>>>>,
    thumbnail_jobs: &Rc<RefCell<ViewerThumbnailJobQueueV1>>,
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
    let (page_width_px, tile_height_px) =
        crate::ui::workspace::page_layout::renderer::viewer_zoom::page_card_size_px(
            page_set,
            zoom_percent,
        );
    let visible_page_limit = visible_rows.max(1).saturating_mul(PAGE_TILES_PER_ROW);
    let page_labels_to_show = page_labels
        .iter()
        .take(visible_page_limit)
        .cloned()
        .collect::<Vec<_>>();
    let grid = build_page_grid(
        &page_labels_to_show,
        page_width_px,
        tile_height_px,
        canvas_state,
        &page_set.page_id,
        page_set,
        report_title,
        on_refresh,
        page_widgets,
        thumbnail_jobs,
    );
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
fn build_page_grid(
    page_labels: &[String],
    tile_width_px: i32,
    tile_height_px: i32,
    canvas_state: &Rc<RefCell<PreviewCanvasStateV1>>,
    page_set_id: &str,
    page_set: &PageSetSummary,
    report_title: &str,
    refresh: Rc<dyn Fn()>,
    page_widgets: &Rc<RefCell<HashMap<PreviewPageRefV1, Rc<PageThumbnailTileV1>>>>,
    thumbnail_jobs: &Rc<RefCell<ViewerThumbnailJobQueueV1>>,
) -> gtk::Widget {
    let grid = gtk::Box::new(gtk::Orientation::Vertical, 12);
    grid.set_hexpand(true);
    grid.add_css_class("page-layout-renderer-grid");

    let page_count = page_labels.len();
    let row_count = page_count.div_ceil(PAGE_TILES_PER_ROW).max(1);

    let canvas_state_ref = canvas_state.borrow();
    let ordered_pages: Vec<PreviewPageRefV1> = (0..page_count)
        .map(|i| PreviewPageRefV1::new(page_set_id, i))
        .collect();
    drop(canvas_state_ref);

    for row_index in 0..row_count {
        let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row_box.set_halign(gtk::Align::Center);
        row_box.set_hexpand(true);

        for col_index in 0..PAGE_TILES_PER_ROW {
            let global_index = row_index * PAGE_TILES_PER_ROW + col_index;

            if global_index < page_count {
                let label = &page_labels[global_index];
                let page_index = global_index;
                let page_ref = PreviewPageRefV1::new(page_set_id, page_index);

                let is_focused =
                    canvas_state.borrow().selection.focused_page.as_ref() == Some(&page_ref);
                let is_selected = canvas_state
                    .borrow()
                    .selection
                    .selected_pages
                    .contains(&page_ref);

                let tile = build_placeholder_page_tile(
                    label,
                    tile_width_px,
                    tile_height_px,
                    is_focused,
                    is_selected,
                );
                let tile_frame = tile.frame();

                let state_clone = canvas_state.clone();
                let ordered_pages_clone = ordered_pages.clone();
                let refresh_clone = refresh.clone();
                let page_ref_clone = page_ref.clone();
                let page_widgets_clone = page_widgets.clone();

                install_page_click_handler(
                    &tile_frame,
                    page_ref_clone,
                    &state_clone,
                    ordered_pages_clone,
                    refresh_clone,
                );

                page_widgets_clone.borrow_mut().insert(
                    PreviewPageRefV1::new(page_set_id, page_index),
                    tile.clone(),
                );

                let thumbnail_request = crate::ui::workspace::page_layout::renderer::preview::build_page_thumbnail_request(
                    page_set,
                    report_title,
                    page_index,
                );
                thumbnail_jobs.borrow_mut().schedule(thumbnail_request);

                row_box.append(&tile_frame);
            }
        }

        grid.append(&row_box);
    }

    grid.upcast()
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

            box.page-layout-renderer-thumbnail-error-page {
                background-image: none;
                background-color: #ffffff;
            }

            image.page-layout-renderer-thumbnail-error-icon {
                color: #111111;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn make_page(page_set_id: &str, index: usize) -> PreviewPageRefV1 {
        PreviewPageRefV1::new(page_set_id, index)
    }

    #[test]
    fn collect_ordered_pages_returns_each_page_once_across_multiple_page_sets() {
        let page_sets = vec![
            PageSetSummary {
                index: 0,
                page_id: "page-1".to_string(),
                name: "Page Set 1".to_string(),
                query_name: "query1".to_string(),
                page: crate::state::PageDefinitionV1::new_default(
                    "page-1".to_string(),
                    "Page 1".to_string(),
                ),
                setup: crate::state::PageSetupV1::default_letter_portrait(),
                objects: Vec::new(),
                assets: Rc::new(RefCell::new(crate::state::ReportAssetsV1::default())),
                attachments: Rc::new(RefCell::new(crate::state::ReportAttachmentsV1::default())),
                report_file_path: None,
                query_result_column_names: Vec::new(),
                query_result_column_names_by_query_name: std::collections::HashMap::new(),
                query_result: None,
                query_uuid: uuid::Uuid::nil(),
                page_count: 2,
            },
            PageSetSummary {
                index: 1,
                page_id: "page-2".to_string(),
                name: "Page Set 2".to_string(),
                query_name: "query2".to_string(),
                page: crate::state::PageDefinitionV1::new_default(
                    "page-2".to_string(),
                    "Page 2".to_string(),
                ),
                setup: crate::state::PageSetupV1::default_letter_portrait(),
                objects: Vec::new(),
                assets: Rc::new(RefCell::new(crate::state::ReportAssetsV1::default())),
                attachments: Rc::new(RefCell::new(crate::state::ReportAttachmentsV1::default())),
                report_file_path: None,
                query_result_column_names: Vec::new(),
                query_result_column_names_by_query_name: std::collections::HashMap::new(),
                query_result: None,
                query_uuid: uuid::Uuid::nil(),
                page_count: 2,
            },
        ];

        let order = collect_ordered_pages(&page_sets, "Test Report");

        assert_eq!(order.len(), 4);
        assert_eq!(order[0].page_set_id, "page-1");
        assert_eq!(order[0].page_index, 0);
        assert_eq!(order[1].page_set_id, "page-1");
        assert_eq!(order[1].page_index, 1);
        assert_eq!(order[2].page_set_id, "page-2");
        assert_eq!(order[2].page_index, 0);
        assert_eq!(order[3].page_set_id, "page-2");
        assert_eq!(order[3].page_index, 1);
    }
}
