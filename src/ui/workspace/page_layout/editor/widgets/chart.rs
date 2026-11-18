//! Chart widget inspector controls and edit helpers.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::state::{ChartObjectV1, EditHistory, PageFrameV1, PageObjectKindV1, PageObjectV1};

use crate::ui::workspace::page_layout::editor::geometry_controls;
use crate::ui::workspace::page_layout::editor::inspector::{build_delete_object_button, pinned_footer};
use crate::ui::workspace::page_layout::editor::interaction::update_object_frame_from_inspector;
use crate::ui::workspace::page_layout::editor::panel_rows::{append_footer, card_column, panel_title};
use crate::ui::workspace::page_layout::editor::selection::SelectionState;
use crate::ui::workspace::page_layout::editor::{
    EditorViewportState, MIN_OBJECT_SIZE_PT, PageEditorEdit, record_page_editor_edit,
};

/// Builds the inspector controls for a chart page object.
pub(crate) fn build_chart_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    _chart: ChartObjectV1,
    canvas: gtk::DrawingArea,
) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = card_column();
    scroller.set_child(Some(&root));
    root.append(&panel_title("Chart"));

    let geometry_object_id = object_id.clone();
    let geometry_objects = objects.clone();
    let geometry_history = history.clone();
    let geometry_history_changed = history_changed.clone();
    let geometry_objects_changed = objects_changed.clone();
    let geometry_canvas = canvas.clone();
    root.append(&geometry_controls::build(&object_frame, MIN_OBJECT_SIZE_PT, move |frame| {
        update_object_frame_from_inspector(
            &geometry_objects,
            &geometry_history,
            &geometry_history_changed,
            &geometry_objects_changed,
            &geometry_object_id,
            frame,
        );
        geometry_canvas.queue_draw();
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

/// Updates one chart object, records the change for undo and redo, and reports that the objects changed.
pub(crate) fn update_chart_object<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut ChartObjectV1),
{
    let edit = {
        let mut objects = objects.borrow_mut();
        let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
            return;
        };
        let page_id = object.page_id.clone();
        match &mut object.kind {
            PageObjectKindV1::Chart(chart) => {
                let before = chart.clone();
                update(chart);
                (before != *chart).then(|| (page_id, before, chart.clone()))
            }
            _ => None,
        }
    };
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateChart { page_id, object_id: object_id.to_string(), before, after },
        );
        objects_changed();
    }
}

/// Replaces the chart payload of one object when it is still a chart.
pub(crate) fn set_chart_snapshot(objects: &Rc<RefCell<Vec<PageObjectV1>>>, object_id: &str, chart: ChartObjectV1) {
    let mut objects = objects.borrow_mut();
    if let Some(object) = objects.iter_mut().find(|object| object.id == object_id)
        && let PageObjectKindV1::Chart(current) = &mut object.kind
    {
        *current = chart;
    }
}
