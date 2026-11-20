//! The settings of one part of a chart, built from the table of style options.
//!
//! Each option becomes the control its kind calls for: a switch, a list, a number, a text, or a
//! colour. The options of a part are grouped under the headings the table gives them. Every change
//! is reported with the option's id and its new value, or `None` when the option was cleared.

use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;
use serde_json::Value;

use crate::chart_style::{StyleKind, StyleOption, shared_axis_options};
use crate::state::{ChartComponentV1, ChartTypeV1};
use crate::ui::blueprint::color_setting_row::AkhColorSettingRow;
use crate::ui::workspace::page_layout::editor::panel_rows::{card_row, choice_row, spin_row};

/// What the colours of a chart are when it sets none: they come from its theme and background.
#[derive(Clone, Debug)]
pub(crate) struct Look {
    theme: String,
    background: Option<String>,
    /// The type of the chart, which decides what each part of it offers.
    chart_type: ChartTypeV1,
}

impl Look {
    /// Returns the look of a chart.
    pub(crate) fn of(chart: &crate::state::ChartObjectV1) -> Self {
        Self {
            theme: crate::chart_style::theme_of(&chart.style).to_string(),
            background: chart.background_color.clone(),
            chart_type: chart.chart_type.unwrap_or(ChartTypeV1::Line),
        }
    }

    /// Returns the colour an option has when the chart has not set it.
    pub(crate) fn default_color(&self, id: &str) -> Option<String> {
        crate::chart_style::default_color(id, &self.theme, self.background.as_deref())
    }

    /// Returns the name of the chart's theme.
    pub(crate) fn theme(&self) -> &str {
        &self.theme
    }

    /// Returns the colour behind a chart that has none of its own.
    pub(crate) fn background(&self) -> String {
        crate::chart_style::theme_background(&self.theme)
    }
}

