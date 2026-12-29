//! Blueprint-backed runtime input widget for time prompts.
//!
//! The widget owns the time-format validation rules, exposes a time picker
//! popover, and reports its raw text value plus validity back to the prompt
//! shell.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::state::PromptTimeConfig;

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the time prompt input layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/prompt_dialog/time_prompt_input/time_prompt_input.blp")]
    pub struct AkhTimePromptInputContent {
        #[template_child]
        pub prompt_title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub prompt_help_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub prompt_value_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub time_popover_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub prompt_error_label: TemplateChild<gtk::Label>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhTimePromptInputContent {
        const NAME: &'static str = "AkhTimePromptInputContent";
        type Type = super::AkhTimePromptInputContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhTimePromptInputContent {}
    impl WidgetImpl for AkhTimePromptInputContent {}
    impl BoxImpl for AkhTimePromptInputContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for time prompt input.
    pub struct AkhTimePromptInputContent(ObjectSubclass<imp::AkhTimePromptInputContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhTimePromptInputContent {
    /// Creates a new content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }
}

/// Reusable runtime input widget for time prompts.
#[derive(Clone)]
pub(crate) struct AkhTimePromptInput {
    content: AkhTimePromptInputContent,
    time_format: String,
    /// The last time that the box held, for the picker to start on.
    last_time: Rc<Cell<Option<SelectedTime>>>,
    value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
    validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
    content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
}

impl AkhTimePromptInput {
    /// Constructs a new time prompt input widget from the supplied config.
    pub(crate) fn from_config(config: &PromptTimeConfig, current_value: Option<&str>) -> Self {
        let content = AkhTimePromptInputContent::new();
        let input = Self {
            content,
            time_format: config.time_format.clone(),
            last_time: Rc::default(),
            value_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            validity_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            content_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
        };
        input.set_text(
            current_value
                .map(str::to_string)
                .or_else(|| {
                    optional_trimmed_text(config.default_value.as_deref().unwrap_or_default())
                })
                .unwrap_or_default()
                .as_str(),
        );
        input.install_internal_handlers();
        input
    }

    /// Constructs a new time prompt input widget with prompt metadata.
    pub(crate) fn from_prompt(
        prompt: &crate::state::ReportPrompt,
        current_value: Option<&str>,
    ) -> Self {
        let config = match &prompt.data_type {
            crate::state::PromptDataType::Time(c) => c,
            _ => panic!("Expected Time prompt type"),
        };
        let content = AkhTimePromptInputContent::new();
        let input = Self {
            content,
            time_format: config.time_format.clone(),
            last_time: Rc::default(),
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
                .or_else(|| {
                    optional_trimmed_text(config.default_value.as_deref().unwrap_or_default())
                })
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
    pub(crate) fn content(&self) -> &AkhTimePromptInputContent {
        &self.content
    }

    /// Returns the current raw text value from the entry.
    pub(crate) fn raw_value(&self) -> String {
        self.content.imp().prompt_value_entry.text().to_string()
    }

    /// Returns whether the current time value satisfies the configured rules.
    pub(crate) fn check_validity(&self) -> bool {
        self.validation_message().is_none()
    }

    /// Connects a listener for raw time text changes.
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
        let time_format = self.time_format();
        if let Err(error) = validate_time_format(&time_format) {
            return Some(error);
        }

        let text = self.raw_value();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Some(format!(
                "Time value is required. Expected format: {time_format}."
            ));
        }

        parse_time_with_format(trimmed, &time_format).err()
    }

    /// Keeps the inline error label aligned with the current validation state.
    fn sync_validation_feedback(&self) {
        if let Ok(time) = parse_time_with_format(self.raw_value().trim(), &self.time_format) {
            self.last_time.set(Some(time));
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
            .time_popover_button
            .set_sensitive(validate_time_format(&self.time_format()).is_ok());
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
        self.install_time_popover();
        self.sync_validation_feedback();
    }

    /// Installs a custom GTK time selector popover on the selector button.
    pub(super) fn install_time_popover(&self) {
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
        // A minute-resolution schedule must not offer seconds that its saved
        // format would discard. Normal second-resolution prompts keep this control.
        let seconds_group = build_labeled_field("Second", &second_spin);
        seconds_group.set_visible(
            parse_time_format(&self.time_format).is_ok_and(|(tokens, _)| {
                tokens
                    .iter()
                    .any(|token| matches!(token, TimeToken::Second(_)))
            }),
        );
        controls_row.append(&seconds_group);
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
        popover.set_parent(&*self.content().imp().time_popover_button);

        {
            let last_time = self.last_time.clone();
            let time_format = self.time_format();
            let hour_spin = hour_spin.clone();
            let minute_spin = minute_spin.clone();
            let second_spin = second_spin.clone();
            let am_pm_selector = am_pm_selector.clone();
            let am_pm_group = am_pm_group.clone();
            let popover = popover.clone();
            self.content()
                .imp()
                .time_popover_button
                .connect_clicked(move |_| {
                    let uses_twelve_hour_time = time_format_uses_12_hour(&time_format);
                    let time = last_time.get().unwrap_or_else(|| current_time(uses_twelve_hour_time));
                    hour_spin.set_range(
                        if uses_twelve_hour_time { 1.0 } else { 0.0 },
                        if uses_twelve_hour_time { 12.0 } else { 23.0 },
                    );
                    hour_spin.set_value(f64::from(time.hour));
                    minute_spin.set_value(f64::from(time.minute));
                    second_spin.set_value(f64::from(time.second));
                    am_pm_selector.set_active_id(Some(if time.is_pm { "pm" } else { "am" }));
                    am_pm_group.set_visible(uses_twelve_hour_time);
                    popover.popup();
                });
        }

        {
            let entry = self.content().imp().prompt_value_entry.clone();
            let time_format = self.time_format();
            let hour_spin = hour_spin.clone();
            let minute_spin = minute_spin.clone();
            let second_spin = second_spin.clone();
            let am_pm_selector = am_pm_selector.clone();
            let popover = popover.clone();
            apply_button.connect_clicked(move |_| {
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
                entry.set_text(&format_time(time, &time_format));
                popover.popdown();
            });
        }
    }

    /// Returns the current trimmed time format text.
    fn time_format(&self) -> String {
        self.time_format.clone()
    }

    /// Applies a picker selection directly for tests and internal updates.
    pub(super) fn apply_time_selection(&self, time: SelectedTime) {
        self.content
            .imp()
            .prompt_value_entry
            .set_text(&format_time(time, &self.time_format()));
        self.sync_validation_feedback();
    }
}

/// Converts empty strings into absent optional values.
fn optional_trimmed_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Describes the time format family used by the parser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HourStyle {
    TwelveHour,
    TwentyFourHour,
}

/// Stores a parsed or selected time value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct SelectedTime {
    pub(super) hour: i32,
    pub(super) minute: i32,
    pub(super) second: i32,
    pub(super) is_pm: bool,
}

/// Returns the current local time projected into selector fields, for a clock of 12 or 24 hours.
pub(super) fn current_time(twelve_hours: bool) -> SelectedTime {
    if let Ok(now) = glib::DateTime::now_local() {
        let hour = now.hour();
        return SelectedTime {
            hour: crate::ui::date_picker::clock_hour(hour, twelve_hours),
            minute: now.minute(),
            second: now.second(),
            is_pm: hour >= 12,
        };
    }
    SelectedTime::default()
}

/// Validates the custom prompt time format token language.
pub(super) fn validate_time_format(format: &str) -> Result<(), String> {
    parse_time_format(format).map(|_| ())
}

/// Parses a time according to the configured prompt time format.
pub(super) fn parse_time_with_format(value: &str, format: &str) -> Result<SelectedTime, String> {
    let (tokens, uses_twelve_hour_time) = parse_time_format(format)?;
    let parsed = parse_time_tokens(&tokens, value, 0, 0, SelectedTime::default())
        .ok_or_else(|| format!("Time value must match the expected time format: {format}."))?;
    if uses_twelve_hour_time && !(1..=12).contains(&parsed.hour) {
        return Err(String::from("Time hour must be between 1 and 12."));
    }
    if !uses_twelve_hour_time && !(0..=23).contains(&parsed.hour) {
        return Err(String::from("Time hour must be between 0 and 23."));
    }
    if !(0..=59).contains(&parsed.minute) {
        return Err(String::from("Time minute must be between 0 and 59."));
    }
    if !(0..=59).contains(&parsed.second) {
        return Err(String::from("Time second must be between 0 and 59."));
    }
    Ok(parsed)
}

/// Formats a selected time using the configured prompt time format.
pub(super) fn format_time(time: SelectedTime, format: &str) -> String {
    let (tokens, _) = parse_time_format(format).unwrap_or_else(|_| {
        parse_time_format("HH:mm:ss").expect("the built-in time format should be valid")
    });
    let mut output = String::new();
    for token in tokens {
        match token {
            TimeToken::Hour12(2) | TimeToken::Hour24(2) => {
                output.push_str(&format!("{:02}", time.hour))
            }
            TimeToken::Hour12(_) | TimeToken::Hour24(_) => output.push_str(&time.hour.to_string()),
            TimeToken::Minute(2) => output.push_str(&format!("{:02}", time.minute)),
            TimeToken::Minute(_) => output.push_str(&time.minute.to_string()),
            TimeToken::Second(2) => output.push_str(&format!("{:02}", time.second)),
            TimeToken::Second(_) => output.push_str(&time.second.to_string()),
            TimeToken::AmPm(2) => output.push_str(if time.is_pm { "PM" } else { "AM" }),
            TimeToken::AmPm(_) => output.push_str(if time.is_pm { "pm" } else { "am" }),
            TimeToken::Literal(value) => output.push_str(&value),
        }
    }
    output
}

/// Returns whether the supplied format uses a 12-hour hour token.
pub(super) fn time_format_uses_12_hour(format: &str) -> bool {
    parse_time_format(format)
        .map(|(_, uses_twelve_hour_time)| uses_twelve_hour_time)
        .unwrap_or(false)
}

/// Represents one parsed time format token.
#[derive(Clone, Debug, PartialEq, Eq)]
enum TimeToken {
    Hour12(usize),
    Hour24(usize),
    Minute(usize),
    Second(usize),
    AmPm(usize),
    Literal(String),
}

/// Parses and validates the custom prompt time format token language.
fn parse_time_format(format: &str) -> Result<(Vec<TimeToken>, bool), String> {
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
                    tokens.push(TimeToken::Hour12(length));
                }
                'H' if matches!(length, 1 | 2) => {
                    hour_24_count += 1;
                    tokens.push(TimeToken::Hour24(length));
                }
                'm' if matches!(length, 1 | 2) => {
                    minute_count += 1;
                    tokens.push(TimeToken::Minute(length));
                }
                's' if matches!(length, 1 | 2) => {
                    second_count += 1;
                    tokens.push(TimeToken::Second(length));
                }
                'a' if matches!(length, 1 | 2) => {
                    am_pm_count += 1;
                    tokens.push(TimeToken::AmPm(length));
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
            tokens.push(TimeToken::Literal(chars[start..index].iter().collect()));
        }
    }

    if hour_12_count + hour_24_count != 1 || minute_count != 1 || second_count > 1 {
        return Err(String::from(
            "Time format must contain exactly one hour and minute block, and at most one second block.",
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
    Ok((tokens, hour_12_count == 1))
}

/// Recursively parses time tokens so one-character fields can consume one or two digits.
fn parse_time_tokens(
    tokens: &[TimeToken],
    value: &str,
    token_index: usize,
    value_index: usize,
    parsed: SelectedTime,
) -> Option<SelectedTime> {
    if token_index == tokens.len() {
        return (value_index == value.len()).then_some(parsed);
    }
    match &tokens[token_index] {
        TimeToken::Literal(literal) => value[value_index..]
            .starts_with(literal)
            .then(|| {
                parse_time_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    value_index + literal.len(),
                    parsed,
                )
            })
            .flatten(),
        TimeToken::Hour12(length) | TimeToken::Hour24(length) => {
            parse_time_field(value, value_index, *length).into_iter().find_map(|(hour, next)| {
                parse_time_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    SelectedTime { hour, ..parsed },
                )
            })
        }
        TimeToken::Minute(length) => {
            parse_time_field(value, value_index, *length).into_iter().find_map(|(minute, next)| {
                parse_time_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    SelectedTime { minute, ..parsed },
                )
            })
        }
        TimeToken::Second(length) => {
            parse_time_field(value, value_index, *length).into_iter().find_map(|(second, next)| {
                parse_time_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    SelectedTime { second, ..parsed },
                )
            })
        }
        TimeToken::AmPm(_) => {
            // `a` and `aa` differ only in case: both stand for two letters.
            let end = value_index.checked_add(2)?;
            let slice = value.get(value_index..end)?;
            let is_pm = match slice.to_ascii_lowercase().as_str() {
                "am" => false,
                "pm" => true,
                _ => return None,
            };
            parse_time_tokens(
                tokens,
                value,
                token_index + 1,
                end,
                SelectedTime { is_pm, ..parsed },
            )
        }
    }
}

