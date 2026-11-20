//! The rows for each kind of control, built on [`AkhResettableRow`]: a switch, a drop-down, a colour and a text
//! or number typed in. Each reports what the user does and nothing for what code does, and dereferences to the
//! base row for the marker, the subtitle and the warning.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, gdk, pango, prelude::*};

use super::{AkhResettableRow, CONTROL_HEIGHT, ControlPlacement, grow_with_text};
use crate::ui::blueprint::color_setting_row::draw_swatch;
use crate::ui::workspace::page_layout::common::color::{hex_alpha_from_rgba, hex_from_rgba, rgba_from_hex};

/// A row with a switch. Clicking anywhere on the row turns the switch.
#[derive(Clone)]
pub struct ResettableSwitchRow {
    row: AkhResettableRow,
    switch: gtk::Switch,
    silent: Rc<Cell<bool>>,
}

impl std::ops::Deref for ResettableSwitchRow {
    type Target = AkhResettableRow;

    fn deref(&self) -> &AkhResettableRow {
        &self.row
    }
}

impl ResettableSwitchRow {
    pub fn new(title: &str, active: bool) -> Self {
        let row = AkhResettableRow::new(title);
        let switch = gtk::Switch::new();
        switch.set_active(active);
        switch.set_valign(gtk::Align::Center);
        switch.update_property(&[gtk::accessible::Property::Label(title)]);
        row.set_control(&switch);
        // A click on the rest of the row turns the switch; the switch takes its own clicks.
        let weak = switch.downgrade();
        row.set_on_activate(move || {
            if let Some(switch) = weak.upgrade() {
                switch.set_active(!switch.is_active());
            }
        });
        Self { row, switch, silent: Rc::new(Cell::new(false)) }
    }

    pub fn is_active(&self) -> bool {
        self.switch.is_active()
    }

    /// Shows a state without reporting it as a change.
    pub fn set_active(&self, active: bool) {
        self.silent.set(true);
        self.switch.set_active(active);
        self.silent.set(false);
    }

    /// Runs `listener` with the state each time the user turns the switch.
    pub fn connect_toggled(&self, listener: impl Fn(bool) + 'static) {
        let silent = self.silent.clone();
        self.switch.connect_active_notify(move |switch| {
            if !silent.get() {
                listener(switch.is_active());
            }
        });
    }

    pub fn switch(&self) -> gtk::Switch {
        self.switch.clone()
    }
}

/// A row with a drop-down. The control is as wide as the widest choice, so it does not change size, and so the
/// title and the subtitle do not move, when another choice is picked. Clicking anywhere on the row opens it.
#[derive(Clone)]
pub struct ResettableDropDownRow {
    row: AkhResettableRow,
    drop_down: gtk::DropDown,
    silent: Rc<Cell<bool>>,
}

impl std::ops::Deref for ResettableDropDownRow {
    type Target = AkhResettableRow;

    fn deref(&self) -> &AkhResettableRow {
        &self.row
    }
}

impl ResettableDropDownRow {
    /// The most of the row the control takes, as a share of its width, however long the choices are.
    const MOST_OF_THE_ROW: i32 = 200;

    pub fn new(title: &str, labels: &[&str], selected: u32) -> Self {
        let row = AkhResettableRow::new(title);
        let drop_down = gtk::DropDown::from_strings(labels);
        drop_down.set_selected(selected);
        drop_down.set_valign(gtk::Align::Center);
        drop_down.add_css_class("flat");
        drop_down.add_css_class("akh-resettable-dropdown");
        drop_down.update_property(&[gtk::accessible::Property::Label(title)]);
        // As wide as the widest choice, with its arrow and padding, but never more than the most.
        let widest = labels.iter().map(|label| drop_down.create_pango_layout(Some(label)).pixel_size().0).max().unwrap_or(0);
        drop_down.set_size_request((widest + 16 + 24).min(Self::MOST_OF_THE_ROW), CONTROL_HEIGHT);
        row.set_control(&drop_down);
        let weak = drop_down.downgrade();
        row.set_on_activate(move || {
            if let Some(drop_down) = weak.upgrade() {
                let _ = drop_down.activate_action("dropdown.popup", None);
            }
        });
        Self { row, drop_down, silent: Rc::new(Cell::new(false)) }
    }

