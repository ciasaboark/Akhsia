use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::common::{AxisMetrics, MINIMAP_MIN_VERTICAL_VIEWPORT_PX, MinimapViewportRect};
use super::tiles::{MinimapTileSet, diff, diff_renderer, renderer};
use crate::app_settings::{MINIMAP_DIFF_SENSITIVITY_MAX, MINIMAP_DIFF_SENSITIVITY_MIN};

/// Builds the simplified minimap, which is a full-width vertical overview.
pub(super) fn build(
    horizontal_adjustment: &gtk::Adjustment,
    vertical_adjustment: &gtk::Adjustment,
    show_diff: bool,
    diff_sensitivity: f64,
    tiles: Rc<MinimapTileSet>,
) -> gtk::DrawingArea {
    let minimap = super::base_drawing_area();
    minimap.set_vexpand(false);
    update_minimap_height_request(&minimap, horizontal_adjustment, vertical_adjustment);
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
        let horizontal = AxisMetrics {
            value: draw_horizontal_adjustment.value(),
            page_size: draw_horizontal_adjustment.page_size(),
            upper: draw_horizontal_adjustment.upper(),
        };
        let vertical = AxisMetrics {
            value: draw_vertical_adjustment.value(),
            page_size: draw_vertical_adjustment.page_size(),
            upper: draw_vertical_adjustment.upper(),
        };
        if show_diff {
            diff_renderer::draw(
                context,
                &tiles,
                renderer::tile_render_area_for_simplified(
                    horizontal,
                    vertical,
                    f64::from(width),
                    f64::from(height),
                ),
                diff_config(diff_sensitivity),
            );
        } else {
            renderer::draw_simplified(
                context,
                &tiles,
                horizontal,
                vertical,
                f64::from(width),
                f64::from(height),
            );
        }
        renderer::draw_viewport(context, viewport);
    });

    install_resize_and_redraw_handlers(&minimap, &horizontal_adjustment, &vertical_adjustment);
    minimap
}

/// Builds the diff-renderer config from persisted user preferences.
fn diff_config(sensitivity: f64) -> diff::DiffMinimapConfig {
    diff::DiffMinimapConfig {
        group_size: diff::DEFAULT_DIFF_CONFIG.group_size,
        sensitivity: sensitivity.clamp(MINIMAP_DIFF_SENSITIVITY_MIN, MINIMAP_DIFF_SENSITIVITY_MAX),
    }
}

/// Redraws and recalculates simplified minimap height after adjustment changes.
fn install_resize_and_redraw_handlers(
    minimap: &gtk::DrawingArea,
    horizontal_adjustment: &gtk::Adjustment,
    vertical_adjustment: &gtk::Adjustment,
) {
    {
        let minimap = minimap.clone();
        horizontal_adjustment.connect_value_changed(move |_| {
            minimap.queue_draw();
        });
    }
    {
        let minimap = minimap.clone();
        vertical_adjustment.connect_value_changed(move |_| {
            minimap.queue_draw();
        });
    }

    {
        let minimap = minimap.clone();
        let horizontal_adjustment = horizontal_adjustment.clone();
        let vertical_adjustment = vertical_adjustment.clone();
        horizontal_adjustment.clone().connect_changed(move |_| {
            update_minimap_height_request(&minimap, &horizontal_adjustment, &vertical_adjustment);
            minimap.queue_draw();
        });
    }
    {
        let minimap = minimap.clone();
        let horizontal_adjustment = horizontal_adjustment.clone();
        let vertical_adjustment = vertical_adjustment.clone();
        vertical_adjustment.clone().connect_changed(move |_| {
            update_minimap_height_request(&minimap, &horizontal_adjustment, &vertical_adjustment);
            minimap.queue_draw();
        });
    }
    {
        let minimap = minimap.clone();
        let horizontal_adjustment = horizontal_adjustment.clone();
        let vertical_adjustment = vertical_adjustment.clone();
        minimap.clone().connect_map(move |_| {
            update_minimap_height_request(&minimap, &horizontal_adjustment, &vertical_adjustment);
            minimap.queue_draw();
        });
    }
}

