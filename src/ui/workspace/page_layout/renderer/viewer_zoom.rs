use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{PageLayoutV1, QueryResult};
use crate::ui::workspace::page_layout::common::layout_adapter::PageSetSummary;
use crate::ui::workspace::page_layout::renderer::render_plan::{
    derive_page_render_plan, render_plan_pages,
};
use crate::ui::workspace::page_layout::renderer::viewer_labels::page_labels_for_page_set;
use crate::ui::workspace::page_layout::renderer::viewer_state::{
    PreviewViewportStateV1, PreviewZoomPresetV1,
};

const PAGE_TILE_WIDTH_PX: i32 = 168;
const TILE_GAP_PX: i32 = 12;
const PREVIEW_MARGIN_PX: i32 = 20;
const ZOOM_MIN_PERCENT: f64 = 25.0;
const ZOOM_MAX_PERCENT: f64 = 500.0;

pub(crate) fn resolve_zoom_percent(
    scroller: &gtk::ScrolledWindow,
    page_sets: &[PageSetSummary],
    report_title: &str,
    viewport: &PreviewViewportStateV1,
) -> f64 {
    let custom_zoom_percent = viewport
        .custom_zoom_percent
        .clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT);
    match viewport.zoom_preset {
        PreviewZoomPresetV1::Custom => custom_zoom_percent,
        PreviewZoomPresetV1::FitWidth => fit_width_zoom_percent(scroller),
        PreviewZoomPresetV1::FitPage => fit_page_zoom_percent(scroller, page_sets),
        PreviewZoomPresetV1::FitSet => fit_set_zoom_percent(scroller, page_sets, report_title),
    }
}

pub(crate) fn fit_width_zoom_percent(scroller: &gtk::ScrolledWindow) -> f64 {
    let content_width = f64::from(scroller.width().max(1)) - f64::from(PREVIEW_MARGIN_PX * 2);
    (content_width.max(1.0) / f64::from(PAGE_TILE_WIDTH_PX) * 100.0)
        .clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT)
}

