mod date;
mod date_time;
mod fields;
mod number;
mod predefined_values;
mod string;
mod time;

use std::collections::HashSet;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::gdk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::prompt_validation::{PromptValidationStatus, validate_prompt};
use crate::state::{PromptDataType, ReportPrompt};

use date::DatePromptConfigWidgets;
use date_time::DateTimePromptConfigWidgets;
use number::NumberPromptConfigWidgets;
use predefined_values::PredefinedValuesPromptConfigWidgets;
use string::StringPromptConfigWidgets;
use time::TimePromptConfigWidgets;

/// Describes whether the prompt editor is creating or editing a prompt.
pub(crate) enum PromptEditorMode {
    /// Creates a new prompt definition.
    Create,
    /// Edits the supplied prompt definition.
    Edit(ReportPrompt),
}

/// Opens the prompt creation window.
pub(crate) fn show_new_prompt_window(
    parent: &gtk::Window,
    existing_variable_names: Vec<String>,
    on_created: impl Fn(ReportPrompt) + 'static,
) {
    show_prompt_editor_window(
        parent,
        PromptEditorMode::Create,
        existing_variable_names,
        on_created,
    );
}

/// Opens the prompt editor window with an existing prompt pre-filled.
pub(crate) fn show_edit_prompt_window(
    parent: &gtk::Window,
    prompt: ReportPrompt,
    existing_variable_names: Vec<String>,
    on_saved: impl Fn(ReportPrompt) + 'static,
) {
    show_prompt_editor_window(
        parent,
        PromptEditorMode::Edit(prompt),
        existing_variable_names,
        on_saved,
    );
}

