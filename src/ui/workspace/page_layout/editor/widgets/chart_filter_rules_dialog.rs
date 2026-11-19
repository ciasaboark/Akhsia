//! The window that edits the advanced rules of a filter: a list of rules and whether a row has to
//! pass all of them or any one. What each kind of column can be asked comes from
//! [`crate::chart_rules::catalog`]; this only shows it.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::chart_rules::catalog::{MONTHS, RuleKind, WEEKDAYS, change_operator, first_rule, operator_id, operators};
use crate::chart_rules::{date, time};
use crate::state::{DateOpV1, FilterRuleV1, FilterRulesV1, NumberOpV1, TimeOpV1};

/// Receives the rules whenever they change; `None` when none are left.
pub(crate) type OnRules = Rc<dyn Fn(Option<FilterRulesV1>)>;

/// Opens the window for the rules of a filter on a column.
pub(crate) fn present(parent: &gtk::Window, column_name: &str, kind: RuleKind, rules: Option<FilterRulesV1>, on_rules: OnRules, on_close: Rc<dyn Fn()>) {
    let window = gtk::Window::builder().transient_for(parent).modal(true).title(format!("Advanced filters \u{b7} {column_name}")).default_width(620).default_height(460).build();
    let state = Rc::new(RefCell::new(rules.unwrap_or_default()));
    let list = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let view = Rc::new(View { kind, state: state.clone(), list: list.clone(), on_rules });

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let header = adw::HeaderBar::new();
    let done = gtk::Button::with_label("Done");
    done.add_css_class("suggested-action");
    header.pack_end(&done);
    let clear = gtk::Button::with_label("Clear rules");
    header.pack_start(&clear);

    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    for margin in [body.clone().upcast::<gtk::Widget>()] {
        margin.set_margin_top(14);
        margin.set_margin_bottom(14);
        margin.set_margin_start(16);
        margin.set_margin_end(16);
    }
    let match_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    match_row.append(&gtk::Label::new(Some("Show rows that match")));
    let combine = gtk::DropDown::from_strings(&["all", "any"]);
    combine.set_selected(u32::from(state.borrow().any));
    match_row.append(&combine);
    match_row.append(&gtk::Label::new(Some("of these rules")));
    body.append(&match_row);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    scroller.set_child(Some(&list));
    body.append(&scroller);
    let add = gtk::Button::new();
    add.set_child(Some(&adw::ButtonContent::builder().icon_name("list-add-symbolic").label("Add a rule").build()));
    add.set_halign(gtk::Align::Start);
    body.append(&add);
    root.append(&body);
    // The header bar is the window's own title bar, so the window has one set of decorations.
    window.set_titlebar(Some(&header));
    super::chart_series_dialog::install_escape_closes(&window);
    window.set_child(Some(&root));

    view.rebuild();
    {
        let view = view.clone();
        combine.connect_selected_notify(move |combine| {
            view.state.borrow_mut().any = combine.selected() == 1;
            view.commit();
        });
    }
    {
        let view = view.clone();
        add.connect_clicked(move |_| {
            view.state.borrow_mut().rules.push(first_rule(view.kind));
            view.commit();
            view.rebuild();
        });
    }
    {
        let (view, combine) = (view.clone(), combine.clone());
        clear.connect_clicked(move |_| {
            *view.state.borrow_mut() = FilterRulesV1::default();
            combine.set_selected(0);
            view.commit();
            view.rebuild();
        });
    }
    {
        let window = window.clone();
        done.connect_clicked(move |_| window.close());
    }
    window.connect_close_request(move |_| {
        on_close();
        gtk::glib::Propagation::Proceed
    });
    window.present();
}

struct View {
    kind: RuleKind,
    state: Rc<RefCell<FilterRulesV1>>,
    list: gtk::Box,
    on_rules: OnRules,
}

impl View {
    /// Reports the rules as they are.
    fn commit(&self) {
        let rules = self.state.borrow().clone();
        (self.on_rules)((!rules.rules.is_empty()).then_some(rules));
    }

