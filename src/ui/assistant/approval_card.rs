//! The card that asks the user to approve one call, and afterwards says what they answered.

use std::rc::Rc;

use adw::prelude::*;
use akhsia_ai::agent::{ChangeKind, ChangeLine, Detail, Preview, Span};
use relm4::gtk;
use relm4::gtk::gdk;
use relm4::gtk::glib;
use relm4::gtk::glib::markup_escape_text;
use relm4::gtk::pango;

use super::diff::{DiffLine, full_diff, line_diff};
use crate::assistant::session::Reply;
use crate::assistant::transcript::ApprovalState;

/// The most changes listed on a card; the rest are in the full view.
const MAX_CHANGE_LINES: usize = 10;
/// How many lines of a longer diff a card always has room for, and about how tall one is.
const DIFF_LINES: usize = 6;
const DIFF_LINE_HEIGHT: i32 = 19;
/// About how many characters fit across the sidebar, to guess how many lines a text wraps to.
const CHARS_PER_LINE: usize = 40;

pub(super) fn label(text: &str) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).wrap(true).wrap_mode(pango::WrapMode::WordChar).selectable(true).build();
    keep_unselected(&label);
    label
}

/// GTK selects all of a label that is given the focus, as happens when the button that had it goes away. The label
/// keeps the focus, which copying needs, but not that selection.
pub(super) fn keep_unselected(label: &gtk::Label) {
    label.connect_has_focus_notify(|label| {
        if !label.has_focus() {
            return;
        }
        let label = label.downgrade();
        glib::idle_add_local_once(move || {
            let Some(label) = label.upgrade() else { return };
            let all = i32::try_from(label.text().chars().count()).unwrap_or(i32::MAX);
            if label.selection_bounds().is_some_and(|(start, end)| start.min(end) == 0 && start.max(end) == all) {
                label.select_region(0, 0);
            }
        });
    });
}

fn description(spans: &[Span]) -> gtk::Label {
    let markup: String = spans
        .iter()
        .map(|span| match span {
            Span::Text(text) => markup_escape_text(text).to_string(),
            Span::Name(name) => format!("<b>{}</b>", markup_escape_text(name)),
        })
        .collect();
    let label = label("");
    label.set_markup(&markup);
    label
}

/// About how many lines the diff takes up in the sidebar.
fn wrapped_lines(lines: &[DiffLine]) -> usize {
    lines
        .iter()
        .map(|line| match line {
            DiffLine::Same(text) | DiffLine::Removed(text) | DiffLine::Added(text) => (text.chars().count() + 2).div_ceil(CHARS_PER_LINE).max(1),
            DiffLine::Skipped(_) => 1,
        })
        .sum()
}

/// A diff on a card shows what changed, in a few lines that scroll. In full, it shows every line and does not scroll
/// by itself.
fn diff(title: &str, old: &str, new: &str, full: bool) -> gtk::Box {
    let column = gtk::Box::new(gtk::Orientation::Vertical, 2);
    if !title.is_empty() {
        let caption = label(title);
        caption.add_css_class("caption-heading");
        column.append(&caption);
    }
    let shown = if full { full_diff(old, new) } else { line_diff(old, new) };
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 0);
    for line in &shown {
        let (marker, text, class) = match line {
            DiffLine::Same(text) => (" ", text.as_str(), "same"),
            DiffLine::Removed(text) => ("−", text.as_str(), "removed"),
            DiffLine::Added(text) => ("+", text.as_str(), "added"),
            DiffLine::Skipped(_) => (" ", "", "skipped"),
        };
        let text = match line {
            DiffLine::Skipped(count) => format!("  … {count} unchanged lines"),
            _ => format!("{marker} {text}"),
        };
        let row = label(&text);
        row.add_css_class("ai-diff-line");
        row.add_css_class(class);
        lines.append(&row);
    }
    if full {
        lines.add_css_class("ai-code");
        column.append(&lines);
        return column;
    }
    // Wrapped lines are not counted in the height a scrolled window asks for, so the room is set aside.
    let room = i32::try_from(wrapped_lines(&shown).min(DIFF_LINES)).unwrap_or(0) * DIFF_LINE_HEIGHT;
    let scrolled = gtk::ScrolledWindow::builder()
        .child(&lines)
        .propagate_natural_height(true)
        .min_content_height(room)
        .max_content_height(280)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .css_classes(["ai-code"])
        .build();
    column.append(&scrolled);
    column
}

