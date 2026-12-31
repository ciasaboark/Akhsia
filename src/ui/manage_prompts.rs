use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::prompt_validation::{PromptValidationStatus, validate_prompt};
use crate::state::{PromptDataType, ReportPrompt};
use crate::ui::confirmation_dialog::{ConfirmationDialog, build_delete_dialog};

use super::prompt_editor::{show_edit_prompt_window, show_new_prompt_window};

/// Owns a reusable prompt-management split panel and its mutable prompt state.
#[derive(Clone)]
pub(crate) struct PromptManagerPanel {
    /// Root widget that can be embedded in a window or a tab.
    pub(crate) root: gtk::Box,
}

/// Builds the reusable prompt management split panel.
pub(crate) fn build_prompt_manager_panel(
    parent: &gtk::Window,
    prompts: Vec<ReportPrompt>,
    prompt_validation: std::collections::HashMap<String, PromptValidationStatus>,
    on_changed: impl Fn(Vec<ReportPrompt>) + 'static,
) -> PromptManagerPanel {
    if let Some(display) = gtk::gdk::Display::default() {
        install_manage_prompts_css(&display);
    }
    let prompts = Rc::new(RefCell::new(prompts));
    let prompt_validation = Rc::new(RefCell::new(prompt_validation));
    let selected_index = Rc::new(Cell::new(None::<usize>));
    let on_changed: Rc<dyn Fn(Vec<ReportPrompt>)> = Rc::new(on_changed);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let content = gtk::Paned::new(gtk::Orientation::Horizontal);
    content.set_wide_handle(true);
    content.set_position(450);
    // The prompt list keeps its width; the prompt details take the difference when the window resizes.
    content.set_resize_start_child(false);
    content.set_resize_end_child(true);
    content.set_shrink_start_child(false);
    content.set_shrink_end_child(false);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    let detail_area = gtk::Box::new(gtk::Orientation::Vertical, 8);
    detail_area.set_margin_top(16);
    detail_area.set_margin_bottom(16);
    detail_area.set_margin_start(16);
    detail_area.set_margin_end(16);
    detail_area.set_hexpand(true);
    detail_area.set_vexpand(true);

    let move_down_button = build_flat_icon_button("go-down-symbolic", "Move prompt down");
    let move_up_button = build_flat_icon_button("go-up-symbolic", "Move prompt up");
    let delete_button = build_flat_icon_button("user-trash-symbolic", "Delete prompt");
    delete_button.add_css_class("destructive-action");
    let edit_button = build_flat_icon_button("document-edit-symbolic", "Edit prompt");

    let list_panel = build_prompt_list_panel(
        parent,
        &list,
        &detail_area,
        &move_down_button,
        &move_up_button,
        prompts.clone(),
        prompt_validation.clone(),
        selected_index.clone(),
        on_changed.clone(),
    );
    let detail_panel = build_prompt_detail_panel(
        parent,
        &list,
        &detail_area,
        &edit_button,
        &delete_button,
        prompts.clone(),
        prompt_validation.clone(),
        selected_index.clone(),
        on_changed.clone(),
    );
    refresh_prompt_list(&list, &prompts.borrow(), &prompt_validation.borrow());
    refresh_detail_area(&detail_area, None);
    refresh_prompt_action_buttons(
        &move_up_button,
        &move_down_button,
        &edit_button,
        &delete_button,
        selected_index.get(),
        prompts.borrow().len(),
    );

    content.set_start_child(Some(&list_panel));
    content.set_end_child(Some(&detail_panel));
    root.append(&content);

    {
        let prompts = prompts.clone();
        let detail_area = detail_area.clone();
        let selected_index = selected_index.clone();
        let move_up_button = move_up_button.clone();
        let move_down_button = move_down_button.clone();
        let edit_button = edit_button.clone();
        let delete_button = delete_button.clone();
        list.connect_row_selected(move |_, row| {
            let index = row.map(|row| row.index().max(0) as usize);
            selected_index.set(index);
            let prompts_ref = prompts.borrow();
            let selected_prompt = index.and_then(|index| prompts_ref.get(index).cloned());
            refresh_prompt_action_buttons(
                &move_up_button,
                &move_down_button,
                &edit_button,
                &delete_button,
                index,
                prompts_ref.len(),
            );
            refresh_detail_area(&detail_area, selected_prompt.as_ref());
        });
    }

    // A double click, or Enter, does the same as the pencil. The first click has already selected the row.
    list.set_activate_on_single_click(false);
    list.connect_row_activated(move |_, _| edit_button.emit_clicked());

    PromptManagerPanel { root }
}

