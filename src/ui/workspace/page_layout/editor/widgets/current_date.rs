//! Current-date widget inspector controls and edit helpers.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{
    CurrentDateObjectV1, EditHistory, LengthV1, PageFrameV1, PageObjectKindV1, PageObjectV1,
    StrokeV1, TextAlignmentV1, TextStyleV1,
};

use crate::ui::workspace::page_layout::common::color::{
    hex_from_rgba, parse_hex_color, rgba_from_hex,
};
use crate::ui::workspace::page_layout::common::geometry::length_to_points;
use crate::ui::workspace::page_layout::editor::geometry_controls;
use crate::ui::workspace::page_layout::editor::inspector::{
    build_delete_object_button, pinned_footer, field_label,
};
use crate::ui::workspace::page_layout::editor::interaction::update_object_frame_from_inspector;
use crate::ui::workspace::page_layout::editor::selection::SelectionState;
use crate::ui::workspace::page_layout::editor::widgets::text::date_format_is_valid;
use crate::ui::workspace::page_layout::editor::{
    EditorViewportState, MIN_OBJECT_SIZE_PT, PageEditorEdit, record_page_editor_edit,
};

/// Builds the inspector controls for a current-date page object.
pub(crate) fn build_current_date_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    current_date: CurrentDateObjectV1,
    canvas: gtk::DrawingArea,
) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(14);
    root.set_margin_end(14);
    scroller.set_child(Some(&root));

    let title = gtk::Label::new(Some("Current Date"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    root.append(&title);

    let geometry_object_id = object_id.clone();
    let geometry_objects = objects.clone();
    let geometry_history = history.clone();
    let geometry_history_changed = history_changed.clone();
    let geometry_objects_changed = objects_changed.clone();
    let geometry_canvas = canvas.clone();
    let alignment = geometry_controls::build(
        &object_frame,
        MIN_OBJECT_SIZE_PT,
        move |frame| {
            update_object_frame_from_inspector(
                &geometry_objects,
                &geometry_history,
                &geometry_history_changed,
                &geometry_objects_changed,
                &geometry_object_id,
                frame,
            );
            geometry_canvas.queue_draw();
        },
    );

    append_current_date_format_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        current_date.format.clone(),
        canvas.clone(),
    );
    append_current_date_font_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        &current_date.style,
        canvas.clone(),
    );
    append_current_date_color_button_row(
        &root,
        "Font Color",
        &current_date.style.color,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| frame.style.color = value,
    );
    root.append(&alignment);
    append_current_date_optional_color_button_row(
        &root,
        "Background Color",
        current_date.background_color.as_deref().unwrap_or(""),
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| frame.background_color = value,
    );
    append_current_date_border_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id,
        current_date.border,
        canvas.clone(),
    );

    content.append(&scroller);
    let footer = pinned_footer();
    footer.append(&build_delete_object_button(
        state,
        objects,
        selection_state,
        history,
        history_changed,
        objects_changed,
        host.clone(),
        canvas,
    ));
    content.append(&footer);
    host.append(&content);
}

/// Appends date format controls for current-date objects.
fn append_current_date_format_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    format: Option<String>,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Date Format"));
    let entry = gtk::Entry::new();
    entry.set_text(format.as_deref().unwrap_or("%Y-%m-%d %H:%M"));
    let error = gtk::Label::new(None);
    error.set_xalign(0.0);
    error.add_css_class("page-layout-validation-error");
    let error_for_change = error.clone();
    entry.connect_changed(move |entry| {
        let format = entry.text().to_string();
        if !date_format_is_valid(&format) {
            error_for_change.set_text("Invalid date format");
            return;
        }

        error_for_change.set_text("");
        update_current_date_object(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                frame.format = Some(format.clone());
            },
        );
        canvas.queue_draw();
    });
    root.append(&entry);
    root.append(&error);
}