/// Opens the shared prompt editor implementation.
fn show_prompt_editor_window(
    parent: &gtk::Window,
    mode: PromptEditorMode,
    existing_variable_names: Vec<String>,
    on_saved: impl Fn(ReportPrompt) + 'static,
) {
    let initial_prompt = match &mode {
        PromptEditorMode::Create => None,
        PromptEditorMode::Edit(prompt) => Some(prompt),
    };
    let is_edit = matches!(mode, PromptEditorMode::Edit(_));
    let application = relm4::main_application();
    let window = gtk::Window::builder()
        .application(&application)
        .title(if is_edit { "Edit Prompt" } else { "New Prompt" })
        .default_width(620)
        .default_height(390)
        .transient_for(parent)
        .modal(true)
        .build();

    let existing_names = Rc::new(
        existing_variable_names
            .into_iter()
            /*
             * The prompt being edited is allowed to keep its own variable name,
             * but all other prompt names remain reserved.
             */
            .filter(|name| {
                initial_prompt
                    .map(|prompt| !name.eq_ignore_ascii_case(&prompt.variable_name))
                    .unwrap_or(true)
            })
            .map(|name| name.to_lowercase())
            .collect::<HashSet<_>>(),
    );
    let on_saved: Rc<dyn Fn(ReportPrompt)> = Rc::new(on_saved);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(14);
    content.set_margin_bottom(14);
    content.set_margin_start(14);
    content.set_margin_end(14);

    let variable_name_entry = gtk::Entry::new();
    variable_name_entry.set_hexpand(true);
    variable_name_entry.set_placeholder_text(Some("variable_name"));
    if let Some(prompt) = initial_prompt {
        variable_name_entry.set_text(&prompt.variable_name);
    }

    let data_type_dropdown = gtk::ComboBoxText::new();
    data_type_dropdown.append(Some("string"), "String");
    data_type_dropdown.append(Some("number"), "Number");
    data_type_dropdown.append(Some("date"), "Date");
    data_type_dropdown.append(Some("time"), "Time");
    data_type_dropdown.append(Some("date_time"), "Date-Time");
    data_type_dropdown.append(Some("predefined_values"), "Predefined Values");
    data_type_dropdown.set_active_id(Some(match initial_prompt.map(|prompt| &prompt.data_type) {
        Some(PromptDataType::Number(_)) => "number",
        Some(PromptDataType::Date(_)) => "date",
        Some(PromptDataType::Time(_)) => "time",
        Some(PromptDataType::DateTime(_)) => "date_time",
        Some(PromptDataType::PredefinedValues(_)) => "predefined_values",
        _ => "string",
    }));
    content.append(&build_labeled_top_row(
        &variable_name_entry,
        &data_type_dropdown,
    ));

    let prompt_message_entry = gtk::Entry::new();
    prompt_message_entry.set_hexpand(true);
    prompt_message_entry.set_placeholder_text(Some("Prompt message"));
    if let Some(prompt) = initial_prompt {
        prompt_message_entry.set_text(&prompt.prompt_message);
    }
    content.append(&build_labeled_full_width_entry(
        "Display Message",
        &prompt_message_entry,
    ));

    let help_text_entry = gtk::Entry::new();
    help_text_entry.set_hexpand(true);
    help_text_entry.set_placeholder_text(Some("Optional help text or hint"));
    if let Some(prompt) = initial_prompt
        && let Some(help_text) = prompt.help_text.as_deref()
    {
        help_text_entry.set_text(help_text);
    }
    content.append(&build_labeled_full_width_entry(
        "Help Text/Hint",
        &help_text_entry,
    ));

    let separator = gtk::Separator::new(gtk::Orientation::Horizontal);
    separator.set_margin_top(2);
    separator.set_margin_bottom(2);
    content.append(&separator);

    let string_config = match initial_prompt.map(|prompt| &prompt.data_type) {
        Some(PromptDataType::String(config)) => StringPromptConfigWidgets::from_config(config),
        None => StringPromptConfigWidgets::new(),
        _ => StringPromptConfigWidgets::new(),
    };
    let number_config = match initial_prompt.map(|prompt| &prompt.data_type) {
        Some(PromptDataType::Number(config)) => NumberPromptConfigWidgets::from_config(config),
        _ => NumberPromptConfigWidgets::new(),
    };
    let date_config = match initial_prompt.map(|prompt| &prompt.data_type) {
        Some(PromptDataType::Date(config)) => DatePromptConfigWidgets::from_config(config),
        _ => DatePromptConfigWidgets::new(),
    };
    let time_config = match initial_prompt.map(|prompt| &prompt.data_type) {
        Some(PromptDataType::Time(config)) => TimePromptConfigWidgets::from_config(config),
        _ => TimePromptConfigWidgets::new(),
    };
    let date_time_config = match initial_prompt.map(|prompt| &prompt.data_type) {
        Some(PromptDataType::DateTime(config)) => DateTimePromptConfigWidgets::from_config(config),
        _ => DateTimePromptConfigWidgets::new(),
    };
    let predefined_values_config = match initial_prompt.map(|prompt| &prompt.data_type) {
        Some(PromptDataType::PredefinedValues(config)) => {
            PredefinedValuesPromptConfigWidgets::from_config(config)
        }
        _ => PredefinedValuesPromptConfigWidgets::new(),
    };
    let type_config_stack = gtk::Stack::new();
    type_config_stack.set_hexpand(true);
    // Without this every type is as high as the highest.
    type_config_stack.set_vhomogeneous(false);
    type_config_stack.add_named(&string_config.root, Some("string"));
    type_config_stack.add_named(&number_config.root, Some("number"));
    type_config_stack.add_named(&date_config.root, Some("date"));
    type_config_stack.add_named(&time_config.root, Some("time"));
    type_config_stack.add_named(&date_time_config.root, Some("date_time"));
    type_config_stack.add_named(&predefined_values_config.root, Some("predefined_values"));
    type_config_stack.set_visible_child_name(
        data_type_dropdown
            .active_id()
            .as_deref()
            .unwrap_or("string"),
    );
    content.append(&type_config_stack);

    let validation_label = gtk::Label::new(None);
    validation_label.set_xalign(0.0);
    validation_label.add_css_class("error");
    content.append(&validation_label);

    let cancel_button = gtk::Button::with_label("Cancel");
    let create_button = gtk::Button::with_label(if is_edit {
        "Save Prompt"
    } else {
        "Create Prompt"
    });
    create_button.add_css_class("suggested-action");
    create_button.set_sensitive(false);

    root.append(&content);
    window.set_child(Some(&root));
    crate::ui::dialog_header::set_header_buttons(&window, &cancel_button, &create_button);

    let update_validation = build_validation_updater(
        variable_name_entry.clone(),
        prompt_message_entry.clone(),
        data_type_dropdown.clone(),
        string_config.clone(),
        number_config.clone(),
        date_config.clone(),
        time_config.clone(),
        date_time_config.clone(),
        predefined_values_config.clone(),
        validation_label.clone(),
        create_button.clone(),
        existing_names.clone(),
    );
    variable_name_entry.connect_changed({
        let update_validation = update_validation.clone();
        move |_| update_validation()
    });
    prompt_message_entry.connect_changed({
        let update_validation = update_validation.clone();
        move |_| update_validation()
    });
    data_type_dropdown.connect_changed({
        let update_validation = update_validation.clone();
        let type_config_stack = type_config_stack.clone();
        move |dropdown| {
            type_config_stack
                .set_visible_child_name(dropdown.active_id().as_deref().unwrap_or("string"));
            update_validation();
        }
    });
    string_config.connect_validation_changed({
        let update_validation = update_validation.clone();
        move || update_validation()
    });
    number_config.connect_validation_changed({
        let update_validation = update_validation.clone();
        move || update_validation()
    });
    date_config.connect_validation_changed({
        let update_validation = update_validation.clone();
        move || update_validation()
    });
    time_config.connect_validation_changed({
        let update_validation = update_validation.clone();
        move || update_validation()
    });
    date_time_config.connect_validation_changed({
        let update_validation = update_validation.clone();
        move || update_validation()
    });
    predefined_values_config.connect_validation_changed({
        let update_validation = update_validation.clone();
        move || update_validation()
    });

    {
        let window = window.clone();
        cancel_button.connect_clicked(move |_| {
            window.close();
        });
    }
    {
        let window = window.clone();
        let on_saved = on_saved.clone();
        let variable_name_entry = variable_name_entry.clone();
        let prompt_message_entry = prompt_message_entry.clone();
        let help_text_entry = help_text_entry.clone();
        let data_type_dropdown = data_type_dropdown.clone();
        let string_config = string_config.clone();
        let number_config = number_config.clone();
        let date_config = date_config.clone();
        let time_config = time_config.clone();
        let date_time_config = date_time_config.clone();
        let predefined_values_config = predefined_values_config.clone();
        create_button.connect_clicked(move |_| {
            let data_type = match data_type_dropdown.active_id().as_deref() {
                Some("number") => PromptDataType::Number(number_config.config()),
                Some("date") => PromptDataType::Date(date_config.config()),
                Some("time") => PromptDataType::Time(time_config.config()),
                Some("date_time") => PromptDataType::DateTime(date_time_config.config()),
                Some("predefined_values") => {
                    PromptDataType::PredefinedValues(predefined_values_config.config())
                }
                _ => PromptDataType::String(string_config.config()),
            };
            let prompt = ReportPrompt {
                variable_name: variable_name_entry.text().trim().to_string(),
                prompt_message: prompt_message_entry.text().trim().to_string(),
                help_text: optional_trimmed_text(&help_text_entry.text()),
                data_type,
            };
            on_saved(prompt);
            window.close();
        });
    }

    let key_controller = gtk::EventControllerKey::new();
    {
        let window = window.clone();
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                window.close();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }
    window.add_controller(key_controller);

    update_validation();
    variable_name_entry.grab_focus();
    window.present();
}

