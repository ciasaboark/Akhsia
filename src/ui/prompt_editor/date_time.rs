use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::state::{PromptDateDefaultKind, PromptDateTimeConfig};
use crate::ui::date_picker;

use super::date::{format_date, parse_date_with_format, validate_date_format};
use super::time::{
    HourStyle, SelectedTime, format_time, parse_time_format, parse_time_with_format,
};

/// Owns the date-time-specific prompt configuration controls.
#[derive(Clone)]
pub(crate) struct DateTimePromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    date_default_kind_selector: gtk::ComboBoxText,
    typed_date_row: gtk::Box,
    default_date_entry: gtk::Entry,
    calendar_button: gtk::Button,
    default_time_entry: gtk::Entry,
    time_button: gtk::Button,
    date_time_format_entry: gtk::Entry,
}

impl DateTimePromptConfigWidgets {
    /// Builds a blank date-time prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptDateTimeConfig::default())
    }

    /// Builds the date-time prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptDateTimeConfig) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_hexpand(true);

        let date_default_kind_selector = gtk::ComboBoxText::new();
        append_default_kind(&date_default_kind_selector, PromptDateDefaultKind::TypeIn);
        append_default_kind(&date_default_kind_selector, PromptDateDefaultKind::Today);
        append_default_kind(&date_default_kind_selector, PromptDateDefaultKind::Tomorrow);
        append_default_kind(
            &date_default_kind_selector,
            PromptDateDefaultKind::Yesterday,
        );
        append_default_kind(
            &date_default_kind_selector,
            PromptDateDefaultKind::BeginningOfWeek,
        );
        append_default_kind(
            &date_default_kind_selector,
            PromptDateDefaultKind::EndOfWeek,
        );
        date_default_kind_selector.set_active_id(Some(config.date_default_kind.id()));
        root.append(&build_labeled_field(
            "Default Date Type",
            &date_default_kind_selector,
        ));

        let typed_date_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        typed_date_row.set_hexpand(true);
        let default_date_entry = gtk::Entry::new();
        default_date_entry.set_hexpand(true);
        default_date_entry.set_placeholder_text(Some("Optional default date"));
        default_date_entry.set_text(config.default_date.as_deref().unwrap_or_default());
        let calendar_button = gtk::Button::from_icon_name("x-office-calendar-symbolic");
        calendar_button.set_tooltip_text(Some("Select default date"));
        typed_date_row.append(&default_date_entry);
        typed_date_row.append(&calendar_button);
        root.append(&build_labeled_field("Default Date", &typed_date_row));

        let time_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        time_row.set_hexpand(true);
        let default_time_entry = gtk::Entry::new();
        default_time_entry.set_hexpand(true);
        default_time_entry.set_placeholder_text(Some("Optional default time"));
        default_time_entry.set_text(config.default_time.as_deref().unwrap_or_default());
        let time_button = gtk::Button::from_icon_name("preferences-system-time-symbolic");
        time_button.set_tooltip_text(Some("Select default time"));
        time_row.append(&default_time_entry);
        time_row.append(&time_button);
        root.append(&build_labeled_field("Default Time", &time_row));

        let date_time_format_entry = gtk::Entry::new();
        date_time_format_entry.set_hexpand(true);
        date_time_format_entry.set_text(&config.date_time_format);
        root.append(&build_labeled_field(
            "Date-Time Format",
            &date_time_format_entry,
        ));

        let widgets = Self {
            root,
            date_default_kind_selector,
            typed_date_row,
            default_date_entry,
            calendar_button,
            default_time_entry,
            time_button,
            date_time_format_entry,
        };
        widgets.install_calendar_popover();
        widgets.install_time_popover();
        widgets.update_visibility_and_selector_state();
        widgets.connect_internal_state_updates();
        widgets
    }

    /// Reads the current date-time configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptDateTimeConfig {
        let date_default_kind = self.date_default_kind();
        PromptDateTimeConfig {
            date_default_kind: date_default_kind.clone(),
            default_date: date_default_kind
                .uses_typed_value()
                .then(|| optional_trimmed_text(&self.default_date_entry.text()))
                .flatten(),
            default_time: optional_trimmed_text(&self.default_time_entry.text()),
            date_time_format: self.date_time_format_entry.text().trim().to_string(),
        }
    }

    /// Returns the first validation error for the date-time-specific controls.
    pub(crate) fn validation_error(&self) -> Option<String> {
        let format = self.date_time_format();
        let parts = match split_date_time_format(&format) {
            Ok(parts) => parts,
            Err(error) => return Some(error),
        };

        if let Err(error) = validate_date_format(&parts.date_format) {
            return Some(error);
        }
        let uses_twelve_hour_time = match parse_time_format(&parts.time_format) {
            Ok((_, style)) => style == HourStyle::TwelveHour,
            Err(error) => return Some(error),
        };

        if self.date_default_kind().uses_typed_value() {
            let default_date = self.default_date_entry.text();
            let default_date = default_date.trim();
            if !default_date.is_empty()
                && let Err(error) = parse_date_with_format(default_date, &parts.date_format)
            {
                return Some(error);
            }
        }

        let default_time = self.default_time_entry.text();
        let default_time = default_time.trim();
        if !default_time.is_empty()
            && let Err(error) =
                parse_time_with_format(default_time, &parts.time_format, uses_twelve_hour_time)
        {
            return Some(error);
        }

        None
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        let on_kind_changed = on_changed.clone();
        self.date_default_kind_selector
            .connect_changed(move |_| on_kind_changed());
        let on_date_changed = on_changed.clone();
        self.default_date_entry
            .connect_changed(move |_| on_date_changed());
        let on_time_changed = on_changed.clone();
        self.default_time_entry
            .connect_changed(move |_| on_time_changed());
        self.date_time_format_entry
            .connect_changed(move |_| on_changed());
    }

    /// Installs local UI state updates for smart-date visibility and selector availability.
    fn connect_internal_state_updates(&self) {
        {
            let widgets = self.clone();
            self.date_default_kind_selector.connect_changed(move |_| {
                widgets.update_visibility_and_selector_state();
            });
        }
        {
            let widgets = self.clone();
            self.date_time_format_entry.connect_changed(move |_| {
                widgets.update_visibility_and_selector_state();
            });
        }
    }

    /// Updates typed-date visibility and disables selectors when their format part is invalid.
    fn update_visibility_and_selector_state(&self) {
        let uses_typed_date = self.date_default_kind().uses_typed_value();
        self.typed_date_row.set_visible(uses_typed_date);

        match split_date_time_format(&self.date_time_format()) {
            Ok(parts) => {
                self.calendar_button.set_sensitive(
                    uses_typed_date && validate_date_format(&parts.date_format).is_ok(),
                );
                self.time_button
                    .set_sensitive(parse_time_format(&parts.time_format).is_ok());
            }
            Err(_) => {
                self.calendar_button.set_sensitive(false);
                self.time_button.set_sensitive(false);
            }
        }
    }

    /// Returns the selected smart date kind.
    fn date_default_kind(&self) -> PromptDateDefaultKind {
        self.date_default_kind_selector
            .active_id()
            .as_deref()
            .map(PromptDateDefaultKind::from_id)
            .unwrap_or_default()
    }

    /// Returns the current trimmed date-time format text.
    fn date_time_format(&self) -> String {
        self.date_time_format_entry.text().trim().to_string()
    }

    /// Installs a GTK calendar popover on the date selector button.
    fn install_calendar_popover(&self) {
        let calendar = gtk::Calendar::new();
        let popover = gtk::Popover::builder()
            .autohide(true)
            .has_arrow(true)
            .child(&calendar)
            .build();
        popover.set_parent(&self.calendar_button);

        {
            let popover = popover.clone();
            let calendar = calendar.clone();
            let entry = self.default_date_entry.clone();
            let format_entry = self.date_time_format_entry.clone();
            self.calendar_button.connect_clicked(move |_| {
                let date = split_date_time_format(format_entry.text().trim())
                    .and_then(|parts| parse_date_with_format(entry.text().trim(), &parts.date_format))
                    .ok();
                date_picker::show_date(&calendar, date.map(|date| (date.year, date.month, date.day)));
                popover.popup();
            });
        }
        {
            let default_date_entry = self.default_date_entry.clone();
            let date_time_format_entry = self.date_time_format_entry.clone();
            let popover = popover.clone();
            date_picker::connect_day_chosen(&calendar, move |calendar| {
                let Ok(parts) = split_date_time_format(date_time_format_entry.text().trim()) else {
                    return;
                };
                let selected = calendar.date();
                default_date_entry.set_text(&format_date(
                    selected.year(),
                    selected.month(),
                    selected.day_of_month(),
                    &parts.date_format,
                ));
                popover.popdown();
            });
        }
    }

    /// Installs a custom GTK time selector popover on the time selector button.
    fn install_time_popover(&self) {
        let popover_content = gtk::Box::new(gtk::Orientation::Vertical, 10);
        popover_content.set_margin_top(8);
        popover_content.set_margin_bottom(8);
        popover_content.set_margin_start(8);
        popover_content.set_margin_end(8);

        let controls_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let hour_spin = build_time_spin(0.0, 23.0);
        let minute_spin = build_time_spin(0.0, 59.0);
        let second_spin = build_time_spin(0.0, 59.0);
        let am_pm_selector = gtk::ComboBoxText::new();
        am_pm_selector.append(Some("am"), "AM");
        am_pm_selector.append(Some("pm"), "PM");
        am_pm_selector.set_active_id(Some("am"));
        let am_pm_group = build_labeled_field("AM/PM", &am_pm_selector);
        am_pm_group.set_visible(false);

        controls_row.append(&build_labeled_field("Hour", &hour_spin));
        controls_row.append(&build_labeled_field("Minute", &minute_spin));
        controls_row.append(&build_labeled_field("Second", &second_spin));
        controls_row.append(&am_pm_group);
        popover_content.append(&controls_row);

        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        footer.set_halign(gtk::Align::End);
        let apply_button = gtk::Button::with_label("Apply");
        apply_button.add_css_class("suggested-action");
        footer.append(&apply_button);
        popover_content.append(&footer);

        let popover = gtk::Popover::builder()
            .autohide(true)
            .has_arrow(true)
            .child(&popover_content)
            .build();
        popover.set_parent(&self.time_button);

        {
            let default_time_entry = self.default_time_entry.clone();
            let date_time_format_entry = self.date_time_format_entry.clone();
            let hour_spin = hour_spin.clone();
            let minute_spin = minute_spin.clone();
            let second_spin = second_spin.clone();
            let am_pm_selector = am_pm_selector.clone();
            let am_pm_group = am_pm_group.clone();
            let popover = popover.clone();
            self.time_button.connect_clicked(move |_| {
                let Ok(parts) = split_date_time_format(date_time_format_entry.text().trim()) else {
                    return;
                };
                let uses_twelve_hour_time = parse_time_format(&parts.time_format)
                    .map(|(_, style)| style == HourStyle::TwelveHour)
                    .unwrap_or(false);
                sync_time_controls_from_entry(
                    &default_time_entry,
                    &parts.time_format,
                    uses_twelve_hour_time,
                    &hour_spin,
                    &minute_spin,
                    &second_spin,
                    &am_pm_selector,
                );
                am_pm_group.set_visible(uses_twelve_hour_time);
                popover.popup();
            });
        }

        {
            let default_time_entry = self.default_time_entry.clone();
            let date_time_format_entry = self.date_time_format_entry.clone();
            let hour_spin = hour_spin.clone();
            let minute_spin = minute_spin.clone();
            let second_spin = second_spin.clone();
            let am_pm_selector = am_pm_selector.clone();
            let popover = popover.clone();
            apply_button.connect_clicked(move |_| {
                let Ok(parts) = split_date_time_format(date_time_format_entry.text().trim()) else {
                    return;
                };
                let time = SelectedTime {
                    hour: hour_spin.value_as_int(),
                    minute: minute_spin.value_as_int(),
                    second: second_spin.value_as_int(),
                    is_pm: am_pm_selector
                        .active_id()
                        .as_deref()
                        .map(|value| value == "pm")
                        .unwrap_or(false),
                };
                default_time_entry.set_text(&format_time(time, &parts.time_format));
                popover.popdown();
            });
        }
    }
}