/// Reads a number of two digits, or of one or two for a block of one letter, with the position after it.
fn parse_time_field(value: &str, start: usize, block_length: usize) -> Vec<(i32, usize)> {
    let lengths: &[usize] = if block_length == 2 { &[2] } else { &[2, 1] };
    lengths
        .iter()
        .filter_map(|length| {
            let end = start.checked_add(*length)?;
            let digits = value.get(start..end)?;
            let number = digits.bytes().all(|byte| byte.is_ascii_digit()).then(|| digits.parse().ok())??;
            Some((number, end))
        })
        .collect()
}

/// Builds a numeric spinner used by the time selector popover.
fn build_time_spin(min: f64, max: f64) -> gtk::SpinButton {
    let spin = gtk::SpinButton::with_range(min, max, 1.0);
    spin.set_digits(0);
    spin.set_width_chars(4);
    spin
}

/// Builds a vertical label/input pair for time selector controls.
fn build_labeled_field(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    row.append(&label);
    row.append(widget);
    row
}

#[cfg(test)]
mod tests {
    /// Scheduler HH:mm inputs must validate without offering/discarding a seconds value.
    #[gtk::test]
    fn minute_resolution_picker_agrees_with_backend_validation() {
        let widget = super::AkhTimePromptInput::from_config(
            &crate::state::PromptTimeConfig {
                default_value: Some("09:30".into()),
                time_format: "HH:mm".into(),
            },
            None,
        );
        assert!(
            widget.check_validity(),
            "Minute-resolution defaults must not require seconds"
        );
        let mut prompt = crate::state::ReportPrompt {
            variable_name: "time".into(),
            prompt_message: "Time".into(),
            help_text: None,
            data_type: crate::state::PromptDataType::Time(crate::state::PromptTimeConfig {
                default_value: Some("09:30".into()),
                time_format: "HH:mm".into(),
            }),
        };
        assert!(matches!(
            crate::prompt_validation::validate_prompt(&prompt),
            crate::prompt_validation::PromptValidationStatus::Valid
        ));
        widget.set_text("23:59");
        assert!(widget.check_validity());
        widget.set_text("24:00");
        assert!(!widget.check_validity());
        if let crate::state::PromptDataType::Time(config) = &mut prompt.data_type {
            config.default_value = Some("24:00".into());
        }
        assert!(matches!(
            crate::prompt_validation::validate_prompt(&prompt),
            crate::prompt_validation::PromptValidationStatus::Invalid(_)
        ));
        assert!(
            super::validate_time_format("HH:mm:ss:ss").is_err(),
            "Repeated second fields remain invalid"
        );
    }
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// Every time that the picker can write is accepted again, for each kind of block.
    #[test]
    fn written_times_are_read_back() {
        for format in ["HH:mm:ss", "H:m:s", "HH:mm", "hh:mm aa", "h:mm a", "h:m:s a"] {
            let twelve_hours = time_format_uses_12_hour(format);
            for hour in 0..24 {
                for minute in [0, 5, 59] {
                    let time = SelectedTime {
                        hour: crate::ui::date_picker::clock_hour(hour, twelve_hours),
                        minute,
                        second: 0,
                        is_pm: twelve_hours && hour >= 12,
                    };
                    let text = format_time(time, format);
                    let read = parse_time_with_format(&text, format).unwrap_or_else(|error| panic!("{text}: {error}"));
                    assert_eq!((read.hour, read.minute, read.is_pm), (time.hour, minute, time.is_pm), "{text}");
                }
            }
        }
        for (text, format) in [("1:05", "HH:mm"), ("123:05", "H:mm"), ("13:05 pm", "h:mm a"), ("1:05 p", "h:mm a")] {
            assert!(parse_time_with_format(text, format).is_err(), "{text}");
        }
    }

