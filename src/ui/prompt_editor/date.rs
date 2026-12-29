use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{PromptDateConfig, PromptDateDefaultKind};
use crate::ui::date_picker;

/// Owns the date-specific prompt configuration controls.
#[derive(Clone)]
pub(crate) struct DatePromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    default_kind_selector: gtk::ComboBoxText,
    typed_value_row: gtk::Box,
    default_value_entry: gtk::Entry,
    calendar_button: gtk::Button,
    date_format_entry: gtk::Entry,
}

impl DatePromptConfigWidgets {
    /// Builds a blank date prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptDateConfig::default())
    }

    /// Builds the date prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptDateConfig) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_hexpand(true);

        let default_kind_selector = gtk::ComboBoxText::new();
        append_default_kind(&default_kind_selector, PromptDateDefaultKind::TypeIn);
        append_default_kind(&default_kind_selector, PromptDateDefaultKind::Today);
        append_default_kind(&default_kind_selector, PromptDateDefaultKind::Tomorrow);
        append_default_kind(&default_kind_selector, PromptDateDefaultKind::Yesterday);
        append_default_kind(
            &default_kind_selector,
            PromptDateDefaultKind::BeginningOfWeek,
        );
        append_default_kind(&default_kind_selector, PromptDateDefaultKind::EndOfWeek);
        default_kind_selector.set_active_id(Some(config.default_kind.id()));
        root.append(&build_labeled_field(
            "Default Date Type",
            &default_kind_selector,
        ));

        let typed_value_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        typed_value_row.set_hexpand(true);
        let default_value_entry = gtk::Entry::new();
        default_value_entry.set_hexpand(true);
        default_value_entry.set_placeholder_text(Some("Optional default date"));
        default_value_entry.set_text(config.default_value.as_deref().unwrap_or_default());
        let calendar_button = gtk::Button::from_icon_name("x-office-calendar-symbolic");
        calendar_button.set_tooltip_text(Some("Select default date"));
        typed_value_row.append(&default_value_entry);
        typed_value_row.append(&calendar_button);
        root.append(&build_labeled_field("Default Value", &typed_value_row));

        let date_format_entry = gtk::Entry::new();
        date_format_entry.set_hexpand(true);
        date_format_entry.set_text(&config.date_format);
        root.append(&build_labeled_field("Date Format", &date_format_entry));

        let widgets = Self {
            root,
            default_kind_selector,
            typed_value_row,
            default_value_entry,
            calendar_button,
            date_format_entry,
        };
        widgets.install_calendar_popover();
        widgets.update_visibility_and_calendar_state();
        widgets.connect_internal_state_updates();
        widgets
    }

    /// Reads the current date configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptDateConfig {
        let default_kind = self.default_kind();
        PromptDateConfig {
            default_kind: default_kind.clone(),
            default_value: default_kind
                .uses_typed_value()
                .then(|| optional_trimmed_text(&self.default_value_entry.text()))
                .flatten(),
            date_format: self.date_format_entry.text().trim().to_string(),
        }
    }

    /// Returns the first validation error for the date-specific controls.
    pub(crate) fn validation_error(&self) -> Option<String> {
        let format = self.date_format_entry.text();
        let format = format.trim();
        if let Err(error) = validate_date_format(format) {
            return Some(error);
        }

        let default_kind = self.default_kind();
        if !default_kind.uses_typed_value() {
            return None;
        }

        let default_value = self.default_value_entry.text();
        let default_value = default_value.trim();
        if default_value.is_empty() {
            return None;
        }
        parse_date_with_format(default_value, format)
            .map(|_| ())
            .err()
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        let on_kind_changed = on_changed.clone();
        self.default_kind_selector
            .connect_changed(move |_| on_kind_changed());
        let on_default_changed = on_changed.clone();
        self.default_value_entry
            .connect_changed(move |_| on_default_changed());
        self.date_format_entry
            .connect_changed(move |_| on_changed());
    }

    /// Installs local UI state updates for visibility and calendar availability.
    fn connect_internal_state_updates(&self) {
        {
            let widgets = self.clone();
            self.default_kind_selector.connect_changed(move |_| {
                widgets.update_visibility_and_calendar_state();
            });
        }
        {
            let widgets = self.clone();
            self.date_format_entry.connect_changed(move |_| {
                widgets.update_visibility_and_calendar_state();
            });
        }
    }

    /// Updates typed-date visibility and disables the calendar when the format is invalid.
    fn update_visibility_and_calendar_state(&self) {
        let uses_typed_value = self.default_kind().uses_typed_value();
        self.typed_value_row.set_visible(uses_typed_value);
        self.calendar_button
            .set_sensitive(uses_typed_value && validate_date_format(&self.date_format()).is_ok());
    }

    /// Returns the selected default date kind.
    fn default_kind(&self) -> PromptDateDefaultKind {
        self.default_kind_selector
            .active_id()
            .as_deref()
            .map(PromptDateDefaultKind::from_id)
            .unwrap_or_default()
    }

    /// Returns the current trimmed date format text.
    fn date_format(&self) -> String {
        self.date_format_entry.text().trim().to_string()
    }

    /// Installs a small GTK calendar popover on the date selector button.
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
            let entry = self.default_value_entry.clone();
            let format_entry = self.date_format_entry.clone();
            self.calendar_button.connect_clicked(move |_| {
                let date = parse_date_with_format(entry.text().trim(), format_entry.text().trim()).ok();
                date_picker::show_date(&calendar, date.map(|date| (date.year, date.month, date.day)));
                popover.popup();
            });
        }
        {
            let default_value_entry = self.default_value_entry.clone();
            let date_format_entry = self.date_format_entry.clone();
            let popover = popover.clone();
            date_picker::connect_day_chosen(&calendar, move |calendar| {
                let selected = calendar.date();
                let formatted = format_date(
                    selected.year(),
                    selected.month(),
                    selected.day_of_month(),
                    date_format_entry.text().trim(),
                );
                default_value_entry.set_text(&formatted);
                popover.popdown();
            });
        }
    }
}

