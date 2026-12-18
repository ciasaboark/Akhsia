//! The card that asks the user, once, whether analytics may be sent.
//!
//! A few seconds after the program starts, the card slides up from the bottom right corner of the main window. The
//! user answers with one of its two buttons. Closing it with the close button is not an answer: the card goes
//! away, and comes again at the next start.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use relm4::gtk::{self, glib, prelude::*};

/// The shortest time to wait after the start before showing the card, in milliseconds.
const MIN_DELAY_MS: i32 = 3_000;
/// The longest time to wait after the start before showing the card, in milliseconds.
const MAX_DELAY_MS: i32 = 6_000;
/// How long to wait before looking again whether the window is on the screen, when it was not.
const RETRY: Duration = Duration::from_secs(2);
/// How long the card takes to slide in and out.
const SLIDE_MS: u32 = 350;

/// What the card says: the question, the reassurance and what the user can do about it, each a paragraph of its own.
const BODY: [&str; 3] = [
    "Is it OK if Akhsia sends anonymous crash reports and usage statistics to help improve the app?",
    "Nothing in your reports, queries or connections is ever included, and nothing identifies you.",
    "You can turn this off at any time in Preferences > Analytics.",
];

/// Shows the card over `overlay` after a random while, once `window` is on the screen. `on_answer` is told whether
/// the user allowed analytics, and only if they answered.
pub(crate) fn show_later(
    window: &gtk::ApplicationWindow,
    overlay: &gtk::Overlay,
    on_answer: impl Fn(bool) + 'static,
) {
    let window = window.clone();
    let overlay = overlay.clone();
    let on_answer: Rc<dyn Fn(bool)> = Rc::new(on_answer);
    let delay = u32::try_from(glib::random_int_range(MIN_DELAY_MS, MAX_DELAY_MS + 1)).unwrap_or(5_000);
    glib::timeout_add_local_once(Duration::from_millis(u64::from(delay)), move || {
        show_when_visible(window, overlay, on_answer);
    });
}

/// Shows the card as soon as the window is on the screen, as it is not when the program started in the tray.
fn show_when_visible(window: gtk::ApplicationWindow, overlay: gtk::Overlay, on_answer: Rc<dyn Fn(bool)>) {
    if window.is_visible() && window.is_mapped() {
        add_card(&overlay, on_answer);
    } else {
        glib::timeout_add_local_once(RETRY, move || show_when_visible(window, overlay, on_answer));
    }
}

