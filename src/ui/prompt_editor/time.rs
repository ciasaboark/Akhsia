use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::state::PromptTimeConfig;

/// Owns the time-specific prompt configuration controls.
#[derive(Clone)]
pub(crate) struct TimePromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    default_value_entry: gtk::Entry,
    time_button: gtk::Button,
    time_format_entry: gtk::Entry,
}

impl TimePromptConfigWidgets {
    /// Builds a blank time prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptTimeConfig::default())
    }

    /// Builds the time prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptTimeConfig) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_hexpand(true);

        let value_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        value_row.set_hexpand(true);
        let default_value_entry = gtk::Entry::new();
        default_value_entry.set_hexpand(true);
        default_value_entry.set_placeholder_text(Some("Optional default time"));
        default_value_entry.set_text(config.default_value.as_deref().unwrap_or_default());
        let time_button = gtk::Button::from_icon_name("preferences-system-time-symbolic");
        time_button.set_tooltip_text(Some("Select default time"));
        value_row.append(&default_value_entry);
        value_row.append(&time_button);
        root.append(&build_labeled_field("Default Value", &value_row));

        let time_format_entry = gtk::Entry::new();
        time_format_entry.set_hexpand(true);
        time_format_entry.set_text(&config.time_format);
        root.append(&build_labeled_field("Time Format", &time_format_entry));

        let widgets = Self {
            root,
            default_value_entry,
            time_button,
            time_format_entry,
        };
        widgets.install_time_popover();
        widgets.update_time_button_state();
        widgets.connect_internal_state_updates();
        widgets
    }

    /// Reads the current time configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptTimeConfig {
        PromptTimeConfig {
            default_value: optional_trimmed_text(&self.default_value_entry.text()),
            time_format: self.time_format_entry.text().trim().to_string(),
        }
    }

    /// Returns the first validation error for the time-specific controls.
    pub(crate) fn validation_error(&self) -> Option<String> {
        let format = self.time_format_entry.text();
        let format = format.trim();
        let uses_twelve_hour_time = match parse_time_format(format) {
            Ok((_, style)) => style == HourStyle::TwelveHour,
            Err(error) => return Some(error),
        };

        let default_value = self.default_value_entry.text();
        let default_value = default_value.trim();
        if default_value.is_empty() {
            return None;
        }
        parse_time_with_format(default_value, format, uses_twelve_hour_time)
            .map(|_| ())
            .err()
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        let on_default_changed = on_changed.clone();
        self.default_value_entry
            .connect_changed(move |_| on_default_changed());
        self.time_format_entry
            .connect_changed(move |_| on_changed());
    }

    /// Installs local UI state updates for selector availability.
    fn connect_internal_state_updates(&self) {
        let widgets = self.clone();
        self.time_format_entry.connect_changed(move |_| {
            widgets.update_time_button_state();
        });
    }

    /// Disables the selector button when the format cannot be used for output.
    fn update_time_button_state(&self) {
        self.time_button
            .set_sensitive(parse_time_format(&self.time_format()).is_ok());
    }

    /// Returns the current trimmed time format text.
    fn time_format(&self) -> String {
        self.time_format_entry.text().trim().to_string()
    }

    /// Installs a custom GTK time selector popover on the selector button.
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
            let default_value_entry = self.default_value_entry.clone();
            let time_format_entry = self.time_format_entry.clone();
            let hour_spin = hour_spin.clone();
            let minute_spin = minute_spin.clone();
            let second_spin = second_spin.clone();
            let am_pm_selector = am_pm_selector.clone();
            let am_pm_group = am_pm_group.clone();
            let popover = popover.clone();
            self.time_button.connect_clicked(move |_| {
                let format = time_format_entry.text();
                let format = format.trim();
                let uses_twelve_hour_time = parse_time_format(format)
                    .map(|(_, style)| style)
                    .unwrap_or(HourStyle::TwentyFourHour)
                    == HourStyle::TwelveHour;
                sync_time_controls_from_entry(
                    &default_value_entry,
                    format,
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
            let default_value_entry = self.default_value_entry.clone();
            let time_format_entry = self.time_format_entry.clone();
            let hour_spin = hour_spin.clone();
            let minute_spin = minute_spin.clone();
            let second_spin = second_spin.clone();
            let am_pm_selector = am_pm_selector.clone();
            let popover = popover.clone();
            apply_button.connect_clicked(move |_| {
                let format = time_format_entry.text();
                let format = format.trim();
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
                default_value_entry.set_text(&format_time(time, format));
                popover.popdown();
            });
        }
    }
}

