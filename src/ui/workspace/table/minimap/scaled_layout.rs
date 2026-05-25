use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::common::{
    AxisMetrics, MINIMAP_MIN_HORIZONTAL_VIEWPORT_PX, MINIMAP_MIN_VERTICAL_VIEWPORT_PX,
    MinimapViewportRect, adjustment_axis_rect,
};
use super::tiles::{MinimapTileSet, diff, diff_renderer, renderer};
use crate::app_settings::{MINIMAP_DIFF_SENSITIVITY_MAX, MINIMAP_DIFF_SENSITIVITY_MIN};

/// Builds the scaled minimap, which maps the full table surface into the rail.
pub(super) fn build(
    horizontal_adjustment: &gtk::Adjustment,
    vertical_adjustment: &gtk::Adjustment,
    show_diff: bool,
    diff_sensitivity: f64,
    tiles: Rc<MinimapTileSet>,
) -> gtk::DrawingArea {
    let minimap = super::base_drawing_area();
    let horizontal_adjustment = horizontal_adjustment.clone();
    let vertical_adjustment = vertical_adjustment.clone();
    let draw_horizontal_adjustment = horizontal_adjustment.clone();
    let draw_vertical_adjustment = vertical_adjustment.clone();
    minimap.set_draw_func(move |_, context, width, height| {
        if width <= 0 || height <= 0 {
            return;
        }

        let viewport = viewport_rect(
            AxisMetrics {
                value: draw_horizontal_adjustment.value(),
                page_size: draw_horizontal_adjustment.page_size(),
                upper: draw_horizontal_adjustment.upper(),
            },
            AxisMetrics {
                value: draw_vertical_adjustment.value(),
                page_size: draw_vertical_adjustment.page_size(),
                upper: draw_vertical_adjustment.upper(),
            },
            f64::from(width),
            f64::from(height),
        );
        if show_diff {
            diff_renderer::draw(
                context,
                &tiles,
                renderer::tile_render_area_for_scaled(f64::from(width), f64::from(height)),
                diff_config(diff_sensitivity),
            );
        } else {
            renderer::draw_scaled(context, &tiles, f64::from(width), f64::from(height));
        }
        renderer::draw_viewport(context, viewport);
    });

    super::queue_redraw_on_adjustment_changes(&minimap, &horizontal_adjustment);
    super::queue_redraw_on_adjustment_changes(&minimap, &vertical_adjustment);
    minimap
}

/// Builds the diff-renderer config from persisted user preferences.
fn diff_config(sensitivity: f64) -> diff::DiffMinimapConfig {
    diff::DiffMinimapConfig {
        group_size: diff::DEFAULT_DIFF_CONFIG.group_size,
        sensitivity: sensitivity.clamp(MINIMAP_DIFF_SENSITIVITY_MIN, MINIMAP_DIFF_SENSITIVITY_MAX),
    }
}

/// Calculates the scaled minimap viewport rectangle from table scroll metrics.
fn viewport_rect(
    horizontal: AxisMetrics,
    vertical: AxisMetrics,
    minimap_width: f64,
    minimap_height: f64,
) -> MinimapViewportRect {
    let horizontal = adjustment_axis_rect(
        horizontal,
        minimap_width,
        6.0,
        MINIMAP_MIN_HORIZONTAL_VIEWPORT_PX,
    );
    let vertical = adjustment_axis_rect(
        vertical,
        minimap_height,
        0.0,
        MINIMAP_MIN_VERTICAL_VIEWPORT_PX,
    );

    MinimapViewportRect {
        x: horizontal.0,
        y: vertical.0,
        width: horizontal.1,
        height: vertical.1,
    }
}

/// Converts a scaled minimap click into table scroll values for both axes.
pub(super) fn scroll_values_for_click(
    horizontal: AxisMetrics,
    vertical: AxisMetrics,
    minimap_width: f64,
    minimap_height: f64,
    click_x: f64,
    click_y: f64,
) -> (f64, f64) {
    (
        scroll_value_for_axis_click(horizontal, minimap_width, 6.0, click_x),
        scroll_value_for_axis_click(vertical, minimap_height, 0.0, click_y),
    )
}

