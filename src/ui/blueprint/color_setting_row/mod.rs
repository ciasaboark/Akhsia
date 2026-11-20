//! A settings row for choosing a color: a title with an optional sub-title on the left, and an
//! optional clear button and a color swatch button on the right.
//!
//! The row is meant for the detail panels and the app settings. It uses the standard libadwaita
//! style classes (the sub-title is `caption` and `dim-label`, the clear button is `flat` and
//! `circular`), and callers can add their own classes or Pango attributes to either line.
//!
//! The value is an `Option`: `None` means the color is cleared. The row can only be cleared when
//! it was set up as clearable. It is opaque unless alpha is allowed.
//!
//! The swatch is drawn here rather than by GTK's color button, so that its look is ours: a grey
//! checkerboard behind a color that is not fully opaque, and a red checkerboard for a cleared
//! color. Clicking it opens a `gtk::ColorDialog`; that call is the one thing to change
//! when the color picker is replaced.

use std::cell::{Cell, RefCell};
use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

use relm4::gtk::{self, gdk, glib, pango, prelude::*, subclass::prelude::*};

use crate::ui::workspace::page_layout::common::color::{hex_alpha_from_rgba, hex_from_rgba, rgba_from_hex};

/// The side of one square of the checkerboards.
const CHECKER_SIZE: f64 = 6.0;
/// The corner radius of the swatch.
const SWATCH_RADIUS: f64 = 3.0;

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

/// Clips to a rounded rectangle covering the whole swatch.
fn clip_rounded(cr: &gtk::cairo::Context, width: f64, height: f64) {
    let r = SWATCH_RADIUS;
    cr.new_sub_path();
    cr.arc(width - r, r, r, -FRAC_PI_2, 0.0);
    cr.arc(width - r, height - r, r, 0.0, FRAC_PI_2);
    cr.arc(r, height - r, r, FRAC_PI_2, PI);
    cr.arc(r, r, r, PI, 3.0 * FRAC_PI_2);
    cr.close_path();
    cr.clip();
}

