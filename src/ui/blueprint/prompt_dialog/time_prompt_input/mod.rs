//! Blueprint-backed runtime input widget for time prompts.
//!
//! The widget owns the time-format validation rules, exposes a time picker
//! popover, and reports its raw text value plus validity back to the prompt
//! shell.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::formatting::moment::{DateTimeParts, without_marks};
use crate::prompt_format::{PromptFormat, current, default_time};
use crate::state::PromptTimeConfig;
use crate::ui::date_picker;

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
        pub prompt_hint_label: TemplateChild<gtk::Label>,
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
    /// The compiled format, or what is wrong with it.
    format: Result<PromptFormat, String>,
    /// The last value that the box held, or the prompt's default, for the picker to start on.
    last: Rc<RefCell<Option<DateTimeParts>>>,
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
            return Some(format!("Time value is required. Expected format: {}.", format.text()));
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
        imp.time_popover_button.set_sensitive(self.format.is_ok());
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
        self.install_time_popover();
        self.sync_validation_feedback();
    }

    /// Opens the time picker beside the box.
    fn install_time_popover(&self) {
        let (opening, input) = (self.clone(), self.clone());
        date_picker::connect_time_picker(
            &self.content.imp().time_popover_button,
            move || Some((opening.format.clone().ok()?, opening.last.borrow().clone())),
            move |time| input.choose(time),
        );
    }
}

/// Resolves the initial text shown by the widget when no current value exists.
fn default_initial_value(config: &PromptTimeConfig) -> Option<String> {
    let format = config.format().ok()?;
    if let Some(time) = default_time(config.default_kind, &current()) {
        return Some(format.write(&time));
    }
    super::typed_default(&format, config.default_value.as_deref())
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
                ..crate::state::PromptTimeConfig::default()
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
                ..crate::state::PromptTimeConfig::default()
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
    }
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// The picker opens on the time that was in the box last, and otherwise on the current time.
    #[gtk::test]
    fn the_time_picker_opens_on_the_time_used_last() {
        let widget = AkhTimePromptInput::from_config(
            &PromptTimeConfig { default_value: Some("3:20 pm".into()), time_format: "h:mm a".into(), ..PromptTimeConfig::default() },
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
    }

    /// Verifies the time widget defaults to the supplied config value and starts valid.
    #[gtk::test]
    fn time_prompt_widget_uses_the_config_default_and_starts_valid() {
        let widget = AkhTimePromptInput::from_config(
            &PromptTimeConfig {
                default_value: Some(String::from("13:45:30")),
                time_format: String::from("HH:mm:ss"),
                ..PromptTimeConfig::default()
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
                ..PromptTimeConfig::default()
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
                ..PromptTimeConfig::default()
            },
            Some("13:45:30"),
        );

        widget.choose(DateTimeParts { hour: 8, minute: 5, second: 7, ..crate::prompt_format::current() });

        assert_eq!(
            widget.raw_value(),
            "08:05:07",
            "Applying a picker selection should update the entry text."
        );
    }

    /// Verifies the time widget rejects out-of-range time values.
    #[gtk::test]
    fn time_prompt_widget_rejects_out_of_range_time_values() {
        let widget = AkhTimePromptInput::from_config(
            &PromptTimeConfig {
                default_value: None,
                time_format: String::from("HH:mm:ss"),
                ..PromptTimeConfig::default()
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
            "There is no such time.",
            "The error message should say that the time does not exist."
        );
    }

    /// Verifies the time widget accepts valid times at the configured format.
    #[gtk::test]
    fn time_prompt_widget_accepts_valid_times_at_configured_format() {
        let widget = AkhTimePromptInput::from_config(
            &PromptTimeConfig {
                default_value: None,
                time_format: String::from("HH:mm:ss"),
                ..PromptTimeConfig::default()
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
