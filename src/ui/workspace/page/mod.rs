use super::WorkspaceInput;
use super::common::ReportViewCapabilities;
use std::cell::RefCell;
use std::rc::Rc;

use self::layout_adapter::PageSetSummary;
use crate::state::{PageLayoutV1, QueryResult};
use relm4::gtk;
use relm4::gtk::prelude::*;

mod details_panel;
mod editor;
mod geometry_controls;
mod layout_adapter;
mod selection;
mod render_plan;
mod page_set_card;
mod page_sets;
mod preview_renderer;
mod widget_tree;

pub(crate) use render_plan::derive_page_render_plan;
pub(crate) use render_plan::paginate_query_table_columns;
pub(crate) use render_plan::{PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1, PageRenderWidgetV1};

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
    report_title: &str,
    query_names: &[String],
    _query_results: &[Option<&QueryResult>],
    _zoom_percent: f64,
    input_sender: relm4::Sender<WorkspaceInput>,
) -> relm4::gtk::Widget {
    let page_sets = Rc::new(RefCell::new(match page_layout {
        Some(page_layout) => layout_adapter::page_sets_from_layout(page_layout, query_names),
        None => layout_adapter::generated_page_sets_for_queries(query_names),
    }));
    let report_title = report_title.to_string();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.add_css_class("page-layout-root");
    let breadcrumb = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    breadcrumb.set_valign(gtk::Align::Center);
    root.append(&build_header_row(&breadcrumb));

    let content_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content_host.set_hexpand(true);
    content_host.set_vexpand(true);
    root.append(&content_host);

    show_page_set_list(
        &content_host,
        &breadcrumb,
        page_sets,
        report_id,
        report_title,
        input_sender,
    );

    root.upcast()
}

/// Builds the page-layout navigation header shared by all page-layout subviews.
fn build_header_row(breadcrumb: &gtk::Box) -> gtk::Box {
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header.add_css_class("page-layout-header");
    header.set_hexpand(true);

    header.append(breadcrumb);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);

    let add_button = gtk::Button::with_label("Add Page Set");
    add_button.set_sensitive(false);
    add_button.set_tooltip_text(Some(
        "Page set creation will be enabled after editable page layouts are stored in memory.",
    ));
    header.append(&add_button);

    header
}

/// Shows the page-set browser and makes the breadcrumb represent the top-level view.
fn show_page_set_list(
    content_host: &gtk::Box,
    breadcrumb: &gtk::Box,
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_id: u64,
    report_title: String,
    input_sender: relm4::Sender<WorkspaceInput>,
) {
    clear_box_children(content_host);
    editor::clear_active_page_editor();
    input_sender.emit(WorkspaceInput::PageEditHistoryChanged {
        report_id,
        can_undo: false,
        can_redo: false,
        is_dirty: None,
    });
    show_page_set_list_breadcrumb(breadcrumb);

    let content_host_for_edit = content_host.clone();
    let breadcrumb_for_edit = breadcrumb.clone();
    let page_sets_for_edit = page_sets.clone();
    let report_title_for_edit = report_title.clone();
    let input_sender_for_edit = input_sender.clone();
    let content = page_sets::build(page_sets, &report_title);
    content.set_hexpand(true);
    content.set_vexpand(true);
    page_sets::install_edit_handler(&content, move |page_set| {
        show_page_set_editor(
            &content_host_for_edit,
            &breadcrumb_for_edit,
            page_sets_for_edit.clone(),
            report_id,
            report_title_for_edit.clone(),
            input_sender_for_edit.clone(),
            page_set,
        );
    });
    content_host.append(&content);
}

/// Shows the editor for one page set and makes the top breadcrumb navigate back to page sets.
fn show_page_set_editor(
    content_host: &gtk::Box,
    breadcrumb: &gtk::Box,
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_id: u64,
    report_title: String,
    input_sender: relm4::Sender<WorkspaceInput>,
    page_set: PageSetSummary,
) {
    clear_box_children(content_host);
    show_page_set_editor_breadcrumb(
        breadcrumb,
        content_host.clone(),
        page_sets.clone(),
        report_id,
        report_title.clone(),
        input_sender.clone(),
        &page_set.name,
    );

    let layout_page_sets = page_sets.clone();
    let layout_input_sender = input_sender.clone();
    let on_objects_changed = move |page_id: String, objects: Vec<crate::state::PageObjectV1>| {
        update_page_set_objects(&layout_page_sets, &page_id, objects);
        layout_input_sender.emit(WorkspaceInput::PageLayoutChanged {
            report_id,
            page_layout: page_layout_from_page_sets(&layout_page_sets.borrow()),
        });
    };

    let editor = editor::build(
        page_set,
        report_id,
        &report_title,
        input_sender,
        on_objects_changed,
    );
    editor.set_hexpand(true);
    editor.set_vexpand(true);
    content_host.append(&editor);
}

