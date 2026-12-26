//! What a list shows in place of rows: that it is being read, that it could not be, or that there is nothing.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use relm4::gtk;
use relm4::gtk::glib;

/// Reading that is over sooner than this is not mentioned.
const MENTIONED_AFTER: Duration = Duration::from_millis(300);

/// The text of an empty list. Only what the newest reading found is shown.
#[derive(Clone)]
pub(super) struct Reading {
    list: glib::WeakRef<gtk::ListBox>,
    text: gtk::Label,
    retry: gtk::Button,
    newest: Rc<Cell<u64>>,
    nothing: &'static str,
}

/// One reading, which may be overtaken by a later one.
#[derive(Clone, Copy)]
pub(super) struct Turn(u64);

impl Reading {
    /// Puts itself in `list`, which says `nothing` when it was read and is empty.
    pub(super) fn of(list: &gtk::ListBox, nothing: &'static str) -> Self {
        let text = gtk::Label::builder().css_classes(["dim-label"]).wrap(true).justify(gtk::Justification::Center).build();
        let retry = gtk::Button::builder().label("Try Again").halign(gtk::Align::Center).visible(false).build();
        let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_top(24).margin_bottom(24).margin_start(12).margin_end(12).build();
        content.append(&text);
        content.append(&retry);
        list.set_placeholder(Some(&content));
        Self { list: list.downgrade(), text, retry, newest: Rc::default(), nothing }
    }

    /// Does this when the user asks to try again.
    pub(super) fn on_retry(&self, again: impl Fn() + 'static) {
        self.retry.connect_clicked(move |_| again());
    }

    /// Begins a reading. The rows there are stay until it is over.
    pub(super) fn begin(&self) -> Turn {
        let turn = self.newest.get() + 1;
        self.newest.set(turn);
        self.retry.set_sensitive(false);
        let reading = self.clone();
        glib::timeout_add_local_once(MENTIONED_AFTER, move || {
            // Over by now, it has given the button back, or another reading has begun.
            if reading.newest.get() == turn && !reading.retry.is_sensitive() {
                reading.retry.set_visible(false);
                reading.text.set_text("Reading…");
            }
        });
        Turn(turn)
    }

    /// Ends a reading with what is to be listed, or with why it failed. Returns the list and the entries unless a
    /// later reading has begun or there is nothing to list.
    pub(super) fn end<T>(&self, turn: Turn, read: Result<Vec<T>, String>, failed: &str) -> Option<(gtk::ListBox, Vec<T>)> {
        if self.newest.get() != turn.0 {
            return None;
        }
        self.retry.set_sensitive(true);
        self.retry.set_visible(read.is_err());
        self.text.set_text(if read.is_err() { failed } else { self.nothing });
        let list = self.list.upgrade()?;
        // Not all at once, which takes the text of an empty list away as well.
        while let Some(row) = list.row_at_index(0) {
            list.remove(&row);
        }
        Some((list, read.unwrap_or_default()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gtk::test]
    fn a_failure_is_not_an_empty_list_and_an_overtaken_answer_is_dropped() {
        let list = gtk::ListBox::new();
        let reading = Reading::of(&list, "Nothing here.");
        let first = reading.begin();
        let second = reading.begin();
        assert!(reading.end(first, Ok(vec![1]), "Failed.").is_none(), "a later reading has begun");
        assert!(reading.end(second, Err::<Vec<i32>, _>(String::from("why")), "Failed.").is_some_and(|(_, entries)| entries.is_empty()));
        assert!(reading.retry.is_visible() && reading.text.text() == "Failed.");
        assert!(reading.text.is_ancestor(&list), "the list still shows it");
        let third = reading.begin();
        assert!(!reading.retry.is_sensitive(), "it is already trying");
        assert_eq!(reading.end(third, Ok(vec![7]), "Failed.").unwrap().1, [7]);
        list.append(&gtk::Label::new(Some("7")));
        let fourth = reading.begin();
        assert!(reading.end(fourth, Ok(Vec::<i32>::new()), "Failed.").is_some() && list.row_at_index(0).is_none() && reading.text.is_ancestor(&list));
        assert!(!reading.retry.is_visible() && reading.text.text() == "Nothing here.");
    }
}
