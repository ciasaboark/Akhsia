//! Blueprint-backed runtime input widget for date prompts.
//!
//! The widget owns the date-format validation rules, exposes a calendar
//! popover for picking a date, and reports its raw text value plus validity
//! back to the prompt shell.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::state::{PromptDateConfig, PromptDateDefaultKind};
use crate::ui::date_picker;

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the date prompt input layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/prompt_dialog/date_prompt_input/date_prompt_input.blp")]
    pub struct AkhDatePromptInputContent {
        #[template_child]
        pub prompt_title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub prompt_help_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub prompt_value_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub calendar_popover_button: TemplateChild<gtk::MenuButton>,
        #[template_child]
        pub calendar_popover: TemplateChild<gtk::Popover>,
        #[template_child]
        pub prompt_calendar: TemplateChild<gtk::Calendar>,
        #[template_child]
        pub prompt_error_label: TemplateChild<gtk::Label>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhDatePromptInputContent {
        const NAME: &'static str = "AkhDatePromptInputContent";
        type Type = super::AkhDatePromptInputContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhDatePromptInputContent {}
    impl WidgetImpl for AkhDatePromptInputContent {}
    impl BoxImpl for AkhDatePromptInputContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for date prompt input.
    pub struct AkhDatePromptInputContent(ObjectSubclass<imp::AkhDatePromptInputContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhDatePromptInputContent {
    /// Creates a new content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }
}

/// Reusable runtime input widget for date prompts.
#[derive(Clone)]
pub(crate) struct AkhDatePromptInput {
    content: AkhDatePromptInputContent,
    date_format: String,
    /// The last date that the box held, for the calendar to start on.
    last_date: Rc<Cell<Option<DateReference>>>,
    value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
    validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
    content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
}

impl AkhDatePromptInput {
    /// Constructs a new date prompt input widget from the supplied config.
    pub(crate) fn from_config(config: &PromptDateConfig, current_value: Option<&str>) -> Self {
        let content = AkhDatePromptInputContent::new();
        let input = Self {
            content,
            date_format: config.date_format.clone(),
            last_date: Rc::default(),
            value_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            validity_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            content_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
        };
        input.set_text(
            current_value
                .map(str::to_string)
                .or_else(|| default_initial_value(config))
                .unwrap_or_default()
                .as_str(),
        );
        input.install_internal_handlers();
        input
    }

    /// Constructs a new date prompt input widget with prompt metadata.
    pub(crate) fn from_prompt(
        prompt: &crate::state::ReportPrompt,
        current_value: Option<&str>,
    ) -> Self {
        let config = match &prompt.data_type {
            crate::state::PromptDataType::Date(c) => c,
            _ => panic!("Expected Date prompt type"),
        };
        let content = AkhDatePromptInputContent::new();
        let input = Self {
            content,
            date_format: config.date_format.clone(),
            last_date: Rc::default(),
            value_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            validity_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            content_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
        };
        // Set title and help text
        input
            .content
            .imp()
            .prompt_title_label
            .set_text(&prompt.prompt_message);
        if let Some(help_text) = &prompt.help_text {
            input.content.imp().prompt_help_label.set_text(help_text);
            input.content.imp().prompt_help_label.set_visible(true);
        } else {
            input.content.imp().prompt_help_label.set_visible(false);
        }
        input.set_text(
            current_value
                .map(str::to_string)
                .or_else(|| default_initial_value(config))
                .unwrap_or_default()
                .as_str(),
        );
        input.install_internal_handlers();
        input
    }

    /// Returns the underlying GTK widget.
    pub(crate) fn widget(&self) -> &gtk::Box {
        self.content.as_ref()
    }

    /// Returns the underlying Blueprint-backed content widget.
    pub(crate) fn content(&self) -> &AkhDatePromptInputContent {
        &self.content
    }

    /// Returns the current raw text value from the entry.
    pub(crate) fn raw_value(&self) -> String {
        self.content.imp().prompt_value_entry.text().to_string()
    }

    /// Returns whether the current date value satisfies the configured rules.
    pub(crate) fn check_validity(&self) -> bool {
        self.validation_message().is_none()
    }

    /// Connects a listener for raw date text changes.
    pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
        self.value_changed_callbacks
            .borrow_mut()
            .push(Box::new(callback));
        self.emit_value_changed();
    }

    /// Connects a listener for validity changes.
    pub(crate) fn connect_validity_changed_listener<F: Fn(bool) + 'static>(&self, callback: F) {
        self.validity_changed_callbacks
            .borrow_mut()
            .push(Box::new(callback));
        self.emit_validity_changed();
    }

    /// Connects a listener for content changes.
    pub(crate) fn connect_content_changed_listener<F: Fn() + 'static>(&self, callback: F) {
        self.content_changed_callbacks
            .borrow_mut()
            .push(Box::new(callback));
        self.emit_content_changed();
    }

    /// Sets the raw text shown by the entry.
    pub(crate) fn set_text(&self, text: &str) {
        self.content.imp().prompt_value_entry.set_text(text);
        self.sync_validation_feedback();
    }

    /// Emits the current value to every registered listener.
    pub(crate) fn emit_value_changed(&self) {
        let value = self.raw_value();
        for callback in self.value_changed_callbacks.borrow().iter() {
            callback(value.clone());
        }
    }

    /// Emits the current validity state to every registered listener.
    pub(crate) fn emit_validity_changed(&self) {
        let is_valid = self.check_validity();
        for callback in self.validity_changed_callbacks.borrow().iter() {
            callback(is_valid);
        }
    }

    /// Emits the current content change to every registered listener.
    pub(crate) fn emit_content_changed(&self) {
        for callback in self.content_changed_callbacks.borrow().iter() {
            callback();
        }
    }

    /// Returns the inline validation message for the current text, if any.
    fn validation_message(&self) -> Option<String> {
        let date_format = self.date_format();
        if let Err(error) = validate_date_format(&date_format) {
            return Some(error);
        }

        let text = self.raw_value();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Some(format!(
                "Date value is required. Expected format: {date_format}."
            ));
        }

        parse_date_with_format(trimmed, &date_format).err()
    }

    /// Keeps the inline error label aligned with the current validation state.
    fn sync_validation_feedback(&self) {
        if let Ok(date) = parse_date_with_format(self.raw_value().trim(), &self.date_format) {
            self.last_date.set(Some(date));
        }
        let message = self.validation_message();
        self.content
            .imp()
            .prompt_error_label
            .set_visible(message.is_some());
        self.content
            .imp()
            .prompt_error_label
            .set_text(message.as_deref().unwrap_or(""));
        self.content
            .imp()
            .calendar_popover_button
            .set_sensitive(validate_date_format(&self.date_format()).is_ok());
        self.emit_value_changed();
        self.emit_validity_changed();
        self.emit_content_changed();
    }

    /// Installs internal listeners that keep the widget state synchronized.
    fn install_internal_handlers(&self) {
        {
            let input = self.clone();
            self.content
                .imp()
                .prompt_value_entry
                .connect_changed(move |_| input.sync_validation_feedback());
        }
        {
            let input = self.clone();
            date_picker::connect_day_chosen(&self.content.imp().prompt_calendar, move |calendar| {
                input.apply_calendar_selection(calendar);
            });
        }
        {
            let calendar = self.content.imp().prompt_calendar.clone();
            let last_date = self.last_date.clone();
            self.content.imp().calendar_popover.connect_show(move |_| {
                date_picker::show_date(&calendar, last_date.get().map(DateReference::parts));
            });
        }
        self.sync_validation_feedback();
    }

    /// Applies the selected calendar date to the entry using the configured format.
    fn apply_calendar_selection(&self, calendar: &gtk::Calendar) {
        let selected = calendar.date();
        let formatted = format_date_value(
            selected.year(),
            selected.month(),
            selected.day_of_month(),
            &self.date_format,
        );
        self.content.imp().prompt_value_entry.set_text(&formatted);
        self.content.imp().calendar_popover.popdown();
        self.sync_validation_feedback();
    }

    /// Returns the current trimmed date format text.
    fn date_format(&self) -> String {
        self.date_format.clone()
    }
}

