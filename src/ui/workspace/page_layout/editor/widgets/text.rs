use crate::state::{
    EditHistory, LengthV1, PageFrameV1, PageObjectKindV1, PageObjectV1, StrokeV1,
    TextAlignmentV1, TextFrameObjectV1, TextRunV1, TextStyleV1,
};
use relm4::gtk;
use relm4::gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::ui::workspace::page_layout::common::color::{
    hex_from_rgba, parse_hex_color, rgba_from_hex,
};
use crate::ui::workspace::page_layout::common::geometry::length_to_points;
use crate::ui::workspace::page_layout::editor::geometry_controls;
use crate::ui::workspace::page_layout::editor::inspector::{
    build_delete_object_button, field_label,
};
use crate::ui::workspace::page_layout::editor::interaction::update_object_frame_from_inspector;
use crate::ui::workspace::page_layout::editor::{
    record_page_editor_edit, EditorViewportState, MIN_OBJECT_SIZE_PT, PageEditorEdit,
};
use crate::ui::workspace::page_layout::editor::selection::SelectionStateV1;

/// Applies one text-frame update and returns the before/after snapshots when the value changed.
///
/// This stays separate from the undo/redo plumbing so the editor can reuse the same mutation
/// path for both direct UI changes and future text-frame tools.
pub(crate) fn update_text_frame_without_recording<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    update: F,
) -> Option<(String, TextFrameObjectV1, TextFrameObjectV1)>
where
    F: FnOnce(&mut TextFrameObjectV1),
{
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return None;
    };
    let page_id = object.page_id.clone();
    if let PageObjectKindV1::TextFrame(text_frame) = &mut object.kind {
        let before = text_frame.clone();
        update(text_frame);
        if before != *text_frame {
            return Some((page_id, before, text_frame.clone()));
        }
    }
    None
}

/// Replaces the text-frame payload for one object when it is still a text frame.
pub(crate) fn set_text_frame_snapshot(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    text_frame: TextFrameObjectV1,
) {
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return;
    };
    if let PageObjectKindV1::TextFrame(saved_text_frame) = &mut object.kind {
        *saved_text_frame = text_frame;
    }
}

/// Returns the stored date format for a generated-date text frame.
///
/// The editor uses this to keep the inline preview aligned with the format that will be saved
/// into the report object.
pub(crate) fn generated_date_format(text_frame: &TextFrameObjectV1) -> Option<String> {
    text_frame.runs.iter().find_map(|run| match run {
        TextRunV1::GeneratedDate { format } => Some(
            format
                .clone()
                .unwrap_or_else(|| "%Y-%m-%d %H:%M".to_string()),
        ),
        _ => None,
    })
}

/// Returns the editable text for a text frame, flattening generated runs to their visible labels.
///
/// This gives the editor a deterministic text field even when the underlying widget contains
/// non-literal runs.
pub(crate) fn editable_text_value(text_frame: &TextFrameObjectV1) -> String {
    text_frame
        .runs
        .iter()
        .map(|run| match run {
            TextRunV1::Literal { value } => value.clone(),
            TextRunV1::ReportTitle => "Report Title".to_string(),
            TextRunV1::GeneratedDate { .. } => "Generated Date".to_string(),
            TextRunV1::PageNumber => "Page Number".to_string(),
        })
        .collect()
}

/// Validates a generated-date format before saving it into the page object.
///
/// The helper intentionally leans on GTK's local date-time formatting support so the editor uses
/// the same validation path that the runtime renderer already expects.
pub(crate) fn date_format_is_valid(format: &str) -> bool {
    gtk::glib::DateTime::now_local()
        .and_then(|date_time| date_time.format(format))
        .is_ok()
}

