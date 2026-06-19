use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::query_execution::{QueryExecutionBatchViewModelV1, QueryExecutionConnectionSectionV1};

/// Builds the batch execution card shell used by the workspace overlay.
pub(crate) fn build_query_execution_card(batch: &QueryExecutionBatchViewModelV1) -> gtk::Widget {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 12);
    card.set_hexpand(true);
    card.set_vexpand(false);
    card.set_widget_name("query-execution-card");
    card.add_css_class("query-execution-card");

    let title = gtk::Label::new(Some("Fetching Data"));
    title.add_css_class("title-3");
    title.add_css_class("query-execution-card-title");
    title.set_halign(gtk::Align::Start);
    title.set_xalign(0.0);
    card.append(&title);

    let status = gtk::Label::new(Some(&batch.status_message));
    status.add_css_class("query-execution-card-status");
    status.set_halign(gtk::Align::Start);
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.set_justify(gtk::Justification::Left);
    status.set_selectable(true);
    card.append(&status);

    let connection_rows = gtk::Box::new(gtk::Orientation::Vertical, 6);
    connection_rows.add_css_class("query-execution-card-connections");
    connection_rows.set_hexpand(true);
    for section in &batch.connection_sections {
        connection_rows.append(&build_query_execution_connection_row(section));
    }
    card.append(&connection_rows);

    let query_rows = gtk::Box::new(gtk::Orientation::Vertical, 6);
    query_rows.add_css_class("query-execution-card-rows");
    query_rows.set_hexpand(true);
    card.append(&query_rows);

    card.upcast()
}

/// Builds one connection status row for the batch execution card.
fn build_query_execution_connection_row(
    section: &QueryExecutionConnectionSectionV1,
) -> gtk::Widget {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_hexpand(true);
    row.add_css_class("query-execution-card-connection-row");

    let label = gtk::Label::new(Some(&format!(
        "{}: {}",
        section.connection_name, section.status_text
    )));
    label.add_css_class("query-execution-card-connection-label");
    label.set_hexpand(true);
    label.set_halign(gtk::Align::Start);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_selectable(true);
    row.append(&label);

    row.upcast()
}

#[cfg(test)]
mod tests {
    use super::build_query_execution_card;
    use relm4::gtk;
    use relm4::gtk::prelude::*;
    use crate::query_execution::{
        QueryExecutionBatchViewModelV1, QueryExecutionConnectionSectionV1,
        QueryExecutionConnectionStatusV1, QueryExecutionQueryRowV1, QueryExecutionQueryStatusV1,
    };

    /// Collects the label text from one widget tree for shell-card assertions.
    fn collect_label_texts(widget: &gtk::Widget, labels: &mut Vec<String>) {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            labels.push(label.text().to_string());
        }

        let mut child = widget.first_child();
        while let Some(current_child) = child {
            collect_label_texts(&current_child, labels);
            child = current_child.next_sibling();
        }
    }

    #[test]
    fn build_query_execution_card_renders_the_title_and_connection_rows() {
        gtk::init().expect("GTK should initialize for query execution card tests");
        let batch = QueryExecutionBatchViewModelV1 {
            headline: String::from("Fetching Data"),
            status_message: String::from("Running queries..."),
            connection_sections: vec![
                QueryExecutionConnectionSectionV1 {
                    connection_name: String::from("Snowflake Connection 1"),
                    status_text: String::from("Connecting to warehouse"),
                    status: QueryExecutionConnectionStatusV1::Opening,
                },
                QueryExecutionConnectionSectionV1 {
                    connection_name: String::from("SQLite connection 3"),
                    status_text: String::from("Ready"),
                    status: QueryExecutionConnectionStatusV1::Open,
                },
            ],
            query_rows: vec![QueryExecutionQueryRowV1 {
                connection_name: String::from("Snowflake Connection 1"),
                query_name: String::from("Query 1"),
                status: QueryExecutionQueryStatusV1::Queued,
            }],
        };

        let widget = build_query_execution_card(&batch);
        let mut labels = Vec::new();
        collect_label_texts(&widget, &mut labels);

        assert!(
            labels.iter().any(|label| label == "Fetching Data"),
            "The card shell should show the batch title at the top."
        );
        assert!(
            labels.iter().any(|label| label == "Running queries..."),
            "The card shell should show the batch status message."
        );
        assert!(
            labels
                .iter()
                .any(|label| label == "Snowflake Connection 1: Connecting to warehouse"),
            "The first connection row should render the connection name and its status text."
        );
        assert!(
            labels
                .iter()
                .any(|label| label == "SQLite connection 3: Ready"),
            "The second connection row should render the connection name and its status text."
        );
    }
}