/// Adds one date default kind to the default type selector.
fn append_default_kind(selector: &gtk::ComboBoxText, kind: PromptDateDefaultKind) {
    selector.append(Some(kind.id()), kind.label());
}

/// Builds a vertical label/input pair for date-specific options.
fn build_labeled_field(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    row.append(&label);
    row.append(widget);
    row
}

/// Converts empty strings into absent optional values.
fn optional_trimmed_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Represents one parsed date-format token.
#[derive(Clone, Debug, PartialEq, Eq)]
enum DateFormatToken {
    /// Year token using either `YY` or `YYYY`.
    Year(usize),
    /// Month token using either `M` or `MM`.
    Month(usize),
    /// Day token using either `D` or `DD`.
    Day(usize),
    /// Literal separator text that must match exactly when parsing typed dates.
    Literal(String),
}

/// Validates a custom date format and returns parsed tokens on success.
fn parse_date_format(format: &str) -> Result<Vec<DateFormatToken>, String> {
    if format.is_empty() {
        return Err(String::from("Date format is required."));
    }

    let mut tokens = Vec::new();
    let mut year_count = 0;
    let mut month_count = 0;
    let mut day_count = 0;
    let chars = format.chars().collect::<Vec<_>>();
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        if matches!(current, 'Y' | 'M' | 'D') {
            let start = index;
            while index < chars.len() && chars[index] == current {
                index += 1;
            }
            let length = index - start;
            match current {
                'Y' if matches!(length, 2 | 4) => {
                    year_count += 1;
                    tokens.push(DateFormatToken::Year(length));
                }
                'M' if matches!(length, 1 | 2) => {
                    month_count += 1;
                    tokens.push(DateFormatToken::Month(length));
                }
                'D' if matches!(length, 1 | 2) => {
                    day_count += 1;
                    tokens.push(DateFormatToken::Day(length));
                }
                'Y' => return Err(String::from("Year block must be YY or YYYY.")),
                'M' => return Err(String::from("Month block must be M or MM.")),
                'D' => return Err(String::from("Day block must be D or DD.")),
                _ => unreachable!(),
            }
        } else {
            let start = index;
            while index < chars.len() && !matches!(chars[index], 'Y' | 'M' | 'D') {
                index += 1;
            }
            tokens.push(DateFormatToken::Literal(
                chars[start..index].iter().collect(),
            ));
        }
    }

    if year_count != 1 || month_count != 1 || day_count != 1 {
        return Err(String::from(
            "Date format must contain exactly one year, month, and day block.",
        ));
    }

    Ok(tokens)
}