/// Builds the inspector controls for a text frame object.
pub(crate) fn build_text_frame_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionStateV1>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    text_frame: TextFrameObjectV1,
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

    let title = gtk::Label::new(Some("Text Frame"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    root.append(&title);

    let geometry_object_id = object_id.clone();
    let geometry_objects = objects.clone();
    let geometry_history = history.clone();
    let geometry_history_changed = history_changed.clone();
    let geometry_objects_changed = objects_changed.clone();
    let geometry_canvas = canvas.clone();
    root.append(&geometry_controls::build(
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
    ));

    if let Some(format) = generated_date_format(&text_frame) {
        append_date_format_controls(
            &root,
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            format,
            canvas.clone(),
        );
    } else {
        append_literal_text_controls(
            &root,
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            &text_frame,
            canvas.clone(),
        );
    }

    append_font_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        &text_frame.style,
        canvas.clone(),
    );
    append_color_button_row(
        &root,
        "Font Color",
        &text_frame.style.color,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| frame.style.color = value,
    );
    append_optional_color_button_row(
        &root,
        "Background Color",
        text_frame.background_color.as_deref().unwrap_or(""),
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| frame.background_color = value,
    );
    append_border_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id,
        text_frame.border,
        canvas.clone(),
    );

    content.append(&scroller);
    content.append(&build_delete_object_button(
        state,
        objects,
        selection_state,
        history,
        history_changed,
        objects_changed,
        host.clone(),
        canvas,
    ));
    host.append(&content);
}

/// Appends text content controls for literal text frames.
fn append_literal_text_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    text_frame: &TextFrameObjectV1,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Text"));
    let entry = gtk::Entry::new();
    entry.set_text(&editable_text_value(text_frame));
    entry.connect_changed(move |entry| {
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                frame.runs = vec![TextRunV1::Literal {
                    value: entry.text().to_string(),
                }];
            },
        );
        canvas.queue_draw();
    });
    root.append(&entry);
}

/// Appends date format controls for generated date frames.
fn append_date_format_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    format: String,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Date Format"));
    let entry = gtk::Entry::new();
    entry.set_text(&format);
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
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                if let Some(TextRunV1::GeneratedDate {
                    format: saved_format,
                }) = frame
                    .runs
                    .iter_mut()
                    .find(|run| matches!(run, TextRunV1::GeneratedDate { .. }))
                {
                    *saved_format = Some(format.clone());
                }
            },
        );
        canvas.queue_draw();
    });
    root.append(&entry);
    root.append(&error);
}

