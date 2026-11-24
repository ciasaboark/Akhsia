use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::state::{
    EditHistory, PageFrameV1, PageObjectKindV1, PageObjectV1, ReportAssetsV1, ReportAttachmentsV1,
};
use crate::ui::workspace::page_layout::common::geometry::length_to_points;
use crate::ui::workspace::page_layout::editor::widgets::chart::build_chart_inspector;
use crate::ui::workspace::page_layout::editor::widgets::current_date::build_current_date_inspector;
use crate::ui::workspace::page_layout::editor::widgets::image::build_image_frame_inspector;
use crate::ui::workspace::page_layout::editor::widgets::line::build_line_inspector;
use crate::ui::workspace::page_layout::editor::widgets::query_table::selection::build_query_table_inspector_for_selection;
use crate::ui::workspace::page_layout::editor::widgets::text::build_text_frame_inspector;
use crate::ui::workspace::page_layout::editor::widgets::watermark::build_watermark_inspector;

use super::panel_rows::{append_footer, card_column, panel_title};
use super::selection::{SelectionPropertyStateV1, SelectionState};
use super::{EditorViewportState, PageEditorEdit, record_page_editor_edit, record_page_editor_edits, set_object_frame};

/// Shows the empty editor sidebar when no editable object is selected.
pub(crate) fn show_empty_inspector(host: &gtk::Box) {
    clear_box_children(host);
    let status = adw::StatusPage::builder()
        .icon_name("edit-select-all-symbolic")
        .title("No Selection")
        .description("Select a page object to edit it.")
        .vexpand(true)
        .build();
    status.add_css_class("compact");
    host.append(&status);
}

/// Shows the right-side inspector for the selected page object.
pub(crate) fn show_selected_object_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    assets: Rc<RefCell<ReportAssetsV1>>,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    canvas: gtk::DrawingArea,
) {
    clear_box_children(host);
    let selected_targets = selection_state.borrow().selected_targets().to_vec();
    let Some(primary_target) = selected_targets.first().cloned() else {
        show_empty_inspector(host);
        return;
    };

    let widget_ids = super::selection::selected_widget_ids(&selection_state.borrow());
    if widget_ids.len() > 1 {
        show_multi_object_inspector(
            host,
            state,
            objects,
            selection_state,
            assets,
            assets_changed,
            history,
            history_changed,
            objects_changed,
            widget_ids,
            canvas,
        );
        return;
    }

    let object_id = primary_target.widget_id().to_string();
    let object_snapshot = objects
        .borrow()
        .iter()
        .find(|object| object.id == object_id)
        .cloned();
    let Some(object) = object_snapshot else {
        show_empty_inspector(host);
        return;
    };

    let object_frame = object.frame.clone();
    let lock_context = (
        object.id.clone(),
        object.page_id.clone(),
        object.locked,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        canvas.clone(),
    );
    match object.kind {
        PageObjectKindV1::QueryTable(query_table) => {
            build_query_table_inspector_for_selection(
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
                object.id,
                object_frame,
                query_table,
                canvas,
                selected_targets,
                &primary_target,
            );
        }
        PageObjectKindV1::TextFrame(text_frame) => {
            build_text_frame_inspector(
                host,
                state,
                objects,
                selection_state,
                history,
                history_changed,
                objects_changed,
                object.id,
                object_frame,
                text_frame,
                canvas,
            );
        }
        PageObjectKindV1::Chart(chart) => {
            // A component chosen in the page components list has a panel of its own.
            let (component, series_id, entry, group) = match &primary_target {
                super::selection::SelectionTargetV1::SubComponent { component_id, .. } => (
                    super::widget_tree::chart_component_of_row_id(component_id),
                    super::widget_tree::chart_series_of_row_id(component_id)
                        .or_else(|| super::widget_tree::chart_more_of_row_id(component_id))
                        .map(str::to_string),
                    super::widget_tree::chart_entry_of_row_id(component_id).map(|(series, key)| (series.to_string(), key.to_string())),
                    super::widget_tree::chart_group_of_row_id(component_id),
                ),
                super::selection::SelectionTargetV1::Widget { .. } => (None, None, None, None),
            };
            build_chart_inspector(
                host,
                state,
                objects,
                selection_state,
                history,
                history_changed,
                objects_changed,
                object.id,
                object_frame,
                chart,
                component,
                series_id,
                entry,
                group,
                canvas,
            );
        }
        PageObjectKindV1::CurrentDate(current_date) => {
            build_current_date_inspector(
                host,
                state,
                objects,
                selection_state,
                history,
                history_changed,
                objects_changed,
                object.id,
                object_frame,
                current_date,
                canvas,
            );
        }
        PageObjectKindV1::Watermark(watermark) => {
            build_watermark_inspector(
                host,
                state,
                objects,
                selection_state,
                history,
                history_changed,
                objects_changed,
                object.id,
                object_frame,
                watermark,
                canvas,
            );
        }
        PageObjectKindV1::ImageFrame(image_frame) => {
            let attachments = attachments.clone();
            build_image_frame_inspector(
                host,
                state,
                objects,
                selection_state,
                assets,
                attachments,
                report_file_path.as_deref(),
                assets_changed,
                attachments_changed,
                history,
                history_changed,
                objects_changed,
                object.id,
                object_frame,
                image_frame,
                canvas,
            );
        }
        PageObjectKindV1::Line(line) => {
            build_line_inspector(
                host,
                state,
                objects,
                selection_state,
                history,
                history_changed,
                objects_changed,
                object.id,
                line,
                canvas,
            );
        }
        PageObjectKindV1::Unknown(unknown) => build_unknown_widget_inspector(host, &unknown.type_name),
    }
    add_lock_header(host, lock_context);
    add_load_warnings(host, &object.load_info);
}

