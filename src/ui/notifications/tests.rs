use std::cell::Cell;

use super::*;

/// A window like the main one: an overlay over an area named like the one below the toolbar. The window is never
/// shown, so revealers change at once instead of animating.
fn window() -> (gtk::Window, gtk::Overlay) {
    CENTER.with_borrow_mut(|center| *center = Center::default());
    let anchor = gtk::Box::new(gtk::Orientation::Vertical, 0);
    anchor.set_widget_name(ANCHOR_NAME);
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&anchor));
    let window = gtk::Window::new();
    window.set_child(Some(&overlay));
    install(&overlay);
    (window, overlay)
}

fn column() -> gtk::Box {
    CENTER.with_borrow(|center| center.column.clone()).expect("the stack is installed")
}

fn card_count() -> usize {
    card::children(column().upcast_ref()).len()
}

fn waiting() -> Vec<String> {
    CENTER.with_borrow(|center| center.waiting.iter().map(|(id, _)| id.clone()).collect())
}

fn labels(widget: &gtk::Widget) -> Vec<String> {
    let mut found = Vec::new();
    if let Ok(label) = widget.clone().downcast::<gtk::Label>() {
        found.push(label.label().to_string());
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        found.extend(labels(&next));
        child = next.next_sibling();
    }
    found
}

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

fn has_close_button(widget: &gtk::Widget) -> bool {
    if widget.downcast_ref::<gtk::Button>().is_some_and(|button| button.tooltip_text().as_deref() == Some("Close")) {
        return true;
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        if has_close_button(&next) {
            return true;
        }
        child = next.next_sibling();
    }
    false
}

#[gtk::test]
fn cards_are_added_at_the_bottom_in_order() {
    let (_window, _overlay) = window();
    show_in_window("first".into(), Notice::new(NoticeKind::Info, "First"));
    show_in_window("second".into(), Notice::new(NoticeKind::Success, "Second"));
    assert_eq!(card_count(), 2);
    let text = labels(column().upcast_ref());
    let first = text.iter().position(|label| label == "First").expect("the first card");
    let second = text.iter().position(|label| label == "Second").expect("the second card");
    assert!(first < second, "the newer card is below the older one");
}

#[gtk::test]
fn a_notification_with_the_same_id_replaces_the_card_in_place() {
    let (_window, _overlay) = window();
    show_in_window("download".into(), Notice::new(NoticeKind::Info, "Downloading").body("10%"));
    show_in_window("other".into(), Notice::new(NoticeKind::Info, "Other"));
    show_in_window("download".into(), Notice::new(NoticeKind::Info, "Downloading").body("60%"));
    assert_eq!(card_count(), 2);
    let text = labels(column().upcast_ref());
    assert!(text.contains(&"60%".to_owned()));
    assert!(!text.contains(&"10%".to_owned()));
    let replaced = text.iter().position(|label| label == "60%").expect("the replaced card");
    let other = text.iter().position(|label| label == "Other").expect("the other card");
    assert!(replaced < other, "the replaced card keeps its place");
}

#[gtk::test]
fn at_most_four_cards_are_shown_and_the_rest_wait_their_turn() {
    let (_window, _overlay) = window();
    for number in 1..=6 {
        show_in_window(format!("n{number}"), Notice::new(NoticeKind::Info, format!("Notice {number}")));
    }
    assert_eq!(card_count(), 4);
    assert_eq!(waiting(), ["n5", "n6"]);
    dismiss("n2");
    assert_eq!(card_count(), 4, "the next waiting notification takes the free place");
    assert_eq!(waiting(), ["n6"]);
    assert!(labels(column().upcast_ref()).contains(&"Notice 5".to_owned()));
    dismiss("n6");
    assert!(waiting().is_empty(), "a waiting notification can be closed before it shows");
}

#[gtk::test]
fn dismissing_takes_the_card_away_and_twice_is_harmless() {
    let (_window, _overlay) = window();
    show_in_window("a".into(), Notice::new(NoticeKind::Warning, "A"));
    show_in_window("b".into(), Notice::new(NoticeKind::Warning, "B"));
    dismiss("a");
    dismiss("a");
    dismiss("unknown");
    assert_eq!(card_count(), 1);
    assert_eq!(labels(column().upcast_ref()), ["B"]);
}