/// Builds the left side prompt list and its icon-only toolbar.
fn build_prompt_list_panel(
    window: &gtk::Window,
    list: &gtk::ListBox,
    detail_area: &gtk::Box,
    move_down_button: &gtk::Button,
    move_up_button: &gtk::Button,
    prompts: Rc<RefCell<Vec<ReportPrompt>>>,
    prompt_validation: Rc<RefCell<std::collections::HashMap<String, PromptValidationStatus>>>,
    selected_index: Rc<Cell<Option<usize>>>,
    on_changed: Rc<dyn Fn(Vec<ReportPrompt>)>,
) -> gtk::Box {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.set_hexpand(false);
    panel.set_vexpand(true);

    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    toolbar.set_margin_top(6);
    toolbar.set_margin_bottom(6);
    toolbar.set_margin_start(6);
    toolbar.set_margin_end(6);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    let add_button = build_flat_icon_button("list-add-symbolic", "Add prompt");

    {
        let window = window.clone();
        let list = list.clone();
        let detail_area = detail_area.clone();
        let prompts = prompts.clone();
        let prompt_validation = prompt_validation.clone();
        let selected_index = selected_index.clone();
        let on_changed = on_changed.clone();
        add_button.connect_clicked(move |_| {
            let existing_names = prompts
                .borrow()
                .iter()
                .map(|prompt| prompt.variable_name.clone())
                .collect::<Vec<_>>();
            show_new_prompt_window(&window, existing_names, {
                let list = list.clone();
                let detail_area = detail_area.clone();
                let prompts = prompts.clone();
                let prompt_validation = prompt_validation.clone();
                let selected_index = selected_index.clone();
                let on_changed = on_changed.clone();
                move |prompt| {
                    let mut prompts_mut = prompts.borrow_mut();
                    prompts_mut.push(prompt);
                    let new_index = prompts_mut.len().saturating_sub(1);
                    selected_index.set(Some(new_index));
                    let snapshot = prompts_mut.clone();
                    drop(prompts_mut);
                    *prompt_validation.borrow_mut() = validation_snapshot(&snapshot);

                    refresh_prompt_list(&list, &snapshot, &prompt_validation.borrow());
                    if let Some(row) = list.row_at_index(new_index as i32) {
                        list.select_row(Some(&row));
                    }
                    refresh_detail_area(&detail_area, snapshot.get(new_index));
                    on_changed(snapshot);
                }
            });
        });
    }
    {
        let list = list.clone();
        let detail_area = detail_area.clone();
        let prompts = prompts.clone();
        let prompt_validation = prompt_validation.clone();
        let selected_index = selected_index.clone();
        let on_changed = on_changed.clone();
        move_up_button.connect_clicked(move |_| {
            let Some(index) = selected_index.get().filter(|index| *index > 0) else {
                return;
            };
            let snapshot = move_prompt(&prompts, index, index - 1);
            *prompt_validation.borrow_mut() = validation_snapshot(&snapshot);
            selected_index.set(Some(index - 1));
            refresh_prompt_list(&list, &snapshot, &prompt_validation.borrow());
            if let Some(row) = list.row_at_index((index - 1) as i32) {
                list.select_row(Some(&row));
            }
            refresh_detail_area(&detail_area, snapshot.get(index - 1));
            on_changed(snapshot);
        });
    }
    {
        let list = list.clone();
        let detail_area = detail_area.clone();
        let prompts = prompts.clone();
        let prompt_validation = prompt_validation.clone();
        let selected_index = selected_index.clone();
        let on_changed = on_changed.clone();
        move_down_button.connect_clicked(move |_| {
            let len = prompts.borrow().len();
            let Some(index) = selected_index
                .get()
                .filter(|index| index.saturating_add(1) < len)
            else {
                return;
            };
            let snapshot = move_prompt(&prompts, index, index + 1);
            *prompt_validation.borrow_mut() = validation_snapshot(&snapshot);
            selected_index.set(Some(index + 1));
            refresh_prompt_list(&list, &snapshot, &prompt_validation.borrow());
            if let Some(row) = list.row_at_index((index + 1) as i32) {
                list.select_row(Some(&row));
            }
            refresh_detail_area(&detail_area, snapshot.get(index + 1));
            on_changed(snapshot);
        });
    }

    toolbar.append(&spacer);
    toolbar.append(move_down_button);
    toolbar.append(move_up_button);
    toolbar.append(&add_button);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_child(Some(list));

    panel.append(&toolbar);
    panel.append(&scroller);
    panel
}

