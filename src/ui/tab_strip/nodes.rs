//! Boxes that carry the CSS node names libadwaita's tab bar uses, so that its stylesheet styles our
//! tab strip: `tabbar`, `tabbox`, `tabboxchild`, `tab` and `indicator`. A widget can only take another
//! node name by being a class of its own, which is all these are.

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*};

macro_rules! node_box {
    ($module:ident, $name:ident, $gtype:literal, $css:literal) => {
        mod $module {
            use super::*;

            #[derive(Default)]
            pub struct Imp;

            #[glib::object_subclass]
            impl ObjectSubclass for Imp {
                const NAME: &'static str = $gtype;
                type Type = super::$name;
                type ParentType = gtk::Box;

                fn class_init(class: &mut Self::Class) {
                    class.set_css_name($css);
                }
            }

            impl ObjectImpl for Imp {}
            impl WidgetImpl for Imp {}
            impl BoxImpl for Imp {}
        }

        glib::wrapper! {
            pub struct $name(ObjectSubclass<$module::Imp>)
                @extends gtk::Box, gtk::Widget,
                @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
        }
    };
}

node_box!(bar_imp, AkhTabBarNode, "AkhTabBarNode", "tabbar");
node_box!(box_imp, AkhTabBoxNode, "AkhTabBoxNode", "tabbox");
node_box!(child_imp, AkhTabBoxChildNode, "AkhTabBoxChildNode", "tabboxchild");
node_box!(tab_imp, AkhTabNode, "AkhTabNode", "tab");
node_box!(indicator_imp, AkhTabIndicatorNode, "AkhTabIndicatorNode", "indicator");

impl AkhTabBarNode {
    pub(super) fn new() -> Self {
        glib::Object::builder().property("orientation", gtk::Orientation::Horizontal).build()
    }
}

impl AkhTabBoxNode {
    /// The row of tabs, which is the tab list for assistive technology.
    pub(super) fn new() -> Self {
        glib::Object::builder()
            .property("orientation", gtk::Orientation::Horizontal)
            .property("accessible-role", gtk::AccessibleRole::TabList)
            .build()
    }
}

impl AkhTabBoxChildNode {
    pub(super) fn new() -> Self {
        glib::Object::builder().property("orientation", gtk::Orientation::Horizontal).build()
    }
}

impl AkhTabNode {
    pub(super) fn new() -> Self {
        glib::Object::builder()
            .property("orientation", gtk::Orientation::Horizontal)
            .property("accessible-role", gtk::AccessibleRole::Tab)
            .build()
    }
}

impl AkhTabIndicatorNode {
    pub(super) fn new() -> Self {
        glib::Object::builder().property("orientation", gtk::Orientation::Horizontal).build()
    }
}