/// Validates the date-format shape used by date prompt typed values.
pub(super) fn validate_date_format(format: &str) -> Result<(), String> {
    parse_date_format(format).map(|_| ())
}

/// Formats one date using the prompt editor's custom date format tokens.
pub(super) fn format_date(year: i32, month: i32, day: i32, format: &str) -> String {
    let tokens = parse_date_format(format).unwrap_or_else(|_| {
        /*
         * Calendar selection is disabled while the format is invalid.  This
         * fallback keeps the function total in case GTK emits a stale signal.
         */
        parse_date_format("YYYY-MM-DD").expect("the built-in date format should be valid")
    });
    let mut output = String::new();
    for token in tokens {
        match token {
            DateFormatToken::Year(2) => output.push_str(&format!("{:02}", year.rem_euclid(100))),
            DateFormatToken::Year(_) => output.push_str(&format!("{year:04}")),
            DateFormatToken::Month(2) => output.push_str(&format!("{month:02}")),
            DateFormatToken::Month(_) => output.push_str(&month.to_string()),
            DateFormatToken::Day(2) => output.push_str(&format!("{day:02}")),
            DateFormatToken::Day(_) => output.push_str(&day.to_string()),
            DateFormatToken::Literal(value) => output.push_str(&value),
        }
    }
    output
}

/// Date value parsed from a typed default value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ParsedDate {
    pub(super) year: i32,
    pub(super) month: i32,
    pub(super) day: i32,
}

/// Parses a typed date according to the user-specified prompt date format.
pub(super) fn parse_date_with_format(value: &str, format: &str) -> Result<ParsedDate, String> {
    let tokens = parse_date_format(format)?;
    let parsed = parse_tokens(&tokens, value, 0, 0, ParsedDate::default())
        .ok_or_else(|| String::from("Default value must match the selected date format."))?;
    if parsed.month < 1 || parsed.month > 12 {
        return Err(String::from("Default value month is out of range."));
    }
    if parsed.day < 1 || parsed.day > days_in_month(parsed.year, parsed.month) {
        return Err(String::from("Default value day is out of range."));
    }
    Ok(parsed)
}

impl Default for ParsedDate {
    /// Creates an empty parsed-date accumulator used by the recursive parser.
    fn default() -> Self {
        Self {
            year: 0,
            month: 0,
            day: 0,
        }
    }
}

/// Recursively parses date tokens so one-character D/M tokens can consume one or two digits.
fn parse_tokens(
    tokens: &[DateFormatToken],
    value: &str,
    token_index: usize,
    value_index: usize,
    parsed: ParsedDate,
) -> Option<ParsedDate> {
    if token_index == tokens.len() {
        return (value_index == value.len()).then_some(parsed);
    }

    match &tokens[token_index] {
        DateFormatToken::Literal(literal) => value[value_index..]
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
        DateFormatToken::Year(length) => {
            parse_fixed_digits(value, value_index, *length).and_then(|(raw, next_index)| {
                let year = if *length == 2 { 2000 + raw } else { raw };
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next_index,
                    ParsedDate { year, ..parsed },
                )
            })
        }
        DateFormatToken::Month(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(month, next_index)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next_index,
                    ParsedDate { month, ..parsed },
                )
            }),
        DateFormatToken::Day(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(day, next_index)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next_index,
                    ParsedDate { day, ..parsed },
                )
            }),
    }
}