/// Builds the right side prompt details area and detail toolbar.
fn build_prompt_detail_panel(
    window: &gtk::Window,
    list: &gtk::ListBox,
    detail_area: &gtk::Box,
    edit_button: &gtk::Button,
    delete_button: &gtk::Button,
    prompts: Rc<RefCell<Vec<ReportPrompt>>>,
    prompt_validation: Rc<RefCell<std::collections::HashMap<String, PromptValidationStatus>>>,
    selected_index: Rc<Cell<Option<usize>>>,
    on_changed: Rc<dyn Fn(Vec<ReportPrompt>)>,
) -> gtk::Box {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.set_hexpand(true);
    panel.set_vexpand(true);

    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    toolbar.set_margin_top(6);
    toolbar.set_margin_bottom(6);
    toolbar.set_margin_start(6);
    toolbar.set_margin_end(6);

    let clone_left_button = build_flat_icon_button("edit-copy-symbolic", "Clone prompt");
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);

    clone_left_button.set_sensitive(false);
    {
        let window = window.clone();
        let list = list.clone();
        let detail_area = detail_area.clone();
        let prompts = prompts.clone();
        let prompt_validation = prompt_validation.clone();
        let selected_index = selected_index.clone();
        let on_changed = on_changed.clone();
        edit_button.connect_clicked(move |_| {
            let Some(index) = selected_index.get() else {
                return;
            };
            let Some(prompt) = prompts.borrow().get(index).cloned() else {
                return;
            };
            let existing_names = prompts
                .borrow()
                .iter()
                .map(|prompt| prompt.variable_name.clone())
                .collect::<Vec<_>>();
            show_edit_prompt_window(&window, prompt, existing_names, {
                let list = list.clone();
                let detail_area = detail_area.clone();
                let prompts = prompts.clone();
                let prompt_validation = prompt_validation.clone();
                let selected_index = selected_index.clone();
                let on_changed = on_changed.clone();
                move |updated_prompt| {
                    let snapshot = update_prompt(&prompts, index, updated_prompt);
                    *prompt_validation.borrow_mut() = validation_snapshot(&snapshot);
                    selected_index.set(Some(index));
                    refresh_prompt_list(&list, &snapshot, &prompt_validation.borrow());
                    if let Some(row) = list.row_at_index(index as i32) {
                        list.select_row(Some(&row));
                    }
                    refresh_detail_area(&detail_area, snapshot.get(index));
                    on_changed(snapshot);
                }
            });
        });
    }
    {
        let window = window.clone();
        let list = list.clone();
        let detail_area = detail_area.clone();
        let prompts = prompts.clone();
        let prompt_validation = prompt_validation.clone();
        let selected_index = selected_index.clone();
        let on_changed = on_changed.clone();
        delete_button.connect_clicked(move |_| {
            let Some(index) = selected_index.get() else {
                return;
            };
            let Some(prompt_name) = prompts
                .borrow()
                .get(index)
                .map(|prompt| prompt.variable_name.clone())
            else {
                return;
            };
            show_delete_prompt_confirmation_dialog(&window, &prompt_name, {
                let list = list.clone();
                let detail_area = detail_area.clone();
                let prompts = prompts.clone();
                let prompt_validation = prompt_validation.clone();
                let selected_index = selected_index.clone();
                let on_changed = on_changed.clone();
                move || {
                    let snapshot = delete_prompt(&prompts, index);
                    *prompt_validation.borrow_mut() = validation_snapshot(&snapshot);
                    let next_selection = next_selection_after_delete(index, snapshot.len());
                    selected_index.set(next_selection);
                    refresh_prompt_list(&list, &snapshot, &prompt_validation.borrow());
                    if let Some(next_selection) = next_selection
                        && let Some(row) = list.row_at_index(next_selection as i32)
                    {
                        list.select_row(Some(&row));
                    } else {
                        list.unselect_all();
                    }
                    let selected_prompt =
                        next_selection.and_then(|index| snapshot.get(index).cloned());
                    refresh_detail_area(&detail_area, selected_prompt.as_ref());
                    on_changed(snapshot);
                }
            });
        });
    }

    toolbar.append(&clone_left_button);
    toolbar.append(&spacer);
    toolbar.append(edit_button);
    toolbar.append(delete_button);

    panel.append(detail_area);
    panel.append(&toolbar);
    panel
}

