//! Checkbox selections and lossless cron-list conversion for friendly schedules.
use adw::prelude::*;
use relm4::gtk;

/// An all/none checkbox grid; values stay editable without discarding other frequency settings.
pub(super) struct SelectionGrid {
    pub(super) view: gtk::Box,
    buttons: Vec<gtk::CheckButton>,
}
impl SelectionGrid {
    /// Creates a wrapping grid with explicit all/none actions and every item initially selected.
    pub(super) fn new(title: &str, labels: &[String], columns: i32) -> Self {
        let view = gtk::Box::new(gtk::Orientation::Vertical, 10);
        view.set_margin_top(12);
        view.set_margin_bottom(12);
        view.set_margin_start(12);
        view.set_margin_end(12);
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let heading = gtk::Label::new(Some(title));
        heading.set_hexpand(true);
        heading.set_xalign(0.0);
        heading.add_css_class("heading");
        actions.append(&heading);
        let all = gtk::Button::with_label("All");
        let none = gtk::Button::with_label("None");
        actions.append(&all);
        actions.append(&none);
        view.append(&actions);
        let grid = gtk::Grid::builder()
            .column_spacing(10)
            .row_spacing(10)
            .column_homogeneous(true)
            .build();
        let mut buttons = Vec::new();
        for (index, label) in labels.iter().enumerate() {
            let button = gtk::CheckButton::with_label(label);
            button.set_active(true);
            grid.attach(
                &button,
                index as i32 % columns,
                index as i32 / columns,
                1,
                1,
            );
            buttons.push(button);
        }
        all.connect_clicked({
            let buttons = buttons.clone();
            move |_| {
                for button in &buttons {
                    button.set_active(true);
                }
            }
        });
        none.connect_clicked({
            let buttons = buttons.clone();
            move |_| {
                for button in &buttons {
                    button.set_active(false);
                }
            }
        });
        view.append(&grid);
        Self { view, buttons }
    }
    /// Returns selected indices in stable calendar order.
    pub(super) fn values(&self) -> Vec<u32> {
        self.buttons
            .iter()
            .enumerate()
            .filter(|(_, button)| button.is_active())
            .map(|(index, _)| index as u32)
            .collect()
    }
    /// Restores a saved list without substituting a default for an empty selection.
    pub(super) fn set_values(&self, values: &[u32]) {
        for (index, button) in self.buttons.iter().enumerate() {
            button.set_active(values.contains(&(index as u32)));
        }
    }
    /// Notifies the editor so empty selections immediately disable Save.
    pub(super) fn connect_changed(&self, callback: impl Fn() + 'static) {
        let callback = std::rc::Rc::new(callback);
        for button in &self.buttons {
            button.connect_toggled({
                let callback = callback.clone();
                move |_| callback()
            });
        }
    }
}

/// Emits only a wildcard or an explicit sorted list; an empty list is never interpreted as all.
pub(super) fn cron_list(values: &[u32], count: u32) -> Result<String, String> {
    if values.is_empty() {
        return Err("Select at least one value.".into());
    }
    if values.iter().any(|value| *value >= count) {
        return Err("Selection is outside its allowed range.".into());
    }
    let mut values = values.to_vec();
    values.sort_unstable();
    values.dedup();
    Ok(if values.len() == count as usize {
        "*".into()
    } else {
        values
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",")
    })
}
/// Reads only wildcard/list syntax emitted by this editor; custom ranges/steps stay custom.
pub(super) fn parse_list(text: &str, count: u32) -> Option<Vec<u32>> {
    if text == "*" {
        return Some((0..count).collect());
    }
    let mut result = Vec::new();
    for part in text.split(',') {
        let value = if count == 7 {
            match part {
                "SUN" => 0,
                "MON" => 1,
                "TUE" => 2,
                "WED" => 3,
                "THU" => 4,
                "FRI" => 5,
                "SAT" => 6,
                _ => part.parse().ok()?,
            }
        } else {
            part.parse().ok()?
        };
        if value >= count {
            return None;
        }
        result.push(value);
    }
    result.sort_unstable();
    result.dedup();
    (!result.is_empty()).then_some(result)
}