/// Updates the page-set object list after an edit occurs in a page editor.
fn update_page_set_objects(
    page_sets: &Rc<RefCell<Vec<PageSetSummary>>>,
    page_id: &str,
    objects: Vec<crate::state::PageObjectV1>,
) {
    if let Some(page_set) = page_sets
        .borrow_mut()
        .iter_mut()
        .find(|page_set| page_set.page_id == page_id)
    {
        page_set.objects = objects;
    }
}

/// Rebuilds the concrete persisted page layout from current page-set summaries.
fn page_layout_from_page_sets(page_sets: &[PageSetSummary]) -> PageLayoutV1 {
    let mut layout = PageLayoutV1::default();
    if let Some(first_page_set) = page_sets.first() {
        layout.page_setup = first_page_set.setup.clone();
    }
    layout.page_definitions = page_sets
        .iter()
        .map(|page_set| page_set.page.clone())
        .collect();
    layout.objects = page_sets
        .iter()
        .flat_map(|page_set| page_set.objects.iter().cloned())
        .collect();
    layout
}

/// Renders the breadcrumb for the top-level page-set browser.
fn show_page_set_list_breadcrumb(breadcrumb: &gtk::Box) {
    clear_box_children(breadcrumb);
    let page_sets = build_breadcrumb_button("Page Sets");
    page_sets.set_sensitive(false);
    breadcrumb.append(&page_sets);
}

/// Renders the breadcrumb for the page-set editor.
fn show_page_set_editor_breadcrumb(
    breadcrumb: &gtk::Box,
    content_host: gtk::Box,
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_id: u64,
    report_title: String,
    input_sender: relm4::Sender<WorkspaceInput>,
    page_set_name: &str,
) {
    clear_box_children(breadcrumb);

    let page_sets_button = build_breadcrumb_button("Page Sets");
    let breadcrumb_for_click = breadcrumb.clone();
    page_sets_button.connect_clicked(move |_| {
        show_page_set_list(
            &content_host,
            &breadcrumb_for_click,
            page_sets.clone(),
            report_id,
            report_title.clone(),
            input_sender.clone(),
        );
    });
    breadcrumb.append(&page_sets_button);
    breadcrumb.append(&build_breadcrumb_separator());

    let editing_label = gtk::Label::new(Some(&format!("Editing {}", page_set_name)));
    editing_label.add_css_class("page-layout-breadcrumb-current");
    editing_label.set_xalign(0.0);
    breadcrumb.append(&editing_label);
    breadcrumb.append(&build_breadcrumb_separator());
}

/// Requests undo from the currently active page editor, if one is rendered.
pub(crate) fn undo_active_page_editor() -> Option<(u64, bool, bool, bool)> {
    editor::undo_active_page_editor()
}

/// Requests redo from the currently active page editor, if one is rendered.
pub(crate) fn redo_active_page_editor() -> Option<(u64, bool, bool, bool)> {
    editor::redo_active_page_editor()
}

/// Marks the active page editor history as saved when it belongs to the report.
pub(crate) fn mark_active_page_editor_saved(report_id: u64) -> Option<(u64, bool, bool, bool)> {
    editor::mark_active_page_editor_saved(report_id)
}

/// Builds one breadcrumb button for a navigable page-layout location.
fn build_breadcrumb_button(label: &str) -> gtk::Button {
    let breadcrumb = gtk::Button::with_label(label);
    breadcrumb.add_css_class("flat");
    breadcrumb.add_css_class("page-layout-breadcrumb");
    breadcrumb
}

/// Builds the separator displayed between page-layout breadcrumb entries.
fn build_breadcrumb_separator() -> gtk::Label {
    let separator = gtk::Label::new(Some(">"));
    separator.add_css_class("dim-label");
    separator
}

/// Removes all child widgets from a GTK box.
fn clear_box_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}