/// Resolves the initial text shown by the widget when no current value exists.
pub(super) fn default_initial_value(config: &PromptDateConfig) -> Option<String> {
    if config.default_kind.uses_typed_value() {
        return optional_trimmed_text(config.default_value.as_deref().unwrap_or_default());
    }

    let reference = current_local_date_reference()?;
    Some(match config.default_kind {
        PromptDateDefaultKind::Today => resolve_today_date(reference, &config.date_format),
        PromptDateDefaultKind::Tomorrow => resolve_tomorrow_date(reference, &config.date_format),
        PromptDateDefaultKind::Yesterday => resolve_yesterday_date(reference, &config.date_format),
        PromptDateDefaultKind::BeginningOfWeek => {
            resolve_beginning_of_week_date(reference, &config.date_format)
        }
        PromptDateDefaultKind::EndOfWeek => {
            resolve_end_of_week_date(reference, &config.date_format)
        }
        PromptDateDefaultKind::TypeIn => String::new(),
    })
}

/// Converts empty strings into absent optional values.
fn optional_trimmed_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Stores the reference date used when resolving smart defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DateReference {
    /// Four-digit year.
    year: i32,
    /// One-based month.
    month: i32,
    /// One-based day of month.
    day: i32,
}

impl DateReference {
    /// Builds a reference date from the supplied calendar fields.
    pub(super) fn new(year: i32, month: i32, day: i32) -> Self {
        Self { year, month, day }
    }

