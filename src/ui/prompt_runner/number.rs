use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{PromptNumberConfig, ReportPrompt};

use super::{PromptValueRow, append_help_text, build_error_label, build_prompt_row, set_error};

/// Builds a runtime row for a numeric prompt.
pub(crate) fn build(
    prompt: &ReportPrompt,
    config: &PromptNumberConfig,
    current_value: Option<&str>,
    on_changed: Rc<dyn Fn()>,
) -> PromptValueRow {
    let row = build_prompt_row(prompt);
    let entry = gtk::Entry::new();
    entry.set_hexpand(true);
    entry.set_input_purpose(gtk::InputPurpose::Number);
    entry.set_text(
        current_value.unwrap_or_else(|| config.default_value.as_deref().unwrap_or_default()),
    );
    row.append(&entry);
    append_help_text(&row, prompt);
    let error_label = build_error_label();
    row.append(&error_label);

    let validation_entry = entry.clone();
    let validation_error_label = error_label.clone();
    let min_value = config
        .min_value
        .as_deref()
        .and_then(|value| value.trim().parse::<f64>().ok());
    let max_value = config
        .max_value
        .as_deref()
        .and_then(|value| value.trim().parse::<f64>().ok());
    let validate = Rc::new(move || {
        let raw_value = validation_entry.text();
        let trimmed = raw_value.trim();
        let parsed = trimmed.parse::<f64>();
        let error = match parsed {
            Ok(value) if min_value.is_some_and(|min| value < min) => {
                Some(format!("Value must be at least {}.", min_value.unwrap()))
            }
            Ok(value) if max_value.is_some_and(|max| value > max) => Some(format!(
                "Value must be no more than {}.",
                max_value.unwrap()
            )),
            Ok(_) => None,
            Err(_) => Some(String::from("Value must be a number.")),
        };
        let is_valid = error.is_none();
        set_error(&validation_error_label, error);
        is_valid
    });

    {
        let on_changed = on_changed.clone();
        entry.connect_changed(move |_| on_changed());
    }

    PromptValueRow {
        root: row,
        variable_name: prompt.variable_name.clone(),
        value: Rc::new(move || Some(entry.text().trim().to_string())),
        validate,
    }
}