/// What the inspector says about a widget this build does not know.
fn build_unknown_widget_inspector(host: &gtk::Box, type_name: &str) {
    clear_box_children(host);
    let content = card_column();
    content.append(&panel_title("Unknown Widget"));
    let detail = if type_name.is_empty() {
        String::from("This report has a widget that has no type, so it cannot be shown.")
    } else {
        format!(
            "This report was written with a newer version of the application that has a \u{201c}{type_name}\u{201d} widget. \
             This version cannot draw or edit it."
        )
    };
    let group = adw::PreferencesGroup::builder()
        .description(gtk::glib::markup_escape_text(&detail))
        .build();
    let saving = adw::ActionRow::builder()
        .title("Kept when saved")
        .subtitle("It is kept as it is when the report is saved, but it will not appear when the report is printed or exported.")
        .subtitle_lines(0)
        .build();
    group.add(&saving);
    content.append(&group);
    host.append(&content);
}

/// Puts the warnings from loading a widget at the top of its panel, below the header: a button
/// that lists what was changed while the widget's saved settings were brought up to date, and a
/// notice when the widget was saved by a newer version.
fn add_load_warnings(host: &gtk::Box, info: &crate::state::WidgetLoadInfoV1) {
    if !info.has_warnings() {
        return;
    }
    let Some(header) = host.first_child() else { return };
    let warnings = gtk::Box::new(gtk::Orientation::Vertical, 6);
    warnings.set_margin_top(8);
    warnings.set_margin_start(14);
    warnings.set_margin_end(14);
    warnings.add_css_class("page-layout-load-warnings");

    if info.is_from_newer_version() {
        let notice = gtk::Label::new(Some(NEWER_WIDGET_WARNING));
        notice.set_wrap(true);
        notice.set_xalign(0.0);
        notice.add_css_class("warning");
        warnings.append(&notice);
    }
    if !info.notes.is_empty() {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let label = gtk::Label::new(Some("Upgrade warnings"));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.add_css_class("warning");
        row.append(&label);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        list.set_margin_top(8);
        list.set_margin_bottom(8);
        list.set_margin_start(10);
        list.set_margin_end(10);
        for note in &info.notes {
            let line = gtk::Label::new(Some(note));
            line.set_wrap(true);
            line.set_max_width_chars(40);
            line.set_xalign(0.0);
            list.append(&line);
        }
        let popover = gtk::Popover::new();
        popover.set_child(Some(&list));
        let button = gtk::MenuButton::new();
        button.set_icon_name("dialog-information-symbolic");
        button.add_css_class("flat");
        button.set_tooltip_text(Some("What changed when this widget was brought up to date"));
        button.set_popover(Some(&popover));
        row.append(&button);
        warnings.append(&row);
    }
    host.insert_child_after(&warnings, Some(&header));
}

