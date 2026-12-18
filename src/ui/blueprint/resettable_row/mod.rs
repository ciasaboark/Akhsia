//! A settings row whose value can be taken away, and the rows for each kind of control built on it.
//!
//! The row is made of a marker, a title, a subtitle, a control and a warning. The marker is a dot while the
//! setting has a value of its own, and an undo button while the row is hovered or has focus. It is in front of the
//! title, and takes no room while there is nothing to undo. The title is bold, the subtitle is small, and the
//! warning is smaller. The subtitle is cut off with an ellipsis and shows its whole text as a tooltip, unless it
//! is set to wrap; the warning wraps unless it is set to be cut off. Each part is a label that the caller can
//! style. The warning is under everything, as wide as the row, and slides in and out.
//!
//! Where the control goes depends on its size ([`ControlPlacement`]):
//!
//! ```text
//! TitleLine (a control no taller than 28 pixels)    Side (a taller control)        Below (a field)
//! <marker> <title>                  [control]       <marker> <title>      [control] <marker> <title>
//! <subtitle>                                        <subtitle>                      <subtitle>
//! <warning>                                         <warning>                       [control        ]
//!                                                                                   <warning>
//! ```
//!
//! While the control has focus the whole row is outlined, as libadwaita's rows are, and the control draws no
//! outline of its own.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub use controls::{ResettableColorRow, ResettableDropDownRow, ResettableSwitchRow, ResettableTextRow};

use relm4::gtk::{self, glib, pango, prelude::*, subclass::prelude::*};

use crate::ui::workspace::page_layout::editor::widgets::style_indicator::StyleIndicator;

mod controls;

/// How long the marker and the warning take to slide, in milliseconds.
const SLIDE_MS: u32 = 150;

/// Adds the styles of the row's parts to the display, once.
fn install_css() {
    thread_local! {
        static INSTALLED: Cell<bool> = const { Cell::new(false) };
    }
    if INSTALLED.with(|installed| installed.replace(true)) {
        return;
    }
    let Some(display) = gtk::gdk::Display::default() else { return };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(
        "
        label.akh-resettable-title { font-weight: 700; }
        label.akh-resettable-subtitle { font-size: 0.9em; }
        label.akh-resettable-warning { font-size: 0.8em; }
        /* A text typed under a title has no box around it, as in libadwaita's entry rows: the pencil at its end
           and the outline of the row while it has focus show that it can be written in. */
        entry.akh-resettable-entry-plain,
        entry.akh-resettable-entry-plain:focus-within {
            background: none;
            border: none;
            box-shadow: none;
            outline: none;
            padding-left: 0;
            padding-right: 0;
        }
        entry.akh-resettable-entry {
            min-height: 28px;
            padding-top: 0;
            padding-bottom: 0;
        }
        dropdown.akh-resettable-dropdown > button {
            min-height: 28px;
            padding: 0 6px;
            background: none;
            box-shadow: none;
            font-weight: 400;
        }
        dropdown.akh-resettable-dropdown > button:hover {
            background: alpha(currentColor, 0.1);
        }
        button.akh-resettable-swatch {
            min-width: 48px;
            min-height: 28px;
            padding: 0;
        }
        spinbutton.akh-resettable-spin,
        spinbutton.akh-resettable-spin:focus-within,
        spinbutton.akh-resettable-spin > text:focus-within {
            background: none;
            border: none;
            box-shadow: none;
            outline: none;
            padding: 0;
            min-height: 0;
        }
        /* The same wash libadwaita gives a row that can be activated: a share of the text colour of the theme. */
        row.akh-resettable-line:hover {
            background-color: color-mix(in srgb, currentColor 4%, transparent);
        }
        row.akh-resettable-line:active {
            background-color: color-mix(in srgb, currentColor 8%, transparent);
        }
        row.akh-row-focused {
            outline: 2px solid alpha(@accent_bg_color, 0.8);
            outline-offset: -2px;
        }
        spinbutton.akh-resettable-spin > text {
            min-width: 2em;
            padding: 0 6px;
            background: none;
            box-shadow: none;
        }
        spinbutton.akh-resettable-spin > button {
            min-width: 28px;
            min-height: 28px;
            padding: 0;
            border-radius: 9999px;
            background: alpha(currentColor, 0.1);
            border: none;
            box-shadow: none;
        }
        spinbutton.akh-resettable-spin > button {
            margin-left: 6px;
        }
        spinbutton.akh-resettable-spin > button:hover {
            background: alpha(currentColor, 0.18);
        }
        ",
    );
    gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
}

