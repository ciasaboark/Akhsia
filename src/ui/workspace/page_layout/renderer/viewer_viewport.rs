use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::workspace::page_layout::renderer::viewer_state::{
    PreviewViewportStateV1, PreviewZoomPresetV1,
};

pub(crate) fn scroll_page_into_view(
    scroller: &gtk::ScrolledWindow,
    page_widget: &gtk::Widget,
    align_top: bool,
) {
    let allocation = page_widget.allocation();
    let widget = (
        allocation.x() as f64,
        allocation.y() as f64,
        allocation.width() as f64,
        allocation.height() as f64,
    );
    let viewport = (
        scroller.allocation().width() as f64,
        scroller.allocation().height() as f64,
    );
    let current = (
        scroller.hadjustment().value(),
        scroller.vadjustment().value(),
    );
    let (target_x, target_y) = compute_scroll_target(current, widget, viewport, align_top);

    scroller.hadjustment().set_value(target_x);
    scroller.vadjustment().set_value(target_y);
}

pub(crate) fn ensure_focused_page_visible(
    scroller: &gtk::ScrolledWindow,
    focused_widget: &gtk::Widget,
    viewport: &PreviewViewportStateV1,
) {
    let align_top = matches!(
        viewport.zoom_preset,
        PreviewZoomPresetV1::FitWidth | PreviewZoomPresetV1::FitPage | PreviewZoomPresetV1::FitSet
    );
    scroll_page_into_view(scroller, focused_widget, align_top);
}

fn compute_scroll_axis_target(
    current: f64,
    widget_position: f64,
    widget_size: f64,
    viewport_size: f64,
    align_start: bool,
) -> f64 {
    if widget_size <= viewport_size {
        if align_start {
            widget_position
        } else if widget_position < current {
            widget_position
        } else if widget_position + widget_size >= current + viewport_size {
            widget_position + widget_size - viewport_size
        } else {
            current
        }
    } else {
        current
    }
}

pub(crate) fn compute_scroll_target(
    current: (f64, f64),
    widget: (f64, f64, f64, f64),
    viewport: (f64, f64),
    align_top: bool,
) -> (f64, f64) {
    let target_x = compute_scroll_axis_target(current.0, widget.0, widget.2, viewport.0, false);
    let target_y = compute_scroll_axis_target(current.1, widget.1, widget.3, viewport.1, align_top);

    (target_x, target_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_scroll_target_keeps_widget_visible_when_it_is_visible() {
        let (target_x, target_y) = compute_scroll_target(
            (50.0, 100.0),
            (100.0, 200.0, 50.0, 75.0),
            (800.0, 600.0),
            false,
        );

        assert_eq!(target_x, 50.0);
        assert_eq!(target_y, 100.0);
    }

    #[test]
    fn compute_scroll_target_keeps_widget_visible_when_partially_hidden() {
        let (target_x, target_y) = compute_scroll_target(
            (0.0, 0.0),
            (750.0, 550.0, 50.0, 75.0),
            (800.0, 600.0),
            false,
        );

        assert_eq!(target_x, 0.0);
        assert_eq!(target_y, 25.0);
    }

    #[test]
    fn compute_scroll_target_aligns_widget_to_top_when_align_top_is_true() {
        let (target_x, target_y) =
            compute_scroll_target((0.0, 0.0), (750.0, 550.0, 50.0, 75.0), (800.0, 600.0), true);

        assert_eq!(target_x, 0.0);
        assert_eq!(target_y, 550.0);
    }

    #[test]
    fn compute_scroll_target_does_not_scroll_when_widget_is_already_visible() {
        let (target_x, target_y) = compute_scroll_target(
            (50.0, 100.0),
            (100.0, 200.0, 50.0, 75.0),
            (800.0, 600.0),
            false,
        );

        assert_eq!(target_x, 50.0);
        assert_eq!(target_y, 100.0);
    }

    #[test]
    fn compute_scroll_target_returns_current_values_when_widget_is_larger_than_viewport() {
        let (target_x, target_y) = compute_scroll_target(
            (0.0, 0.0),
            (100.0, 100.0, 1000.0, 800.0),
            (800.0, 600.0),
            true,
        );

        assert_eq!(target_x, 0.0);
        assert_eq!(target_y, 0.0);
    }
}
