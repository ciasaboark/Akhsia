//! The warning shown when a report that is being opened refers to a connection that is not
//! defined: `[ Cancel ]  Open Report  [ Load Report ]`, with the artwork beside the message.

use relm4::gtk::{self, prelude::*};

use crate::ui::icon_dialog::{MISSING_CONNECTION_ARTWORK, build_icon_dialog, dialog_message};

/// Builds the window. `on_load` runs when the user chooses to load the report anyway; Cancel,
/// Escape and any other way of leaving the window do nothing.
pub(crate) fn build_missing_connection_dialog(
    parent: Option<&gtk::Window>,
    title: &str,
    message: &str,
    load_label: &str,
    on_load: impl Fn() + 'static,
) -> gtk::Window {
    let dialog = build_icon_dialog(parent, title, MISSING_CONNECTION_ARTWORK);
    dialog.content.append(&dialog_message(message));
    let load = gtk::Button::with_label(load_label);
    load.add_css_class("suggested-action");
    dialog.actions.append(&load);
    {
        let window = dialog.window.clone();
        load.connect_clicked(move |_| {
            window.close();
            on_load();
        });
    }
    dialog.window
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    fn find_button(widget: &gtk::Widget, label: &str) -> Option<gtk::Button> {
        if let Some(button) = widget.downcast_ref::<gtk::Button>()
            && button.label().as_deref() == Some(label)
        {
            return Some(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = find_button(&current, label) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    fn build(loads: &Rc<Cell<u32>>) -> gtk::Window {
        let loads = loads.clone();
        let window = build_missing_connection_dialog(
            None,
            "Open Report",
            "Query \"Orders\" was created to use connection \"Sales DB\". That connection is not available.",
            "Load Report",
            move || loads.set(loads.get() + 1),
        );
        window.present();
        window
    }

    #[gtk::test]
    fn the_header_has_cancel_and_load_report_and_the_body_has_the_message() {
        let window = build(&Rc::new(Cell::new(0)));
        assert_eq!(window.title().as_deref(), Some("Open Report"));
        let header = window.titlebar().expect("a header bar");
        assert!(find_button(&header, "Cancel").is_some());
        let load = find_button(&header, "Load Report").expect("a Load Report button");
        assert!(load.has_css_class("suggested-action"));
        assert!(find_button(window.child().as_ref().unwrap(), "Load Report").is_none(), "no buttons in the body");
    }

    #[gtk::test]
    fn load_report_loads_once_and_cancel_loads_nothing() {
        let loads = Rc::new(Cell::new(0));
        let window = build(&loads);
        find_button(&window.titlebar().unwrap(), "Load Report").unwrap().emit_clicked();
        assert_eq!(loads.get(), 1);

        let window = build(&loads);
        find_button(&window.titlebar().unwrap(), "Cancel").unwrap().emit_clicked();
        assert_eq!(loads.get(), 1);
        let window = build(&loads);
        window.close();
        assert_eq!(loads.get(), 1);
    }
}