    /// The picker opens on the time that was in the box last, and otherwise on the current time.
    #[gtk::test]
    fn the_time_picker_opens_on_the_time_used_last() {
        let widget = AkhTimePromptInput::from_config(
            &PromptTimeConfig { default_value: Some("3:20 pm".into()), time_format: "h:mm a".into() },
            None,
        );
        let window = gtk::Window::builder().child(widget.widget()).build();
        window.present();
        let button = widget.content().imp().time_popover_button.clone();
        let opens_on = || {
            button.emit_clicked();
            let spins: Vec<gtk::SpinButton> = crate::ui::date_picker::tests::descendants(button.upcast_ref());
            let am_pm: Vec<gtk::ComboBoxText> = crate::ui::date_picker::tests::descendants(button.upcast_ref());
            (spins[0].value_as_int(), spins[1].value_as_int(), am_pm[0].active_id().unwrap().to_string())
        };
        assert_eq!(opens_on(), (3, 20, String::from("pm")));
        widget.set_text("11:05 am");
        assert_eq!(opens_on(), (11, 5, String::from("am")));
        widget.set_text("");
        assert_eq!(opens_on(), (11, 5, String::from("am")), "the last time that could be used");
        window.destroy();

        // Three in the afternoon must not turn into noon on a clock of 12 hours.
        let now = current_time(true);
        assert!((1..=12).contains(&now.hour));
        for format in ["h:mm a", "hh:mm aa"] {
            assert_eq!(parse_time_with_format(&format_time(now, format), format).map(|time| time.is_pm), Ok(now.is_pm));
        }
    }

