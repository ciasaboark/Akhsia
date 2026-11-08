use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::browser::{build as build_page_set_browser, install_edit_handler};
use crate::state::{PageLayoutV1, PageObjectV1};
use crate::ui::WorkspaceInput;
use crate::ui::workspace::page_layout::common::layout_adapter::{
    PageSetSummary, recompute_page_count_for_page_set,
};
use crate::ui::workspace::page_layout::editor::{self, EditorBehaviorState, EditorInputProfile};

/// Shows the page-set browser and makes the breadcrumb represent the top-level view.
pub(crate) fn show_page_set_list(
    content_host: &gtk::Box,
    breadcrumb: &gtk::Box,
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_id: u64,
    report_title: String,
    editor_behavior: Rc<RefCell<EditorBehaviorState>>,
    input_sender: relm4::Sender<WorkspaceInput>,
    on_add_page_set: Rc<dyn Fn()>,
    on_close_page_layout: Rc<dyn Fn()>,
) {
    clear_box_children(content_host);
    editor::clear_active_page_editor();
    input_sender.emit(WorkspaceInput::PageEditHistoryChanged {
        report_id,
        can_undo: false,
        can_redo: false,
        is_dirty: None,
    });
    show_page_set_list_breadcrumb(
        breadcrumb,
        on_add_page_set.clone(),
        on_close_page_layout.clone(),
    );

    let content_host_for_edit = content_host.clone();
    let breadcrumb_for_edit = breadcrumb.clone();
    let page_sets_for_edit = page_sets.clone();
    let report_title_for_edit = report_title.clone();
    let input_sender_for_edit = input_sender.clone();
    let content = build_page_set_browser(page_sets, report_id, &report_title, input_sender.clone());
    content.set_hexpand(true);
    content.set_vexpand(true);
    install_edit_handler(&content, move |page_set| {
        show_page_set_editor(
            &content_host_for_edit,
            &breadcrumb_for_edit,
            page_sets_for_edit.clone(),
            report_id,
            report_title_for_edit.clone(),
            editor_behavior.clone(),
            input_sender_for_edit.clone(),
            page_set,
            on_add_page_set.clone(),
            on_close_page_layout.clone(),
        );
    });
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
    on_add_page_set: Rc<dyn Fn()>,
    on_close_page_layout: Rc<dyn Fn()>,
) {
    clear_box_children(content_host);
    show_page_set_editor_breadcrumb(
        breadcrumb,
        content_host.clone(),
        page_sets.clone(),
        report_id,
        report_title.clone(),
        editor_behavior.clone(),
        input_sender.clone(),
        &page_set.name,
        on_add_page_set,
        on_close_page_layout,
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

    let editor = editor::build(
        page_set,
        report_id,
        &report_title,
        editor_behavior,
        EditorInputProfile::default(),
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
            page.query_name = Some(page_set.query_name.clone());
            page
        })
        .collect();
    layout.objects = page_sets
        .iter()
        .flat_map(|page_set| page_set.objects.iter().cloned())
        .collect();
    layout
}

/// Renders the breadcrumb for the top-level page-set browser.
fn show_page_set_list_breadcrumb(
    breadcrumb: &gtk::Box,
    on_add_page_set: Rc<dyn Fn()>,
    on_close_page_layout: Rc<dyn Fn()>,
) {
    clear_box_children(breadcrumb);

    let close_button = gtk::Button::new();
    close_button.set_tooltip_text(Some("Return to the page-layout preview"));
    close_button.set_child(Some(&gtk::Image::from_icon_name("window-close-symbolic")));
    close_button.connect_clicked(move |_| {
        on_close_page_layout();
    });
    breadcrumb.append(&close_button);

    let page_sets = build_breadcrumb_button("Page Sets");
    page_sets.set_sensitive(false);
    breadcrumb.append(&page_sets);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    breadcrumb.append(&spacer);

    let add_button = gtk::Button::with_label("Add Page Set");
    add_button.connect_clicked(move |_| {
        on_add_page_set();
    });
    breadcrumb.append(&add_button);
}

