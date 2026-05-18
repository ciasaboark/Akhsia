use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{PromptPredefinedValuesConfig, ReportPrompt};

use super::{PromptValueRow, append_help_text, build_prompt_row};

/// Builds a runtime row for a predefined-values prompt.
pub(crate) fn build(
    prompt: &ReportPrompt,
    config: &PromptPredefinedValuesConfig,
    current_value: Option<&str>,
    on_changed: Rc<dyn Fn()>,
) -> PromptValueRow {
    let row = build_prompt_row(prompt);
    let selector = gtk::ComboBoxText::new();
    selector.set_hexpand(true);
    for (index, value) in config.values.iter().enumerate() {
        selector.append(Some(&index.to_string()), value);
    }
    let active_index = current_value
        .and_then(|current| config.values.iter().position(|value| value == current))
        .unwrap_or(0);
    selector.set_active(Some(active_index as u32));
    row.append(&selector);
    append_help_text(&row, prompt);

    {
        let on_changed = on_changed.clone();
        selector.connect_changed(move |_| on_changed());
    }

    let values = config.values.clone();
    let selector_for_value = selector.clone();
    PromptValueRow {
        root: row,
        variable_name: prompt.variable_name.clone(),
        value: Rc::new(move || {
            selector_for_value
                .active()
                .and_then(|index| values.get(index as usize).cloned())
        }),
        validate: Rc::new(move || selector.active().is_some()),
    }
}
