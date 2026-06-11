use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use relm4::gtk;

use super::inspector::{build_query_table_child_inspector, build_query_table_widget_inspector};
use crate::state::{PageFrameV1, PageObjectV1, QueryTableFrameObjectV1};
use crate::ui::workspace::page_layout::editor::EditorViewportState;
use crate::ui::workspace::page_layout::editor::selection::SelectionTargetV1;

/// Chooses the correct query-table inspector for the currently selected target scope.
///
/// The editor keeps the routing logic in one place so the shell can stay focused on
/// top-level object dispatch. Query-table widget selections get the parent widget inspector;
/// nested query-table selections get the child inspector.
pub(crate) fn build_query_table_inspector_for_selection(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<
        RefCell<crate::ui::workspace::page_layout::editor::selection::SelectionStateV1>,
    >,
    assets: Rc<RefCell<crate::state::ReportAssetsV1>>,
    attachments: Rc<RefCell<crate::state::ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
    history: Rc<
        RefCell<
            crate::state::EditHistory<crate::ui::workspace::page_layout::editor::PageEditorEdit>,
        >,
    >,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    query_table: QueryTableFrameObjectV1,
    canvas: gtk::DrawingArea,
    selected_targets: Vec<SelectionTargetV1>,
    primary_target: &SelectionTargetV1,
) {
    if matches!(primary_target, SelectionTargetV1::SubComponent { .. }) {
        build_query_table_child_inspector(
            host,
            state,
            objects,
            selection_state,
            assets,
            attachments,
            report_file_path,
            assets_changed,
            attachments_changed,
            history,
            history_changed,
            objects_changed,
            object_id,
            object_frame,
            query_table,
            canvas,
            selected_targets,
        );
        return;
    }

    build_query_table_widget_inspector(
        host,
        state,
        objects,
        selection_state,
        assets,
        attachments,
        report_file_path,
        assets_changed,
        attachments_changed,
        history,
        history_changed,
        objects_changed,
        object_id,
        object_frame,
        query_table,
        canvas,
    );
}
