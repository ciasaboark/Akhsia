//! Watermark widget inspector controls and edit helpers.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{
    EditHistory, LengthV1, PageFrameV1, PageObjectKindV1, PageObjectV1, TextStyleV1,
    WatermarkObjectV1, WatermarkPresetV1,
};
use crate::ui::workspace::page_layout::common::color::{hex_from_rgba, rgba_from_hex};
use crate::ui::workspace::page_layout::common::geometry::length_to_points;
use crate::ui::workspace::page_layout::editor::geometry_controls;
use crate::ui::workspace::page_layout::editor::inspector::{
    build_delete_object_button, pinned_footer, field_label,
};
use crate::ui::workspace::page_layout::editor::interaction::update_object_frame_from_inspector;
use crate::ui::workspace::page_layout::editor::selection::SelectionState;
use crate::ui::workspace::page_layout::editor::{
    EditorViewportState, MIN_OBJECT_SIZE_PT, PageEditorEdit, record_page_editor_edit,
};

/// Builds the inspector controls for a watermark page object.
pub(crate) fn build_watermark_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    watermark: WatermarkObjectV1,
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

    let title = gtk::Label::new(Some("Watermark"));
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

    let preset_row = inspector_setting_row("Watermark Text");
    let preset = gtk::ComboBoxText::new();
    for value in WatermarkPresetV1::all() {
        let id = watermark_preset_id(value);
        preset.append(Some(id), value.label());
    }
    preset.set_active_id(Some(watermark_preset_id(watermark.preset)));
    preset_row.append(&preset);
    root.append(&preset_row);

    let custom_row = inspector_setting_row("Custom Text");
    let custom_entry = gtk::Entry::new();
    custom_entry.set_hexpand(true);
    custom_entry.set_text(watermark.text.as_deref().unwrap_or(""));
    custom_row.append(&custom_entry);
    custom_row.set_visible(watermark.is_custom());
    root.append(&custom_row);

    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        let custom_row = custom_row.clone();
        preset.connect_changed(move |preset| {
            let Some(active_id) = preset.active_id() else {
                return;
            };
            let Some(selected_preset) = watermark_preset_from_id(active_id.as_str()) else {
                return;
            };
            custom_row.set_visible(matches!(selected_preset, WatermarkPresetV1::Custom));
            update_watermark_object(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.preset = selected_preset;
                },
            );
            canvas.queue_draw();
        });
    }
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        custom_entry.connect_changed(move |entry| {
            update_watermark_object(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.text = Some(entry.text().to_string());
                },
            );
            canvas.queue_draw();
        });
    }

    append_watermark_font_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        &watermark.style,
        canvas.clone(),
    );
    append_watermark_color_row(
        &root,
        "Font Color",
        &watermark.style.color,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| frame.style.color = value,
    );
    append_watermark_opacity_row(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        watermark.opacity_percent,
        canvas.clone(),
    );
    append_watermark_repeat_row(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        watermark.repeat,
        canvas.clone(),
    );

    content.append(&scroller);
    root.append(&alignment);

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

/// Applies one watermark edit and returns the before/after snapshots when a value changed.
pub(crate) fn update_watermark_object<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) -> Option<(String, WatermarkObjectV1, WatermarkObjectV1)>
where
    F: FnOnce(&mut WatermarkObjectV1),
{
    let edit = update_watermark_object_without_recording(objects, object_id, update);
    if let Some((page_id, before, after)) = edit.clone() {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateWatermark {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
    edit
}

/// Replaces the watermark payload for one object when it is still a watermark.
pub(crate) fn set_watermark_snapshot(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    watermark: WatermarkObjectV1,
) {
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return;
    };
    if let PageObjectKindV1::Watermark(saved_watermark) = &mut object.kind {
        *saved_watermark = watermark;
    }
}

/// Updates one selected watermark object and returns the before/after snapshots if it changed.
fn update_watermark_object_without_recording<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    update: F,
) -> Option<(String, WatermarkObjectV1, WatermarkObjectV1)>
where
    F: FnOnce(&mut WatermarkObjectV1),
{
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return None;
    };
    let page_id = object.page_id.clone();
    if let PageObjectKindV1::Watermark(watermark) = &mut object.kind {
        let before = watermark.clone();
        update(watermark);
        if before != *watermark {
            return Some((page_id, before, watermark.clone()));
        }
    }
    None
}

