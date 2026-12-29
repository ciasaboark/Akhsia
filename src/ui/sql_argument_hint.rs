//! The hint above the SQL editor's line that shows the arguments of the function that is being written.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk::{self, gdk, glib, prelude::*};

use crate::sql_completion::SqlCall;

#[derive(Clone)]
pub(super) struct ArgumentHint {
    popover: gtk::Popover,
    label: gtk::Label,
    /// Where the function starts whose hint the user closed.
    closed: Rc<Cell<Option<usize>>>,
    shown: Rc<Cell<Option<usize>>>,
}

impl ArgumentHint {
    pub(super) fn new(editor: &impl IsA<gtk::Widget>) -> Self {
        let label = gtk::Label::builder().wrap(true).max_width_chars(80).xalign(0.0).margin_start(8).margin_end(8).margin_top(4).margin_bottom(4).build();
        let popover = gtk::Popover::builder().autohide(false).has_arrow(false).can_focus(false).position(gtk::PositionType::Top).child(&label).build();
        popover.add_css_class("sql-keyword-completion-popover");
        popover.set_halign(gtk::Align::Start);
        popover.set_parent(editor);
        let focus = gtk::EventControllerFocus::new();
        let hint = Self { popover, label, closed: Rc::default(), shown: Rc::default() };
        focus.connect_leave({
            let hint = hint.clone();
            move |_| hint.hide()
        });
        editor.add_controller(focus);
        hint
    }

    /// Shows the function in `call` above its name, or nothing.
    pub(super) fn update(&self, view: &sourceview5::View, buffer: &sourceview5::Buffer, call: Option<SqlCall>) {
        let at = call.as_ref().map(|call| call.at);
        if self.closed.get() != at {
            self.closed.set(None);
        }
        let Some(call) = call.filter(|_| self.closed.get().is_none() && view.is_mapped() && view.has_focus()) else {
            self.hide();
            return;
        };
        self.label.set_markup(&markup(&call));
        let name = view.iter_location(&buffer.iter_at_offset(call.at as i32));
        let (x, y) = view.buffer_to_window_coords(gtk::TextWindowType::Widget, name.x(), name.y());
        self.popover.set_pointing_to(Some(&gdk::Rectangle::new(x, y, 1, 1)));
        self.shown.set(at);
        self.popover.popup();
    }

    /// Closes the hint until another function is written. Returns whether it was there.
    pub(super) fn close(&self) -> bool {
        let shown = self.shown.get();
        self.closed.set(shown);
        self.hide();
        shown.is_some()
    }

    fn hide(&self) {
        self.shown.set(None);
        self.popover.popdown();
    }
}

fn markup(call: &SqlCall) -> String {
    let piece = |(text, is_current): &(String, bool)| {
        let text = glib::markup_escape_text(text);
        if *is_current { format!("<b>{text}</b>") } else { text.to_string() }
    };
    call.pieces.iter().map(piece).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_argument_is_bold() {
        let call = SqlCall { at: 0, pieces: [("f(", false), ("a", false), (", ", false), ("b: <T>", true), (")", false)].map(|(text, is_current)| (text.to_owned(), is_current)).to_vec() };
        assert_eq!(markup(&call), "f(a, <b>b: &lt;T&gt;</b>)");
    }
}
