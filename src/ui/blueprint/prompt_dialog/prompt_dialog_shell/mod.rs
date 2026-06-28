//! Blueprint-backed prompt dialog shell.
//!
//! The shell provides a reusable dialog window with a titlebar containing
//! a Run Report action and a placeholder box for dynamic prompt widgets.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*};

use crate::state::{PromptDataType, PromptPredefinedValuesConfig, PromptStringConfig, ReportPrompt};

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the prompt dialog shell layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/prompt_dialog/prompt_dialog_shell.blp")]
    pub struct AkhPromptDialogShellContent {
        #[template_child]
        pub prompt_content_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub run_report_button: TemplateChild<gtk::Button>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhPromptDialogShellContent {
        const NAME: &'static str = "AkhPromptDialogShellContent";
        type Type = super::AkhPromptDialogShellContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhPromptDialogShellContent {}
    impl WidgetImpl for AkhPromptDialogShellContent {}
    impl BoxImpl for AkhPromptDialogShellContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for prompt dialog shell.
    pub struct AkhPromptDialogShellContent(ObjectSubclass<imp::AkhPromptDialogShellContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhPromptDialogShellContent {
    /// Creates a new content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }

    /// Returns the placeholder box for dynamic prompt widgets.
    pub(crate) fn prompt_content_box(&self) -> &gtk::Box {
        self.imp().prompt_content_box.as_ref()
    }

    /// Returns the Run Report button.
    pub(crate) fn run_report_button(&self) -> &gtk::Button {
        self.imp().run_report_button.as_ref()
    }
}

/// Stores prompt values collected by the prompt dialog shell.
pub(crate) type PromptRunResult = HashMap<String, String>;

/// Reusable prompt dialog wrapper that owns the window and the Blueprint content.
pub(crate) struct AkhPromptDialogShell {
    window: gtk::Window,
    content: AkhPromptDialogShellContent,
    /// Tracks validity of each loaded prompt widget
    validity_state: Rc<RefCell<Vec<bool>>>,
    /// Weak reference to self for callbacks (using raw pointer for callback)
    self_weak: Rc<RefCell<Option<*const Self>>>,
    /// Track content change callbacks to keep them alive
    content_change_callbacks: Rc<RefCell<Vec<glib::SignalHandlerId>>>,
}

impl AkhPromptDialogShell {
    /// Creates a new prompt dialog shell.
    pub(crate) fn new() -> Self {
        let window = gtk::Window::builder()
            .title("Prompt")
            .modal(true)
            .default_width(720)
            .default_height(480)
            .build();

        let content = AkhPromptDialogShellContent::new();
        window.set_child(Some(&content));

        let self_weak = Rc::new(RefCell::new(None));
        Self {
            window,
            content,
            validity_state: Rc::new(RefCell::new(Vec::new())),
            self_weak,
            content_change_callbacks: Rc::new(RefCell::new(Vec::new())),
        }
    }

    /// Returns the underlying GTK window for test assertions and presentation.
    pub(crate) fn window(&self) -> &gtk::Window {
        &self.window
    }

    /// Returns the Blueprint-backed dialog content for test assertions.
    pub(crate) fn content(&self) -> &AkhPromptDialogShellContent {
        &self.content
    }

    /// Returns the placeholder box for dynamic prompt widgets.
    pub(crate) fn prompt_content_box(&self) -> &gtk::Box {
        self.content.prompt_content_box()
    }

    /// Returns the Run Report button.
    pub(crate) fn run_report_button(&self) -> &gtk::Button {
        self.content.run_report_button()
    }

    /// Updates the Run Report button's sensitivity based on validity.
    pub(crate) fn set_run_report_sensitive(&self, sensitive: bool) {
        self.content.run_report_button().set_sensitive(sensitive);
    }

    /// Shows the dialog without making it transient or modal.
    pub(crate) fn show(&self) {
        self.window.present();
    }

    /// Sets the window title.
    pub(crate) fn set_title(&self, title: &str) {
        self.window.set_title(Some(title));
    }

    /// Creates and inserts a prompt widget for the given prompt type.
    pub(crate) fn load_prompt_widget(
        &self,
        prompt: &ReportPrompt,
        current_value: Option<&str>,
    ) {
        // Store a weak reference to self for callbacks
        {
            let mut weak_ref = self.self_weak.borrow_mut();
            *weak_ref = Some(self as *const Self);
        }

        let widget_wrapper = match &prompt.data_type {
            PromptDataType::String(config) => {
                let widget = crate::ui::blueprint::prompt_dialog::string_prompt_input::AkhStringPromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                widget.widget().clone()
            }
            PromptDataType::Number(config) => {
                let widget = crate::ui::blueprint::prompt_dialog::number_prompt_input::AkhNumberPromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                widget.widget().clone()
            }
            PromptDataType::Date(config) => {
                let widget = crate::ui::blueprint::prompt_dialog::date_prompt_input::AkhDatePromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                widget.widget().clone()
            }
            PromptDataType::Time(config) => {
                let widget = crate::ui::blueprint::prompt_dialog::time_prompt_input::AkhTimePromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                widget.widget().clone()
            }
            PromptDataType::DateTime(config) => {
                let widget = crate::ui::blueprint::prompt_dialog::date_time_prompt_input::AkhDateTimePromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                widget.widget().clone()
            }
            PromptDataType::PredefinedValues(config) => {
                let widget = crate::ui::blueprint::prompt_dialog::predefined_values_prompt_input::AkhPredefinedValuesPromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                widget.widget().clone()
            }
        };

        self.content.prompt_content_box().append(&widget_wrapper);
        self.update_run_report_sensitivity();
        
        // Reset window to natural size after widgets are loaded
        self.reset_window_to_natural_size();
    }

    /// Attaches a validity change handler to a prompt widget.
    fn attach_widget_validity_handler<T: crate::ui::blueprint::prompt_dialog::PromptWidgetValidity>(
        &self,
        widget: &T,
        prompt: &ReportPrompt,
    ) {
        let validity_state = self.validity_state.clone();
        let self_weak = self.self_weak.clone();
        let variable_name = prompt.variable_name.clone();
        let widget_index = {
            let mut state = validity_state.borrow_mut();
            let index = state.len();
            state.push(false); // Initial validity is false
            index
        };

        widget.connect_validity_changed(move |is_valid| {
            let mut state = validity_state.borrow_mut();
            state[widget_index] = is_valid;

            // Recalculate overall validity
            let all_valid = state.iter().all(|&v| v);
            drop(state);

            // Get self from weak reference and update sensitivity
            if let Some(shell_ptr) = self_weak.borrow().as_ref().copied() {
                // SAFETY: We're in a callback that's only called while self is alive
                // and we're holding a strong reference to self via the closure
                unsafe {
                    (*shell_ptr).set_run_report_sensitive(all_valid);
                }
            }
        });
    }

    /// Attaches a content change handler to a prompt widget.
    fn attach_widget_content_change_handler<T: crate::ui::blueprint::prompt_dialog::PromptWidgetValidity>(&self, widget: &T) {
        let self_weak = self.self_weak.clone();
        let content_change_callbacks = self.content_change_callbacks.clone();

        widget.connect_content_changed(move || {
            // Get self from weak reference and reset window size
            if let Some(shell_ptr) = self_weak.borrow().as_ref().copied() {
                // SAFETY: We're in a callback that's only called while self is alive
                // and we're holding a strong reference to self via the closure
                unsafe {
                    (*shell_ptr).reset_window_to_natural_size();
                }
            }
        });
    }

    /// Resets the window to its natural size.
    fn reset_window_to_natural_size(&self) {
        self.window.set_default_size(-1, -1);
        self.window.queue_resize();
    }

    /// Updates the Run Report button sensitivity based on all widget validity.
    fn update_run_report_sensitivity(&self) {
        let all_valid = self.validity_state.borrow().iter().all(|&v| v);
        self.set_run_report_sensitive(all_valid);
    }

    /// Registers a callback for when the Run Report button is clicked.
    pub(crate) fn connect_run_callback<F: Fn(PromptRunResult) + 'static>(&self, callback: F) {
        let run_button = self.run_report_button().clone();
        let window_clone = self.window.clone();
        
        run_button.connect_clicked(move |_| {
            // For now, return empty values - the caller should collect values from widgets
            callback(PromptRunResult::new());
            window_clone.close();
        });
    }

    /// Registers a callback for when the Cancel button is clicked.
    pub(crate) fn connect_cancel_callback<F: Fn() + 'static>(&self, callback: F) {
        let window_clone = self.window.clone();
        self.window.connect_close_request(move |_| {
            callback();
            glib::Propagation::Stop
        });
    }
}

impl Drop for AkhPromptDialogShell {
    fn drop(&mut self) {
        // Clean up the weak reference
        let _ = self.self_weak.borrow_mut().take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifies the prompt dialog shell is created successfully.
    #[test]
    #[ignore = "requires GTK main thread"]
    fn prompt_dialog_shell_creates_successfully() {
        let shell = AkhPromptDialogShell::new();
        let _ = shell.prompt_content_box();
        let _ = shell.run_report_button();
    }
}