/// Builds the labeled top row shared by all prompt types.
fn build_labeled_top_row(
    variable_name_entry: &gtk::Entry,
    data_type_dropdown: &gtk::ComboBoxText,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.append(&build_labeled_field("Variable Name", variable_name_entry));
    data_type_dropdown.set_width_request(170);
    row.append(&build_labeled_field("Data Type", data_type_dropdown));
    row
}

/// Builds a vertical label/input pair.
fn build_labeled_field(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let field = gtk::Box::new(gtk::Orientation::Vertical, 4);
    field.set_hexpand(true);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    field.append(&label);
    field.append(widget);
    field
}

/// Builds a full-width labeled entry row.
fn build_labeled_full_width_entry(label: &str, entry: &gtk::Entry) -> gtk::Box {
    build_labeled_field(label, entry)
}

/// Creates the validation closure used to keep the Create button state current.
fn build_validation_updater(
    variable_name_entry: gtk::Entry,
    prompt_message_entry: gtk::Entry,
    data_type_dropdown: gtk::ComboBoxText,
    string_config: StringPromptConfigWidgets,
    number_config: NumberPromptConfigWidgets,
    date_config: DatePromptConfigWidgets,
    time_config: TimePromptConfigWidgets,
    date_time_config: DateTimePromptConfigWidgets,
    predefined_values_config: PredefinedValuesPromptConfigWidgets,
    validation_label: gtk::Label,
    create_button: gtk::Button,
    existing_names: Rc<HashSet<String>>,
) -> Rc<dyn Fn()> {
    Rc::new(move || {
        let validation_error = validate_prompt_inputs(
            variable_name_entry.text().as_str(),
            prompt_message_entry.text().as_str(),
            data_type_dropdown
                .active_id()
                .as_deref()
                .unwrap_or("string"),
            &string_config,
            &number_config,
            &date_config,
            &time_config,
            &date_time_config,
            &predefined_values_config,
            &existing_names,
        );
        create_button.set_sensitive(validation_error.is_none());
        validation_label.set_text(validation_error.unwrap_or_default().as_str());
    })
}

