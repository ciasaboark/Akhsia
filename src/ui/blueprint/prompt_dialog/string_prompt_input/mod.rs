//! Blueprint-backed runtime input widget for string prompts.
//!
//! The widget owns the string-specific validation rules and reports its raw
//! value and validity to the prompt shell.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::state::PromptStringConfig;

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the string prompt input layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/prompt_dialog/string_prompt_input/string_prompt_input.blp")]
    pub struct AkhStringPromptInputContent {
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
    impl ObjectSubclass for AkhStringPromptInputContent {
        const NAME: &'static str = "AkhStringPromptInputContent";
        type Type = super::AkhStringPromptInputContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhStringPromptInputContent {}
    impl WidgetImpl for AkhStringPromptInputContent {}
    impl BoxImpl for AkhStringPromptInputContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for string prompt input.
    pub struct AkhStringPromptInputContent(ObjectSubclass<imp::AkhStringPromptInputContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhStringPromptInputContent {
    /// Creates a new content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }
}

/// Reusable runtime input widget for string prompts.
#[derive(Clone)]
pub(crate) struct AkhStringPromptInput {
    content: AkhStringPromptInputContent,
    min_length: Option<u32>,
    max_length: Option<u32>,
    value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
    validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
    content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
}

impl AkhStringPromptInput {
    /// Constructs a new string prompt input widget from the supplied config.
    pub(crate) fn from_config(config: &PromptStringConfig, current_value: Option<&str>) -> Self {
        let content = AkhStringPromptInputContent::new();
        let         input = Self {
            content,
            min_length: config.min_length,
            max_length: config.max_length,
            value_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            validity_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            content_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
        };
        input.set_text(current_value.unwrap_or_else(|| config.default_value.as_deref().unwrap_or_default()));
        input.install_internal_handlers();
        input
    }

    /// Constructs a new string prompt input widget with prompt metadata.
    pub(crate) fn from_prompt(prompt: &crate::state::ReportPrompt, current_value: Option<&str>) -> Self {
        let config = match &prompt.data_type {
            crate::state::PromptDataType::String(c) => c,
            _ => panic!("Expected String prompt type"),
        };
        let content = AkhStringPromptInputContent::new();
        let input = Self {
            content,
            min_length: config.min_length,
            max_length: config.max_length,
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
        input.set_text(current_value.unwrap_or_else(|| config.default_value.as_deref().unwrap_or_default()));
        input.install_internal_handlers();
        input
    }

    /// Returns the underlying GTK widget.
    pub(crate) fn widget(&self) -> &gtk::Box {
        self.content.as_ref()
    }

    /// Returns the underlying Blueprint-backed content widget.
    pub(crate) fn content(&self) -> &AkhStringPromptInputContent {
        &self.content
    }

    /// Returns the current raw string value from the entry.
    pub(crate) fn raw_value(&self) -> String {
        self.content.imp().prompt_value_entry.text().to_string()
    }

    /// Returns whether the current string value satisfies the configured rules.
    pub(crate) fn check_validity(&self) -> bool {
        self.validation_message().is_none()
    }

    /// Connects a listener for raw string value changes.
    ///
    /// The listener is invoked immediately with the current value and then
    /// again whenever the text changes.
    pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
        self.value_changed_callbacks
            .borrow_mut()
            .push(Box::new(callback));
        self.emit_value_changed();
    }

    /// Connects a listener for validity changes.
    ///
    /// The listener is invoked immediately with the current validity and then
    /// again whenever the validation state changes.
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
        let value_length = text.chars().count() as u32;
        if self.min_length.is_some_and(|min| value_length < min) {
            Some(format!(
                "Value must be at least {} characters long.",
                self.min_length.unwrap_or_default()
            ))
        } else if self.max_length.is_some_and(|max| value_length > max) {
            Some(format!(
                "Value must be no more than {} characters long.",
                self.max_length.unwrap_or_default()
            ))
        } else {
            None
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

 impl super::PromptWidgetValidity for AkhStringPromptInput {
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

    /// Verifies the string widget defaults to the supplied config value and stays valid.
    #[gtk::test]
    fn string_prompt_widget_uses_the_config_default_and_starts_valid() {
        let widget = AkhStringPromptInput::from_config(
            &PromptStringConfig {
                default_value: Some(String::from("hello")),
                min_length: Some(2),
                max_length: Some(10),
            },
            None,
        );

        assert_eq!(
            widget.raw_value(),
            "hello",
            "The widget should use the config default when no current value is supplied."
        );
        assert!(
            widget.check_validity(),
            "The default value should satisfy the configured length bounds."
        );
    }

    /// Verifies the string widget reports validity changes when the text violates length rules.
    #[gtk::test]
    fn string_prompt_widget_reports_length_validation_changes() {
        let widget = AkhStringPromptInput::from_config(
            &PromptStringConfig {
                default_value: None,
                min_length: Some(3),
                max_length: Some(5),
            },
            Some("okay"),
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

        widget.set_text("a");
        assert_eq!(
            states.borrow().last().copied(),
            Some(false),
            "Short values should mark the widget invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );

        widget.set_text("ready");
        assert_eq!(
            states.borrow().last().copied(),
            Some(true),
            "Values inside the length bounds should mark the widget valid again."
        );
        assert!(
            !widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should hide once the widget becomes valid."
        );
    }

    /// Verifies the string widget rejects values shorter than the minimum length at the boundary.
    #[gtk::test]
    fn string_prompt_widget_rejects_values_shorter_than_minimum_length() {
        let widget = AkhStringPromptInput::from_config(
            &PromptStringConfig {
                default_value: None,
                min_length: Some(3),
                max_length: None,
            },
            Some("ab"),
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be invalid because "ab" is shorter than minimum (3)
        assert_eq!(
            states.borrow().as_slice(),
            &[false],
            "A value one character shorter than minimum should be invalid."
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
            "Value must be at least 3 characters long.",
            "The error message should mention the minimum length."
        );
    }

    /// Verifies the string widget rejects values longer than the maximum length at the boundary.
    #[gtk::test]
    fn string_prompt_widget_rejects_values_longer_than_maximum_length() {
        let widget = AkhStringPromptInput::from_config(
            &PromptStringConfig {
                default_value: None,
                min_length: None,
                max_length: Some(5),
            },
            Some("abcdef"),
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be invalid because "abcdef" (6 chars) is longer than maximum (5)
        assert_eq!(
            states.borrow().as_slice(),
            &[false],
            "A value one character longer than maximum should be invalid."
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
            "Value must be no more than 5 characters long.",
            "The error message should mention the maximum length."
        );
    }

    /// Verifies the string widget accepts values exactly on the configured boundaries.
    #[gtk::test]
    fn string_prompt_widget_accepts_values_on_configured_boundaries() {
        let widget = AkhStringPromptInput::from_config(
            &PromptStringConfig {
                default_value: None,
                min_length: Some(3),
                max_length: Some(5),
            },
            Some("abc"),
        );
        let states = Rc::new(RefCell::new(Vec::<bool>::new()));

        widget.connect_validity_changed_listener({
            let states = states.clone();
            move |is_valid| {
                states.borrow_mut().push(is_valid);
            }
        });

        // The initial state should be valid because "abc" is exactly at the minimum length
        assert!(
            widget.check_validity(),
            "A value exactly at the minimum length should be valid."
        );

        // Test maximum boundary (exactly 5 characters)
        widget.set_text("abcde");
        assert!(
            widget.check_validity(),
            "A value exactly at the maximum length should be valid."
        );
    }
}