    /// Verifies the time widget defaults to the supplied config value and starts valid.
    #[gtk::test]
    fn time_prompt_widget_uses_the_config_default_and_starts_valid() {
        let widget = AkhTimePromptInput::from_config(
            &PromptTimeConfig {
                default_value: Some(String::from("13:45:30")),
                time_format: String::from("HH:mm:ss"),
            },
            None,
        );

        assert_eq!(
            widget.raw_value(),
            "13:45:30",
            "The widget should use the config default when no current value is supplied."
        );
        assert!(
            widget.check_validity(),
            "The default time value should satisfy the configured format."
        );
    }

    /// Verifies the time widget reports validation changes when the text violates the format.
    #[gtk::test]
    fn time_prompt_widget_reports_format_validation_changes() {
        let widget = AkhTimePromptInput::from_config(
            &PromptTimeConfig {
                default_value: None,
                time_format: String::from("HH:mm:ss"),
            },
            Some("13:45:30"),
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

        widget.set_text("99:99:99");
        assert_eq!(
            states.borrow().last().copied(),
            Some(false),
            "Out-of-range values should mark the widget invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );

        widget.set_text("08:15:30");
        assert_eq!(
            states.borrow().last().copied(),
            Some(true),
            "A valid time should mark the widget valid again."
        );
        assert!(
            !widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should hide once the widget becomes valid."
        );
    }

    /// Verifies the picker helper writes a formatted time back into the entry.
    #[gtk::test]
    fn time_prompt_widget_applies_picker_selection() {
        let widget = AkhTimePromptInput::from_config(
            &PromptTimeConfig {
                default_value: None,
                time_format: String::from("HH:mm:ss"),
            },
            Some("13:45:30"),
        );

        widget.apply_time_selection(SelectedTime {
            hour: 8,
            minute: 5,
            second: 7,
            is_pm: false,
        });

        assert_eq!(
            widget.raw_value(),
            "08:05:07",
            "Applying a picker selection should update the entry text."
        );
    }

    /// Verifies the time widget rejects invalid format strings.
    #[gtk::test]
    fn time_prompt_widget_rejects_invalid_format_strings() {
        // Test with an invalid format configuration
        let widget = AkhTimePromptInput::from_config(
            &PromptTimeConfig {
                default_value: None,
                time_format: String::from("HH:mm:ss"), // Valid format
            },
            Some("13:45:30"),
        );

        // The widget should start valid with a valid format and valid time
        assert!(
            widget.check_validity(),
            "A valid time with a valid format should be valid."
        );

        // Now test with an invalid format by directly testing the validation logic
        // We'll use the parse_time_with_format function directly
        let result = parse_time_with_format("13:45:30", "invalid-format");
        assert!(
            result.is_err(),
            "An invalid format string should cause parsing to fail."
        );
    }

    /// Verifies the time widget rejects out-of-range time values.
    #[gtk::test]
    fn time_prompt_widget_rejects_out_of_range_time_values() {
        let widget = AkhTimePromptInput::from_config(
            &PromptTimeConfig {
                default_value: None,
                time_format: String::from("HH:mm:ss"),
            },
            Some("25:00:00"), // Hour 25 is out of range
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be invalid because hour 25 is out of range
        assert_eq!(
            states.borrow().as_slice(),
            &[false],
            "An out-of-range time value should be invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );
        assert_eq!(
            widget.content().imp().prompt_error_label.text().to_string(),
            "Time hour must be between 0 and 23.",
            "The error message should indicate the hour is out of range."
        );
    }

    /// Verifies the time widget accepts valid times at the configured format.
    #[gtk::test]
    fn time_prompt_widget_accepts_valid_times_at_configured_format() {
        let widget = AkhTimePromptInput::from_config(
            &PromptTimeConfig {
                default_value: None,
                time_format: String::from("HH:mm:ss"),
            },
            Some("00:00:00"), // Valid time (midnight)
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be valid
        assert!(widget.check_validity(), "A valid time should be valid.");

        // Test boundary values
        widget.set_text("23:59:59"); // Maximum valid time
        assert!(
            widget.check_validity(),
            "The maximum valid time should be valid."
        );
    }
}

impl super::PromptWidgetValidity for AkhTimePromptInput {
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