    /// Changes one rule and reports it, without rebuilding the rows, so typing keeps its place.
    fn edit(&self, index: usize, change: impl FnOnce(&mut FilterRuleV1)) {
        if let Some(rule) = self.state.borrow_mut().rules.get_mut(index) {
            change(rule);
        }
        self.commit();
    }

    /// Shows a row for each rule.
    fn rebuild(self: &Rc<Self>) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let count = self.state.borrow().rules.len();
        if count == 0 {
            let note = gtk::Label::new(Some("No rules. Every value is listed."));
            note.add_css_class("dim-label");
            note.set_xalign(0.0);
            self.list.append(&note);
        }
        for index in 0..count {
            let rule = self.state.borrow().rules[index].clone();
            self.list.append(&self.rule_row(index, &rule));
        }
    }

    fn rule_row(self: &Rc<Self>, index: usize, rule: &FilterRuleV1) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.add_css_class("card");
        row.set_margin_bottom(2);
        let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        inner.set_hexpand(true);
        inner.set_margin_top(8);
        inner.set_margin_bottom(8);
        inner.set_margin_start(10);
        inner.set_margin_end(6);
        let choices = operators(self.kind);
        let labels: Vec<&str> = choices.iter().map(|operator| operator.label).collect();
        let operator = gtk::DropDown::from_strings(&labels);
        let current = operator_id(rule);
        operator.set_selected(choices.iter().position(|operator| operator.id == current).unwrap_or(0) as u32);
        {
            let view = self.clone();
            operator.connect_selected_notify(move |operator| {
                let Some(choice) = choices.get(operator.selected() as usize) else { return };
                let current = view.state.borrow().rules.get(index).map(operator_id);
                if current == Some(choice.id) {
                    return;
                }
                let previous = view.state.borrow().rules[index].clone();
                view.state.borrow_mut().rules[index] = change_operator(&previous, choice.id);
                view.commit();
                view.rebuild();
            });
        }
        inner.append(&operator);
        for widget in self.value_widgets(index, rule) {
            inner.append(&widget);
        }
        row.append(&inner);
        let remove = gtk::Button::from_icon_name("window-close-symbolic");
        remove.add_css_class("flat");
        remove.add_css_class("circular");
        remove.set_valign(gtk::Align::Center);
        remove.set_margin_end(6);
        remove.set_tooltip_text(Some("Take the rule away"));
        {
            let view = self.clone();
            remove.connect_clicked(move |_| {
                view.state.borrow_mut().rules.remove(index);
                view.commit();
                view.rebuild();
            });
        }
        row.append(&remove);
        row
    }

    /// The controls for what a rule is given: the text, numbers, days or times it compares with.
    fn value_widgets(self: &Rc<Self>, index: usize, rule: &FilterRuleV1) -> Vec<gtk::Widget> {
        let view = self.clone();
        match rule {
            FilterRuleV1::Text { value, ignore_case, .. } => {
                let entry = text_entry(value, "Text", {
                    let view = view.clone();
                    move |text| view.edit(index, |rule| if let FilterRuleV1::Text { value, .. } = rule { *value = text })
                });
                let check = check_button("Ignore case", *ignore_case, move |on| {
                    view.edit(index, |rule| if let FilterRuleV1::Text { ignore_case, .. } = rule { *ignore_case = on })
                });
                vec![entry.upcast(), check.upcast()]
            }
            FilterRuleV1::Number { op, value, upper, low_inclusive, high_inclusive } => {
                let mut widgets: Vec<gtk::Widget> = Vec::new();
                let count = matches!(op, NumberOpV1::Top | NumberOpV1::Bottom);
                match op {
                    NumberOpV1::AboveAverage | NumberOpV1::BelowAverage => {}
                    _ => {
                        let spin = number_spin(*value, count);
                        let v = view.clone();
                        spin.connect_value_changed(move |spin| v.edit(index, |rule| if let FilterRuleV1::Number { value, .. } = rule { *value = spin.value() }));
                        widgets.push(spin.upcast());
                        if count {
                            widgets.push(gtk::Label::new(Some("values")).upcast());
                        }
                    }
                }
                if matches!(op, NumberOpV1::Greater | NumberOpV1::Less) {
                    let v = view.clone();
                    widgets.push(check_button("or equal to", *low_inclusive, move |on| v.edit(index, |rule| if let FilterRuleV1::Number { low_inclusive, .. } = rule { *low_inclusive = on })).upcast());
                }
                if *op == NumberOpV1::Between {
                    let v = view.clone();
                    widgets.push(check_button("include", *low_inclusive, move |on| v.edit(index, |rule| if let FilterRuleV1::Number { low_inclusive, .. } = rule { *low_inclusive = on })).upcast());
                    widgets.push(gtk::Label::new(Some("and")).upcast());
                    let spin = number_spin(*upper, false);
                    let v = view.clone();
                    spin.connect_value_changed(move |spin| v.edit(index, |rule| if let FilterRuleV1::Number { upper, .. } = rule { *upper = spin.value() }));
                    widgets.push(spin.upcast());
                    let v = view.clone();
                    widgets.push(check_button("include", *high_inclusive, move |on| v.edit(index, |rule| if let FilterRuleV1::Number { high_inclusive, .. } = rule { *high_inclusive = on })).upcast());
                }
                widgets
            }
            FilterRuleV1::Date { op, from, to, number } => match op {
                DateOpV1::Equals | DateOpV1::Before | DateOpV1::After | DateOpV1::Between => {
                    let mut widgets: Vec<gtk::Widget> = Vec::new();
                    let first = text_entry(from, "YYYY-MM-DD", {
                        let v = view.clone();
                        move |text| v.edit(index, |rule| if let FilterRuleV1::Date { from, .. } = rule { *from = text })
                    });
                    mark_when_invalid(&first, |text| date::parse_day(text).is_some());
                    widgets.push(first.upcast());
                    if *op == DateOpV1::Between {
                        widgets.push(gtk::Label::new(Some("and")).upcast());
                        let last = text_entry(to, "YYYY-MM-DD", {
                            let v = view.clone();
                            move |text| v.edit(index, |rule| if let FilterRuleV1::Date { to, .. } = rule { *to = text })
                        });
                        mark_when_invalid(&last, |text| date::parse_day(text).is_some());
                        widgets.push(last.upcast());
                    }
                    widgets
                }
                DateOpV1::DayOfWeek | DateOpV1::Month => {
                    let names: &[&str] = if *op == DateOpV1::DayOfWeek { &WEEKDAYS } else { &MONTHS };
                    let drop = gtk::DropDown::from_strings(names);
                    drop.set_selected(number.saturating_sub(1).min(names.len() as u32 - 1));
                    drop.connect_selected_notify(move |drop| view.edit(index, |rule| if let FilterRuleV1::Date { number, .. } = rule { *number = drop.selected() + 1 }));
                    vec![drop.upcast()]
                }
                DateOpV1::DayOfMonth => {
                    let spin = gtk::SpinButton::with_range(1.0, 31.0, 1.0);
                    spin.set_value(f64::from((*number).clamp(1, 31)));
                    spin.connect_value_changed(move |spin| view.edit(index, |rule| if let FilterRuleV1::Date { number, .. } = rule { *number = spin.value() as u32 }));
                    vec![spin.upcast()]
                }
                _ => Vec::new(),
            },
            FilterRuleV1::Time { op, from, to } => {
                let mut widgets: Vec<gtk::Widget> = Vec::new();
                let first = text_entry(from, "HH:MM", {
                    let v = view.clone();
                    move |text| v.edit(index, |rule| if let FilterRuleV1::Time { from, .. } = rule { *from = text })
                });
                mark_when_invalid(&first, |text| time::parse_rule_time(text).is_some());
                widgets.push(first.upcast());
                if *op == TimeOpV1::Between {
                    widgets.push(gtk::Label::new(Some("and")).upcast());
                    let last = text_entry(to, "HH:MM", {
                        let v = view.clone();
                        move |text| v.edit(index, |rule| if let FilterRuleV1::Time { to, .. } = rule { *to = text })
                    });
                    mark_when_invalid(&last, |text| time::parse_rule_time(text).is_some());
                    widgets.push(last.upcast());
                }
                widgets
            }
            FilterRuleV1::Blank { .. } | FilterRuleV1::Boolean { .. } => Vec::new(),
        }
    }
}