/// Returns the vertical space available to the minimap overlay.
fn available_minimap_height(minimap: &gtk::DrawingArea) -> f64 {
    let allocated = minimap
        .parent()
        .map(|parent| parent.height())
        .unwrap_or_default();
    let margins = minimap.margin_top() + minimap.margin_bottom();
    f64::from((allocated - margins).max(super::MINIMAP_WIDTH_PX))
}

/// Updates the simplified minimap height request from current adjustment metrics.
fn update_minimap_height_request(
    minimap: &gtk::DrawingArea,
    horizontal_adjustment: &gtk::Adjustment,
    vertical_adjustment: &gtk::Adjustment,
) {
    let requested_height = minimap_height_request(
        AxisMetrics {
            value: horizontal_adjustment.value(),
            page_size: horizontal_adjustment.page_size(),
            upper: horizontal_adjustment.upper(),
        },
        AxisMetrics {
            value: vertical_adjustment.value(),
            page_size: vertical_adjustment.page_size(),
            upper: vertical_adjustment.upper(),
        },
        f64::from(super::MINIMAP_WIDTH_PX),
        available_minimap_height(minimap),
    );
    minimap.set_height_request(requested_height.round() as i32);
}

/// Calculates the simplified minimap viewport rectangle from table scroll metrics.
fn viewport_rect(
    horizontal: AxisMetrics,
    vertical: AxisMetrics,
    minimap_width: f64,
    minimap_height: f64,
) -> MinimapViewportRect {
    let x = 6.0;
    let width = (minimap_width - 12.0).max(0.0);
    if width <= 0.0 || minimap_height <= 0.0 {
        return MinimapViewportRect {
            x,
            y: 0.0,
            width,
            height: 0.0,
        };
    }

    let height = viewport_marker_height(horizontal, vertical, width, minimap_height);
    let y = viewport_marker_y(horizontal, vertical, width, minimap_height, height);

    MinimapViewportRect {
        x,
        y,
        width,
        height,
    }
}

/// Calculates the simplified minimap rail height from scaled report content.
fn minimap_height_request(
    horizontal: AxisMetrics,
    vertical: AxisMetrics,
    minimap_width: f64,
    available_height: f64,
) -> f64 {
    let marker_width = (minimap_width - 12.0).max(0.0);
    if marker_width <= 0.0 || available_height <= 0.0 {
        return 0.0;
    }

    let marker_height =
        viewport_marker_height(horizontal, vertical, marker_width, available_height);
    if horizontal.page_size <= 0.0 || vertical.upper <= 0.0 {
        return marker_height;
    }

    let scaled_content_height = vertical.upper * (marker_width / horizontal.page_size);
    scaled_content_height
        .clamp(marker_height, available_height)
        .max(marker_height)
}

/// Calculates the marker height using the table viewport's visible aspect ratio.
fn viewport_marker_height(
    horizontal: AxisMetrics,
    vertical: AxisMetrics,
    marker_width: f64,
    minimap_height: f64,
) -> f64 {
    if horizontal.page_size <= 0.0 || vertical.page_size <= 0.0 {
        return 0.0;
    }

    (marker_width * (vertical.page_size / horizontal.page_size)).clamp(
        MINIMAP_MIN_VERTICAL_VIEWPORT_PX.min(minimap_height),
        minimap_height,
    )
}

/// Maps the table's vertical scroll position onto the simplified minimap marker.
fn viewport_marker_y(
    horizontal: AxisMetrics,
    vertical: AxisMetrics,
    marker_width: f64,
    minimap_height: f64,
    marker_height: f64,
) -> f64 {
    if horizontal.page_size <= 0.0
        || vertical.upper <= 0.0
        || vertical.page_size <= 0.0
        || marker_height <= 0.0
    {
        return 0.0;
    }

    let scaled_content_height = vertical.upper * (marker_width / horizontal.page_size);
    let marker_virtual_y = vertical.value * (marker_width / horizontal.page_size);
    let scrollable = (vertical.upper - vertical.page_size).max(0.0);
    let virtual_offset = if scaled_content_height > minimap_height && scrollable > 0.0 {
        let scroll_ratio = (vertical.value / scrollable).clamp(0.0, 1.0);
        scroll_ratio * (scaled_content_height - minimap_height)
    } else {
        0.0
    };

    (marker_virtual_y - virtual_offset).clamp(0.0, (minimap_height - marker_height).max(0.0))
}