/// A value as it reads in a change row, where nothing at all still has to be seen.
fn or_empty(value: &str) -> gtk::glib::GString {
    markup_escape_text(if value.is_empty() { "(empty)" } else { value })
}

/// The value being replaced.
fn struck(value: &str) -> String {
    if value.is_empty() { or_empty(value).to_string() } else { format!("<s>{}</s>", or_empty(value)) }
}

fn change_row(change: &ChangeLine) -> gtk::Box {
    let (icon, class, spoken) = match change.kind {
        ChangeKind::Add => ("list-add-symbolic", "add", "Added"),
        ChangeKind::Delete => ("list-remove-symbolic", "delete", "Deleted"),
        ChangeKind::Modify => ("document-edit-symbolic", "modify", "Changed"),
    };
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let mark = gtk::Image::builder().icon_name(icon).pixel_size(10).valign(gtk::Align::Start).tooltip_text(spoken).build();
    mark.add_css_class("ai-mark");
    mark.add_css_class(class);
    mark.update_property(&[gtk::accessible::Property::Label(spoken)]);
    row.append(&mark);
    let mut text = markup_escape_text(&change.what).to_string();
    match (&change.old, &change.new) {
        (Some(old), Some(new)) => text.push_str(&format!(": {} → <b>{}</b>", struck(old), or_empty(new))),
        (Some(old), None) => text.push_str(&format!(": {}", markup_escape_text(old))),
        (None, Some(new)) => text.push_str(&format!(": {}", markup_escape_text(new))),
        (None, None) => {}
    }
    let words = label("");
    words.set_markup(&text);
    words.set_hexpand(true);
    row.append(&words);
    row
}

fn changes(lines: &[ChangeLine], most: usize) -> gtk::Box {
    // Deletions come first, so that they cannot be missed below a long list.
    let mut ordered: Vec<&ChangeLine> = lines.iter().collect();
    ordered.sort_by_key(|line| line.kind);
    let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
    if ordered.len() > 5 {
        let count = |kind| ordered.iter().filter(|line| line.kind == kind).count();
        let summary = label(&format!(
            "{} deleted, {} added, {} changed",
            count(ChangeKind::Delete),
            count(ChangeKind::Add),
            count(ChangeKind::Modify)
        ));
        summary.add_css_class("caption-heading");
        column.append(&summary);
    }
    for line in ordered.iter().take(most) {
        column.append(&change_row(line));
    }
    if ordered.len() > most {
        column.append(&label(&format!("… and {} more", ordered.len() - most)));
    }
    column
}

fn facts(facts: &[(String, String)]) -> gtk::Grid {
    let grid = gtk::Grid::builder().column_spacing(12).row_spacing(2).build();
    for (row, (name, value)) in (0..).zip(facts) {
        let name = label(name);
        name.add_css_class("dim-label");
        name.set_valign(gtk::Align::Start);
        grid.attach(&name, 0, row, 1, 1);
        let value = label(value);
        value.set_hexpand(true);
        grid.attach(&value, 1, row, 1, 1);
    }
    grid
}

/// The openings of lines in a warning that are set apart, so that what is sent and what is not can be told apart.
const LEAD_INS: [&str; 2] = ["Sent to the AI provider:", "Not sent:"];

/// A warning as markup, with its lines spaced and their openings in bold.
fn warning_markup(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| match LEAD_INS.iter().find_map(|lead| line.strip_prefix(lead).map(|rest| (lead, rest))) {
            Some((lead, rest)) => format!("<b>{lead}</b>{}", markup_escape_text(rest)),
            None => markup_escape_text(line).to_string(),
        })
        .collect();
    lines.join("\n\n")
}

fn warning(text: &str) -> gtk::Box {
    let row = gtk::Box::builder().spacing(8).css_classes(["ai-warning"]).build();
    row.append(&gtk::Image::builder().icon_name("dialog-warning-symbolic").valign(gtk::Align::Start).build());
    let words = label("");
    words.set_markup(&warning_markup(text));
    words.set_hexpand(true);
    row.append(&words);
    row
}

