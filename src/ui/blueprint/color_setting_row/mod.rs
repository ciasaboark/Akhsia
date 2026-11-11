//! A settings row for choosing a color: a title with an optional sub-title on the left, and an
//! optional clear button and a color swatch button on the right.
//!
//! The row is meant for the detail panels and the app settings. It uses the standard libadwaita
//! style classes (the sub-title is `caption` and `dim-label`, the clear button is `flat` and
//! `circular`), and callers can add their own classes or Pango attributes to either line.
//!
//! The value is an `Option`: `None` means the color is cleared. The row can only be cleared when
//! it was set up as clearable. It is opaque unless alpha is allowed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, gdk, glib, pango, prelude::*, subclass::prelude::*};

use crate::ui::workspace::page_layout::common::color::{hex_alpha_from_rgba, hex_from_rgba, rgba_from_hex};

/// The side of one square of the checkerboard shown while the color is cleared.
const CHECKER_SIZE: f64 = 6.0;
/// How far the arms of the X stay from the swatch's edge.
const CROSS_INSET: f64 = 3.0;

/// Draws the cleared look: a checkerboard (the usual picture of "nothing here") with an X over it.
fn draw_cleared_mark(cr: &gtk::cairo::Context, width: f64, height: f64) {
    let radius = 3.0;
    let _ = cr.save();
    cr.new_sub_path();
    cr.arc(width - radius, radius, radius, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(width - radius, height - radius, radius, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(radius, height - radius, radius, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
    cr.arc(radius, radius, radius, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
    cr.close_path();
    cr.clip();

    // Light and dark red squares, so a cleared color is told apart from a transparent one (grey
    // squares) by its color as well as by the X. The same in light and dark themes.
    let columns = (width / CHECKER_SIZE).ceil() as i32;
    let rows = (height / CHECKER_SIZE).ceil() as i32;
    for row in 0..rows {
        for column in 0..columns {
            let (red, green, blue) = if (row + column) % 2 == 0 {
                (0.98, 0.76, 0.76)
            } else {
                (0.72, 0.20, 0.20)
            };
            cr.set_source_rgb(red, green, blue);
            cr.rectangle(
                f64::from(column) * CHECKER_SIZE,
                f64::from(row) * CHECKER_SIZE,
                CHECKER_SIZE,
                CHECKER_SIZE,
            );
            let _ = cr.fill();
        }
    }

    // The X is black, not the theme's text color, so it reads on the red squares in any theme.
    cr.set_source_rgb(0.0, 0.0, 0.0);
    cr.set_line_width(1.5);
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    cr.move_to(CROSS_INSET, CROSS_INSET);
    cr.line_to(width - CROSS_INSET, height - CROSS_INSET);
    cr.move_to(width - CROSS_INSET, CROSS_INSET);
    cr.line_to(CROSS_INSET, height - CROSS_INSET);
    let _ = cr.stroke();
    let _ = cr.restore();
}

/// The sub-title text to show, or `None` when it is empty after trimming.
fn visible_subtitle(subtitle: &str) -> Option<&str> {
    let trimmed = subtitle.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

/// The color with its transparency removed, for rows that do not allow alpha.
fn opaque(color: &gdk::RGBA) -> gdk::RGBA {
    gdk::RGBA::new(color.red(), color.green(), color.blue(), 1.0)
}

/// Swaps the extra style classes on a label: removes the ones added last time, adds `next`.
fn replace_classes(label: &gtk::Label, applied: &RefCell<Vec<String>>, next: &[&str]) {
    for class in applied.borrow().iter() {
        label.remove_css_class(class);
    }
    for class in next {
        label.add_css_class(class);
    }
    *applied.borrow_mut() = next.iter().map(|class| (*class).to_owned()).collect();
}

mod imp {
    use super::*;

    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/color_setting_row/color_setting_row.blp")]
    pub struct AkhColorSettingRow {
        #[template_child]
        pub title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub subtitle_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub clear_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub swatch_button: TemplateChild<gtk::ColorDialogButton>,
        #[template_child]
        pub cleared_mark: TemplateChild<gtk::DrawingArea>,
        pub allow_alpha: Cell<bool>,
        pub clearable: Cell<bool>,
        pub cleared: Cell<bool>,
        /// Set while the value is changed from code, which must not be reported as the user's.
        pub silent: Cell<bool>,
        pub title_classes: RefCell<Vec<String>>,
        pub subtitle_classes: RefCell<Vec<String>>,
        pub listeners: RefCell<Vec<Rc<dyn Fn(Option<gdk::RGBA>)>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhColorSettingRow {
        const NAME: &'static str = "AkhColorSettingRow";
        type Type = super::AkhColorSettingRow;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhColorSettingRow {
        fn constructed(&self) {
            self.parent_constructed();
            let row = self.obj();
            // A new row has no color yet, so it starts cleared.
            self.cleared.set(true);
            row.refresh();
            self.cleared_mark
                .set_draw_func(|_, cr, width, height| {
                    draw_cleared_mark(cr, f64::from(width), f64::from(height));
                });

            let weak = row.downgrade();
            self.swatch_button.connect_rgba_notify(move |_| {
                if let Some(row) = weak.upgrade() {
                    row.swatch_changed();
                }
            });
            let weak = row.downgrade();
            self.clear_button.connect_clicked(move |_| {
                if let Some(row) = weak.upgrade() {
                    row.set_cleared(true, true);
                }
            });
        }

        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhColorSettingRow {}
    impl BoxImpl for AkhColorSettingRow {}
}

glib::wrapper! {
    /// A title, an optional sub-title, an optional clear button and a color swatch button.
    pub struct AkhColorSettingRow(ObjectSubclass<imp::AkhColorSettingRow>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl AkhColorSettingRow {
    /// A row that is opaque, cannot be cleared and has no sub-title. It starts without a color.
    pub fn new(title: &str) -> Self {
        let row: Self = glib::Object::new();
        row.set_title(title);
        row
    }

    /// A row set up in one call, showing `hex` (or the cleared state for `None`).
    pub fn configured(title: &str, allow_alpha: bool, clearable: bool, hex: Option<&str>) -> Self {
        let row = Self::new(title);
        row.set_allow_alpha(allow_alpha);
        row.set_clearable(clearable);
        row.set_hex(hex);
        row
    }

    // --- Setup ---

    pub fn set_title(&self, title: &str) {
        let imp = self.imp();
        imp.title_label.set_label(title);
        self.update_property(&[gtk::accessible::Property::Label(title)]);
        imp.clear_button.set_tooltip_text(Some(&format!("Clear {title}")));
        imp.clear_button
            .update_property(&[gtk::accessible::Property::Label(&format!("Clear {title}"))]);
    }

    /// Sets the line under the title. The line is left out while the text is empty after trimming.
    pub fn set_subtitle(&self, subtitle: &str) {
        let imp = self.imp();
        match visible_subtitle(subtitle) {
            Some(text) => {
                imp.subtitle_label.set_label(text);
                imp.subtitle_label.set_visible(true);
                self.update_property(&[gtk::accessible::Property::Description(text)]);
            }
            None => {
                imp.subtitle_label.set_label("");
                imp.subtitle_label.set_visible(false);
            }
        }
    }

    /// Whether the user may choose a transparent color. The default is opaque.
    pub fn set_allow_alpha(&self, allow: bool) {
        let imp = self.imp();
        imp.allow_alpha.set(allow);
        if let Some(dialog) = imp.swatch_button.dialog() {
            dialog.set_with_alpha(allow);
        }
        if !allow {
            let current = opaque(&imp.swatch_button.rgba());
            self.set_swatch(&current);
        }
    }

    /// Whether the color can be cleared, which shows the clear button.
    pub fn set_clearable(&self, clearable: bool) {
        self.imp().clearable.set(clearable);
        self.refresh();
    }

    /// Adds style classes to the title, in place of the ones added before. The label keeps the
    /// ones it has by default.
    pub fn set_title_classes(&self, classes: &[&str]) {
        let imp = self.imp();
        replace_classes(&imp.title_label, &imp.title_classes, classes);
    }

    /// Adds style classes to the sub-title, in place of the ones added before. The sub-title keeps
    /// the standard `caption` and `dim-label`.
    pub fn set_subtitle_classes(&self, classes: &[&str]) {
        let imp = self.imp();
        replace_classes(&imp.subtitle_label, &imp.subtitle_classes, classes);
    }

    /// Sets Pango attributes on the title, for a one-off look that needs no style class.
    pub fn set_title_attributes(&self, attributes: Option<&pango::AttrList>) {
        self.imp().title_label.set_attributes(attributes);
    }

    /// Sets Pango attributes on the sub-title.
    pub fn set_subtitle_attributes(&self, attributes: Option<&pango::AttrList>) {
        self.imp().subtitle_label.set_attributes(attributes);
    }

    // --- Value ---

    /// The chosen color, or `None` when it is cleared.
    pub fn rgba(&self) -> Option<gdk::RGBA> {
        let imp = self.imp();
        (!imp.cleared.get()).then(|| imp.swatch_button.rgba())
    }

    /// The chosen color as `#rrggbb`, or `#rrggbbaa` when alpha is allowed and not full, or `None`
    /// when it is cleared.
    pub fn hex(&self) -> Option<String> {
        let color = self.rgba()?;
        Some(if self.imp().allow_alpha.get() {
            hex_alpha_from_rgba(&color)
        } else {
            hex_from_rgba(&color)
        })
    }

    /// Shows a color, or the cleared state for `None`, without reporting it as a choice.
    pub fn set_rgba(&self, color: Option<&gdk::RGBA>) {
        match color {
            Some(color) => {
                let color = if self.imp().allow_alpha.get() { color.clone() } else { opaque(color) };
                self.set_swatch(&color);
                self.set_cleared(false, false);
            }
            None => self.set_cleared(true, false),
        }
    }

    /// Like `set_rgba`, from a stored hex value. An empty or unreadable value shows as cleared.
    pub fn set_hex(&self, hex: Option<&str>) {
        match hex.map(str::trim).filter(|value| !value.is_empty()) {
            Some(value) => self.set_rgba(Some(&rgba_from_hex(value))),
            None => self.set_rgba(None),
        }
    }

    /// Runs `listener` with the new value when the user chooses a color or clears it.
    pub fn connect_changed(&self, listener: impl Fn(Option<gdk::RGBA>) + 'static) {
        self.imp().listeners.borrow_mut().push(Rc::new(listener));
    }

    /// Like `connect_changed`, with the value as stored hex (see `hex`).
    pub fn connect_hex_changed(&self, listener: impl Fn(Option<String>) + 'static) {
        let weak = self.downgrade();
        self.connect_changed(move |_| {
            if let Some(row) = weak.upgrade() {
                listener(row.hex());
            }
        });
    }

    // --- Internals ---

    fn set_swatch(&self, color: &gdk::RGBA) {
        let imp = self.imp();
        imp.silent.set(true);
        imp.swatch_button.set_rgba(color);
        imp.silent.set(false);
    }

    fn swatch_changed(&self) {
        if self.imp().silent.get() {
            return;
        }
        self.set_cleared(false, true);
    }

    /// Changes the cleared state and, when the user did it, reports the new value.
    fn set_cleared(&self, cleared: bool, report: bool) {
        let imp = self.imp();
        let was_cleared = imp.cleared.replace(cleared);
        self.refresh();
        if report && (cleared != was_cleared || !cleared) {
            let value = self.rgba();
            let listeners: Vec<_> = imp.listeners.borrow().clone();
            for listener in listeners {
                listener(value.clone());
            }
        }
    }

    /// Updates what depends on the cleared state: the clear button and how the swatch looks.
    fn refresh(&self) {
        let imp = self.imp();
        let cleared = imp.cleared.get();
        imp.clear_button.set_visible(imp.clearable.get());
        imp.clear_button.set_sensitive(!cleared);
        imp.cleared_mark.set_visible(cleared);
        imp.swatch_button.set_tooltip_text(cleared.then_some("No color"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_subtitle_is_left_out() {
        assert_eq!(visible_subtitle(""), None);
        assert_eq!(visible_subtitle("  \n\t "), None);
        assert_eq!(visible_subtitle("  Border  "), Some("Border"));
    }

    #[test]
    fn opaque_keeps_the_color_and_drops_the_transparency() {
        let color = opaque(&gdk::RGBA::new(0.2, 0.4, 0.6, 0.25));
        assert_eq!((color.red(), color.green(), color.blue(), color.alpha()), (0.2, 0.4, 0.6, 1.0));
    }

    #[gtk::test]
    fn a_new_row_is_cleared_until_a_color_is_set() {
        let row = AkhColorSettingRow::new("Border");
        assert_eq!(row.hex(), None);
        row.set_hex(Some("#336699"));
        assert_eq!(row.hex().as_deref(), Some("#336699"));
        row.set_hex(Some(""));
        assert_eq!(row.hex(), None);
    }

    #[gtk::test]
    fn the_row_is_opaque_unless_alpha_is_allowed() {
        let row = AkhColorSettingRow::new("Fill");
        row.set_rgba(Some(&gdk::RGBA::new(0.0, 0.0, 0.0, 0.5)));
        assert_eq!(row.hex().as_deref(), Some("#000000"));
        row.set_allow_alpha(true);
        row.set_rgba(Some(&gdk::RGBA::new(0.0, 0.0, 0.0, 0.5)));
        assert_eq!(row.hex().as_deref(), Some("#00000080"));
    }

    #[gtk::test]
    fn the_subtitle_line_and_clear_button_follow_their_settings() {
        let row = AkhColorSettingRow::new("Fill");
        let imp = row.imp();
        row.set_subtitle("  ");
        assert!(!imp.subtitle_label.is_visible());
        row.set_subtitle("Behind the text");
        assert!(imp.subtitle_label.is_visible());
        assert!(!imp.clear_button.is_visible());
        row.set_clearable(true);
        assert!(imp.clear_button.is_visible());
        assert!(!imp.clear_button.is_sensitive(), "nothing to clear yet");
        row.set_hex(Some("#ffffff"));
        assert!(imp.clear_button.is_sensitive());
    }

    #[gtk::test]
    fn changing_style_classes_replaces_the_ones_added_before() {
        let row = AkhColorSettingRow::new("Fill");
        row.set_subtitle_classes(&["error"]);
        row.set_subtitle_classes(&["success"]);
        let label = &row.imp().subtitle_label;
        assert!(label.has_css_class("success") && !label.has_css_class("error"));
        assert!(label.has_css_class("caption") && label.has_css_class("dim-label"));
    }

    #[gtk::test]
    fn only_user_changes_are_reported() {
        let row = AkhColorSettingRow::new("Fill");
        row.set_clearable(true);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = seen.clone();
        row.connect_changed(move |value| sink.borrow_mut().push(value.is_some()));
        row.set_hex(Some("#112233"));
        assert!(seen.borrow().is_empty(), "setting from code is silent");
        row.imp().clear_button.emit_clicked();
        assert_eq!(*seen.borrow(), vec![false]);
    }
}
