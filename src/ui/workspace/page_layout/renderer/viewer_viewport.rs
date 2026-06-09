use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::workspace::page_layout::renderer::viewer_state::{PreviewViewportStateV1, PreviewZoomPresetV1};

pub(crate) fn scroll_page_into_view(scroller: &gtk::ScrolledWindow, page_widget: &gtk::Widget, align_top: bool) {
    let allocation = page_widget.allocation();
    let widget_x = allocation.x();
    let widget_y = allocation.y();
    let widget_width = allocation.width();
    let widget_height = allocation.height();

    let viewport_width = scroller.allocation().width() as f64;
    let viewport_height = scroller.allocation().height() as f64;

    let current_x = scroller.hadjustment().value() as f64;
    let current_y = scroller.vadjustment().value() as f64;
    let (target_x, target_y) = compute_scroll_target(
        current_x,
        current_y,
        widget_x as f64,
        widget_y as f64,
        widget_width as f64,
        widget_height as f64,
        viewport_width,
        viewport_height,
        align_top,
    );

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

pub(crate) fn compute_scroll_target(
    current_x: f64,
    current_y: f64,
    widget_x: f64,
    widget_y: f64,
    widget_width: f64,
    widget_height: f64,
    viewport_width: f64,
    viewport_height: f64,
    align_top: bool,
) -> (f64, f64) {
    let target_x = if widget_width <= viewport_width {
        if widget_x < current_x {
            widget_x
        } else if widget_x + widget_width >= current_x + viewport_width {
            widget_x + widget_width - viewport_width
        } else {
            current_x
        }
    } else {
        current_x
    };

    let target_y = if widget_height <= viewport_height {
        if align_top {
            widget_y
        } else if widget_y < current_y {
            widget_y
        } else if widget_y + widget_height >= current_y + viewport_height {
            widget_y + widget_height - viewport_height
        } else {
            current_y
        }
    } else {
        current_y
    };

    (target_x, target_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_scroll_target_keeps_widget_visible_when_it_is_visible() {
        let (target_x, target_y) = compute_scroll_target(
            50.0,
            100.0,
            100.0,
            200.0,
            50.0,
            75.0,
            800.0,
            600.0,
            false,
        );

        assert_eq!(target_x, 50.0);
        assert_eq!(target_y, 100.0);
    }

    #[test]
    fn compute_scroll_target_keeps_widget_visible_when_partially_hidden() {
        let (target_x, target_y) = compute_scroll_target(
            0.0,
            0.0,
            750.0,
            550.0,
            50.0,
            75.0,
            800.0,
            600.0,
            false,
        );

        assert_eq!(target_x, 0.0);
        assert_eq!(target_y, 25.0);
    }

    #[test]
    fn compute_scroll_target_aligns_widget_to_top_when_align_top_is_true() {
        let (target_x, target_y) = compute_scroll_target(
            0.0,
            0.0,
            750.0,
            550.0,
            50.0,
            75.0,
            800.0,
            600.0,
            true,
        );

        assert_eq!(target_x, 0.0);
        assert_eq!(target_y, 550.0);
    }

    #[test]
    fn compute_scroll_target_does_not_scroll_when_widget_is_already_visible() {
        let (target_x, target_y) = compute_scroll_target(
            50.0,
            100.0,
            100.0,
            200.0,
            50.0,
            75.0,
            800.0,
            600.0,
            false,
        );

        assert_eq!(target_x, 50.0);
        assert_eq!(target_y, 100.0);
    }

    #[test]
    fn compute_scroll_target_returns_current_values_when_widget_is_larger_than_viewport() {
        let (target_x, target_y) = compute_scroll_target(
            0.0,
            0.0,
            100.0,
            100.0,
            1000.0,
            800.0,
            800.0,
            600.0,
            true,
        );

        assert_eq!(target_x, 0.0);
        assert_eq!(target_y, 0.0);
    }
}
