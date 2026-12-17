//! The card that shows one notification in the main window.
//!
//! ```text
//! (i) Title                              [x]
//! ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━   the time left, or a solid grey line
//!
//! Body
//!
//!                         [Action 1] [Action 2]   up to two actions that fit, in a row
//! [               Action 1                  ]   otherwise one under the other
//! ```

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk::{self, prelude::*};

use super::{Notice, NoticeKind, NoticeProgress};

/// Every card is this wide, so the stack has a straight edge.
pub(super) const CARD_WIDTH: i32 = 360;
/// The card's border, which is drawn inside its width.
const BORDER: i32 = 1;
/// The width inside the border.
const CONTENT_WIDTH: i32 = CARD_WIDTH - 2 * BORDER;
/// The space inside the card, around its content.
const PADDING: i32 = 12;
/// The space between action buttons.
const ACTION_SPACING: i32 = 6;
/// A pause longer than this between two frames is a time the card was not on screen, and is not counted.
const LONGEST_FRAME_US: i64 = 250_000;
/// Above the Windows themes (700), which style every progress bar, and below the user's own styles (800).
const CSS_PRIORITY: u32 = 750;

/// A built card.
pub(super) struct Card {
    pub(super) root: gtk::Box,
    actions: Option<gtk::Box>,
}

impl Card {
    /// Puts up to two actions in a row at the right when their labels fit across the card, and otherwise one under
    /// the other, each as wide as the card. Call it once the card is in the window, so the labels can be measured.
    pub(super) fn lay_out_actions(&self) {
        let Some(actions) = &self.actions else {
            return;
        };
        let buttons: Vec<gtk::Widget> = children(actions.upcast_ref());
        let needed: i32 = buttons
            .iter()
            .map(|button| button.measure(gtk::Orientation::Horizontal, -1).1)
            .sum::<i32>()
            + ACTION_SPACING * (buttons.len() as i32 - 1).max(0);
        let in_a_row = buttons.len() <= 2 && needed <= CONTENT_WIDTH - 2 * PADDING;
        actions.set_orientation(if in_a_row { gtk::Orientation::Horizontal } else { gtk::Orientation::Vertical });
        actions.set_halign(if in_a_row { gtk::Align::End } else { gtk::Align::Fill });
        for button in buttons {
            button.set_hexpand(!in_a_row);
        }
    }

    /// Whether the actions are in a row, for tests.
    #[cfg(test)]
    pub(super) fn actions_in_a_row(&self) -> Option<bool> {
        self.actions.as_ref().map(|actions| actions.orientation() == gtk::Orientation::Horizontal)
    }
}

