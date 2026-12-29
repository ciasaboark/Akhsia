//! Blueprint-backed runtime input widget for date-time prompts.
//!
//! The widget owns the date-time validation rules, exposes a combined
//! calendar/time popover, and reports its raw text value plus validity back to
//! the prompt shell.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::state::PromptDateTimeConfig;
use crate::ui::date_picker;

use super::date_prompt_input::{
    DateReference, default_initial_value, format_date_value, parse_date_with_format, validate_date_format,
};
use super::time_prompt_input::{
    SelectedTime, current_time, format_time, parse_time_with_format, time_format_uses_12_hour,
    validate_time_format,
};

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the date-time prompt input layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/prompt_dialog/date_time_prompt_input/date_time_prompt_input.blp"
    )]
    pub struct AkhDateTimePromptInputContent {
        #[template_child]
        pub prompt_title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub prompt_help_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub prompt_value_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub date_time_popover_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub prompt_error_label: TemplateChild<gtk::Label>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhDateTimePromptInputContent {
        const NAME: &'static str = "AkhDateTimePromptInputContent";
        type Type = super::AkhDateTimePromptInputContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhDateTimePromptInputContent {}
    impl WidgetImpl for AkhDateTimePromptInputContent {}
    impl BoxImpl for AkhDateTimePromptInputContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for date-time prompt input.
    pub struct AkhDateTimePromptInputContent(ObjectSubclass<imp::AkhDateTimePromptInputContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhDateTimePromptInputContent {
    /// Creates a new content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }
}

/// Reusable runtime input widget for date-time prompts.
#[derive(Clone)]
pub(crate) struct AkhDateTimePromptInput {
    content: AkhDateTimePromptInputContent,
    date_time_format: String,
    /// The last date that the box held, or the prompt's default, for the picker to start on.
    last_date: Rc<Cell<Option<DateReference>>>,
    /// The same for the time, as text.
    last_time: Rc<RefCell<Option<String>>>,
    value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
    validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
    content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
}

impl AkhDateTimePromptInput {
    /// Constructs a new date-time prompt input widget from the supplied config.
    pub(crate) fn from_config(config: &PromptDateTimeConfig, current_value: Option<&str>) -> Self {
        let content = AkhDateTimePromptInputContent::new();
        let input = Self {
            content,
            date_time_format: config.date_time_format.clone(),
            last_date: Rc::default(),
            last_time: Rc::default(),
            value_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            validity_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            content_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
        };
        // A default for only one of the two leaves the box empty, but the picker still starts on it.
        if let Ok(parts) = split_date_time_format(&config.date_time_format) {
            input.remember_date(default_date(config, &parts).as_deref().unwrap_or_default(), &parts);
            input.remember_time(config.default_time.as_deref().unwrap_or_default(), &parts);
        }
        input.set_text(
            current_value
                .map(str::to_string)
                .or_else(|| default_date_time_value(config))
                .unwrap_or_default()
                .as_str(),
        );
        input.install_internal_handlers();
        input
    }

    /// Constructs a new date-time prompt input widget with prompt metadata.
    pub(crate) fn from_prompt(
        prompt: &crate::state::ReportPrompt,
        current_value: Option<&str>,
    ) -> Self {
        let config = match &prompt.data_type {
            crate::state::PromptDataType::DateTime(c) => c,
            _ => panic!("Expected DateTime prompt type"),
        };
        let content = AkhDateTimePromptInputContent::new();
        let input = Self {
            content,
            date_time_format: config.date_time_format.clone(),
            last_date: Rc::default(),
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
        // A default for only one of the two leaves the box empty, but the picker still starts on it.
        if let Ok(parts) = split_date_time_format(&config.date_time_format) {
            input.remember_date(default_date(config, &parts).as_deref().unwrap_or_default(), &parts);
            input.remember_time(config.default_time.as_deref().unwrap_or_default(), &parts);
        }
        input.set_text(
            current_value
                .map(str::to_string)
                .or_else(|| default_date_time_value(config))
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
    pub(crate) fn content(&self) -> &AkhDateTimePromptInputContent {
        &self.content
    }

    /// Returns the current raw text value from the entry.
    pub(crate) fn raw_value(&self) -> String {
        self.content.imp().prompt_value_entry.text().to_string()
    }

    /// Returns whether the current date-time value satisfies the configured rules.
    pub(crate) fn check_validity(&self) -> bool {
        self.validation_message().is_none()
    }

    /// Connects a listener for raw date-time text changes.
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
        let date_time_format = self.date_time_format();
        if let Err(error) = split_date_time_format(&date_time_format) {
            return Some(error);
        }

        let text = self.raw_value();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Some(format!(
                "Date-time value is required. Expected format: {date_time_format}."
            ));
        }

        parse_date_time(trimmed, &date_time_format).err()
    }

    /// Keeps a date for the picker to start on, when it can be used.
    fn remember_date(&self, text: &str, parts: &DateTimeFormatParts) {
        if let Ok(date) = parse_date_with_format(text.trim(), &parts.date_format) {
            self.last_date.set(Some(date));
        }
    }

    /// Keeps a time for the picker to start on, when it can be used.
    fn remember_time(&self, text: &str, parts: &DateTimeFormatParts) {
        if parse_time_with_format(text.trim(), &parts.time_format).is_ok() {
            self.last_time.replace(Some(text.trim().to_string()));
        }
    }

    /// Keeps the inline error label aligned with the current validation state.
    fn sync_validation_feedback(&self) {
        if let Ok(parts) = split_date_time_format(&self.date_time_format) {
            let text = self.raw_value();
            let (date, time) = text.trim().split_once(&parts.separator).unwrap_or((text.trim(), ""));
            self.remember_date(date, &parts);
            self.remember_time(time, &parts);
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
            .date_time_popover_button
            .set_sensitive(split_date_time_format(&self.date_time_format()).is_ok());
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
        self.install_date_time_popover();
        self.sync_validation_feedback();
    }

    /// Installs a combined calendar/time popover for date-time prompt values.
    fn install_date_time_popover(&self) {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
        content.set_margin_top(8);
        content.set_margin_bottom(8);
        content.set_margin_start(8);
        content.set_margin_end(8);

        let calendar = gtk::Calendar::new();
        content.append(&calendar);

        let time_entry = gtk::Entry::new();
        let time_button = gtk::Button::from_icon_name("preferences-system-time-symbolic");
        let time_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        time_row.append(&time_entry);
        time_row.append(&time_button);
        content.append(&time_row);

        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        footer.set_halign(gtk::Align::End);
        let apply_button = gtk::Button::with_label("Apply");
        apply_button.add_css_class("suggested-action");
        footer.append(&apply_button);
        content.append(&footer);

        let popover = gtk::Popover::builder()
            .autohide(true)
            .has_arrow(true)
            .child(&content)
            .build();
        popover.set_parent(&*self.content().imp().date_time_popover_button);

        {
            let calendar = calendar.clone();
            let last_date = self.last_date.clone();
            let last_time = self.last_time.clone();
            let time_entry = time_entry.clone();
            let date_time_format = self.date_time_format();
            let popover = popover.clone();
            self.content()
                .imp()
                .date_time_popover_button
                .connect_clicked(move |_| {
                    if let Ok(parts) = split_date_time_format(&date_time_format) {
                        date_picker::show_date(&calendar, last_date.get().map(DateReference::parts));
                        let time = last_time.borrow().clone().unwrap_or_else(|| current_time_text(&parts.time_format));
                        time_entry.set_text(&time);
                        time_entry.set_placeholder_text(Some(&parts.time_format));
                    }
                    popover.popup();
                });
        }
        {
            let entry = self.content().imp().prompt_value_entry.clone();
            let time_entry = time_entry.clone();
            let date_time_format = self.date_time_format();
            let popover = popover.clone();
            apply_button.connect_clicked(move |_| {
                let Ok(parts) = split_date_time_format(&date_time_format) else {
                    return;
                };
                let selected = calendar.date();
                let date_value = format_date_value(
                    selected.year(),
                    selected.month(),
                    selected.day_of_month(),
                    &parts.date_format,
                );
                let time_value = if time_entry.text().trim().is_empty() {
                    current_time_text(&parts.time_format)
                } else {
                    time_entry.text().trim().to_string()
                };
                entry.set_text(&format!("{}{}{}", date_value, parts.separator, time_value));
                popover.popdown();
            });
        }
    }

    /// Returns the current trimmed date-time format text.
    fn date_time_format(&self) -> String {
        self.date_time_format.clone()
    }

    /// Applies a picker selection directly for tests and internal updates.
    pub(super) fn apply_date_time_selection(&self, selection: SelectedDateTime) {
        self.content.imp().prompt_value_entry.set_text(&format!(
            "{}{}{}",
            format_date_value(
                selection.year,
                selection.month,
                selection.day,
                &selection.date_format,
            ),
            selection.separator,
            format_time(selection.time, &selection.time_format)
        ));
        self.sync_validation_feedback();
    }
}

/// Resolves the initial text shown by the widget when no current value exists.
fn default_date_time_value(config: &PromptDateTimeConfig) -> Option<String> {
    let parts = split_date_time_format(&config.date_time_format).ok()?;
    let time_value = config.default_time.as_deref()?.trim();
    if time_value.is_empty() {
        return None;
    }
    let date_value = default_date(config, &parts)?;
    Some(format!("{}{}{}", date_value, parts.separator, time_value))
}

/// The prompt's default date, as text in its format.
fn default_date(config: &PromptDateTimeConfig, parts: &DateTimeFormatParts) -> Option<String> {
    default_initial_value(&crate::state::PromptDateConfig {
        default_kind: config.date_default_kind.clone(),
        default_value: config.default_date.clone(),
        date_format: parts.date_format.clone(),
    })
}

/// The current time, as text in the given format.
fn current_time_text(time_format: &str) -> String {
    format_time(current_time(time_format_uses_12_hour(time_format)), time_format)
}

/// Stores the split date-time format portions.
struct DateTimeFormatParts {
    date_format: String,
    separator: String,
    time_format: String,
}

/// Splits a date-time format into date, separator, and time portions.
fn split_date_time_format(format: &str) -> Result<DateTimeFormatParts, String> {
    let format = format.trim();
    if format.is_empty() {
        return Err(String::from("Date-time format is required."));
    }

    let Some(time_start) = format
        .char_indices()
        .find(|(_, character)| matches!(character, 'h' | 'H' | 'm' | 's' | 'a'))
        .map(|(index, _)| index)
    else {
        return Err(String::from("Date-time format must include a time format."));
    };
    let separator_start = format[..time_start]
        .char_indices()
        .rev()
        .find(|(_, character)| matches!(character, 'Y' | 'M' | 'D'))
        .map(|(index, character)| index + character.len_utf8())
        .unwrap_or(time_start);

    let date_format = format[..separator_start].to_string();
    let separator = format[separator_start..time_start].to_string();
    let time_format = format[time_start..].to_string();
    validate_date_format(&date_format)?;
    validate_time_format(&time_format)?;
    if time_format
        .chars()
        .any(|character| matches!(character, 'Y' | 'M' | 'D'))
    {
        return Err(String::from(
            "Date-time format must place all date fields before time fields.",
        ));
    }
    Ok(DateTimeFormatParts {
        date_format,
        separator,
        time_format,
    })
}

/// Parses a complete date-time string using the configured date-time format.
fn parse_date_time(value: &str, format: &str) -> Result<(), String> {
    let parts = split_date_time_format(format)?;
    let Some(separator_index) = value.find(&parts.separator) else {
        return Err(format!(
            "Value must match the expected date-time format: {format}."
        ));
    };
    let date_value = &value[..separator_index];
    let time_value = &value[separator_index + parts.separator.len()..];
    parse_date_with_format(date_value, &parts.date_format)?;
    parse_time_with_format(time_value, &parts.time_format)
        .map(|_| ())
        .map_err(|error| error)
}

/// Stores a selected date-time value for tests and helper updates.
pub(super) struct SelectedDateTime {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub date_format: String,
    pub separator: String,
    pub time: SelectedTime,
    pub time_format: String,
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::state::PromptDateDefaultKind;

    /// The picker opens on the default at first, then on what was in the box last, and Apply keeps the part that was
    /// not changed.
    #[gtk::test]
    fn the_picker_opens_on_the_date_and_time_used_last() {
        use crate::ui::date_picker::tests::descendants;
        let config = |date_default_kind, default_time: Option<&str>| PromptDateTimeConfig {
            date_default_kind,
            default_date: None,
            default_time: default_time.map(String::from),
            date_time_format: String::from("YYYY-MM-DD HH:mm"),
        };
        let day = |offset: i32| glib::DateTime::now_local().unwrap().add_days(offset).unwrap().format("%Y-%m-%d").unwrap().to_string();
        let window = gtk::Window::new();
        let open = |widget: &AkhDateTimePromptInput| {
            window.set_child(Some(widget.widget()));
            window.present();
            let button = widget.content().imp().date_time_popover_button.clone();
            button.emit_clicked();
            let calendar = descendants::<gtk::Calendar>(button.upcast_ref()).remove(0);
            let time = descendants::<gtk::Entry>(button.upcast_ref()).remove(0);
            let apply = descendants::<gtk::Button>(button.upcast_ref())
                .into_iter()
                .find(|button| button.label().as_deref() == Some("Apply"))
                .unwrap();
            (calendar.date().format("%Y-%m-%d").unwrap().to_string(), time, apply)
        };

        let widget = AkhDateTimePromptInput::from_config(&config(PromptDateDefaultKind::Tomorrow, Some("09:30")), None);
        let (date, time, _) = open(&widget);
        assert_eq!((date, time.text().to_string()), (day(1), String::from("09:30")));

        // Changing only the time keeps the date.
        widget.set_text("2024-02-29 08:00");
        let (date, time, apply) = open(&widget);
        assert_eq!((date.as_str(), time.text().as_str()), ("2024-02-29", "08:00"));
        time.set_text("17:45");
        apply.emit_clicked();
        assert_eq!(widget.raw_value(), "2024-02-29 17:45");
        widget.set_text("");
        let (date, time, _) = open(&widget);
        assert_eq!((date.as_str(), time.text().as_str()), ("2024-02-29", "17:45"), "the last values that could be used");

        // A default for the date alone leaves the box empty, but the calendar still starts on it.
        let date_only = AkhDateTimePromptInput::from_config(&config(PromptDateDefaultKind::Tomorrow, None), None);
        assert_eq!(date_only.raw_value(), "");
        let (date, time, _) = open(&date_only);
        assert_eq!(date, day(1));
        assert!(parse_time_with_format(&time.text(), "HH:mm").is_ok(), "the current time");
        let blank = AkhDateTimePromptInput::from_config(&config(PromptDateDefaultKind::TypeIn, None), None);
        assert_eq!(open(&blank).0, day(0));
        window.destroy();
    }

    /// Verifies the date-time widget defaults to the supplied config value and starts valid.
    #[gtk::test]
    fn date_time_prompt_widget_uses_the_config_default_and_starts_valid() {
        let widget = AkhDateTimePromptInput::from_config(
            &PromptDateTimeConfig {
                date_default_kind: PromptDateDefaultKind::TypeIn,
                default_date: Some(String::from("2026-06-27")),
                default_time: Some(String::from("13:45:30")),
                date_time_format: String::from("YYYY-MM-DD HH:mm:ss"),
            },
            None,
        );

        assert_eq!(
            widget.raw_value(),
            "2026-06-27 13:45:30",
            "The widget should use the config default when no current value is supplied."
        );
        assert!(
            widget.check_validity(),
            "The default date-time value should satisfy the configured format."
        );
    }

    /// Verifies the date-time widget reports validation changes when the text violates the format.
    #[gtk::test]
    fn date_time_prompt_widget_reports_format_validation_changes() {
        let widget = AkhDateTimePromptInput::from_config(
            &PromptDateTimeConfig {
                date_default_kind: PromptDateDefaultKind::TypeIn,
                default_date: None,
                default_time: None,
                date_time_format: String::from("YYYY-MM-DD HH:mm:ss"),
            },
            Some("2026-06-27 13:45:30"),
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

        widget.set_text("not-a-date-time");
        assert_eq!(
            states.borrow().last().copied(),
            Some(false),
            "Bad date-time text should mark the widget invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );

        widget.set_text("2026-06-30 08:15:30");
        assert_eq!(
            states.borrow().last().copied(),
            Some(true),
            "A valid date-time value should mark the widget valid again."
        );
        assert!(
            !widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should hide once the widget becomes valid."
        );
    }

    /// Verifies the picker helper writes a formatted date-time back into the entry.
    #[gtk::test]
    fn date_time_prompt_widget_applies_picker_selection() {
        let widget = AkhDateTimePromptInput::from_config(
            &PromptDateTimeConfig {
                date_default_kind: PromptDateDefaultKind::TypeIn,
                default_date: None,
                default_time: None,
                date_time_format: String::from("YYYY-MM-DD HH:mm:ss"),
            },
            Some("2026-06-27 13:45:30"),
        );

        widget.apply_date_time_selection(SelectedDateTime {
            year: 2026,
            month: 7,
            day: 4,
            date_format: String::from("YYYY-MM-DD"),
            separator: String::from(" "),
            time: SelectedTime {
                hour: 8,
                minute: 5,
                second: 7,
                is_pm: false,
            },
            time_format: String::from("HH:mm:ss"),
        });

        assert_eq!(
            widget.raw_value(),
            "2026-07-04 08:05:07",
            "Applying a picker selection should update the entry text."
        );
    }

    /// Verifies the date-time widget rejects malformed separators.
    #[gtk::test]
    fn date_time_prompt_widget_rejects_malformed_separators() {
        let widget = AkhDateTimePromptInput::from_config(
            &PromptDateTimeConfig {
                date_default_kind: PromptDateDefaultKind::TypeIn,
                default_date: None,
                default_time: None,
                date_time_format: String::from("YYYY-MM-DD HH:mm:ss"),
            },
            Some("2026-06-27T13:45:30"), // Wrong separator (T instead of space)
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be invalid because the separator doesn't match
        assert_eq!(
            states.borrow().as_slice(),
            &[false],
            "A value with a malformed separator should be invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );
        assert!(
            widget
                .content()
                .imp()
                .prompt_error_label
                .text()
                .to_string()
                .contains("must match the expected date-time format"),
            "The error message should indicate the format mismatch."
        );
    }

    /// Verifies the date-time widget rejects invalid date components.
    #[gtk::test]
    fn date_time_prompt_widget_rejects_invalid_date_components() {
        let widget = AkhDateTimePromptInput::from_config(
            &PromptDateTimeConfig {
                date_default_kind: PromptDateDefaultKind::TypeIn,
                default_date: None,
                default_time: None,
                date_time_format: String::from("YYYY-MM-DD HH:mm:ss"),
            },
            Some("2026-02-30 13:45:30"), // Invalid date (Feb 30)
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be invalid because Feb 30 is impossible
        assert_eq!(
            states.borrow().as_slice(),
            &[false],
            "A value with an invalid date component should be invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );
        assert_eq!(
            widget.content().imp().prompt_error_label.text().to_string(),
            "Date day is out of range.",
            "The error message should indicate the date day is out of range."
        );
    }

    /// Verifies the date-time widget rejects invalid time components.
    #[gtk::test]
    fn date_time_prompt_widget_rejects_invalid_time_components() {
        let widget = AkhDateTimePromptInput::from_config(
            &PromptDateTimeConfig {
                date_default_kind: PromptDateDefaultKind::TypeIn,
                default_date: None,
                default_time: None,
                date_time_format: String::from("YYYY-MM-DD HH:mm:ss"),
            },
            Some("2026-06-27 25:45:30"), // Invalid time (hour 25)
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
            "A value with an invalid time component should be invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );
        assert_eq!(
            widget.content().imp().prompt_error_label.text().to_string(),
            "Time hour must be between 0 and 23.",
            "The error message should indicate the time hour is out of range."
        );
    }

    /// Verifies the date-time widget accepts valid combined values.
    #[gtk::test]
    fn date_time_prompt_widget_accepts_valid_combined_values() {
        let widget = AkhDateTimePromptInput::from_config(
            &PromptDateTimeConfig {
                date_default_kind: PromptDateDefaultKind::TypeIn,
                default_date: None,
                default_time: None,
                date_time_format: String::from("YYYY-MM-DD HH:mm:ss"),
            },
            Some("2026-06-27 13:45:30"),
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be valid
        assert!(
            widget.check_validity(),
            "A valid combined value should be valid."
        );

        // Test boundary values
        widget.set_text("2026-06-27 00:00:00"); // Midnight
        assert!(
            widget.check_validity(),
            "A valid combined value at midnight should be valid."
        );

        widget.set_text("2026-06-27 23:59:59"); // End of day
        assert!(
            widget.check_validity(),
            "A valid combined value at end of day should be valid."
        );
    }
}

impl super::PromptWidgetValidity for AkhDateTimePromptInput {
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
