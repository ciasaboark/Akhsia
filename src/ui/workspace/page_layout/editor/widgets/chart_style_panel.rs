//! The settings of one part of a chart, built from the table of style options.
//!
//! Each option becomes the control its kind calls for: a switch, a list, a number, a text, or a
//! colour. The options of a part are grouped under the headings the table gives them. Every change
//! is reported with the option's id and its new value, or `None` when the option was cleared.

use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;
use serde_json::Value;

use crate::chart_style::{StyleKind, StyleOption, chart_options, options_of, series_options, shared_axis_options};
use crate::state::ChartComponentV1;
use crate::ui::blueprint::color_setting_row::AkhColorSettingRow;
use crate::ui::workspace::page_layout::editor::panel_rows::{card_row, choice_row, spin_row};

/// What the colours of a chart are when it sets none: they come from its theme and background.
#[derive(Clone, Debug)]
pub(crate) struct Look {
    theme: String,
    background: Option<String>,
}

impl Look {
    /// Returns the look of a chart.
    pub(crate) fn of(chart: &crate::state::ChartObjectV1) -> Self {
        Self { theme: crate::chart_style::theme_of(&chart.style).to_string(), background: chart.background_color.clone() }
    }

    /// Returns the colour an option has when the chart has not set it.
    pub(crate) fn default_color(&self, id: &str) -> Option<String> {
        crate::chart_style::default_color(id, &self.theme, self.background.as_deref())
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
    groups_for(options_of(component), style, on_change, look)
}

/// Builds the groups of controls for the options of the chart as a whole.
pub(crate) fn build_chart_groups(style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look) -> Vec<adw::PreferencesGroup> {
    groups_for(chart_options(), style, on_change, look)
}

/// Builds the groups of controls for how a series draws its lines.
pub(crate) fn build_series_groups(style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look) -> Vec<adw::PreferencesGroup> {
    groups_for(series_options(), style, on_change, look)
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
        match option_row(option, current, on_change.clone(), look) {
            OptionRow::Row(row) => group.add(&row),
            OptionRow::Widget(widget) => group.add(&card_row(&widget)),
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

/// What an option is shown with.
enum OptionRow {
    /// A libadwaita row.
    Row(gtk::Widget),
    /// Something that is not a row, such as the colour control, which is put in a card.
    Widget(gtk::Widget),
}

fn option_row(option: &'static StyleOption, current: Option<&Value>, on_change: OnStyleChange, look: &Look) -> OptionRow {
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
    }
}