/// Moves one prompt within the shared prompt list and returns the updated snapshot.
fn move_prompt(
    prompts: &Rc<RefCell<Vec<ReportPrompt>>>,
    from_index: usize,
    to_index: usize,
) -> Vec<ReportPrompt> {
    let mut prompts_mut = prompts.borrow_mut();
    prompts_mut.swap(from_index, to_index);
    prompts_mut.clone()
}

/// Deletes one prompt from the shared prompt list and returns the updated snapshot.
fn delete_prompt(prompts: &Rc<RefCell<Vec<ReportPrompt>>>, index: usize) -> Vec<ReportPrompt> {
    let mut prompts_mut = prompts.borrow_mut();
    if index < prompts_mut.len() {
        prompts_mut.remove(index);
    }
    prompts_mut.clone()
}

/// Replaces one prompt in the shared prompt list and returns the updated snapshot.
fn update_prompt(
    prompts: &Rc<RefCell<Vec<ReportPrompt>>>,
    index: usize,
    updated_prompt: ReportPrompt,
) -> Vec<ReportPrompt> {
    let mut prompts_mut = prompts.borrow_mut();
    if let Some(prompt) = prompts_mut.get_mut(index) {
        *prompt = updated_prompt;
    }
    prompts_mut.clone()
}

/// Revalidates a prompt list after a prompt edit operation.
fn validation_snapshot(
    prompts: &[ReportPrompt],
) -> std::collections::HashMap<String, PromptValidationStatus> {
    prompts
        .iter()
        .map(|prompt| (prompt.variable_name.clone(), validate_prompt(prompt)))
        .collect()
}

/// Returns the row that should remain selected after deleting the previous selection.
fn next_selection_after_delete(deleted_index: usize, remaining_len: usize) -> Option<usize> {
    if remaining_len == 0 {
        None
    } else {
        Some(deleted_index.min(remaining_len - 1))
    }
}

/// Applies the selected prompt position to the toolbar button sensitivity.
fn refresh_prompt_action_buttons(
    move_up_button: &gtk::Button,
    move_down_button: &gtk::Button,
    edit_button: &gtk::Button,
    delete_button: &gtk::Button,
    selected_index: Option<usize>,
    prompt_count: usize,
) {
    let has_valid_selection = selected_index.is_some_and(|index| index < prompt_count);
    move_up_button.set_sensitive(selected_index.is_some_and(|index| index > 0));
    move_down_button
        .set_sensitive(selected_index.is_some_and(|index| index.saturating_add(1) < prompt_count));
    edit_button.set_sensitive(has_valid_selection);
    delete_button.set_sensitive(has_valid_selection);
}