    pub fn selected(&self) -> u32 {
        self.drop_down.selected()
    }

    /// Shows a choice without reporting it as a change.
    pub fn set_selected(&self, index: u32) {
        self.silent.set(true);
        self.drop_down.set_selected(index);
        self.silent.set(false);
    }

    /// Runs `listener` with the position of the choice each time the user picks one.
    pub fn connect_selected_changed(&self, listener: impl Fn(u32) + 'static) {
        let silent = self.silent.clone();
        self.drop_down.connect_selected_notify(move |drop_down| {
            if !silent.get() {
                listener(drop_down.selected());
            }
        });
    }

    pub fn drop_down(&self) -> gtk::DropDown {
        self.drop_down.clone()
    }
}

/// A row with a colour: a swatch that opens the colour dialog. A setting with no colour of its own shows its
/// default, which is not reported; the marker takes a colour away.
#[derive(Clone)]
pub struct ResettableColorRow {
    row: AkhResettableRow,
    button: gtk::Button,
    area: gtk::DrawingArea,
    color: Rc<RefCell<Option<gdk::RGBA>>>,
    default_color: Rc<RefCell<Option<gdk::RGBA>>>,
    allow_alpha: bool,
    listeners: Rc<RefCell<Vec<Rc<dyn Fn(String)>>>>,
}

impl std::ops::Deref for ResettableColorRow {
    type Target = AkhResettableRow;

    fn deref(&self) -> &AkhResettableRow {
        &self.row
    }
}

impl ResettableColorRow {
    pub fn new(title: &str, allow_alpha: bool) -> Self {
        let row = AkhResettableRow::new(title);
        let area = gtk::DrawingArea::new();
        area.set_content_width(48);
        area.set_content_height(CONTROL_HEIGHT);
        let button = gtk::Button::new();
        button.set_child(Some(&area));
        button.add_css_class("akh-resettable-swatch");
        button.set_valign(gtk::Align::Center);
        button.update_property(&[gtk::accessible::Property::Label(&format!("Choose {title}"))]);
        row.set_control(&button);
        let this = Self {
            row,
            button,
            area,
            color: Rc::default(),
            default_color: Rc::default(),
            allow_alpha,
            listeners: Rc::default(),
        };
        let (color, default_color) = (this.color.clone(), this.default_color.clone());
        this.area.set_draw_func(move |_, cr, width, height| {
            let shown = color.borrow().clone().or_else(|| default_color.borrow().clone());
            draw_swatch(cr, f64::from(width), f64::from(height), shown.as_ref());
        });
        let weak = this.clone();
        this.button.connect_clicked(move |_| weak.choose());
        let weak = this.clone();
        this.row.set_on_activate(move || weak.choose());
        this
    }

    /// Shows a colour, or the default for `None`, without reporting it as a change.
    pub fn set_hex(&self, hex: Option<&str>) {
        *self.color.borrow_mut() = hex.map(str::trim).filter(|value| !value.is_empty()).map(rgba_from_hex);
        self.area.queue_draw();
    }

    /// Gives the colour the setting has while it has none of its own.
    pub fn set_default_hex(&self, hex: Option<&str>) {
        *self.default_color.borrow_mut() = hex.map(str::trim).filter(|value| !value.is_empty()).map(rgba_from_hex);
        self.area.queue_draw();
    }

    /// The colour of its own as `#rrggbb`, or `#rrggbbaa` when see-through, or `None`.
    pub fn hex(&self) -> Option<String> {
        self.color.borrow().as_ref().map(|color| if self.allow_alpha { hex_alpha_from_rgba(color) } else { hex_from_rgba(color) })
    }

    /// Runs `listener` with the colour each time the user chooses one.
    pub fn connect_color_changed(&self, listener: impl Fn(String) + 'static) {
        self.listeners.borrow_mut().push(Rc::new(listener));
    }

