//! Blueprint-backed running-query overlay card.
//!
//! The workspace overlay shows this card while a report is fetching data. The
//! card owns the batch title, the status line, the live connection rows, the
//! live query rows, and the cancel button callback used to stop the batch.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::query_execution::QueryExecutionBatchViewModelV1;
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

    /// Replaces the card contents with the supplied batch execution state.
    pub(crate) fn set_batch(&self, batch: &QueryExecutionBatchViewModelV1) {
        self.imp().batch_execution_token.set(batch.execution_token);
        self.imp().title_label.set_label(&batch.headline);
        self.imp().status_label.set_label(&batch.status_message);

        clear_box_children(self.imp().connection_rows.as_ref());
        for section in &batch.connection_sections {
            self.imp()
                .connection_rows
                .append(&build_query_execution_connection_row(section));
        }

        clear_box_children(self.imp().query_rows.as_ref());
        for row in &batch.query_rows {
            self.imp()
                .query_rows
                .append(&build_query_execution_query_row(
                    row,
                    QUERY_ROW_LABEL_CHARACTER_BUDGET,
                ));
        }
        self.scroll_to_activity(batch);
    }

    /// Scrolls the list of queries so the one that is running, or else the one that finished last, is
    /// in the middle. It waits for the rows to be laid out, since their positions are not known before.
    fn scroll_to_activity(&self, batch: &QueryExecutionBatchViewModelV1) {
        use crate::query_execution::QueryExecutionQueryStatusV1 as Status;
        let focus = batch
            .query_rows
            .iter()
            .rposition(|row| matches!(row.status, Status::Running))
            .or_else(|| batch.query_rows.iter().rposition(|row| matches!(row.status, Status::Succeeded | Status::Failed { .. })));
        let Some(index) = focus else { return };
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

/// Removes every child widget from one GTK box.
fn clear_box_children(box_: &gtk::Box) {
    while let Some(child) = box_.first_child() {
        box_.remove(&child);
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
}
