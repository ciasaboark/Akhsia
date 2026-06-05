use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::app_settings::TableTextStylePreference;
use crate::ui::workspace::page_layout::editor::inspector::field_label;
use crate::ui::workspace::page_layout::editor::selection::SelectionPropertyStateV1;
use crate::state::TextAlignmentV1;
use crate::ui::workspace::page_layout::common::color::parse_hex_color;
use crate::ui::workspace::page_layout::editor::widgets::query_table::child::{
    update_query_table_child_styles, QueryTableChildSelectionV1,
};
use crate::ui::workspace::page_layout::editor::PageEditorEdit;
use crate::state::{EditHistory, PageObjectV1};

/// Builds the outer style-control block used by the query-table inspector.
pub(crate) fn append_query_table_style_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    selection: QueryTableChildSelectionV1,
    font_family_state: SelectionPropertyStateV1<String>,
    font_size_state: SelectionPropertyStateV1<f64>,
    bold_state: SelectionPropertyStateV1<bool>,
    italic_state: SelectionPropertyStateV1<bool>,
    underline_state: SelectionPropertyStateV1<bool>,
    font_color_state: SelectionPropertyStateV1<String>,
    background_color_state: SelectionPropertyStateV1<String>,
    alignment_state: SelectionPropertyStateV1<TextAlignmentV1>,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Font Family"));
    let font_family_objects = objects.clone();
    let font_family_history = history.clone();
    let font_family_history_changed = history_changed.clone();
    let font_family_objects_changed = objects_changed.clone();
    let font_family_object_id = object_id.clone();
    let font_family_selection = selection.clone();
    let font_family_canvas = canvas.clone();
    root.append(&build_query_table_text_entry(
        font_family_state,
        "varies",
        move |value| {
            update_query_table_child_styles(
                &font_family_objects,
                &font_family_history,
                &font_family_history_changed,
                &font_family_objects_changed,
                &font_family_object_id,
                &font_family_selection,
                move |style| {
                    let trimmed = value.trim();
                    style.style.font_family = if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    };
                },
            );
            font_family_canvas.queue_draw();
        },
    ));

    root.append(&field_label("Font Size"));
    let font_size_objects = objects.clone();
    let font_size_history = history.clone();
    let font_size_history_changed = history_changed.clone();
    let font_size_objects_changed = objects_changed.clone();
    let font_size_object_id = object_id.clone();
    let font_size_selection = selection.clone();
    let font_size_canvas = canvas.clone();
    root.append(&build_query_table_float_entry(
        font_size_state,
        "varies",
        move |value| {
            update_query_table_child_styles(
                &font_size_objects,
                &font_size_history,
                &font_size_history_changed,
                &font_size_objects_changed,
                &font_size_object_id,
                &font_size_selection,
                move |style| {
                    style.style.size_pt = if value > 0.0 { Some(value) } else { None };
                },
            );
            font_size_canvas.queue_draw();
        },
    ));

    root.append(&field_label("Style"));
    let style_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let bold = gtk::CheckButton::with_label("B");
    let italic = gtk::CheckButton::with_label("I");
    let underline = gtk::CheckButton::with_label("U");
    let bold_is_mixed = bold_state.is_mixed();
    match &bold_state {
        SelectionPropertyStateV1::Exact(value) => bold.set_active(*value),
        SelectionPropertyStateV1::Mixed if bold_is_mixed => {
            bold.set_inconsistent(true)
        }
        _ => bold.set_sensitive(false),
    }
    let italic_is_mixed = italic_state.is_mixed();
    match &italic_state {
        SelectionPropertyStateV1::Exact(value) => italic.set_active(*value),
        SelectionPropertyStateV1::Mixed if italic_is_mixed => {
            italic.set_inconsistent(true)
        }
        _ => italic.set_sensitive(false),
    }
    let underline_is_mixed = underline_state.is_mixed();
    match &underline_state {
        SelectionPropertyStateV1::Exact(value) => underline.set_active(*value),
        SelectionPropertyStateV1::Mixed if underline_is_mixed => {
            underline.set_inconsistent(true)
        }
        _ => underline.set_sensitive(false),
    }
    connect_query_table_style_toggle(
        &bold,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        selection.clone(),
        canvas.clone(),
        |style, value| style.style.bold = value,
    );
    connect_query_table_style_toggle(
        &italic,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        selection.clone(),
        canvas.clone(),
        |style, value| style.style.italic = value,
    );
    connect_query_table_style_toggle(
        &underline,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        selection.clone(),
        canvas.clone(),
        |style, value| style.style.underline = value,
    );
    style_row.append(&bold);
    style_row.append(&italic);
    style_row.append(&underline);
    root.append(&style_row);

    root.append(&field_label("Font Color"));
    let font_color_objects = objects.clone();
    let font_color_history = history.clone();
    let font_color_history_changed = history_changed.clone();
    let font_color_objects_changed = objects_changed.clone();
    let font_color_object_id = object_id.clone();
    let font_color_selection = selection.clone();
    let font_color_canvas = canvas.clone();
    root.append(&build_query_table_color_entry(
        font_color_state,
        "varies",
        move |value| {
            update_query_table_child_styles(
                &font_color_objects,
                &font_color_history,
                &font_color_history_changed,
                &font_color_objects_changed,
                &font_color_object_id,
                &font_color_selection,
                move |style| {
                    style.style.text_color = value.clone();
                },
            );
            font_color_canvas.queue_draw();
        },
    ));

    root.append(&field_label("Background Color"));
    let background_color_objects = objects.clone();
    let background_color_history = history.clone();
    let background_color_history_changed = history_changed.clone();
    let background_color_objects_changed = objects_changed.clone();
    let background_color_object_id = object_id.clone();
    let background_color_selection = selection.clone();
    let background_color_canvas = canvas.clone();
    root.append(&build_query_table_color_entry(
        background_color_state,
        "varies",
        move |value| {
            update_query_table_child_styles(
                &background_color_objects,
                &background_color_history,
                &background_color_history_changed,
                &background_color_objects_changed,
                &background_color_object_id,
                &background_color_selection,
                move |style| {
                    style.style.background_color = value.clone();
                },
            );
            background_color_canvas.queue_draw();
        },
    ));

    root.append(&field_label("Alignment"));
    root.append(&build_query_table_alignment_controls(
        objects,
        history,
        history_changed,
        objects_changed,
        object_id,
        selection,
        alignment_state,
        canvas,
    ));
}