/// Converts a simplified minimap click into the vertical table scroll value.
pub(super) fn scroll_value_for_click(
    horizontal: AxisMetrics,
    vertical: AxisMetrics,
    minimap_width: f64,
    minimap_height: f64,
    click_y: f64,
) -> f64 {
    let marker_height = viewport_rect(horizontal, vertical, minimap_width, minimap_height).height;
    let desired_center_y = click_y.clamp(0.0, minimap_height);
    let max_scroll = (vertical.upper - vertical.page_size).max(0.0);
    if max_scroll <= 0.0 || marker_height <= 0.0 {
        return 0.0;
    }
    if desired_center_y <= marker_height / 2.0 {
        return 0.0;
    }
    if desired_center_y >= minimap_height - (marker_height / 2.0) {
        return max_scroll;
    }

    /*
     * The simplified minimap can internally scroll its virtual content when a
     * report is very long, so the click-to-scroll mapping is not a simple
     * ratio. Binary search keeps this mapping deterministic while reusing the
     * same rectangle calculation that drawing uses.
     */
    let mut lower = 0.0;
    let mut upper = max_scroll;
    for _ in 0..40 {
        let midpoint = (lower + upper) / 2.0;
        let probe_vertical = AxisMetrics {
            value: midpoint,
            ..vertical
        };
        let marker = viewport_rect(horizontal, probe_vertical, minimap_width, minimap_height);
        let marker_center_y = marker.y + (marker.height / 2.0);
        if marker_center_y < desired_center_y {
            lower = midpoint;
        } else {
            upper = midpoint;
        }
    }

    ((lower + upper) / 2.0).clamp(0.0, max_scroll)
}

#[cfg(test)]
mod tests {
    use super::{minimap_height_request, scroll_value_for_click, viewport_rect};
    use crate::ui::workspace::table::minimap::common::AxisMetrics;

    #[test]
    fn simplified_minimap_viewport_ignores_horizontal_scroll_offset() {
        /*
         * The simplified minimap is meant to behave like a vertical document
         * overview. Even when a report is horizontally scrolled, its viewport
         * marker should stay full-width so dragging the marker later can keep
         * the user's current horizontal offset intact.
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

        assert_eq!(rect.x, 6.0);
        assert_eq!(rect.width, 96.0);
        assert!(rect.y > 0.0);
        assert!(rect.height < 400.0);
    }

    #[test]
    fn simplified_minimap_viewport_height_matches_visible_table_aspect_ratio() {
        /*
         * The simplified minimap marker represents the visible viewport, not
         * the fraction of total rows currently on screen. A tall report should
         * therefore keep a readable viewport-shaped marker instead of
         * collapsing into a tiny sliver.
         */
        let rect = viewport_rect(
            AxisMetrics {
                value: 0.0,
                page_size: 1_200.0,
                upper: 2_400.0,
            },
            AxisMetrics {
                value: 0.0,
                page_size: 800.0,
                upper: 10_000.0,
            },
            108.0,
            400.0,
        );

        assert_eq!(rect.width, 96.0);
        assert_eq!(rect.height, 64.0);
    }

    #[test]
    fn simplified_minimap_viewport_reaches_bottom_with_long_report() {
        /*
         * Once the virtual minimap content is taller than the visible minimap
         * rail, the minimap content scrolls internally. At the bottom of the
         * table, the marker should still land at the bottom of the rail.
         */
        let rect = viewport_rect(
            AxisMetrics {
                value: 0.0,
                page_size: 1_200.0,
                upper: 2_400.0,
            },
            AxisMetrics {
                value: 9_200.0,
                page_size: 800.0,
                upper: 10_000.0,
            },
            108.0,
            400.0,
        );

        assert_eq!(rect.y, 336.0);
        assert_eq!(rect.height, 64.0);
    }

