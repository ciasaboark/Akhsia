//! What the assistant changed: the card at the end of a turn, and the window listing the records, both of which can
//! take changes back.

use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;
use relm4::gtk::glib;

use super::approval_card::label;
use crate::assistant::session::ChatSession;
use crate::assistant::transcript::{ChangeRow, ChangeState};

/// The most records listed in the window.
const SHOWN: u32 = 200;

/// Asks for the changes with these ids to be taken back.
pub(super) type Revert = Rc<dyn Fn(Vec<String>)>;

fn revert_button(text: &str, ids: Vec<String>, revert: &Revert) -> gtk::Button {
    let button = gtk::Button::builder().label(text).valign(gtk::Align::Center).build();
    let revert = revert.clone();
    button.connect_clicked(move |button| {
        button.set_sensitive(false);
        let (revert, ids) = (revert.clone(), ids.clone());
        // After the button has finished with the click, as reverting replaces it.
        glib::idle_add_local_once(move || revert(ids));
    });
    button
}

fn line(text: &str, detail: Option<&str>, suffix: &gtk::Widget) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).build();
    column.append(&label(text));
    if let Some(detail) = detail {
        let detail = label(detail);
        detail.add_css_class("caption");
        detail.add_css_class("dim-label");
        column.append(&detail);
    }
    row.append(&column);
    row.append(suffix);
    row
}

fn state_word(text: &str) -> gtk::Widget {
    gtk::Label::builder().label(text).valign(gtk::Align::Center).css_classes(["ai-pill"]).build().upcast()
}

/// What a turn changed, with a button for each change and one for all of them.
pub(super) fn card(rows: &[ChangeRow], revert: &Revert) -> gtk::Box {
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).css_classes(["card", "ai-approval", "ai-changes"]).build();
    let heading = match rows.len() {
        1 => String::from("The assistant made 1 change"),
        count => format!("The assistant made {count} changes"),
    };
    let title = label(&heading);
    title.add_css_class("heading");
    // Not selectable, or the focus left by a button that goes away selects it.
    title.set_selectable(false);
    card.append(&title);
    for row in rows {
        let (suffix, detail) = match &row.state {
            ChangeState::Applied => (revert_button("Revert", vec![row.id.clone()], revert).upcast(), None),
            ChangeState::Reverted => (state_word("Reverted"), None),
            ChangeState::Kept(reason) => (state_word("Not reverted"), Some(reason.as_str())),
        };
        card.append(&line(&row.label, detail, &suffix));
    }
    let left: Vec<String> = rows.iter().filter(|row| row.state == ChangeState::Applied).map(|row| row.id.clone()).collect();
    if left.len() > 1 {
        let all = revert_button("Revert All", left, revert);
        all.set_halign(gtk::Align::End);
        card.append(&all);
    }
    card
}

fn fill(list: &gtk::ListBox, session: &ChatSession, revert: &Revert, kept: &[(String, ChangeState)]) {
    list.remove_all();
    for record in session.recorded_changes(SHOWN) {
        let when = chrono::DateTime::from_timestamp_millis(record.at)
            .map(|at| at.with_timezone(&chrono::Local).format("%-d %b %Y %H:%M").to_string())
            .unwrap_or_default();
        let reason = kept.iter().find_map(|(id, state)| match state {
            ChangeState::Kept(reason) if *id == record.id => Some(reason.as_str()),
            _ => None,
        });
        let detail = reason.map_or_else(|| when.clone(), |reason| format!("{when} · {reason}"));
        let suffix = if record.reverted { state_word("Reverted") } else { revert_button("Revert", vec![record.id.clone()], revert).upcast() };
        let row = line(&record.label, Some(&detail), &suffix);
        row.set_margin_top(8);
        row.set_margin_bottom(8);
        row.set_margin_start(12);
        row.set_margin_end(12);
        list.append(&row);
    }
}

/// Lists the recorded changes, including those of earlier conversations.
pub(super) fn show(parent: Option<&gtk::Window>, session: &ChatSession) {
    super::style::install();
    let window = adw::Window::builder().title("Changes by the Assistant").default_width(620).default_height(480).build();
    window.set_transient_for(parent);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).show_separators(true).valign(gtk::Align::Start).build();
    list.set_placeholder(Some(&gtk::Label::builder().label("The assistant has not changed anything.").margin_top(24).css_classes(["dim-label"]).build()));

    // The button of a row refills the list, so the list holds the way to do that only weakly.
    let revert: Rc<std::cell::RefCell<Option<Revert>>> = Rc::default();
    let again: Revert = {
        let (session, list, revert) = (session.clone(), list.downgrade(), Rc::downgrade(&revert));
        Rc::new(move |ids| {
            let (list, revert, shown) = (list.clone(), revert.clone(), session.clone());
            session.revert(ids, move |outcomes| {
                let (Some(list), Some(revert)) = (list.upgrade(), revert.upgrade()) else { return };
                let again = revert.borrow().clone();
                if let Some(again) = again {
                    fill(&list, &shown, &again, outcomes);
                }
            });
        })
    };
    *revert.borrow_mut() = Some(again.clone());
    fill(&list, session, &again, &[]);
    window.connect_close_request(move |_| {
        revert.borrow_mut().take();
        glib::Propagation::Proceed
    });

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    toolbar.set_content(Some(&gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).build()));
    window.set_content(Some(&toolbar));
    window.present();
}
