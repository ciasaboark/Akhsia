//! The line under the SQL editor that says why no names are suggested, with a link to do something about it.

use relm4::gtk::{self, glib, prelude::*};

use crate::sql_names::NamesStatus;

/// Where the link of the line leads.
const CONNECT: &str = "connect";
const RETRY: &str = "retry";

pub(crate) fn build(connect: impl Fn() + 'static, retry: impl Fn() + 'static) -> gtk::Label {
    let label = gtk::Label::builder().xalign(0.0).wrap(true).visible(false).css_classes(["dim-label", "caption"]).build();
    label.connect_activate_link(move |_, target| {
        match target {
            CONNECT => connect(),
            _ => retry(),
        }
        glib::Propagation::Stop
    });
    label
}

pub(crate) fn show(label: &gtk::Label, connection: Option<&str>, status: &NamesStatus) {
    let markup = connection.and_then(|connection| markup(connection, status));
    // Setting the same text again would take the keyboard's focus from the link.
    if let Some(markup) = markup.as_deref().filter(|markup| *markup != label.label()) {
        label.set_markup(markup);
    }
    label.set_visible(markup.is_some());
}

fn markup(connection: &str, status: &NamesStatus) -> Option<String> {
    let connection = glib::markup_escape_text(connection);
    let link = |target: &str, text: &str, title: String| format!("<a href=\"{target}\" title=\"{title}\">{text}</a>");
    let connect = |text| link(CONNECT, text, format!("Connect to {connection}"));
    Some(match status {
        NamesStatus::Fine => return None,
        NamesStatus::NotConnected => format!("Autocomplete for table and field names is not currently available. {} to enable it.", connect("Connect now")),
        NamesStatus::Connecting => format!("Connecting to {connection}…"),
        NamesStatus::ConnectFailed(message) => format!("Could not connect to {connection}: {} {}", sentence(message), connect("Try again")),
        NamesStatus::Loading(wanted) => format!("Loading {}…", glib::markup_escape_text(&wanted.to_string())),
        NamesStatus::Failed(wanted, message) => {
            let wanted = glib::markup_escape_text(&wanted.to_string());
            format!("Could not load {wanted}: {} {}", sentence(message), link(RETRY, "Try again", String::from("Load the names again")))
        }
    })
}

/// The first line of a message, as text that ends with a full stop. ODBC errors start with codes, and say what is wrong
/// after them.
fn sentence(message: &str) -> String {
    let said = message.split_once("Message: ").map_or(message, |(_, said)| said);
    let line = said.trim().lines().next().unwrap_or_default().trim_end_matches([';', ' ', '\t', '\r']);
    let end = if line.ends_with(['.', '!', '?']) { "" } else { "." };
    format!("{}{end}", glib::markup_escape_text(line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql_completion::SqlNamesWanted;

    #[test]
    fn the_line_only_shows_when_there_is_something_to_say() {
        let of = |status| markup("R&D <new>", &status);
        assert_eq!(of(NamesStatus::Fine), None);
        let connect = of(NamesStatus::NotConnected).unwrap();
        assert!(connect.contains(">Connect now</a>") && connect.contains("Connect to R&amp;D &lt;new&gt;"), "{connect}");
        let failed = of(NamesStatus::ConnectFailed(String::from("No <host>\nState: 08001"))).unwrap();
        assert!(failed.contains("No &lt;host&gt;. <a") && !failed.contains("08001"), "{failed}");
        let odbc = of(NamesStatus::ConnectFailed(String::from("Unable to connect: ODBC emitted an error calling 'SQLDriverConnect':\nState: 08001, Native error: 101, Message: Connection refused\n\tIs it running?"))).unwrap();
        assert!(odbc.contains(": Connection refused. <a"), "{odbc}");
        assert_eq!(sentence("Message: No such table;\nError"), "No such table.");
        for status in [NamesStatus::NotConnected, NamesStatus::Connecting, NamesStatus::Loading(SqlNamesWanted::Overview), NamesStatus::Failed(SqlNamesWanted::Database(String::from("<R&D>")), String::from("a & b"))] {
            let markup = of(status).unwrap();
            assert!(relm4::gtk::pango::parse_markup(&markup.replace("<a ", "<span ").replace("href=", "font_desc=").replace("title=", "lang=").replace("</a>", "</span>"), '\0').is_ok(), "{markup}");
        }
    }
}
