use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{PromptStringConfig, ReportPrompt};

use super::{PromptValueRow, append_help_text, build_error_label, build_prompt_row, set_error};

/// Builds a runtime row for a string prompt.
pub(crate) fn build(
    prompt: &ReportPrompt,
    config: &PromptStringConfig,
    current_value: Option<&str>,
    on_changed: Rc<dyn Fn()>,
) -> PromptValueRow {
    let row = build_prompt_row(prompt);
    let entry = gtk::Entry::new();
    entry.set_hexpand(true);
    entry.set_text(
        current_value.unwrap_or_else(|| config.default_value.as_deref().unwrap_or_default()),
    );
    row.append(&entry);
    append_help_text(&row, prompt);
    let error_label = build_error_label();
    row.append(&error_label);

    let validation_entry = entry.clone();
    let validation_error_label = error_label.clone();
    let config_for_validation = config.clone();
    let validate = Rc::new(move || {
        let value = validation_entry.text();
        let value_len = value.chars().count() as u32;
        let error = if config_for_validation
            .min_length
            .is_some_and(|min| value_len < min)
        {
            Some(format!(
                "Value must be at least {} characters long.",
                config_for_validation.min_length.unwrap_or_default()
            ))
        } else if config_for_validation
            .max_length
            .is_some_and(|max| value_len > max)
        {
            Some(format!(
                "Value must be no more than {} characters long.",
                config_for_validation.max_length.unwrap_or_default()
            ))
        } else {
            None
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
        value: Rc::new(move || Some(entry.text().to_string())),
        validate,
    }
}