/// What a pending request offers besides allowing or denying the one call.
#[derive(Clone)]
pub(super) enum Extra {
    Nothing,
    /// A box for letting calls like it through for a while. `ticked` is how it starts out, and `changed` is told when
    /// the user ticks or unticks it.
    Remember { label: String, minutes: u64, covers: String, ticked: bool, changed: Rc<dyn Fn(bool)> },
    /// A second way of allowing the creation of a report, which allows edits of it too.
    NewReport { covers: String },
}

type Decide = Rc<dyn Fn(Reply)>;

/// The box of an offer, telling of what the user does with it.
fn remember_box(extra: &Extra) -> Option<(gtk::CheckButton, gtk::Label)> {
    let Extra::Remember { label, minutes, covers, ticked, changed } = extra else { return None };
    let tick = gtk::CheckButton::builder().label(label).tooltip_text(format!("Lasts {minutes} minutes")).active(*ticked).build();
    let changed = changed.clone();
    tick.connect_toggled(move |tick| changed(tick.is_active()));
    Some((tick, caption(covers)))
}

fn caption(text: &str) -> gtk::Label {
    let caption = label(text);
    caption.add_css_class("caption");
    caption.add_css_class("dim-label");
    caption
}

/// The answer that allowing gives, going by the box if there is one.
fn allowing(tick: Option<&gtk::CheckButton>) -> Reply {
    if tick.is_some_and(|tick| tick.is_active()) { Reply::AllowAndRemember } else { Reply::Allow }
}

/// What all of a request is shown from.
#[derive(Clone)]
struct Request {
    preview: Preview,
    pending: bool,
    extra: Extra,
    decide: Decide,
    /// The box on the card, which the one in the full view goes along with.
    tick: Option<gtk::CheckButton>,
}

/// A button that reads as a link, for seeing all of what a card shows only part of.
fn link(text: &str, request: &Request) -> gtk::Button {
    let button = gtk::Button::builder().label(text).halign(gtk::Align::Start).css_classes(["flat", "ai-link"]).build();
    let request = request.clone();
    button.connect_clicked(move |button| {
        let dialog = full_view(&request.preview, request.pending, &request.extra, request.decide.clone(), request.tick.as_ref());
        dialog.set_transient_for(button.root().and_downcast_ref::<gtk::Window>());
        // A card that is replaced, because the request was answered or expired, takes its dialog with it.
        let open = dialog.downgrade();
        button.connect_unrealize(move |_| {
            if let Some(dialog) = open.upgrade() {
                dialog.close();
            }
        });
        dialog.present();
    });
    button
}

