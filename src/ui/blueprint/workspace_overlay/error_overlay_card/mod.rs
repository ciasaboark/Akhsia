//! Blueprint-backed error overlay card.
//!
//! The workspace overlay shows this card while the active report is in a
//! failed execution state. The card owns the failure message, optional
//! explanation text, and the cancel/edit report/retry callbacks.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

mod imp {
    use super::*;

    /// Private Blueprint-backed widget that renders the workspace error card.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/workspace_overlay/error_overlay_card/error_overlay_card.blp"
    )]
    pub struct AkhErrorOverlayCard {
        #[template_child]
        pub title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub detail_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub explanation_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub cancel_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub edit_report_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub retry_button: TemplateChild<gtk::Button>,
        /// Tracks whether the explanation row is currently visible.
        pub explanation_visible: Cell<bool>,
        /// Callback for the cancel button.
        pub on_cancel_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
        /// Callback for the edit report button.
        pub on_edit_report_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
        /// Callback for the retry button.
        pub on_retry_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhErrorOverlayCard {
        const NAME: &'static str = "AkhErrorOverlayCard";
        type Type = super::AkhErrorOverlayCard;
        type ParentType = gtk::Frame;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhErrorOverlayCard {}
    impl WidgetImpl for AkhErrorOverlayCard {}
    impl FrameImpl for AkhErrorOverlayCard {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed workspace error card.
    pub struct AkhErrorOverlayCard(ObjectSubclass<imp::AkhErrorOverlayCard>)
        @extends gtk::Widget, gtk::Frame,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhErrorOverlayCard {
    /// Creates a new workspace error card with the supplied failure message.
    pub(crate) fn new<FCancel, FEdit, FRetry, E, O>(
        error_message: E,
        explanation_message: Option<O>,
        on_cancel_clicked: FCancel,
        on_edit_report_clicked: FEdit,
        on_retry_clicked: FRetry,
    ) -> Self
    where
        E: AsRef<str>,
        O: AsRef<str>,
        FCancel: Fn() + 'static,
        FEdit: Fn() + 'static,
        FRetry: Fn() + 'static,
    {
        let card: Self = glib::Object::new();
        card.set_widget_name("workspace-error-overlay-card");
        card.set_hexpand(true);
        card.set_vexpand(false);
        // Keep the error text copyable while preventing decorative and explanatory
        // text from appearing selected when the overlay receives focus.
        card.imp().title_label.set_selectable(false);
        card.imp().detail_label.set_selectable(true);
        card.imp().explanation_label.set_selectable(false);
        card.imp()
            .on_cancel_clicked
            .replace(Some(Box::new(on_cancel_clicked)));
        card.imp()
            .on_edit_report_clicked
            .replace(Some(Box::new(on_edit_report_clicked)));
        card.imp()
            .on_retry_clicked
            .replace(Some(Box::new(on_retry_clicked)));
        card.configure_button_callbacks();
        card.set_error_message(error_message.as_ref(), explanation_message);
        card
    }

    /// Replaces the visible error message and optional explanation copy.
    pub(crate) fn set_error_message<E, O>(&self, error_message: E, explanation_message: Option<O>)
    where
        E: AsRef<str>,
        O: AsRef<str>,
    {
        self.imp().detail_label.set_label(error_message.as_ref());

        let explanation = explanation_message
            .map(|value| value.as_ref().trim().to_string())
            .filter(|value| !value.is_empty());

        match explanation {
            Some(explanation) => {
                self.imp().explanation_label.set_label(&explanation);
                self.imp().explanation_label.set_visible(true);
                self.imp().explanation_visible.set(true);
            }
            None => {
                self.imp().explanation_label.set_label("");
                self.imp().explanation_label.set_visible(false);
                self.imp().explanation_visible.set(false);
            }
        }
    }

    /// Returns the visible error text for tests.
    pub(crate) fn detail_text(&self) -> String {
        self.imp().detail_label.text().to_string()
    }

    /// Returns the visible explanation text for tests.
    pub(crate) fn explanation_text(&self) -> Option<String> {
        if self.imp().explanation_visible.get() {
            Some(self.imp().explanation_label.text().to_string())
        } else {
            None
        }
    }

    /// Returns the cancel button for tests.
    pub(crate) fn cancel_button(&self) -> &gtk::Button {
        &self.imp().cancel_button
    }

    /// Returns the edit report button for tests.
    pub(crate) fn edit_report_button(&self) -> &gtk::Button {
        &self.imp().edit_report_button
    }

    /// Returns the retry button for tests.
    pub(crate) fn retry_button(&self) -> &gtk::Button {
        &self.imp().retry_button
    }

    /// Wires the template buttons to the stored callbacks.
    fn configure_button_callbacks(&self) {
        let cancel_button = self.imp().cancel_button.clone();
        let edit_report_button = self.imp().edit_report_button.clone();
        let retry_button = self.imp().retry_button.clone();

        {
            let on_cancel_clicked = self.imp().on_cancel_clicked.clone();
            cancel_button.connect_clicked(move |_| {
                if let Some(callback) = on_cancel_clicked.borrow().as_ref() {
                    callback();
                }
            });
        }

        {
            let on_edit_report_clicked = self.imp().on_edit_report_clicked.clone();
            edit_report_button.connect_clicked(move |_| {
                if let Some(callback) = on_edit_report_clicked.borrow().as_ref() {
                    callback();
                }
            });
        }

        {
            let on_retry_clicked = self.imp().on_retry_clicked.clone();
            retry_button.connect_clicked(move |_| {
                if let Some(callback) = on_retry_clicked.borrow().as_ref() {
                    callback();
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// Verifies the error overlay card renders the supplied error and forwards button clicks.
    #[gtk::test]
    fn constructs_error_overlay_card_with_cancel_edit_and_retry_buttons() {
        let cancel_clicked = Rc::new(Cell::new(0));
        let edit_clicked = Rc::new(Cell::new(0));
        let retry_clicked = Rc::new(Cell::new(0));
        let card = AkhErrorOverlayCard::new(
            "Query \"select 1\": Missing prompt value.",
            Some("Use the footer buttons below to edit the query, manage prompts, or retry."),
            {
                let cancel_clicked = cancel_clicked.clone();
                move || cancel_clicked.set(cancel_clicked.get() + 1)
            },
            {
                let edit_clicked = edit_clicked.clone();
                move || edit_clicked.set(edit_clicked.get() + 1)
            },
            {
                let retry_clicked = retry_clicked.clone();
                move || retry_clicked.set(retry_clicked.get() + 1)
            },
        );

        assert_eq!(
            card.detail_text(),
            "Query \"select 1\": Missing prompt value.",
            "The error card should show the supplied execution failure message."
        );
        assert_eq!(
            card.explanation_text().as_deref(),
            Some("Use the footer buttons below to edit the query, manage prompts, or retry."),
            "The error card should show the optional explanation message when one is supplied."
        );
        assert!(
            card.imp().detail_label.is_selectable(),
            "The primary error message should remain selectable so users can copy it."
        );
        assert!(
            !card.imp().title_label.is_selectable()
                && !card.imp().explanation_label.is_selectable(),
            "The error card title and explanation should not receive text-selection highlights."
        );

        card.cancel_button().emit_clicked();
        card.edit_report_button().emit_clicked();
        card.retry_button().emit_clicked();

        assert_eq!(
            cancel_clicked.get(),
            1,
            "Clicking the cancel button should invoke the callback supplied at construction time."
        );
        assert_eq!(
            edit_clicked.get(),
            1,
            "Clicking the edit report button should invoke the callback supplied at construction time."
        );
        assert_eq!(
            retry_clicked.get(),
            1,
            "Clicking the retry button should invoke the callback supplied at construction time."
        );
    }
}