/// Parses an exact-width numeric field from the date value.
fn parse_fixed_digits(value: &str, start: usize, length: usize) -> Option<(i32, usize)> {
    let end = start.checked_add(length)?;
    let slice = value.get(start..end)?;
    slice
        .chars()
        .all(|character| character.is_ascii_digit())
        .then(|| slice.parse::<i32>().ok().map(|parsed| (parsed, end)))
        .flatten()
}

/// Parses one or two digits for `D`/`M`, or exactly two digits for `DD`/`MM`.
fn parse_variable_digits(value: &str, start: usize, token_length: usize) -> Vec<(i32, usize)> {
    if token_length == 2 {
        return parse_fixed_digits(value, start, 2).into_iter().collect();
    }

    /*
     * Try two digits before one digit so values like `12/5/2026` consume the
     * complete month before matching the separator.
     */
    [2, 1]
        .into_iter()
        .filter_map(|length| parse_fixed_digits(value, start, length))
        .collect()
}

/// Returns the number of days in one month for date validation.
fn days_in_month(year: i32, month: i32) -> i32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Returns whether a year is a leap year in the Gregorian calendar.
fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

#[cfg(test)]
mod tests {
    use super::{format_date, parse_date_with_format, validate_date_format};

    /// Verifies that the date format validator accepts the expected compact token language.
    #[test]
    fn date_format_validator_accepts_supported_token_blocks() {
        /*
         * Prompt authors should be able to use common date formats without us
         * requiring a full strftime syntax.  These are the exact token shapes
         * the UI describes to the user.
         */
        for format in ["YYYY-MM-DD", "MM/DD/YY", "M/D/YYYY", "YYYYMMDD"] {
            assert!(
                validate_date_format(format).is_ok(),
                "Expected {format} to be accepted as a valid prompt date format."
            );
        }
    }

    /// Verifies that malformed date formats are rejected before they reach the calendar picker.
    #[test]
    fn date_format_validator_rejects_missing_duplicate_or_malformed_blocks() {
        /*
         * The calendar button is disabled when this validation fails.  These
         * cases protect against ambiguous or impossible formatting rules.
         */
        for format in ["YYYY-MM", "YYYY-MM-DD-DD", "YYY-MM-DD", "YYYY-MMM-DD"] {
            assert!(
                validate_date_format(format).is_err(),
                "Expected {format} to be rejected as an invalid prompt date format."
            );
        }
    }

    /// Verifies that typed defaults must match the selected format and represent real dates.
    #[test]
    fn typed_date_defaults_are_validated_against_the_selected_format() {
        /*
         * The prompt editor should reject values that merely look date-like
         * but do not match the configured field order or calendar bounds.
         */
        assert!(parse_date_with_format("2026-05-15", "YYYY-MM-DD").is_ok());
        assert!(parse_date_with_format("5/15/26", "M/D/YY").is_ok());
        assert!(parse_date_with_format("2026-15-05", "YYYY-MM-DD").is_err());
        assert!(parse_date_with_format("2026-02-30", "YYYY-MM-DD").is_err());
    }

    /// Verifies that calendar selections are written using the selected custom format.
    #[test]
    fn calendar_dates_are_formatted_with_the_custom_prompt_format() {
        /*
         * The GTK calendar returns numeric date parts.  The prompt editor owns
         * the final text formatting so it needs to honor single and double
         * character date blocks exactly.
         */
        assert_eq!(format_date(2026, 5, 2, "YYYY-MM-DD"), "2026-05-02");
        assert_eq!(format_date(2026, 5, 2, "M/D/YY"), "5/2/26");
    }
}