    /// Opens the colour dialog, from the colour shown.
    fn choose(&self) {
        let parent = self.button.root().and_downcast::<gtk::Window>();
        let start = self.color.borrow().clone().or_else(|| self.default_color.borrow().clone());
        let this = self.clone();
        crate::ui::color_picker::choose_color(parent.as_ref(), &self.row.title_label().label(), start.as_ref(), self.allow_alpha, move |color| {
            this.pick(&color);
        });
    }

    /// Takes a colour the user chose, and reports it.
    fn pick(&self, color: &gdk::RGBA) {
        let color = if self.allow_alpha { color.clone() } else { gdk::RGBA::new(color.red(), color.green(), color.blue(), 1.0) };
        *self.color.borrow_mut() = Some(color);
        self.area.queue_draw();
        if let Some(hex) = self.hex() {
            let listeners: Vec<_> = self.listeners.borrow().clone();
            for listener in listeners {
                listener(hex.clone());
            }
        }
    }

    pub fn swatch_button(&self) -> gtk::Button {
        self.button.clone()
    }

    /// Chooses a colour as the user would, for tests.
    #[cfg(test)]
    fn choose_for_test(&self, color: &gdk::RGBA) {
        self.pick(color);
    }
}

/// A row with a text or a number typed in. A short number, with `compact`, is a small field on the title line;
/// a text is a field under the subtitle as wide as the row, with a pencil at its end.
#[derive(Clone)]
pub struct ResettableTextRow {
    row: AkhResettableRow,
    entry: gtk::Entry,
    silent: Rc<Cell<bool>>,
}

impl std::ops::Deref for ResettableTextRow {
    type Target = AkhResettableRow;

    fn deref(&self) -> &AkhResettableRow {
        &self.row
    }
}

impl ResettableTextRow {
    pub fn new(title: &str, compact: bool) -> Self {
        let row = AkhResettableRow::new(title);
        let entry = gtk::Entry::new();
        entry.add_css_class("akh-resettable-entry");
        entry.update_property(&[gtk::accessible::Property::Label(title)]);
        if compact {
            // A short number is at least 100 pixels wide and grows with what is typed in it.
            entry.set_size_request(100, CONTROL_HEIGHT);
            grow_with_text(&entry, 6);
            entry.set_valign(gtk::Align::Center);
        } else {
            entry.add_css_class("akh-resettable-entry-plain");
            entry.set_icon_from_icon_name(gtk::EntryIconPosition::Secondary, Some("document-edit-symbolic"));
            entry.set_icon_activatable(gtk::EntryIconPosition::Secondary, false);
            row.set_control_placement(ControlPlacement::Below);
        }
        row.set_control(&entry);
        let weak = entry.downgrade();
        row.set_on_activate(move || {
            if let Some(entry) = weak.upgrade() {
                entry.grab_focus();
            }
        });
        Self { row, entry, silent: Rc::new(Cell::new(false)) }
    }

    pub fn text(&self) -> String {
        self.entry.text().to_string()
    }

    /// Shows a text without reporting it as a change.
    pub fn set_text(&self, text: &str) {
        self.silent.set(true);
        self.entry.set_text(text);
        self.silent.set(false);
    }

    /// Shows what the field is for while it is empty.
    pub fn set_placeholder(&self, placeholder: &str) {
        self.entry.set_placeholder_text((!placeholder.is_empty()).then_some(placeholder));
    }

    /// Whether the text is something the setting cannot use, which the field shows.
    pub fn set_invalid(&self, invalid: bool) {
        if invalid {
            self.entry.add_css_class("error");
        } else {
            self.entry.remove_css_class("error");
        }
    }

