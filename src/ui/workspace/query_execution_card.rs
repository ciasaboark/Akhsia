use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::query_execution::{
    QueryExecutionBatchViewModelV1, QueryExecutionConnectionSectionV1, QueryExecutionQueryRowV1,
    QueryExecutionQueryStatusV1, truncate_connection_and_query_label,
};

/// Character budget reserved for one query row label before the status icon starts to collide.
const QUERY_ROW_LABEL_CHARACTER_BUDGET: usize = 48;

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
    for row in &batch.query_rows {
        query_rows.append(&build_query_execution_query_row(
            row,
            QUERY_ROW_LABEL_CHARACTER_BUDGET,
        ));
    }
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

/// Builds one query row for the batch execution card.
fn build_query_execution_query_row(
    row: &QueryExecutionQueryRowV1,
    available_character_budget: usize,
) -> gtk::Widget {
    let truncated_label = truncate_connection_and_query_label(
        &row.connection_name,
        &row.query_name,
        available_character_budget,
    );

    let row_shell = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row_shell.set_hexpand(true);
    row_shell.add_css_class("query-execution-card-query-row");

    let label = gtk::Label::new(Some(&format!(
        "{}: {}",
        truncated_label.connection_name, truncated_label.query_name
    )));
    label.add_css_class("query-execution-card-query-label");
    label.set_hexpand(true);
    label.set_halign(gtk::Align::Start);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_single_line_mode(true);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_selectable(true);
    row_shell.append(&label);

    row_shell.append(&build_query_execution_query_status_widget(&row.status));

    row_shell.upcast()
}

/// Builds the status indicator widget for one query row.
fn build_query_execution_query_status_widget(status: &QueryExecutionQueryStatusV1) -> gtk::Widget {
    match status {
        QueryExecutionQueryStatusV1::Queued | QueryExecutionQueryStatusV1::Running => {
            let spinner = gtk::Spinner::new();
            spinner.set_spinning(true);
            spinner.add_css_class("query-execution-card-query-spinner");
            spinner.upcast()
        }
        QueryExecutionQueryStatusV1::Succeeded => {
            let icon = gtk::Image::from_icon_name("emblem-ok-symbolic");
            icon.add_css_class("query-execution-card-query-success-icon");
            icon.set_pixel_size(16);
            icon.upcast()
        }
        QueryExecutionQueryStatusV1::Failed { .. } => {
            let icon = gtk::Image::from_icon_name("window-close-symbolic");
            icon.add_css_class("query-execution-card-query-failure-icon");
            icon.set_pixel_size(16);
            icon.upcast()
        }
        QueryExecutionQueryStatusV1::Skipped => {
            let icon = gtk::Image::from_icon_name("media-playback-stop-symbolic");
            icon.add_css_class("query-execution-card-query-skipped-icon");
            icon.set_pixel_size(16);
            icon.upcast()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        build_query_execution_card, build_query_execution_query_row,
        QUERY_ROW_LABEL_CHARACTER_BUDGET, truncate_connection_and_query_label,
    };
    use std::sync::OnceLock;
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

    /// Collects icon names from one widget tree for row-status assertions.
    fn collect_icon_names(widget: &gtk::Widget, icon_names: &mut Vec<String>) {
        if let Some(image) = widget.downcast_ref::<gtk::Image>() {
            if let Some(icon_name) = image.icon_name() {
                icon_names.push(icon_name.to_string());
            }
        }

        let mut child = widget.first_child();
        while let Some(current_child) = child {
            collect_icon_names(&current_child, icon_names);
            child = current_child.next_sibling();
        }
    }

    /// Returns `true` when one widget tree contains a spinner widget.
    fn widget_tree_contains_spinner(widget: &gtk::Widget) -> bool {
        if widget.is::<gtk::Spinner>() {
            return true;
        }

        let mut child = widget.first_child();
        while let Some(current_child) = child {
            if widget_tree_contains_spinner(&current_child) {
                return true;
            }
            child = current_child.next_sibling();
        }

        false
    }

    /// Initializes GTK once for the widget tests in this module.
    fn ensure_gtk_initialized() {
        static GTK_INIT: OnceLock<()> = OnceLock::new();
        GTK_INIT.get_or_init(|| {
            gtk::init().expect("GTK should initialize for query execution card tests");
        });
    }

    #[test]
    fn build_query_execution_card_renders_the_title_and_connection_rows() {
        ensure_gtk_initialized();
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

        let truncated_row = QueryExecutionQueryRowV1 {
            connection_name: String::from("Longer Database Connection Name"),
            query_name: String::from("A very long query name that should shrink"),
            status: QueryExecutionQueryStatusV1::Queued,
        };
        let truncated_widget =
            build_query_execution_query_row(&truncated_row, QUERY_ROW_LABEL_CHARACTER_BUDGET);
        let mut truncated_labels = Vec::new();
        collect_label_texts(&truncated_widget, &mut truncated_labels);
        let expected = truncate_connection_and_query_label(
            &truncated_row.connection_name,
            &truncated_row.query_name,
            QUERY_ROW_LABEL_CHARACTER_BUDGET,
        );
        let expected_label = format!("{}: {}", expected.connection_name, expected.query_name);
        assert!(
            truncated_labels.iter().any(|label| label == &expected_label),
            "The query row label should use the shared truncation helper output."
        );

        let statuses = [
            QueryExecutionQueryStatusV1::Queued,
            QueryExecutionQueryStatusV1::Running,
            QueryExecutionQueryStatusV1::Succeeded,
            QueryExecutionQueryStatusV1::Failed {
                non_recoverable: false,
            },
            QueryExecutionQueryStatusV1::Skipped,
        ];
        let expected_icons = [
            "spinner",
            "spinner",
            "emblem-ok-symbolic",
            "window-close-symbolic",
            "media-playback-stop-symbolic",
        ];

        for (status, expected_icon) in statuses.into_iter().zip(expected_icons) {
            let row = QueryExecutionQueryRowV1 {
                connection_name: String::from("Production DB"),
                query_name: String::from("sales_report"),
                status,
            };

            let widget = build_query_execution_query_row(&row, QUERY_ROW_LABEL_CHARACTER_BUDGET);
            let mut icon_names = Vec::new();
            collect_icon_names(&widget, &mut icon_names);

            if expected_icon == "spinner" {
                assert!(
                    widget_tree_contains_spinner(&widget),
                    "Queued and running rows should show a spinner."
                );
            } else {
                assert!(
                    icon_names.iter().any(|icon_name| icon_name == expected_icon),
                    "The query row should show the expected status icon."
                );
            }
        }
    }
}