/// Rebuilds the prompt list from the current in-memory prompt vector.
fn refresh_prompt_list(
    list: &gtk::ListBox,
    prompts: &[ReportPrompt],
    prompt_validation: &std::collections::HashMap<String, PromptValidationStatus>,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }

    if prompts.is_empty() {
        let empty_label = gtk::Label::new(Some("No prompts have been defined for this report."));
        empty_label.set_margin_top(18);
        empty_label.set_margin_bottom(18);
        empty_label.set_margin_start(18);
        empty_label.set_margin_end(18);
        empty_label.set_xalign(0.0);
        empty_label.add_css_class("dim-label");
        list.append(&empty_label);
        return;
    }

    for prompt in prompts {
        let is_invalid = prompt_validation
            .get(&prompt.variable_name)
            .is_some_and(|status| !status.is_valid());
        list.append(&build_prompt_row(prompt, is_invalid));
    }
}

/// Rebuilds the detail pane for the currently selected prompt.
fn refresh_detail_area(detail_area: &gtk::Box, selected_prompt: Option<&ReportPrompt>) {
    while let Some(child) = detail_area.first_child() {
        detail_area.remove(&child);
    }

    if let Some(prompt) = selected_prompt {
        detail_area.append(&build_detail_label("Variable Name", &prompt.variable_name));
        detail_area.append(&build_detail_label("Type", prompt.data_type.label()));
        detail_area.append(&build_detail_label(
            "Prompt Message",
            &prompt.prompt_message,
        ));
        detail_area.append(&build_detail_label(
            "Help Text",
            prompt.help_text.as_deref().unwrap_or(""),
        ));
        append_data_type_details(detail_area, prompt);
    } else {
        let empty = gtk::Label::new(Some("Select a prompt to view its details."));
        empty.set_xalign(0.0);
        empty.add_css_class("dim-label");
        detail_area.append(&empty);
    }
}

/// Appends detail rows that depend on the prompt's selected data type.
fn append_data_type_details(detail_area: &gtk::Box, prompt: &ReportPrompt) {
    match &prompt.data_type {
        PromptDataType::String(config) => {
            detail_area.append(&build_detail_label(
                "Default Value",
                config.default_value.as_deref().unwrap_or(""),
            ));
            detail_area.append(&build_detail_label(
                "Min Length",
                &config
                    .min_length
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| String::from("No minimum length required")),
            ));
            detail_area.append(&build_detail_label(
                "Max Length",
                &config
                    .max_length
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| String::from("No maximum length set")),
            ));
        }
        PromptDataType::Number(config) => {
            detail_area.append(&build_detail_label(
                "Default Value",
                config.default_value.as_deref().unwrap_or(""),
            ));
            detail_area.append(&build_detail_label(
                "Min Value",
                config
                    .min_value
                    .as_deref()
                    .unwrap_or("No minimum value required"),
            ));
            detail_area.append(&build_detail_label(
                "Max Value",
                config
                    .max_value
                    .as_deref()
                    .unwrap_or("No maximum value set"),
            ));
        }
        PromptDataType::Date(config) => {
            detail_area.append(&build_detail_label("Default Date Type", config.default_kind.label()));
            if config.default_kind.uses_typed_value() {
                detail_area.append(&build_detail_label("Default Value", config.default_value.as_deref().unwrap_or("")));
            }
            detail_area.append(&build_detail_label("Date Format", &config.date_format));
            append_language(&detail_area, &config.date_format, config.language.as_deref());
        }
        PromptDataType::Time(config) => {
            detail_area.append(&build_detail_label("Default Time Type", config.default_kind.label()));
            if config.default_kind.uses_typed_value() {
                detail_area.append(&build_detail_label("Default Value", config.default_value.as_deref().unwrap_or("")));
            }
            detail_area.append(&build_detail_label("Time Format", &config.time_format));
            append_language(&detail_area, &config.time_format, config.language.as_deref());
        }
        PromptDataType::DateTime(config) => {
            detail_area.append(&build_detail_label("Default Date Type", config.date_default_kind.label()));
            if config.date_default_kind.uses_typed_value() {
                detail_area.append(&build_detail_label("Default Date", config.default_date.as_deref().unwrap_or("")));
            }
            detail_area.append(&build_detail_label("Default Time Type", config.time_default_kind.label()));
            if config.time_default_kind.uses_typed_value() {
                detail_area.append(&build_detail_label("Default Time", config.default_time.as_deref().unwrap_or("")));
            }
            detail_area.append(&build_detail_label("Date-Time Format", &config.date_time_format));
            append_language(&detail_area, &config.date_time_format, config.language.as_deref());
        }
        PromptDataType::PredefinedValues(config) => {
            detail_area.append(&build_detail_label(
                "Default Value",
                config.values.first().map(String::as_str).unwrap_or(""),
            ));
            detail_area.append(&build_detail_label(
                "Value Count",
                &config.values.len().to_string(),
            ));
        }
    }
}

