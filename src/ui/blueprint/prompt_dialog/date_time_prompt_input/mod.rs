//! Blueprint-backed runtime input widget for date-time prompts.
//!
//! The widget owns the date-time validation rules, exposes a combined
//! calendar/time popover, and reports its raw text value plus validity back to
//! the prompt shell.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::formatting::moment::{DateTimeParts, without_marks};
use crate::prompt_format::{PromptFormat, current, date_with_time, default_date, default_time};
use crate::state::PromptDateTimeConfig;
use crate::ui::date_picker;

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
        pub prompt_hint_label: TemplateChild<gtk::Label>,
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
    /// The compiled format, or what is wrong with it.
    format: Result<PromptFormat, String>,
    /// The last value that the box held, or the prompt's default, for the picker to start on.
    last: Rc<RefCell<Option<DateTimeParts>>>,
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
            format: config.format(),
            last: Rc::default(),
            value_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            validity_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            content_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
        };
        // A default for only one of the two leaves the box empty, but the picker still starts on it.
        let default = default_date_time(config);
        input.last.replace(default.start);
        input.set_text(
            current_value
                .map(str::to_string)
                .or_else(|| default.text)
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
        // A default for only one of the two leaves the box empty, but the picker still starts on it.
        let default = default_date_time(config);
        input.last.replace(default.start);
        input.set_text(
            current_value
                .map(str::to_string)
                .or_else(|| default.text)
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
            return Some(format!("Date-time value is required. Expected format: {}.", format.text()));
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
        imp.date_time_popover_button.set_sensitive(self.format.is_ok());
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

        let Ok((_, time_format)) = self.format.as_ref().map(PromptFormat::date_and_time) else { return };
        time_entry.set_placeholder_text(Some(&time_format.text()));
        time_entry.connect_changed(|entry| entry.remove_css_class("error"));
        time_button.set_tooltip_text(Some("Select time"));
        {
            let (format, entry) = (time_format.clone(), time_entry.clone());
            let (read, write, written) = (time_format.clone(), time_format.clone(), time_entry.clone());
            date_picker::connect_time_picker(
                &time_button,
                move || Some((format.clone(), read.read(&entry.text()).ok().map(|(time, _)| time))),
                move |time| written.set_text(&write.write(&time)),
            );
        }
        {
            let (calendar, last, time_entry) = (calendar.clone(), self.last.clone(), time_entry.clone());
            let (time_format, popover) = (time_format.clone(), popover.clone());
            self.content().imp().date_time_popover_button.connect_clicked(move |_| {
                let last = last.borrow().clone();
                date_picker::show_date(&calendar, last.as_ref());
                time_entry.set_text(&time_format.write(&last.unwrap_or_else(current)));
                popover.popup();
            });
        }
        let input = self.clone();
        apply_button.connect_clicked(move |_| {
            let time = if time_entry.text().trim().is_empty() {
                current()
            } else {
                // What the format does not write, such as the seconds, stays as it was.
                let last = input.last.borrow().clone().filter(|last| time_format.write(last) == time_entry.text().trim());
                match last.map(Ok).unwrap_or_else(|| time_format.read(&time_entry.text()).map(|(time, _)| time)) {
                    Ok(time) => time,
                    Err(_) => {
                        time_entry.add_css_class("error");
                        time_entry.grab_focus();
                        return;
                    }
                }
            };
            popover.popdown();
            input.choose(date_with_time(&date_picker::shown_date(&calendar), &time));
        });
    }
}

/// What a new prompt starts with.
struct InitialValue {
    /// The text of the box, when there is a default for both the date and the time.
    text: Option<String>,
    /// Where the picker starts, when there is a default for either.
    start: Option<DateTimeParts>,
}

/// Works out the default of a prompt.
fn default_date_time(config: &PromptDateTimeConfig) -> InitialValue {
    let Ok(format) = config.format() else {
        return InitialValue { text: None, start: None };
    };
    let (date_format, time_format) = format.date_and_time();
    let typed = |format: &PromptFormat, text: &Option<String>| Some(format.read_default(text.as_deref()?).ok()?.0);
    let date = default_date(config.date_default_kind, &current()).or_else(|| typed(&date_format, &config.default_date));
    let time = default_time(config.time_default_kind, &current()).or_else(|| typed(&time_format, &config.default_time));
    let start = (date.is_some() || time.is_some())
        .then(|| date_with_time(date.as_ref().unwrap_or(&current()), time.as_ref().unwrap_or(&current())));
    InitialValue { text: start.as_ref().filter(|_| date.is_some() && time.is_some()).map(|start| format.write(start)), start }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::prompt_format::PromptFormatKind;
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
            ..PromptDateTimeConfig::default()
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
                .rfind(|button| button.label().as_deref() == Some("Apply"))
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
        assert!(PromptFormat::new(PromptFormatKind::Time, "HH:mm", None).unwrap().read(&time.text()).is_ok(), "the current time");
        let blank = AkhDateTimePromptInput::from_config(&config(PromptDateDefaultKind::TypeIn, None), None);
        assert_eq!(open(&blank).0, day(0));
        window.destroy();
    }

    /// The parts can be in any order, with names, and a time that cannot be read is not applied.
    #[gtk::test]
    fn the_picker_writes_any_format() {
        use crate::ui::date_picker::tests::descendants;
        let config = PromptDateTimeConfig {
            date_default_kind: PromptDateDefaultKind::TypeIn,
            default_date: Some("January 5th".into()),
            default_time: Some("3:20 pm".into()),
            date_time_format: "h:mm A [on] MMMM Do".into(),
            ..PromptDateTimeConfig::default()
        };
        let widget = AkhDateTimePromptInput::from_config(&config, None);
        assert_eq!(widget.raw_value(), "3:20 PM on January 5th");
        let window = gtk::Window::builder().child(widget.widget()).build();
        window.present();
        let button = widget.content().imp().date_time_popover_button.clone();
        button.emit_clicked();
        let calendar = descendants::<gtk::Calendar>(button.upcast_ref()).remove(0);
        let time = descendants::<gtk::Entry>(button.upcast_ref()).remove(0);
        let apply = descendants::<gtk::Button>(button.upcast_ref())
            .into_iter()
            .rfind(|button| button.label().as_deref() == Some("Apply"))
            .unwrap();
        assert_eq!((calendar.date().month(), calendar.date().day_of_month(), time.text().as_str()), (1, 5, "3:20 PM"));
        date_picker::show_date(&calendar, Some(&DateTimeParts { year: 2027, month: 3, day: 2, ..current() }));
        time.set_text("half past");
        apply.emit_clicked();
        assert!(time.has_css_class("error"));
        assert_eq!(widget.raw_value(), "3:20 PM on January 5th");
        time.set_text("11:05 am");
        apply.emit_clicked();
        assert_eq!(widget.raw_value(), "11:05 AM on March 2nd");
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
                ..PromptDateTimeConfig::default()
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
                ..PromptDateTimeConfig::default()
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
                ..PromptDateTimeConfig::default()
            },
            Some("2026-06-27 13:45:30"),
        );

        widget.choose(DateTimeParts { year: 2026, month: 7, day: 4, hour: 8, minute: 5, second: 7, ..current() });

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
                ..PromptDateTimeConfig::default()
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
                .contains("must match the format YYYY-MM-DD HH:mm:ss"),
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
                ..PromptDateTimeConfig::default()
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
            "There is no such date and time.",
            "The error message should say that the date does not exist."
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
                ..PromptDateTimeConfig::default()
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
            "There is no such date and time.",
            "The error message should say that the time does not exist."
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
                ..PromptDateTimeConfig::default()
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