/// Builds the card for `notice`. `close` takes the card away: the close button, an action that closes and the end of
/// a transient card's time all call it.
pub(super) fn build(notice: &Notice, close: Rc<dyn Fn()>) -> Card {
    let root = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .width_request(CARD_WIDTH)
        .halign(gtk::Align::End)
        // Room for the shadow, which the revealers around the card would cut off; the bottom also parts the cards.
        .margin_start(10)
        .margin_end(6)
        .margin_top(2)
        .margin_bottom(8)
        .css_classes(["akh-notice", kind_class(notice.kind)])
        .accessible_role(gtk::AccessibleRole::Alert)
        .build();
    root.set_widget_name("akh-notice");
    // A wrapping label or a long button label asks for its whole text on one line. The clamp keeps every card at
    // the same width, so such text wraps inside the card instead of widening it.
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(
        &adw::Clamp::builder()
            .maximum_size(CONTENT_WIDTH)
            .tightening_threshold(CONTENT_WIDTH)
            .child(&content)
            .build(),
    );

    let header = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .margin_start(PADDING)
        .margin_end(if notice.closable { 6 } else { PADDING })
        .margin_top(if notice.closable { 6 } else { 10 })
        .margin_bottom(if notice.closable { 6 } else { 10 })
        .build();
    let icon = gtk::Image::builder()
        .icon_name(kind_icon(notice.kind))
        .valign(gtk::Align::Center)
        .css_classes(["akh-notice-icon"])
        .build();
    let title = gtk::Label::builder()
        .label(&notice.title)
        .xalign(0.0)
        .hexpand(true)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .valign(gtk::Align::Center)
        .css_classes(["akh-notice-title"])
        .build();
    header.append(&icon);
    header.append(&title);
    if notice.closable {
        let close_button = gtk::Button::builder()
            .icon_name("window-close-symbolic")
            .tooltip_text("Close")
            .valign(gtk::Align::Center)
            .css_classes(["flat", "circular", "akh-notice-close"])
            .build();
        let close = close.clone();
        close_button.connect_clicked(move |_| close());
        header.append(&close_button);
    }
    content.append(&header);
    content.append(&line(notice, &root, close.clone()));

    let has_actions = !notice.actions.is_empty();
    if let Some(body) = notice.body.as_deref().filter(|body| !body.is_empty()) {
        let label = gtk::Label::builder()
            .label(body)
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .margin_start(PADDING)
            .margin_end(PADDING)
            .margin_top(10)
            .margin_bottom(if has_actions { 0 } else { PADDING })
            .css_classes(["akh-notice-body"])
            .build();
        content.append(&label);
    }
    if let Some(progress) = notice.progress {
        content.append(&progress_bar(progress, has_actions));
    }

    let actions = has_actions.then(|| {
        let actions = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(ACTION_SPACING)
            .halign(gtk::Align::End)
            .margin_start(PADDING)
            .margin_end(PADDING)
            .margin_top(PADDING)
            .margin_bottom(PADDING)
            .build();
        for action in &notice.actions {
            let button = gtk::Button::with_label(&action.label);
            if let Some(label) = button.child().and_downcast::<gtk::Label>() {
                // A label too long for the card wraps inside its button.
                label.set_wrap(true);
                label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                label.set_justify(gtk::Justification::Center);
            }
            if action.suggested {
                button.add_css_class("suggested-action");
            }
            let (on_activate, closes, close) = (action.on_activate.clone(), action.closes, close.clone());
            button.connect_clicked(move |_| {
                on_activate();
                if closes {
                    close();
                }
            });
            actions.append(&button);
        }
        content.append(&actions);
        actions
    });
    if notice.body.as_deref().is_none_or(str::is_empty) && !has_actions {
        // With nothing under the line, the card ends at the line, which looks cut off; leave a little room.
        content.last_child().inspect(|line| line.set_margin_bottom(6));
    }
    Card { root, actions }
}

/// The progress bar under a card's text. A pulsing bar moves once every [`PULSE_US`] for as long as the card is shown.
fn progress_bar(progress: NoticeProgress, has_actions: bool) -> gtk::ProgressBar {
    let bar = gtk::ProgressBar::builder()
        .css_classes(["akh-notice-progress"])
        .margin_start(PADDING)
        .margin_end(PADDING)
        .margin_top(10)
        .margin_bottom(if has_actions { 0 } else { PADDING })
        .build();
    match progress {
        NoticeProgress::Fraction(fraction) => bar.set_fraction(fraction.clamp(0.0, 1.0)),
        NoticeProgress::Pulsing => {
            let last_pulse: Cell<Option<i64>> = Cell::new(None);
            bar.add_tick_callback(move |bar, clock| {
                let now = clock.frame_time();
                if last_pulse.get().is_none_or(|last| now - last >= PULSE_US) {
                    bar.pulse();
                    last_pulse.set(Some(now));
                }
                gtk::glib::ControlFlow::Continue
            });
        }
    }
    bar
}

/// The time between the steps of a pulsing progress bar, in microseconds.
const PULSE_US: i64 = 120_000;