/// Adds one date default kind to the smart-date selector.
fn append_default_kind(selector: &gtk::ComboBoxText, kind: PromptDateDefaultKind) {
    selector.append(Some(kind.id()), kind.label());
}

/// Builds a vertical label/input pair for date-time-specific options.
fn build_labeled_field(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    row.append(&label);
    row.append(widget);
    row
}

/// Builds one numeric spinner used by the time selector popover.
fn build_time_spin(min: f64, max: f64) -> gtk::SpinButton {
    let spin = gtk::SpinButton::with_range(min, max, 1.0);
    spin.set_digits(0);
    spin.set_width_chars(4);
    spin
}

/// Converts empty strings into absent optional values.
fn optional_trimmed_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Updates time controls from typed text, or falls back to the current local time.
fn sync_time_controls_from_entry(
    default_time_entry: &gtk::Entry,
    time_format: &str,
    uses_twelve_hour_time: bool,
    hour_spin: &gtk::SpinButton,
    minute_spin: &gtk::SpinButton,
    second_spin: &gtk::SpinButton,
    am_pm_selector: &gtk::ComboBoxText,
) {
    let parsed = optional_trimmed_text(&default_time_entry.text())
        .and_then(|value| parse_time_with_format(&value, time_format, uses_twelve_hour_time).ok())
        .unwrap_or_else(|| current_time(uses_twelve_hour_time));
    hour_spin.set_range(
        if uses_twelve_hour_time { 1.0 } else { 0.0 },
        if uses_twelve_hour_time { 12.0 } else { 23.0 },
    );
    hour_spin.set_value(parsed.hour as f64);
    minute_spin.set_value(parsed.minute as f64);
    second_spin.set_value(parsed.second as f64);
    am_pm_selector.set_active_id(Some(if parsed.is_pm { "pm" } else { "am" }));
}

