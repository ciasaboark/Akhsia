//! A settings row for a text or a number typed in: a title with an optional sub-title on the left, and a
//! text field on the right, with room in front of the title for a marker.
//!
//! It is laid out like [`AkhColorSettingRow`](super::color_setting_row::AkhColorSettingRow), so the two sit
//! together in a panel. The sub-title is small text in the ordinary text colour, and is left out while it is
//! empty. The field reports what the user types, and says nothing when the row is set from code.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*};

mod imp {
    use super::*;

    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/text_setting_row/text_setting_row.blp")]
    pub struct AkhTextSettingRow {
        #[template_child]
        pub indicator_slot: TemplateChild<gtk::Box>,
        #[template_child]
        pub title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub subtitle_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub entry: TemplateChild<gtk::Entry>,
        /// Set while the row is being filled from code, so that nothing is reported.
        pub silent: Cell<bool>,
        pub listeners: RefCell<Vec<Rc<dyn Fn(&str)>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhTextSettingRow {
        const NAME: &'static str = "AkhTextSettingRow";
        type Type = super::AkhTextSettingRow;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhTextSettingRow {
        fn constructed(&self) {
            self.parent_constructed();
            let weak = self.obj().downgrade();
            self.entry.connect_changed(move |entry| {
                let Some(row) = weak.upgrade() else { return };
                if row.imp().silent.get() {
                    return;
                }
                let text = entry.text().to_string();
                let listeners: Vec<_> = row.imp().listeners.borrow().clone();
                for listener in listeners {
                    listener(&text);
                }
            });
        }

        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhTextSettingRow {}
    impl BoxImpl for AkhTextSettingRow {}
}

glib::wrapper! {
    /// A title, an optional sub-title, and a text field.
    pub struct AkhTextSettingRow(ObjectSubclass<imp::AkhTextSettingRow>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl AkhTextSettingRow {
    /// A row with a title and an empty field.
    pub fn new(title: &str) -> Self {
        let row: Self = glib::Object::new();
        row.set_title(title);
        row
    }

    pub fn set_title(&self, title: &str) {
        let imp = self.imp();
        imp.title_label.set_label(title);
        self.update_property(&[gtk::accessible::Property::Label(title)]);
        imp.entry.update_property(&[gtk::accessible::Property::Label(title)]);
    }

    /// Sets the line under the title. The line is left out while the text is empty after trimming.
    pub fn set_subtitle(&self, subtitle: &str) {
        let imp = self.imp();
        let text = subtitle.trim();
        imp.subtitle_label.set_label(text);
        imp.subtitle_label.set_visible(!text.is_empty());
    }

    /// Puts a marker for a value the user changed in front of the title.
    pub fn set_indicator(&self, indicator: &impl IsA<gtk::Widget>) {
        let imp = self.imp();
        imp.indicator_slot.append(indicator);
        imp.indicator_slot.set_visible(true);
        // The marker is close to the title, not a full space away from it.
        self.set_spacing(4);
    }

    /// Shows a text in the field without reporting it as a change.
    pub fn set_text(&self, text: &str) {
        let imp = self.imp();
        imp.silent.set(true);
        imp.entry.set_text(text);
        imp.silent.set(false);
    }

    /// The text in the field.
    pub fn text(&self) -> String {
        self.imp().entry.text().to_string()
    }

    /// Shows what the field is for while it is empty.
    pub fn set_placeholder(&self, placeholder: &str) {
        self.imp().entry.set_placeholder_text((!placeholder.is_empty()).then_some(placeholder));
    }

    /// Whether the text is something the setting cannot use, which the field shows.
    pub fn set_invalid(&self, invalid: bool) {
        let entry = &self.imp().entry;
        if invalid {
            entry.add_css_class("error");
        } else {
            entry.remove_css_class("error");
        }
    }

    /// Runs `listener` with the text each time the user changes it.
    pub fn connect_text_changed(&self, listener: impl Fn(&str) + 'static) {
        self.imp().listeners.borrow_mut().push(Rc::new(listener));
    }

    /// The field, for focus and for key handling.
    pub fn entry(&self) -> gtk::Entry {
        self.imp().entry.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gtk::test]
    fn only_what_the_user_types_is_reported() {
        let row = AkhTextSettingRow::new("Title");
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = seen.clone();
        row.connect_text_changed(move |text| sink.borrow_mut().push(text.to_string()));
        row.set_text("from code");
        assert!(seen.borrow().is_empty(), "setting from code is silent");
        assert_eq!(row.text(), "from code");
        // Replacing a text is reported as taking the old one out and then putting the new one in.
        row.entry().set_text("typed");
        assert_eq!(seen.borrow().last().map(String::as_str), Some("typed"));
    }

    #[gtk::test]
    fn the_subtitle_line_is_left_out_while_it_is_empty() {
        let row = AkhTextSettingRow::new("Title");
        let label = &row.imp().subtitle_label;
        assert!(!label.is_visible());
        row.set_subtitle("  Theme default ");
        assert!(label.is_visible());
        assert_eq!(label.label(), "Theme default");
        assert!(!label.has_css_class("dim-label"), "it is in the ordinary text colour");
        row.set_subtitle("");
        assert!(!label.is_visible());
    }

    #[gtk::test]
    fn an_unusable_text_is_marked_and_the_marker_has_a_place() {
        let row = AkhTextSettingRow::new("Smallest value");
        row.set_invalid(true);
        assert!(row.entry().has_css_class("error"));
        row.set_invalid(false);
        assert!(!row.entry().has_css_class("error"));
        assert!(!row.imp().indicator_slot.is_visible());
        row.set_indicator(&gtk::Button::new());
        assert!(row.imp().indicator_slot.is_visible());
    }
}