/// The line under the title: the time left for a transient card, which shrinks to the left, and a solid grey line
/// otherwise. The time stops while the pointer is over the card.
fn line(notice: &Notice, card: &gtk::Box, close: Rc<dyn Fn()>) -> gtk::ProgressBar {
    let line = gtk::ProgressBar::builder().css_classes(["akh-notice-line"]).build();
    let Some(duration) = notice.duration else {
        line.add_css_class("permanent");
        line.set_fraction(0.0);
        return line;
    };
    line.set_fraction(1.0);
    let total_us = (duration.as_micros() as f64).max(1.0);
    let hovered = Rc::new(Cell::new(false));
    let motion = gtk::EventControllerMotion::new();
    motion.connect_enter({
        let hovered = hovered.clone();
        move |_, _, _| hovered.set(true)
    });
    motion.connect_leave({
        let hovered = hovered.clone();
        move |_| hovered.set(false)
    });
    card.add_controller(motion);
    let elapsed_us = Cell::new(0.0_f64);
    let last_frame: Cell<Option<i64>> = Cell::new(None);
    line.add_tick_callback(move |line, clock| {
        let now = clock.frame_time();
        if let Some(previous) = last_frame.replace(Some(now)) {
            let step = now - previous;
            if !hovered.get() && step > 0 && step <= LONGEST_FRAME_US {
                elapsed_us.set(elapsed_us.get() + step as f64);
            }
        }
        let left = (1.0 - elapsed_us.get() / total_us).clamp(0.0, 1.0);
        line.set_fraction(left);
        if left <= 0.0 {
            close();
            return gtk::glib::ControlFlow::Break;
        }
        gtk::glib::ControlFlow::Continue
    });
    line
}

fn kind_class(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::Info => "info",
        NoticeKind::Success => "success",
        NoticeKind::Warning => "warning",
        NoticeKind::Error => "error",
    }
}

fn kind_icon(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::Info => "dialog-information-symbolic",
        NoticeKind::Success => "object-select-symbolic",
        NoticeKind::Warning => "dialog-warning-symbolic",
        NoticeKind::Error => "dialog-error-symbolic",
    }
}

pub(super) fn children(widget: &gtk::Widget) -> Vec<gtk::Widget> {
    let mut children = Vec::new();
    let mut child = widget.first_child();
    while let Some(next) = child {
        child = next.next_sibling();
        children.push(next);
    }
    children
}

/// The cards are solid: the theme's card colour is see-through in the dark theme. The line is drawn flat and thin
/// under every theme.
pub(super) fn install_css(display: &gtk::gdk::Display) {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(
        "
        .akh-notice {
            background-color: @popover_bg_color;
            color: @popover_fg_color;
            border-radius: 10px;
            border: 1px solid alpha(currentColor, 0.12); /* BORDER */
            box-shadow: 0 1px 3px alpha(black, 0.16), 0 4px 10px alpha(black, 0.10);
        }
        .akh-notice .akh-notice-title { font-weight: 700; }
        .akh-notice button.akh-notice-close { min-width: 24px; min-height: 24px; padding: 0; }
        .akh-notice.info .akh-notice-icon { color: @accent_color; }
        .akh-notice.success .akh-notice-icon { color: @success_color; }
        .akh-notice.warning .akh-notice-icon { color: @warning_color; }
        .akh-notice.error .akh-notice-icon { color: @error_color; }
        progressbar.akh-notice-line > trough {
            min-height: 3px;
            min-width: 0;
            border: none;
            border-radius: 0;
            box-shadow: none;
            background-image: none;
            background-color: alpha(currentColor, 0.15);
        }
        progressbar.akh-notice-line > trough > progress {
            min-height: 3px;
            border: none;
            border-radius: 0;
            box-shadow: none;
            background-image: none;
            background-color: @accent_bg_color;
        }
        .akh-notice.success progressbar.akh-notice-line > trough > progress { background-color: @success_color; }
        .akh-notice.warning progressbar.akh-notice-line > trough > progress { background-color: @warning_color; }
        .akh-notice.error progressbar.akh-notice-line > trough > progress { background-color: @error_color; }
        progressbar.akh-notice-progress > trough {
            min-height: 6px;
            min-width: 0;
            border: none;
            border-radius: 3px;
            box-shadow: none;
            background-image: none;
            background-color: alpha(currentColor, 0.15);
        }
        progressbar.akh-notice-progress > trough > progress {
            min-height: 6px;
            border: none;
            border-radius: 3px;
            box-shadow: none;
            background-image: none;
            background-color: @accent_bg_color;
        }
        ",
    );
    gtk::style_context_add_provider_for_display(display, &provider, CSS_PRIORITY);
}