/// Returns the current local time projected into selector fields, for a clock of 12 or 24 hours.
fn current_time(twelve_hours: bool) -> SelectedTime {
    if let Ok(now) = glib::DateTime::now_local() {
        let hour = now.hour();
        return SelectedTime {
            hour: crate::ui::date_picker::clock_hour(hour, twelve_hours),
            minute: now.minute(),
            second: now.second(),
            is_pm: hour >= 12,
        };
    }
    SelectedTime {
        hour: 0,
        minute: 0,
        second: 0,
        is_pm: false,
    }
}

/// Stores the split date and time format portions from a date-time format.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DateTimeFormatParts {
    date_format: String,
    time_format: String,
}

/// Splits a date-time format into date and time portions, requiring date before time.
fn split_date_time_format(format: &str) -> Result<DateTimeFormatParts, String> {
    let format = format.trim();
    if format.is_empty() {
        return Err(String::from("Date-time format is required."));
    }

    let mut first_time_index = None;
    for (index, character) in format.char_indices() {
        if matches!(character, 'h' | 'H' | 'm' | 's' | 'a') {
            first_time_index = Some(index);
            break;
        }
    }
    let Some(first_time_index) = first_time_index else {
        return Err(String::from("Date-time format must include a time format."));
    };

    let date_format = format[..first_time_index].trim_end().to_string();
    let time_format = format[first_time_index..].trim_start().to_string();
    if date_format.is_empty() {
        return Err(String::from(
            "Date-time format must include a date format before the time format.",
        ));
    }
    if time_format
        .chars()
        .any(|character| matches!(character, 'Y' | 'M' | 'D'))
    {
        return Err(String::from(
            "Date-time format must place all date fields before time fields.",
        ));
    }

    validate_date_format(&date_format)?;
    parse_time_format(&time_format)?;

    Ok(DateTimeFormatParts {
        date_format,
        time_format,
    })
}