/// Appends the font family, size, and color controls for watermark widgets.
fn append_watermark_font_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    style: &TextStyleV1,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Font Family"));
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
                update_watermark_object(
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

    root.append(&field_label("Font Size"));
    let size = gtk::SpinButton::with_range(1.0, 240.0, 1.0);
    size.set_value(length_to_points(style.font_size));
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        size.connect_value_changed(move |size| {
            update_watermark_object(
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
}

/// Appends a required color swatch row for watermark widgets.
fn append_watermark_color_row<F>(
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
    F: Fn(&mut WatermarkObjectV1, String) + 'static,
{
    let row = inspector_setting_row(label);
    let button = crate::ui::workspace::page_layout::common::color::new_color_button(false);
    button.set_rgba(&rgba_from_hex(value));
    button.connect_rgba_notify(move |button| {
        let value = hex_from_rgba(&button.rgba());
        update_watermark_object(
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

/// Appends the opacity slider for watermark widgets.
fn append_watermark_opacity_row(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    opacity_percent: u8,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Opacity (%)"));
    let opacity = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    opacity.set_draw_value(true);
    opacity.set_value(f64::from(opacity_percent.min(100)));
    opacity.connect_value_changed(move |scale| {
        update_watermark_object(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                frame.opacity_percent = scale.value().round().clamp(0.0, 100.0) as u8;
            },
        );
        canvas.queue_draw();
    });
    root.append(&opacity);
}

/// Appends the repeat toggle for watermark widgets.
fn append_watermark_repeat_row(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    repeat: bool,
    canvas: gtk::DrawingArea,
) {
    let row = inspector_setting_row("Repeat Text");
    let toggle = gtk::CheckButton::with_label("Tile watermark across the page");
    toggle.set_active(repeat);
    toggle.connect_toggled(move |toggle| {
        update_watermark_object(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                frame.repeat = toggle.is_active();
            },
        );
        canvas.queue_draw();
    });
    row.append(&toggle);
    root.append(&row);
}

/// Returns one inspector row container with a label and a value area.
fn inspector_setting_row(label: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    row.append(&field_label(label));
    row
}

/// Converts one watermark preset into the active combobox id.
fn watermark_preset_id(preset: WatermarkPresetV1) -> &'static str {
    match preset {
        WatermarkPresetV1::Confidential => "confidential",
        WatermarkPresetV1::Draft => "draft",
        WatermarkPresetV1::InternalUseOnly => "internal_use_only",
        WatermarkPresetV1::ForReview => "for_review",
        WatermarkPresetV1::DoNotDistribute => "do_not_distribute",
        WatermarkPresetV1::Sample => "sample",
        WatermarkPresetV1::Specimen => "specimen",
        WatermarkPresetV1::Proof => "proof",
        WatermarkPresetV1::UncontrolledCopy => "uncontrolled_copy",
        WatermarkPresetV1::Preliminary => "preliminary",
        WatermarkPresetV1::Rejected => "rejected",
        WatermarkPresetV1::Approved => "approved",
        WatermarkPresetV1::Final => "final",
        WatermarkPresetV1::Private => "private",
        WatermarkPresetV1::Sensitive => "sensitive",
        WatermarkPresetV1::Custom => "custom",
    }
}

/// Converts one combobox id into the matching watermark preset.
fn watermark_preset_from_id(id: &str) -> Option<WatermarkPresetV1> {
    match id {
        "confidential" => Some(WatermarkPresetV1::Confidential),
        "draft" => Some(WatermarkPresetV1::Draft),
        "internal_use_only" => Some(WatermarkPresetV1::InternalUseOnly),
        "for_review" => Some(WatermarkPresetV1::ForReview),
        "do_not_distribute" => Some(WatermarkPresetV1::DoNotDistribute),
        "sample" => Some(WatermarkPresetV1::Sample),
        "specimen" => Some(WatermarkPresetV1::Specimen),
        "proof" => Some(WatermarkPresetV1::Proof),
        "uncontrolled_copy" => Some(WatermarkPresetV1::UncontrolledCopy),
        "preliminary" => Some(WatermarkPresetV1::Preliminary),
        "rejected" => Some(WatermarkPresetV1::Rejected),
        "approved" => Some(WatermarkPresetV1::Approved),
        "final" => Some(WatermarkPresetV1::Final),
        "private" => Some(WatermarkPresetV1::Private),
        "sensitive" => Some(WatermarkPresetV1::Sensitive),
        "custom" => Some(WatermarkPresetV1::Custom),
        _ => None,
    }
}