/// Exact friendly fields; custom ranges/steps and combined month/day restrictions remain literal.
#[derive(Debug)]
pub(super) struct FriendlyFields {
    pub(super) kind: &'static str,
    pub(super) hour: u32,
    pub(super) minute: u32,
    pub(super) hours: Vec<u32>,
    pub(super) days: Vec<u32>,
    pub(super) monthday: u32,
    pub(super) months: Vec<u32>,
}
/// Recognizes only combinations the controls can reproduce without changing execution semantics.
pub(super) fn friendly_fields(expression: &str, hint: Option<&str>) -> Option<FriendlyFields> {
    if hint == Some("cron") {
        return None;
    }
    let fields: Vec<_> = expression.split_whitespace().collect();
    if fields.len() != 5 {
        return None;
    }
    let minute = fields[0].parse::<u32>().ok().filter(|v| *v < 60)?;
    let hours = parse_list(fields[1], 24)?;
    let mut result = FriendlyFields {
        kind: "daily",
        hour: *hours.first()?,
        minute,
        hours: hours.clone(),
        days: (0..7).collect(),
        monthday: 1,
        months: (0..12).collect(),
    };
    if fields[2] == "*" && fields[3] == "*" {
        let days = parse_list(fields[4], 7)?;
        if fields[4] == "*" && (hours.len() > 1 || hint == Some("hourly")) {
            result.kind = "hourly";
            return Some(result);
        }
        if hours.len() != 1 {
            return None;
        }
        result.days = days;
        result.kind = if hint == Some("daily") {
            "daily"
        } else if hint == Some("weekly") || fields[4] != "*" {
            "weekly"
        } else {
            "daily"
        };
        return Some(result);
    }
    if hours.len() == 1 && fields[4] == "*" {
        result.months = if fields[3] == "*" { (0..12).collect() } else {
            fields[3].split(',').map(|month| month.parse::<u32>().ok().filter(|month| (1..=12).contains(month)).map(|month| month - 1)).collect::<Option<Vec<_>>>()?
        };
        result.kind = "monthly";
        result.monthday = fields[2]
            .parse::<u32>()
            .ok()
            .filter(|day| (1..=31).contains(day))?;
        return Some(result);
    }
    None
}
/// Explains cron's skip behavior without incorrectly claiming valid months are excluded.
pub(super) fn month_warning(day: u32) -> &'static str {
    match day {
        29 => "Warning: February will be skipped in non-leap years.",
        30 => "Warning: February will be skipped.",
        31 => "Warning: February, April, June, September, and November will be skipped.",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    /// Generated lists must actually skip unselected hours/days when evaluated by the scheduler.
    #[test]
    fn selected_hours_and_days_drive_real_occurrences() {
        use crate::scheduler::recurrence::ScheduleRule;
        let at = |text| {
            relm4::gtk::glib::DateTime::from_iso8601(text, None)
                .unwrap()
                .to_unix()
        };
        let hourly = ScheduleRule::CronUtc {
            expression: format!("15 {} * * *", super::cron_list(&[8, 12, 23], 24).unwrap()),
        };
        assert_eq!(
            hourly.next_after(at("2026-11-17T08:15:00Z")).unwrap(),
            Some(at("2026-11-17T12:15:00Z"))
        );
        let weekdays = ScheduleRule::CronUtc {
            expression: format!("30 9 * * {}", super::cron_list(&[1, 3, 5], 7).unwrap()),
        };
        assert_eq!(
            weekdays.next_after(at("2026-11-13T09:30:00Z")).unwrap(),
            Some(at("2026-11-16T09:30:00Z"))
        );
        let monthly = ScheduleRule::CronUtc {
            expression: "0 9 31 * *".into(),
        };
        assert_eq!(
            monthly.next_after(at("2026-04-01T00:00:00Z")).unwrap(),
            Some(at("2026-05-31T09:00:00Z")),
            "An invalid monthly date is skipped, never clamped to the last day"
        );
    }
    /// Lists must round-trip and must never turn an empty grid into an unrestricted schedule.
    #[test]
    fn cron_selection_roundtrip_and_empty_rejection() {
        assert!(super::cron_list(&[], 24).is_err());
        assert!(super::cron_list(&[24], 24).is_err());
        for (values, count, expected) in [
            (vec![0, 8, 12, 23], 24, "0,8,12,23"),
            (vec![1, 3, 5], 7, "1,3,5"),
            ((0..24).collect(), 24, "*"),
        ] {
            assert_eq!(super::cron_list(&values, count).unwrap(), expected);
            assert_eq!(super::parse_list(expected, count), Some(values));
        }
        assert_eq!(super::parse_list("MON,WED,FRI", 7), Some(vec![1, 3, 5]));
        for value in ["", "*/2", "MON-FRI", "24", "1,,2"] {
            assert!(super::parse_list(value, 24).is_none());
        }
        assert!(super::month_warning(28).is_empty());
        assert!(super::month_warning(29).contains("non-leap"));
        assert!(!super::month_warning(31).contains("March"));
    }
    /// Friendly metadata disambiguates a single selected hour and preserves explicit Custom cron.
    #[test]
    fn friendly_restore_keeps_lists_and_custom_intent() {
        let hourly = super::friendly_fields("15 8,12,23 * * *", Some("hourly")).unwrap();
        assert_eq!(hourly.hours, vec![8, 12, 23]);
        assert_eq!(hourly.kind, "hourly");
        assert_eq!(
            super::friendly_fields("0 9 * * *", Some("hourly"))
                .unwrap()
                .kind,
            "hourly"
        );
        let daily = super::friendly_fields("30 9 * * 1,3,5", Some("daily")).unwrap();
        assert_eq!(daily.days, vec![1, 3, 5]);
        assert_eq!(daily.kind, "daily");
        assert!(super::friendly_fields("0 9 * * *", Some("cron")).is_none());
        for custom in [
            "*/5 * * * *",
            "0 9 * * MON-FRI",
            "0 9 1 * MON",
            "0 24 * * *",
            "0 MON * * *",
        ] {
            assert!(
                super::friendly_fields(custom, None).is_none(),
                "Cannot silently change custom expression: {custom}"
            );
        }
        assert_eq!(
            super::friendly_fields("0 18 31 * *", None)
                .unwrap()
                .monthday,
            31
        );
    }
}
