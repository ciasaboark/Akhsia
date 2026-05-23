use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::app_settings::TableMinimapMode;

mod common;
mod scaled_layout;
mod simplified_layout;

pub(super) use common::{MINIMAP_SCROLLBAR_MARGIN_PX, MINIMAP_WIDTH_PX};

use common::MINIMAP_VERTICAL_MARGIN_PX;

/// Builds the selected minimap widget for the current table scroller.
pub(super) fn build(
    mode: TableMinimapMode,
    horizontal_adjustment: &gtk::Adjustment,
    vertical_adjustment: &gtk::Adjustment,
) -> gtk::DrawingArea {
    let minimap = match mode {
        TableMinimapMode::Simplified => {
            simplified_layout::build(horizontal_adjustment, vertical_adjustment)
        }
        TableMinimapMode::TrueLayout => {
            scaled_layout::build(horizontal_adjustment, vertical_adjustment)
        }
    };
    minimap.set_halign(gtk::Align::End);
    minimap.set_valign(gtk::Align::Fill);
    minimap.set_margin_top(MINIMAP_VERTICAL_MARGIN_PX);
    minimap.set_margin_bottom(MINIMAP_VERTICAL_MARGIN_PX);
    minimap.set_margin_end(MINIMAP_SCROLLBAR_MARGIN_PX);
    install_click_to_scroll(&minimap, mode, horizontal_adjustment, vertical_adjustment);
    install_scroll_forwarding(&minimap, horizontal_adjustment, vertical_adjustment);
    minimap
}

/// Builds the shared drawing area shell used by minimap implementations.
fn base_drawing_area() -> gtk::DrawingArea {
    let minimap = gtk::DrawingArea::new();
    minimap.set_width_request(MINIMAP_WIDTH_PX);
    minimap.set_hexpand(false);
    minimap.set_vexpand(true);
    minimap.add_css_class("table-minimap");
    minimap
}

/// Redraws one minimap whenever an adjustment scrolls or changes page/content size.
fn queue_redraw_on_adjustment_changes(minimap: &gtk::DrawingArea, adjustment: &gtk::Adjustment) {
    {
        let minimap = minimap.clone();
        adjustment.connect_value_changed(move |_| {
            minimap.queue_draw();
        });
    }
    {
        let minimap = minimap.clone();
        adjustment.connect_changed(move |_| {
            minimap.queue_draw();
        });
    }
}

/// Installs primary-click navigation for the minimap without handling right-clicks.
fn install_click_to_scroll(
    minimap: &gtk::DrawingArea,
    mode: TableMinimapMode,
    horizontal_adjustment: &gtk::Adjustment,
    vertical_adjustment: &gtk::Adjustment,
) {
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_PRIMARY);
    let horizontal_adjustment = horizontal_adjustment.clone();
    let vertical_adjustment = vertical_adjustment.clone();
    click.connect_pressed(move |gesture, _, x, y| {
        let Some(widget) = gesture.widget() else {
            return;
        };
        let width = f64::from(widget.width());
        let height = f64::from(widget.height());
        if width <= 0.0 || height <= 0.0 {
            return;
        }

        let horizontal = common::AxisMetrics {
            value: horizontal_adjustment.value(),
            page_size: horizontal_adjustment.page_size(),
            upper: horizontal_adjustment.upper(),
        };
        let vertical = common::AxisMetrics {
            value: vertical_adjustment.value(),
            page_size: vertical_adjustment.page_size(),
            upper: vertical_adjustment.upper(),
        };

        match mode {
            TableMinimapMode::Simplified => {
                let vertical_value = simplified_layout::scroll_value_for_click(
                    horizontal, vertical, width, height, y,
                );
                set_adjustment_value(&vertical_adjustment, vertical_value);
            }
            TableMinimapMode::TrueLayout => {
                let (horizontal_value, vertical_value) = scaled_layout::scroll_values_for_click(
                    horizontal, vertical, width, height, x, y,
                );
                set_adjustment_value(&horizontal_adjustment, horizontal_value);
                set_adjustment_value(&vertical_adjustment, vertical_value);
            }
        }
    });
    minimap.add_controller(click);
}

/// Sets a GTK adjustment value while respecting its scrollable range.
fn set_adjustment_value(adjustment: &gtk::Adjustment, value: f64) {
    let max_value = (adjustment.upper() - adjustment.page_size()).max(adjustment.lower());
    adjustment.set_value(value.clamp(adjustment.lower(), max_value));
}

/// Forwards wheel scrolling over the overlay minimap to the table adjustments.
fn install_scroll_forwarding(
    minimap: &gtk::DrawingArea,
    horizontal_adjustment: &gtk::Adjustment,
    vertical_adjustment: &gtk::Adjustment,
) {
    /*
     * GTK overlay children are real event targets, so scroll events do not
     * automatically fall through to the covered ScrolledWindow. Forwarding the
     * deltas preserves the user-visible behavior requested for wheel events.
     */
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    let horizontal_adjustment = horizontal_adjustment.clone();
    let vertical_adjustment = vertical_adjustment.clone();
    scroll.connect_scroll(move |_, delta_x, delta_y| {
        apply_scroll_delta(&horizontal_adjustment, delta_x);
        apply_scroll_delta(&vertical_adjustment, delta_y);
        gtk::glib::Propagation::Stop
    });
    minimap.add_controller(scroll);
}

/// Applies one scroll delta to an adjustment using GTK's configured increments.
fn apply_scroll_delta(adjustment: &gtk::Adjustment, delta: f64) {
    if delta == 0.0 {
        return;
    }

    let fallback_increment = (adjustment.page_size() / 10.0).max(1.0);
    let step_increment = if adjustment.step_increment() > 0.0 {
        adjustment.step_increment()
    } else {
        fallback_increment
    };
    set_adjustment_value(adjustment, adjustment.value() + (delta * step_increment));
}