/// What the panel says about a widget that came from a newer version of the application.
pub(crate) const NEWER_WIDGET_WARNING: &str =
    "Warning, this report was written with a newer version of the application. Saving this file might result in a loss of data.";

/// What the lock header needs: the widget's ID, its page, whether it is locked, and the editor's
/// shared state.
type LockContext = (
    String,
    String,
    bool,
    Rc<RefCell<Vec<PageObjectV1>>>,
    Rc<RefCell<EditHistory<PageEditorEdit>>>,
    Rc<dyn Fn(bool, bool, bool)>,
    Rc<dyn Fn()>,
    gtk::DrawingArea,
);

/// Widget name of the breadcrumb a sub-component inspector shows; the panel header adopts it.
pub(crate) const BREADCRUMB_NAME: &str = "inspector-breadcrumb";

/// Returns the first descendant with the given widget name.
fn find_by_name(widget: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if widget.widget_name() == name {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = find_by_name(&current, name) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

/// Returns the first label with the `heading` style inside a widget.
fn find_heading_label(widget: &gtk::Widget) -> Option<gtk::Label> {
    if let Some(label) = widget.downcast_ref::<gtk::Label>()
        && label.has_css_class("heading")
    {
        return Some(label.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = find_heading_label(&current) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

/// Puts the header above a widget's inspector: its type on the left and the lock on the right.
///
/// The header stays usable when the widget is locked; everything below it, the details and the
/// buttons including Delete, is disabled.
fn add_lock_header(host: &gtk::Box, context: LockContext) {
    let (object_id, page_id, locked, objects, history, history_changed, objects_changed, canvas) = context;
    let Some(content) = host.first_child() else { return };
    // A sub-component's inspector brings a breadcrumb back to its widget, which takes the
    // header's place. Otherwise the inspector's own type heading moves up into the header.
    let breadcrumb = find_by_name(&content, BREADCRUMB_NAME).inspect(|breadcrumb| {
        if let Some(parent) = breadcrumb.parent().and_then(|parent| parent.downcast::<gtk::Box>().ok()) {
            parent.remove(breadcrumb);
        }
    });
    let title = if breadcrumb.is_some() {
        None
    } else {
        find_heading_label(&content).map(|label| {
            label.set_visible(false);
            label.text().to_string()
        })
    };
    host.remove(&content);

    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header.set_margin_top(14);
    header.set_margin_start(14);
    header.set_margin_end(14);
    let is_sub_component = breadcrumb.is_some();
    match breadcrumb {
        Some(breadcrumb) => {
            breadcrumb.set_hexpand(true);
            header.append(&breadcrumb);
        }
        None => {
            let type_label = gtk::Label::new(Some(title.as_deref().unwrap_or("Widget")));
            type_label.add_css_class("heading");
            type_label.set_xalign(0.0);
            type_label.set_hexpand(true);
            type_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            header.append(&type_label);
        }
    }
    let lock = gtk::ToggleButton::new();
    lock.add_css_class("flat");
    lock.set_active(locked);
    let show_state = |button: &gtk::ToggleButton, locked: bool| {
        button.set_icon_name(if locked { "state-locked-symbolic" } else { "state-unlocked-symbolic" });
        button.set_tooltip_text(Some(if locked {
            "Locked: the widget cannot be moved, changed or deleted. Click to unlock."
        } else {
            "Unlocked. Click to lock the widget in place."
        }));
    };
    show_state(&lock, locked);
    content.set_sensitive(!locked);
    if is_sub_component {
        // The state shows, but only the whole widget can be locked or unlocked.
        lock.set_sensitive(false);
        lock.set_tooltip_text(Some(if locked {
            "Locked. Select the whole widget to unlock it."
        } else {
            "Select the whole widget to lock it."
        }));
    }
    {
        let content = content.clone();
        lock.connect_toggled(move |button| {
            let after = button.is_active();
            show_state(button, after);
            content.set_sensitive(!after);
            let before = objects
                .borrow()
                .iter()
                .find(|object| object.id == object_id)
                .map(|object| object.locked);
            if before == Some(after) || before.is_none() {
                return;
            }
            super::set_object_locked(&objects, &object_id, after);
            record_page_editor_edit(
                &history,
                &history_changed,
                PageEditorEdit::SetLocked {
                    page_id: page_id.clone(),
                    object_id: object_id.clone(),
                    before: !after,
                    after,
                },
            );
            objects_changed();
            canvas.queue_draw();
        });
    }
    header.append(&lock);
    host.append(&header);
    host.append(&content);
}

/// Whether the selected widgets are locked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LockState {
    Unlocked,
    Locked,
    /// Some are locked and some are not.
    Mixed,
}

impl LockState {
    fn of(objects: &[PageObjectV1], widget_ids: &[String]) -> Self {
        let locked: Vec<bool> = objects
            .iter()
            .filter(|object| widget_ids.contains(&object.id))
            .map(|object| object.locked)
            .collect();
        if locked.iter().all(|locked| *locked) && !locked.is_empty() {
            Self::Locked
        } else if locked.iter().any(|locked| *locked) {
            Self::Mixed
        } else {
            Self::Unlocked
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Unlocked => "state-unlocked-symbolic",
            Self::Locked => "state-locked-symbolic",
            Self::Mixed => "state-lock-mixed-symbolic",
        }
    }

    fn tooltip(self) -> &'static str {
        match self {
            Self::Unlocked => "Unlocked. Click to lock every selected widget.",
            Self::Locked => "Locked. Click to unlock every selected widget.",
            Self::Mixed => "Some of the selected widgets are locked. Click to unlock all of them.",
        }
    }

    /// The shared settings only work while no selected widget is locked.
    fn allows_editing(self) -> bool {
        self == Self::Unlocked
    }
}

/// Shows a selection-aware inspector for more than one selected top-level widget, under a header
/// with a lock that locks or unlocks all of them.
fn show_multi_object_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    assets: Rc<RefCell<ReportAssetsV1>>,
    assets_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    widget_ids: Vec<String>,
    canvas: gtk::DrawingArea,
) {
    let context = (
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        widget_ids.clone(),
        canvas.clone(),
    );
    build_multi_object_inspector(
        host,
        state,
        objects,
        selection_state,
        assets,
        assets_changed,
        history,
        history_changed,
        objects_changed,
        widget_ids,
        canvas,
    );
    add_multi_lock_header(host, context);
}

/// Puts the header above the multi-widget inspector. A locked or mixed selection disables
/// the shared settings and Delete, and the lock in the header still works.
fn add_multi_lock_header(
    host: &gtk::Box,
    context: (
        Rc<RefCell<Vec<PageObjectV1>>>,
        Rc<RefCell<EditHistory<PageEditorEdit>>>,
        Rc<dyn Fn(bool, bool, bool)>,
        Rc<dyn Fn()>,
        Vec<String>,
        gtk::DrawingArea,
    ),
) {
    let (objects, history, history_changed, objects_changed, widget_ids, canvas) = context;
    if !objects.borrow().iter().any(|object| widget_ids.contains(&object.id)) {
        return;
    }
    let Some(content) = host.first_child() else { return };
    let title = find_heading_label(&content).map(|label| {
        label.set_visible(false);
        label.text().to_string()
    });
    host.remove(&content);

    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header.set_margin_top(14);
    header.set_margin_start(14);
    header.set_margin_end(14);
    let type_label = gtk::Label::new(Some(title.as_deref().unwrap_or("Multiple Widgets")));
    type_label.add_css_class("heading");
    type_label.set_xalign(0.0);
    type_label.set_hexpand(true);
    header.append(&type_label);

    let current = Rc::new(std::cell::Cell::new(LockState::of(&objects.borrow(), &widget_ids)));
    let lock = gtk::Button::new();
    lock.add_css_class("flat");
    let show = {
        let (lock, content) = (lock.clone(), content.clone());
        move |state: LockState| {
            lock.set_icon_name(state.icon());
            lock.set_tooltip_text(Some(state.tooltip()));
            content.set_sensitive(state.allows_editing());
        }
    };
    show(current.get());
    {
        let show = show.clone();
        lock.connect_clicked(move |_| {
            // Unlocked widgets are all locked; locked or mixed ones are all unlocked.
            let after = current.get() == LockState::Unlocked;
            let mut changes = Vec::new();
            for widget_id in &widget_ids {
                let Some((page_id, before)) = objects
                    .borrow()
                    .iter()
                    .find(|object| object.id == *widget_id)
                    .map(|object| (object.page_id.clone(), object.locked))
                else {
                    continue;
                };
                if before == after {
                    continue;
                }
                super::set_object_locked(&objects, widget_id, after);
                changes.push(PageEditorEdit::SetLocked { page_id, object_id: widget_id.clone(), before, after });
            }
            let changed = !changes.is_empty();
            record_page_editor_edits(&history, &history_changed, changes);
            let state = LockState::of(&objects.borrow(), &widget_ids);
            current.set(state);
            show(state);
            if changed {
                objects_changed();
                canvas.queue_draw();
            }
        });
    }
    header.append(&lock);
    host.append(&header);
    host.append(&content);
}

/// Builds the body of the inspector for more than one selected top-level widget.
fn build_multi_object_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    assets: Rc<RefCell<ReportAssetsV1>>,
    assets_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    widget_ids: Vec<String>,
    canvas: gtk::DrawingArea,
) {
    let selected_objects = {
        let objects = objects.borrow();
        widget_ids
            .iter()
            .filter_map(|widget_id| {
                objects
                    .iter()
                    .find(|object| object.id == *widget_id)
                    .cloned()
            })
            .collect::<Vec<_>>()
    };
    if selected_objects.is_empty() {
        show_empty_inspector(host);
        return;
    }
    let _ = (&assets, &assets_changed);

    // A line has endpoints instead of a frame, so a selection that holds one shares no controls.
    if selected_objects
        .iter()
        .any(|object| matches!(object.kind, PageObjectKindV1::Line(_)))
    {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.set_vexpand(true);
        let note = gtk::Box::new(gtk::Orientation::Vertical, 10);
        note.set_vexpand(true);
        note.set_margin_top(14);
        note.set_margin_start(14);
        note.set_margin_end(14);
        let title = gtk::Label::new(Some("Multiple Widgets"));
        title.add_css_class("heading");
        title.set_xalign(0.0);
        note.append(&title);
        let text = gtk::Label::new(Some("The selected widgets have no common controls."));
        text.set_xalign(0.0);
        text.set_wrap(true);
        text.add_css_class("dim-label");
        note.append(&text);
        content.append(&note);
        let footer = pinned_footer();
        footer.append(&build_delete_widgets_button(
            state,
            objects,
            selection_state,
            history,
            history_changed,
            objects_changed,
            widget_ids,
            host.clone(),
            canvas,
        ));
        content.append(&footer);
        host.append(&content);
        return;
    }

    let frames = selected_objects
        .iter()
        .map(|object| object.frame.clone())
        .collect::<Vec<_>>();
    let x_state = super::selection::SelectionPropertyStateV1::from_values(
        &frames
            .iter()
            .map(|frame| Some(length_to_points(frame.to_top_left_rect().x)))
            .collect::<Vec<_>>(),
    );
    let y_state = super::selection::SelectionPropertyStateV1::from_values(
        &frames
            .iter()
            .map(|frame| Some(length_to_points(frame.to_top_left_rect().y)))
            .collect::<Vec<_>>(),
    );
    let width_state = super::selection::SelectionPropertyStateV1::from_values(
        &frames
            .iter()
            .map(|frame| Some(length_to_points(frame.width)))
            .collect::<Vec<_>>(),
    );
    let height_state = super::selection::SelectionPropertyStateV1::from_values(
        &frames
            .iter()
            .map(|frame| Some(length_to_points(frame.height)))
            .collect::<Vec<_>>(),
    );

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = card_column();
    scroller.set_child(Some(&root));

    root.append(&panel_title("Multiple Widgets"));
    let alignment_group = adw::PreferencesGroup::builder()
        .title("Alignment")
        .description(format!("{} widgets selected", selected_objects.len()))
        .build();
    root.append(&alignment_group);

    let x_objects = objects.clone();
    let x_history = history.clone();
    let x_history_changed = history_changed.clone();
    let x_objects_changed = objects_changed.clone();
    let x_widget_ids = widget_ids.clone();
    let x_canvas = canvas.clone();
    alignment_group.add(&build_multi_value_row("X (pt)", x_state, move |value| {
        update_multi_widget_frames(
            &x_objects,
            &x_history,
            &x_history_changed,
            &x_objects_changed,
            &x_widget_ids,
            |frame| {
                let rect = frame.to_top_left_rect();
                crate::state::PageFrameV1::from_top_left_rect_with_origin(
                    crate::state::RectV1::new(
                        crate::state::LengthV1::points(value),
                        rect.y,
                        rect.width,
                        rect.height,
                    ),
                    frame.origin,
                )
            },
        );
        x_canvas.queue_draw();
    }));

    let y_objects = objects.clone();
    let y_history = history.clone();
    let y_history_changed = history_changed.clone();
    let y_objects_changed = objects_changed.clone();
    let y_widget_ids = widget_ids.clone();
    let y_canvas = canvas.clone();
    alignment_group.add(&build_multi_value_row("Y (pt)", y_state, move |value| {
        update_multi_widget_frames(
            &y_objects,
            &y_history,
            &y_history_changed,
            &y_objects_changed,
            &y_widget_ids,
            |frame| {
                let rect = frame.to_top_left_rect();
                crate::state::PageFrameV1::from_top_left_rect_with_origin(
                    crate::state::RectV1::new(
                        rect.x,
                        crate::state::LengthV1::points(value),
                        rect.width,
                        rect.height,
                    ),
                    frame.origin,
                )
            },
        );
        y_canvas.queue_draw();
    }));

    let width_objects = objects.clone();
    let width_history = history.clone();
    let width_history_changed = history_changed.clone();
    let width_objects_changed = objects_changed.clone();
    let width_widget_ids = widget_ids.clone();
    let width_canvas = canvas.clone();
    alignment_group.add(&build_multi_value_row("Width (pt)", width_state, move |value| {
        update_multi_widget_frames(
            &width_objects,
            &width_history,
            &width_history_changed,
            &width_objects_changed,
            &width_widget_ids,
            |frame| {
                let rect = frame.to_top_left_rect();
                crate::state::PageFrameV1::from_top_left_rect_with_origin(
                    crate::state::RectV1::new(
                        rect.x,
                        rect.y,
                        crate::state::LengthV1::points(value),
                        rect.height,
                    ),
                    frame.origin,
                )
            },
        );
        width_canvas.queue_draw();
    }));

    let height_objects = objects.clone();
    let height_history = history.clone();
    let height_history_changed = history_changed.clone();
    let height_objects_changed = objects_changed.clone();
    let height_widget_ids = widget_ids.clone();
    let height_canvas = canvas.clone();
    alignment_group.add(&build_multi_value_row("Height (pt)", height_state, move |value| {
        update_multi_widget_frames(
            &height_objects,
            &height_history,
            &height_history_changed,
            &height_objects_changed,
            &height_widget_ids,
            |frame| {
                let rect = frame.to_top_left_rect();
                crate::state::PageFrameV1::from_top_left_rect_with_origin(
                    crate::state::RectV1::new(
                        rect.x,
                        rect.y,
                        rect.width,
                        crate::state::LengthV1::points(value),
                    ),
                    frame.origin,
                )
            },
        );
        height_canvas.queue_draw();
    }));

    content.append(&scroller);
    let footer = pinned_footer();
    footer.append(&build_delete_widgets_button(
        state,
        objects,
        selection_state,
        history,
        history_changed,
        objects_changed,
        widget_ids,
        host.clone(),
        canvas,
    ));
    append_footer(&content, &footer);
    host.append(&content);
}

/// Builds one titled row with a numeric entry that can display exact or mixed values.
fn build_multi_value_row(
    title: &str,
    state: SelectionPropertyStateV1<f64>,
    on_changed: impl Fn(f64) + Clone + 'static,
) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(title).build();
    let entry = gtk::Entry::new();
    entry.set_width_chars(9);
    entry.set_valign(gtk::Align::Center);
    gtk::prelude::EditableExt::set_alignment(&entry, 1.0);
    match state {
        SelectionPropertyStateV1::Exact(value) => {
            entry.set_text(&format!("{value:.2}"));
        }
        SelectionPropertyStateV1::Mixed => {
            entry.set_placeholder_text(Some("varies"));
        }
        SelectionPropertyStateV1::Unsupported => {
            entry.set_placeholder_text(Some("unsupported"));
            entry.set_sensitive(false);
        }
    }
    entry.connect_changed(move |entry| {
        let text = entry.text();
        let Ok(value) = text.parse::<f64>() else {
            return;
        };
        on_changed(value);
    });
    row.add_suffix(&entry);
    row.set_activatable_widget(Some(&entry));
    row
}