/// Builds a vertical label/input pair for time-specific options.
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

/// Updates popover controls from typed text, or falls back to the current local time.
fn sync_time_controls_from_entry(
    default_value_entry: &gtk::Entry,
    format: &str,
    uses_twelve_hour_time: bool,
    hour_spin: &gtk::SpinButton,
    minute_spin: &gtk::SpinButton,
    second_spin: &gtk::SpinButton,
    am_pm_selector: &gtk::ComboBoxText,
) {
    let parsed = optional_trimmed_text(&default_value_entry.text())
        .and_then(|value| parse_time_with_format(&value, format, uses_twelve_hour_time).ok())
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

/// Indicates whether a validated time format uses a 12-hour or 24-hour hour block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HourStyle {
    TwelveHour,
    TwentyFourHour,
}

/// Represents one parsed time-format token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TimeFormatToken {
    /// 12-hour token using either `h` or `hh`.
    Hour12(usize),
    /// 24-hour token using either `H` or `HH`.
    Hour24(usize),
    /// Minute token using either `m` or `mm`.
    Minute(usize),
    /// Second token using either `s` or `ss`.
    Second(usize),
    /// AM/PM token using either `a` or `aa`.
    AmPm(usize),
    /// Literal separator text that must match exactly when parsing typed times.
    Literal(String),
}

/// Validates a custom time format and returns parsed tokens on success.
pub(super) fn parse_time_format(format: &str) -> Result<(Vec<TimeFormatToken>, HourStyle), String> {
    if format.is_empty() {
        return Err(String::from("Time format is required."));
    }

    let mut tokens = Vec::new();
    let mut hour_12_count = 0;
    let mut hour_24_count = 0;
    let mut minute_count = 0;
    let mut second_count = 0;
    let mut am_pm_count = 0;
    let chars = format.chars().collect::<Vec<_>>();
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        if matches!(current, 'h' | 'H' | 'm' | 's' | 'a') {
            let start = index;
            while index < chars.len() && chars[index] == current {
                index += 1;
            }
            let length = index - start;
            match current {
                'h' if matches!(length, 1 | 2) => {
                    hour_12_count += 1;
                    tokens.push(TimeFormatToken::Hour12(length));
                }
                'H' if matches!(length, 1 | 2) => {
                    hour_24_count += 1;
                    tokens.push(TimeFormatToken::Hour24(length));
                }
                'm' if matches!(length, 1 | 2) => {
                    minute_count += 1;
                    tokens.push(TimeFormatToken::Minute(length));
                }
                's' if matches!(length, 1 | 2) => {
                    second_count += 1;
                    tokens.push(TimeFormatToken::Second(length));
                }
                'a' if matches!(length, 1 | 2) => {
                    am_pm_count += 1;
                    tokens.push(TimeFormatToken::AmPm(length));
                }
                'h' => return Err(String::from("12-hour block must be h or hh.")),
                'H' => return Err(String::from("24-hour block must be H or HH.")),
                'm' => return Err(String::from("Minute block must be m or mm.")),
                's' => return Err(String::from("Second block must be s or ss.")),
                'a' => return Err(String::from("AM/PM block must be a or aa.")),
                _ => unreachable!(),
            }
        } else {
            let start = index;
            while index < chars.len() && !matches!(chars[index], 'h' | 'H' | 'm' | 's' | 'a') {
                index += 1;
            }
            tokens.push(TimeFormatToken::Literal(
                chars[start..index].iter().collect(),
            ));
        }
    }

    if hour_12_count + hour_24_count != 1 || minute_count != 1 || second_count > 1 {
        return Err(String::from(
            "Time format must contain exactly one hour and minute block, and at most one second block.",
        ));
    }
    if hour_12_count == 1 && hour_24_count == 1 {
        return Err(String::from(
            "Time format cannot mix 12-hour and 24-hour hour blocks.",
        ));
    }
    if hour_12_count == 1 && am_pm_count != 1 {
        return Err(String::from(
            "12-hour time formats must contain exactly one AM/PM block.",
        ));
    }
    if hour_24_count == 1 && am_pm_count != 0 {
        return Err(String::from(
            "24-hour time formats cannot contain an AM/PM block.",
        ));
    }

    let hour_style = if hour_12_count == 1 {
        HourStyle::TwelveHour
    } else {
        HourStyle::TwentyFourHour
    };
    Ok((tokens, hour_style))
}

