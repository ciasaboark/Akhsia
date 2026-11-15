use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::app_settings::NullDisplayMode;
use crate::app_settings::TableMinimapMode;
use crate::state::QueryResult;

mod common;
mod scaled_layout;
mod simplified_layout;
mod tiles;

pub(super) use common::{MINIMAP_SCROLLBAR_MARGIN_PX, MINIMAP_WIDTH_PX};
pub(super) use tiles::MinimapTileSet;

use common::MINIMAP_VERTICAL_MARGIN_PX;

/// Builds table-result minimap tiles for the currently rendered query result.
pub(super) fn table_tiles(
    query_result: &QueryResult,
    column_widths: &[i32],
    null_display: NullDisplayMode,
) -> MinimapTileSet {
    tiles::table::generate(query_result, column_widths, null_display)
}

/// Builds the selected minimap widget for the current table scroller.
pub(super) fn build(
    mode: TableMinimapMode,
    horizontal_adjustment: &gtk::Adjustment,
    vertical_adjustment: &gtk::Adjustment,
    show_diff: bool,
    diff_sensitivity: f64,
    tiles: Rc<MinimapTileSet>,
) -> gtk::DrawingArea {
    let minimap = match mode {
        TableMinimapMode::Simplified => simplified_layout::build(
            horizontal_adjustment,
            vertical_adjustment,
            show_diff,
            diff_sensitivity,
            tiles,
        ),
        TableMinimapMode::TrueLayout => scaled_layout::build(
            horizontal_adjustment,
            vertical_adjustment,
            show_diff,
            diff_sensitivity,
            tiles,
        ),
    };
    // It fills its panel, so a panel made wider gets a wider minimap.
    minimap.set_halign(gtk::Align::Fill);
    if matches!(mode, TableMinimapMode::TrueLayout) {
        minimap.set_valign(gtk::Align::Fill);
    } else {
        minimap.set_valign(gtk::Align::Start);
    }
    minimap.set_margin_top(MINIMAP_VERTICAL_MARGIN_PX);
    minimap.set_margin_bottom(MINIMAP_VERTICAL_MARGIN_PX);
    minimap.set_margin_end(MINIMAP_SCROLLBAR_MARGIN_PX);
    install_pointer_scroll(&minimap, mode, horizontal_adjustment, vertical_adjustment);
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

/// Installs primary click-and-drag navigation for the minimap.
fn install_pointer_scroll(
    minimap: &gtk::DrawingArea,
    mode: TableMinimapMode,
    horizontal_adjustment: &gtk::Adjustment,
    vertical_adjustment: &gtk::Adjustment,
) {
    /*
     * GtkGestureClick handles the immediate jump on press, while
     * GtkGestureDrag handles follow-up motion. Both share the same pointer
     * mapping so click and drag stay behaviorally identical.
     */
    let drag = gtk::GestureDrag::new();
    drag.set_button(gtk::gdk::BUTTON_PRIMARY);
    let drag_start_x = Rc::new(Cell::new(0.0));
    let drag_start_y = Rc::new(Cell::new(0.0));
    // Pressing outside the shaded view jumps there once, animated, and then does nothing more;
    // pressing inside it drags the view around, as in the page layout's minimap.
    let jumped = Rc::new(Cell::new(false));
    let animation: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    {
        let (horizontal_adjustment, vertical_adjustment) = (horizontal_adjustment.clone(), vertical_adjustment.clone());
        let (drag_start_x, drag_start_y) = (drag_start_x.clone(), drag_start_y.clone());
        let (jumped, animation) = (jumped.clone(), animation.clone());
        drag.connect_drag_begin(move |gesture, x, y| {
            drag_start_x.set(x);
            drag_start_y.set(y);
            // A finished animation has already cleared its own entry, so this only ever removes one
            // that is still running.
            if let Some(source) = animation.borrow_mut().take() {
                source.remove();
            }
            let Some((target_x, target_y)) =
                pointer_scroll_targets(gesture, mode, &horizontal_adjustment, &vertical_adjustment, x, y)
            else {
                return;
            };
            // Inside the shaded view the target is within half a page of where the view is.
            let outside = (target_x - horizontal_adjustment.value()).abs() > horizontal_adjustment.page_size() / 2.0
                || (target_y - vertical_adjustment.value()).abs() > vertical_adjustment.page_size() / 2.0;
            jumped.set(outside);
            if outside {
                let source = animate_scroll(&horizontal_adjustment, &vertical_adjustment, &animation, target_x, target_y);
                *animation.borrow_mut() = Some(source);
            } else {
                set_adjustment_value(&horizontal_adjustment, target_x);
                set_adjustment_value(&vertical_adjustment, target_y);
            }
        });
    }
    {
        let (horizontal_adjustment, vertical_adjustment) = (horizontal_adjustment.clone(), vertical_adjustment.clone());
        drag.connect_drag_update(move |gesture, offset_x, offset_y| {
            if jumped.get() {
                return;
            }
            if let Some((target_x, target_y)) = pointer_scroll_targets(
                gesture,
                mode,
                &horizontal_adjustment,
                &vertical_adjustment,
                drag_start_x.get() + offset_x,
                drag_start_y.get() + offset_y,
            ) {
                set_adjustment_value(&horizontal_adjustment, target_x);
                set_adjustment_value(&vertical_adjustment, target_y);
            }
        });
    }
    minimap.add_controller(drag);
}

/// Scrolls both adjustments to a target over `SCROLL_ANIMATION_SECONDS`, easing out; the
/// returned source stops it when removed.
fn animate_scroll(
    horizontal_adjustment: &gtk::Adjustment,
    vertical_adjustment: &gtk::Adjustment,
    slot: &Rc<RefCell<Option<glib::SourceId>>>,
    target_x: f64,
    target_y: f64,
) -> glib::SourceId {
    let (h, v) = (horizontal_adjustment.clone(), vertical_adjustment.clone());
    let slot = slot.clone();
    let (start_x, start_y) = (h.value(), v.value());
    let started = std::time::Instant::now();
    glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
        // Progress follows the clock, so a slow frame does not stretch the animation.
        let t = (started.elapsed().as_secs_f64()
            / crate::ui::workspace::page_layout::renderer::grid_viewer::SCROLL_ANIMATION_SECONDS)
            .min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        set_adjustment_value(&h, start_x + (target_x - start_x) * eased);
        set_adjustment_value(&v, start_y + (target_y - start_y) * eased);
        if t >= 1.0 {
            // The source ends itself by returning Break, so forget its id without removing it:
            // removing a source that no longer exists is an error.
            slot.borrow_mut().take();
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    })
}

/// Returns where the table should scroll to for the minimap position under one pointer
/// coordinate, as a horizontal and a vertical scroll value.
fn pointer_scroll_targets<W: IsA<gtk::EventController>>(
    controller: &W,
    mode: TableMinimapMode,
    horizontal_adjustment: &gtk::Adjustment,
    vertical_adjustment: &gtk::Adjustment,
    x: f64,
    y: f64,
) -> Option<(f64, f64)> {
    let widget = controller.widget()?;
    let width = f64::from(widget.width());
    let height = f64::from(widget.height());
    if width <= 0.0 || height <= 0.0 {
        return None;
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

    Some(match mode {
        TableMinimapMode::Simplified => (
            horizontal_adjustment.value(),
            simplified_layout::scroll_value_for_click(horizontal, vertical, width, height, y),
        ),
        TableMinimapMode::TrueLayout => scaled_layout::scroll_values_for_click(horizontal, vertical, width, height, x, y),
    })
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
