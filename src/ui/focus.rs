//! Keyboard focus that a widget takes when it appears, without taking it from something else.

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

/// Gives the keyboard to `widget` when nothing else in its window has it. A widget that is built or redrawn while the
/// user types elsewhere, such as the assistant's composer, must not move the focus out from under them.
pub(crate) fn take_keyboard_if_free(widget: &gtk::Widget) {
    let free = widget
        .root()
        .and_downcast::<gtk::Window>()
        .is_none_or(|window| gtk::prelude::GtkWindowExt::focus(&window).is_none_or(|focus| &focus == widget));
    if free {
        let _ = widget.grab_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gtk::test]
    fn a_widget_that_appears_takes_the_keyboard_only_when_nothing_else_has_it() {
        let window = gtk::Window::new();
        let typing = gtk::TextView::new();
        let appearing = gtk::Button::new();
        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.append(&typing);
        column.append(&appearing);
        window.set_child(Some(&column));
        window.present();
        for _ in 0..50 {
            glib::MainContext::default().iteration(false);
        }
        let focused = || gtk::prelude::GtkWindowExt::focus(&window);
        assert!(typing.grab_focus(), "the composer can take the keyboard");
        assert_eq!(focused().as_ref(), Some(typing.upcast_ref::<gtk::Widget>()), "the composer has the keyboard before the widget appears");
        take_keyboard_if_free(appearing.upcast_ref());
        assert_eq!(focused().as_ref(), Some(typing.upcast_ref::<gtk::Widget>()), "a widget that is rebuilt does not take the keyboard from the composer");
        gtk::prelude::GtkWindowExt::set_focus(&window, None::<&gtk::Widget>);
        take_keyboard_if_free(appearing.upcast_ref());
        assert_eq!(focused().as_ref(), Some(appearing.upcast_ref::<gtk::Widget>()), "with nothing focused, the widget takes the keyboard");
        window.destroy();
    }
}