/// The height of a control that sits on the title line, in pixels.
pub const CONTROL_HEIGHT: i32 = 28;

/// Where the control of a row is put.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ControlPlacement {
    /// At the right of the title, on the title line. The subtitle has the whole width of the row under them.
    /// For a control that is no taller than [`CONTROL_HEIGHT`].
    #[default]
    TitleLine,
    /// In a container of its own at the top right, with the title and subtitle in a container on its left. The
    /// subtitle is cut off where it meets the control. For a taller control.
    Side,
    /// Under the subtitle, as wide as the row. For a text field.
    Below,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct AkhResettableRow {
        pub grid: gtk::Grid,
        /// The title line and the subtitle, which are on the left.
        pub left: gtk::Box,
        pub title_line: gtk::Box,
        pub marker_slot: gtk::Revealer,
        pub title: gtk::Label,
        pub subtitle: gtk::Label,
        pub warning: gtk::Label,
        pub warning_slot: gtk::Revealer,
        pub control: RefCell<Option<gtk::Widget>>,
        pub placement: Cell<ControlPlacement>,
        pub(crate) indicator: RefCell<Option<StyleIndicator>>,
        pub reserve_marker_space: Cell<bool>,
        pub owned: Cell<bool>,
        /// What a click on the row, anywhere but on a control, does: the control gets focus, the switch turns,
        /// the list opens.
        pub on_activate: RefCell<Option<Rc<dyn Fn()>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhResettableRow {
        const NAME: &'static str = "AkhResettableRow";
        type Type = super::AkhResettableRow;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for AkhResettableRow {
        fn constructed(&self) {
            self.parent_constructed();
            install_css();
            let row = self.obj();
            row.set_orientation(gtk::Orientation::Vertical);
            // libadwaita leaves 6 pixels between the title and the control of its rows.
            self.grid.set_column_spacing(6);
            self.grid.set_row_spacing(2);
            self.grid.set_hexpand(true);
            self.left.set_orientation(gtk::Orientation::Vertical);
            self.left.set_spacing(2);
            self.left.set_hexpand(true);
            self.left.set_valign(gtk::Align::Start);
            self.title_line.set_orientation(gtk::Orientation::Horizontal);
            self.title_line.set_spacing(4);
            self.title_line.append(&self.marker_slot);
            self.title_line.append(&self.title);
            self.left.append(&self.title_line);

            self.marker_slot.set_transition_type(gtk::RevealerTransitionType::SlideRight);
            self.marker_slot.set_transition_duration(SLIDE_MS);
            self.marker_slot.set_valign(gtk::Align::Start);
            self.marker_slot.set_visible(false);

            self.title.add_css_class("akh-resettable-title");
            self.title.set_xalign(0.0);
            self.title.set_valign(gtk::Align::Center);
            self.title.set_hexpand(true);
            self.title.set_wrap(true);
            self.title.set_wrap_mode(pango::WrapMode::WordChar);

            self.subtitle.add_css_class("akh-resettable-subtitle");
            self.subtitle.set_xalign(0.0);
            // Room between the title line, which may hold a control, and the subtitle under it.
            self.subtitle.set_margin_top(4);
            self.subtitle.set_hexpand(true);
            self.subtitle.set_visible(false);
            self.subtitle.set_ellipsize(pango::EllipsizeMode::End);

            self.warning.add_css_class("akh-resettable-warning");
            self.warning.set_xalign(0.0);
            self.warning.set_wrap(true);
            self.warning.set_wrap_mode(pango::WrapMode::WordChar);
            self.warning_slot.set_transition_type(gtk::RevealerTransitionType::SlideDown);
            self.warning_slot.set_transition_duration(SLIDE_MS);
            self.warning_slot.set_child(Some(&self.warning));

            row.append(&self.grid);
            row.layout();
        }

        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhResettableRow {}
    impl BoxImpl for AkhResettableRow {}
}

glib::wrapper! {
    /// A row with a title, a subtitle, a warning, a control, and a marker that undoes a value.
    pub struct AkhResettableRow(ObjectSubclass<imp::AkhResettableRow>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl AkhResettableRow {
    /// A row with a title and nothing else.
    pub fn new(title: &str) -> Self {
        let row: Self = glib::Object::new();
        row.set_title(title);
        row
    }

    pub fn set_title(&self, title: &str) {
        self.imp().title.set_label(title);
        self.update_property(&[gtk::accessible::Property::Label(title)]);
    }

    /// Sets the line under the title. It is left out while the text is empty after trimming.
    pub fn set_subtitle(&self, subtitle: &str) {
        let imp = self.imp();
        let text = subtitle.trim();
        imp.subtitle.set_label(text);
        imp.subtitle.set_visible(!text.is_empty());
        self.refresh_tooltips();
        self.layout();
    }

    /// Whether the subtitle wraps. It is cut off with an ellipsis otherwise, and its whole text is the tooltip.
    pub fn set_subtitle_wrap(&self, wrap: bool) {
        let label = &self.imp().subtitle;
        label.set_wrap(wrap);
        label.set_wrap_mode(pango::WrapMode::WordChar);
        label.set_ellipsize(if wrap { pango::EllipsizeMode::None } else { pango::EllipsizeMode::End });
        self.refresh_tooltips();
    }

    /// Sets the warning under the row, or takes it away, with a slide.
    pub fn set_warning(&self, warning: Option<&str>) {
        let imp = self.imp();
        let text = warning.map(str::trim).filter(|text| !text.is_empty());
        if let Some(text) = text {
            imp.warning.set_label(text);
        }
        imp.warning_slot.set_reveal_child(text.is_some());
        self.refresh_tooltips();
    }

    /// Whether the warning wraps. It is cut off with an ellipsis otherwise, and its whole text is the tooltip.
    pub fn set_warning_wrap(&self, wrap: bool) {
        let label = &self.imp().warning;
        label.set_wrap(wrap);
        label.set_wrap_mode(pango::WrapMode::WordChar);
        label.set_ellipsize(if wrap { pango::EllipsizeMode::None } else { pango::EllipsizeMode::End });
        self.refresh_tooltips();
    }

    /// Puts the control in the row, in place of the one before.
    pub fn set_control(&self, control: &impl IsA<gtk::Widget>) {
        let imp = self.imp();
        if let Some(old) = imp.control.borrow_mut().take() {
            imp.grid.remove(&old);
        }
        *imp.control.borrow_mut() = Some(control.clone().upcast());
        // While the control has focus the whole row is outlined, not only the control.
        let focus = gtk::EventControllerFocus::new();
        let weak = self.downgrade();
        focus.connect_contains_focus_notify(move |controller| {
            let Some(row) = weak.upgrade() else { return };
            if let Some(line) = row.ancestor(gtk::ListBoxRow::static_type()).or_else(|| Some(row.clone().upcast())) {
                if controller.contains_focus() {
                    line.add_css_class("akh-row-focused");
                } else {
                    line.remove_css_class("akh-row-focused");
                }
            }
        });
        control.add_controller(focus);
        self.layout();
    }

    /// Where the control goes. It is on the title line by default.
    pub fn set_control_placement(&self, placement: ControlPlacement) {
        self.imp().placement.set(placement);
        self.layout();
    }

    /// Sets what activating the row does: a click anywhere on it that no control took.
    pub fn set_on_activate(&self, activate: impl Fn() + 'static) {
        *self.imp().on_activate.borrow_mut() = Some(Rc::new(activate));
    }

    /// Does what clicking on the row does.
    pub fn activate_control(&self) {
        let activate = self.imp().on_activate.borrow().clone();
        if let Some(activate) = activate {
            activate();
        }
    }

    /// Where the control is put now.
    pub fn control_placement(&self) -> ControlPlacement {
        self.imp().placement.get()
    }

    /// Whether the marker keeps its room while there is nothing to undo, so that the title does not move when a
    /// value is set. By default it takes no room until then.
    pub fn set_marker_reserves_space(&self, reserve: bool) {
        self.imp().reserve_marker_space.set(reserve);
        self.refresh_marker();
    }

    /// Puts a marker in front of the title. `set_owned` tells it whether there is a value to undo.
    pub(crate) fn set_indicator(&self, indicator: &StyleIndicator) {
        let imp = self.imp();
        imp.marker_slot.set_child(Some(indicator.widget()));
        indicator.watch(self);
        *imp.indicator.borrow_mut() = Some(indicator.clone());
        imp.marker_slot.set_visible(true);
        self.refresh_marker();
    }

    /// Tells the row whether the setting has a value of its own: the marker shows, and slides in if it was not.
    pub fn set_owned(&self, owned: bool) {
        let imp = self.imp();
        imp.owned.set(owned);
        if let Some(indicator) = imp.indicator.borrow().as_ref() {
            indicator.set_own(owned);
        }
        self.refresh_marker();
    }

    /// The labels of the parts, for styling them: font, colour, size, or anything a style class does.
    pub fn title_label(&self) -> gtk::Label {
        self.imp().title.clone()
    }

    pub fn subtitle_label(&self) -> gtk::Label {
        self.imp().subtitle.clone()
    }

    pub fn warning_label(&self) -> gtk::Label {
        self.imp().warning.clone()
    }

    /// Whether the warning is shown, for tests.
    pub fn warning_is_shown(&self) -> bool {
        self.imp().warning_slot.reveals_child()
    }

    /// Whether the marker is shown, for tests.
    pub fn marker_is_shown(&self) -> bool {
        self.imp().marker_slot.reveals_child()
    }

    fn refresh_marker(&self) {
        let imp = self.imp();
        imp.marker_slot.set_reveal_child(imp.owned.get() || imp.reserve_marker_space.get());
    }

    /// A part that is cut off shows its whole text when the pointer rests on it.
    fn refresh_tooltips(&self) {
        let imp = self.imp();
        for label in [&imp.subtitle, &imp.warning] {
            let cut = !label.wraps() && label.ellipsize() != pango::EllipsizeMode::None;
            let text = label.label();
            label.set_tooltip_text((cut && !text.is_empty()).then_some(text.as_str()));
        }
    }

    /// Puts the parts in their places, as [`ControlPlacement`] shows.
    fn layout(&self) {
        let imp = self.imp();
        let grid = &imp.grid;
        for part in [imp.left.upcast_ref::<gtk::Widget>(), imp.warning_slot.upcast_ref()] {
            if part.parent().is_some() {
                grid.remove(part);
            }
        }
        if imp.subtitle.parent().is_some() {
            imp.subtitle.unparent();
        }
        if let Some(control) = imp.control.borrow().as_ref()
            && control.parent().is_some()
        {
            grid.remove(control);
        }
        let control = imp.control.borrow().clone();
        let line;
        // On the title line the control may grow to the left as far as it needs, and keeps this much room between
        // itself and the title. Beside the title and subtitle the space is what libadwaita leaves.
        grid.set_column_spacing(if imp.placement.get() == ControlPlacement::TitleLine { 12 } else { 6 });
        match imp.placement.get() {
            ControlPlacement::TitleLine => {
                grid.attach(&imp.left, 0, 0, 1, 1);
                if let Some(control) = &control {
                    control.set_hexpand(false);
                    control.set_halign(gtk::Align::End);
                    control.set_valign(gtk::Align::Center);
                    grid.attach(control, 1, 0, 1, 1);
                }
                grid.attach(&imp.subtitle, 0, 1, 2, 1);
                line = 2;
            }
            ControlPlacement::Side => {
                imp.left.append(&imp.subtitle);
                grid.attach(&imp.left, 0, 0, 1, 1);
                if let Some(control) = &control {
                    control.set_hexpand(false);
                    control.set_halign(gtk::Align::End);
                    control.set_valign(gtk::Align::Start);
                    grid.attach(control, 1, 0, 1, 1);
                }
                line = 1;
            }
            ControlPlacement::Below => {
                imp.left.append(&imp.subtitle);
                grid.attach(&imp.left, 0, 0, 2, 1);
                line = if control.is_some() { 2 } else { 1 };
                if let Some(control) = &control {
                    control.set_hexpand(true);
                    control.set_halign(gtk::Align::Fill);
                    grid.attach(control, 0, 1, 2, 1);
                }
            }
        }
        grid.attach(&imp.warning_slot, 0, line, 2, 1);
    }
}

/// Puts a resettable row in a card row of the list, as wide as the card, that lights up under the pointer, as
/// libadwaita's rows do, and does what the row does when it is clicked anywhere.
pub fn resettable_card_row(child: &AkhResettableRow) -> adw::PreferencesRow {
    install_css();
    let line = adw::PreferencesRow::new();
    line.set_activatable(false);
    line.add_css_class("akh-resettable-line");
    child.set_margin_top(8);
    child.set_margin_bottom(8);
    child.set_margin_start(12);
    child.set_margin_end(12);
    line.set_child(Some(child));
    // The press shows as the row being pushed in, and the release does what the row does. A control that
    // takes the click for itself keeps it, so only a click on the rest of the row gets here.
    let click = gtk::GestureClick::new();
    let weak = line.downgrade();
    click.connect_pressed(move |_, _, _, _| {
        if let Some(line) = weak.upgrade() {
            line.set_state_flags(gtk::StateFlags::ACTIVE, false);
        }
    });
    let (weak, row) = (line.downgrade(), child.downgrade());
    click.connect_released(move |_, _, _, _| {
        if let Some(line) = weak.upgrade() {
            line.unset_state_flags(gtk::StateFlags::ACTIVE);
        }
        if let Some(row) = row.upgrade() {
            row.activate_control();
        }
    });
    let weak = line.downgrade();
    click.connect_cancel(move |_, _| {
        if let Some(line) = weak.upgrade() {
            line.unset_state_flags(gtk::StateFlags::ACTIVE);
        }
    });
    line.add_controller(click);
    line
}

/// Makes a field grow with what is typed in it, from `least` characters wide, so that a long number is not cut
/// off. The row gives the field the room it asks for, up to the width of the row.
fn grow_with_text<E: IsA<gtk::Editable>>(editable: &E, least: i32) {
    let fit = move |editable: &E| {
        let characters = i32::try_from(editable.text().chars().count()).unwrap_or(i32::MAX);
        editable.set_width_chars(least.max(characters.saturating_add(1)));
    };
    fit(editable);
    editable.connect_changed(fit);
}

/// A row with a number: a spin button as the control. Built on [`AkhResettableRow`], which it dereferences to.
#[derive(Clone)]
pub struct ResettableSpinRow {
    row: AkhResettableRow,
    spin: gtk::SpinButton,
    silent: Rc<Cell<bool>>,
}

impl std::ops::Deref for ResettableSpinRow {
    type Target = AkhResettableRow;

    fn deref(&self) -> &AkhResettableRow {
        &self.row
    }
}

impl ResettableSpinRow {
    /// A row for a number from `min` to `max`, with `digits` places after the point.
    pub fn new(title: &str, value: f64, min: f64, max: f64, step: f64, digits: u32) -> Self {
        let row = AkhResettableRow::new(title);
        let spin = gtk::SpinButton::with_range(min, max, step);
        spin.set_digits(digits);
        spin.set_value(value);
        spin.set_valign(gtk::Align::Center);
        spin.add_css_class("akh-resettable-spin");
        spin.set_size_request(-1, CONTROL_HEIGHT);
        // The field grows with the number typed in it.
        grow_with_text(&spin, 3);
        let weak = spin.downgrade();
        row.set_on_activate(move || {
            if let Some(spin) = weak.upgrade() {
                spin.grab_focus();
            }
        });
        spin.update_property(&[gtk::accessible::Property::Label(title)]);
        row.set_control(&spin);
        Self { row, spin, silent: Rc::new(Cell::new(false)) }
    }

    /// The number in the control.
    #[cfg(test)]
    pub fn value(&self) -> f64 {
        self.spin.value()
    }

    /// Shows a number without reporting it as a change.
    #[cfg(test)]
    pub fn set_value(&self, value: f64) {
        self.silent.set(true);
        self.spin.set_value(value);
        self.silent.set(false);
    }

    /// Runs `listener` with the number each time the user changes it.
    pub fn connect_value_changed(&self, listener: impl Fn(f64) + 'static) {
        let silent = self.silent.clone();
        self.spin.connect_value_changed(move |spin| {
            if !silent.get() {
                listener(spin.value());
            }
        });
    }

    /// The spin button, for focus and key handling.
    #[cfg(test)]
    pub fn spin_button(&self) -> gtk::SpinButton {
        self.spin.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gtk::test]
    fn the_subtitle_stays_in_the_left_container_and_the_control_is_alone_at_the_top_right() {
        let row = AkhResettableRow::new("Padding");
        let control = gtk::Button::with_label("Control");
        row.set_control(&control);
        row.set_control_placement(ControlPlacement::Side);
        let grid = &row.imp().grid;
        let left = row.imp().left.clone();
        assert!(!row.subtitle_label().is_visible());
        row.set_subtitle("Space around the chart");
        assert!(row.subtitle_label().is_visible());
        assert_eq!(row.subtitle_label().parent().as_ref(), Some(left.upcast_ref::<gtk::Widget>()), "under the title, on the left");
        let (column, line, width, height) = grid.query_child(&control);
        assert_eq!((column, line, width, height), (1, 0, 1, 1), "in a container of its own on the right");
        assert_eq!(control.valign(), gtk::Align::Start, "at the top, not centred");
        assert_eq!(control.halign(), gtk::Align::End);
        assert_eq!(grid.query_child(&left).0, 0);
        assert!(!row.warning_is_shown());
        row.set_warning(Some("Theme default"));
        assert!(row.warning_is_shown());
        assert_eq!(row.warning_label().label(), "Theme default");
        let (_, warning_line, warning_width, _) = grid.query_child(&row.imp().warning_slot);
        assert_eq!((warning_line, warning_width), (1, 2), "under both, as wide as the row");
        row.set_warning(None);
        assert!(!row.warning_is_shown());
    }

    #[gtk::test]
    fn a_compact_control_is_on_the_title_line_and_the_subtitle_has_the_whole_row() {
        let row = AkhResettableRow::new("Show");
        let control = gtk::Switch::new();
        row.set_control(&control);
        row.set_subtitle("Shows the legend");
        let grid = &row.imp().grid;
        assert_eq!(row.control_placement(), ControlPlacement::TitleLine, "the default");
        assert_eq!(grid.query_child(&control).0, 1);
        assert_eq!(grid.query_child(&control).1, 0);
        let (column, line, width, _) = grid.query_child(&row.subtitle_label());
        assert_eq!((column, line, width), (0, 1, 2), "under the title and the control, as wide as the row");
        let (_, warning_line, _, _) = grid.query_child(&row.imp().warning_slot);
        assert_eq!(warning_line, 2);
    }

    #[gtk::test]
    fn a_text_field_can_go_under_the_subtitle_as_wide_as_the_row() {
        let row = AkhResettableRow::new("Title");
        row.set_subtitle("Leave empty for no title");
        let field = gtk::Entry::new();
        row.set_control(&field);
        row.set_control_placement(ControlPlacement::Below);
        let grid = &row.imp().grid;
        let (column, line, width, _) = grid.query_child(&field);
        assert_eq!((column, line, width), (0, 1, 2));
        assert!(field.hexpands());
        let (_, warning_line, _, _) = grid.query_child(&row.imp().warning_slot);
        assert_eq!(warning_line, 2);
    }

    #[gtk::test]
    fn a_cut_off_part_has_its_whole_text_as_a_tooltip_and_a_wrapped_one_has_none() {
        let row = AkhResettableRow::new("Rotation");
        row.set_subtitle("Degrees; tilt the labels when they are long");
        let subtitle = row.subtitle_label();
        assert_eq!(subtitle.tooltip_text().as_deref(), Some("Degrees; tilt the labels when they are long"), "cut off by default");
        row.set_subtitle_wrap(true);
        assert_eq!(subtitle.tooltip_text(), None);
        row.set_warning(Some("Set by Axes"));
        assert_eq!(row.warning_label().tooltip_text(), None, "the warning wraps by default");
        row.set_warning_wrap(false);
        assert_eq!(row.warning_label().tooltip_text().as_deref(), Some("Set by Axes"));
    }

    #[gtk::test]
    fn the_marker_takes_no_room_until_there_is_a_value_unless_it_is_made_to() {
        let row = AkhResettableRow::new("Size");
        let undone = Rc::new(Cell::new(0));
        let sink = undone.clone();
        let indicator = StyleIndicator::new(false, "Reset", move || sink.set(sink.get() + 1));
        row.set_indicator(&indicator);
        assert!(!row.marker_is_shown());
        row.set_owned(true);
        assert!(row.marker_is_shown());
        indicator.widget().emit_clicked();
        assert_eq!(undone.get(), 1);
        row.set_owned(false);
        assert!(!row.marker_is_shown());
        row.set_marker_reserves_space(true);
        assert!(row.marker_is_shown(), "keeps its room");
    }

    #[gtk::test]
    fn the_spin_row_reports_what_the_user_does_and_nothing_for_what_code_does() {
        let row = ResettableSpinRow::new("Padding", 5.0, 0.0, 100.0, 1.0, 0);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = seen.clone();
        row.connect_value_changed(move |value| sink.borrow_mut().push(value));
        row.set_value(9.0);
        assert!(seen.borrow().is_empty());
        assert_eq!(row.value(), 9.0);
        row.spin_button().set_value(12.0);
        assert_eq!(*seen.borrow(), vec![12.0]);
    }

    #[gtk::test]
    fn while_the_control_has_focus_the_whole_row_is_outlined_and_not_only_the_control() {
        let row = ResettableSpinRow::new("Padding", 5.0, 0.0, 100.0, 1.0, 0);
        let line = gtk::ListBoxRow::new();
        line.set_child(Some(&*row));
        let list = gtk::ListBox::new();
        list.append(&line);
        let window = gtk::Window::builder().child(&list).build();
        window.present();
        let pump = || {
            let until = std::time::Instant::now() + std::time::Duration::from_millis(300);
            while std::time::Instant::now() < until {
                glib::MainContext::default().iteration(false);
            }
        };
        pump();
        row.spin_button().grab_focus();
        pump();
        assert!(line.has_css_class("akh-row-focused"), "the line the row is in is outlined");
        gtk::prelude::GtkWindowExt::set_focus(&window, None::<&gtk::Widget>);
        pump();
        assert!(!line.has_css_class("akh-row-focused"));
    }

    #[gtk::test]
    fn clicking_a_card_row_does_what_the_row_does_and_pushes_it_in_while_pressed() {
        let row = AkhResettableRow::new("Show");
        let count = Rc::new(Cell::new(0));
        let sink = count.clone();
        row.set_on_activate(move || sink.set(sink.get() + 1));
        let line = resettable_card_row(&row);
        assert!(line.has_css_class("akh-resettable-line"));
        let gesture = {
            let controllers = line.observe_controllers();
            (0..controllers.n_items()).find_map(|index| controllers.item(index).and_then(|item| item.downcast::<gtk::GestureClick>().ok())).expect("the row takes clicks")
        };
        gesture.emit_by_name::<()>("pressed", &[&1i32, &0f64, &0f64]);
        assert!(line.state_flags().contains(gtk::StateFlags::ACTIVE), "shown pushed in while pressed");
        gesture.emit_by_name::<()>("released", &[&1i32, &0f64, &0f64]);
        assert!(!line.state_flags().contains(gtk::StateFlags::ACTIVE));
        assert_eq!(count.get(), 1);
    }

    #[gtk::test]
    fn a_number_field_grows_with_what_is_typed_in_it() {
        let row = ResettableSpinRow::new("Padding", 5.0, 0.0, 1_000_000_000.0, 1.0, 0);
        let spin = row.spin_button();
        let small = spin.measure(gtk::Orientation::Horizontal, -1).1;
        spin.set_value(999_999_999.0);
        let large = spin.measure(gtk::Orientation::Horizontal, -1).1;
        assert!(large > small, "a long number shows whole: {small} then {large}");
        assert_eq!(row.imp().grid.column_spacing(), 12, "room between the title and the control");
    }
}
