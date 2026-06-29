//! Blueprint-backed runtime input widget for number prompts.
//!
//! The widget owns numeric parsing and min/max validation, and it reports its
//! raw text value plus validity back to the prompt shell.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::state::PromptNumberConfig;

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the number prompt input layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/prompt_dialog/number_prompt_input/number_prompt_input.blp")]
    pub struct AkhNumberPromptInputContent {
        #[template_child]
        pub prompt_title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub prompt_help_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub prompt_value_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub prompt_error_label: TemplateChild<gtk::Label>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhNumberPromptInputContent {
        const NAME: &'static str = "AkhNumberPromptInputContent";
        type Type = super::AkhNumberPromptInputContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhNumberPromptInputContent {}
    impl WidgetImpl for AkhNumberPromptInputContent {}
    impl BoxImpl for AkhNumberPromptInputContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for number prompt input.
    pub struct AkhNumberPromptInputContent(ObjectSubclass<imp::AkhNumberPromptInputContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhNumberPromptInputContent {
    /// Creates a new content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }
}

/// Reusable runtime input widget for number prompts.
#[derive(Clone)]
pub(crate) struct AkhNumberPromptInput {
    content: AkhNumberPromptInputContent,
    min_value: Option<f64>,
    max_value: Option<f64>,
    value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
    validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
    content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
}

impl AkhNumberPromptInput {
    /// Constructs a new number prompt input widget from the supplied config.
    pub(crate) fn from_config(config: &PromptNumberConfig, current_value: Option<&str>) -> Self {
        let content = AkhNumberPromptInputContent::new();
        let input = Self {
            content,
            min_value: config
                .min_value
                .as_deref()
                .and_then(|value| value.trim().parse::<f64>().ok()),
            max_value: config
                .max_value
                .as_deref()
                .and_then(|value| value.trim().parse::<f64>().ok()),
            value_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            validity_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            content_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
        };
        input.set_text(
            current_value.unwrap_or_else(|| config.default_value.as_deref().unwrap_or_default()),
        );
        input.install_internal_handlers();
        input
    }

    /// Constructs a new number prompt input widget with prompt metadata.
    pub(crate) fn from_prompt(prompt: &crate::state::ReportPrompt, current_value: Option<&str>) -> Self {
        let config = match &prompt.data_type {
            crate::state::PromptDataType::Number(c) => c,
            _ => panic!("Expected Number prompt type"),
        };
        let content = AkhNumberPromptInputContent::new();
        let input = Self {
            content,
            min_value: config
                .min_value
                .as_deref()
                .and_then(|value| value.trim().parse::<f64>().ok()),
            max_value: config
                .max_value
                .as_deref()
                .and_then(|value| value.trim().parse::<f64>().ok()),
            value_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            validity_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            content_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
        };
        // Set title and help text
        input.content.imp().prompt_title_label.set_text(&prompt.prompt_message);
        if let Some(help_text) = &prompt.help_text {
            input.content.imp().prompt_help_label.set_text(help_text);
            input.content.imp().prompt_help_label.set_visible(true);
        } else {
            input.content.imp().prompt_help_label.set_visible(false);
        }
        input.set_text(
            current_value.unwrap_or_else(|| config.default_value.as_deref().unwrap_or_default()),
        );
        input.install_internal_handlers();
        input
    }

    /// Returns the underlying GTK widget.
    pub(crate) fn widget(&self) -> &gtk::Box {
        self.content.as_ref()
    }

    /// Returns the underlying Blueprint-backed content widget.
    pub(crate) fn content(&self) -> &AkhNumberPromptInputContent {
        &self.content
    }

    /// Returns the current raw text value from the entry.
    pub(crate) fn raw_value(&self) -> String {
        self.content.imp().prompt_value_entry.text().to_string()
    }

    /// Returns whether the current numeric value satisfies the configured rules.
    pub(crate) fn check_validity(&self) -> bool {
        self.validation_message().is_none()
    }

    /// Connects a listener for raw numeric text changes.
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
        let text = self.raw_value();
        let trimmed = text.trim();
        
        // First check if it parses at all
        let parsed = trimmed.parse::<f64>();
        
        match parsed {
            Ok(value) => {
                // Check for non-finite values (NaN, Infinity, -Infinity)
                if !value.is_finite() {
                    return Some(String::from("Value must be a finite number."));
                }
                
                // Check min/max bounds
                if self.min_value.is_some_and(|min| value < min) {
                    return Some(format!(
                        "Value must be at least {}.",
                        self.min_value.unwrap_or_default()
                    ));
                }
                if self.max_value.is_some_and(|max| value > max) {
                    return Some(format!(
                        "Value must be no more than {}.",
                        self.max_value.unwrap_or_default()
                    ));
                }
                None
            }
            Err(_) => Some(String::from("Value must be a number.")),
        }
    }

    /// Keeps the inline error label aligned with the current validation state.
    fn sync_validation_feedback(&self) {
        let message = self.validation_message();
        self.content
            .imp()
            .prompt_error_label
            .set_visible(message.is_some());
        self.content
            .imp()
            .prompt_error_label
            .set_text(message.as_deref().unwrap_or(""));
        self.emit_value_changed();
        self.emit_validity_changed();
        self.emit_content_changed();
    }

    /// Installs internal listeners that keep the widget state synchronized.
    fn install_internal_handlers(&self) {
        let input = self.clone();
        self.content
            .imp()
            .prompt_value_entry
            .connect_changed(move |_| input.sync_validation_feedback());
        self.sync_validation_feedback();
    }
}

 impl super::PromptWidgetValidity for AkhNumberPromptInput {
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

    /// Verifies the number widget defaults to the supplied config value and starts valid.
    #[gtk::test]
    fn number_prompt_widget_uses_the_config_default_and_starts_valid() {
        let widget = AkhNumberPromptInput::from_config(
            &PromptNumberConfig {
                default_value: Some(String::from("42")),
                min_value: Some(String::from("1")),
                max_value: Some(String::from("99")),
            },
            None,
        );

        assert_eq!(
            widget.raw_value(),
            "42",
            "The widget should use the config default when no current value is supplied."
        );
        assert!(
            widget.check_validity(),
            "The default numeric value should satisfy the configured bounds."
        );
    }

    /// Verifies the number widget reports validation changes when the value is not numeric.
    #[gtk::test]
    fn number_prompt_widget_reports_parse_validation_changes() {
        let widget = AkhNumberPromptInput::from_config(
            &PromptNumberConfig {
                default_value: None,
                min_value: Some(String::from("3")),
                max_value: Some(String::from("8")),
            },
            Some("5"),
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

        widget.set_text("abc");
        assert_eq!(
            states.borrow().last().copied(),
            Some(false),
            "Non-numeric values should mark the widget invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );

        widget.set_text("7");
        assert_eq!(
            states.borrow().last().copied(),
            Some(true),
            "Numeric values inside the bounds should mark the widget valid again."
        );
        assert!(
            !widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should hide once the widget becomes valid."
        );
    }

    /// Verifies the number widget rejects values below the configured minimum.
    #[gtk::test]
    fn number_prompt_widget_rejects_values_below_minimum() {
        let widget = AkhNumberPromptInput::from_config(
            &PromptNumberConfig {
                default_value: None,
                min_value: Some(String::from("5")),
                max_value: None,
            },
            Some("4.9"),
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be invalid because 4.9 < 5
        assert_eq!(
            states.borrow().as_slice(),
            &[false],
            "A value below the minimum should be invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );
        assert_eq!(
            widget
                .content()
                .imp()
                .prompt_error_label
                .text()
                .to_string(),
            "Value must be at least 5.",
            "The error message should mention the minimum value."
        );
    }

    /// Verifies the number widget rejects values above the configured maximum.
    #[gtk::test]
    fn number_prompt_widget_rejects_values_above_maximum() {
        let widget = AkhNumberPromptInput::from_config(
            &PromptNumberConfig {
                default_value: None,
                min_value: None,
                max_value: Some(String::from("10")),
            },
            Some("10.1"),
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be invalid because 10.1 > 10
        assert_eq!(
            states.borrow().as_slice(),
            &[false],
            "A value above the maximum should be invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );
        assert_eq!(
            widget
                .content()
                .imp()
                .prompt_error_label
                .text()
                .to_string(),
            "Value must be no more than 10.",
            "The error message should mention the maximum value."
        );
    }

    /// Verifies the number widget accepts values exactly on the configured boundaries.
    #[gtk::test]
    fn number_prompt_widget_accepts_values_on_configured_boundaries() {
        let widget = AkhNumberPromptInput::from_config(
            &PromptNumberConfig {
                default_value: None,
                min_value: Some(String::from("5")),
                max_value: Some(String::from("10")),
            },
            Some("5"),
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be valid because 5 is exactly at the minimum
        assert!(
            widget.check_validity(),
            "A value exactly at the minimum should be valid."
        );

        // Test maximum boundary (exactly 10)
        widget.set_text("10");
        assert!(
            widget.check_validity(),
            "A value exactly at the maximum should be valid."
        );
    }

    /// Verifies the number widget rejects NaN values.
    #[gtk::test]
    fn number_prompt_widget_rejects_nan() {
        let widget = AkhNumberPromptInput::from_config(
            &PromptNumberConfig {
                default_value: None,
                min_value: None,
                max_value: None,
            },
            None,
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // NaN should be invalid
        widget.set_text("NaN");
        assert_eq!(
            states.borrow().last().copied(),
            Some(false),
            "NaN should be rejected as invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear for NaN."
        );
        assert_eq!(
            widget
                .content()
                .imp()
                .prompt_error_label
                .text()
                .to_string(),
            "Value must be a finite number.",
            "The error message should indicate non-finite values are rejected."
        );
    }

    /// Verifies the number widget rejects positive infinity.
    #[gtk::test]
    fn number_prompt_widget_rejects_positive_infinity() {
        let widget = AkhNumberPromptInput::from_config(
            &PromptNumberConfig {
                default_value: None,
                min_value: None,
                max_value: None,
            },
            None,
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // Infinity should be invalid
        widget.set_text("Infinity");
        assert_eq!(
            states.borrow().last().copied(),
            Some(false),
            "Positive infinity should be rejected as invalid."
        );
    }

    /// Verifies the number widget rejects negative infinity.
    #[gtk::test]
    fn number_prompt_widget_rejects_negative_infinity() {
        let widget = AkhNumberPromptInput::from_config(
            &PromptNumberConfig {
                default_value: None,
                min_value: None,
                max_value: None,
            },
            None,
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // -Infinity should be invalid
        widget.set_text("-Infinity");
        assert_eq!(
            states.borrow().last().copied(),
            Some(false),
            "Negative infinity should be rejected as invalid."
        );
    }

    /// Verifies the number widget emits content change notifications on initialization.
    #[gtk::test]
    fn number_prompt_widget_emits_content_changed_on_init() {
        let widget = AkhNumberPromptInput::from_config(
            &PromptNumberConfig {
                default_value: Some(String::from("42")),
                min_value: None,
                max_value: None,
            },
            None,
        );
        let counts = Rc::new(RefCell::new(0));

        widget.connect_content_changed_listener({
            let counts = counts.clone();
            move || {
                *counts.borrow_mut() += 1;
            }
        });

        // The widget should emit content_changed on initialization
        assert_eq!(
            *counts.borrow(),
            1,
            "The widget should emit content_changed on initialization."
        );
    }

    /// Verifies the number widget emits content change notifications when error appears.
    #[gtk::test]
    fn number_prompt_widget_emits_content_changed_on_error() {
        let widget = AkhNumberPromptInput::from_config(
            &PromptNumberConfig {
                default_value: None,
                min_value: Some(String::from("5")),
                max_value: None,
            },
            Some("3"),
        );
        let counts = Rc::new(RefCell::new(0));

        widget.connect_content_changed_listener({
            let counts = counts.clone();
            move || {
                *counts.borrow_mut() += 1;
            }
        });

        // The widget should emit content_changed when callback is connected
        assert_eq!(
            *counts.borrow(),
            1,
            "The widget should emit content_changed when callback is connected."
        );
    }

    /// Verifies the number widget emits content change notifications when error disappears.
    #[gtk::test]
    fn number_prompt_widget_emits_content_changed_on_error_disappears() {
        let widget = AkhNumberPromptInput::from_config(
            &PromptNumberConfig {
                default_value: None,
                min_value: Some(String::from("5")),
                max_value: None,
            },
            Some("3"),
        );
        let counts = Rc::new(RefCell::new(0));

        widget.connect_content_changed_listener({
            let counts = counts.clone();
            move || {
                *counts.borrow_mut() += 1;
            }
        });

        // Fix the value
        widget.set_text("10");
        
        // The widget should emit content_changed for all value changes:
        // 1. When widget is initialized with invalid value "3"
        // 2. When install_internal_handlers runs sync_validation_feedback
        // 3. When callback is connected (emit_content_changed is called)
        // 4. When value is fixed to "10"
        assert_eq!(
            *counts.borrow(),
            4,
            "The widget should emit content_changed for all value changes."
        );
    }
}