/// Applies one geometry change across all selected widgets.
fn update_multi_widget_frames(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    widget_ids: &[String],
    update: impl Fn(&PageFrameV1) -> PageFrameV1 + Clone,
) {
    let mut edits = Vec::new();
    {
        let objects_snapshot = objects.borrow();
        for widget_id in widget_ids {
            let Some(object) = objects_snapshot
                .iter()
                .find(|object| object.id == *widget_id)
            else {
                continue;
            };
            if object.locked {
                continue;
            }
            let before = object.frame.clone();
            let after = update(&before);
            if before != after {
                edits.push((object.page_id.clone(), object.id.clone(), before, after));
            }
        }
    }

    if edits.is_empty() {
        return;
    }

    // One change to several widgets is one undo step.
    let mut recorded = Vec::new();
    for (page_id, object_id, before, after) in edits {
        set_object_frame(objects, &object_id, after.clone());
        recorded.push(PageEditorEdit::UpdateObjectFrame { page_id, object_id, before, after });
    }
    record_page_editor_edits(history, history_changed, recorded);
    objects_changed();
}

/// Builds a compact left-aligned field label for the inspector sidebar.
pub(crate) fn field_label(label: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    label.add_css_class("caption");
    label
}

/// Builds the bottom strip of an inspector panel that holds its action buttons.
///
/// The strip sits outside the scrolling content, so its buttons stay at the bottom of the
/// panel however little is shown above them.
pub(crate) fn pinned_footer() -> gtk::Box {
    let footer = gtk::Box::new(gtk::Orientation::Vertical, 6);
    footer.set_margin_top(10);
    footer.set_margin_bottom(14);
    footer.set_margin_start(14);
    footer.set_margin_end(14);
    footer
}