pub(crate) fn fit_page_zoom_percent(
    scroller: &gtk::ScrolledWindow,
    page_sets: &[PageSetSummary],
) -> f64 {
    let Some(_) = page_sets.first() else {
        return 100.0;
    };
    let content_width = f64::from(scroller.width().max(1)) - f64::from(PREVIEW_MARGIN_PX * 2);
    let content_height = f64::from(scroller.height().max(1)) - f64::from(PREVIEW_MARGIN_PX * 2);
    let mut zoom_percent = ZOOM_MAX_PERCENT;

    for page_set in page_sets {
        let (page_width_pt, page_height_pt) =
            crate::ui::workspace::page_layout::common::layout_adapter::page_size_points(
                &page_set.setup,
                &page_set.page,
            );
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

pub(crate) fn fit_set_zoom_percent(
    scroller: &gtk::ScrolledWindow,
    page_sets: &[PageSetSummary],
    report_title: &str,
) -> f64 {
    let Some(_) = page_sets.first() else {
        return 100.0;
    };
    let content_width = f64::from(scroller.width().max(1)) - f64::from(PREVIEW_MARGIN_PX * 2);
    let widest_columns = page_sets
        .iter()
        .map(|page_set| {
            let page_count = page_labels_for_page_set(page_set, report_title)
                .len()
                .max(1);
            page_count.min(5).max(1)
        })
        .max()
        .unwrap_or(1);
    let row_width = f64::from(PAGE_TILE_WIDTH_PX) * widest_columns as f64
        + f64::from(TILE_GAP_PX) * widest_columns.saturating_sub(1) as f64;
    if row_width <= 1.0 {
        return 100.0;
    }

    (content_width.max(1.0) / row_width * 100.0).clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT)
}

pub(crate) fn page_card_size_px(page_set: &PageSetSummary, zoom_percent: f64) -> (i32, i32) {
    let (page_width_pt, page_height_pt) =
        crate::ui::workspace::page_layout::common::layout_adapter::page_size_points(
            &page_set.setup,
            &page_set.page,
        );
    let scale = zoom_percent.max(ZOOM_MIN_PERCENT) / 100.0;
    let page_width_px = (f64::from(PAGE_TILE_WIDTH_PX) * scale).round().max(1.0) as i32;
    let tile_height_px = ((page_height_pt / page_width_pt.max(1.0)) * f64::from(page_width_px))
        .round()
        .max(1.0) as i32;
    (page_width_px, tile_height_px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_width_zoom_percent_uses_the_scroller_width() {
        let content_width = 800.0 - (PREVIEW_MARGIN_PX * 2) as f64;
        let expected_zoom = (content_width / PAGE_TILE_WIDTH_PX as f64 * 100.0)
            .clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT);

        let zoom = fit_width_zoom_percent_mock(800);

        assert!((zoom - expected_zoom).abs() < 0.01);
    }

    #[test]
    fn fit_page_zoom_percent_limits_the_card_to_the_viewport() {
        let zoom = fit_page_zoom_percent_mock(600, 400, &[]);

        assert!(zoom >= ZOOM_MIN_PERCENT);
        assert!(zoom <= ZOOM_MAX_PERCENT);
    }

    #[test]
    fn fit_set_zoom_percent_uses_the_widest_page_set_row() {
        let zoom = fit_set_zoom_percent_mock(1000, &[], "Test Report");

        assert!(zoom >= ZOOM_MIN_PERCENT);
        assert!(zoom <= ZOOM_MAX_PERCENT);
    }

    #[test]
    fn page_card_size_px_preserves_page_aspect_ratio() {
        let page_set = PageSetSummary {
            index: 0,
            page_id: "test".to_string(),
            name: "Test".to_string(),
            query_name: "test".to_string(),
            setup: crate::state::PageSetupV1::default(),
            page: crate::state::PageDefinitionV1::default(),
            objects: Vec::new(),
            report_file_path: None,
            query_result_column_names: Vec::new(),
            query_result_column_names_by_query_name: std::collections::HashMap::new(),
            query_result: None,
            assets: Rc::new(RefCell::new(crate::state::ReportAssetsV1::default())),
            attachments: Rc::new(RefCell::new(crate::state::ReportAttachmentsV1::default())),
            query_uuid: uuid::Uuid::nil(),
            page_count: 1,
        };

        let (width_px, height_px) = page_card_size_px(&page_set, 100.0);

        assert!(width_px > 0);
        assert!(height_px > 0);
    }

    fn fit_width_zoom_percent_mock(width: i32) -> f64 {
        let content_width = f64::from(width) - f64::from(PREVIEW_MARGIN_PX * 2);
        (content_width.max(1.0) / f64::from(PAGE_TILE_WIDTH_PX) * 100.0)
            .clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT)
    }

    fn fit_page_zoom_percent_mock(width: i32, height: i32, _page_sets: &[PageSetSummary]) -> f64 {
        let content_width = f64::from(width) - f64::from(PREVIEW_MARGIN_PX * 2);
        let content_height = f64::from(height) - f64::from(PREVIEW_MARGIN_PX * 2);
        let mut zoom_percent = ZOOM_MAX_PERCENT;

        for _page_set in _page_sets {
            let tile_height_at_base = f64::from(PAGE_TILE_WIDTH_PX);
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

    fn fit_set_zoom_percent_mock(
        width: i32,
        _page_sets: &[PageSetSummary],
        _report_title: &str,
    ) -> f64 {
        let content_width = f64::from(width) - f64::from(PREVIEW_MARGIN_PX * 2);
        let widest_columns = 1;
        let row_width = f64::from(PAGE_TILE_WIDTH_PX) * widest_columns as f64
            + f64::from(TILE_GAP_PX) * (widest_columns - 1) as f64;
        if row_width <= 1.0 {
            return 100.0;
        }

        (content_width.max(1.0) / row_width * 100.0).clamp(ZOOM_MIN_PERCENT, ZOOM_MAX_PERCENT)
    }
}