/// Maps a click on one minimap axis so the viewport center lands on that click.
fn scroll_value_for_axis_click(
    metrics: AxisMetrics,
    minimap_size: f64,
    edge_padding: f64,
    click_position: f64,
) -> f64 {
    let available_size = (minimap_size - (edge_padding * 2.0)).max(0.0);
    let max_scroll = (metrics.upper - metrics.page_size).max(0.0);
    if metrics.upper <= 0.0 || metrics.page_size <= 0.0 || available_size <= 0.0 {
        return 0.0;
    }

    let content_position = ((click_position - edge_padding).clamp(0.0, available_size)
        / available_size)
        * metrics.upper;
    (content_position - (metrics.page_size / 2.0)).clamp(0.0, max_scroll)
}

#[cfg(test)]
mod tests {
    use super::{scroll_values_for_click, viewport_rect};
    use crate::ui::workspace::table::minimap::common::AxisMetrics;

    #[test]
    fn scaled_minimap_viewport_represents_horizontal_scroll_offset() {
        /*
         * The scaled minimap should act like a map of the whole table surface.
         * A horizontally scrollable report should therefore draw a narrower
         * marker shifted to the right when the table is scrolled horizontally.
         */
        let rect = viewport_rect(
            AxisMetrics {
                value: 500.0,
                page_size: 250.0,
                upper: 1_000.0,
            },
            AxisMetrics {
                value: 100.0,
                page_size: 200.0,
                upper: 1_000.0,
            },
            108.0,
            400.0,
        );

        assert!(rect.x > 6.0);
        assert!(rect.width < 96.0);
        assert!(rect.y > 0.0);
        assert!(rect.height < 400.0);
    }

    #[test]
    fn scaled_minimap_click_maps_to_both_scroll_axes() {
        /*
         * The true-layout minimap represents the full table surface. Clicking
         * inside it should therefore reposition both the horizontal and
         * vertical scroll offsets so the viewport is centered near the click.
         */
        let (horizontal, vertical) = scroll_values_for_click(
            AxisMetrics {
                value: 0.0,
                page_size: 250.0,
                upper: 1_000.0,
            },
            AxisMetrics {
                value: 0.0,
                page_size: 200.0,
                upper: 1_000.0,
            },
            108.0,
            400.0,
            54.0,
            200.0,
        );

        assert_eq!(horizontal, 375.0);
        assert_eq!(vertical, 400.0);
    }

    #[test]
    fn scaled_minimap_click_at_top_left_clamps_to_first_scroll_position() {
        /*
         * The true-layout minimap centers the viewport on the click when it
         * can. At the top-left edge, centering would move outside the report,
         * so both axes should clamp to the first legal scroll position.
         */
        let (horizontal, vertical) = scroll_values_for_click(
            AxisMetrics {
                value: 500.0,
                page_size: 250.0,
                upper: 1_000.0,
            },
            AxisMetrics {
                value: 500.0,
                page_size: 200.0,
                upper: 1_000.0,
            },
            108.0,
            400.0,
            0.0,
            0.0,
        );

        assert_eq!(horizontal, 0.0);
        assert_eq!(vertical, 0.0);
    }

    #[test]
    fn scaled_minimap_click_at_bottom_right_clamps_to_final_scroll_position() {
        /*
         * Bottom-right edge clicks have the inverse limitation: centering the
         * viewport there would place part of the viewport beyond the report.
         * Both axes should clamp to their maximum legal scroll values.
         */
        let (horizontal, vertical) = scroll_values_for_click(
            AxisMetrics {
                value: 0.0,
                page_size: 250.0,
                upper: 1_000.0,
            },
            AxisMetrics {
                value: 0.0,
                page_size: 200.0,
                upper: 1_000.0,
            },
            108.0,
            400.0,
            108.0,
            400.0,
        );

        assert_eq!(horizontal, 750.0);
        assert_eq!(vertical, 800.0);
    }
}
