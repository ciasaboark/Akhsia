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
pub(crate) mod template_preview;

#[cfg(test)]
mod odd_page_size_tests;

use super::WorkspaceInput;
use super::common::ReportViewCapabilities;
use crate::state::{PageLayoutV1, QueryResult, ReportAssetsV1, ReportAttachmentsV1};
use crate::ui::workspace::page_layout::common::layout_adapter;
use crate::ui::workspace::page_layout::common::page_templates;
use crate::ui::workspace::page_layout::common::runtime::PageLayoutQueryRuntime;
use crate::ui::workspace::page_layout::renderer::page_set_intro;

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

/// Query data the add-page-set flow needs to create a page set.
struct PageSetFactoryContext {
    query_names: Vec<String>,
    query_uuids: Vec<uuid::Uuid>,
    query_results: Vec<Option<QueryResult>>,
    assets: ReportAssetsV1,
    attachments: ReportAttachmentsV1,
    report_file_path: Option<std::path::PathBuf>,
}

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
    database_labels: &[Option<String>],
    query_results: &[Option<&QueryResult>],
    input_sender: relm4::Sender<WorkspaceInput>,
) -> relm4::gtk::Widget {
    layout_adapter::set_available_queries(
        query_names
            .iter()
            .enumerate()
            .map(|(index, name)| layout_adapter::AvailableQuery {
                name: name.clone(),
                uuid: query_uuids.get(index).copied().unwrap_or_else(uuid::Uuid::nil),
                result: query_results
                    .get(index)
                    .copied()
                    .flatten()
                    .map(|result| Rc::new(result.clone())),
                database_label: database_labels.get(index).cloned().flatten(),
            })
            .collect(),
    );
    let page_sets = Rc::new(RefCell::new(match page_layout {
        Some(page_layout) => {
            let query_ids: Vec<String> =
                query_uuids.iter().map(|uuid| layout_adapter::query_key(*uuid)).collect();
            let runtime = PageLayoutQueryRuntime::from_query_results(&query_ids, query_results);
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
        None => Vec::new(),
    }));
    register_page_sets(report_id, &page_sets);
    // The page set saved with the report is only where the view starts. From then on it stays with what the user views.
    let page_set_ids = ids_of(&page_sets.borrow());
    let shown = layout_adapter::shown_page_set(report_id, &page_set_ids);
    if let Some(shown) = &shown {
        layout_adapter::set_shown_page_set(report_id, shown, page_set_ids);
    }
    let initial_page_set_id = shown.or_else(|| page_layout.and_then(|layout| layout.last_page_set_id.clone()));
    let factory = Rc::new(PageSetFactoryContext {
        query_names: if query_names.is_empty() {
            vec![crate::state::ReportDefinition::DEFAULT_QUERY_NAME.to_string()]
        } else {
            query_names.to_vec()
        },
        query_uuids: query_uuids.to_vec(),
        query_results: query_results.iter().map(|result| result.cloned()).collect(),
        assets: report_assets.clone(),
        attachments: report_attachments.clone(),
        report_file_path: report_file_path.map(Path::to_path_buf),
    });
    let root = relm4::gtk::Box::new(relm4::gtk::Orientation::Vertical, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);

    let host = Rc::new(PageLayoutHost {
        root: root.clone(),
        page_sets,
        report_id,
        report_title: report_title.to_string(),
        editor_behavior: Rc::new(RefCell::new(editor::EditorBehaviorState::default())),
        input_sender,
        factory,
        initial_page_set_id,
    });
    LIVE_HOSTS.with(|hosts| hosts.borrow_mut().insert(report_id, Rc::downgrade(&host)));
    restore_remembered_screen(&host);
    root.upcast()
}

/// The screen of the page-layout view the user was last on.
#[derive(Clone)]
enum RememberedScreen {
    Viewer,
    PageSetList,
    Editor { page_id: String },
}

thread_local! {
    /// The page sets each report's page-layout view holds, so a save can clear their warnings.
    static REPORT_PAGE_SETS: RefCell<std::collections::HashMap<u64, std::rc::Weak<RefCell<Vec<layout_adapter::PageSetSummary>>>>> =
        RefCell::new(std::collections::HashMap::new());
}

fn ids_of(page_sets: &[layout_adapter::PageSetSummary]) -> Vec<String> {
    page_sets.iter().map(|page_set| page_set.page_id.clone()).collect()
}

/// Remembers the page sets of a report's page-layout view.
fn register_page_sets(report_id: u64, page_sets: &Rc<RefCell<Vec<layout_adapter::PageSetSummary>>>) {
    REPORT_PAGE_SETS.with(|registry| {
        registry.borrow_mut().insert(report_id, Rc::downgrade(page_sets));
    });
}

/// Clears the warnings about how the widgets of every page set of a report were loaded: the
/// upgrade notes, and that they came from a newer version. Called when the report has been saved,
/// after which the widgets are in this version's format. A page set that is not open in the
/// editor holds its own widgets, so clearing the open editor's alone would leave the rest.
pub(crate) fn clear_page_set_load_warnings(report_id: u64) {
    let page_sets = REPORT_PAGE_SETS.with(|registry| registry.borrow().get(&report_id).and_then(std::rc::Weak::upgrade));
    let Some(page_sets) = page_sets else { return };
    for page_set in page_sets.borrow_mut().iter_mut() {
        for object in &mut page_set.objects {
            object.load_info = crate::state::WidgetLoadInfoV1::default();
        }
    }
}

thread_local! {
    /// Last screen shown for each report, so rebuilding the view keeps the user where they were.
    static REMEMBERED_SCREENS: RefCell<std::collections::HashMap<u64, RememberedScreen>> =
        RefCell::new(std::collections::HashMap::new());
}

thread_local! {
    /// Where the user was in the page set viewer of a report whose view is about to be rebuilt.
    static VIEW_PLACES: RefCell<std::collections::HashMap<u64, renderer::grid_viewer::ViewPlace>> =
        RefCell::new(std::collections::HashMap::new());
}

/// Keeps the zoom and scroll position of the page set viewer of a report. Called before its view is taken down, so that
/// the view built next goes back there.
pub(crate) fn keep_view_place(report_id: u64) {
    let place = renderer::grid_viewer::current_place();
    VIEW_PLACES.with(|places| match place {
        Some(place) => places.borrow_mut().insert(report_id, place),
        None => places.borrow_mut().remove(&report_id),
    });
}

/// What a report's page-layout view is showing, for the assistant: the screen, and the id of the page set when one is
/// being edited.
pub(crate) fn screen_of(report_id: u64) -> (&'static str, Option<String>) {
    REMEMBERED_SCREENS.with(|screens| match screens.borrow().get(&report_id) {
        Some(RememberedScreen::PageSetList) => ("page set selector", None),
        Some(RememberedScreen::Editor { page_id }) => ("page set editor", Some(page_id.clone())),
        Some(RememberedScreen::Viewer) | None => ("page set view", None),
    })
}

thread_local! {
    /// The page-layout view last built for each report.
    static LIVE_HOSTS: RefCell<std::collections::HashMap<u64, std::rc::Weak<PageLayoutHost>>> =
        RefCell::new(std::collections::HashMap::new());
    /// A page set to show when the view of its report is next built.
    static REQUESTED_PAGE_SET: RefCell<Option<(u64, String)>> = const { RefCell::new(None) };
}

/// Shows the pages of one page set of a report: at once when the report's view is on screen, otherwise when it is
/// next built.
pub(crate) fn show_page_set(report_id: u64, page_id: &str) {
    use relm4::gtk::prelude::WidgetExt;
    let host = LIVE_HOSTS.with(|hosts| hosts.borrow().get(&report_id).and_then(std::rc::Weak::upgrade));
    match host.filter(|host| host.root.is_mapped()) {
        Some(host) => show_pages_of(&host, page_id),
        None => REQUESTED_PAGE_SET.with(|requested| *requested.borrow_mut() = Some((report_id, page_id.to_owned()))),
    }
}

fn show_pages_of(host: &Rc<PageLayoutHost>, page_id: &str) {
    let index = host.page_sets.borrow().iter().position(|page_set| page_set.page_id == page_id);
    if index.is_some() {
        show_page_layout_preview(host, index);
    }
}

/// Records which screen a report's page-layout view is showing.
fn remember_screen(report_id: u64, screen: RememberedScreen) {
    REMEMBERED_SCREENS.with(|screens| {
        screens.borrow_mut().insert(report_id, screen);
    });
}

/// Shows the screen the user was last on, or the viewer for a report not shown before.
fn restore_remembered_screen(host: &Rc<PageLayoutHost>) {
    let requested = REQUESTED_PAGE_SET.with(|requested| {
        requested.borrow_mut().take_if(|(report_id, _)| *report_id == host.report_id)
    });
    if let Some((_, page_id)) = requested {
        if host.page_sets.borrow().iter().any(|page_set| page_set.page_id == page_id) {
            show_pages_of(host, &page_id);
            return;
        }
    }
    let remembered = REMEMBERED_SCREENS.with(|screens| screens.borrow().get(&host.report_id).cloned());
    match remembered {
        Some(RememberedScreen::PageSetList) => show_page_set_list_screen(host),
        Some(RememberedScreen::Editor { page_id }) => {
            let index = host
                .page_sets
                .borrow()
                .iter()
                .position(|page_set| page_set.page_id == page_id);
            match index {
                Some(index) => {
                    // The view is being rebuilt, not reopened, so undo must keep working.
                    editor::reuse_edit_history_for_next_editor();
                    show_page_set_editor_screen(host, index);
                }
                None => show_page_layout_preview(host, None),
            }
        }
        Some(RememberedScreen::Viewer) | None => show_page_layout_preview(host, None),
    }
}

pub(crate) use editor::{
    record_outside_edit,
    mark_active_page_editor_saved, redo_active_page_editor, undo_active_page_editor,
};

/// Shared handles for every screen of the page-layout view.
struct PageLayoutHost {
    root: relm4::gtk::Box,
    page_sets: Rc<RefCell<Vec<layout_adapter::PageSetSummary>>>,
    report_id: u64,
    report_title: String,
    editor_behavior: Rc<RefCell<editor::EditorBehaviorState>>,
    input_sender: relm4::Sender<WorkspaceInput>,
    factory: Rc<PageSetFactoryContext>,
    /// Where the viewer starts when the user has not viewed a page set of this report yet.
    initial_page_set_id: Option<String>,
}

impl PageLayoutHost {
    /// Saves the current page sets into the report.
    fn persist(&self) {
        // Creating a page set is a change made from the page set list, not in the editor.
        self.input_sender.emit(WorkspaceInput::PageSetsEdited {
            report_id: self.report_id,
            page_layout: editor::page_sets::page_layout_from_page_sets(&self.page_sets.borrow()),
        });
    }

    /// Creates a page set from a user choice and returns its index.
    fn create_page_set(&self, choice: &page_set_intro::NewPageSetChoice) -> usize {
        let query_index = choice
            .query_index
            .min(self.factory.query_names.len().saturating_sub(1));
        let request = page_templates::NewPageSetRequestV1 {
            index: self.page_sets.borrow().len(),
            name: page_templates::unique_page_set_name(&choice.name, &self.page_sets.borrow()),
            setup: choice.setup.clone(),
            with_template_content: choice.with_template_content,
            query_name: self.factory.query_names[query_index].clone(),
            query_uuid: self
                .factory
                .query_uuids
                .get(query_index)
                .copied()
                .unwrap_or_else(uuid::Uuid::nil),
            query_result: self.factory.query_results.get(query_index).cloned().flatten(),
            assets: &self.factory.assets,
            attachments: &self.factory.attachments,
            report_file_path: self.factory.report_file_path.clone(),
        };
        let mut page_set = match &choice.user_template {
            Some(template) => {
                page_templates::build_page_set_from_template(request, template, &self.page_sets.borrow())
            }
            None => page_templates::build_new_page_set(request, &self.page_sets.borrow()),
        };
        if let Some(template) = &choice.user_template {
            self.share_template_images(&mut page_set, template);
        }
        self.bind_query_tables(&mut page_set);
        let index = page_set.index;
        let page_id = page_set.page_id.clone();
        self.page_sets.borrow_mut().push(page_set);
        layout_adapter::set_shown_page_set(self.report_id, &page_id, ids_of(&self.page_sets.borrow()));
        self.persist();
        index
    }

    /// Adds a template's images to the attachments the page sets share, so the report keeps them.
    fn share_template_images(
        &self,
        page_set: &mut layout_adapter::PageSetSummary,
        template: &crate::state::template::AktFileV1,
    ) {
        if template.attachments.attachments.is_empty() {
            return;
        }
        let shared = self
            .page_sets
            .borrow()
            .first()
            .map(|existing| existing.attachments.clone())
            .unwrap_or_else(|| page_set.attachments.clone());
        {
            let mut attachments = shared.borrow_mut();
            for (hash, attachment) in &template.attachments.attachments {
                attachments.attachments.entry(hash.clone()).or_insert_with(|| attachment.clone());
            }
        }
        self.input_sender.emit(WorkspaceInput::PageAttachmentsChanged {
            report_id: self.report_id,
            attachments: shared.borrow().clone(),
        });
        page_set.attachments = shared;
    }

    /// Binds each query table of a new page set to the next report query no table uses yet.
    ///
    /// Queries are taken in report order, skipping those already bound by a table in another page
    /// set or earlier in this one. Tables left over when every query is taken stay unbound.
    fn bind_query_tables(&self, page_set: &mut layout_adapter::PageSetSummary) {
        let queries = layout_adapter::available_queries();
        if queries.is_empty() {
            return;
        }
        let mut used: std::collections::HashSet<uuid::Uuid> = self
            .page_sets
            .borrow()
            .iter()
            .flat_map(|existing| existing.objects.iter())
            .filter_map(|object| match &object.kind {
                crate::state::PageObjectKindV1::QueryTable(table) => table.query_uuid(),
                _ => None,
            })
            .collect();
        let mut first_bound: Option<layout_adapter::AvailableQuery> = None;
        for object in page_set.objects.iter_mut() {
            let rect = object.top_left_rect();
            let (width, height) = (crate::state::length_to_points(rect.width), crate::state::length_to_points(rect.height));
            let crate::state::PageObjectKindV1::QueryTable(table) = &mut object.kind else {
                continue;
            };
            match queries.iter().find(|query| !used.contains(&query.uuid)) {
                Some(query) => {
                    used.insert(query.uuid);
                    editor::widgets::query_table::table_controls::rebind_table_to_query(table, query, width, height);
                    first_bound.get_or_insert_with(|| query.clone());
                }
                None => {
                    table.query_id = String::new();
                    table.table.columns.clear();
                }
            }
        }
        if let Some(query) = first_bound {
            page_set.query_name = query.name.clone();
            page_set.query_uuid = query.uuid;
            page_set.query_result = query.result.as_deref().cloned();
        }
    }

    /// Returns the window that hosts the view, for dialogs.
    fn parent_window(&self) -> Option<relm4::gtk::Window> {
        self.root
            .root()
            .and_then(|root| root.downcast::<relm4::gtk::Window>().ok())
    }

    /// Suggests an unused page-set name.
    fn default_name(&self) -> String {
        let count = self.page_sets.borrow().len();
        format!("Page Set {}", count + 1)
    }
}

/// Opens the New Page Set dialog. The page set list is shown again once the page set is added.
fn prompt_for_new_page_set(host: &Rc<PageLayoutHost>) {
    let host_for_create = host.clone();
    page_set_intro::show_new_page_set_dialog(
        host.parent_window().as_ref(),
        host.default_name(),
        Rc::new(move |choice| {
            host_for_create.create_page_set(&choice);
            show_page_set_list_screen(&host_for_create);
        }),
    );
}

/// Shows the viewer, or the intro and empty state when no page sets exist.
fn show_page_layout_preview(host: &Rc<PageLayoutHost>, focus: Option<usize>) {
    remember_screen(host.report_id, RememberedScreen::Viewer);
    clear_box_children(&host.root);
    editor::clear_active_page_editor();
    // Leaving the editor drops its undo history.
    editor::discard_edit_history();
    host.input_sender.emit(WorkspaceInput::PageEditHistoryChanged {
        report_id: host.report_id,
        can_undo: false,
        can_redo: false,
        is_dirty: None,
    });

    if host.page_sets.borrow().is_empty() {
        let host_for_create = host.clone();
        let view = page_set_intro::build_empty_view(Rc::new(move |choice| {
            host_for_create.create_page_set(&choice);
            show_page_set_list_screen(&host_for_create);
        }));
        host.root.append(&view);
        return;
    }

    let initial_id = match focus {
        Some(index) => host
            .page_sets
            .borrow()
            .get(index)
            .map(|page_set| page_set.page_id.clone()),
        None => layout_adapter::shown_page_set(host.report_id, &ids_of(&host.page_sets.borrow()))
            .or_else(|| host.initial_page_set_id.clone()),
    };
    // A page set the user opens starts at its first page. Only a rebuilt view goes back to where they were.
    let kept_place = VIEW_PLACES.with(|places| places.borrow_mut().remove(&host.report_id)).filter(|_| focus.is_none());
    let host_for_add = host.clone();
    let (report_id, page_sets) = (host.report_id, host.page_sets.clone());
    let viewer = renderer::grid_viewer::build(renderer::grid_viewer::GridViewerConfig {
        page_sets: host.page_sets.clone(),
        report_title: host.report_title.clone(),
        initial_page_set_id: initial_id,
        initial_place: kept_place,
        on_show_list: Rc::new(move || show_page_set_list_screen(&host_for_add)),
        on_page_set_changed: Rc::new(move |page_set_id| {
            layout_adapter::set_shown_page_set(report_id, &page_set_id, ids_of(&page_sets.borrow()));
        }),
    });
    host.root.append(&viewer);
}

/// Builds the top bar and content area shared by the list and editor screens.
fn screen_shell(host: &Rc<PageLayoutHost>) -> (relm4::gtk::Box, relm4::gtk::Box) {
    clear_box_children(&host.root);
    let breadcrumb = relm4::gtk::Box::new(relm4::gtk::Orientation::Horizontal, 4);
    breadcrumb.set_hexpand(true);
    breadcrumb.set_margin_top(8);
    breadcrumb.set_margin_bottom(8);
    breadcrumb.set_margin_start(16);
    breadcrumb.set_margin_end(16);
    let content_host = relm4::gtk::Box::new(relm4::gtk::Orientation::Vertical, 0);
    content_host.set_hexpand(true);
    content_host.set_vexpand(true);
    host.root.append(&breadcrumb);
    host.root.append(&content_host);
    (breadcrumb, content_host)
}

/// Root of the page layout view: every page set as a card, or the add-a-page-set prompt.
fn show_page_set_list_screen(host: &Rc<PageLayoutHost>) {
    if host.page_sets.borrow().is_empty() {
        show_page_layout_preview(host, None);
        return;
    }
    remember_screen(host.report_id, RememberedScreen::PageSetList);
    let (breadcrumb, content_host) = screen_shell(host);
    let host_for_add = host.clone();
    let host_for_edit = host.clone();
    let host_for_open = host.clone();
    let host_for_empty = host.clone();
    editor::page_sets::show_page_set_list(
        &content_host,
        &breadcrumb,
        host.page_sets.clone(),
        host.report_id,
        host.report_title.clone(),
        host.input_sender.clone(),
        Rc::new(move || prompt_for_new_page_set(&host_for_add)),
        Rc::new(move |index| show_page_set_editor_screen(&host_for_edit, index)),
        Rc::new(move |index| show_page_layout_preview(&host_for_open, Some(index))),
        Rc::new(move || show_page_layout_preview(&host_for_empty, None)),
    );
}

/// Editor for one page set; its close button returns to viewing that page set.
fn show_page_set_editor_screen(host: &Rc<PageLayoutHost>, index: usize) {
    let Some(page_set) = host.page_sets.borrow().get(index).cloned() else {
        show_page_set_list_screen(host);
        return;
    };
    remember_screen(
        host.report_id,
        RememberedScreen::Editor { page_id: page_set.page_id.clone() },
    );
    let (breadcrumb, content_host) = screen_shell(host);
    let host_for_close = host.clone();
    editor::page_sets::show_page_set_editor(
        &content_host,
        &breadcrumb,
        host.page_sets.clone(),
        host.report_id,
        host.report_title.clone(),
        host.editor_behavior.clone(),
        host.input_sender.clone(),
        page_set,
        Rc::new(move || show_page_layout_preview(&host_for_close, Some(index))),
    );
}

/// Removes all child widgets from one GTK box before rebuilding its contents.
fn clear_box_children(container: &relm4::gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{
        LengthV1, PageDefinitionV1, PageObjectKindV1, PageObjectV1, RectV1, ReportAssetsV1, ReportAttachmentsV1,
        WatermarkObjectV1,
    };

    fn flagged_page_set(id: &str) -> layout_adapter::PageSetSummary {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default(id.to_string(), id.to_string())];
        let mut object = PageObjectV1::new(
            format!("w-{id}"),
            id.to_string(),
            RectV1::new(LengthV1::points(0.0), LengthV1::points(0.0), LengthV1::points(10.0), LengthV1::points(10.0)),
            PageObjectKindV1::Watermark(WatermarkObjectV1::new()),
        );
        object.load_info.newer_version = Some(9);
        object.load_info.notes.push("changed".to_string());
        layout.objects = vec![object];
        let runtime = PageLayoutQueryRuntime::from_query_results(&[], &[]);
        layout_adapter::page_sets_from_layout(
            &layout,
            &[],
            &[],
            &runtime,
            &ReportAssetsV1::default(),
            &ReportAttachmentsV1::default(),
            None,
        )
        .remove(0)
    }

    /// A save clears the warnings of every page set, not only the one open in the editor.
    #[test]
    fn saving_clears_the_load_warnings_of_every_page_set_of_the_report() {
        let page_sets = Rc::new(RefCell::new(vec![flagged_page_set("one"), flagged_page_set("two")]));
        let other = Rc::new(RefCell::new(vec![flagged_page_set("elsewhere")]));
        register_page_sets(7001, &page_sets);
        register_page_sets(7002, &other);
        assert!(page_sets.borrow().iter().all(|set| set.objects[0].load_info.is_from_newer_version()));

        clear_page_set_load_warnings(7001);

        assert!(page_sets.borrow().iter().all(|set| !set.objects[0].load_info.has_warnings()));
        assert!(other.borrow()[0].objects[0].load_info.has_warnings(), "another report is not touched");
    }

    #[test]
    fn clearing_for_a_report_with_no_page_layout_view_does_nothing() {
        clear_page_set_load_warnings(7999);
        let dropped = Rc::new(RefCell::new(vec![flagged_page_set("gone")]));
        register_page_sets(7003, &dropped);
        drop(dropped);
        clear_page_set_load_warnings(7003);
    }

    fn layout_of(ids: &[&str], saved_with: Option<&str>) -> PageLayoutV1 {
        PageLayoutV1 {
            page_definitions: ids.iter().map(|id| PageDefinitionV1::new_default(id.to_string(), format!("Set {id}"))).collect(),
            last_page_set_id: saved_with.map(str::to_owned),
            ..PageLayoutV1::default()
        }
    }

    /// Builds the view as the workspace does on every change, and returns its page set drop-down.
    fn built(report_id: u64, layout: &PageLayoutV1) -> (relm4::gtk::Widget, relm4::gtk::DropDown) {
        fn drop_down(widget: &relm4::gtk::Widget) -> Option<relm4::gtk::DropDown> {
            if let Some(found) = widget.downcast_ref::<relm4::gtk::DropDown>()
                && found.selected_item().and_then(|item| item.downcast::<relm4::gtk::StringObject>().ok()).is_some_and(|item| item.string().starts_with("Set "))
            {
                return Some(found.clone());
            }
            let mut child = widget.first_child();
            while let Some(current) = child {
                if let Some(found) = drop_down(&current) {
                    return Some(found);
                }
                child = current.next_sibling();
            }
            None
        }
        let (sender, _receiver) = relm4::channel();
        let view = build_page_layout_widget(
            report_id,
            Some(layout),
            &ReportAssetsV1::default(),
            &ReportAttachmentsV1::default(),
            None,
            "Report",
            &[],
            &[],
            &[],
            &[],
            sender,
        );
        let selector = drop_down(&view).expect("the view has a page set drop-down");
        (view, selector)
    }

    fn chosen(selector: &relm4::gtk::DropDown) -> String {
        let item = selector.selected_item().unwrap().downcast::<relm4::gtk::StringObject>().unwrap();
        item.string().trim_start_matches("Set ").split(' ').next().unwrap().to_owned()
    }

    #[relm4::gtk::test]
    fn the_view_stays_on_the_chosen_page_set_when_it_is_rebuilt() {
        // A report opens on the page set it was saved with.
        let (_view, selector) = built(7101, &layout_of(&["a", "b", "c", "d"], Some("c")));
        assert_eq!(chosen(&selector), "c");
        // Another one is chosen, and the view is rebuilt after changes to the page sets.
        selector.set_selected(1);
        assert_eq!(chosen(&built(7101, &layout_of(&["a", "b", "c", "d"], Some("c"))).1), "b");
        assert_eq!(chosen(&built(7101, &layout_of(&["d", "new", "a", "b", "c"], Some("c"))).1), "b", "added and reordered");
        assert_eq!(chosen(&built(7101, &layout_of(&["d", "new", "a", "c", "e"], Some("d"))).1), "c", "deleted: the next one");
        assert_eq!(chosen(&built(7101, &layout_of(&["d", "new", "a", "c", "e"], Some("d"))).1), "c", "and it stays there");
        assert_eq!(chosen(&built(7101, &layout_of(&["d", "new", "a"], Some("d"))).1), "a", "deleted with all after it: the one before");
    }

    #[relm4::gtk::test]
    fn two_reports_with_the_same_page_set_ids_keep_their_own_choice() {
        let layout = layout_of(&["a", "b", "c"], None);
        let (_first, first) = built(7102, &layout);
        assert_eq!(chosen(&first), "a", "nothing saved: the first page set");
        first.set_selected(2);
        let (_second, second) = built(7103, &layout);
        assert_eq!(chosen(&second), "a", "the other report's choice is not taken over");
        second.set_selected(1);
        assert_eq!(chosen(&built(7102, &layout).1), "c");
        assert_eq!(chosen(&built(7103, &layout).1), "b");
    }

    #[relm4::gtk::test]
    fn a_page_set_shown_on_request_is_the_one_the_view_stays_on() {
        let layout = layout_of(&["a", "b", "c"], None);
        let (_view, _) = built(7104, &layout);
        show_page_set(7104, "c");
        assert_eq!(chosen(&built(7104, &layout).1), "c");
        assert_eq!(chosen(&built(7104, &layout).1), "c");
    }

    /// Lets the window lay itself out and its timers run.
    fn settle(milliseconds: u64) {
        let until = std::time::Instant::now() + std::time::Duration::from_millis(milliseconds);
        while std::time::Instant::now() < until {
            while relm4::gtk::glib::MainContext::default().iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// The scroller of the pages, which is the first one in the view apart from that in the drop-down's list.
    fn page_scroller(widget: &relm4::gtk::Widget) -> Option<relm4::gtk::ScrolledWindow> {
        if widget.is::<relm4::gtk::DropDown>() {
            return None;
        }
        if let Some(found) = widget.downcast_ref::<relm4::gtk::ScrolledWindow>() {
            return Some(found.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = page_scroller(&current) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    #[relm4::gtk::test]
    fn a_rebuilt_view_goes_back_to_the_zoom_and_place_the_user_was_at() {
        let window = relm4::gtk::Window::builder().default_width(900).default_height(700).build();
        let show = |report_id: u64, layout: &PageLayoutV1| {
            keep_view_place(report_id);
            window.set_child(None::<&relm4::gtk::Widget>);
            let (view, selector) = built(report_id, layout);
            window.set_child(Some(&view));
            window.present();
            (page_scroller(&view).unwrap(), selector)
        };
        let at = |scroller: &relm4::gtk::ScrolledWindow| (scroller.hadjustment().value().round(), scroller.vadjustment().value().round());
        let layout = layout_of(&["a", "b", "c"], None);
        let (scroller, _) = show(7105, &layout);
        settle(600);
        for _ in 0..8 {
            assert!(renderer::grid_viewer::zoom_with_wheel(-1.0));
        }
        settle(400);
        scroller.hadjustment().set_value(310.0);
        scroller.vadjustment().set_value(520.0);
        settle(50);
        assert_eq!(at(&scroller), (310.0, 520.0), "there is room to scroll");
        let before = renderer::grid_viewer::current_place().unwrap();

        // Rebuilt twice in a row, the second time before the first has been laid out.
        show(7105, &layout);
        let (scroller, _) = show(7105, &layout_of(&["new", "a", "b", "c"], None));
        settle(600);
        assert_eq!(renderer::grid_viewer::current_place().unwrap(), before);
        assert!(at(&scroller).0 == 310.0 && at(&scroller).1 > 1500.0, "the new page set is above: {:?}", at(&scroller));

        // The page set is deleted: the next one starts as usual, fitted to the window.
        let (_, selector) = show(7105, &layout_of(&["new", "b", "c"], None));
        settle(600);
        assert_eq!(chosen(&selector), "b");
        assert_ne!(renderer::grid_viewer::current_place().unwrap(), before);
        let fitted = renderer::grid_viewer::current_place().unwrap();
        // One that fits still fits after a rebuild.
        show(7105, &layout_of(&["b", "c"], None));
        settle(600);
        assert_eq!(renderer::grid_viewer::current_place().unwrap(), fitted);
        window.destroy();
    }

    /// Shows a report's view in a window of its own, and lets it settle.
    fn shown(report_id: u64, ids: &[&str]) -> (relm4::gtk::Window, relm4::gtk::ScrolledWindow, relm4::gtk::DropDown) {
        let window = relm4::gtk::Window::builder().default_width(900).default_height(700).build();
        let (view, selector) = built(report_id, &layout_of(ids, None));
        window.set_child(Some(&view));
        window.present();
        settle(500);
        (window, page_scroller(&view).unwrap(), selector)
    }

    #[relm4::gtk::test]
    fn scrolling_changes_the_active_page_set_to_the_one_in_the_middle() {
        let (window, scroller, selector) = shown(7106, &["a", "b", "c", "d"]);
        assert_eq!(chosen(&selector), "a");
        let down = scroller.vadjustment();
        let end = down.upper() - down.page_size();
        assert!(end > down.page_size() * 2.0, "all page sets are in one list");
        let mut seen = vec![chosen(&selector)];
        for step in 1..=100 {
            down.set_value(end * f64::from(step) / 100.0);
            seen.push(chosen(&selector));
        }
        seen.dedup();
        assert_eq!(seen, ["a", "b", "c", "d"]);
        assert_eq!(layout_adapter::shown_page_set(7106, &["a", "b", "c", "d"]).as_deref(), Some("d"));
        window.destroy();
    }

    #[relm4::gtk::test]
    fn the_pages_stay_where_they_are_when_they_take_the_keyboard() {
        let (window, scroller, selector) = shown(7110, &["a", "b", "c"]);
        selector.grab_focus();
        scroller.vadjustment().set_value(900.0);
        settle(50);
        let pages = scroller.child().and_then(|viewport| viewport.first_child()).unwrap();
        assert!(pages.grab_focus());
        settle(100);
        assert_eq!(scroller.vadjustment().value(), 900.0);
        window.destroy();
    }

    #[relm4::gtk::test]
    fn choosing_a_page_set_scrolls_to_it_without_passing_through_the_others() {
        let (window, scroller, selector) = shown(7107, &["a", "b", "c", "d", "e", "f"]);
        let zoom = renderer::grid_viewer::current_place().unwrap();
        let passed = Rc::new(RefCell::new(Vec::new()));
        let record = passed.clone();
        selector.connect_selected_notify(move |selector| record.borrow_mut().push(chosen(selector)));
        selector.set_selected(5);
        settle(600);
        assert_eq!(*passed.borrow(), ["f"]);
        let down = scroller.vadjustment();
        // A page that fits has 34 pixels more space below it than it needs to be in the middle.
        assert_eq!((down.upper() - down.page_size() - down.value()).round(), 34.0, "the last page is in the middle");
        // Another one is chosen while the view is still on its way.
        selector.set_selected(1);
        settle(100);
        selector.set_selected(3);
        settle(600);
        assert_eq!(*passed.borrow(), ["f", "b", "d"]);
        let place = renderer::grid_viewer::current_place().unwrap();
        // The same zoom, with the page in the middle.
        selector.set_selected(0);
        settle(600);
        assert_eq!(renderer::grid_viewer::current_place().unwrap(), zoom);
        assert_ne!(place, zoom);
        window.destroy();
    }

    #[relm4::gtk::test]
    fn one_page_at_a_time_also_goes_through_all_page_sets() {
        let (window, _, selector) = shown(7108, &["a", "b", "c"]);
        renderer::grid_viewer::set_view_options(|options| options.single = true);
        selector.set_selected(2);
        settle(400);
        assert_eq!(chosen(&selector), "c");
        // Back in the list, it is still at the same page.
        renderer::grid_viewer::set_view_options(|options| options.single = false);
        settle(400);
        assert_eq!(chosen(&selector), "c");
        window.destroy();
    }

    #[relm4::gtk::test]
    fn a_view_opens_at_the_page_set_viewed_last() {
        layout_adapter::set_shown_page_set(7109, "c", vec!["a".into(), "b".into(), "c".into()]);
        let (window, scroller, selector) = shown(7109, &["a", "b", "c"]);
        assert_eq!(chosen(&selector), "c");
        let down = scroller.vadjustment();
        // A page that fits has 34 pixels more space below it than it needs to be in the middle.
        assert_eq!((down.upper() - down.page_size() - down.value()).round(), 34.0, "the last page is in the middle");
        // The window changes size: the page still fits, and is still the one shown.
        window.set_default_size(1300, 900);
        settle(500);
        assert_eq!(chosen(&selector), "c");
        window.destroy();
    }

    #[relm4::gtk::test]
    fn a_fitted_page_fills_a_large_window_except_for_its_heading() {
        fn fit_button(widget: &relm4::gtk::Widget) -> Option<relm4::gtk::ToggleButton> {
            if widget.tooltip_text().is_some_and(|text| text == "Zoom to fit the whole page") {
                return widget.clone().downcast().ok();
            }
            let mut child = widget.first_child();
            while let Some(current) = child {
                if let Some(found) = fit_button(&current) {
                    return Some(found);
                }
                child = current.next_sibling();
            }
            None
        }
        let window = relm4::gtk::Window::builder().default_width(1500).default_height(950).build();
        let mut layout = layout_of(&["a", "b", "c"], None);
        let mut landscape = layout.page_setup.clone();
        landscape.orientation = crate::state::PageOrientationV1::Landscape;
        layout.page_definitions[1].setup = Some(landscape);
        let (view, selector) = built(7111, &layout);
        window.set_child(Some(&view));
        window.present();
        settle(500);
        let scroller = page_scroller(&view).unwrap();
        let fitted = |width: f64, height: f64| {
            ((f64::from(scroller.width()) - 76.0) / width).min((f64::from(scroller.height()) - 76.0) / height)
        };
        // The canvas has two upright pages and one on its side, the space between them, and the margins above and below.
        let zoom = || (scroller.vadjustment().upper() - 72.0 * 2.0 - 84.0 * 2.0) / (792.0 * 2.0 + 612.0);
        assert!((zoom() - fitted(612.0, 792.0)).abs() < 0.01, "{}", zoom());
        // The zoom stays when another page set is chosen, and the button fits that one although it is on already.
        selector.set_selected(1);
        settle(500);
        assert!((zoom() - fitted(612.0, 792.0)).abs() < 0.01, "{}", zoom());
        let button = fit_button(&view).unwrap();
        button.emit_clicked();
        settle(200);
        assert!(button.is_active() && chosen(&selector) == "b");
        assert!((zoom() - fitted(792.0, 612.0)).abs() < 0.01, "{}", zoom());
        window.destroy();
    }
}
