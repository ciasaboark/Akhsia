//! The warning shown when a report that is being opened refers to connections that are not
//! defined: `[ Cancel ]  Open Report  [ Load Report ]`, with the artwork beside the message.

use relm4::gtk::{self, glib, prelude::*};

use crate::ui::confirmation_dialog::build_confirmation;
use adw::prelude::*;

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
    let mut body = explanation_markup(connection_names);
    if connection_names.len() > 1 {
        body.push_str("\n\n");
        body.push_str(&connection_list_markup(connection_names));
    }
    let dialog = build_confirmation(parent, QUESTION, &body, load_label, false, on_load, || {});
    dialog.alert.set_body_use_markup(true);
    dialog.window.set_title(Some(title));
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

    /// Real alert buttons must preserve load/cancel behavior and safe defaults, for both single
    /// and multiple missing connections. Names are escaped before enabling body markup.
    #[gtk::test]
    #[allow(deprecated)]
    fn missing_connections_use_standard_alert_and_require_confirmation() {
        adw::init().unwrap();
        for action in ["Cancel", "Load Report", "window close"] {
            let loads=Rc::new(Cell::new(0)); let count=loads.clone();
            let window=build_missing_connection_dialog(None, "Open Report",
                &names(&["A & <B>", "Sales"]), "Load Report", move || count.set(count.get()+1));
            let alert=window.downcast_ref::<adw::MessageDialog>().unwrap();
            assert!(alert.body().contains("<b>A &amp; &lt;B&gt;</b>"));
            assert_eq!(alert.default_response().as_deref(),Some("cancel"));
            assert_eq!(alert.close_response(),"cancel");
            window.present();
            if action=="window close" {window.close();}
            else {crate::ui::confirmation_dialog::response_button(&window,action).emit_clicked();}
            assert_eq!(loads.get(),i32::from(action=="Load Report"));
        }
    }
}
