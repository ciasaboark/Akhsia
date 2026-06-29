use std::collections::HashMap;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::ReportPrompt;

/// Stores prompt values collected by the runtime prompt window.
pub(crate) type PromptRunResult = HashMap<String, String>;

/// Opens the runtime prompt window and submits values through `on_run`.
pub(crate) fn show_prompt_runner_window(
    parent: &gtk::ApplicationWindow,
    prompts: Vec<ReportPrompt>,
    current_values: PromptRunResult,
    on_run: impl Fn(PromptRunResult) + 'static,
) {
    // Use the Blueprint-backed prompt dialog shell
    let shell = crate::ui::blueprint::AkhPromptDialogShell::new();
    shell.set_title("Report Prompts");
    shell.window().set_transient_for(Some(parent));
    shell.window().set_modal(true);
    shell.configure_prompt_layout(prompts.len());

    // Load all prompt widgets
    for prompt in &prompts {
        let current_value = current_values
            .get(&prompt.variable_name)
            .map(String::as_str);
        shell.load_prompt_widget(prompt, current_value);
    }

    // Connect callbacks
    shell.connect_run_callback(move |values| {
        on_run(values);
    });

    shell.connect_cancel_callback(move || {
        // Close the window without submitting
    });

    shell.show();
}