/// Builds one text entry for a nested query-table child property.
fn build_query_table_text_entry(
    state: SelectionPropertyStateV1<String>,
    mixed_placeholder: &'static str,
    on_changed: impl Fn(String) + Clone + 'static,
) -> gtk::Entry {
    let entry = gtk::Entry::new();
    match state {
        SelectionPropertyStateV1::Exact(value) => entry.set_text(&value),
        SelectionPropertyStateV1::Mixed => {
            entry.set_placeholder_text(Some(mixed_placeholder))
        }
        SelectionPropertyStateV1::Unsupported => {
            entry.set_placeholder_text(Some("unsupported"));
            entry.set_sensitive(false);
        }
    }
    entry.connect_changed(move |entry| {
        on_changed(entry.text().to_string());
    });
    entry
}

/// Builds one numeric entry for a nested query-table child property.
fn build_query_table_float_entry(
    state: SelectionPropertyStateV1<f64>,
    mixed_placeholder: &'static str,
    on_changed: impl Fn(f64) + Clone + 'static,
) -> gtk::Entry {
    let entry = gtk::Entry::new();
    match state {
        SelectionPropertyStateV1::Exact(value) if value > 0.0 => {
            entry.set_text(&format!("{value:.2}"));
        }
        SelectionPropertyStateV1::Exact(_) => {}
        SelectionPropertyStateV1::Mixed => {
            entry.set_placeholder_text(Some(mixed_placeholder))
        }
        SelectionPropertyStateV1::Unsupported => {
            entry.set_placeholder_text(Some("unsupported"));
            entry.set_sensitive(false);
        }
    }
    entry.connect_changed(move |entry| {
        let text = entry.text();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            on_changed(0.0);
            return;
        }
        let Ok(value) = trimmed.parse::<f64>() else {
            return;
        };
        on_changed(value);
    });
    entry
}