    #[test]
    fn simplified_minimap_click_maps_to_centered_vertical_scroll_position() {
        /*
         * Clicking the simplified minimap should place the center of the table
         * viewport near the clicked minimap position. This protects the later
         * interactive behavior from drifting away from the same geometry used
         * by the draw path.
         */
        let horizontal = AxisMetrics {
            value: 0.0,
            page_size: 1_200.0,
            upper: 2_400.0,
        };
        let vertical = AxisMetrics {
            value: 0.0,
            page_size: 800.0,
            upper: 10_000.0,
        };
        let scroll_value = scroll_value_for_click(horizontal, vertical, 108.0, 400.0, 200.0);
        let marker = viewport_rect(
            horizontal,
            AxisMetrics {
                value: scroll_value,
                ..vertical
            },
            108.0,
            400.0,
        );

        assert!(((marker.y + (marker.height / 2.0)) - 200.0).abs() < 0.01);
    }

    #[test]
    fn simplified_minimap_click_at_top_clamps_to_top_scroll_position() {
        /*
         * The viewport marker cannot be centered on the very top pixel of the
         * minimap because that would place part of the viewport above the
         * report. The correct behavior is to get as close as possible by
         * clamping to the first scroll position.
         */
        let scroll_value = scroll_value_for_click(
            AxisMetrics {
                value: 0.0,
                page_size: 1_200.0,
                upper: 2_400.0,
            },
            AxisMetrics {
                value: 4_000.0,
                page_size: 800.0,
                upper: 10_000.0,
            },
            108.0,
            400.0,
            0.0,
        );

        assert_eq!(scroll_value, 0.0);
    }

    #[test]
    fn simplified_minimap_click_at_bottom_clamps_to_bottom_scroll_position() {
        /*
         * The viewport marker also cannot be centered on the very bottom pixel
         * of the minimap. A bottom-edge click should therefore clamp to the
         * final legal table scroll value.
         */
        let scroll_value = scroll_value_for_click(
            AxisMetrics {
                value: 0.0,
                page_size: 1_200.0,
                upper: 2_400.0,
            },
            AxisMetrics {
                value: 0.0,
                page_size: 800.0,
                upper: 10_000.0,
            },
            108.0,
            400.0,
            400.0,
        );

        assert_eq!(scroll_value, 9_200.0);
    }

    #[test]
    fn simplified_minimap_height_shrinks_for_short_reports() {
        /*
         * Short reports should not draw a full-height minimap rail. The rail
         * only needs to be tall enough to show the scaled content, with one
         * viewport marker height acting as the lower bound.
         */
        let height = minimap_height_request(
            AxisMetrics {
                value: 0.0,
                page_size: 1_200.0,
                upper: 1_200.0,
            },
            AxisMetrics {
                value: 0.0,
                page_size: 800.0,
                upper: 800.0,
            },
            108.0,
            400.0,
        );

        assert_eq!(height, 64.0);
    }

    #[test]
    fn simplified_minimap_height_grows_until_available_height_for_long_reports() {
        /*
         * As report content gets longer, the simplified minimap should grow
         * until it reaches the available overlay height. Past that point the
         * virtual minimap content scrolls internally instead of making the
         * widget taller than the table view.
         */
        let medium_height = minimap_height_request(
            AxisMetrics {
                value: 0.0,
                page_size: 1_200.0,
                upper: 1_200.0,
            },
            AxisMetrics {
                value: 0.0,
                page_size: 800.0,
                upper: 2_000.0,
            },
            108.0,
            400.0,
        );
        let long_height = minimap_height_request(
            AxisMetrics {
                value: 0.0,
                page_size: 1_200.0,
                upper: 1_200.0,
            },
            AxisMetrics {
                value: 0.0,
                page_size: 800.0,
                upper: 10_000.0,
            },
            108.0,
            400.0,
        );

        assert_eq!(medium_height, 160.0);
        assert_eq!(long_height, 400.0);
    }
}