/// Receives a change: the id of the option and its new value, or `None` when it was cleared.
pub(crate) type OnStyleChange = Rc<dyn Fn(&'static str, Option<Value>)>;

/// Builds the groups of controls for the options of a part, showing the values `style` has and the
/// defaults for the rest.
pub(crate) fn build_groups(
    component: ChartComponentV1,
    style: &std::collections::BTreeMap<String, Value>,
    on_change: OnStyleChange,
    look: &Look,
) -> Vec<adw::PreferencesGroup> {
    groups_for(crate::chart_style::options_for(component, look.chart_type), style, on_change, look)
}

/// Builds the groups of controls for the options of the chart as a whole.
pub(crate) fn build_chart_groups(style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look) -> Vec<adw::PreferencesGroup> {
    groups_for(crate::chart_style::chart_options_for(look.chart_type), style, on_change, look)
}

/// Builds the groups of controls for how a series draws its lines.
pub(crate) fn build_series_groups(style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look) -> Vec<adw::PreferencesGroup> {
    groups_for(crate::chart_style::series_options_for(look.chart_type).into_iter(), style, on_change, look)
}

/// Builds the groups of controls for what every series is drawn with: its options, and the ones the
/// chart keeps for all lines, such as their width. `chart_style` is the chart's own style, which
/// holds the latter; a change is reported with the option's id, and the caller saves it where it
/// belongs.
pub(crate) fn build_all_series_groups(
    series_style: &std::collections::BTreeMap<String, Value>,
    chart_style: &std::collections::BTreeMap<String, Value>,
    on_change: OnStyleChange,
    look: &Look,
) -> Vec<adw::PreferencesGroup> {
    let mut shown = series_style.clone();
    let wide = crate::chart_style::series_wide_options_for(look.chart_type);
    for option in &wide {
        if let Some(value) = chart_style.get(option.id) {
            shown.insert(option.id.to_string(), value.clone());
        }
    }
    let own = crate::chart_style::series_options_for(look.chart_type);
    groups_for(wide.into_iter().chain(own), &shown, on_change, look)
}

/// Builds the groups of controls for the right value axis. They are those of the left, and a change
/// is reported with the id of the left axis' setting, which the caller saves under the right axis' own.
pub(crate) fn build_right_axis_groups(style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look) -> Vec<adw::PreferencesGroup> {
    groups_for(crate::chart_style::right_axis_options(), &crate::chart_style::right_values(style), on_change, look)
}

/// Builds the groups of controls for the scale along the bottom of a scatter chart. They are those of
/// the value axis up the side, and a change is reported with the id of that axis' setting.
pub(crate) fn build_x_value_axis_groups(style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look) -> Vec<adw::PreferencesGroup> {
    groups_for(crate::chart_style::right_axis_options(), &crate::chart_style::x_value_values(style), on_change, look)
}

/// Builds the groups of controls for what both axes have. Each control shows the X axis' value and
/// reports the id of its X axis option; the caller writes the Y axis' as well.
pub(crate) fn build_axes_groups(style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look) -> Vec<adw::PreferencesGroup> {
    let options: Vec<&'static StyleOption> = shared_axis_options().into_iter().map(|(x, _)| x).collect();
    groups_for(options.into_iter(), style, on_change, look)
}

fn groups_for(
    options: impl Iterator<Item = &'static StyleOption>,
    style: &std::collections::BTreeMap<String, Value>,
    on_change: OnStyleChange,
    look: &Look,
) -> Vec<adw::PreferencesGroup> {
    let mut groups: Vec<(&'static str, adw::PreferencesGroup)> = Vec::new();
    for option in options {
        let position = match groups.iter().position(|(title, _)| *title == option.group) {
            Some(position) => position,
            None => {
                groups.push((option.group, adw::PreferencesGroup::builder().title(option.group).build()));
                groups.len() - 1
            }
        };
        let group = &groups[position].1;
        let current = style.get(option.id);
        match option_row(option, current, style, on_change.clone(), look) {
            OptionRow::Row(row) => group.add(&row),
            OptionRow::Widget(widget) => group.add(&card_row(&widget)),
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

thread_local! {
    /// Which sections the user opened or closed, by heading, so a section stays as it was left when
    /// the panel is built again for another part of the chart.
    static SECTION_STATE: std::cell::RefCell<std::collections::HashMap<String, bool>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Turns groups of settings into sections that open and close. A section is a heading with an
/// arrow, which shows the group beneath it when open and nothing but the heading when closed, so a
/// panel with many sections is a short list of names. The first section starts open and the others
/// closed, until the user decides otherwise.
pub(crate) fn collapsible(groups: Vec<adw::PreferencesGroup>) -> Vec<gtk::Widget> {
    groups.into_iter().enumerate().map(|(position, group)| collapsible_group(group, position == 0)).collect()
}

/// Builds one section from a group, taking its title as the heading.
pub(crate) fn collapsible_group(group: adw::PreferencesGroup, default_open: bool) -> gtk::Widget {
    let title = group.title().to_string();
    group.set_title("");
    let open = SECTION_STATE.with(|state| state.borrow().get(&title).copied()).unwrap_or(default_open);

    let label = gtk::Label::new(Some(&title));
    label.add_css_class("heading");
    label.set_xalign(0.0);
    label.set_hexpand(true);
    let arrow = gtk::Image::from_icon_name(if open { "pan-down-symbolic" } else { "pan-end-symbolic" });
    // A plain row, not a button, so the heading lines up with the others; it is still reachable and
    // works from the keyboard.
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    header.append(&label);
    header.append(&arrow);
    header.set_focusable(true);
    header.set_cursor_from_name(Some("pointer"));
    header.set_margin_top(6);
    header.set_margin_bottom(6);
    header.set_tooltip_text(Some(if open { "Close this section" } else { "Open this section" }));

    let revealer = gtk::Revealer::builder().child(&group).reveal_child(open).transition_type(gtk::RevealerTransitionType::SlideDown).build();
    let toggle = {
        let (revealer, arrow, header) = (revealer.downgrade(), arrow.downgrade(), header.downgrade());
        Rc::new(move || {
            let (Some(revealer), Some(arrow), Some(header)) = (revealer.upgrade(), arrow.upgrade(), header.upgrade()) else { return };
            let open = !revealer.reveals_child();
            revealer.set_reveal_child(open);
            arrow.set_icon_name(Some(if open { "pan-down-symbolic" } else { "pan-end-symbolic" }));
            header.set_tooltip_text(Some(if open { "Close this section" } else { "Open this section" }));
            SECTION_STATE.with(|state| state.borrow_mut().insert(title.clone(), open));
        })
    };
    let click = gtk::GestureClick::new();
    let on_click = toggle.clone();
    click.connect_released(move |_, _, _, _| on_click());
    header.add_controller(click);
    let keys = gtk::EventControllerKey::new();
    let on_key = toggle.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if matches!(key, gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter | gtk::gdk::Key::space) {
            on_key();
            gtk::glib::Propagation::Stop
        } else {
            gtk::glib::Propagation::Proceed
        }
    });
    header.add_controller(keys);
    let section = gtk::Box::new(gtk::Orientation::Vertical, 6);
    section.append(&header);
    section.append(&revealer);
    section.upcast()
}

/// What an option is shown with.
enum OptionRow {
    /// A libadwaita row.
    Row(gtk::Widget),
    /// Something that is not a row, such as the colour control, which is put in a card.
    Widget(gtk::Widget),
}

fn option_row(option: &'static StyleOption, current: Option<&Value>, style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look) -> OptionRow {
    let id = option.id;
    match option.kind {
        StyleKind::Toggle { default } => {
            let row = adw::SwitchRow::builder().title(option.label).subtitle(option.hint).build();
            row.set_active(current.and_then(Value::as_bool).unwrap_or(default));
            row.connect_active_notify(move |row| on_change(id, Some(Value::Bool(row.is_active()))));
            OptionRow::Row(row.upcast())
        }
        StyleKind::Text => {
            let row = adw::EntryRow::builder().title(option.label).build();
            row.set_text(current.and_then(Value::as_str).unwrap_or_default());
            row.set_tooltip_text((!option.hint.is_empty()).then_some(option.hint));
            row.connect_changed(move |row| on_change(id, Some(Value::from(row.text().to_string()))));
            OptionRow::Row(row.upcast())
        }
        StyleKind::Choice { choices, default } => {
            let value = current.and_then(Value::as_str).unwrap_or(default);
            let labels: Vec<&str> = choices.iter().map(|(_, label)| *label).collect();
            let row = choice_row(option.label, &labels, choices.iter().position(|(known, _)| *known == value).unwrap_or(0) as u32);
            row.set_subtitle(option.hint);
            row.connect_selected_notify(move |row| {
                if let Some((value, _)) = choices.get(row.selected() as usize) {
                    on_change(id, Some(Value::from(*value)));
                }
            });
            OptionRow::Row(row.upcast())
        }
        StyleKind::Number { min, max, step, digits, default } => {
            let value = current.and_then(Value::as_f64).unwrap_or(default).clamp(min, max);
            let row = spin_row(option.label, value, min, max, step, digits);
            row.set_subtitle(option.hint);
            row.connect_value_notify(move |row| {
                let value = row.value();
                let number = if digits == 0 { Value::from(value.round() as i64) } else { serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number) };
                on_change(id, Some(number));
            });
            OptionRow::Row(row.upcast())
        }
        StyleKind::OptionalNumber { .. } => {
            let row = adw::EntryRow::builder().title(option.label).build();
            row.set_text(&current.and_then(Value::as_f64).map(|value| format!("{value}")).unwrap_or_default());
            row.set_tooltip_text((!option.hint.is_empty()).then_some(option.hint));
            row.connect_changed(move |row| {
                let text = row.text();
                if text.trim().is_empty() {
                    row.remove_css_class("error");
                    on_change(id, None);
                } else if let Some(number) = text.trim().parse::<f64>().ok().filter(|number| number.is_finite()) {
                    row.remove_css_class("error");
                    on_change(id, serde_json::Number::from_f64(number).map(Value::Number));
                } else {
                    row.add_css_class("error");
                }
            });
            OptionRow::Row(row.upcast())
        }
        StyleKind::Color => {
            let row = AkhColorSettingRow::configured(option.label, true, true, current.and_then(Value::as_str));
            row.set_default_hex(look.default_color(option.id).as_deref());
            row.connect_hex_changed(move |hex| on_change(id, hex.map(Value::from)));
            OptionRow::Widget(row.upcast())
        }
        StyleKind::Segments => OptionRow::Widget(super::chart_segments::segments_editor(id, current, style, on_change, look)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[relm4::gtk::test]
    fn a_section_shows_its_group_only_when_open_and_remembers_how_it_was_left() {
        adw::init().unwrap();
        let revealer_of = |section: &gtk::Widget| section.clone().downcast::<gtk::Box>().unwrap().last_child().unwrap().downcast::<gtk::Revealer>().unwrap();
        // Clicks the heading the way a user does, by telling its click controller the button was released.
        let click = |section: &gtk::Widget| {
            let header = section.clone().downcast::<gtk::Box>().unwrap().first_child().unwrap();
            let controllers = header.observe_controllers();
            for index in 0..controllers.n_items() {
                if let Ok(gesture) = controllers.item(index).unwrap().downcast::<gtk::GestureClick>() {
                    gesture.emit_by_name::<()>("released", &[&1i32, &0f64, &0f64]);
                }
            }
        };
        let sections = collapsible(vec![
            adw::PreferencesGroup::builder().title("Test section one").build(),
            adw::PreferencesGroup::builder().title("Test section two").build(),
        ]);
        assert!(revealer_of(&sections[0]).reveals_child(), "the first starts open");
        assert!(!revealer_of(&sections[1]).reveals_child(), "the others start closed");
        click(&sections[1]);
        assert!(revealer_of(&sections[1]).reveals_child());
        click(&sections[0]);
        assert!(!revealer_of(&sections[0]).reveals_child());
        // Built again, they are as they were left.
        let again = collapsible(vec![
            adw::PreferencesGroup::builder().title("Test section one").build(),
            adw::PreferencesGroup::builder().title("Test section two").build(),
        ]);
        assert!(!revealer_of(&again[0]).reveals_child() && revealer_of(&again[1]).reveals_child());
    }
}