#[gtk::test]
fn notifications_shown_before_the_stack_is_installed_appear_with_it() {
    CENTER.with_borrow_mut(|center| *center = Center::default());
    show_in_window("early".into(), Notice::new(NoticeKind::Info, "Early"));
    show_in_window("early".into(), Notice::new(NoticeKind::Info, "Early, replaced"));
    let overlay = gtk::Overlay::new();
    let window = gtk::Window::new();
    window.set_child(Some(&overlay));
    install(&overlay);
    assert_eq!(card_count(), 1);
    assert_eq!(labels(column().upcast_ref()), ["Early, replaced"]);
}

#[gtk::test]
fn an_action_runs_and_closes_the_card_unless_it_keeps_it_open() {
    let (_window, _overlay) = window();
    let ran = Rc::new(Cell::new(0));
    let count = |ran: &Rc<Cell<i32>>| {
        let ran = ran.clone();
        move || ran.set(ran.get() + 1)
    };
    show_in_window(
        "ask".into(),
        Notice::new(NoticeKind::Info, "Ask")
            .action(NoticeAction::new("Stay", count(&ran)).keeps_open())
            .action(NoticeAction::new("Go", count(&ran))),
    );
    button(column().upcast_ref(), "Stay").expect("the stay button").emit_clicked();
    assert_eq!((ran.get(), card_count()), (1, 1));
    button(column().upcast_ref(), "Go").expect("the go button").emit_clicked();
    assert_eq!((ran.get(), card_count()), (2, 0));
}

#[gtk::test]
fn the_close_button_shows_only_on_closable_cards() {
    let close: Rc<dyn Fn()> = Rc::new(|| {});
    let closable = card::build(&Notice::new(NoticeKind::Info, "Closable"), close.clone());
    let fixed = card::build(&Notice::new(NoticeKind::Info, "Fixed").not_closable(), close);
    assert!(has_close_button(closable.root.upcast_ref()));
    assert!(!has_close_button(fixed.root.upcast_ref()));
}

#[gtk::test]
fn more_than_three_actions_are_left_out() {
    let mut notice = Notice::new(NoticeKind::Info, "Many");
    for number in 1..=5 {
        notice = notice.action(NoticeAction::new(format!("Action {number}"), || {}));
    }
    assert_eq!(notice.actions.len(), MAX_ACTIONS);
}

/// Builds a card with these actions in a window, so the buttons can be measured, and lays the actions out.
fn laid_out(actions: &[&str]) -> Option<bool> {
    let mut notice = Notice::new(NoticeKind::Info, "Choose");
    for label in actions {
        notice = notice.action(NoticeAction::new(*label, || {}));
    }
    let card = card::build(&notice, Rc::new(|| {}));
    let window = gtk::Window::new();
    window.set_child(Some(&card.root));
    card.lay_out_actions();
    card.actions_in_a_row()
}

#[gtk::test]
fn up_to_two_actions_that_fit_are_in_a_row_and_others_are_one_under_the_other() {
    assert_eq!(laid_out(&[]), None);
    assert_eq!(laid_out(&["Later"]), Some(true));
    assert_eq!(laid_out(&["Later", "Restart"]), Some(true));
    assert_eq!(laid_out(&["One", "Two", "Three"]), Some(false));
    let long = "An action with a label far too long to sit beside another one";
    assert_eq!(laid_out(&[long, "Cancel"]), Some(false));
}

#[gtk::test]
fn every_card_is_the_same_width() {
    let close: Rc<dyn Fn()> = Rc::new(|| {});
    let long_label = "An action with a label far too long to sit beside another one in a row";
    let cards = [
        card::build(&Notice::new(NoticeKind::Info, "Short"), close.clone()),
        card::build(
            &Notice::new(NoticeKind::Error, "A much longer title that has to wrap onto a second line of the card")
                .body("A body that goes on for some time ".repeat(8))
                .action(NoticeAction::new(long_label, || {})),
            close,
        ),
    ];
    let widths: Vec<i32> = cards
        .iter()
        .map(|card| {
            let window = gtk::Window::new();
            window.set_child(Some(&card.root));
            card.lay_out_actions();
            let margins = card.root.margin_start() + card.root.margin_end();
            card.root.measure(gtk::Orientation::Horizontal, -1).1 - margins
        })
        .collect();
    assert_eq!(widths[0], widths[1], "long text wraps instead of widening the card");
    assert_eq!(widths[0], card::CARD_WIDTH);
}
