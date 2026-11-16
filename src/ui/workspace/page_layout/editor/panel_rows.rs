//! Building blocks for the editor's detail panels, in libadwaita style.
//!
//! A detail panel is a column of titled cards (`adw::PreferencesGroup`) holding rows, above a
//! footer of action buttons that stays at the bottom. These helpers make the pieces that more than
//! one panel needs.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::state::{StrokeV1, length_to_points};
use crate::ui::blueprint::color_setting_row::AkhColorSettingRow;

/// Builds a number row: a title and a spin field in one card row.
pub(crate) fn spin_row(title: &str, value: f64, lower: f64, upper: f64, step: f64, digits: u32) -> adw::SpinRow {
    adw::SpinRow::builder()
        .title(title)
        .adjustment(&gtk::Adjustment::new(value, lower, upper, step, step * 10.0, 0.0))
        .digits(digits)
        .build()
}

/// Builds a choice row: a title and a list of choices, with the one at `selected` chosen.
pub(crate) fn choice_row(title: &str, choices: &[&str], selected: u32) -> adw::ComboRow {
    let row = adw::ComboRow::builder().title(title).model(&gtk::StringList::new(choices)).build();
    row.set_selected(selected);
    row
}

/// Puts a widget that is not a libadwaita row (such as the color row) inside a card.
///
/// A group only keeps its own row type inside the card; anything else is placed below it.
pub(crate) fn card_row(child: &impl IsA<gtk::Widget>) -> adw::PreferencesRow {
    let row = adw::PreferencesRow::new();
    row.set_activatable(false);
    child.set_margin_top(8);
    child.set_margin_bottom(8);
    child.set_margin_start(12);
    child.set_margin_end(12);
    row.set_child(Some(child));
    row
}

/// Like [`card_row`], for a widget that is already as wide as the card needs to be (such as the
/// origin picture): it is centered and given no side margin.
pub(crate) fn centered_card_row(child: &impl IsA<gtk::Widget>) -> adw::PreferencesRow {
    let row = adw::PreferencesRow::new();
    row.set_activatable(false);
    child.set_halign(gtk::Align::Center);
    child.set_margin_top(10);
    child.set_margin_bottom(10);
    row.set_child(Some(child));
    row
}

/// Builds the column that holds a panel's cards; put it in a scroller above the footer.
pub(crate) fn card_column() -> gtk::Box {
    let column = gtk::Box::new(gtk::Orientation::Vertical, 18);
    column.set_margin_top(14);
    column.set_margin_bottom(14);
    column.set_margin_start(12);
    column.set_margin_end(12);
    column
}

/// Builds the panel's title, shown above its first card.
pub(crate) fn panel_title(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("heading");
    label.set_xalign(0.0);
    label
}

/// Adds a panel's footer under a separator, outside the scrolling content.
pub(crate) fn append_footer(content: &gtk::Box, footer: &gtk::Box) {
    content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    content.append(footer);
}

/// Builds the card for a date pattern: the pattern entry, with the button that opens the format
/// reference at its end. `on_valid` receives each pattern that is valid; an invalid one is shown
/// in the card's note and is not saved.
pub(crate) fn date_format_group(initial: &str, on_valid: impl Fn(String) + 'static) -> adw::PreferencesGroup {
    use crate::ui::workspace::page_layout::editor::widgets::text::date_format_error;
    // The tokens are explained in the format reference window; the card only speaks up about a
    // pattern that cannot be used.
    let group = adw::PreferencesGroup::builder().title("Date").build();
    let row = adw::EntryRow::builder().title("Date Format").build();
    row.set_text(initial);
    row.add_suffix(&crate::ui::date_format_reference::reference_button());
    let weak_group = group.downgrade();
    row.connect_changed(move |row| {
        let pattern = row.text().to_string();
        let Some(group) = weak_group.upgrade() else { return };
        match date_format_error(&pattern) {
            Some(problem) => {
                row.add_css_class("error");
                group.set_description(Some(&gtk::glib::markup_escape_text(&format!(
                    "Invalid date format: {problem}"
                ))));
            }
            None => {
                row.remove_css_class("error");
                group.set_description(None);
                on_valid(pattern);
            }
        }
    });
    group.add(&row);
    group
}

/// Builds the card for a border: an enable switch that expands to the color and width.
///
/// `on_edit` receives `None` when the border is turned off, and the color and width in points when
/// it is on or one of them changes.
pub(crate) fn border_group(
    border: Option<&StrokeV1>,
    on_edit: impl Fn(Option<(String, f64)>) + 'static,
) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title("Border").build();
    let color = border.map_or_else(|| "#000000".to_string(), |border| border.color.clone());
    let width = border.map_or(1.0, |border| length_to_points(border.width));
    let state = Rc::new(RefCell::new((color.clone(), width)));
    let enabled = Rc::new(Cell::new(border.is_some()));
    let on_edit: Rc<dyn Fn(Option<(String, f64)>)> = Rc::new(on_edit);

    let expander = adw::ExpanderRow::builder()
        .title("Show border")
        .show_enable_switch(true)
        .enable_expansion(border.is_some())
        .build();
    let color_row = AkhColorSettingRow::configured("Border color", false, false, Some(&color));
    let width_row = spin_row("Width (pt)", width, 0.5, 12.0, 0.5, 1);
    expander.add_row(&card_row(&color_row));
    expander.add_row(&width_row);

    let emit = {
        let (state, enabled, on_edit) = (state.clone(), enabled.clone(), on_edit.clone());
        Rc::new(move || on_edit(enabled.get().then(|| state.borrow().clone())))
    };
    {
        let (state, emit) = (state.clone(), emit.clone());
        color_row.connect_hex_changed(move |hex| {
            if let Some(hex) = hex {
                state.borrow_mut().0 = hex;
                emit();
            }
        });
    }
    {
        let (state, emit) = (state.clone(), emit.clone());
        width_row.connect_value_notify(move |row| {
            state.borrow_mut().1 = row.value();
            emit();
        });
    }
    expander.connect_enable_expansion_notify(move |row| {
        enabled.set(row.enables_expansion());
        emit();
    });
    group.add(&expander);
    group
}

/// Gives a combo row's drop-down list rows that are as wide as their text, up to `max_chars`
/// characters. A longer text is cut with an ellipsis and shown whole in a tooltip, so one very long
/// value cannot make the list wider than that.
pub(crate) fn limit_popup_width(row: &adw::ComboRow, max_chars: i32) {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let label = gtk::Label::new(None);
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.set_max_width_chars(max_chars);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        content.set_margin_start(2);
        content.set_margin_end(2);
        content.append(&label);
        content.append(&check);
        item.set_child(Some(&content));
        // The mark follows whether this row is the chosen one.
        let check = check.downgrade();
        item.connect_selected_notify(move |item| {
            if let Some(check) = check.upgrade() {
                check.set_opacity(if item.is_selected() { 1.0 } else { 0.0 });
            }
        });
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let Some(content) = item.child().and_downcast::<gtk::Box>() else { return };
        let Some(label) = content.first_child().and_downcast::<gtk::Label>() else { return };
        let text = item
            .item()
            .and_downcast::<gtk::StringObject>()
            .map(|string| string.string().to_string())
            .unwrap_or_default();
        label.set_text(&text);
        label.set_tooltip_text(Some(&text));
        if let Some(check) = content.last_child() {
            check.set_opacity(if item.is_selected() { 1.0 } else { 0.0 });
        }
    });
    row.set_list_factory(Some(&factory));
}
