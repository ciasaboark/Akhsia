mod date;
mod date_time;
mod format;
mod number;
mod picklist;
mod string;
mod time;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::gdk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::state::{PromptDataType, ReportPrompt};

/// Stores prompt values collected by the runtime prompt window.
pub(crate) type PromptRunResult = HashMap<String, String>;

/// Describes one runtime prompt row and how the dialog reads/validates it.
pub(crate) struct PromptValueRow {
    /// Root row widget inserted into the scrollable prompt list.
    pub(crate) root: gtk::Box,
    /// Prompt variable name represented by this row.
    pub(crate) variable_name: String,
    /// Reads the current normalized prompt value when validation succeeds.
    pub(crate) value: Rc<dyn Fn() -> Option<String>>,
    /// Refreshes row validation state and returns whether the row is valid.
    pub(crate) validate: Rc<dyn Fn() -> bool>,
}

/// Opens the runtime prompt window and submits values through `on_run`.
pub(crate) fn show_prompt_runner_window(
    parent: &gtk::ApplicationWindow,
    prompts: Vec<ReportPrompt>,
    current_values: PromptRunResult,
    on_run: impl Fn(PromptRunResult) + 'static,
) {
    let window = gtk::Window::builder()
        .title("Report Prompts")
        .transient_for(parent)
        .modal(true)
        .default_width(520)
        .default_height(560)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);
    window.set_child(Some(&root));

    let scroller = gtk::ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .min_content_height(320)
        .build();
    let prompt_list = gtk::Box::new(gtk::Orientation::Vertical, 14);
    scroller.set_child(Some(&prompt_list));
    root.append(&scroller);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let cancel_button = gtk::Button::with_label("Cancel");
    let run_button = gtk::Button::with_label("Run Report");
    run_button.add_css_class("suggested-action");
    run_button.set_sensitive(false);
    footer.append(&cancel_button);
    footer.append(&run_button);
    root.append(&footer);

    let rows = Rc::new(RefCell::new(Vec::<PromptValueRow>::new()));
    let update_run_state: Rc<dyn Fn()> = {
        let rows = rows.clone();
        let run_button = run_button.clone();
        Rc::new(move || {
            let all_valid = rows.borrow().iter().all(|row| (row.validate)());
            run_button.set_sensitive(all_valid);
        })
    };

    for prompt in prompts {
        let current_value = current_values
            .get(&prompt.variable_name)
            .map(String::as_str);
        let row = match &prompt.data_type {
            PromptDataType::String(config) => {
                string::build(&prompt, config, current_value, update_run_state.clone())
            }
            PromptDataType::Number(config) => {
                number::build(&prompt, config, current_value, update_run_state.clone())
            }
            PromptDataType::Date(config) => {
                date::build(&prompt, config, current_value, update_run_state.clone())
            }
            PromptDataType::Time(config) => {
                time::build(&prompt, config, current_value, update_run_state.clone())
            }
            PromptDataType::DateTime(config) => {
                date_time::build(&prompt, config, current_value, update_run_state.clone())
            }
            PromptDataType::PredefinedValues(config) => {
                picklist::build(&prompt, config, current_value, update_run_state.clone())
            }
        };
        prompt_list.append(&row.root);
        rows.borrow_mut().push(row);
    }
    update_run_state();

    {
        let window = window.clone();
        cancel_button.connect_clicked(move |_| {
            window.close();
        });
    }
    {
        let rows = rows.clone();
        let window = window.clone();
        run_button.connect_clicked(move |_| {
            let mut values = PromptRunResult::new();
            for row in rows.borrow().iter() {
                if !(row.validate)() {
                    return;
                }
                if let Some(value) = (row.value)() {
                    values.insert(row.variable_name.clone(), value);
                }
            }
            on_run(values);
            window.close();
        });
    }

    let key_controller = gtk::EventControllerKey::new();
    key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let cancel_button = cancel_button.clone();
        let run_button = run_button.clone();
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                cancel_button.emit_clicked();
                return glib::Propagation::Stop;
            }
            if matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) && run_button.is_sensitive() {
                run_button.emit_clicked();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(key_controller);
    window.present();
}

/// Builds a standard prompt row container with the prompt title.
pub(super) fn build_prompt_row(prompt: &ReportPrompt) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 5);
    row.set_hexpand(true);

    let title = gtk::Label::new(Some(&prompt.prompt_message));
    title.set_xalign(0.0);
    title.add_css_class("heading");
    row.append(&title);

    row
}

/// Appends optional prompt help text when the prompt provides it.
pub(super) fn append_help_text(row: &gtk::Box, prompt: &ReportPrompt) {
    let Some(help_text) = prompt.help_text.as_deref().map(str::trim) else {
        return;
    };
    if help_text.is_empty() {
        return;
    }

    let label = gtk::Label::new(Some(help_text));
    label.set_xalign(0.0);
    label.add_css_class("dim-label");
    label.set_wrap(true);
    row.append(&label);
}

/// Builds a red validation label shared by prompt row implementations.
pub(super) fn build_error_label() -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_xalign(0.0);
    label.add_css_class("error");
    label.set_wrap(true);
    label.set_visible(false);
    label
}

/// Updates the validation error label and hides it when there is no error.
pub(super) fn set_error(label: &gtk::Label, message: Option<String>) {
    if let Some(message) = message {
        label.set_text(&message);
        label.set_visible(true);
    } else {
        label.set_text("");
        label.set_visible(false);
    }
}
