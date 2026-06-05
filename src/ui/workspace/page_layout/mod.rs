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

use super::common::ReportViewCapabilities;
use super::WorkspaceInput;
use crate::ui::workspace::page_layout::common::layout_adapter;
use crate::ui::workspace::page_layout::common::runtime::PageLayoutQueryRuntime;
use crate::state::{PageLayoutV1, QueryResult, ReportAssetsV1, ReportAttachmentsV1};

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
    _report_id: u64,
    page_layout: Option<&PageLayoutV1>,
    report_assets: &ReportAssetsV1,
    report_attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
    report_title: &str,
    query_names: &[String],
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
                &runtime,
                report_assets,
                report_attachments,
                report_file_path,
            )
        }
        None => layout_adapter::generated_page_sets_for_queries(
            query_names,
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
    let editor_root = root.clone();
    let page_sets_for_edit = page_sets.clone();
    let report_title_for_edit = report_title.to_string();
    let input_sender_for_edit = input_sender.clone();
    let edit_page_layout = Rc::new(move || {
        clear_box_children(&editor_root);

        let breadcrumb = relm4::gtk::Box::new(relm4::gtk::Orientation::Horizontal, 4);
        breadcrumb.set_hexpand(true);
        breadcrumb.set_margin_top(8);
        breadcrumb.set_margin_bottom(8);
        breadcrumb.set_margin_start(16);
        breadcrumb.set_margin_end(16);

        let content_host = relm4::gtk::Box::new(relm4::gtk::Orientation::Vertical, 0);
        content_host.set_hexpand(true);
        content_host.set_vexpand(true);

        editor::page_sets::show_page_set_list(
            &content_host,
            &breadcrumb,
            page_sets_for_edit.clone(),
            _report_id,
            report_title_for_edit.clone(),
            editor_behavior.clone(),
            input_sender_for_edit.clone(),
        );

        editor_root.append(&breadcrumb);
        editor_root.append(&content_host);
    });

    let viewer = renderer::viewer::build(page_sets, report_title, edit_page_layout);
    root.append(&viewer);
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

/// Removes all child widgets from one GTK box before rebuilding its contents.
fn clear_box_children(container: &relm4::gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}