/// Time value selected or parsed for a prompt default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SelectedTime {
    pub(super) hour: i32,
    pub(super) minute: i32,
    pub(super) second: i32,
    pub(super) is_pm: bool,
}

/// Formats one selected time using the prompt editor's custom time format tokens.
pub(super) fn format_time(time: SelectedTime, format: &str) -> String {
    let (tokens, _) = parse_time_format(format).unwrap_or_else(|_| {
        /*
         * The selector button is disabled while the format is invalid.  This
         * fallback keeps the function total in case GTK emits a stale signal.
         */
        parse_time_format("HH:mm:ss").expect("the built-in time format should be valid")
    });
    let mut output = String::new();
    for token in tokens {
        match token {
            TimeFormatToken::Hour12(2) | TimeFormatToken::Hour24(2) => {
                output.push_str(&format!("{:02}", time.hour))
            }
            TimeFormatToken::Hour12(_) | TimeFormatToken::Hour24(_) => {
                output.push_str(&time.hour.to_string())
            }
            TimeFormatToken::Minute(2) => output.push_str(&format!("{:02}", time.minute)),
            TimeFormatToken::Minute(_) => output.push_str(&time.minute.to_string()),
            TimeFormatToken::Second(2) => output.push_str(&format!("{:02}", time.second)),
            TimeFormatToken::Second(_) => output.push_str(&time.second.to_string()),
            TimeFormatToken::AmPm(2) => output.push_str(if time.is_pm { "PM" } else { "AM" }),
            TimeFormatToken::AmPm(_) => output.push_str(if time.is_pm { "pm" } else { "am" }),
            TimeFormatToken::Literal(value) => output.push_str(&value),
        }
    }
    output
}

/// Parses a typed time according to the user-specified prompt time format.
pub(super) fn parse_time_with_format(
    value: &str,
    format: &str,
    _uses_twelve_hour_time: bool,
) -> Result<SelectedTime, String> {
    let (tokens, hour_style) = parse_time_format(format)?;
    let parsed = parse_tokens(&tokens, value, 0, 0, SelectedTime::default())
        .ok_or_else(|| String::from("Default value must match the selected time format."))?;
    if hour_style == HourStyle::TwelveHour && !(1..=12).contains(&parsed.hour) {
        return Err(String::from("Default value hour must be between 1 and 12."));
    }
    if hour_style == HourStyle::TwentyFourHour && !(0..=23).contains(&parsed.hour) {
        return Err(String::from("Default value hour must be between 0 and 23."));
    }
    if !(0..=59).contains(&parsed.minute) {
        return Err(String::from(
            "Default value minute must be between 0 and 59.",
        ));
    }
    if !(0..=59).contains(&parsed.second) {
        return Err(String::from(
            "Default value second must be between 0 and 59.",
        ));
    }
    Ok(parsed)
}

impl Default for SelectedTime {
    /// Creates an empty parsed-time accumulator used by the recursive parser.
    fn default() -> Self {
        Self {
            hour: 0,
            minute: 0,
            second: 0,
            is_pm: false,
        }
    }
}

/// Recursively parses time tokens so one-character tokens can consume one or two digits.
fn parse_tokens(
    tokens: &[TimeFormatToken],
    value: &str,
    token_index: usize,
    value_index: usize,
    parsed: SelectedTime,
) -> Option<SelectedTime> {
    if token_index == tokens.len() {
        return (value_index == value.len()).then_some(parsed);
    }

    match &tokens[token_index] {
        TimeFormatToken::Literal(literal) => value[value_index..]
            .starts_with(literal)
            .then(|| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    value_index + literal.len(),
                    parsed,
                )
            })
            .flatten(),
        TimeFormatToken::AmPm(length) => {
            parse_am_pm(value, value_index, *length).and_then(|(is_pm, next_index)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next_index,
                    SelectedTime { is_pm, ..parsed },
                )
            })
        }
        TimeFormatToken::Hour12(length) | TimeFormatToken::Hour24(length) => {
            parse_variable_digits(value, value_index, *length)
                .into_iter()
                .find_map(|(hour, next_index)| {
                    parse_tokens(
                        tokens,
                        value,
                        token_index + 1,
                        next_index,
                        SelectedTime { hour, ..parsed },
                    )
                })
        }
        TimeFormatToken::Minute(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(minute, next_index)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next_index,
                    SelectedTime { minute, ..parsed },
                )
            }),
        TimeFormatToken::Second(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(second, next_index)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next_index,
                    SelectedTime { second, ..parsed },
                )
            }),
    }
}