/// Appends font family, size, style, and alignment controls for text frames.
fn append_font_controls(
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
                update_text_frame(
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
            update_text_frame(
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
    connect_style_toggle(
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
    connect_style_toggle(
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
    connect_style_toggle(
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
    let align_row = build_alignment_controls(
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

/// Appends a required color swatch row for text frames.
fn append_color_button_row<F>(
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
    F: Fn(&mut TextFrameObjectV1, String) + 'static,
{
    let row = inspector_setting_row(label);
    let button = gtk::ColorButton::new();
    button.set_rgba(&rgba_from_hex(value));
    button.connect_rgba_notify(move |button| {
        let value = hex_from_rgba(&button.rgba());
        update_text_frame(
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

/// Appends an optional color swatch row for text frames.
fn append_optional_color_button_row<F>(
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
    F: Fn(&mut TextFrameObjectV1, Option<String>) + 'static,
{
    let row = inspector_setting_row(label);
    let button = gtk::ColorButton::new();
    let initial_color = if value.trim().is_empty() {
        "#ffffff"
    } else {
        value
    };
    button.set_rgba(&rgba_from_hex(initial_color));
    button.connect_rgba_notify(move |button| {
        let value = hex_from_rgba(&button.rgba());
        update_text_frame(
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

/// Appends controls for toggling and styling a text frame border.
fn append_border_controls(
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
            update_text_frame(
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
    connect_border_change(
        &color,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        width.clone(),
    );
    connect_border_width_change(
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

/// Connects a style toggle to one boolean text frame style field.
fn connect_style_toggle<F>(
    button: &gtk::ToggleButton,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    apply: F,
) where
    F: Fn(&mut TextFrameObjectV1, bool) + 'static,
{
    button.connect_toggled(move |button| {
        update_text_frame(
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

/// Connects the border color entry to the selected text frame border.
fn connect_border_change(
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
        update_text_frame(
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

/// Connects the border width control to the selected text frame border.
fn connect_border_width_change(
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
        update_text_frame(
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

/// Builds mutually-exclusive icon buttons for text alignment.
fn build_alignment_controls(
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
            update_text_frame(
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

/// Updates one selected text frame and records a reversible text-frame edit.
fn update_text_frame<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut TextFrameObjectV1),
{
    let edit = update_text_frame_without_recording(objects, object_id, update);
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateTextFrame {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
}

/// Builds a one-line settings row with a label on the left and the control area on the right.
fn inspector_setting_row(label: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    row.append(&label);
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::state::{LengthV1, RectV1};

    /// Confirms the generated-date helper falls back to the editor's default format.
    #[test]
    fn generated_date_format_uses_default_when_missing() {
        let text_frame = TextFrameObjectV1 {
            runs: vec![TextRunV1::GeneratedDate { format: None }],
            ..TextFrameObjectV1::literal(String::new())
        };

        assert_eq!(
            generated_date_format(&text_frame),
            Some("%Y-%m-%d %H:%M".to_string())
        );
    }

    /// Confirms editable text flattens generated runs into the labels the editor shows.
    #[test]
    fn editable_text_value_flattens_generated_runs() {
        let text_frame = TextFrameObjectV1 {
            runs: vec![
                TextRunV1::Literal {
                    value: "Alpha".to_string(),
                },
                TextRunV1::ReportTitle,
                TextRunV1::GeneratedDate { format: None },
                TextRunV1::PageNumber,
            ],
            ..TextFrameObjectV1::literal(String::new())
        };

        assert_eq!(
            editable_text_value(&text_frame),
            "AlphaReport TitleGenerated DatePage Number"
        );
    }

    /// Confirms the update helper returns a before/after snapshot when the text frame changes.
    #[test]
    fn update_text_frame_without_recording_returns_changed_snapshot() {
        let objects = Rc::new(RefCell::new(vec![PageObjectV1::new(
            "object-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(1.0),
                LengthV1::points(2.0),
                LengthV1::points(3.0),
                LengthV1::points(4.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("before".to_string())),
        )]));

        let edit = update_text_frame_without_recording(&objects, "object-1", |frame| {
            frame.runs = vec![TextRunV1::Literal {
                value: "after".to_string(),
            }];
        });

        let Some((page_id, before, after)) = edit else {
            panic!("expected a text-frame change to produce a snapshot");
        };
        assert_eq!(page_id, "page-1");
        assert_eq!(before.runs, vec![TextRunV1::Literal {
            value: "before".to_string(),
        }]);
        assert_eq!(after.runs, vec![TextRunV1::Literal {
            value: "after".to_string(),
        }]);
    }

    /// Confirms the snapshot setter replaces the saved text frame in place.
    #[test]
    fn set_text_frame_snapshot_replaces_saved_value() {
        let objects = Rc::new(RefCell::new(vec![PageObjectV1::new(
            "object-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(1.0),
                LengthV1::points(2.0),
                LengthV1::points(3.0),
                LengthV1::points(4.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("before".to_string())),
        )]));

        set_text_frame_snapshot(
            &objects,
            "object-1",
            TextFrameObjectV1::literal("after".to_string()),
        );

        let objects = objects.borrow();
        let PageObjectKindV1::TextFrame(text_frame) = &objects[0].kind else {
            panic!("expected text frame after snapshot replacement");
        };
        assert_eq!(
            text_frame.runs,
            vec![TextRunV1::Literal {
                value: "after".to_string(),
            }]
        );
    }
}
