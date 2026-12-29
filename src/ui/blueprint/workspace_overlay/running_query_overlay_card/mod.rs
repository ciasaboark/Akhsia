//! Blueprint-backed running-query overlay card.
//!
//! The workspace overlay shows this card while a report is fetching data. The
//! card owns the batch title, the status line, the live connection rows, the
//! live query rows, and the cancel button callback used to stop the batch.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::query_execution::{QueryExecutionBatchViewModelV1, QueryExecutionQueryRowV1};
use crate::ui::workspace::query_execution_card::{
    build_query_execution_connection_row, build_query_execution_query_row,
};

const QUERY_ROW_LABEL_CHARACTER_BUDGET: usize = 48;

mod imp {
    use super::*;

    /// Private Blueprint-backed widget that renders the running-query overlay card.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/workspace_overlay/running_query_overlay_card/running_query_overlay_card.blp"
    )]
    pub struct AkhRunningQueryOverlayCard {
        #[template_child]
        pub title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub connection_rows: TemplateChild<gtk::Box>,
        #[template_child]
        pub query_rows: TemplateChild<gtk::Box>,
        #[template_child]
        pub query_scroll: TemplateChild<gtk::ScrolledWindow>,
        #[template_child]
        pub cancel_button: TemplateChild<gtk::Button>,
        /// Batch execution token used to track which execution the card reflects.
        pub batch_execution_token: Cell<u64>,
        /// What the card shows now.
        pub(super) shown_batch: RefCell<Option<QueryExecutionBatchViewModelV1>>,
        /// Callback for the cancel button.
        pub on_cancel_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhRunningQueryOverlayCard {
        const NAME: &'static str = "AkhRunningQueryOverlayCard";
        type Type = super::AkhRunningQueryOverlayCard;
        type ParentType = gtk::Frame;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhRunningQueryOverlayCard {}
    impl WidgetImpl for AkhRunningQueryOverlayCard {}
    impl FrameImpl for AkhRunningQueryOverlayCard {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed running-query overlay card.
    pub struct AkhRunningQueryOverlayCard(ObjectSubclass<imp::AkhRunningQueryOverlayCard>)
        @extends gtk::Widget, gtk::Frame,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhRunningQueryOverlayCard {
    /// Creates a new running-query overlay card and fills it from the supplied batch.
    pub(crate) fn new<F: Fn() + 'static>(
        batch: &QueryExecutionBatchViewModelV1,
        on_cancel_clicked: F,
    ) -> Self {
        let card: Self = glib::Object::new();
        card.set_widget_name("query-execution-card");
        card.set_hexpand(true);
        card.set_vexpand(false);
        card.imp()
            .on_cancel_clicked
            .replace(Some(Box::new(on_cancel_clicked)));
        card.configure_button_callbacks();
        card.set_batch(batch);
        card
    }

    /// Shows the supplied state of the run. Only the rows that differ from what is showing are replaced, so that the
    /// spinners of queries that have not ended keep turning.
    pub(crate) fn set_batch(&self, batch: &QueryExecutionBatchViewModelV1) {
        let imp = self.imp();
        let shown = imp.shown_batch.replace(Some(batch.clone()));
        if shown.as_ref() == Some(batch) {
            return;
        }
        imp.batch_execution_token.set(batch.execution_token);
        imp.title_label.set_label(&batch.headline);
        imp.status_label.set_label(&batch.status_message);

        let (sections, rows) = shown.map_or_else(Default::default, |shown| (shown.connection_sections, shown.query_rows));
        update_rows(&imp.connection_rows, &sections, &batch.connection_sections, PartialEq::eq, build_query_execution_connection_row);
        update_rows(&imp.query_rows, &rows, &batch.query_rows, looks_the_same, |row| {
            build_query_execution_query_row(row, QUERY_ROW_LABEL_CHARACTER_BUDGET)
        });
        if activity(&rows) != activity(&batch.query_rows) {
            self.scroll_to_activity(batch);
        }
    }

    /// Scrolls the list of queries so the one that is running, or else the one that finished last, is
    /// in the middle. It waits for the rows to be laid out, since their positions are not known before.
    fn scroll_to_activity(&self, batch: &QueryExecutionBatchViewModelV1) {
        let Some(index) = activity(&batch.query_rows) else { return };
        let card = self.downgrade();
        glib::idle_add_local_once(move || {
            let Some(card) = card.upgrade() else { return };
            let imp = card.imp();
            let mut child = imp.query_rows.first_child();
            for _ in 0..index {
                child = child.and_then(|row| row.next_sibling());
            }
            let Some(row) = child else { return };
            let Some(bounds) = row.compute_bounds(&*imp.query_rows) else { return };
            let adjustment = imp.query_scroll.vadjustment();
            let middle = f64::from(bounds.y()) + f64::from(bounds.height()) / 2.0;
            let target = (middle - adjustment.page_size() / 2.0).clamp(adjustment.lower(), (adjustment.upper() - adjustment.page_size()).max(adjustment.lower()));
            adjustment.set_value(target);
        });
    }

    /// Returns the current execution token represented by the card.
    pub(crate) fn batch_execution_token(&self) -> u64 {
        self.imp().batch_execution_token.get()
    }

    /// Returns the card title label for tests.
    pub(crate) fn title_label(&self) -> &gtk::Label {
        &self.imp().title_label
    }

    /// Returns the card status label for tests.
    pub(crate) fn status_label(&self) -> &gtk::Label {
        &self.imp().status_label
    }

    /// Returns the connection rows container for tests.
    pub(crate) fn connection_rows(&self) -> &gtk::Box {
        &self.imp().connection_rows
    }

    /// Returns the query rows container for tests.
    pub(crate) fn query_rows(&self) -> &gtk::Box {
        &self.imp().query_rows
    }

    /// Returns the cancel button for tests.
    pub(crate) fn cancel_button(&self) -> &gtk::Button {
        &self.imp().cancel_button
    }

    /// Wires the template buttons to the stored callbacks.
    fn configure_button_callbacks(&self) {
        let cancel_button = self.imp().cancel_button.clone();
        let on_cancel_clicked = self.imp().on_cancel_clicked.clone();

        cancel_button.connect_clicked(move |_| {
            if let Some(callback) = on_cancel_clicked.borrow().as_ref() {
                callback();
            }
        });
    }
}

/// The row of the query that is running, or else of the one that ended last.
fn activity(rows: &[QueryExecutionQueryRowV1]) -> Option<usize> {
    use crate::query_execution::QueryExecutionQueryStatusV1 as Status;
    rows.iter()
        .rposition(|row| matches!(row.status, Status::Running))
        .or_else(|| rows.iter().rposition(|row| matches!(row.status, Status::Succeeded | Status::Failed { .. })))
}

/// Whether two states of a query are shown by the same row. A queued query has the same spinner as a running one.
fn looks_the_same(one: &QueryExecutionQueryRowV1, other: &QueryExecutionQueryRowV1) -> bool {
    one == other
        || (one.status.is_unfinished()
            && other.status.is_unfinished()
            && one.connection_name == other.connection_name
            && one.query_name == other.query_name)
}

/// Makes the rows in `list`, which show `shown`, show `next`. A row that stays the same is left as it is.
fn update_rows<T>(list: &gtk::Box, shown: &[T], next: &[T], same: impl Fn(&T, &T) -> bool, build: impl Fn(&T) -> gtk::Widget) {
    let mut before: Option<gtk::Widget> = None;
    for (index, item) in next.iter().enumerate() {
        let old = before.as_ref().map_or_else(|| list.first_child(), |row| row.next_sibling());
        if let Some(old) = &old
            && shown.get(index).is_some_and(|shown| same(shown, item))
        {
            before = Some(old.clone());
            continue;
        }
        let row = build(item);
        list.insert_child_after(&row, before.as_ref());
        if let Some(old) = old {
            list.remove(&old);
        }
        before = Some(row);
    }
    while let Some(extra) = before.as_ref().map_or_else(|| list.first_child(), |row| row.next_sibling()) {
        list.remove(&extra);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    use crate::query_execution::{
        QueryExecutionConnectionSectionV1, QueryExecutionConnectionStatusV1,
        QueryExecutionQueryRowV1, QueryExecutionQueryStatusV1,
    };

    /// Verifies the running-query overlay card renders the batch state and forwards cancel clicks.
    #[gtk::test]
    fn constructs_running_query_overlay_card_with_cancel_button() {
        let batch = QueryExecutionBatchViewModelV1 {
            execution_token: 12,
            headline: String::from("Fetching Data"),
            status_message: String::from("Running queries..."),
            connection_sections: vec![QueryExecutionConnectionSectionV1 {
                connection_name: String::from("Production DB"),
                status_text: String::from("Connected"),
                status: QueryExecutionConnectionStatusV1::Open,
            }],
            query_rows: vec![QueryExecutionQueryRowV1 {
                connection_name: String::from("Production DB"),
                query_name: String::from("sales_report"),
                status: QueryExecutionQueryStatusV1::Running,
            }],
        };
        let cancel_clicked = Rc::new(Cell::new(0));
        let card = AkhRunningQueryOverlayCard::new(&batch, {
            let cancel_clicked = cancel_clicked.clone();
            move || cancel_clicked.set(cancel_clicked.get() + 1)
        });

        assert_eq!(
            card.batch_execution_token(),
            12,
            "The running-query card should track the execution token for the active batch."
        );
        assert_eq!(
            card.title_label().text().as_str(),
            "Fetching Data",
            "The running-query card should show the batch title from the live batch view model."
        );
        assert_eq!(
            card.status_label().text().as_str(),
            "Running queries...",
            "The running-query card should show the batch status line from the live batch view model."
        );

        card.cancel_button().emit_clicked();

        assert_eq!(
            cancel_clicked.get(),
            1,
            "Clicking the cancel button should invoke the callback supplied at construction time."
        );
    }

    /// Showing progress must not start the spinners over, which looks like they stand still.
    #[gtk::test]
    fn progress_replaces_only_the_rows_that_look_different() {
        use QueryExecutionQueryStatusV1 as Status;
        let batch = |status_text: &str, statuses: &[Status]| QueryExecutionBatchViewModelV1 {
            execution_token: 3,
            headline: String::from("Fetching Data"),
            status_message: String::from(status_text),
            connection_sections: vec![QueryExecutionConnectionSectionV1 {
                connection_name: String::from("Shop"),
                status_text: String::from(status_text),
                status: QueryExecutionConnectionStatusV1::Open,
            }],
            query_rows: statuses
                .iter()
                .enumerate()
                .map(|(index, status)| QueryExecutionQueryRowV1 {
                    connection_name: String::from("Shop"),
                    query_name: format!("Query {index}"),
                    status: status.clone(),
                })
                .collect(),
        };
        let rows = |list: &gtk::Box| -> Vec<gtk::Widget> {
            std::iter::successors(list.first_child(), |row| row.next_sibling()).collect()
        };
        let card = AkhRunningQueryOverlayCard::new(&batch("Connecting", &[Status::Running, Status::Queued, Status::Queued]), || {});
        let (first, connection) = (rows(card.query_rows()), rows(card.connection_rows()));
        assert_eq!((first.len(), connection.len()), (3, 1));

        card.set_batch(&batch("Running", &[Status::Succeeded, Status::Running, Status::Queued]));
        let second = rows(card.query_rows());
        assert_eq!(second.len(), 3);
        assert_ne!(second[0], first[0], "a query that ended has another mark");
        assert_eq!(second[1..], first[1..], "the spinners of the others keep turning");
        assert!(second[0].last_child().unwrap().is::<gtk::Image>());
        assert!(second[1].last_child().unwrap().is::<gtk::Spinner>());
        assert_ne!(rows(card.connection_rows()), connection, "the connection has another status");
        assert_eq!(card.status_label().text(), "Running");

        card.set_batch(&batch("Running", &[Status::Succeeded, Status::Running]));
        assert_eq!(rows(card.query_rows()), second[..2]);
        card.set_batch(&batch("Running", &[Status::Succeeded, Status::Running, Status::Failed { non_recoverable: false }]));
        let last = rows(card.query_rows());
        assert_eq!((last.len(), &last[..2]), (3, &second[..2]));
        assert!(last[2].last_child().unwrap().is::<gtk::Image>());
    }
}
