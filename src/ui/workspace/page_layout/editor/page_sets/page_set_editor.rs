use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::browser::build as build_page_set_browser;
use crate::state::{PageLayoutV1, PageObjectV1};
use crate::ui::WorkspaceInput;
use crate::ui::workspace::page_layout::common::layout_adapter::{
    PageSetSummary, recompute_page_count_for_page_set,
};
use crate::ui::workspace::page_layout::editor::{self, EditorBehaviorState, EditorInputProfile};

/// Shows the page-set list (the root of the page layout view).
///
/// Double-clicking a card opens it in the viewer; the details panel's Edit button opens
/// the editor.
pub(crate) fn show_page_set_list(
    content_host: &gtk::Box,
    breadcrumb: &gtk::Box,
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_id: u64,
    report_title: String,
    input_sender: relm4::Sender<WorkspaceInput>,
    on_add_page_set: Rc<dyn Fn()>,
    on_edit: Rc<dyn Fn(usize)>,
    on_open: Rc<dyn Fn(usize)>,
    on_emptied: Rc<dyn Fn()>,
) {
    clear_box_children(content_host);
    editor::clear_active_page_editor();
    // Leaving the editor drops its undo history.
    editor::discard_edit_history();
    input_sender.emit(WorkspaceInput::PageEditHistoryChanged {
        report_id,
        can_undo: false,
        can_redo: false,
        is_dirty: None,
    });
    clear_box_children(breadcrumb);
    // The toolbar: the view's title, a divider, then its actions. The buttons are text only, as
    // GNOME recommends for buttons outside a header bar.
    let title = gtk::Label::new(Some("Page Sets"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    breadcrumb.append(&title);
    let divider = gtk::Separator::new(gtk::Orientation::Vertical);
    divider.set_margin_start(12);
    divider.set_margin_end(12);
    divider.set_margin_top(4);
    divider.set_margin_bottom(4);
    breadcrumb.append(&divider);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let add_button = gtk::Button::with_label("Add Page Set");
    add_button.connect_clicked(move |_| on_add_page_set());
    actions.append(&add_button);
    let templates_button = gtk::Button::with_label("Manage Templates");
    templates_button.set_tooltip_text(Some("Browse, search and delete your saved page set templates"));
    templates_button.connect_clicked(move |button| open_template_manager(button));
    actions.append(&templates_button);
    breadcrumb.append(&actions);
    crate::ui::toolbar_dividers::keep_dividers_single(breadcrumb);

    let content = build_page_set_browser(page_sets, report_id, &report_title, input_sender, on_edit, on_open, on_emptied);
    content.set_hexpand(true);
    content.set_vexpand(true);
    content_host.append(&content);
}

/// Shows the editor for one page set and makes the top breadcrumb navigate back to page sets.
pub(crate) fn show_page_set_editor(
    content_host: &gtk::Box,
    breadcrumb: &gtk::Box,
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_id: u64,
    report_title: String,
    editor_behavior: Rc<RefCell<EditorBehaviorState>>,
    input_sender: relm4::Sender<WorkspaceInput>,
    page_set: PageSetSummary,
    on_close_editor: Rc<dyn Fn()>,
) {
    clear_box_children(content_host);
    show_page_set_editor_breadcrumb(
        breadcrumb,
        editor_behavior.clone(),
        &page_set.name,
        page_sets.clone(),
        page_set.page_id.clone(),
        on_close_editor,
    );

    let layout_page_sets = page_sets.clone();
    let layout_input_sender = input_sender.clone();
    let on_objects_changed = move |page_id: String, objects: Vec<PageObjectV1>| {
        update_page_set_objects(&layout_page_sets, &page_id, objects);
        layout_input_sender.emit(WorkspaceInput::PageLayoutChanged {
            report_id,
            page_layout: page_layout_from_page_sets(&layout_page_sets.borrow()),
        });
    };

    let (editor, _handle) = editor::build(
        page_set,
        report_id,
        &report_title,
        editor_behavior,
        EditorInputProfile::default(),
        editor::EditorMode::Report,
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
    objects: Vec<PageObjectV1>,
) {
    if let Some(page_set) = page_sets
        .borrow_mut()
        .iter_mut()
        .find(|page_set| page_set.page_id == page_id)
    {
        page_set.objects = objects;
        recompute_page_count_for_page_set(page_set);
    }
}

/// Rebuilds the concrete persisted page layout from current page-set summaries.
pub(crate) fn page_layout_from_page_sets(page_sets: &[PageSetSummary]) -> PageLayoutV1 {
    let mut layout = PageLayoutV1::default();
    if let Some(first_page_set) = page_sets.first() {
        layout.page_setup = first_page_set.setup.clone();
    }
    layout.last_page_set_id = crate::ui::workspace::page_layout::common::layout_adapter::last_page_set_id();
    layout.page_definitions = page_sets
        .iter()
        .map(|page_set| {
            let mut page = page_set.page.clone();
            page.setup = Some(page_set.setup.clone());
            if !page_set.query_uuid.is_nil() {
                page.query_id = Some(page_set.query_uuid.to_string());
            }
            page
        })
        .collect();
    layout.objects = page_sets
        .iter()
        .flat_map(|page_set| page_set.objects.iter().cloned())
        .collect();
    layout
}

/// Renders the editor's top bar: what is being edited, the snap toggles, and a close button.
fn show_page_set_editor_breadcrumb(
    breadcrumb: &gtk::Box,
    editor_behavior: Rc<RefCell<editor::EditorBehaviorState>>,
    page_set_name: &str,
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    page_id: String,
    on_close_editor: Rc<dyn Fn()>,
) {
    clear_box_children(breadcrumb);

    let close_button = gtk::Button::new();
    close_button.set_tooltip_text(Some("Close the editor and return to the page set"));
    close_button.set_child(Some(&gtk::Image::from_icon_name("window-close-symbolic")));
    close_button.set_margin_end(8);
    close_button.connect_clicked(move |_| on_close_editor());
    breadcrumb.append(&close_button);

    let editing_label = gtk::Label::new(Some(&format!("Editing '{}'", page_set_name)));
    editing_label.add_css_class("page-layout-breadcrumb-current");
    editing_label.set_xalign(0.0);
    breadcrumb.append(&editing_label);

    // The toggle groups follow the title from the left, set off from it by a divider.
    let divider = gtk::Separator::new(gtk::Orientation::Vertical);
    divider.set_margin_start(12);
    divider.set_margin_end(12);
    divider.set_margin_top(4);
    divider.set_margin_bottom(4);
    breadcrumb.append(&divider);

    let (view_group, snap_group) = build_editor_toggle_groups(editor_behavior);
    breadcrumb.append(&view_group);
    breadcrumb.append(&snap_group);

    // Saving as a template is on its own at the far right, away from the editing tools. It saves
    // the page set as it is in the editor now, whether or not the report has been saved.
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    breadcrumb.append(&spacer);
    let template_button = gtk::Button::with_label("Save as Template");
    template_button.set_tooltip_text(Some("Save this page set as a template you can reuse"));
    template_button.connect_clicked(move |button| {
        let current = page_sets.borrow().iter().find(|page_set| page_set.page_id == page_id).cloned();
        if let Some(page_set) = current {
            save_page_set_as_template(button, page_set);
        }
    });
    breadcrumb.append(&template_button);
    crate::ui::toolbar_dividers::keep_dividers_single(breadcrumb);
}

/// Builds the editor's two groups of toggles: what the editor shows, and what objects snap to.
pub(crate) fn build_editor_toggle_groups(
    editor_behavior: Rc<RefCell<editor::EditorBehaviorState>>,
) -> (gtk::Box, gtk::Box) {
    // Two groups: what the editor shows, and what objects snap to.
    let view_group = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    view_group.add_css_class("linked");
    let snap_group = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    snap_group.add_css_class("linked");
    snap_group.set_margin_start(12);

    let editor_behavior_snapshot = editor_behavior.borrow().clone();
    view_group.append(&build_editor_behavior_toggle(
        "show-margins-symbolic",
        "Show the page margins as corner marks",
        editor_behavior_snapshot.show_margins,
        editor_behavior.clone(),
        "margin guide toggle",
        move |behavior, active| {
            behavior.show_margins = active;
        },
    ));
    view_group.append(&build_editor_behavior_toggle(
        "show-grid-symbolic",
        "Show the page grid overlay",
        editor_behavior_snapshot.show_grid_overlay,
        editor_behavior.clone(),
        "grid overlay toggle",
        move |behavior, active| {
            behavior.show_grid_overlay = active;
        },
    ));
    snap_group.append(&build_editor_behavior_toggle(
        "snap-to-margin-symbolic",
        "Snap objects to the page margin guides",
        editor_behavior_snapshot.snap_to_margins,
        editor_behavior.clone(),
        "margin snap toggle",
        move |behavior, active| {
            behavior.snap_to_margins = active;
        },
    ));
    snap_group.append(&build_editor_behavior_toggle(
        "snap-to-grid-symbolic",
        "Snap objects to the page grid",
        editor_behavior_snapshot.snap_to_grid,
        editor_behavior.clone(),
        "grid snap toggle",
        move |behavior, active| {
            behavior.snap_to_grid = active;
        },
    ));
    snap_group.append(&build_editor_behavior_toggle(
        "snap-to-object-symbolic",
        "Snap moving and resizing objects to nearby edges",
        editor_behavior_snapshot.snap_to_objects,
        editor_behavior.clone(),
        "object snap toggle",
        move |behavior, active| {
            behavior.snap_to_objects = active;
        },
    ));
    (view_group, snap_group)
}

/// Builds one toggle button used by the page-set editor toolbar.
fn build_editor_behavior_toggle(
    icon_name: &str,
    tooltip: &str,
    active: bool,
    editor_behavior: Rc<RefCell<editor::EditorBehaviorState>>,
    change_label: &'static str,
    update: impl Fn(&mut editor::EditorBehaviorState, bool) + Clone + 'static,
) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.set_icon_name(icon_name);
    button.set_tooltip_text(Some(tooltip));
    button.set_active(active);
    button.connect_toggled(move |button| {
        let Ok(mut behavior) = editor_behavior.try_borrow_mut() else {
            log::error!(
                "{change_label} was not recorded: page-set editor behavior was already borrowed"
            );
            crate::crash_reporting::report("page_set_editor.borrowed", "change");
            return;
        };
        let active = button.is_active();
        update(&mut behavior, active);
        drop(behavior);
        editor::queue_active_page_editor_redraw();
    });
    button
}

/// Opens Save as Template for a page set, as it is in memory. When Reveal is checked, the new
/// template is shown in the Manage Templates window afterwards.
pub(crate) fn save_page_set_as_template(anchor: &impl IsA<gtk::Widget>, page_set: PageSetSummary) {
    let parent = anchor.root().and_then(|root| root.downcast::<gtk::Window>().ok());
    let reveal_parent = parent.clone();
    crate::ui::workspace::page_layout::editor::windows::save_template_dialog::show_save_as_template_dialog(
        parent.as_ref(),
        page_set,
        "",
        move |path, reveal| {
            if reveal {
                crate::ui::templates_window::open(reveal_parent.as_ref(), Some(&path));
            }
        },
    );
}

/// Opens the Manage Templates window.
pub(crate) fn open_template_manager(anchor: &impl IsA<gtk::Widget>) {
    let parent = anchor.root().and_then(|root| root.downcast::<gtk::Window>().ok());
    crate::ui::templates_window::open(parent.as_ref(), None);
}

/// Removes all child widgets from a GTK box.
fn clear_box_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}