/// Shows a confirmation dialog before deleting a prompt.
fn show_delete_prompt_confirmation_dialog(
    parent: &gtk::Window,
    prompt_name: &str,
    on_confirm: impl Fn() + 'static,
) {
    let dialog = build_delete_prompt_confirmation_dialog(prompt_name, on_confirm);
    dialog.window.set_transient_for(Some(parent));
    dialog.window.present();
}

/// Builds an irreversible deletion warning for one prompt.
fn build_delete_prompt_confirmation_dialog(
    prompt_name: &str,
    on_confirm: impl Fn() + 'static,
) -> ConfirmationDialog {
    build_delete_dialog("prompt", prompt_name, on_confirm)
}

/// Builds one prompt row for the prompt list.
fn build_prompt_row(prompt: &ReportPrompt, is_invalid: bool) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    if is_invalid {
        row.add_css_class("prompt-row-invalid");
    }
    let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(10);
    content.set_margin_end(10);

    let name = gtk::Label::new(Some(&prompt.variable_name));
    name.set_xalign(0.0);
    name.add_css_class("heading");
    let title = gtk::Label::new(Some(&prompt.prompt_message));
    title.set_xalign(0.0);
    title.add_css_class("dim-label");

    content.append(&name);
    content.append(&title);
    row.set_child(Some(&content));
    row
}

/// Shows the language of a date or time format, if the format needs one.
fn append_language(detail_area: &gtk::Box, format: &str, language: Option<&str>) {
    use crate::formatting::{languages, moment::MomentPattern};
    if MomentPattern::parse(format).is_ok_and(|pattern| pattern.needs_language()) {
        let name = match language {
            None => String::from("System"),
            Some(code) => languages::find(code).map_or_else(|| code.to_string(), |language| language.english.clone()),
        };
        detail_area.append(&build_detail_label("Language", &name));
    }
}

/// Builds one label/value row in the detail pane.
fn build_detail_label(label: &str, value: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let label_widget = gtk::Label::new(Some(label));
    label_widget.set_xalign(0.0);
    label_widget.set_width_chars(12);
    label_widget.add_css_class("dim-label");
    let value_widget = gtk::Label::new(Some(value));
    value_widget.set_xalign(0.0);
    value_widget.set_hexpand(true);
    value_widget.set_wrap(true);
    row.append(&label_widget);
    row.append(&value_widget);
    row
}

/// Builds an icon-only toolbar button using the current GTK icon theme.
fn build_flat_icon_button(icon_name: &str, tooltip: &str) -> gtk::Button {
    let icon = gtk::Image::from_icon_name(icon_name);
    let button = gtk::Button::new();
    button.set_child(Some(&icon));
    button.set_tooltip_text(Some(tooltip));
    button.add_css_class("flat");
    button
}