/// Validates the generic and string-specific prompt fields.
fn validate_prompt_inputs(
    variable_name: &str,
    prompt_message: &str,
    data_type_id: &str,
    string_config: &StringPromptConfigWidgets,
    number_config: &NumberPromptConfigWidgets,
    date_config: &DatePromptConfigWidgets,
    time_config: &TimePromptConfigWidgets,
    date_time_config: &DateTimePromptConfigWidgets,
    predefined_values_config: &PredefinedValuesPromptConfigWidgets,
    existing_names: &HashSet<String>,
) -> Option<String> {
    let variable_name = variable_name.trim();
    if variable_name.is_empty() {
        return Some(String::from("Variable name is required."));
    }
    if let Some(error) = reserved_prompt_name_error(variable_name) {
        return Some(error);
    }
    if existing_names.contains(&variable_name.to_lowercase()) {
        return Some(String::from(
            "Variable name must be unique for this report.",
        ));
    }
    if prompt_message.trim().is_empty() {
        return Some(String::from("Prompt message is required."));
    }

    match data_type_id {
        "number" => {
            if let Some(error) = number_config.validation_error() {
                return Some(error);
            }
        }
        "date" => {
            if let Some(error) = date_config.validation_error() {
                return Some(error);
            }
        }
        "time" => {
            if let Some(error) = time_config.validation_error() {
                return Some(error);
            }
        }
        "date_time" => {
            if let Some(error) = date_time_config.validation_error() {
                return Some(error);
            }
        }
        "predefined_values" => {
            if let Some(error) = predefined_values_config.validation_error() {
                return Some(error);
            }
        }
        _ => {
            let config = string_config.config();
            if let (Some(min_length), Some(max_length)) = (config.min_length, config.max_length)
                && min_length > max_length
            {
                return Some(String::from(
                    "Minimum length must be less than or equal to maximum length.",
                ));
            }
        }
    }

    None
}

/// The first thing that is wrong with the settings of a prompt.
fn first_issue(data_type: PromptDataType) -> Option<String> {
    let prompt = ReportPrompt { variable_name: String::new(), prompt_message: String::new(), help_text: None, data_type };
    match validate_prompt(&prompt) {
        PromptValidationStatus::Valid => None,
        PromptValidationStatus::Invalid(issues) => issues.into_iter().next().map(|issue| issue.message),
    }
}

/// Returns the validation error for a prompt name reserved by the query editor.
fn reserved_prompt_name_error(variable_name: &str) -> Option<String> {
    variable_name
        .eq_ignore_ascii_case("schema")
        .then(|| String::from("'schema' is a reserved word"))
}

/// Converts empty strings into absent optional values.
fn optional_trimmed_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::reserved_prompt_name_error;

    /// Confirms the reserved schema name is rejected regardless of input casing.
    #[test]
    fn schema_is_a_reserved_prompt_name() {
        /*
         * Prompt names are case-insensitive for uniqueness, so the reserved
         * name must follow the same rule instead of allowing Schema or SCHEMA.
         */
        assert_eq!(
            reserved_prompt_name_error("schema").as_deref(),
            Some("'schema' is a reserved word")
        );
        assert_eq!(
            reserved_prompt_name_error("SCHEMA").as_deref(),
            Some("'schema' is a reserved word")
        );
        assert!(reserved_prompt_name_error("customer_id").is_none());
    }
}