/// The whole of a request in a window of its own. While it is pending it can be answered there; closing the window
/// leaves it pending.
pub(super) fn full_view(preview: &Preview, pending: bool, extra: &Extra, decide: Decide, card_tick: Option<&gtk::CheckButton>) -> adw::Window {
    let window = adw::Window::builder().modal(true).title(&preview.title).default_width(900).default_height(680).build();
    let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_top(16).margin_bottom(16).margin_start(16).margin_end(16).build();
    content.append(&description(&preview.description));
    for text in &preview.warnings {
        content.append(&warning(text));
    }
    for detail in &preview.details {
        match detail {
            Detail::Diff { label, old, new } => content.append(&diff(label, old, new, true)),
            Detail::Changes(lines) => content.append(&changes(lines, lines.len())),
            Detail::Facts(list) => content.append(&facts(list)),
            Detail::Sent(list) => {
                let heading = label("Values sent to the AI provider");
                heading.add_css_class("heading");
                content.append(&heading);
                content.append(&facts(list));
            }
        }
    }
    let scrolled = gtk::ScrolledWindow::builder().child(&content).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
    let buttons = gtk::Box::builder().spacing(8).margin_top(10).margin_bottom(10).margin_start(16).margin_end(16).build();
    let close = gtk::Button::with_label("Close");
    close.set_hexpand(true);
    close.set_halign(gtk::Align::Start);
    close.connect_clicked({
        let window = window.downgrade();
        move |_| {
            if let Some(window) = window.upgrade() {
                window.close();
            }
        }
    });
    buttons.append(&close);
    let offered = remember_box(extra).filter(|_| pending);
    if let (Some((tick, _)), Some(card)) = (&offered, card_tick) {
        card.bind_property("active", tick, "active").bidirectional().sync_create().build();
    }
    if pending {
        let tick = offered.as_ref().map(|(tick, _)| tick.clone());
        let mut answers = vec![(gtk::Button::with_label("Deny"), None)];
        if matches!(extra, Extra::NewReport { .. }) {
            answers.push((gtk::Button::with_label(NEW_REPORT), Some(Some(Reply::AllowAndRemember))));
        }
        answers.push((approve_button(preview), Some(None)));
        for (button, answer) in answers {
            let (decide, window, tick) = (decide.clone(), window.downgrade(), tick.clone());
            button.connect_clicked(move |_| {
                // Read before the window and its box go away.
                let reply = match answer {
                    None => Reply::Deny,
                    Some(fixed) => fixed.unwrap_or_else(|| allowing(tick.as_ref())),
                };
                if let Some(window) = window.upgrade() {
                    window.close();
                }
                decide(reply);
            });
            buttons.append(&button);
        }
    }
    let bottom = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let chosen = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).margin_top(10).margin_start(16).margin_end(16).build();
    match (&offered, extra) {
        (Some((tick, covers)), _) => {
            chosen.append(tick);
            chosen.append(covers);
            bottom.append(&chosen);
        }
        (None, Extra::NewReport { covers }) if pending => {
            chosen.append(&caption(covers));
            bottom.append(&chosen);
        }
        _ => {}
    }
    bottom.append(&buttons);
    let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
    column.append(&adw::HeaderBar::new());
    column.append(&scrolled);
    column.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    column.append(&bottom);
    window.set_content(Some(&column));
    // The safe button has the focus, so that a key pressed by habit approves nothing.
    GtkWindowExt::set_focus(&window, Some(&close));
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed({
        let window = window.downgrade();
        move |_, key, _, _| match window.upgrade() {
            Some(window) if key == gdk::Key::Escape => {
                window.close();
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });
    window.add_controller(keys);
    window
}

fn approve_button(preview: &Preview) -> gtk::Button {
    gtk::Button::builder()
        .label(&preview.approve_label)
        .css_classes([if preview.destructive { "destructive-action" } else { "suggested-action" }])
        .build()
}

const NEW_REPORT: &str = "Create and Allow Edits";

/// The style and the words for how a request was answered. None while it waits.
pub(super) fn verdict(state: &ApprovalState) -> (Option<&'static str>, Option<String>) {
    match state {
        ApprovalState::Pending => (None, None),
        ApprovalState::Approved => (Some("approved"), Some("Approved by user".to_owned())),
        ApprovalState::AutoApproved(gate) => (Some("approved"), Some(format!("Auto-approved ({gate})"))),
        ApprovalState::ApprovedButFailed => (Some("failed"), Some("Approved, but failed".to_owned())),
        ApprovalState::Denied => (Some("denied"), Some("Denied by user".to_owned())),
        ApprovalState::Expired => (Some("expired"), Some("Expired".to_owned())),
        ApprovalState::Cancelled => (Some("expired"), Some("Cancelled".to_owned())),
        ApprovalState::Superseded => (Some("expired"), Some("Cancelled by your message".to_owned())),
        ApprovalState::Reverted => (Some("expired"), Some("Reverted".to_owned())),
    }
}

/// Builds the card for `preview` in `state`. `decide` is called with the user's answer.
pub(super) fn build(preview: &Preview, state: &ApprovalState, extra: &Extra, decide: Decide) -> gtk::Box {
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).css_classes(["card", "ai-approval"]).build();
    let (class, verdict) = verdict(state);
    if let Some(class) = class {
        card.add_css_class(class);
    }
    let title = label(&preview.title);
    title.add_css_class("heading");
    card.append(&title);
    card.append(&description(&preview.description));
    let pending = *state == ApprovalState::Pending;
    let offered = remember_box(extra).filter(|_| pending);
    let request = Request {
        preview: preview.clone(),
        pending,
        extra: if pending { extra.clone() } else { Extra::Nothing },
        decide: decide.clone(),
        tick: offered.as_ref().map(|(tick, _)| tick.clone()),
    };
    for detail in &preview.details {
        match detail {
            Detail::Diff { label, old, new } => {
                card.append(&diff(label, old, new, false));
                card.append(&link("View full diff", &request));
            }
            Detail::Changes(lines) => {
                card.append(&changes(lines, MAX_CHANGE_LINES));
                if lines.len() > MAX_CHANGE_LINES {
                    card.append(&link(&format!("View all {} changes", lines.len()), &request));
                }
            }
            Detail::Facts(list) => card.append(&facts(list)),
            Detail::Sent(_) => {}
        }
    }
    for text in &preview.warnings {
        card.append(&warning(text));
    }
    if preview.details.iter().any(|detail| matches!(detail, Detail::Sent(_))) {
        card.append(&link("Show sent values", &request));
    }
    match verdict {
        Some(verdict) => {
            let verdict = label(&verdict);
            verdict.add_css_class("caption-heading");
            card.append(&verdict);
        }
        None => match offered {
            Some((tick, covers)) => {
                card.append(&tick);
                card.append(&covers);
                // Apart from each other, with the box above them.
                let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let deny = gtk::Button::with_label("Deny");
                deny.connect_clicked({
                    let decide = decide.clone();
                    move |_| decide(Reply::Deny)
                });
                let approve = approve_button(preview);
                approve.set_hexpand(true);
                approve.set_halign(gtk::Align::End);
                approve.connect_clicked(move |_| decide(allowing(Some(&tick))));
                buttons.append(&deny);
                buttons.append(&approve);
                card.append(&buttons);
            }
            None => {
                if let Extra::NewReport { covers } = extra {
                    card.append(&caption(covers));
                }
                let buttons = gtk::FlowBox::builder()
                    .selection_mode(gtk::SelectionMode::None)
                    .max_children_per_line(3)
                    .column_spacing(8)
                    .row_spacing(8)
                    .halign(gtk::Align::End)
                    .build();
                let mut answers = vec![(gtk::Button::with_label("Deny"), Reply::Deny)];
                if matches!(extra, Extra::NewReport { .. }) {
                    answers.push((gtk::Button::with_label(NEW_REPORT), Reply::AllowAndRemember));
                }
                answers.push((approve_button(preview), Reply::Allow));
                for (button, reply) in answers {
                    let decide = decide.clone();
                    button.connect_clicked(move |_| decide(reply));
                    buttons.append(&button);
                }
                // No button takes the focus, so that a key pressed while typing approves nothing.
                card.append(&buttons);
            }
        },
    }
    card
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_sent_and_what_is_not_stand_apart() {
        assert_eq!(warning_markup("Sent to the AI provider: <a>.\nNot sent: b."), "<b>Sent to the AI provider:</b> &lt;a&gt;.\n\n<b>Not sent:</b> b.");
    }

    #[test]
    fn long_lines_count_as_the_lines_they_wrap_to() {
        let short = line_diff("", "a");
        assert_eq!(wrapped_lines(&short), 1);
        assert!(wrapped_lines(&line_diff("", &"x".repeat(400))) >= DIFF_LINES);
    }

    fn find<T: IsA<gtk::Widget>>(widget: &gtk::Widget, wanted: &dyn Fn(&T) -> bool) -> Option<T> {
        if let Some(found) = widget.downcast_ref::<T>().filter(|found| wanted(found)) {
            return Some(found.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            if let Some(found) = find(&widget, wanted) {
                return Some(found);
            }
            child = widget.next_sibling();
        }
        None
    }

    fn preview() -> Preview {
        Preview {
            title: "Allow query edit?".into(),
            description: Vec::new(),
            details: vec![Detail::Diff { label: "SQL".into(), old: "select 1".into(), new: "select 2".into() }],
            warnings: Vec::new(),
            approve_label: "Allow Query Edit".into(),
            destructive: false,
        }
    }

    #[gtk::test]
    fn the_full_view_answers_the_request_or_leaves_it_pending() {
        adw::init().unwrap();
        let answers = Rc::new(std::cell::RefCell::new(Vec::new()));
        let decide: Decide = {
            let answers = answers.clone();
            Rc::new(move |answer| answers.borrow_mut().push(answer))
        };
        let button = |window: &adw::Window, text: &str| find::<gtk::Button>(window.upcast_ref(), &|button| button.label().is_some_and(|label| label == text));
        let window = full_view(&preview(), true, &Extra::Nothing, decide.clone(), None);
        button(&window, "Close").unwrap().emit_clicked();
        assert!(answers.borrow().is_empty());
        let window = full_view(&preview(), true, &Extra::Nothing, decide.clone(), None);
        button(&window, "Allow Query Edit").unwrap().emit_clicked();
        assert_eq!(*answers.borrow(), [Reply::Allow]);
        let answered = full_view(&preview(), false, &Extra::Nothing, decide.clone(), None);
        assert!(button(&answered, "Deny").is_none() && button(&answered, "Close").is_some());
        let mut reading = preview();
        reading.details = vec![Detail::Sent(vec![("Server".into(), "db.example".into())])];
        let card = build(&reading, &ApprovalState::Pending, &Extra::Nothing, decide.clone());
        assert!(find::<gtk::Button>(card.upcast_ref(), &|button| button.label().is_some_and(|label| label == "Show sent values")).is_some());
        let shown = |widget: &gtk::Widget| find::<gtk::Label>(widget, &|label| label.text() == "db.example").is_some();
        assert!(!shown(card.upcast_ref()) && shown(full_view(&reading, true, &Extra::Nothing, decide.clone(), None).upcast_ref()));
        let card = build(&preview(), &ApprovalState::Pending, &Extra::Nothing, decide);
        assert!(find::<gtk::Button>(card.upcast_ref(), &|button| button.label().is_some_and(|label| label == "View full diff")).is_some());
    }

    #[gtk::test]
    fn a_diff_of_a_few_long_lines_has_room_for_six_lines() {
        adw::init().unwrap();
        let sql = |last: &str| format!("select {}\nfrom orders\nwhere {last}", "a_rather_long_column_name, ".repeat(12));
        let shown = diff("SQL", &sql("x = 1"), &sql("x = 2"), false);
        let scrolled = shown.last_child().and_downcast::<gtk::ScrolledWindow>().unwrap();
        assert_eq!(scrolled.min_content_height(), 6 * DIFF_LINE_HEIGHT);
        let (_, natural, _, _) = scrolled.measure(gtk::Orientation::Vertical, 380);
        assert!(natural >= 6 * DIFF_LINE_HEIGHT, "{natural}");
    }

    #[gtk::test]
    fn a_label_given_the_focus_can_be_copied_from_and_is_not_all_selected() {
        let text = label("select * from orders");
        let window = gtk::Window::new();
        window.set_child(Some(&text));
        window.present();
        assert!(text.is_focusable() && text.is_selectable());
        text.grab_focus();
        while glib::MainContext::default().iteration(false) {}
        assert_eq!(text.selection_bounds(), None);
        text.select_region(0, 6);
        assert_eq!(text.selection_bounds(), Some((0, 6)));
        window.close();
    }

    /// A card that offers to remember, the answers it gives, and what it told of its box.
    struct Offering {
        answers: Rc<std::cell::RefCell<Vec<Reply>>>,
        ticked: Rc<std::cell::Cell<bool>>,
        decide: Decide,
    }

    impl Offering {
        fn new() -> Self {
            adw::init().unwrap();
            let answers = Rc::new(std::cell::RefCell::new(Vec::new()));
            let decide: Decide = {
                let answers = answers.clone();
                Rc::new(move |answer| answers.borrow_mut().push(answer))
            };
            Self { answers, ticked: Rc::new(std::cell::Cell::new(true)), decide }
        }

        fn extra(&self) -> Extra {
            let ticked = self.ticked.clone();
            Extra::Remember { label: "Allow editing this report for the next 10 minutes".into(), minutes: 10, covers: "Changes to Sales".into(), ticked: self.ticked.get(), changed: Rc::new(move |now| ticked.set(now)) }
        }

        fn card(&self, state: &ApprovalState, extra: &Extra) -> gtk::Box {
            let mut long = preview();
            long.details = vec![Detail::Diff { label: "SQL".into(), old: "a".into(), new: "b".into() }];
            build(&long, state, extra, self.decide.clone())
        }

        fn last(&self) -> Option<Reply> {
            self.answers.borrow().last().copied()
        }
    }

    fn button(widget: &impl IsA<gtk::Widget>, text: &str) -> Option<gtk::Button> {
        find::<gtk::Button>(widget.upcast_ref(), &|button| button.label().is_some_and(|label| label == text))
    }

    fn ticking(widget: &impl IsA<gtk::Widget>) -> Option<gtk::CheckButton> {
        find::<gtk::CheckButton>(widget.upcast_ref(), &|_| true)
    }

    #[gtk::test]
    fn the_box_starts_as_the_user_left_it_and_decides_what_allowing_means() {
        let offering = Offering::new();
        let card = offering.card(&ApprovalState::Pending, &offering.extra());
        let tick = ticking(&card).unwrap();
        assert!(tick.is_active() && tick.label().unwrap() == "Allow editing this report for the next 10 minutes");
        button(&card, "Allow Query Edit").unwrap().emit_clicked();
        assert_eq!(offering.last(), Some(Reply::AllowAndRemember));
        tick.set_active(false);
        assert!(!offering.ticked.get());
        button(&card, "Allow Query Edit").unwrap().emit_clicked();
        assert_eq!(offering.last(), Some(Reply::Allow));
        let next = offering.card(&ApprovalState::Pending, &offering.extra());
        assert!(!ticking(&next).unwrap().is_active());
        ticking(&next).unwrap().set_active(true);
        assert!(offering.ticked.get());
        // Denying never remembers anything, whatever the box says.
        button(&next, "Deny").unwrap().emit_clicked();
        assert_eq!(offering.last(), Some(Reply::Deny));
    }

    #[gtk::test]
    fn the_full_view_has_the_same_box_as_its_card() {
        let offering = Offering::new();
        let extra = offering.extra();
        let card = offering.card(&ApprovalState::Pending, &extra);
        let tick = ticking(&card).unwrap();
        let open = || full_view(&preview(), true, &extra, offering.decide.clone(), Some(&tick));
        let window = open();
        let inner = ticking(&window).unwrap();
        assert!(inner.is_active());
        inner.set_active(false);
        assert!(!tick.is_active() && !offering.ticked.get());
        button(&window, "Allow Query Edit").unwrap().emit_clicked();
        assert_eq!(offering.last(), Some(Reply::Allow));
        tick.set_active(true);
        let window = open();
        assert!(ticking(&window).unwrap().is_active());
        button(&window, "Allow Query Edit").unwrap().emit_clicked();
        assert_eq!(offering.last(), Some(Reply::AllowAndRemember));
        let window = open();
        button(&window, "Deny").unwrap().emit_clicked();
        assert_eq!(offering.last(), Some(Reply::Deny));
        let before = offering.answers.borrow().len();
        button(&open(), "Close").unwrap().emit_clicked();
        assert_eq!(offering.answers.borrow().len(), before);
    }

    #[gtk::test]
    fn a_request_that_is_always_asked_or_already_answered_has_no_box() {
        let offering = Offering::new();
        let card = offering.card(&ApprovalState::Pending, &Extra::Nothing);
        assert!(ticking(&card).is_none() && button(&card, NEW_REPORT).is_none());
        assert!(ticking(&full_view(&preview(), true, &Extra::Nothing, offering.decide.clone(), None)).is_none());
        button(&card, "Allow Query Edit").unwrap().emit_clicked();
        assert_eq!(offering.last(), Some(Reply::Allow));
        for state in [ApprovalState::Approved, ApprovalState::AutoApproved("Page layout"), ApprovalState::Denied, ApprovalState::Expired] {
            let card = offering.card(&state, &offering.extra());
            assert!(ticking(&card).is_none() && button(&card, "Deny").is_none(), "{state:?}");
        }
        assert!(ticking(&full_view(&preview(), false, &offering.extra(), offering.decide.clone(), None)).is_none());
    }

    #[gtk::test]
    fn creating_a_report_can_be_allowed_with_or_without_its_edits() {
        let offering = Offering::new();
        let extra = Extra::NewReport { covers: "Edits".into() };
        let card = offering.card(&ApprovalState::Pending, &extra);
        assert!(ticking(&card).is_none());
        let window = full_view(&preview(), true, &extra, offering.decide.clone(), None);
        for shown in [card.upcast::<gtk::Widget>(), window.upcast::<gtk::Widget>()] {
            button(&shown, "Allow Query Edit").unwrap().emit_clicked();
            assert_eq!(offering.last(), Some(Reply::Allow));
            button(&shown, NEW_REPORT).unwrap().emit_clicked();
            assert_eq!(offering.last(), Some(Reply::AllowAndRemember));
        }
    }
}