/// Installs prompt manager styles for invalid prompt rows.
fn install_manage_prompts_css(display: &gtk::gdk::Display) {
    thread_local! {
        static INSTALLED: Cell<bool> = const { Cell::new(false) };
    }
    // The panel is built every time the report dialog opens; the styles only need adding once.
    if INSTALLED.with(|installed| installed.replace(true)) {
        return;
    }
    let provider = gtk::CssProvider::new();
    provider.load_from_data(
        "
        row.prompt-row-invalid {
            background-image: none;
            background-color: #fff0f3;
        }
        ",
    );
    gtk::style_context_add_provider_for_display(
        display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

#[cfg(test)]
mod tests {
    use adw::prelude::*;
    use super::build_delete_prompt_confirmation_dialog;
    use relm4::gtk;
    use relm4::gtk::glib;
    use relm4::gtk::prelude::*;

    /// Checks that names containing markup characters stay literal and that the irreversible
    /// warning is present. Delete must invoke its callback; dismissing must leave data intact.
    #[gtk::test]
    fn delete_confirmation_uses_standard_alert_and_requires_confirmation() {
        adw::init().unwrap();
        use std::cell::Cell;
        use std::rc::Rc;
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        let callback = move || count.set(count.get() + 1);
        let dialog = build_delete_prompt_confirmation_dialog("A < B & C", callback);
        assert_eq!(dialog.window.title().as_deref(), Some("Delete prompt A < B & C?"));
        assert_eq!(dialog.alert.heading().as_deref(), Some("Delete prompt A < B & C?"));
        assert!(!dialog.alert.is_heading_use_markup());
        assert_eq!(dialog.alert.body(), "This action cannot be undone.");
        assert_eq!(dialog.alert.default_response().as_deref(), Some("cancel"));
        assert_eq!(dialog.alert.response_appearance("accept"), adw::ResponseAppearance::Destructive);
        let delete = crate::ui::confirmation_dialog::response_button(&dialog.window, "Delete");

        // Merely opening the warning must never delete anything.
        dialog.window.present();
        assert_eq!(calls.get(), 0);
        delete.emit_clicked();
        assert_eq!(calls.get(), 1);
        assert!(!dialog.window.is_visible());

        // Closing the dialog without pressing Delete is a cancellation.
        let count = calls.clone();
        let callback = move || count.set(count.get() + 1);
        let dialog = build_delete_prompt_confirmation_dialog("A < B & C", callback);
        dialog.window.present();
        dialog.window.close();
        glib::MainContext::default().iteration(false);
        assert_eq!(calls.get(), 1);
        assert!(!dialog.window.is_visible());
    }

    /// One click only selects a prompt. Activating its row, which a double click does, opens it for editing.
    #[gtk::test]
    fn a_double_click_edits_the_prompt() {
        use crate::state::{PromptDataType, PromptStringConfig, ReportPrompt};
        use crate::ui::date_picker::tests::descendants;
        let prompt = |name: &str| ReportPrompt {
            variable_name: name.into(),
            prompt_message: name.into(),
            help_text: None,
            data_type: PromptDataType::String(PromptStringConfig::default()),
        };
        let window = gtk::Window::new();
        let panel = super::build_prompt_manager_panel(&window, vec![prompt("first"), prompt("second")], Default::default(), |_| {});
        window.set_child(Some(&panel.root));
        window.present();
        let editors = || -> Vec<gtk::Window> {
            let windows = gtk::Window::list_toplevels().into_iter().filter_map(|widget| widget.downcast::<gtk::Window>().ok());
            windows.filter(|editor| editor.transient_for().as_ref() == Some(&window)).collect()
        };
        let list = descendants::<gtk::ListBox>(panel.root.upcast_ref()).remove(0);
        assert!(!list.activates_on_single_click());
        let row = list.row_at_index(1).unwrap();
        list.select_row(Some(&row));
        assert!(editors().is_empty());
        list.emit_by_name::<()>("row-activated", &[&row]);
        let editor = editors().remove(0);
        assert_eq!(editor.title().as_deref(), Some("Edit Prompt"));
        assert_eq!(descendants::<gtk::Entry>(editor.upcast_ref()).remove(0).text(), "second");
        editor.destroy();
        window.destroy();
    }
}