/// Appends font controls for current-date objects.
fn append_current_date_font_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    style: &TextStyleV1,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Font"));
    let font = gtk::ComboBoxText::new();
    for font_name in ["Sans", "Serif", "Monospace"] {
        font.append(Some(font_name), font_name);
    }
    font.set_active_id(Some(&style.font_family));
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        font.connect_changed(move |font| {
            if let Some(font_family) = font.active_id() {
                update_current_date_object(
                    &objects,
                    &history,
                    &history_changed,
                    &objects_changed,
                    &object_id,
                    |frame| {
                        frame.style.font_family = font_family.to_string();
                    },
                );
                canvas.queue_draw();
            }
        });
    }
    root.append(&font);

    root.append(&field_label("Size"));
    let size = gtk::SpinButton::with_range(1.0, 144.0, 1.0);
    size.set_value(length_to_points(style.font_size));
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        size.connect_value_changed(move |size| {
            update_current_date_object(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.style.font_size = LengthV1::points(size.value());
                },
            );
            canvas.queue_draw();
        });
    }
    root.append(&size);

    let style_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let bold = gtk::ToggleButton::with_label("B");
    bold.set_active(style.bold);
    let italic = gtk::ToggleButton::with_label("I");
    italic.set_active(style.italic);
    let underline = gtk::ToggleButton::with_label("U");
    underline.set_active(style.underline);
    connect_current_date_style_toggle(
        &bold,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| {
            frame.style.bold = value;
        },
    );
    connect_current_date_style_toggle(
        &italic,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| {
            frame.style.italic = value;
        },
    );
    connect_current_date_style_toggle(
        &underline,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| {
            frame.style.underline = value;
        },
    );
    style_row.append(&bold);
    style_row.append(&italic);
    style_row.append(&underline);
    root.append(&field_label("Style"));
    root.append(&style_row);

    root.append(&field_label("Alignment"));
    let align_row = build_current_date_alignment_controls(
        objects,
        history,
        history_changed,
        objects_changed,
        object_id,
        style.alignment,
        canvas,
    );
    root.append(&align_row);
}

/// Appends a required color swatch row for current-date objects.
fn append_current_date_color_button_row<F>(
    root: &gtk::Box,
    label: &str,
    value: &str,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    apply: F,
) where
    F: Fn(&mut CurrentDateObjectV1, String) + 'static,
{
    let row = inspector_setting_row(label);
    let button = crate::ui::workspace::page_layout::common::color::new_color_button(false);
    button.set_rgba(&rgba_from_hex(value));
    button.connect_rgba_notify(move |button| {
        let value = hex_from_rgba(&button.rgba());
        update_current_date_object(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| apply(frame, value.clone()),
        );
        canvas.queue_draw();
    });
    row.append(&button);
    root.append(&row);
}

/// Appends an optional color swatch row for current-date objects.
fn append_current_date_optional_color_button_row<F>(
    root: &gtk::Box,
    label: &str,
    value: &str,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    apply: F,
) where
    F: Fn(&mut CurrentDateObjectV1, Option<String>) + 'static,
{
    let row = inspector_setting_row(label);
    let button = crate::ui::workspace::page_layout::common::color::new_color_button(false);
    let initial_color = if value.trim().is_empty() {
        "#ffffff"
    } else {
        value
    };
    button.set_rgba(&rgba_from_hex(initial_color));
    button.connect_rgba_notify(move |button| {
        let value = hex_from_rgba(&button.rgba());
        update_current_date_object(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| apply(frame, Some(value.clone())),
        );
        canvas.queue_draw();
    });
    row.append(&button);
    root.append(&row);
}

/// Appends controls for toggling and styling a current-date border.
fn append_current_date_border_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    border: Option<StrokeV1>,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Border"));
    let enabled = gtk::CheckButton::with_label("Show border");
    enabled.set_active(border.is_some());
    let color = gtk::Entry::new();
    color.set_text(
        border
            .as_ref()
            .map(|border| border.color.as_str())
            .unwrap_or("#000000"),
    );
    let width = gtk::SpinButton::with_range(0.5, 12.0, 0.5);
    width.set_value(
        border
            .as_ref()
            .map(|border| length_to_points(border.width))
            .unwrap_or(1.0),
    );
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        let color = color.clone();
        let width = width.clone();
        enabled.connect_toggled(move |enabled| {
            update_current_date_object(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.border = if enabled.is_active() {
                        let mut border = StrokeV1::default();
                        border.color = color.text().to_string();
                        border.width = LengthV1::points(width.value());
                        Some(border)
                    } else {
                        None
                    };
                },
            );
            canvas.queue_draw();
        });
    }
    connect_current_date_border_change(
        &color,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        width.clone(),
    );
    connect_current_date_border_width_change(
        &width,
        objects,
        history,
        history_changed,
        objects_changed,
        object_id,
        canvas,
        color.clone(),
    );
    root.append(&enabled);
    root.append(&color);
    root.append(&width);
}

