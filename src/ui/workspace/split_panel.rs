//! Side panels with a draggable divider.
//!
//! A panel beside the main content can be made wider by dragging the divider between them. It is
//! never narrower than it starts out, and the width the user chose is kept for the session, so a
//! rebuilt view comes back with the same panel width.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

thread_local! {
    /// The width the user gave each side panel, by panel key.
    static CHOSEN_WIDTHS: RefCell<HashMap<&'static str, i32>> = RefCell::new(HashMap::new());
}

/// Returns the width the user last gave the panel with this key, if they changed it.
fn chosen_width(key: &str) -> Option<i32> {
    CHOSEN_WIDTHS.with(|widths| widths.borrow().get(key).copied())
}

/// Splits `side` from `main` with a divider the user can drag.
///
/// `side_at_end` puts the panel after the main content (on the right); otherwise it comes first.
/// The panel keeps at least the width it needs now, and `main` takes the space left over, also when
/// the window is resized. `key` names the panel for remembering its width.
pub(crate) fn split_with_side_panel(
    key: &'static str,
    main: &impl IsA<gtk::Widget>,
    side: &impl IsA<gtk::Widget>,
    side_at_end: bool,
) -> gtk::Paned {
    split_with_side_panel_starting_at(key, main, side, side_at_end, 1.0)
}

/// Like [`split_with_side_panel`], but the panel starts `start_factor` times as wide as the least
/// it needs (until the user drags the divider). It can still be made narrower, down to that least.
pub(crate) fn split_with_side_panel_starting_at(
    key: &'static str,
    main: &impl IsA<gtk::Widget>,
    side: &impl IsA<gtk::Widget>,
    side_at_end: bool,
    start_factor: f64,
) -> gtk::Paned {
    // What the panel needs today is the least it may have.
    let minimum = side.measure(gtk::Orientation::Horizontal, -1).0.max(1);

    let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
    paned.set_hexpand(true);
    paned.set_vexpand(true);
    paned.set_wide_handle(false);
    if side_at_end {
        paned.set_start_child(Some(main));
        paned.set_end_child(Some(side));
        paned.set_resize_start_child(true);
        paned.set_resize_end_child(false);
        paned.set_shrink_start_child(false);
        paned.set_shrink_end_child(false);
    } else {
        paned.set_start_child(Some(side));
        paned.set_end_child(Some(main));
        paned.set_resize_start_child(false);
        paned.set_resize_end_child(true);
        paned.set_shrink_start_child(false);
        paned.set_shrink_end_child(false);
    }
    // The panel must not take its extra width from its own minimum.
    side.set_size_request(minimum, -1);

    let starting = (f64::from(minimum) * start_factor.max(1.0)).round() as i32;
    let side_width = Rc::new(Cell::new(chosen_width(key).unwrap_or(starting).max(minimum)));
    let placed = Rc::new(Cell::new(false));
    {
        // Once the paned has a width, put the divider where the panel gets its width.
        let (side_width, placed) = (side_width.clone(), placed.clone());
        paned.add_tick_callback(move |paned, _| {
            let total = paned.width();
            if total <= 0 {
                return gtk::glib::ControlFlow::Continue;
            }
            let width = side_width.get().min((total - 1).max(minimum));
            paned.set_position(if side_at_end { total - width } else { width });
            placed.set(true);
            gtk::glib::ControlFlow::Break
        });
    }
    {
        // A drag of the divider is the user's choice of width.
        let (side_width, placed) = (side_width, placed);
        paned.connect_position_notify(move |paned| {
            if !placed.get() {
                return;
            }
            let total = paned.width();
            let width = if side_at_end { total - paned.position() } else { paned.position() };
            if total > 0 && width >= minimum {
                side_width.set(width);
                CHOSEN_WIDTHS.with(|widths| widths.borrow_mut().insert(key, width));
            }
        });
    }
    paned
}
