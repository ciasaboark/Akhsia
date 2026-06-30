//! Blueprint-backed schema editor widget for connection management.
//!
//! This module provides a reusable widget that renders the schema management
//! toolbar, list, and status area using a Blueprint template. The widget
//! preserves the existing schema management behavior from `schemas.rs` while
//! moving the visible layout into a declarative template.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::ui::manage_connections::schemas::{
    SchemaListState, SchemaUiContext, add_user_schema, delete_schema_entry, rebuild_schema_list,
    refresh_found_schemas, refresh_parent_panes, set_all_schema_entries_enabled,
    set_schema_entry_enabled, should_auto_fetch_schemas, show_add_schema_dialog,
};

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint schema editor widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/manage_connections/schema_editor/schema_editor.blp")]
    pub struct AkhConnectionSchemaEditor {
        #[template_child]
        pub title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub select_all_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub select_none_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub refresh_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub add_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub list_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub status_label: TemplateChild<gtk::Label>,
        /// Connection profile id represented by this panel.
        pub profile_id: std::cell::Cell<Option<u64>>,
        /// Shared schema editing context.
        pub(crate) context: std::cell::RefCell<Option<SchemaUiContext>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhConnectionSchemaEditor {
        const NAME: &'static str = "AkhConnectionSchemaEditor";
        type Type = super::AkhConnectionSchemaEditor;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhConnectionSchemaEditor {
        fn dispose(&self) {
            // Template children are automatically disposed by GTK
            // Just clear any remaining children
            let obj = self.obj();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhConnectionSchemaEditor {}
    impl BoxImpl for AkhConnectionSchemaEditor {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed schema editor widget.
    pub struct AkhConnectionSchemaEditor(ObjectSubclass<imp::AkhConnectionSchemaEditor>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhConnectionSchemaEditor {
    /// Creates a new schema editor widget backed by the Blueprint template.
    ///
    /// The widget preserves the existing schema management behavior from `schemas.rs`
    /// while using a Blueprint template for the visible layout.
    pub(crate) fn new(profile_id: u64, context: SchemaUiContext) -> Self {
        let obj: AkhConnectionSchemaEditor = glib::Object::new();
        let imp = obj.imp();

        imp.profile_id.set(Some(profile_id));
        imp.context.replace(Some(context));

        // Rebuild the schema list to populate the list_box from the template
        let context_borrowed = imp.context.borrow();
        let context_ref = context_borrowed.as_ref().unwrap();
        rebuild_schema_list(
            imp.profile_id.get().unwrap(),
            imp.list_box.upcast_ref::<gtk::Box>(),
            context_ref,
            SchemaListState::Ready,
        );
        drop(context_borrowed);

        // Connect button signals
        {
            let context = imp.context.clone();
            let list_box = imp.list_box.clone();
            let profile_id = imp.profile_id.clone();
            imp.select_all_button.connect_clicked(move |_| {
                let context_borrowed = context.borrow();
                let context_ref = context_borrowed.as_ref().unwrap();
                set_all_schema_entries_enabled(profile_id.get().unwrap(), true, context_ref);
                let context_borrowed = context.borrow();
                let context_ref = context_borrowed.as_ref().unwrap();
                rebuild_schema_list(
                    profile_id.get().unwrap(),
                    list_box.upcast_ref::<gtk::Box>(),
                    context_ref,
                    SchemaListState::Ready,
                );
                refresh_parent_panes(context_ref);
            });
        }

        {
            let context = imp.context.clone();
            let list_box = imp.list_box.clone();
            let profile_id = imp.profile_id.clone();
            imp.select_none_button.connect_clicked(move |_| {
                let context_borrowed = context.borrow();
                let context_ref = context_borrowed.as_ref().unwrap();
                set_all_schema_entries_enabled(profile_id.get().unwrap(), false, context_ref);
                let context_borrowed = context.borrow();
                let context_ref = context_borrowed.as_ref().unwrap();
                rebuild_schema_list(
                    profile_id.get().unwrap(),
                    list_box.upcast_ref::<gtk::Box>(),
                    context_ref,
                    SchemaListState::Ready,
                );
                refresh_parent_panes(context_ref);
            });
        }

        {
            let context = imp.context.clone();
            let list_box = imp.list_box.clone();
            let profile_id = imp.profile_id.clone();
            imp.add_button.connect_clicked(move |_| {
                let context_borrowed = context.borrow();
                let context_ref = context_borrowed.as_ref().unwrap();
                show_add_schema_dialog(
                    profile_id.get().unwrap(),
                    context_ref.clone(),
                    list_box.clone(),
                );
            });
        }

        {
            let context = imp.context.clone();
            let list_box = imp.list_box.clone();
            let status_label = imp.status_label.clone();
            let refresh_button = imp.refresh_button.clone();
            let select_all_button = imp.select_all_button.clone();
            let select_none_button = imp.select_none_button.clone();
            let profile_id = imp.profile_id.clone();
            imp.refresh_button.connect_clicked(move |_| {
                let context_borrowed = context.borrow();
                let context_ref = context_borrowed.as_ref().unwrap();
                refresh_found_schemas(
                    profile_id.get().unwrap(),
                    context_ref.clone(),
                    list_box.clone(),
                    status_label.clone(),
                    refresh_button.clone(),
                    select_all_button.clone(),
                    select_none_button.clone(),
                );
            });
        }

        obj
    }

    /// Starts lazy schema discovery when it has not already been attempted.
    pub(crate) fn refresh_if_needed(&self) {
        let imp = self.imp();
        let context_borrowed = imp.context.borrow();
        let context_ref = context_borrowed.as_ref().unwrap();
        if should_auto_fetch_schemas(imp.profile_id.get().unwrap(), context_ref) {
            self.refresh();
        }
    }

    /// Starts schema discovery immediately.
    pub(crate) fn refresh(&self) {
        let imp = self.imp();
        let context_borrowed = imp.context.borrow();
        let context_ref = context_borrowed.as_ref().unwrap();
        refresh_found_schemas(
            imp.profile_id.get().unwrap(),
            context_ref.clone(),
            imp.list_box.clone(),
            imp.status_label.clone(),
            imp.refresh_button.clone(),
            imp.select_all_button.clone(),
            imp.select_none_button.clone(),
        );
    }

    /// Rebuilds the schema rows from the current profile state.
    pub(crate) fn rebuild(&self) {
        let imp = self.imp();
        let context_borrowed = imp.context.borrow();
        let context_ref = context_borrowed.as_ref().unwrap();
        rebuild_schema_list(
            imp.profile_id.get().unwrap(),
            imp.list_box.upcast_ref::<gtk::Box>(),
            context_ref,
            SchemaListState::Ready,
        );
    }

    /// Returns the title label for testing.
    pub(crate) fn title_label(&self) -> String {
        self.imp().title_label.label().to_string()
    }

    /// Returns the select all button for testing.
    pub(crate) fn select_all_button(&self) -> &gtk::Button {
        &self.imp().select_all_button
    }

    /// Returns the select none button for testing.
    pub(crate) fn select_none_button(&self) -> &gtk::Button {
        &self.imp().select_none_button
    }

    /// Returns the refresh button for testing.
    pub(crate) fn refresh_button(&self) -> &gtk::Button {
        &self.imp().refresh_button
    }

    /// Returns the add button for testing.
    pub(crate) fn add_button(&self) -> &gtk::Button {
        &self.imp().add_button
    }

    /// Returns the list box for testing.
    pub(crate) fn list_box(&self) -> &gtk::Box {
        &self.imp().list_box
    }

    /// Returns the status label for testing.
    pub(crate) fn status_label(&self) -> &gtk::Label {
        &self.imp().status_label
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_editor_struct_can_be_built() {
        // Verify the widget struct can be built
        // This test doesn't require GTK initialization
        let _widget_type_name = AkhConnectionSchemaEditor::static_type();
    }

    #[test]
    fn schema_editor_context_has_expected_fields() {
        // Verify the SchemaUiContext has the expected fields
        // This is a compile-time check - if the fields don't exist, this won't compile
        fn check_fields(context: &SchemaUiContext) {
            let _ = &context.window;
            let _ = &context.connection_profiles;
            let _ = &context.next_connection_id;
            let _ = &context.on_changed;
            let _ = &context.selected_connection_id;
            let _ = &context.list_box;
            let _ = &context.detail_panel;
            let _ = &context.persist_immediately;
        }

        // This test just verifies the fields exist
        // We can't actually create a SchemaUiContext without GTK, but the
        // compile check is sufficient for this test
    }
}