    /// Returns a function that marks the field as holding something unusable, or not, for a listener to call:
    /// it holds the field loosely, so the field can still go away.
    pub fn invalid_setter(&self) -> impl Fn(bool) + 'static {
        let weak = self.entry.downgrade();
        move |invalid| {
            if let Some(entry) = weak.upgrade() {
                if invalid {
                    entry.add_css_class("error");
                } else {
                    entry.remove_css_class("error");
                }
            }
        }
    }

    /// Runs `listener` with the text each time the user changes it.
    pub fn connect_text_changed(&self, listener: impl Fn(&str) + 'static) {
        let silent = self.silent.clone();
        self.entry.connect_changed(move |entry| {
            if !silent.get() {
                listener(&entry.text());
            }
        });
    }

    pub fn entry(&self) -> gtk::Entry {
        self.entry.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gtk::test]
    fn the_switch_reports_the_user_and_the_whole_row_turns_it() {
        let row = ResettableSwitchRow::new("Show the legend", true);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = seen.clone();
        row.connect_toggled(move |active| sink.borrow_mut().push(active));
        row.set_active(false);
        assert!(seen.borrow().is_empty(), "set from code is silent");
        assert!(!row.is_active());
        row.switch().set_active(true);
        assert_eq!(*seen.borrow(), vec![true]);
        assert_eq!(row.control_placement(), ControlPlacement::TitleLine);
        // Clicking the row, not the switch, turns it: it was on, so off, and then on again.
        row.activate_control();
        assert_eq!((row.is_active(), seen.borrow().last().copied()), (false, Some(false)));
        row.activate_control();
        assert!(row.is_active());
    }

    #[gtk::test]
    fn the_drop_down_is_as_wide_as_its_widest_choice_whatever_is_picked() {
        let row = ResettableDropDownRow::new("Marker", &["Line", "Line with marker", "None"], 0);
        let width = row.drop_down().size_request().0;
        row.set_selected(2);
        assert_eq!(row.drop_down().size_request().0, width, "it does not change with the choice");
        assert!(width >= 60 && width <= 200, "wide enough for the longest and no wider than the most: {width}");
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = seen.clone();
        row.connect_selected_changed(move |index| sink.borrow_mut().push(index));
        row.set_selected(1);
        assert!(seen.borrow().is_empty());
        row.drop_down().set_selected(0);
        assert_eq!(*seen.borrow(), vec![0]);
    }

    #[gtk::test]
    fn the_colour_row_shows_its_default_and_reports_only_what_is_chosen() {
        let row = ResettableColorRow::new("Line colour", true);
        row.set_default_hex(Some("#336699"));
        assert_eq!(row.hex(), None, "the default is not a colour of its own");
        row.set_hex(Some("#112233"));
        assert_eq!(row.hex().as_deref(), Some("#112233"));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = seen.clone();
        row.connect_color_changed(move |hex| sink.borrow_mut().push(hex));
        row.set_hex(Some("#445566"));
        assert!(seen.borrow().is_empty(), "set from code is silent");
        row.choose_for_test(&gdk::RGBA::new(1.0, 0.0, 0.0, 1.0));
        assert_eq!(*seen.borrow(), vec!["#ff0000".to_string()]);
        let opaque = ResettableColorRow::new("Grid", false);
        opaque.choose_for_test(&gdk::RGBA::new(0.0, 0.0, 1.0, 0.5));
        assert_eq!(opaque.hex().as_deref(), Some("#0000ff"), "no transparency unless it is allowed");
    }

    #[gtk::test]
    fn a_text_goes_below_and_a_short_number_stays_on_the_title_line() {
        let text = ResettableTextRow::new("Title", false);
        assert_eq!(text.control_placement(), ControlPlacement::Below);
        assert!(text.entry().hexpands());
        let number = ResettableTextRow::new("Smallest value", true);
        assert_eq!(number.control_placement(), ControlPlacement::TitleLine);
        assert_eq!(number.entry().size_request(), (100, CONTROL_HEIGHT));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = seen.clone();
        text.connect_text_changed(move |value| sink.borrow_mut().push(value.to_string()));
        text.set_text("from code");
        assert!(seen.borrow().is_empty());
        text.entry().set_text("typed");
        assert_eq!(seen.borrow().last().map(String::as_str), Some("typed"));
        text.set_invalid(true);
        assert!(text.entry().has_css_class("error"));
        let _ = pango::EllipsizeMode::End;
    }
}
