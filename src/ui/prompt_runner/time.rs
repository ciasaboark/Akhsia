use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::state::{PromptTimeConfig, ReportPrompt};

use super::format::{ParsedTime, format_time, parse_time, time_format_uses_12_hour};
use super::{PromptValueRow, append_help_text, build_error_label, build_prompt_row, set_error};

/// Builds a runtime row for a time prompt.
pub(crate) fn build(
    prompt: &ReportPrompt,
    config: &PromptTimeConfig,
    current_value: Option<&str>,
    on_changed: Rc<dyn Fn()>,
) -> PromptValueRow {
    let row = build_prompt_row(prompt);
    let input_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    input_row.set_hexpand(true);
    let entry = gtk::Entry::new();
    entry.set_hexpand(true);
    entry.set_placeholder_text(Some(&config.time_format));
    entry.set_text(
        current_value.unwrap_or_else(|| config.default_value.as_deref().unwrap_or_default()),
    );
    let time_button = gtk::Button::from_icon_name("preferences-system-time-symbolic");
    time_button.set_tooltip_text(Some("Select time"));
    time_button.set_sensitive(true);
    input_row.append(&entry);
    input_row.append(&time_button);
    row.append(&input_row);
    append_help_text(&row, prompt);
    let error_label = build_error_label();
    row.append(&error_label);

    install_time_popover(&time_button, &entry, config.time_format.clone());

    let validation_entry = entry.clone();
    let validation_error_label = error_label.clone();
    let time_format = config.time_format.clone();
    let validate = Rc::new(move || {
        let raw_value = validation_entry.text();
        let trimmed = raw_value.trim();
        let error = if trimmed.is_empty() {
            Some(format!(
                "Time value is required. Expected format: {time_format}."
            ))
        } else {
            parse_time(trimmed, &time_format).err()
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

/// Installs a small time picker popover that writes selected times with the prompt format.
pub(super) fn install_time_popover(button: &gtk::Button, entry: &gtk::Entry, time_format: String) {
    let popover_content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    popover_content.set_margin_top(8);
    popover_content.set_margin_bottom(8);
    popover_content.set_margin_start(8);
    popover_content.set_margin_end(8);

    let controls_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let hour_spin = build_time_spin(0.0, 23.0);
    let minute_spin = build_time_spin(0.0, 59.0);
    let second_spin = build_time_spin(0.0, 59.0);
    let am_pm_selector = gtk::ComboBoxText::new();
    am_pm_selector.append(Some("am"), "AM");
    am_pm_selector.append(Some("pm"), "PM");
    am_pm_selector.set_active_id(Some("am"));
    let am_pm_group = build_labeled_field("AM/PM", &am_pm_selector);
    controls_row.append(&build_labeled_field("Hour", &hour_spin));
    controls_row.append(&build_labeled_field("Minute", &minute_spin));
    controls_row.append(&build_labeled_field("Second", &second_spin));
    controls_row.append(&am_pm_group);
    popover_content.append(&controls_row);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let apply_button = gtk::Button::with_label("Apply");
    apply_button.add_css_class("suggested-action");
    footer.append(&apply_button);
    popover_content.append(&footer);

    let popover = gtk::Popover::builder()
        .autohide(true)
        .has_arrow(true)
        .child(&popover_content)
        .build();
    popover.set_parent(button);

    {
        let entry = entry.clone();
        let time_format = time_format.clone();
        let hour_spin = hour_spin.clone();
        let minute_spin = minute_spin.clone();
        let second_spin = second_spin.clone();
        let am_pm_selector = am_pm_selector.clone();
        let am_pm_group = am_pm_group.clone();
        let popover = popover.clone();
        button.connect_clicked(move |_| {
            let uses_12_hour = time_format_uses_12_hour(&time_format);
            sync_time_controls_from_entry(
                &entry,
                &time_format,
                &hour_spin,
                &minute_spin,
                &second_spin,
                &am_pm_selector,
            );
            hour_spin.set_range(
                if uses_12_hour { 1.0 } else { 0.0 },
                if uses_12_hour { 12.0 } else { 23.0 },
            );
            am_pm_group.set_visible(uses_12_hour);
            popover.popup();
        });
    }

    {
        let entry = entry.clone();
        let hour_spin = hour_spin.clone();
        let minute_spin = minute_spin.clone();
        let second_spin = second_spin.clone();
        let am_pm_selector = am_pm_selector.clone();
        let popover = popover.clone();
        apply_button.connect_clicked(move |_| {
            let time = ParsedTime {
                hour: hour_spin.value_as_int(),
                minute: minute_spin.value_as_int(),
                second: second_spin.value_as_int(),
                is_pm: am_pm_selector
                    .active_id()
                    .as_deref()
                    .map(|value| value == "pm")
                    .unwrap_or(false),
            };
            entry.set_text(&format_time(time, &time_format));
            popover.popdown();
        });
    }
}

/// Builds one numeric spinner used by the time selector popover.
fn build_time_spin(min: f64, max: f64) -> gtk::SpinButton {
    let spin = gtk::SpinButton::with_range(min, max, 1.0);
    spin.set_digits(0);
    spin.set_width_chars(4);
    spin
}

/// Builds a vertical label/input pair for time selector controls.
fn build_labeled_field(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    row.append(&label);
    row.append(widget);
    row
}

/// Updates time controls from typed text, or falls back to the current local time.
fn sync_time_controls_from_entry(
    entry: &gtk::Entry,
    time_format: &str,
    hour_spin: &gtk::SpinButton,
    minute_spin: &gtk::SpinButton,
    second_spin: &gtk::SpinButton,
    am_pm_selector: &gtk::ComboBoxText,
) {
    let parsed = parse_time(entry.text().trim(), time_format).unwrap_or_else(|_| current_time());
    hour_spin.set_value(parsed.hour as f64);
    minute_spin.set_value(parsed.minute as f64);
    second_spin.set_value(parsed.second as f64);
    am_pm_selector.set_active_id(Some(if parsed.is_pm { "pm" } else { "am" }));
}

/// Returns the current local time projected into selector fields.
fn current_time() -> ParsedTime {
    if let Ok(now) = glib::DateTime::now_local() {
        let hour = now.hour();
        return ParsedTime {
            hour,
            minute: now.minute(),
            second: now.second(),
            is_pm: hour >= 12,
        };
    }
    ParsedTime::default()
}
