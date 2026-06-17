//! Primary root for the page-layout feature tree.
//!
//! The page-layout feature tree now owns the renderer viewer entrypoint and
//! the editor subtree. Shared helpers live under `page_layout::common`, while
//! the renderer and editor subtrees own their own implementation details.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use relm4::gtk::prelude::*;

pub(crate) mod common;
pub(crate) mod editor;
pub(crate) mod renderer;

use super::WorkspaceInput;
use super::common::ReportViewCapabilities;
use crate::state::{PageLayoutV1, QueryResult, ReportAssetsV1, ReportAttachmentsV1};
use crate::ui::workspace::page_layout::common::layout_adapter;
use crate::ui::workspace::page_layout::common::runtime::PageLayoutQueryRuntime;
use editor::page_sets::append_new_page_set;

/// Capability declaration owned by the future print-oriented page layout.
pub(crate) const CAPABILITIES: ReportViewCapabilities = ReportViewCapabilities {
    supports_copy: true,
    supports_find: true,
    supports_print: true,
    supports_zoom: true,
    supports_selection: true,
    supports_select_all: true,
    supports_formatting: true,
    ..ReportViewCapabilities::NONE
};

/// Builds the top-level page-layout workspace for the active report.
pub(crate) fn build_page_layout_widget(
    report_id: u64,
    page_layout: Option<&PageLayoutV1>,
    report_assets: &ReportAssetsV1,
    report_attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
    report_title: &str,
    query_names: &[String],
    query_uuids: &[uuid::Uuid],
    query_results: &[Option<&QueryResult>],
    _zoom_percent: f64,
    input_sender: relm4::Sender<WorkspaceInput>,
) -> relm4::gtk::Widget {
    let page_sets = Rc::new(RefCell::new(match page_layout {
        Some(page_layout) => {
            let runtime = PageLayoutQueryRuntime::from_query_results(query_names, query_results);
            layout_adapter::page_sets_from_layout(
                page_layout,
                query_names,
                query_uuids,
                &runtime,
                report_assets,
                report_attachments,
                report_file_path,
            )
        }
        None => layout_adapter::generated_page_sets_for_queries(
            query_names,
            query_uuids,
            query_results,
            report_assets,
            report_attachments,
            report_file_path,
        ),
    }));
    let root = relm4::gtk::Box::new(relm4::gtk::Orientation::Vertical, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);

    let editor_behavior = Rc::new(RefCell::new(editor::EditorBehaviorState::default()));
    show_page_layout_preview(
        &root,
        page_sets,
        report_id,
        report_title.to_string(),
        editor_behavior,
        input_sender,
    );
    root.upcast()
}

pub(crate) use renderer::render_plan::derive_page_render_plan;
pub(crate) use renderer::render_plan::{
    PageRenderPageRoleV1, PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1,
    PageRenderWidgetV1,
};

pub(crate) use editor::{
    mark_active_page_editor_saved, redo_active_page_editor, undo_active_page_editor,
};

/// Shows the preview shell for the active page sets and wires the edit button back into the editor.
fn show_page_layout_preview(
    root: &relm4::gtk::Box,
    page_sets: Rc<RefCell<Vec<layout_adapter::PageSetSummary>>>,
    report_id: u64,
    report_title: String,
    editor_behavior: Rc<RefCell<editor::EditorBehaviorState>>,
    input_sender: relm4::Sender<WorkspaceInput>,
) {
    clear_box_children(root);

    let root_for_edit = root.clone();
    let page_sets_for_edit = page_sets.clone();
    let report_title_for_edit = report_title.clone();
    let editor_behavior_for_edit = editor_behavior.clone();
    let input_sender_for_edit = input_sender.clone();
    let open_editor = Rc::new(move || {
        show_page_layout_editor(
            &root_for_edit,
            page_sets_for_edit.clone(),
            report_id,
            report_title_for_edit.clone(),
            editor_behavior_for_edit.clone(),
            input_sender_for_edit.clone(),
        );
    });

    let viewer = renderer::viewer::build(page_sets, &report_title, open_editor);
    root.append(&viewer);
}

/// Shows the page-set editor shell, including the shared breadcrumb-style toolbar.
fn show_page_layout_editor(
    root: &relm4::gtk::Box,
    page_sets: Rc<RefCell<Vec<layout_adapter::PageSetSummary>>>,
    report_id: u64,
    report_title: String,
    editor_behavior: Rc<RefCell<editor::EditorBehaviorState>>,
    input_sender: relm4::Sender<WorkspaceInput>,
) {
    clear_box_children(root);

    let breadcrumb = relm4::gtk::Box::new(relm4::gtk::Orientation::Horizontal, 4);
    breadcrumb.set_hexpand(true);
    breadcrumb.set_margin_top(8);
    breadcrumb.set_margin_bottom(8);
    breadcrumb.set_margin_start(16);
    breadcrumb.set_margin_end(16);

    let content_host = relm4::gtk::Box::new(relm4::gtk::Orientation::Vertical, 0);
    content_host.set_hexpand(true);
    content_host.set_vexpand(true);

    let close_view = {
        let root = root.clone();
        let page_sets = page_sets.clone();
        let report_title = report_title.clone();
        let editor_behavior = editor_behavior.clone();
        let input_sender = input_sender.clone();
        Rc::new(move || {
            show_page_layout_preview(
                &root,
                page_sets.clone(),
                report_id,
                report_title.clone(),
                editor_behavior.clone(),
                input_sender.clone(),
            );
        })
    };

    let add_page_set_slot: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let add_page_set = {
        let content_host = content_host.clone();
        let breadcrumb = breadcrumb.clone();
        let page_sets = page_sets.clone();
        let report_title = report_title.clone();
        let editor_behavior = editor_behavior.clone();
        let input_sender = input_sender.clone();
        let close_view = close_view.clone();
        let add_page_set_slot = add_page_set_slot.clone();
        Rc::new(move || {
            append_new_page_set(&page_sets);
            if let Some(add_page_set) = add_page_set_slot.borrow().as_ref() {
                editor::page_sets::show_page_set_list(
                    &content_host,
                    &breadcrumb,
                    page_sets.clone(),
                    report_id,
                    report_title.clone(),
                    editor_behavior.clone(),
                    input_sender.clone(),
                    add_page_set.clone(),
                    close_view.clone(),
                );
            }
        })
    };
    add_page_set_slot.replace(Some(add_page_set.clone()));

    editor::page_sets::show_page_set_list(
        &content_host,
        &breadcrumb,
        page_sets.clone(),
        report_id,
        report_title.clone(),
        editor_behavior.clone(),
        input_sender.clone(),
        add_page_set,
        close_view,
    );

    root.append(&breadcrumb);
    root.append(&content_host);
}

/// Removes all child widgets from one GTK box before rebuilding its contents.
fn clear_box_children(container: &relm4::gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}
