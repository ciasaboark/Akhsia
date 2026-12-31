//! Blueprint-backed runtime input widget for date prompts.
//!
//! The widget owns the date-format validation rules, exposes a calendar
//! popover for picking a date, and reports its raw text value plus validity
//! back to the prompt shell.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::formatting::moment::{DateTimeParts, without_marks};
use crate::prompt_format::{PromptFormat, current, default_date};
use crate::state::PromptDateConfig;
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
        pub prompt_hint_label: TemplateChild<gtk::Label>,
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
    /// The compiled format, or what is wrong with it.
    format: Result<PromptFormat, String>,
    /// The last value that the box held, or the prompt's default, for the picker to start on.
    last: Rc<RefCell<Option<DateTimeParts>>>,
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
            format: config.format(),
            last: Rc::default(),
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
            format: config.format(),
            last: Rc::default(),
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
        let shown = self.format.as_ref().map_or_else(|_| text.to_string(), |format| format.shown(text));
        self.content.imp().prompt_value_entry.set_text(&shown);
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
        let format = match &self.format {
            Ok(format) => format,
            Err(error) => return Some(error.clone()),
        };
        let text = self.raw_value();
        if text.trim().is_empty() {
            return Some(format!("Date value is required. Expected format: {}.", format.text()));
        }
        format.read(&text).err()
    }

    /// Keeps the value of the box for the picker, unless it is what the last one was written as: a format such as MMM
    /// says less than the picker knows.
    fn remember_value(&self) {
        let Ok(format) = &self.format else { return };
        let text = self.raw_value();
        if self.last.borrow().as_ref().is_some_and(|last| format.write(last) == without_marks(text.trim())) {
            return;
        }
        if let Ok((value, _)) = format.read(&text) {
            self.last.replace(Some(value));
        }
    }

    /// Puts a value in the box that the user chose with the picker.
    fn choose(&self, value: DateTimeParts) {
        let Ok(format) = &self.format else { return };
        let text = format.write(&value);
        self.last.replace(Some(value));
        self.set_text(&text);
    }

    /// Keeps the inline error label aligned with the current validation state.
    fn sync_validation_feedback(&self) {
        self.remember_value();
        let imp = self.content.imp();
        let message = self.validation_message();
        imp.prompt_error_label.set_visible(message.is_some());
        imp.prompt_error_label.set_text(message.as_deref().unwrap_or(""));
        let hint = self.format.as_ref().ok().and_then(|format| super::format_hint(format, &self.raw_value()));
        imp.prompt_hint_label.set_visible(hint.is_some());
        imp.prompt_hint_label.set_text(hint.as_deref().unwrap_or(""));
        imp.calendar_popover_button.set_sensitive(self.format.is_ok());
        self.emit_value_changed();
        self.emit_validity_changed();
        self.emit_content_changed();
    }

    /// Installs internal listeners that keep the widget state synchronized.
    fn install_internal_handlers(&self) {
        if let Ok(format) = &self.format {
            self.content.imp().prompt_value_entry.set_placeholder_text(Some(&format.text()));
        }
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
                input.content.imp().calendar_popover.popdown();
                input.choose(date_picker::shown_date(calendar));
            });
        }
        {
            let calendar = self.content.imp().prompt_calendar.clone();
            let last = self.last.clone();
            self.content.imp().calendar_popover.connect_show(move |_| {
                date_picker::show_date(&calendar, last.borrow().as_ref());
            });
        }
        self.sync_validation_feedback();
    }
}

/// Resolves the initial text shown by the widget when no current value exists.
fn default_initial_value(config: &PromptDateConfig) -> Option<String> {
    let format = config.format().ok()?;
    if let Some(date) = default_date(config.default_kind, &current()) {
        return Some(format.write(&date));
    }
    super::typed_default(&format, config.default_value.as_deref())
}

impl super::PromptWidgetValidity for AkhDatePromptInput {
    fn is_valid(&self) -> bool {
        self.check_validity()
    }

    fn value(&self) -> String {
        // Names and AM/PM may be typed in any case, but the query gets them as the format writes them.
        let value = self.raw_value();
        match &self.format {
            Ok(format) => format.read(&value).map_or(value, |(_, spelled)| spelled),
            Err(_) => value,
        }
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
    use crate::state::PromptDateDefaultKind;
    use crate::ui::blueprint::prompt_dialog::PromptWidgetValidity;

    /// The query can need exactly the name of a month. The calendar still knows which day was chosen.
    #[gtk::test]
    fn a_value_can_be_only_the_name_of_a_month() {
        let config = PromptDateConfig { default_kind: PromptDateDefaultKind::TypeIn, default_value: None, date_format: "MMMM".into(), ..PromptDateConfig::default() };
        let widget = AkhDatePromptInput::from_config(&config, None);
        let imp = widget.content().imp();
        assert_eq!(imp.prompt_value_entry.placeholder_text().as_deref(), Some("MMMM"));
        let chosen = DateTimeParts { year: 2024, month: 1, day: 17, ..current() };
        widget.choose(chosen);
        assert_eq!(PromptWidgetValidity::value(&widget), "January");
        let window = gtk::Window::builder().child(widget.widget()).build();
        window.present();
        imp.calendar_popover.popup();
        assert_eq!(imp.prompt_calendar.date().format("%F").unwrap(), "2024-01-17");
        imp.calendar_popover.popdown();
        widget.set_text("march");
        assert!(widget.check_validity());
        assert_eq!(PromptWidgetValidity::value(&widget), "March");
        widget.set_text("Marsh");
        assert!(!widget.check_validity());
        window.destroy();
    }

    /// Verifies the date widget defaults to the supplied config value and starts valid.
    #[gtk::test]
    fn date_prompt_widget_uses_the_config_default_and_starts_valid() {
        let widget = AkhDatePromptInput::from_config(
            &PromptDateConfig {
                default_kind: PromptDateDefaultKind::TypeIn,
                default_value: Some(String::from("2026-06-27")),
                date_format: String::from("YYYY-MM-DD"),
                ..PromptDateConfig::default()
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
                ..PromptDateConfig::default()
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
            ..PromptDateConfig::default()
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
                ..PromptDateConfig::default()
            },
            Some("2026-06-27"),
        );

        let calendar = widget.content().imp().prompt_calendar.clone();
        calendar
            .select_day(&glib::DateTime::from_local(2026, 7, 4, 0, 0, 0.0).expect("valid date"));
        widget.choose(date_picker::shown_date(&calendar));

        assert_eq!(
            widget.raw_value(),
            "2026-07-04",
            "Selecting a day from the calendar should update the entry text."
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
                ..PromptDateConfig::default()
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
            "There is no such date.",
            "The error message should say that the date does not exist."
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
                ..PromptDateConfig::default()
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
