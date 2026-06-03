use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::state::{PromptDateTimeConfig, ReportPrompt};

use super::format::{
    current_local_date_reference, format_date, format_time, parse_date_time,
    resolve_beginning_of_week_date, resolve_end_of_week_date, resolve_today_date,
    resolve_tomorrow_date, resolve_yesterday_date, split_date_time_format,
};
use super::time::install_time_popover;
use super::{PromptValueRow, append_help_text, build_error_label, build_prompt_row, set_error};

/// Builds a runtime row for a date-time prompt.
pub(crate) fn build(
    prompt: &ReportPrompt,
    config: &PromptDateTimeConfig,
    current_value: Option<&str>,
    on_changed: Rc<dyn Fn()>,
) -> PromptValueRow {
    let row = build_prompt_row(prompt);
    let input_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    input_row.set_hexpand(true);
    let entry = gtk::Entry::new();
    entry.set_hexpand(true);
    entry.set_placeholder_text(Some(&config.date_time_format));
    let initial_value = current_value
        .map(str::to_string)
        .or_else(|| default_date_time_value(config))
        .unwrap_or_default();
    entry.set_text(&initial_value);
    let selector_button = gtk::Button::from_icon_name("x-office-calendar-symbolic");
    selector_button.set_tooltip_text(Some("Select date and time"));
    selector_button.set_sensitive(split_date_time_format(&config.date_time_format).is_ok());
    input_row.append(&entry);
    input_row.append(&selector_button);
    row.append(&input_row);
    append_help_text(&row, prompt);
    let error_label = build_error_label();
    row.append(&error_label);

    install_date_time_popover(&selector_button, &entry, config.date_time_format.clone());

    let validation_entry = entry.clone();
    let validation_error_label = error_label.clone();
    let date_time_format = config.date_time_format.clone();
    let validate = Rc::new(move || {
        let raw_value = validation_entry.text();
        let trimmed = raw_value.trim();
        let error = if trimmed.is_empty() {
            Some(format!(
                "Date-time value is required. Expected format: {date_time_format}."
            ))
        } else {
            parse_date_time(trimmed, &date_time_format).err()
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

/// Computes the initial date-time text when both date and time defaults are available.
fn default_date_time_value(config: &PromptDateTimeConfig) -> Option<String> {
    let parts = split_date_time_format(&config.date_time_format).ok()?;
    let time_value = config.default_time.as_deref()?.trim();
    if time_value.is_empty() {
        return None;
    }
    let date_value = if config.date_default_kind.uses_typed_value() {
        config.default_date.as_deref()?.trim().to_string()
    } else {
        let reference = current_local_date_reference()?;
        match config.date_default_kind {
            crate::state::PromptDateDefaultKind::Today => {
                resolve_today_date(reference, &parts.date_format)
            }
            crate::state::PromptDateDefaultKind::Tomorrow => {
                resolve_tomorrow_date(reference, &parts.date_format)
            }
            crate::state::PromptDateDefaultKind::Yesterday => {
                resolve_yesterday_date(reference, &parts.date_format)
            }
            crate::state::PromptDateDefaultKind::BeginningOfWeek => {
                resolve_beginning_of_week_date(reference, &parts.date_format)
            }
            crate::state::PromptDateDefaultKind::EndOfWeek => {
                resolve_end_of_week_date(reference, &parts.date_format)
            }
            crate::state::PromptDateDefaultKind::TypeIn => String::new(),
        }
    };
    if date_value.is_empty() {
        return None;
    }
    Some(format!("{}{}{}", date_value, parts.separator, time_value))
}

/// Installs a combined calendar/time popover for date-time prompt values.
fn install_date_time_popover(button: &gtk::Button, entry: &gtk::Entry, date_time_format: String) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(8);
    content.set_margin_end(8);

    let calendar = gtk::Calendar::new();
    if let Ok(today) = glib::DateTime::now_local() {
        calendar.select_day(&today);
    }
    content.append(&calendar);

    let time_entry = gtk::Entry::new();
    let time_button = gtk::Button::from_icon_name("preferences-system-time-symbolic");
    let time_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    time_row.append(&time_entry);
    time_row.append(&time_button);
    content.append(&time_row);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let apply_button = gtk::Button::with_label("Apply");
    apply_button.add_css_class("suggested-action");
    footer.append(&apply_button);
    content.append(&footer);

    let popover = gtk::Popover::builder()
        .autohide(true)
        .has_arrow(true)
        .child(&content)
        .build();
    popover.set_parent(button);

    {
        let entry = entry.clone();
        let time_entry = time_entry.clone();
        let date_time_format = date_time_format.clone();
        let popover = popover.clone();
        button.connect_clicked(move |_| {
            if let Ok(parts) = split_date_time_format(&date_time_format) {
                let existing = entry.text();
                if let Some((_, time_value)) = existing.split_once(&parts.separator) {
                    time_entry.set_text(time_value);
                }
                time_entry.set_placeholder_text(Some(&parts.time_format));
            }
            popover.popup();
        });
    }
    {
        let date_time_format = date_time_format.clone();
        install_time_popover(
            &time_button,
            &time_entry,
            split_date_time_format(&date_time_format)
                .map(|parts| parts.time_format)
                .unwrap_or_else(|_| String::from("HH:mm:ss")),
        );
    }
    {
        let entry = entry.clone();
        let time_entry = time_entry.clone();
        let date_time_format = date_time_format.clone();
        let popover = popover.clone();
        apply_button.connect_clicked(move |_| {
            let Ok(parts) = split_date_time_format(&date_time_format) else {
                return;
            };
            let selected = calendar.date();
            let date_value = format_date(
                selected.year(),
                selected.month(),
                selected.day_of_month(),
                &parts.date_format,
            );
            let time_value = if time_entry.text().trim().is_empty() {
                let now = glib::DateTime::now_local().ok();
                let selected_time = now
                    .map(|time| super::format::ParsedTime {
                        hour: time.hour(),
                        minute: time.minute(),
                        second: time.second(),
                        is_pm: time.hour() >= 12,
                    })
                    .unwrap_or_default();
                format_time(selected_time, &parts.time_format)
            } else {
                time_entry.text().trim().to_string()
            };
            entry.set_text(&format!("{}{}{}", date_value, parts.separator, time_value));
            popover.popdown();
        });
    }
}