    /// The year, month and day.
    pub(super) fn parts(self) -> (i32, i32, i32) {
        (self.year, self.month, self.day)
    }

    /// Returns the reference date moved forward or backward by the supplied number of days.
    fn add_days(self, offset: i64) -> Self {
        let days = days_from_civil(self.year, self.month, self.day) + offset;
        let (year, month, day) = civil_from_days(days);
        Self { year, month, day }
    }

    /// Returns the weekday as a Sunday-based index where Sunday is 0 and Saturday is 6.
    fn weekday_sunday_based(self) -> i64 {
        (days_from_civil(self.year, self.month, self.day) + 4).rem_euclid(7)
    }
}

/// Returns the current local date as a reference for smart default resolution.
pub(super) fn current_local_date_reference() -> Option<DateReference> {
    let now = glib::DateTime::now_local().ok()?;
    Some(DateReference::new(
        now.year(),
        now.month(),
        now.day_of_month(),
    ))
}

/// Resolves the `today` smart date value against a supplied reference date.
pub(super) fn resolve_today_date(reference: DateReference, format: &str) -> String {
    format_reference_date(reference, 0, format)
}

/// Resolves the `tomorrow` smart date value against a supplied reference date.
pub(super) fn resolve_tomorrow_date(reference: DateReference, format: &str) -> String {
    format_reference_date(reference, 1, format)
}

/// Resolves the `yesterday` smart date value against a supplied reference date.
pub(super) fn resolve_yesterday_date(reference: DateReference, format: &str) -> String {
    format_reference_date(reference, -1, format)
}

/// Resolves the `beginning_of_week` smart date value against a supplied reference date.
pub(super) fn resolve_beginning_of_week_date(reference: DateReference, format: &str) -> String {
    let offset = -reference.weekday_sunday_based();
    format_reference_date(reference, offset, format)
}

/// Resolves the `end_of_week` smart date value against a supplied reference date.
pub(super) fn resolve_end_of_week_date(reference: DateReference, format: &str) -> String {
    let offset = 6 - reference.weekday_sunday_based();
    format_reference_date(reference, offset, format)
}

/// Applies a day offset to a reference date and renders it with the supplied format.
pub(super) fn format_reference_date(reference: DateReference, offset: i64, format: &str) -> String {
    let resolved = reference.add_days(offset);
    format_date_value(resolved.year, resolved.month, resolved.day, format)
}

/// Represents one parsed date format token.
#[derive(Clone, Debug, PartialEq, Eq)]
enum DateFormatToken {
    /// Year token using either `YY` or `YYYY`.
    Year(usize),
    /// Month token using either `M` or `MM`.
    Month(usize),
    /// Day token using either `D` or `DD`.
    Day(usize),
    /// Literal separator text.
    Literal(String),
}

/// Parses the custom prompt date format into reusable tokens.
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

/// Validates the custom prompt date format token language.
pub(super) fn validate_date_format(format: &str) -> Result<(), String> {
    parse_date_format(format).map(|_| ())
}

/// Parses a date according to the configured prompt date format.
pub(super) fn parse_date_with_format(value: &str, format: &str) -> Result<DateReference, String> {
    let tokens = parse_date_format(format)?;
    let parsed = parse_tokens(&tokens, value, 0, 0, ParsedDate::default())
        .ok_or_else(|| format!("Date value must match the expected date format: {format}."))?;
    if parsed.month < 1 || parsed.month > 12 {
        return Err(String::from("Date month is out of range."));
    }
    if parsed.day < 1 || parsed.day > days_in_month(parsed.year, parsed.month) {
        return Err(String::from("Date day is out of range."));
    }
    Ok(DateReference::new(parsed.year, parsed.month, parsed.day))
}

/// Parsed date accumulator used by the format parser.
#[derive(Clone, Copy, Debug, Default)]
struct ParsedDate {
    year: i32,
    month: i32,
    day: i32,
}