fn text_entry(text: &str, placeholder: &str, on_text: impl Fn(String) + 'static) -> gtk::Entry {
    let entry = gtk::Entry::new();
    entry.set_text(text);
    entry.set_placeholder_text(Some(placeholder));
    entry.set_hexpand(true);
    entry.set_width_chars(12);
    entry.connect_changed(move |entry| on_text(entry.text().to_string()));
    entry
}

fn check_button(label: &str, active: bool, on_toggle: impl Fn(bool) + 'static) -> gtk::CheckButton {
    let check = gtk::CheckButton::with_label(label);
    check.set_active(active);
    check.connect_toggled(move |check| on_toggle(check.is_active()));
    check
}

fn number_spin(value: f64, count: bool) -> gtk::SpinButton {
    let spin = if count { gtk::SpinButton::with_range(1.0, 1_000_000.0, 1.0) } else { gtk::SpinButton::with_range(-1.0e12, 1.0e12, 1.0) };
    spin.set_digits(if count { 0 } else { 2 });
    spin.set_value(if count { value.max(1.0) } else { value });
    spin.set_width_chars(10);
    spin
}

/// Shows an entry as wrong while its text is something other than nothing or a good value.
fn mark_when_invalid(entry: &gtk::Entry, valid: impl Fn(&str) -> bool + 'static) {
    let update = move |entry: &gtk::Entry| {
        let text = entry.text();
        if text.is_empty() || valid(&text) {
            entry.remove_css_class("error");
            entry.set_tooltip_text(None);
        } else {
            entry.add_css_class("error");
            entry.set_tooltip_text(Some("Not understood, so this rule asks nothing yet"));
        }
    };
    update(entry);
    entry.connect_changed(move |entry| update(entry));
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart_rules::catalog::change_operator;

    /// Opens the window for looking at, for as many seconds as `AKHSIA_SHOW_DIALOG` says, with
    /// rules of the kind `AKHSIA_SHOW_RULES` names (`number`, `date` or `time`).
    #[relm4::gtk::test]
    #[ignore = "opens a window; run by hand with AKHSIA_SHOW_DIALOG=<seconds> AKHSIA_SHOW_RULES=<kind>"]
    fn present_the_rules_dialog() {
        let Some(seconds) = std::env::var("AKHSIA_SHOW_DIALOG").ok().and_then(|value| value.parse::<u64>().ok()) else {
            return;
        };
        adw::init().unwrap();
        let (kind, ids): (RuleKind, &[&str]) = match std::env::var("AKHSIA_SHOW_RULES").as_deref() {
            Ok("date") => (RuleKind::Date, &["date.between", "date.day_of_week", "date.this_week", "date.month"]),
            Ok("time") => (RuleKind::Time, &["time.between", "time.greater"]),
            _ => (RuleKind::Number, &["number.between", "number.top", "number.above_average", "number.greater"]),
        };
        let rules = FilterRulesV1 { any: false, rules: ids.iter().map(|id| change_operator(&first_rule(kind), id)).collect() };
        let parent = gtk::Window::new();
        parent.present();
        present(&parent, "Column", kind, Some(rules), Rc::new(|_| {}), Rc::new(|| {}));
        let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
        let context = gtk::glib::MainContext::default();
        while std::time::Instant::now() < end {
            context.iteration(false);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