#[cfg(test)]
mod tests {
    use super::split_date_time_format;

    /// Verifies that normal date-time formats split into reusable date and time formats.
    #[test]
    fn date_time_format_split_accepts_date_before_time() {
        /*
         * The date-time editor drives separate date and time popup buttons from
         * a single format string, so the split needs to preserve each subformat.
         */
        let parts = split_date_time_format("YYYY-MM-DD HH:mm:ss")
            .expect("standard date-time format should split cleanly.");
        assert_eq!(parts.date_format, "YYYY-MM-DD");
        assert_eq!(parts.time_format, "HH:mm:ss");

        let parts = split_date_time_format("MM/DD/YYYY h:mm:ss aa")
            .expect("12-hour date-time format should split cleanly.");
        assert_eq!(parts.date_format, "MM/DD/YYYY");
        assert_eq!(parts.time_format, "h:mm:ss aa");
    }

    /// Verifies that unsupported or ambiguous date-time layouts are rejected.
    #[test]
    fn date_time_format_split_rejects_missing_or_reordered_parts() {
        /*
         * Keeping the date before the time makes the two popup buttons
         * deterministic and avoids ambiguous literals between token groups.
         */
        for format in ["YYYY-MM-DD", "HH:mm:ss", "HH:mm:ss YYYY-MM-DD"] {
            assert!(
                split_date_time_format(format).is_err(),
                "Expected {format} to be rejected as an invalid date-time format."
            );
        }
    }
}