/// Fills the whole swatch with a checkerboard of two colors, starting at the top left.
pub(crate) fn draw_checkerboard(
    cr: &gtk::cairo::Context,
    width: f64,
    height: f64,
    first: (f64, f64, f64),
    second: (f64, f64, f64),
) {
    let columns = (width / CHECKER_SIZE).ceil() as i32;
    let rows = (height / CHECKER_SIZE).ceil() as i32;
    for row in 0..rows {
        for column in 0..columns {
            let (red, green, blue) = if (row + column) % 2 == 0 { first } else { second };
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
}

/// Draws the swatch: the color over a grey checkerboard, or for `None` a red checkerboard.
pub(crate) fn draw_swatch(cr: &gtk::cairo::Context, width: f64, height: f64, color: Option<&gdk::RGBA>) {
    let _ = cr.save();
    clip_rounded(cr, width, height);
    match color {
        Some(color) => {
            // Shown behind every color, so only a color with some transparency shows it through.
            draw_checkerboard(cr, width, height, (0.80, 0.80, 0.80), (0.55, 0.55, 0.55));
            cr.set_source_rgba(
                f64::from(color.red()),
                f64::from(color.green()),
                f64::from(color.blue()),
                f64::from(color.alpha()),
            );
            cr.rectangle(0.0, 0.0, width, height);
            let _ = cr.fill();
        }
        None => {
            // Light and dark red, so a cleared color is told apart from a transparent one (grey
            // squares) by its color. The same in light and dark themes.
            draw_checkerboard(cr, width, height, (0.98, 0.76, 0.76), (0.72, 0.20, 0.20));
        }
    }
    let _ = cr.restore();

    // A hairline edge, so a very light color is still visibly a swatch.
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.25);
    cr.set_line_width(1.0);
    clip_rounded_path(cr, width, height);
    let _ = cr.stroke();
}

/// The rounded outline as a path, inset by half a line so the stroke stays inside the swatch.
fn clip_rounded_path(cr: &gtk::cairo::Context, width: f64, height: f64) {
    let (inset, r) = (0.5, SWATCH_RADIUS - 0.5);
    cr.new_sub_path();
    cr.arc(width - inset - r, inset + r, r, -FRAC_PI_2, 0.0);
    cr.arc(width - inset - r, height - inset - r, r, 0.0, FRAC_PI_2);
    cr.arc(inset + r, height - inset - r, r, FRAC_PI_2, PI);
    cr.arc(inset + r, inset + r, r, PI, 3.0 * FRAC_PI_2);
    cr.close_path();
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
        pub indicator_slot: TemplateChild<gtk::Box>,
        #[template_child]
        pub clear_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub swatch_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub swatch_area: TemplateChild<gtk::DrawingArea>,
        /// The color shown while the row is not cleared. It is kept while cleared, as the color
        /// the dialog starts from.
        pub color: RefCell<Option<gdk::RGBA>>,
        /// What the setting is when it has no color of its own. When there is one, the row shows
        /// it for a cleared value and offers to reset to it instead of to nothing.
        pub default_color: RefCell<Option<gdk::RGBA>>,
        pub allow_alpha: Cell<bool>,
        pub clearable: Cell<bool>,
        pub cleared: Cell<bool>,
        /// Whether the row keeps its reset button out, because something else resets it.
        pub reset_hidden: Cell<bool>,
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

            let weak = row.downgrade();
            self.swatch_area.set_draw_func(move |_, cr, width, height| {
                if let Some(row) = weak.upgrade() {
                    let imp = row.imp();
                    let color = imp.color.borrow();
                    let default = imp.default_color.borrow();
                    let shown = if imp.cleared.get() { default.as_ref() } else { color.as_ref() };
                    draw_swatch(cr, f64::from(width), f64::from(height), shown);
                }
            });
            let weak = row.downgrade();
            self.swatch_button.connect_clicked(move |_| {
                if let Some(row) = weak.upgrade() {
                    row.choose_color();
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
        imp.swatch_button
            .update_property(&[gtk::accessible::Property::Label(&format!("Choose {title}"))]);
        self.refresh();
    }

    /// Gives the color the setting has while it has none of its own, such as the theme's. The row
    /// then shows that color for a cleared value, starts the color dialog from it, and its button
    /// resets the setting instead of clearing it. `None` or an unreadable value removes it.
    pub fn set_default_hex(&self, hex: Option<&str>) {
        let color = hex.map(str::trim).filter(|value| !value.is_empty()).map(rgba_from_hex);
        let color = color.map(|color| if self.imp().allow_alpha.get() { color } else { opaque(&color) });
        *self.imp().default_color.borrow_mut() = color;
        self.refresh();
    }

    /// Puts a marker for a value the user changed in front of the title, and takes away the row's own
    /// reset button, since the marker resets the value.
    pub fn set_indicator(&self, indicator: &impl IsA<gtk::Widget>) {
        let imp = self.imp();
        imp.indicator_slot.append(indicator);
        imp.indicator_slot.set_visible(true);
        // The marker is close to the title, not a full space away from it.
        self.set_spacing(4);
        // The line under the title says where the value comes from, in the ordinary text colour.
        imp.subtitle_label.remove_css_class("dim-label");
        imp.reset_hidden.set(true);
        self.refresh();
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
        if !allow {
            let current = imp.color.borrow().as_ref().map(opaque);
            *imp.color.borrow_mut() = current;
            imp.swatch_area.queue_draw();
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
        if imp.cleared.get() { None } else { imp.color.borrow().clone() }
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
                self.store_color(color);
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

    /// Keeps a color for the swatch, without transparency unless the row allows it.
    fn store_color(&self, color: &gdk::RGBA) {
        let imp = self.imp();
        let color = if imp.allow_alpha.get() { color.clone() } else { opaque(color) };
        *imp.color.borrow_mut() = Some(color);
    }

    /// Opens the color dialog. This is the only place that depends on the color picker in use.
    fn choose_color(&self) {
        let imp = self.imp();
        let parent = self.root().and_downcast::<gtk::Window>();
        // A cleared row starts the dialog from the default, when there is one.
        let start = self.rgba().or_else(|| imp.default_color.borrow().clone());
        let weak = self.downgrade();
        crate::ui::color_picker::choose_color(
            parent.as_ref(),
            &imp.title_label.label(),
            start.as_ref(),
            imp.allow_alpha.get(),
            move |color| {
                // Cancelling the dialog never gets here, so it changes nothing.
                if let Some(row) = weak.upgrade() {
                    row.store_color(&color);
                    row.set_cleared(false, true);
                }
            },
        );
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

    /// Updates what depends on the cleared state: the clear button, the tooltip and the swatch.
    fn refresh(&self) {
        let imp = self.imp();
        let cleared = imp.cleared.get();
        let has_default = imp.default_color.borrow().is_some();
        // The button is there only when there is a color of its own to take away.
        imp.clear_button.set_visible((imp.clearable.get() || has_default) && !cleared && !imp.reset_hidden.get());
        imp.clear_button.set_sensitive(!cleared);
        let (verb, icon) = if has_default { ("Reset", "edit-undo-symbolic") } else { ("Clear", "edit-clear-all-symbolic") };
        imp.clear_button.set_icon_name(icon);
        let action = format!("{verb} {}", imp.title_label.label());
        imp.clear_button.set_tooltip_text(Some(&action));
        imp.clear_button.update_property(&[gtk::accessible::Property::Label(&action)]);
        imp.swatch_button.set_tooltip_text(cleared.then_some(if has_default { "Default" } else { "No color" }));
        imp.swatch_area.queue_draw();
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
    fn a_row_with_a_default_resets_instead_of_clearing_and_shows_the_default() {
        let row = AkhColorSettingRow::configured("Grid", false, false, Some("#112233"));
        assert!(!row.imp().clear_button.is_visible(), "nothing to clear to");
        row.set_default_hex(Some("#ABCDEF"));
        let button = &row.imp().clear_button;
        assert!(button.is_visible(), "a default can be reset to, and there is a color to reset");
        assert_eq!(button.tooltip_text().as_deref(), Some("Reset Grid"));
        assert_eq!(button.icon_name().as_deref(), Some("edit-undo-symbolic"));
        let seen = Rc::new(RefCell::new(Vec::new()));
        {
            let seen = seen.clone();
            row.connect_hex_changed(move |hex| seen.borrow_mut().push(hex));
        }
        button.emit_clicked();
        assert_eq!(*seen.borrow(), vec![None], "reset reports no color of its own");
        assert_eq!(row.hex(), None);
        assert!(!button.is_visible(), "nothing left to reset once it is the default");
        assert_eq!(row.imp().swatch_button.tooltip_text().as_deref(), Some("Default"));
        row.set_default_hex(None);
        assert_eq!(button.tooltip_text().as_deref(), Some("Clear Grid"));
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
        assert!(!imp.clear_button.is_visible(), "nothing to clear yet");
        row.set_hex(Some("#ffffff"));
        assert!(imp.clear_button.is_visible() && imp.clear_button.is_sensitive());
        row.set_indicator(&gtk::Button::new());
        assert!(!imp.clear_button.is_visible(), "a marker beside the title resets it instead");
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

    #[gtk::test]
    fn the_cleared_swatch_draws_across_its_whole_width() {
        // Every column of pixels, the edge ones included, is painted: no stripe is left bare.
        let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 48, 28).unwrap();
        let cr = gtk::cairo::Context::new(&surface).unwrap();
        draw_swatch(&cr, 48.0, 28.0, None);
        drop(cr);
        let mut surface = surface;
        let stride = surface.stride() as usize;
        let data = surface.data().unwrap();
        let alpha_at = |x: usize, y: usize| data[y * stride + x * 4 + 3];
        for y in 3..25 {
            assert_eq!(alpha_at(0, y), 255, "left edge, row {y}");
            assert_eq!(alpha_at(47, y), 255, "right edge, row {y}");
        }
    }
}
