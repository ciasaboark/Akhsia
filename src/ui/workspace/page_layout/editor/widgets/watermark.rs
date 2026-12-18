//! Watermark widget inspector controls and edit helpers.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::state::{
    EditHistory, LengthV1, PageFrameV1, PageObjectKindV1, PageObjectV1, TextStyleV1,
    WatermarkObjectV1, WatermarkPresetV1,
};
use crate::ui::blueprint::color_setting_row::AkhColorSettingRow;
use crate::ui::workspace::page_layout::common::geometry::length_to_points;
use crate::ui::workspace::page_layout::editor::geometry_controls;
use crate::ui::workspace::page_layout::editor::inspector::{build_delete_object_button, pinned_footer};
use crate::ui::workspace::page_layout::editor::panel_rows::{
    append_footer, card_column, card_row, choice_row, panel_title, spin_row,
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
    let root = card_column();
    scroller.set_child(Some(&root));
    root.append(&panel_title("Watermark"));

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

    let text_group = adw::PreferencesGroup::builder().title("Text").build();

    let presets = WatermarkPresetV1::all();
    let preset_labels: Vec<&str> = presets.iter().map(|preset| preset.label()).collect();
    let selected_preset = presets.iter().position(|preset| *preset == watermark.preset).unwrap_or(0);
    let preset = choice_row("Watermark Text", &preset_labels, selected_preset as u32);
    text_group.add(&preset);

    let custom_row = adw::EntryRow::builder().title("Custom Text").build();
    custom_row.set_text(watermark.text.as_deref().unwrap_or(""));
    custom_row.set_visible(watermark.is_custom());
    text_group.add(&custom_row);

    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        let custom_row = custom_row.clone();
        preset.connect_selected_notify(move |preset| {
            let Some(selected_preset) = presets.get(preset.selected() as usize).copied() else {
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
        custom_row.connect_changed(move |entry| {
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
    append_watermark_repeat_row(
        &text_group,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        watermark.repeat,
        canvas.clone(),
    );
    root.append(&text_group);

    let font_group = adw::PreferencesGroup::builder().title("Font").build();
    append_watermark_font_controls(
        &font_group,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        &watermark.style,
        canvas.clone(),
    );
    append_watermark_color_row(
        &font_group,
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
    root.append(&font_group);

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
    append_footer(&content, &footer);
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

/// Adds the font family and size rows for watermark widgets.
fn append_watermark_font_controls(
    group: &adw::PreferencesGroup,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    style: &TextStyleV1,
    canvas: gtk::DrawingArea,
) {
    const FAMILIES: [&str; 3] = ["Sans", "Serif", "Monospace"];
    let selected = FAMILIES
        .iter()
        .position(|family| *family == style.font_family)
        .map_or(gtk::INVALID_LIST_POSITION, |index| index as u32);
    let font = choice_row("Font Family", &FAMILIES, selected);
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        font.connect_selected_notify(move |font| {
            if let Some(font_family) = FAMILIES.get(font.selected() as usize) {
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
    group.add(&font);

    let size = spin_row("Font Size (pt)", length_to_points(style.font_size), 1.0, 240.0, 1.0, 0);
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        size.connect_value_notify(move |size| {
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
    group.add(&size);
}

/// Appends a required color swatch row for watermark widgets.
fn append_watermark_color_row<F>(
    group: &adw::PreferencesGroup,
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
    // The color's alpha is the watermark's opacity, so the row allows transparency.
    let row = AkhColorSettingRow::configured(label, true, false, Some(value));
    row.connect_hex_changed(move |hex| {
        let Some(value) = hex else {
            return;
        };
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
    group.add(&card_row(&row));
}

/// Adds the repeat switch for watermark widgets.
fn append_watermark_repeat_row(
    group: &adw::PreferencesGroup,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    repeat: bool,
    canvas: gtk::DrawingArea,
) {
    let row = adw::SwitchRow::builder()
        .title("Repeat Text")
        .subtitle("Tile the watermark across the page")
        .active(repeat)
        .build();
    row.connect_active_notify(move |row| {
        update_watermark_object(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                frame.repeat = row.is_active();
            },
        );
        canvas.queue_draw();
    });
    group.add(&row);
}