/// Makes the card a solid colour. The plain `card` style is see-through in the dark theme, which lets what is behind
/// the card show through the text.
fn install_css(display: &gtk::gdk::Display) {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(".analytics-prompt { background-color: @popover_bg_color; color: @popover_fg_color; }");
    gtk::style_context_add_provider_for_display(display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
}

/// Puts the card on the overlay and slides it in.
fn add_card(overlay: &gtk::Overlay, on_answer: Rc<dyn Fn(bool)>) {
    static CSS: std::sync::Once = std::sync::Once::new();
    CSS.call_once(|| install_css(&overlay.display()));
    let revealer = build_card(on_answer);
    overlay.add_overlay(&revealer);
    let slide_in = revealer.clone();
    glib::idle_add_local_once(move || slide_in.set_reveal_child(true));
}

/// Builds the card, inside a revealer that slides it up from the bottom. The revealer takes itself off its parent
/// once the card has slid away.
fn build_card(on_answer: Rc<dyn Fn(bool)>) -> gtk::Revealer {
    let revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideUp)
        .transition_duration(SLIDE_MS)
        .halign(gtk::Align::End)
        .valign(gtk::Align::End)
        .build();

    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .width_request(400)
        .margin_end(16)
        .margin_bottom(16)
        .css_classes(["card", "analytics-prompt"])
        .build();
    card.set_widget_name("analytics-prompt");

    let header = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).margin_top(8).margin_start(12).margin_end(8).build();
    let title = gtk::Label::builder().label("Analytics").xalign(0.0).hexpand(true).css_classes(["heading"]).build();
    let close = gtk::Button::builder()
        .icon_name("window-close-symbolic")
        .tooltip_text("Close")
        .css_classes(["flat", "circular"])
        .build();
    header.append(&title);
    header.append(&close);
    card.append(&header);
    card.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .margin_start(12)
        .margin_end(12)
        .margin_top(4)
        .build();
    for text in BODY {
        body.append(&gtk::Label::builder().label(text).wrap(true).xalign(0.0).max_width_chars(52).build());
    }
    card.append(&body);

    let buttons = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .margin_start(12)
        .margin_end(12)
        .margin_bottom(12)
        .margin_top(4)
        .build();
    let keep = gtk::Button::with_label("Keep analytics disabled");
    let enable = gtk::Button::builder().label("Enable analytics").css_classes(["suggested-action"]).build();
    buttons.append(&keep);
    buttons.append(&enable);
    card.append(&buttons);
    revealer.set_child(Some(&card));

    // Whatever closes the card, it is answered at most once.
    let done = Rc::new(Cell::new(false));
    let leave = {
        let revealer = revealer.clone();
        let done = done.clone();
        Rc::new(move |answer: Option<bool>, on_answer: &Rc<dyn Fn(bool)>| {
            if done.replace(true) {
                return;
            }
            if let Some(allowed) = answer {
                on_answer(allowed);
            }
            revealer.set_reveal_child(false);
            let revealer = revealer.clone();
            glib::timeout_add_local_once(Duration::from_millis(u64::from(SLIDE_MS) + 50), move || {
                if let Some(overlay) = revealer.parent().and_downcast::<gtk::Overlay>() {
                    overlay.remove_overlay(&revealer);
                }
            });
        })
    };
    {
        let (leave, on_answer) = (leave.clone(), on_answer.clone());
        keep.connect_clicked(move |_| leave(Some(false), &on_answer));
    }
    {
        let (leave, on_answer) = (leave.clone(), on_answer.clone());
        enable.connect_clicked(move |_| leave(Some(true), &on_answer));
    }
    close.connect_clicked(move |_| leave(None, &on_answer));
    revealer
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Finds the button with this label below a widget.
    fn button(widget: &gtk::Widget, label: &str) -> Option<gtk::Button> {
        if let Ok(found) = widget.clone().downcast::<gtk::Button>() {
            if found.label().as_deref() == Some(label) {
                return Some(found);
            }
        }
        let mut child = widget.first_child();
        while let Some(next) = child {
            if let Some(found) = button(&next, label) {
                return Some(found);
            }
            child = next.next_sibling();
        }
        None
    }

    /// Finds the button with this tooltip below a widget.
    fn close_button(widget: &gtk::Widget) -> Option<gtk::Button> {
        if let Ok(found) = widget.clone().downcast::<gtk::Button>() {
            if found.tooltip_text().as_deref() == Some("Close") {
                return Some(found);
            }
        }
        let mut child = widget.first_child();
        while let Some(next) = child {
            if let Some(found) = close_button(&next) {
                return Some(found);
            }
            child = next.next_sibling();
        }
        None
    }

    fn answers() -> (Rc<RefCell<Vec<bool>>>, Rc<dyn Fn(bool)>) {
        let asked: Rc<RefCell<Vec<bool>>> = Rc::default();
        let on_answer: Rc<dyn Fn(bool)> = {
            let asked = asked.clone();
            Rc::new(move |allowed| asked.borrow_mut().push(allowed))
        };
        (asked, on_answer)
    }

    #[gtk::test]
    fn the_buttons_answer_and_the_close_button_does_not() {
        let (asked, on_answer) = answers();
        let card = build_card(on_answer.clone());
        close_button(card.upcast_ref()).expect("a close button").emit_clicked();
        assert!(asked.borrow().is_empty(), "closing the card is no answer");

        let card = build_card(on_answer.clone());
        button(card.upcast_ref(), "Enable analytics").expect("the enable button").emit_clicked();
        assert_eq!(*asked.borrow(), vec![true]);

        let card = build_card(on_answer);
        let keep = button(card.upcast_ref(), "Keep analytics disabled").expect("the keep button");
        keep.emit_clicked();
        keep.emit_clicked();
        assert_eq!(*asked.borrow(), vec![true, false], "a card answers once");
    }

    #[gtk::test]
    fn the_card_asks_reassures_and_says_how_to_change_it_in_three_paragraphs() {
        assert_eq!(
            BODY,
            [
                "Is it OK if Akhsia sends anonymous crash reports and usage statistics to help improve the app?",
                "Nothing in your reports, queries or connections is ever included, and nothing identifies you.",
                "You can turn this off at any time in Preferences > Analytics.",
            ]
        );
        assert!(BODY.iter().all(|text| !text.contains("such as") && !text.contains('\n')));
    }
}
