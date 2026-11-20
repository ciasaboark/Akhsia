//! The settings of one part of a chart, built from the table of style options.
//!
//! Each option becomes the control its kind calls for: a switch, a list, a number, a text, or a
//! colour. The options of a part are grouped under the headings the table gives them. Every change
//! is reported with the option's id and its new value, or `None` when the option was cleared.

use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;
use serde_json::Value;

use crate::chart_style::{AxisLevel, Origin, Resolution, StyleKind, StyleOption, resolve_axis, shared_axis_options};
use super::row_info::RowInfo;
use super::style_indicator::StyleIndicator;
use crate::state::{ChartComponentV1, ChartTypeV1};
use crate::ui::blueprint::color_setting_row::AkhColorSettingRow;
use crate::ui::blueprint::resettable_row::ResettableSpinRow;
use crate::ui::blueprint::text_setting_row::AkhTextSettingRow;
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

/// What a panel needs to tell the user where each value comes from, and to take a value of its own away.
#[derive(Clone)]
pub(crate) struct Stack {
    /// Works out, for an option, what it resolves to in this panel and what it goes back to when the
    /// panel's own value is taken away.
    resolve: Rc<dyn Fn(&'static StyleOption) -> (Resolution, Origin)>,
    /// Takes the value this part has of its own away, for the option with this id, and builds the panel
    /// again so that it shows what the part goes back to.
    on_reset: Rc<dyn Fn(&'static str)>,
}

impl Stack {
    /// The stack of a panel of the axes together, or of one axis. `children` are the parts under the axes
    /// together that may set a value themselves.
    pub(crate) fn axis(style: &std::collections::BTreeMap<String, Value>, level: AxisLevel, children: Vec<&'static str>, on_reset: Rc<dyn Fn(&'static str)>) -> Self {
        let style = style.clone();
        Self {
            resolve: Rc::new(move |option| {
                let (layers, at) = crate::chart_style::axis_layers(&style, level, option.id);
                (resolve_axis(&style, level, option.id, &children), crate::chart_style::fallback_origin(&layers, at))
            }),
            on_reset,
        }
    }

    /// The stack of a panel for a part that sits in a list of parts, each under the one before: `layers` are
    /// the saved values of each part, from the base to the last, with the names the user sees; `level` is the
    /// part the panel is for, and `below` the parts under it that may set a value themselves.
    pub(crate) fn layers(layers: Vec<(String, std::collections::BTreeMap<String, Value>)>, level: usize, below: Vec<String>, on_reset: Rc<dyn Fn(&'static str)>) -> Self {
        Self {
            resolve: Rc::new(move |option| {
                let values: Vec<(String, Option<Value>)> = layers.iter().map(|(name, saved)| (name.clone(), saved.get(option.id).cloned())).collect();
                (crate::chart_style::resolve_values(&values, level, &below), crate::chart_style::fallback_origin(&values, level))
            }),
            on_reset,
        }
    }
}

/// Builds the groups of controls for the options of a part, showing the values `style` has and the
/// defaults for the rest.
pub(crate) fn build_groups(
    component: ChartComponentV1,
    style: &std::collections::BTreeMap<String, Value>,
    on_change: OnStyleChange,
    look: &Look,
    stack: Option<&Stack>,
) -> Vec<adw::PreferencesGroup> {
    groups_for(crate::chart_style::options_for(component, look.chart_type), style, on_change, look, stack)
}

/// Builds the groups of controls for the options of the chart as a whole.
pub(crate) fn build_chart_groups(style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look, stack: Option<&Stack>) -> Vec<adw::PreferencesGroup> {
    groups_for(crate::chart_style::chart_options_for(look.chart_type), style, on_change, look, stack)
}

/// Builds the groups of controls for how a series draws its lines.
pub(crate) fn build_series_groups(style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look, stack: Option<&Stack>) -> Vec<adw::PreferencesGroup> {
    groups_for(crate::chart_style::series_options_for(look.chart_type).into_iter(), style, on_change, look, stack)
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
    stack: Option<&Stack>,
) -> Vec<adw::PreferencesGroup> {
    let mut shown = series_style.clone();
    let wide = crate::chart_style::series_wide_options_for(look.chart_type);
    for option in &wide {
        if let Some(value) = chart_style.get(option.id) {
            shown.insert(option.id.to_string(), value.clone());
        }
    }
    let own = crate::chart_style::series_options_for(look.chart_type);
    groups_for(wide.into_iter().chain(own), &shown, on_change, look, stack)
}

/// Builds the groups of controls for one axis, with what it takes from the axes together. A change is
/// reported with the id of the option the axis' own table has: the left value axis' for the right axis and
/// for the scale along the bottom of a scatter chart. `style` is the whole style of the chart.
pub(crate) fn build_axis_groups(
    component: ChartComponentV1,
    style: &std::collections::BTreeMap<String, Value>,
    on_change: OnStyleChange,
    look: &Look,
    level: AxisLevel,
    stack: &Stack,
) -> Vec<adw::PreferencesGroup> {
    use crate::chart_style::{options_for, right_axis_options};
    let options: Vec<&'static StyleOption> = match level {
        AxisLevel::YRight | AxisLevel::XValue => right_axis_options().collect(),
        _ => options_for(component, look.chart_type).collect(),
    };
    groups_for(options.into_iter(), style, on_change, look, Some(stack))
}

/// Builds the groups of controls for what both axes have. Each control shows the X axis' value and
/// reports the id of its X axis option; the caller writes the Y axis' as well.
pub(crate) fn build_axes_groups(style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look, stack: &Stack) -> Vec<adw::PreferencesGroup> {
    let options: Vec<&'static StyleOption> = shared_axis_options().into_iter().map(|(x, _)| x).collect();
    groups_for(options.into_iter(), style, on_change, look, Some(stack))
}

fn groups_for(
    options: impl Iterator<Item = &'static StyleOption>,
    style: &std::collections::BTreeMap<String, Value>,
    on_change: OnStyleChange,
    look: &Look,
    stack: Option<&Stack>,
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
        // A panel that is part of a stack shows the value the part is drawn with, which may come from above.
        // The theme is what everything else falls back to, so it is not itself a setting that has one.
        let stack = stack.filter(|_| option.id != "chart.theme");
        let resolved = stack.map(|stack| (stack.resolve)(option));
        let current = match &resolved {
            Some((resolution, _)) => resolution.value.as_ref(),
            None => style.get(option.id),
        };
        let chrome = stack.zip(resolved.as_ref()).map(|(stack, (resolution, back))| Chrome::new(option, resolution, back, stack));
        match option_row(option, current, style, on_change.clone(), look, chrome) {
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

/// The marker beside the title of a setting in a part of the chart that has a base, and the line that
/// says where the value comes from.
#[derive(Clone)]
struct Chrome {
    indicator: StyleIndicator,
    /// The line to show while the part has a value of its own.
    status_when_own: Option<String>,
    /// The line to show to begin with.
    status: Option<String>,
    /// The line to show when the value is taken away, which is what the part goes back to.
    status_when_unset: Option<String>,
    /// Writes a line where the kind of row shows it.
    show: Rc<std::cell::RefCell<Option<Rc<dyn Fn(Option<&str>)>>>>,
    /// Whether the part has a value of its own to begin with.
    own: bool,
    /// Tells a row that has its own marker whether there is a value to undo.
    owned: Rc<std::cell::RefCell<Option<Rc<dyn Fn(bool)>>>>,
}

impl Chrome {
    fn new(option: &'static StyleOption, resolution: &Resolution, goes_back_to: &Origin, stack: &Stack) -> Self {
        let back = match goes_back_to {
            Origin::From(base) => format!("Reset to the value set by {base}"),
            _ => "Reset to the theme default".to_string(),
        };
        let (reset, id) = (stack.on_reset.clone(), option.id);
        let indicator = StyleIndicator::new(resolution.is_own(), &back, move || reset(id));
        let own = Resolution { value: None, origin: Origin::Own, overridable_by: resolution.overridable_by.clone() };
        let unset = match goes_back_to {
            Origin::From(base) => format!("Set by {base}"),
            _ => "Theme default".to_string(),
        };
        Self { indicator, status_when_own: own.status(), status: resolution.status(), status_when_unset: Some(unset), show: Rc::default(), own: resolution.is_own(), owned: Rc::default() }
    }

    /// Chooses how a row that has a marker of its own is told whether there is a value to undo.
    fn bind_owned(&self, owned: impl Fn(bool) + 'static) {
        *self.owned.borrow_mut() = Some(Rc::new(owned));
    }

    /// Chooses how a line is shown by the row this belongs to.
    fn bind(&self, show: impl Fn(Option<&str>) + 'static) {
        *self.show.borrow_mut() = Some(Rc::new(show));
    }

    /// Called when the user has emptied a field so that the part has no value of its own: the marker goes.
    fn mark_unset(&self) {
        self.indicator.set_own(false);
        let owned = self.owned.borrow().clone();
        if let Some(owned) = owned {
            owned(false);
        }
        let show = self.show.borrow().clone();
        if let Some(show) = show {
            show(self.status_when_unset.as_deref());
        }
    }

    /// Called when the user has set a value: the marker appears and the line changes.
    fn mark_own(&self) {
        self.indicator.set_own(true);
        let owned = self.owned.borrow().clone();
        if let Some(owned) = owned {
            owned(true);
        }
        let show = self.show.borrow().clone();
        if let Some(show) = show {
            show(self.status_when_own.as_deref());
        }
    }
}

/// The hint of a setting with the line that says where its value comes from under it.
fn with_status(hint: &str, status: Option<&str>) -> String {
    match (hint.is_empty(), status) {
        (_, None) => hint.to_string(),
        (true, Some(status)) => status.to_string(),
        (false, Some(status)) => format!("{hint}\n{status}"),
    }
}

fn option_row(option: &'static StyleOption, current: Option<&Value>, style: &std::collections::BTreeMap<String, Value>, on_change: OnStyleChange, look: &Look, chrome: Option<Chrome>) -> OptionRow {
    let id = option.id;
    // A libadwaita row keeps its own layout, with the hint and the line that says where the value comes from in a
    // block under it that is as wide as the row.
    let decorate = |row: &adw::ActionRow, chrome: &Option<Chrome>| {
        let Some(chrome) = chrome else { return };
        row.set_subtitle("");
        row.add_prefix(chrome.indicator.widget());
        chrome.indicator.watch(row);
        if let Some(info) = RowInfo::attach(row, option.hint, chrome.status.as_deref()) {
            chrome.bind(move |status| info.set_status(status));
        }
    };
    // A row of the text kind has the same, with the line under the title in its own widget.
    let decorate_text = |row: &AkhTextSettingRow, hint: &'static str, chrome: &Option<Chrome>| {
        let Some(chrome) = chrome else {
            row.set_subtitle(hint);
            return;
        };
        row.set_indicator(chrome.indicator.widget());
        chrome.indicator.watch(row);
        let weak = row.downgrade();
        chrome.bind(move |status| {
            if let Some(row) = weak.upgrade() {
                row.set_subtitle(&with_status(hint, status));
            }
        });
        row.set_subtitle(&with_status(hint, chrome.status.as_deref()));
    };
    let touched = |chrome: &Option<Chrome>| {
        if let Some(chrome) = chrome {
            chrome.mark_own();
        }
    };
    match option.kind {
        StyleKind::Toggle { default } => {
            let row = adw::SwitchRow::builder().title(option.label).subtitle(option.hint).build();
            row.set_active(current.and_then(Value::as_bool).unwrap_or(default));
            decorate(row.upcast_ref(), &chrome);
            row.connect_active_notify(move |row| {
                on_change(id, Some(Value::Bool(row.is_active())));
                touched(&chrome);
            });
            OptionRow::Row(row.upcast())
        }
        StyleKind::Text => {
            let row = AkhTextSettingRow::new(option.label);
            row.set_text(current.and_then(Value::as_str).unwrap_or_default());
            decorate_text(&row, option.hint, &chrome);
            row.connect_text_changed(move |text| {
                // An empty text is no text: the part has no value of its own.
                if text.is_empty() {
                    on_change(id, None);
                    if let Some(chrome) = &chrome {
                        chrome.mark_unset();
                    }
                } else {
                    on_change(id, Some(Value::from(text.to_string())));
                    touched(&chrome);
                }
            });
            OptionRow::Widget(row.upcast())
        }
        StyleKind::Choice { choices, default } => {
            let value = current.and_then(Value::as_str).unwrap_or(default);
            let labels: Vec<&str> = choices.iter().map(|(_, label)| *label).collect();
            let row = choice_row(option.label, &labels, choices.iter().position(|(known, _)| *known == value).unwrap_or(0) as u32);
            row.set_subtitle(option.hint);
            decorate(row.upcast_ref(), &chrome);
            row.connect_selected_notify(move |row| {
                if let Some((value, _)) = choices.get(row.selected() as usize) {
                    on_change(id, Some(Value::from(*value)));
                    touched(&chrome);
                }
            });
            OptionRow::Row(row.upcast())
        }
        StyleKind::Number { min, max, step, digits, default } => {
            let value = current.and_then(Value::as_f64).unwrap_or(default).clamp(min, max);
            // A number in a panel with a stack is a row of our own, with the marker in front of the title and the
            // warning under everything.
            if let Some(chrome) = &chrome {
                let row = ResettableSpinRow::new(option.label, value, min, max, step, digits);
                row.set_subtitle(option.hint);
                row.set_warning(chrome.status.as_deref());
                row.set_indicator(&chrome.indicator);
                row.set_owned(chrome.own);
                let weak = row.downgrade();
                chrome.bind(move |status| {
                    if let Some(row) = weak.upgrade() {
                        row.set_warning(status);
                    }
                });
                let weak = row.downgrade();
                chrome.bind_owned(move |owned| {
                    if let Some(row) = weak.upgrade() {
                        row.set_owned(owned);
                    }
                });
                let chrome = Some(chrome.clone());
                row.connect_value_changed(move |value| {
                    let number = if digits == 0 { Value::from(value.round() as i64) } else { serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number) };
                    on_change(id, Some(number));
                    touched(&chrome);
                });
                return OptionRow::Widget((*row).clone().upcast());
            }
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
            let row = AkhTextSettingRow::new(option.label);
            row.set_text(&current.and_then(Value::as_f64).map(|value| format!("{value}")).unwrap_or_default());
            decorate_text(&row, option.hint, &chrome);
            let weak = row.downgrade();
            row.connect_text_changed(move |text| {
                let Some(row) = weak.upgrade() else { return };
                if text.trim().is_empty() {
                    row.set_invalid(false);
                    on_change(id, None);
                    if let Some(chrome) = &chrome {
                        chrome.mark_unset();
                    }
                } else if let Some(number) = text.trim().parse::<f64>().ok().filter(|number| number.is_finite()) {
                    row.set_invalid(false);
                    on_change(id, serde_json::Number::from_f64(number).map(Value::Number));
                    touched(&chrome);
                } else {
                    row.set_invalid(true);
                }
            });
            OptionRow::Widget(row.upcast())
        }
        StyleKind::Color => {
            let row = AkhColorSettingRow::configured(option.label, true, true, current.and_then(Value::as_str));
            row.set_default_hex(look.default_color(option.id).as_deref());
            if let Some(chrome) = &chrome {
                row.set_indicator(chrome.indicator.widget());
                chrome.indicator.watch(&row);
                let weak = row.downgrade();
                chrome.bind(move |status| {
                    if let Some(row) = weak.upgrade() {
                        row.set_subtitle(status.unwrap_or_default());
                    }
                });
                row.set_subtitle(chrome.status.as_deref().unwrap_or_default());
            }
            row.connect_hex_changed(move |hex| {
                on_change(id, hex.map(Value::from));
                touched(&chrome);
            });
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

    fn buttons_in(widget: &gtk::Widget, found: &mut Vec<gtk::Button>) {
        if let Ok(button) = widget.clone().downcast::<gtk::Button>() {
            found.push(button);
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            buttons_in(&current, found);
            child = current.next_sibling();
        }
    }

    #[relm4::gtk::test]
    fn a_value_set_at_this_level_has_a_marker_that_takes_it_away() {
        adw::init().unwrap();
        let chart = crate::state::ChartObjectV1 { chart_type: Some(ChartTypeV1::Line), ..Default::default() };
        let look = Look::of(&chart);
        let style: std::collections::BTreeMap<String, Value> = [("axes.line_color".to_string(), serde_json::json!("#d62728"))].into();
        let reset_ids: Rc<std::cell::RefCell<Vec<&'static str>>> = Rc::default();
        let sink = reset_ids.clone();
        let stack = Stack::axis(&style, AxisLevel::Axes, vec!["X Axis"], Rc::new(move |id| sink.borrow_mut().push(id)));
        let groups = build_axes_groups(&style, Rc::new(|_, _| {}), &look, &stack);
        let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
        for group in &groups {
            holder.append(group);
        }
        let mut buttons = Vec::new();
        buttons_in(holder.upcast_ref(), &mut buttons);
        let markers: Vec<&gtk::Button> = buttons.iter().filter(|button| button.has_css_class("akh-style-indicator")).collect();
        assert!(markers.len() >= 3, "every setting has a marker");
        let shown: Vec<&&gtk::Button> = markers.iter().filter(|button| button.opacity() > 0.0).collect();
        assert_eq!(shown.len(), 1, "only the one that has a value is visible");
        assert_eq!(shown[0].tooltip_text().as_deref(), Some("Reset to the theme default"));
        shown[0].emit_clicked();
        assert_eq!(*reset_ids.borrow(), ["x_axis.line_color"]);
        // An axis with the axes as its base says where it goes back to.
        let mut own = style.clone();
        own.insert("x_axis.line_color".to_string(), serde_json::json!("#1f77b4"));
        let x = Stack::axis(&own, AxisLevel::X, Vec::new(), Rc::new(|_| {}));
        let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
        for group in build_axis_groups(ChartComponentV1::XAxis, &own, Rc::new(|_, _| {}), &look, AxisLevel::X, &x) {
            panel.append(&group);
        }
        let mut buttons = Vec::new();
        buttons_in(panel.upcast_ref(), &mut buttons);
        assert!(buttons.iter().any(|button| button.tooltip_text().as_deref() == Some("Reset to the value set by Axes")));
    }

    fn labels_in(widget: &gtk::Widget, found: &mut Vec<String>) {
        if let Ok(label) = widget.clone().downcast::<gtk::Label>() {
            found.push(label.text().to_string());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            labels_in(&current, found);
            child = current.next_sibling();
        }
    }

    #[relm4::gtk::test]
    fn a_series_panel_says_what_it_takes_from_all_series() {
        adw::init().unwrap();
        let chart = crate::state::ChartObjectV1 { chart_type: Some(ChartTypeV1::Line), ..Default::default() };
        let look = Look::of(&chart);
        let all: std::collections::BTreeMap<String, Value> = [("series.smooth".to_string(), serde_json::json!(true))].into();
        let stack = Stack::layers(vec![("Series".to_string(), all.clone()), ("Selection".to_string(), Default::default())], 1, Vec::new(), Rc::new(|_| {}));
        let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
        for group in build_series_groups(&all, Rc::new(|_, _| {}), &look, Some(&stack)) {
            holder.append(&group);
        }
        let mut labels = Vec::new();
        labels_in(holder.upcast_ref(), &mut labels);
        assert!(labels.iter().any(|text| text.contains("Set by Series")), "the setting made for all series: {labels:?}");
        assert!(labels.iter().any(|text| text.contains("Theme default")), "the settings nobody set: {labels:?}");
    }

    /// Shows the panel of the axes together and that of the X axis side by side, and saves a picture of the
    /// screen when `AKHSIA_AXES_SHOT` names a file.
    #[relm4::gtk::test]
    fn shows_the_axes_panels_for_inspection() {
        let Ok(path) = std::env::var("AKHSIA_AXES_SHOT") else { return };
        adw::init().unwrap();
        let chart = crate::state::ChartObjectV1 { chart_type: Some(ChartTypeV1::Line), ..Default::default() };
        let look = Look::of(&chart);
        let style: std::collections::BTreeMap<String, Value> = [
            ("axes.line_color".to_string(), serde_json::json!("#d62728")),
            ("axes.size".to_string(), serde_json::json!(16)),
            ("x_axis.line_color".to_string(), serde_json::json!("#1f77b4")),
        ]
        .into();
        let reset: Rc<dyn Fn(&'static str)> = Rc::new(|_| {});
        let column = |groups: Vec<adw::PreferencesGroup>| {
            let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
            content.set_margin_top(12);
            content.set_margin_bottom(12);
            content.set_margin_start(12);
            content.set_margin_end(12);
            for group in groups {
                content.append(&group);
            }
            let scroller = gtk::ScrolledWindow::builder().child(&content).hexpand(true).vexpand(true).build();
            scroller
        };
        let axes = Stack::axis(&style, AxisLevel::Axes, vec!["X Axis", "Y Axis"], reset.clone());
        let x = Stack::axis(&style, AxisLevel::X, Vec::new(), reset.clone());
        let y = Stack::axis(&style, AxisLevel::Y, Vec::new(), reset);
        let noop: OnStyleChange = Rc::new(|_, _| {});
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.append(&column(build_axes_groups(&style, noop.clone(), &look, &axes)));
        row.append(&column(build_axis_groups(ChartComponentV1::XAxis, &style, noop.clone(), &look, AxisLevel::X, &x)));
        row.append(&column(build_axis_groups(ChartComponentV1::YAxis, &style, noop, &look, AxisLevel::Y, &y)));
        let window = gtk::Window::builder().default_width(1200).default_height(900).child(&row).build();
        window.present();
        let until = std::time::Instant::now() + std::time::Duration::from_millis(2000);
        while std::time::Instant::now() < until {
            gtk::glib::MainContext::default().iteration(false);
        }
        let _ = std::process::Command::new("import").args(["-window", "root", &path]).status();
    }
}
