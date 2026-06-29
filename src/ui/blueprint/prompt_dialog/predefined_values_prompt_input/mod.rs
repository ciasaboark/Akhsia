//! Blueprint-backed runtime input widget for predefined-values prompts.
//!
//! The widget owns the selection validity rules, exposes the configured values
//! through a dropdown, and reports its selected value plus validity back to the
//! prompt shell.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::state::PromptPredefinedValuesConfig;

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the predefined-values prompt input layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/predefined_values_prompt_input.blp"
    )]
    pub struct AkhPredefinedValuesPromptInputContent {
        #[template_child]
        pub prompt_title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub prompt_help_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub prompt_value_dropdown: TemplateChild<gtk::DropDown>,
        #[template_child]
        pub prompt_error_label: TemplateChild<gtk::Label>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhPredefinedValuesPromptInputContent {
        const NAME: &'static str = "AkhPredefinedValuesPromptInputContent";
        type Type = super::AkhPredefinedValuesPromptInputContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhPredefinedValuesPromptInputContent {}
    impl WidgetImpl for AkhPredefinedValuesPromptInputContent {}
    impl BoxImpl for AkhPredefinedValuesPromptInputContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for predefined-values prompt input.
    pub struct AkhPredefinedValuesPromptInputContent(ObjectSubclass<imp::AkhPredefinedValuesPromptInputContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhPredefinedValuesPromptInputContent {
    /// Creates a new content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }
}

/// Reusable runtime input widget for predefined-values prompts.
#[derive(Clone)]
pub(crate) struct AkhPredefinedValuesPromptInput {
    content: AkhPredefinedValuesPromptInputContent,
    values: Vec<String>,
    value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
    validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
    content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
}

impl AkhPredefinedValuesPromptInput {
    /// Constructs a new predefined-values prompt input widget from the supplied config.
    pub(crate) fn from_config(
        config: &PromptPredefinedValuesConfig,
        current_value: Option<&str>,
    ) -> Self {
        let content = AkhPredefinedValuesPromptInputContent::new();
        let model = gtk::StringList::new(&[]);
        for value in &config.values {
            model.append(value);
        }
        content.imp().prompt_value_dropdown.set_model(Some(&model));

        let input = Self {
            content,
            values: config.values.clone(),
            value_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            validity_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            content_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
        };
        input.select_initial_value(current_value);
        input.install_internal_handlers();
        input
    }

    /// Constructs a new predefined-values prompt input widget with prompt metadata.
    pub(crate) fn from_prompt(
        prompt: &crate::state::ReportPrompt,
        current_value: Option<&str>,
    ) -> Self {
        let config = match &prompt.data_type {
            crate::state::PromptDataType::PredefinedValues(c) => c,
            _ => panic!("Expected PredefinedValues prompt type"),
        };
        let content = AkhPredefinedValuesPromptInputContent::new();
        let model = gtk::StringList::new(&[]);
        for value in &config.values {
            model.append(value);
        }
        content.imp().prompt_value_dropdown.set_model(Some(&model));

        let input = Self {
            content,
            values: config.values.clone(),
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
        input.select_initial_value(current_value);
        input.install_internal_handlers();
        input
    }

    /// Returns the underlying GTK widget.
    pub(crate) fn widget(&self) -> &gtk::Box {
        self.content.as_ref()
    }

    /// Returns the underlying Blueprint-backed content widget.
    pub(crate) fn content(&self) -> &AkhPredefinedValuesPromptInputContent {
        &self.content
    }

    /// Returns the current selected value from the dropdown.
    pub(crate) fn raw_value(&self) -> String {
        self.selected_value().unwrap_or_default()
    }

    /// Returns whether the current selection satisfies the configured rules.
    pub(crate) fn check_validity(&self) -> bool {
        self.validation_message().is_none()
    }

    /// Connects a listener for raw selection changes.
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

    /// Returns the inline validation message for the current selection, if any.
    fn validation_message(&self) -> Option<String> {
        if self.values.is_empty() {
            return Some(String::from("At least one predefined value is required."));
        }
        if self.selected_value().is_none() {
            return Some(String::from("Select one of the predefined values."));
        }
        None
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
            .prompt_value_dropdown
            .connect_selected_notify(move |_| input.sync_validation_feedback());
        self.sync_validation_feedback();
    }

    /// Selects the initial value when the widget is first built.
    fn select_initial_value(&self, current_value: Option<&str>) {
        let selected = current_value
            .and_then(|current| self.values.iter().position(|value| value == current))
            .unwrap_or(0);
        if self.values.is_empty() {
            self.content
                .imp()
                .prompt_value_dropdown
                .set_selected(gtk::INVALID_LIST_POSITION);
        } else {
            self.content
                .imp()
                .prompt_value_dropdown
                .set_selected(selected as u32);
        }
    }

    /// Returns the currently selected value, if any.
    fn selected_value(&self) -> Option<String> {
        let dropdown: &gtk::DropDown = &self.content.imp().prompt_value_dropdown;
        let selected = dropdown.selected() as usize;
        self.values.get(selected).cloned()
    }
}

impl super::PromptWidgetValidity for AkhPredefinedValuesPromptInput {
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

    /// Verifies the predefined-values widget defaults to the first option and starts valid.
    #[gtk::test]
    fn predefined_values_prompt_widget_uses_the_first_value_and_starts_valid() {
        let widget = AkhPredefinedValuesPromptInput::from_config(
            &PromptPredefinedValuesConfig {
                values: vec![String::from("Alpha"), String::from("Beta")],
            },
            None,
        );

        assert_eq!(
            widget.raw_value(),
            "Alpha",
            "The widget should use the first configured value when no current value is supplied."
        );
        assert!(
            widget.check_validity(),
            "The widget should start valid when at least one choice is configured."
        );
    }

    /// Verifies the predefined-values widget reports validity changes when the selection changes.
    #[gtk::test]
    fn predefined_values_prompt_widget_reports_selection_changes() {
        let widget = AkhPredefinedValuesPromptInput::from_config(
            &PromptPredefinedValuesConfig {
                values: vec![String::from("Alpha"), String::from("Beta")],
            },
            Some("Alpha"),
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

        widget.content().imp().prompt_value_dropdown.set_selected(1);
        assert_eq!(
            widget.raw_value(),
            "Beta",
            "Changing the dropdown selection should update the reported value."
        );
        assert!(
            widget.check_validity(),
            "A valid selection should keep the widget valid."
        );
    }

    /// Verifies the predefined-values widget rejects an empty configured value list.
    #[gtk::test]
    fn predefined_values_prompt_widget_rejects_empty_value_list() {
        let widget = AkhPredefinedValuesPromptInput::from_config(
            &PromptPredefinedValuesConfig {
                values: vec![], // Empty list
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

        // The initial state should be invalid because the list is empty
        assert_eq!(
            states.borrow().as_slice(),
            &[false],
            "An empty value list should be invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when the widget is invalid."
        );
        assert_eq!(
            widget.content().imp().prompt_error_label.text().to_string(),
            "At least one predefined value is required.",
            "The error message should indicate at least one value is required."
        );
    }

    /// Verifies the predefined-values widget rejects out-of-range selections.
    #[gtk::test]
    fn predefined_values_prompt_widget_rejects_out_of_range_selections() {
        let widget = AkhPredefinedValuesPromptInput::from_config(
            &PromptPredefinedValuesConfig {
                values: vec![String::from("Alpha"), String::from("Beta")],
            },
            Some("Alpha"),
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
            "A valid selection should be valid."
        );

        // Clear the selection (set to INVALID_LIST_POSITION)
        widget
            .content()
            .imp()
            .prompt_value_dropdown
            .set_selected(gtk::INVALID_LIST_POSITION);

        // The state should now be invalid because no selection is made
        assert_eq!(
            states.borrow().as_slice(),
            &[true, false],
            "Clearing the selection should make the widget invalid."
        );
        assert!(
            widget.content().imp().prompt_error_label.is_visible(),
            "The inline error label should appear when no selection is made."
        );
        assert_eq!(
            widget.content().imp().prompt_error_label.text().to_string(),
            "Select one of the predefined values.",
            "The error message should indicate a selection is required."
        );
    }

    /// Verifies the predefined-values widget continues to accept valid selections.
    #[gtk::test]
    fn predefined_values_prompt_widget_accepts_valid_selections() {
        let widget = AkhPredefinedValuesPromptInput::from_config(
            &PromptPredefinedValuesConfig {
                values: vec![
                    String::from("Alpha"),
                    String::from("Beta"),
                    String::from("Gamma"),
                ],
            },
            Some("Beta"),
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
            "A valid selection should be valid."
        );

        // Test selecting the first option
        widget.content().imp().prompt_value_dropdown.set_selected(0);
        assert!(
            widget.check_validity(),
            "Selecting the first option should be valid."
        );

        // Test selecting the last option
        widget.content().imp().prompt_value_dropdown.set_selected(2);
        assert!(
            widget.check_validity(),
            "Selecting the last option should be valid."
        );
    }
}