/// Builds one color entry for a nested query-table child property.
fn build_query_table_color_entry(
    state: SelectionPropertyStateV1<String>,
    mixed_placeholder: &'static str,
    on_changed: impl Fn(String) + Clone + 'static,
) -> gtk::Entry {
    let entry = gtk::Entry::new();
    match state {
        SelectionPropertyStateV1::Exact(value) => entry.set_text(&value),
        SelectionPropertyStateV1::Mixed => {
            entry.set_placeholder_text(Some(mixed_placeholder))
        }
        SelectionPropertyStateV1::Unsupported => {
            entry.set_placeholder_text(Some("unsupported"));
            entry.set_sensitive(false);
        }
    }
    entry.connect_changed(move |entry| {
        let value = entry.text().to_string();
        if parse_hex_color(&value).is_none() {
            return;
        }
        on_changed(value);
    });
    entry
}

/// Builds mutually exclusive alignment controls for nested query-table styling.
fn build_query_table_alignment_controls(
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    selection: QueryTableChildSelectionV1,
    selected_alignment: SelectionPropertyStateV1<TextAlignmentV1>,
    canvas: gtk::DrawingArea,
) -> gtk::Box {
    let align_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let alignment_value = selected_alignment.exact_value().copied();
    if selected_alignment.is_mixed() {
        let label = gtk::Label::new(Some("varies"));
        label.add_css_class("dim-label");
        align_row.append(&label);
    }
    let buttons = Rc::new(vec![
        alignment_button(
            "format-justify-left-symbolic",
            "Align left",
            alignment_value == Some(TextAlignmentV1::Left),
        ),
        alignment_button(
            "format-justify-center-symbolic",
            "Align center",
            alignment_value == Some(TextAlignmentV1::Center),
        ),
        alignment_button(
            "format-justify-right-symbolic",
            "Align right",
            alignment_value == Some(TextAlignmentV1::Right),
        ),
    ]);

    for (index, alignment) in [
        TextAlignmentV1::Left,
        TextAlignmentV1::Center,
        TextAlignmentV1::Right,
    ]
    .into_iter()
    .enumerate()
    {
        let button = buttons[index].clone();
        let buttons_for_click = buttons.clone();
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let selection = selection.clone();
        let canvas = canvas.clone();
        button.connect_clicked(move |_| {
            for (button_index, button) in buttons_for_click.iter().enumerate() {
                button.set_active(button_index == index);
            }
            update_query_table_child_styles(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                &selection,
                move |style| {
                    style.style.alignment = alignment;
                },
            );
            canvas.queue_draw();
        });
        align_row.append(&button);
    }

    align_row
}

/// Builds a checkbutton aligned with the style toggles used by the query-table inspector.
fn alignment_button(icon_name: &str, tooltip: &str, active: bool) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.set_tooltip_text(Some(tooltip));
    button.set_active(active);
    button.set_child(Some(&gtk::Image::from_icon_name(icon_name)));
    button
}

/// Connects a boolean toggle to every selected query-table child style.
fn connect_query_table_style_toggle<F>(
    button: &gtk::CheckButton,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    selection: QueryTableChildSelectionV1,
    canvas: gtk::DrawingArea,
    apply: F,
) where
    F: Fn(&mut TableTextStylePreference, bool) + Clone + 'static,
{
    button.connect_toggled(move |button| {
        let active = button.is_active();
        update_query_table_child_styles(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            &selection,
            {
                let apply = apply.clone();
                move |style| apply(style, active)
            },
        );
        canvas.queue_draw();
    });
}
