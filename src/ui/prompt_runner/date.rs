use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::state::{PromptDateConfig, ReportPrompt};

use super::format::{format_date, parse_date, resolve_smart_date, validate_date_format};
use super::{PromptValueRow, append_help_text, build_error_label, build_prompt_row, set_error};

/// Builds a runtime row for a date prompt.
pub(crate) fn build(
    prompt: &ReportPrompt,
    config: &PromptDateConfig,
    current_value: Option<&str>,
    on_changed: Rc<dyn Fn()>,
) -> PromptValueRow {
    let row = build_prompt_row(prompt);
    let input_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    input_row.set_hexpand(true);
    let entry = gtk::Entry::new();
    entry.set_hexpand(true);
    entry.set_placeholder_text(Some(&config.date_format));
    entry.set_text(current_value.unwrap_or_else(|| {
        if config.default_kind.uses_typed_value() {
            config.default_value.as_deref().unwrap_or_default()
        } else {
            ""
        }
    }));
    if current_value.is_none() && !config.default_kind.uses_typed_value() {
        entry.set_text(&resolve_smart_date(
            &config.default_kind,
            &config.date_format,
        ));
    }
    let calendar_button = gtk::Button::from_icon_name("x-office-calendar-symbolic");
    calendar_button.set_tooltip_text(Some("Select date"));
    calendar_button.set_sensitive(validate_date_format(&config.date_format).is_ok());
    input_row.append(&entry);
    input_row.append(&calendar_button);
    row.append(&input_row);
    append_help_text(&row, prompt);
    let error_label = build_error_label();
    row.append(&error_label);

    install_calendar_popover(&calendar_button, &entry, config.date_format.clone());

    let validation_entry = entry.clone();
    let validation_error_label = error_label.clone();
    let date_format = config.date_format.clone();
    let validate = Rc::new(move || {
        let raw_value = validation_entry.text();
        let trimmed = raw_value.trim();
        let error = if trimmed.is_empty() {
            Some(format!(
                "Date value is required. Expected format: {date_format}."
            ))
        } else {
            parse_date(trimmed, &date_format).err()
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

/// Installs a calendar popover that writes selected dates with the prompt format.
fn install_calendar_popover(button: &gtk::Button, entry: &gtk::Entry, date_format: String) {
    let calendar = gtk::Calendar::new();
    if let Ok(today) = glib::DateTime::now_local() {
        calendar.select_day(&today);
    }
    let popover = gtk::Popover::builder()
        .autohide(true)
        .has_arrow(true)
        .child(&calendar)
        .build();
    popover.set_parent(button);

    {
        let popover = popover.clone();
        button.connect_clicked(move |_| {
            popover.popup();
        });
    }
    {
        let entry = entry.clone();
        let popover = popover.clone();
        calendar.connect_day_selected(move |calendar| {
            let selected = calendar.date();
            entry.set_text(&format_date(
                selected.year(),
                selected.month(),
                selected.day_of_month(),
                &date_format,
            ));
            popover.popdown();
        });
    }
}
