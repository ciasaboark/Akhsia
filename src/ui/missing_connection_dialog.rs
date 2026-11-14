//! The warning shown when a report that is being opened refers to connections that are not
//! defined: `[ Cancel ]  Open Report  [ Load Report ]`, with the artwork beside the message.

use relm4::gtk::{self, glib, prelude::*};

use crate::ui::icon_dialog::{MISSING_CONNECTION_ARTWORK, build_icon_dialog, dialog_message, dialog_question, dialog_subjects};

/// The separator between connection names in a list: a middle dot with a space either side.
const NAME_SEPARATOR: &str = " \u{00B7} ";

/// The heading of the warning.
const WARNING_HEADING: &str = "Warning";
/// What happens when the connections stay undefined.
const CONSEQUENCE: &str = "The report will be unable to pull any data unless this is changed.";
/// The question the buttons answer.
const QUESTION: &str = "Continue loading the report?";

/// A connection name in bold, as Pango markup.
fn bold_name(name: &str) -> String {
    format!("<b>{}</b>", glib::markup_escape_text(name))
}

/// The paragraph that says which connections are missing, as Pango markup. One connection is
/// named in the sentence; several are introduced and then listed in a separate paragraph (see
/// `connection_list_markup`).
pub(crate) fn explanation_markup(connection_names: &[String]) -> String {
    match connection_names {
        [only] => format!(
            "This report pulls data from the database connection {}. This is a connection that we do not have \
             defined. {CONSEQUENCE}",
            bold_name(only)
        ),
        _ => format!(
            "This report pulls data from multiple database connections that we do not have defined. {CONSEQUENCE}"
        ),
    }
}

/// The names of several missing connections, in bold and separated by dots, as Pango markup.
pub(crate) fn connection_list_markup(connection_names: &[String]) -> String {
    connection_names.iter().map(|name| bold_name(name)).collect::<Vec<_>>().join(NAME_SEPARATOR)
}

/// A paragraph of marked-up text in the dialog's body.
fn markup_paragraph(markup: &str) -> gtk::Label {
    let label = dialog_message("");
    label.set_markup(markup);
    label
}

/// Builds the window. `connection_names` are the connections that are not defined. `on_load` runs
/// when the user chooses to load the report anyway; Cancel, Escape and any other way of leaving
/// the window do nothing.
pub(crate) fn build_missing_connection_dialog(
    parent: Option<&gtk::Window>,
    title: &str,
    connection_names: &[String],
    load_label: &str,
    on_load: impl Fn() + 'static,
) -> gtk::Window {
    let dialog = build_icon_dialog(parent, title, MISSING_CONNECTION_ARTWORK);
    let heading = gtk::Label::new(Some(WARNING_HEADING));
    heading.add_css_class("heading");
    heading.set_xalign(0.0);
    dialog.content.append(&heading);
    dialog.content.append(&markup_paragraph(&explanation_markup(connection_names)));
    if connection_names.len() > 1 {
        let subjects = dialog_subjects("");
        subjects.set_markup(&connection_list_markup(connection_names));
        dialog.content.append(&subjects);
    }
    dialog.content.append(&dialog_question(QUESTION));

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

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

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

    fn label_texts(widget: &gtk::Widget, found: &mut Vec<String>) {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            found.push(label.text().to_string());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            label_texts(&current, found);
            child = current.next_sibling();
        }
    }

    #[test]
    fn one_missing_connection_is_named_in_bold_in_the_sentence() {
        let markup = explanation_markup(&names(&["Snowflake (external)"]));
        assert_eq!(
            markup,
            "This report pulls data from the database connection <b>Snowflake (external)</b>. This is a connection \
             that we do not have defined. The report will be unable to pull any data unless this is changed."
        );
    }

    #[test]
    fn several_missing_connections_are_introduced_without_names_and_listed_with_dots() {
        let list = names(&["North", "South", "East"]);
        let markup = explanation_markup(&list);
        assert_eq!(
            markup,
            "This report pulls data from multiple database connections that we do not have defined. The report \
             will be unable to pull any data unless this is changed."
        );
        assert!(!markup.contains("North"));
        assert_eq!(
            connection_list_markup(&list),
            "<b>North</b> \u{00B7} <b>South</b> \u{00B7} <b>East</b>"
        );
    }

    #[test]
    fn connection_names_cannot_break_the_markup() {
        let markup = explanation_markup(&names(&["A & <B>"]));
        assert!(markup.contains("<b>A &amp; &lt;B&gt;</b>"), "{markup}");
        assert!(connection_list_markup(&names(&["A&B", "<C>"])).contains("<b>A&amp;B</b>"));
    }

    fn build(connections: &[String], loads: &Rc<Cell<u32>>) -> gtk::Window {
        let loads = loads.clone();
        let window = build_missing_connection_dialog(None, "Open Report", connections, "Load Report", move || {
            loads.set(loads.get() + 1)
        });
        window.present();
        window
    }

    #[gtk::test]
    fn the_header_has_cancel_and_load_report_and_the_body_has_the_warning() {
        let window = build(&names(&["Sales DB"]), &Rc::new(Cell::new(0)));
        assert_eq!(window.title().as_deref(), Some("Open Report"));
        let header = window.titlebar().expect("a header bar");
        assert!(find_button(&header, "Cancel").is_some());
        assert!(find_button(&header, "Load Report").expect("a Load Report button").has_css_class("suggested-action"));
        assert!(find_button(window.child().as_ref().unwrap(), "Load Report").is_none(), "no buttons in the body");

        let mut text = Vec::new();
        label_texts(window.child().as_ref().unwrap(), &mut text);
        assert_eq!(text[0], "Warning");
        assert!(text[1].contains("Sales DB") && text[1].contains("that we do not have defined"));
        assert_eq!(text.last().map(String::as_str), Some("Continue loading the report?"));
        assert_eq!(text.len(), 3, "one connection needs no list");
    }

    #[gtk::test]
    fn several_connections_add_a_list_paragraph() {
        let window = build(&names(&["North", "South"]), &Rc::new(Cell::new(0)));
        let mut text = Vec::new();
        label_texts(window.child().as_ref().unwrap(), &mut text);
        assert_eq!(text.len(), 4);
        assert!(text[1].contains("multiple database connections"));
        assert_eq!(text[2], "North \u{00B7} South");
    }

    #[gtk::test]
    fn load_report_loads_once_and_cancel_loads_nothing() {
        let loads = Rc::new(Cell::new(0));
        let window = build(&names(&["Sales DB"]), &loads);
        find_button(&window.titlebar().unwrap(), "Load Report").unwrap().emit_clicked();
        assert_eq!(loads.get(), 1);

        let window = build(&names(&["Sales DB"]), &loads);
        find_button(&window.titlebar().unwrap(), "Cancel").unwrap().emit_clicked();
        assert_eq!(loads.get(), 1);
        let window = build(&names(&["Sales DB"]), &loads);
        window.close();
        assert_eq!(loads.get(), 1);
    }
}