/// Builds the destructive footer button that removes the currently selected page object.
pub(crate) fn build_delete_object_button(
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    inspector_host: gtk::Box,
    canvas: gtk::DrawingArea,
) -> gtk::Button {
    let button = gtk::Button::with_label("Delete Widget");
    button.add_css_class("destructive-action");
    button.connect_clicked(move |_| {
        if delete_selected_object(
            &state,
            &objects,
            &selection_state,
            &history,
            &history_changed,
            &objects_changed,
            &inspector_host,
        ) {
            canvas.queue_draw();
        }
    });
    button
}

/// Builds the footer button that removes every selected widget.
pub(crate) fn build_delete_widgets_button(
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    widget_ids: Vec<String>,
    inspector_host: gtk::Box,
    canvas: gtk::DrawingArea,
) -> gtk::Button {
    let button = gtk::Button::with_label("Delete Widgets");
    button.add_css_class("destructive-action");
    button.connect_clicked(move |_| {
        // Deleting several widgets is one undo step that brings them all back.
        let mut deletions = Vec::new();
        for widget_id in &widget_ids {
            let Some((index, object)) = super::remove_object_by_id(&objects, widget_id) else {
                continue;
            };
            deletions.push(PageEditorEdit::DeleteObject {
                page_id: object.page_id.clone(),
                object,
                index,
            });
        }
        let deleted = !deletions.is_empty();
        record_page_editor_edits(&history, &history_changed, deletions);
        if deleted {
            objects_changed();
            state.borrow_mut().selected_object_id = None;
            state.borrow_mut().selected_cells = None;
            selection_state.borrow_mut().clear();
            show_empty_inspector(&inspector_host);
            super::request_sidebar_refresh();
            canvas.queue_draw();
        }
    });
    button
}