/// Parses an AM/PM marker from the time value.
fn parse_am_pm(value: &str, start: usize, token_length: usize) -> Option<(bool, usize)> {
    let remaining = value.get(start..)?;
    let markers = if token_length == 2 {
        [("AM", false), ("PM", true)]
    } else {
        [("am", false), ("pm", true)]
    };
    for (marker, is_pm) in markers {
        if remaining.starts_with(marker) {
            return Some((is_pm, start + marker.len()));
        }
    }
    None
}

/// Parses an exact-width numeric field from the time value.
fn parse_fixed_digits(value: &str, start: usize, length: usize) -> Option<(i32, usize)> {
    let end = start.checked_add(length)?;
    let slice = value.get(start..end)?;
    slice
        .chars()
        .all(|character| character.is_ascii_digit())
        .then(|| slice.parse::<i32>().ok().map(|parsed| (parsed, end)))
        .flatten()
}

/// Parses one or two digits for single-character tokens, or exactly two for doubled tokens.
fn parse_variable_digits(value: &str, start: usize, token_length: usize) -> Vec<(i32, usize)> {
    if token_length == 2 {
        return parse_fixed_digits(value, start, 2).into_iter().collect();
    }
    [2, 1]
        .into_iter()
        .filter_map(|length| parse_fixed_digits(value, start, length))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{HourStyle, SelectedTime, format_time, parse_time_format, parse_time_with_format};

    /// Verifies that the time format validator accepts the supported token language.
    #[test]
    fn time_format_validator_accepts_supported_token_blocks() {
        /*
         * Prompt authors need common 12-hour and 24-hour formats without
         * learning a larger formatting language.
         */
        assert_eq!(
            parse_time_format("HH:mm:ss").map(|(_, style)| style),
            Ok(HourStyle::TwentyFourHour)
        );
        assert_eq!(
            parse_time_format("h:m:s aa").map(|(_, style)| style),
            Ok(HourStyle::TwelveHour)
        );
    }

    /// Verifies that malformed time formats are rejected before enabling the selector.
    #[test]
    fn time_format_validator_rejects_duplicates_mixed_hours_and_bad_lengths() {
        /*
         * The selector button is disabled when this validation fails.  These
         * cases prevent ambiguous parsing and accidental mixed 12/24-hour
         * formats.
         */
        for format in [
            "hh:mm:mm aa",
            "HH:hh:mm",
            "HH:ss",
            "HHH:mm:ss",
            "HH:mmm:ss",
            "h:mm:ss",
            "HH:mm:ss aa",
            "h:mm:ss aaa",
        ] {
            assert!(
                parse_time_format(format).is_err(),
                "Expected {format} to be rejected as an invalid prompt time format."
            );
        }
    }

    /// Verifies that typed defaults must match the selected format and represent real times.
    #[test]
    fn typed_time_defaults_are_validated_against_the_selected_format() {
        /*
         * Single-character tokens are intentionally flexible, but values still
         * need to respect the configured field order and valid clock ranges.
         */
        assert!(parse_time_with_format("05:04:03", "HH:mm:ss", false).is_ok());
        assert!(parse_time_with_format("5:4:03", "H:m:ss", false).is_ok());
        assert!(parse_time_with_format("5:04:03 PM", "h:mm:ss aa", true).is_ok());
        assert!(parse_time_with_format("5:04:03 pm", "h:mm:ss a", true).is_ok());
        assert!(parse_time_with_format("25:04:03", "HH:mm:ss", false).is_err());
        assert!(parse_time_with_format("5:04:03", "h:mm:ss aa", true).is_err());
        assert!(parse_time_with_format("5:04:03 AM", "h:mm:ss a", true).is_err());
        assert!(parse_time_with_format("5:04:03 pm", "h:mm:ss aa", true).is_err());
    }

    /// Verifies that time selector output honors single and double token widths.
    #[test]
    fn selector_times_are_formatted_with_the_custom_prompt_format() {
        /*
         * This locks in the user-requested leading-zero behavior where single
         * token fields omit padding and doubled token fields keep padding.
         */
        let time = SelectedTime {
            hour: 5,
            minute: 4,
            second: 3,
            is_pm: false,
        };
        assert_eq!(format_time(time, "H:m:ss"), "5:4:03");
        assert_eq!(format_time(time, "HH:mm:ss"), "05:04:03");
        assert_eq!(format_time(time, "h:mm:ss aa"), "5:04:03 AM");
        assert_eq!(format_time(time, "h:mm:ss a"), "5:04:03 am");
    }
}
