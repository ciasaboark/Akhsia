//! Blueprint template smoke test widget.
//!
//! This module provides a minimal Blueprint-backed widget that exercises the
//! new GTK composite-template pipeline. The smoke test proves that a `.blp`
//! file can be compiled, bound, and instantiated without entering the
//! production UI shell.

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint smoke test widget.
    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint_smoke_test/smoke_widget.blp")]
    pub struct BlueprintSmokeTestWidget {
        #[template_child]
        pub smoke_label: TemplateChild<gtk::Label>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for BlueprintSmokeTestWidget {
        const NAME: &'static str = "BlueprintSmokeTestWidget";
        type Type = super::BlueprintSmokeTestWidget;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for BlueprintSmokeTestWidget {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for BlueprintSmokeTestWidget {}
    impl BoxImpl for BlueprintSmokeTestWidget {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint smoke test widget.
    pub struct BlueprintSmokeTestWidget(ObjectSubclass<imp::BlueprintSmokeTestWidget>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl BlueprintSmokeTestWidget {
    /// Creates a new instance of the Blueprint smoke test widget.
    pub fn new() -> Self {
        glib::Object::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use relm4::gtk::subclass::prelude::ObjectSubclassIsExt;

    #[gtk::test]
    fn blueprint_smoke_widget_can_be_instantiated() {
        let widget = BlueprintSmokeTestWidget::new();
        assert_eq!(widget.imp().smoke_label.label(), "Blueprint smoke test");
    }
}