/// Recursively parses date tokens so one-character month and day tokens can consume one or two digits.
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
            parse_fixed_digits(value, value_index, *length).and_then(|(raw, next)| {
                let year = if *length == 2 { 2000 + raw } else { raw };
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedDate { year, ..parsed },
                )
            })
        }
        DateFormatToken::Month(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(month, next)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedDate { month, ..parsed },
                )
            }),
        DateFormatToken::Day(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(day, next)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedDate { day, ..parsed },
                )
            }),
    }
}

/// Parses an exact-width numeric date field.
fn parse_fixed_digits(value: &str, start: usize, length: usize) -> Option<(i32, usize)> {
    let end = start.checked_add(length)?;
    let slice = value.get(start..end)?;
    slice
        .chars()
        .all(|character| character.is_ascii_digit())
        .then(|| slice.parse::<i32>().ok().map(|parsed| (parsed, end)))
        .flatten()
}

/// Parses one or two digits for single-character date tokens.
fn parse_variable_digits(value: &str, start: usize, token_length: usize) -> Vec<(i32, usize)> {
    if token_length == 2 {
        return parse_fixed_digits(value, start, 2).into_iter().collect();
    }
    [2, 1]
        .into_iter()
        .filter_map(|length| parse_fixed_digits(value, start, length))
        .collect()
}