/// Renders the breadcrumb for the page-set editor.
fn show_page_set_editor_breadcrumb(
    breadcrumb: &gtk::Box,
    content_host: gtk::Box,
    page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    report_id: u64,
    report_title: String,
    editor_behavior: Rc<RefCell<editor::EditorBehaviorState>>,
    input_sender: relm4::Sender<WorkspaceInput>,
    page_set_name: &str,
    on_add_page_set: Rc<dyn Fn()>,
    on_close_page_layout: Rc<dyn Fn()>,
) {
    clear_box_children(breadcrumb);

    let close_button = gtk::Button::new();
    close_button.set_tooltip_text(Some("Return to the page-set preview"));
    close_button.set_child(Some(&gtk::Image::from_icon_name("window-close-symbolic")));
    let on_close_page_layout_for_close = on_close_page_layout.clone();
    close_button.connect_clicked(move |_| {
        on_close_page_layout_for_close();
    });
    breadcrumb.append(&close_button);

    let page_sets_button = build_breadcrumb_button("Page Sets");
    let breadcrumb_for_click = breadcrumb.clone();
    let editor_behavior_for_click = editor_behavior.clone();
    let on_add_page_set_for_click = on_add_page_set.clone();
    let on_close_page_layout_for_click = on_close_page_layout.clone();
    page_sets_button.connect_clicked(move |_| {
        show_page_set_list(
            &content_host,
            &breadcrumb_for_click,
            page_sets.clone(),
            report_id,
            report_title.clone(),
            editor_behavior_for_click.clone(),
            input_sender.clone(),
            on_add_page_set_for_click.clone(),
            on_close_page_layout_for_click.clone(),
        );
    });
    breadcrumb.append(&page_sets_button);
    breadcrumb.append(&build_breadcrumb_separator());

    let editing_label = gtk::Label::new(Some(&format!("Editing {}", page_set_name)));
    editing_label.add_css_class("page-layout-breadcrumb-current");
    editing_label.set_xalign(0.0);
    breadcrumb.append(&editing_label);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    breadcrumb.append(&spacer);

    let behavior_toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    behavior_toolbar.add_css_class("linked");

    let editor_behavior_snapshot = editor_behavior.borrow().clone();
    behavior_toolbar.append(&build_editor_behavior_toggle(
        "Grid",
        "Show the page grid overlay",
        editor_behavior_snapshot.show_grid_overlay,
        editor_behavior.clone(),
        "grid overlay toggle",
        move |behavior, active| {
            behavior.show_grid_overlay = active;
        },
    ));
    behavior_toolbar.append(&build_editor_behavior_toggle(
        "Snap Grid",
        "Snap objects to the page grid",
        editor_behavior_snapshot.snap_to_grid,
        editor_behavior.clone(),
        "grid snap toggle",
        move |behavior, active| {
            behavior.snap_to_grid = active;
        },
    ));
    behavior_toolbar.append(&build_editor_behavior_toggle(
        "Snap Objects",
        "Snap moving and resizing objects to nearby edges",
        editor_behavior_snapshot.snap_to_objects,
        editor_behavior.clone(),
        "object snap toggle",
        move |behavior, active| {
            behavior.snap_to_objects = active;
        },
    ));
    behavior_toolbar.append(&build_editor_behavior_toggle(
        "Snap Margins",
        "Snap objects to the page margin guides",
        editor_behavior_snapshot.snap_to_margins,
        editor_behavior.clone(),
        "margin snap toggle",
        move |behavior, active| {
            behavior.snap_to_margins = active;
        },
    ));
    breadcrumb.append(&behavior_toolbar);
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

/// Builds one toggle button used by the page-set editor toolbar.
fn build_editor_behavior_toggle(
    label: &str,
    tooltip: &str,
    active: bool,
    editor_behavior: Rc<RefCell<editor::EditorBehaviorState>>,
    change_label: &'static str,
    update: impl Fn(&mut editor::EditorBehaviorState, bool) + Clone + 'static,
) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::with_label(label);
    button.set_tooltip_text(Some(tooltip));
    button.set_active(active);
    button.connect_toggled(move |button| {
        let Ok(mut behavior) = editor_behavior.try_borrow_mut() else {
            log::error!(
                "{change_label} was not recorded: page-set editor behavior was already borrowed"
            );
            return;
        };
        let active = button.is_active();
        update(&mut behavior, active);
        drop(behavior);
        editor::queue_active_page_editor_redraw();
    });
    button
}

/// Removes all child widgets from a GTK box.
fn clear_box_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}
