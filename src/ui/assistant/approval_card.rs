//! The card that asks the user to approve one call, and afterwards says what they answered.

use std::rc::Rc;

use adw::prelude::*;
use akhsia_ai::agent::{ChangeKind, ChangeLine, Detail, Preview, Span};
use relm4::gtk;
use relm4::gtk::glib::markup_escape_text;
use relm4::gtk::pango;

use super::diff::{DiffLine, line_diff};
use crate::assistant::transcript::ApprovalState;

/// The most changes listed one by one; the rest are counted.
const MAX_CHANGE_LINES: usize = 40;

pub(super) fn label(text: &str) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).wrap(true).wrap_mode(pango::WrapMode::WordChar).selectable(true).build();
    // Text can be selected with the pointer, but focus left by an answered button must not select it all.
    label.set_focusable(false);
    label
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

fn diff(title: &str, old: &str, new: &str) -> gtk::Box {
    let column = gtk::Box::new(gtk::Orientation::Vertical, 2);
    if !title.is_empty() {
        let caption = label(title);
        caption.add_css_class("caption-heading");
        column.append(&caption);
    }
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 0);
    for line in line_diff(old, new) {
        let (marker, text, class) = match &line {
            DiffLine::Same(text) => (" ", text.as_str(), "same"),
            DiffLine::Removed(text) => ("−", text.as_str(), "removed"),
            DiffLine::Added(text) => ("+", text.as_str(), "added"),
            DiffLine::Skipped(_) => (" ", "", "skipped"),
        };
        let text = match &line {
            DiffLine::Skipped(count) => format!("  … {count} unchanged lines"),
            _ => format!("{marker} {text}"),
        };
        let row = label(&text);
        row.add_css_class("ai-diff-line");
        row.add_css_class(class);
        lines.append(&row);
    }
    let scrolled = gtk::ScrolledWindow::builder()
        .child(&lines)
        .propagate_natural_height(true)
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

fn changes(lines: &[ChangeLine]) -> gtk::Box {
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
    for line in ordered.iter().take(MAX_CHANGE_LINES) {
        column.append(&change_row(line));
    }
    if ordered.len() > MAX_CHANGE_LINES {
        column.append(&label(&format!("… and {} more", ordered.len() - MAX_CHANGE_LINES)));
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

/// Builds the card for `preview` in `state`. `decide` is called with the user's answer.
pub(super) fn build(preview: &Preview, state: &ApprovalState, decide: Rc<dyn Fn(bool)>) -> gtk::Box {
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).css_classes(["card", "ai-approval"]).build();
    let (class, verdict) = match state {
        ApprovalState::Pending => (None, None),
        ApprovalState::Approved => (Some("approved"), Some("Approved by user")),
        ApprovalState::ApprovedButFailed => (Some("failed"), Some("Approved, but failed")),
        ApprovalState::Denied => (Some("denied"), Some("Denied by user")),
        ApprovalState::Expired => (Some("expired"), Some("Expired")),
        ApprovalState::Cancelled => (Some("expired"), Some("Cancelled")),
        ApprovalState::Reverted => (Some("expired"), Some("Reverted")),
    };
    if let Some(class) = class {
        card.add_css_class(class);
    }
    let title = label(&preview.title);
    title.add_css_class("heading");
    card.append(&title);
    card.append(&description(&preview.description));
    for detail in &preview.details {
        match detail {
            Detail::Diff { label, old, new } => card.append(&diff(label, old, new)),
            Detail::Changes(lines) => card.append(&changes(lines)),
            Detail::Facts(list) => card.append(&facts(list)),
        }
    }
    for warning in &preview.warnings {
        let row = gtk::Box::builder().spacing(8).css_classes(["ai-warning"]).build();
        row.append(&gtk::Image::builder().icon_name("dialog-warning-symbolic").valign(gtk::Align::Start).build());
        let text = label(warning);
        text.set_hexpand(true);
        row.append(&text);
        card.append(&row);
    }
    match verdict {
        Some(verdict) => {
            let verdict = label(verdict);
            verdict.add_css_class("caption-heading");
            card.append(&verdict);
        }
        None => {
            let buttons = gtk::FlowBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .max_children_per_line(2)
                .column_spacing(8)
                .row_spacing(8)
                .halign(gtk::Align::End)
                .build();
            let deny = gtk::Button::with_label("Deny");
            let approve = gtk::Button::builder()
                .label(&preview.approve_label)
                .css_classes([if preview.destructive { "destructive-action" } else { "suggested-action" }])
                .build();
            for (button, answer) in [(&deny, false), (&approve, true)] {
                let decide = decide.clone();
                button.connect_clicked(move |_| decide(answer));
                buttons.append(button);
            }
            // Neither button takes the focus, so that a key pressed while typing approves nothing.
            card.append(&buttons);
        }
    }
    card
}
