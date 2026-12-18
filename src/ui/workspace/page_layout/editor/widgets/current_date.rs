//! Current-date widget inspector controls and edit helpers.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::state::{CurrentDateObjectV1, EditHistory, LengthV1, PageFrameV1, PageObjectKindV1, PageObjectV1};

use crate::ui::font_style_widget::{TextStyleWidgetCapabilities, build_text_style_widget};
use crate::ui::workspace::page_layout::editor::color_section::{
    background_color_row, colors_section, font_color_row,
};
use crate::ui::workspace::page_layout::editor::geometry_controls;
use crate::ui::workspace::page_layout::editor::inspector::{build_delete_object_button, pinned_footer};
use crate::ui::workspace::page_layout::editor::panel_rows::{
    append_footer, border_group, card_column, date_format_group, panel_title,
};
use crate::ui::workspace::page_layout::editor::interaction::update_object_frame_from_inspector;
use crate::ui::workspace::page_layout::editor::selection::SelectionState;
use crate::ui::workspace::page_layout::editor::widgets::text::{
    apply_text_style_patch_to_frame_style, text_style_config_from_frame_style,
};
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
    let root = card_column();
    scroller.set_child(Some(&root));
    root.append(&panel_title("Current Date"));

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

    root.append(&date_format_group(
        current_date.format.as_deref().unwrap_or(crate::formatting::moment::DEFAULT_CURRENT_DATE_PATTERN),
        {
            let (objects, history, history_changed, objects_changed, object_id, canvas) = (
                objects.clone(),
                history.clone(),
                history_changed.clone(),
                objects_changed.clone(),
                object_id.clone(),
                canvas.clone(),
            );
            move |format| {
                update_current_date_object(&objects, &history, &history_changed, &objects_changed, &object_id, |frame| {
                    frame.format = Some(format.clone());
                });
                canvas.queue_draw();
            }
        },
    ));
    root.append(&build_text_style_widget(
        &root,
        text_style_config_from_frame_style(&current_date.style),
        // The font color is in the panel's "Colors" card, next to the background color.
        TextStyleWidgetCapabilities {
            text_color: false,
            ..TextStyleWidgetCapabilities::all()
        },
        {
            let (objects, history, history_changed, objects_changed, object_id, canvas) = (
                objects.clone(),
                history.clone(),
                history_changed.clone(),
                objects_changed.clone(),
                object_id.clone(),
                canvas.clone(),
            );
            move |patch| {
                update_current_date_object(&objects, &history, &history_changed, &objects_changed, &object_id, |frame| {
                    apply_text_style_patch_to_frame_style(&mut frame.style, &patch);
                });
                canvas.queue_draw();
            }
        },
    ));
    root.append(&alignment);
    append_current_date_colors_section(
        &root,
        &current_date,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
    );
    root.append(&border_group(current_date.border.as_ref(), {
        let (objects, history, history_changed, objects_changed, object_id, canvas) = (
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            canvas.clone(),
        );
        move |edit| {
            update_current_date_object(&objects, &history, &history_changed, &objects_changed, &object_id, |frame| {
                frame.border = edit.map(|(color, width)| {
                    let mut border = frame.border.take().unwrap_or_default();
                    border.color = color;
                    border.width = LengthV1::points(width);
                    border
                });
            });
            canvas.queue_draw();
        }
    }));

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
    append_footer(&content, &footer);
    host.append(&content);
}

/// Appends the font and background color rows for current-date objects under one "Colors" heading.
fn append_current_date_colors_section(
    root: &gtk::Box,
    current_date: &CurrentDateObjectV1,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
) {
    let font = font_color_row(&current_date.style.color);
    let background = background_color_row(current_date.background_color.as_deref());
    {
        let (objects, history, history_changed, objects_changed, object_id, canvas) = (
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            canvas.clone(),
        );
        font.connect_hex_changed(move |hex| {
            let Some(color) = hex else {
                return;
            };
            update_current_date_object(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| frame.style.color = color.clone(),
            );
            canvas.queue_draw();
        });
    }
    background.connect_hex_changed(move |color| {
        update_current_date_object(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| frame.background_color = color.clone(),
        );
        canvas.queue_draw();
    });
    root.append(&colors_section(&[&font, &background]));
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