/// Returns the number of days in a Gregorian month.
fn days_in_month(year: i32, month: i32) -> i32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Returns whether a Gregorian year is a leap year.
fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Formats numeric date parts using the configured prompt date format.
pub(super) fn format_date_value(year: i32, month: i32, day: i32, format: &str) -> String {
    let tokens = parse_date_format(format).unwrap_or_else(|_| {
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

/// Converts civil calendar fields into a day count relative to the Unix epoch.
fn days_from_civil(year: i32, month: i32, day: i32) -> i64 {
    let year = year as i64 - i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month = month as i64;
    let day = day as i64;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Converts a day count relative to the Unix epoch back into civil date fields.
fn civil_from_days(days: i64) -> (i32, i32, i32) {
    let days = days + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    (year as i32, month as i32, day as i32)
}

impl super::PromptWidgetValidity for AkhDatePromptInput {
    fn is_valid(&self) -> bool {
        self.check_validity()
    }

    fn value(&self) -> String {
        self.raw_value()
    }

    fn connect_validity_changed<F: Fn(bool) + 'static>(&self, callback: F) {
        self.connect_validity_changed_listener(callback)
    }

    fn connect_content_changed<F: Fn() + 'static>(&self, callback: F) {
        self.connect_content_changed_listener(callback)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// Verifies the date widget defaults to the supplied config value and starts valid.
    #[gtk::test]
    fn date_prompt_widget_uses_the_config_default_and_starts_valid() {
        let widget = AkhDatePromptInput::from_config(
            &PromptDateConfig {
                default_kind: PromptDateDefaultKind::TypeIn,
                default_value: Some(String::from("2026-06-27")),
                date_format: String::from("YYYY-MM-DD"),
            },
            None,
        );

        assert_eq!(
            widget.raw_value(),
            "2026-06-27",
            "The widget should use the config default when no current value is supplied."
        );
        assert!(
            widget.check_validity(),
            "The default date value should satisfy the configured format."
        );
    }

    /// Verifies the date widget reports validation changes when the text violates the format.
    #[gtk::test]
    fn date_prompt_widget_reports_format_validation_changes() {
        let widget = AkhDatePromptInput::from_config(
            &PromptDateConfig {
                default_kind: PromptDateDefaultKind::TypeIn,
                default_value: None,
                date_format: String::from("YYYY-MM-DD"),
            },
            Some("2026-06-27"),
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        assert_eq!(
            states.borrow().as_slice(),
            &[true],
            "Connecting the listener should immediately report the current valid state."
        );

        widget.set_text("not-a-date");
        assert_eq!(
            states.borrow().last().copied(),
            Some(false),
            "Bad date text should mark the widget invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );

        widget.set_text("2026-06-30");
        assert_eq!(
            states.borrow().last().copied(),
            Some(true),
            "A valid date should mark the widget valid again."
        );
        assert!(
            !widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should hide once the widget becomes valid."
        );
    }

    /// The calendar opens on the prompt's default at first, then on whatever was in the box last.
    #[gtk::test]
    fn the_calendar_opens_on_the_date_used_last() {
        let config = |default_kind| PromptDateConfig {
            default_kind,
            default_value: None,
            date_format: String::from("DD/MM/YYYY"),
        };
        let day = |offset: i32| {
            let date = glib::DateTime::now_local().unwrap().add_days(offset).unwrap();
            (date.year(), date.month(), date.day_of_month())
        };
        let window = gtk::Window::new();
        let opens_on = |widget: &AkhDatePromptInput| {
            window.set_child(Some(widget.widget()));
            window.present();
            let before = widget.raw_value();
            let imp = widget.content().imp();
            imp.calendar_popover.popup();
            let date = imp.prompt_calendar.date();
            imp.calendar_popover.popdown();
            assert_eq!(widget.raw_value(), before, "opening the calendar changes nothing");
            (date.year(), date.month(), date.day_of_month())
        };

        let widget = AkhDatePromptInput::from_config(&config(PromptDateDefaultKind::Tomorrow), None);
        assert_eq!(opens_on(&widget), day(1));
        widget.set_text("29/02/2024");
        assert_eq!(opens_on(&widget), (2024, 2, 29));
        for unusable in ["", "29/02/20"] {
            widget.set_text(unusable);
            assert_eq!(opens_on(&widget), (2024, 2, 29), "the last date that could be used");
        }
        let answered = AkhDatePromptInput::from_config(&config(PromptDateDefaultKind::Tomorrow), Some("05/03/2025"));
        assert_eq!(opens_on(&answered), (2025, 3, 5), "the last answer goes before the default");
        let blank = AkhDatePromptInput::from_config(&config(PromptDateDefaultKind::TypeIn), None);
        assert_eq!(opens_on(&blank), day(0));
        window.destroy();
    }

    /// Verifies the calendar popover writes the selected date back into the entry.
    #[gtk::test]
    fn date_prompt_widget_applies_calendar_selection() {
        let widget = AkhDatePromptInput::from_config(
            &PromptDateConfig {
                default_kind: PromptDateDefaultKind::TypeIn,
                default_value: None,
                date_format: String::from("YYYY-MM-DD"),
            },
            Some("2026-06-27"),
        );

        let calendar = widget.content().imp().prompt_calendar.clone();
        calendar
            .select_day(&glib::DateTime::from_local(2026, 7, 4, 0, 0, 0.0).expect("valid date"));
        widget.apply_calendar_selection(&calendar);

        assert_eq!(
            widget.raw_value(),
            "2026-07-04",
            "Selecting a day from the calendar should update the entry text."
        );
    }

    /// Verifies the date widget rejects invalid format strings.
    #[gtk::test]
    fn date_prompt_widget_rejects_invalid_format_strings() {
        // Test with an invalid format configuration
        let widget = AkhDatePromptInput::from_config(
            &PromptDateConfig {
                default_kind: PromptDateDefaultKind::TypeIn,
                default_value: None,
                date_format: String::from("YYYY-MM-DD"), // Valid format
            },
            Some("2026-06-27"),
        );

        // The widget should start valid with a valid format and valid date
        assert!(
            widget.check_validity(),
            "A valid date with a valid format should be valid."
        );

        // Now test with an invalid format by directly testing the validation logic
        // We'll use the parse_date_with_format function directly
        let result = parse_date_with_format("2026-06-27", "invalid-format");
        assert!(
            result.is_err(),
            "An invalid format string should cause parsing to fail."
        );
    }

    /// Verifies the date widget rejects impossible date values such as February 30th.
    #[gtk::test]
    fn date_prompt_widget_rejects_impossible_date_values() {
        let widget = AkhDatePromptInput::from_config(
            &PromptDateConfig {
                default_kind: PromptDateDefaultKind::TypeIn,
                default_value: None,
                date_format: String::from("YYYY-MM-DD"),
            },
            Some("2026-02-30"), // February 30th is impossible
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be invalid because February 30th is impossible
        assert_eq!(
            states.borrow().as_slice(),
            &[false],
            "An impossible date value should be invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );
        assert_eq!(
            widget.content().imp().prompt_error_label.text().to_string(),
            "Date day is out of range.",
            "The error message should indicate the day is out of range."
        );
    }

    /// Verifies the date widget accepts valid dates at the configured format.
    #[gtk::test]
    fn date_prompt_widget_accepts_valid_dates_at_configured_format() {
        let widget = AkhDatePromptInput::from_config(
            &PromptDateConfig {
                default_kind: PromptDateDefaultKind::TypeIn,
                default_value: None,
                date_format: String::from("YYYY-MM-DD"),
            },
            Some("2026-02-28"), // Valid date (non-leap year)
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be valid
        assert!(widget.check_validity(), "A valid date should be valid.");

        // Test leap year date
        widget.set_text("2024-02-29"); // Leap year - Feb 29 is valid
        assert!(
            widget.check_validity(),
            "A leap year Feb 29 date should be valid."
        );
    }
}