/// Connects a style toggle to one boolean current-date style field.
fn connect_current_date_style_toggle<F>(
    button: &gtk::ToggleButton,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    apply: F,
) where
    F: Fn(&mut CurrentDateObjectV1, bool) + 'static,
{
    button.connect_toggled(move |button| {
        update_current_date_object(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| apply(frame, button.is_active()),
        );
        canvas.queue_draw();
    });
}

/// Connects the border color entry to the selected current-date border.
fn connect_current_date_border_change(
    entry: &gtk::Entry,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    width: gtk::SpinButton,
) {
    entry.connect_changed(move |entry| {
        let value = entry.text().to_string();
        if parse_hex_color(&value).is_none() {
            return;
        }
        update_current_date_object(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                let border = frame.border.get_or_insert_with(StrokeV1::default);
                border.color = value.clone();
                border.width = LengthV1::points(width.value());
            },
        );
        canvas.queue_draw();
    });
}

/// Connects the border width control to the selected current-date border.
fn connect_current_date_border_width_change(
    width: &gtk::SpinButton,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    color: gtk::Entry,
) {
    width.connect_value_changed(move |width| {
        update_current_date_object(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                let border = frame.border.get_or_insert_with(StrokeV1::default);
                border.width = LengthV1::points(width.value());
                if parse_hex_color(color.text().as_str()).is_some() {
                    border.color = color.text().to_string();
                }
            },
        );
        canvas.queue_draw();
    });
}

/// Updates one selected current-date object and records a reversible edit.
pub(crate) fn update_current_date_object<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut CurrentDateObjectV1),
{
    let edit = update_current_date_object_without_recording(objects, object_id, update);
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateCurrentDate {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
}

/// Updates one selected current-date object and returns the before/after snapshots if it changed.
fn update_current_date_object_without_recording<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    update: F,
) -> Option<(String, CurrentDateObjectV1, CurrentDateObjectV1)>
where
    F: FnOnce(&mut CurrentDateObjectV1),
{
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return None;
    };
    let page_id = object.page_id.clone();
    if let PageObjectKindV1::CurrentDate(current_date) = &mut object.kind {
        let before = current_date.clone();
        update(current_date);
        if before != *current_date {
            return Some((page_id, before, current_date.clone()));
        }
    }
    None
}

/// Builds mutually-exclusive icon buttons for current-date alignment.
fn build_current_date_alignment_controls(
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    selected_alignment: TextAlignmentV1,
    canvas: gtk::DrawingArea,
) -> gtk::Box {
    let align_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let buttons = Rc::new(vec![
        alignment_button(
            "format-justify-left-symbolic",
            "Align left",
            selected_alignment == TextAlignmentV1::Left,
        ),
        alignment_button(
            "format-justify-center-symbolic",
            "Align center",
            selected_alignment == TextAlignmentV1::Center,
        ),
        alignment_button(
            "format-justify-right-symbolic",
            "Align right",
            selected_alignment == TextAlignmentV1::Right,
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
        let canvas = canvas.clone();
        button.connect_clicked(move |_| {
            for (button_index, button) in buttons_for_click.iter().enumerate() {
                button.set_active(button_index == index);
            }
            update_current_date_object(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.style.alignment = alignment;
                },
            );
            canvas.queue_draw();
        });
        align_row.append(&button);
    }

    align_row
}

/// Builds one icon-only text alignment button.
fn alignment_button(icon_name: &str, tooltip: &str, active: bool) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.set_child(Some(&gtk::Image::from_icon_name(icon_name)));
    button.set_tooltip_text(Some(tooltip));
    button.set_active(active);
    button
}

/// Builds one inspector row with a label and control area.
fn inspector_setting_row(label: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let label = field_label(label);
    label.set_hexpand(true);
    row.append(&label);
    row
}

/// Replaces the current-date payload for one object when it is still a current-date widget.
pub(crate) fn set_current_date_snapshot(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    current_date: CurrentDateObjectV1,
) {
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return;
    };
    if let PageObjectKindV1::CurrentDate(saved_current_date) = &mut object.kind {
        *saved_current_date = current_date;
    }
}
