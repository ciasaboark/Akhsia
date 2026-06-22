//! Blueprint-backed manage-connections action bar widget.
//!
//! This module provides the reusable import/add button row used by the
//! manage-connections sidebar and any other shell that needs the same action
//! affordances.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint action bar widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/manage_connections/action_bar/action_bar.blp")]
    pub struct AkhConnectionActionBar {
        #[template_child]
        pub import_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub add_button: TemplateChild<gtk::Button>,
        /// Callback for the import button.
        pub on_import_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
        /// Callback for the add button.
        pub on_add_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhConnectionActionBar {
        const NAME: &'static str = "AkhConnectionActionBar";
        type Type = super::AkhConnectionActionBar;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhConnectionActionBar {}
    impl WidgetImpl for AkhConnectionActionBar {}
    impl BoxImpl for AkhConnectionActionBar {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed manage-connections action bar.
    pub struct AkhConnectionActionBar(ObjectSubclass<imp::AkhConnectionActionBar>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhConnectionActionBar {
    /// Creates a new action bar widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        let obj: AkhConnectionActionBar = glib::Object::new();
        obj.configure_button_callbacks();
        obj
    }

    /// Connects the import button to the supplied callback.
    pub(crate) fn connect_import_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp().on_import_clicked.replace(Some(Box::new(callback)));
    }

    /// Connects the add button to the supplied callback.
    pub(crate) fn connect_add_clicked<F: Fn() + 'static>(&self, callback: F) {
        self.imp().on_add_clicked.replace(Some(Box::new(callback)));
    }

    /// Returns the import button for testing.
    pub(crate) fn import_button(&self) -> &gtk::Button {
        &self.imp().import_button
    }

    /// Returns the add button for testing.
    pub(crate) fn add_button(&self) -> &gtk::Button {
        &self.imp().add_button
    }

    /// Wires the template buttons to the stored callbacks.
    fn configure_button_callbacks(&self) {
        let import_button = self.imp().import_button.clone();
        let add_button = self.imp().add_button.clone();

        {
            let on_import_clicked = self.imp().on_import_clicked.clone();
            import_button.connect_clicked(move |_| {
                if let Some(callback) = on_import_clicked.borrow().as_ref() {
                    callback();
                }
            });
        }

        {
            let on_add_clicked = self.imp().on_add_clicked.clone();
            add_button.connect_clicked(move |_| {
                if let Some(callback) = on_add_clicked.borrow().as_ref() {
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

    /// Verifies the action bar renders the import/add buttons and forwards clicks.
    #[gtk::test]
    fn constructs_action_bar_with_import_and_add_buttons() {
        let action_bar = AkhConnectionActionBar::new();
        let import_clicked = Rc::new(Cell::new(0));
        let add_clicked = Rc::new(Cell::new(0));

        action_bar.connect_import_clicked({
            let import_clicked = import_clicked.clone();
            move || import_clicked.set(import_clicked.get() + 1)
        });
        action_bar.connect_add_clicked({
            let add_clicked = add_clicked.clone();
            move || add_clicked.set(add_clicked.get() + 1)
        });

        assert_eq!(
            action_bar.import_button().tooltip_text().as_deref(),
            Some("Import connection"),
            "The import button should expose the expected tooltip."
        );
        assert_eq!(
            action_bar.add_button().tooltip_text().as_deref(),
            Some("Add connection"),
            "The add button should expose the expected tooltip."
        );

        action_bar.import_button().emit_clicked();
        action_bar.add_button().emit_clicked();

        assert_eq!(
            import_clicked.get(),
            1,
            "Clicking the import button should trigger the connected callback."
        );
        assert_eq!(
            add_clicked.get(),
            1,
            "Clicking the add button should trigger the connected callback."
        );
    }
}