/// Deletes the selected page object and clears inspector state when a deletion occurred.
pub(crate) fn delete_selected_object(
    state: &Rc<RefCell<EditorViewportState>>,
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: &Rc<RefCell<SelectionState>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    inspector_host: &gtk::Box,
) -> bool {
    let selected_object_id = { state.borrow().selected_object_id.clone() };
    let Some(selected_object_id) = selected_object_id else {
        return false;
    };

    let removed = super::remove_object_by_id(objects, &selected_object_id);
    let deleted = removed.is_some();

    /*
     * The inspector is tied to the active selection, so keep the visual state
     * and object list in sync immediately after deletion.
     */
    if deleted {
        let (index, object) = removed.expect("removed object should exist when deleted is true");
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::DeleteObject {
                page_id: object.page_id.clone(),
                object,
                index,
            },
        );
        objects_changed();
        state.borrow_mut().selected_object_id = None;
        state.borrow_mut().selected_cells = None;
        selection_state.borrow_mut().clear();
        show_empty_inspector(inspector_host);
        // The widget tree must drop the deleted row right away, not on the next click.
        super::request_sidebar_refresh();
    }
    deleted
}

/// Removes all child widgets from a GTK box.
fn clear_box_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

#[cfg(test)]
mod tests {
    use super::LockState;
    use crate::state::{LengthV1, PageObjectKindV1, PageObjectV1, RectV1, TextFrameObjectV1};

    fn object(id: &str, locked: bool) -> PageObjectV1 {
        let mut object = PageObjectV1::new(
            id.to_string(),
            "page-1".to_string(),
            RectV1::new(LengthV1::points(0.0), LengthV1::points(0.0), LengthV1::points(10.0), LengthV1::points(10.0)),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal(id.to_string())),
        );
        object.locked = locked;
        object
    }

    #[test]
    fn a_selection_is_locked_unlocked_or_mixed_and_only_unlocked_ones_can_be_edited_together() {
        let objects = vec![object("a", true), object("b", false), object("c", true), object("other", false)];
        let ids = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        assert!(LockState::of(&objects, &ids(&["a", "c"])) == LockState::Locked);
        assert!(LockState::of(&objects, &ids(&["b", "other"])) == LockState::Unlocked);
        assert!(LockState::of(&objects, &ids(&["a", "b"])) == LockState::Mixed);
        assert!(LockState::Unlocked.allows_editing());
        assert!(!LockState::Locked.allows_editing());
        assert!(!LockState::Mixed.allows_editing(), "a mixed selection is locked out too");
    }
}
