//! The right-click menu of a widget in the page editor, opened from the page and from the Page
//! Components list.
//!
//! Widgets can overlap, so the menu only opens for the widget that is already selected, and only
//! when the click is inside that widget's box. Anywhere else a right click does nothing here.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::gio;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use super::align::{AlignArea, AlignH, AlignV, align_frame};
use super::interaction::{rect_contains_point, rect_to_points};
use super::selection::{SelectionState, SelectionTargetV1};
use super::stack_order::{StackMove, stack_changes};
use super::windows::align_picker::PickerGeometry;
use super::windows::align_widget_dialog::show_align_widget_dialog;
use super::windows::delete_widget_dialog::show_delete_widget_dialog;
use super::{
    EditorViewportState, PageEditorEdit, confirm_widget_delete, insert_object_at, record_page_editor_edit,
    record_page_editor_edits, remove_object_by_id, set_confirm_widget_delete, set_object_frame, set_object_locked,
    set_object_z_index,
};
use crate::state::{EditHistory, LengthV1, PageObjectKindV1, PageObjectV1, TextRunV1, length_to_points};

/// How far a duplicate sits from the widget it copies, in points, so the two can be told apart.
const DUPLICATE_OFFSET_POINTS: f64 = 12.0;
/// How far the pointer may move between pressing and releasing for it to count as a click.
const CLICK_SLOP_PX: f64 = 4.0;

thread_local! {
    /// The menu of the editor that is open, so the Page Components list can open the same menu.
    static ACTIVE_MENU: RefCell<Option<MenuContext>> = const { RefCell::new(None) };
}

/// What the menu actions need to change the editor.
#[derive(Clone)]
struct MenuContext {
    area: gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    refresh_views: Rc<dyn Fn()>,
    input_sender: relm4::Sender<crate::ui::WorkspaceInput>,
}

/// Opens the widget menu on a right click inside the selected widget.
pub(crate) fn install_widget_context_menu(
    area: &gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    refresh_views: Rc<dyn Fn()>,
    input_sender: relm4::Sender<crate::ui::WorkspaceInput>,
) {
    let context = MenuContext {
        area: area.clone(),
        state,
        objects,
        selection_state,
        history,
        history_changed,
        objects_changed,
        refresh_views,
        input_sender,
    };
    ACTIVE_MENU.with(|slot| slot.replace(Some(context.clone())));
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_SECONDARY);
    let pressed_at = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
    {
        let pressed_at = pressed_at.clone();
        click.connect_pressed(move |_, _, x, y| pressed_at.set((x, y)));
    }
    click.connect_released(move |_, _, x, y| {
        // A right-button drag pans the page; only a click opens the menu.
        let (start_x, start_y) = pressed_at.get();
        if (x - start_x).hypot(y - start_y) > CLICK_SLOP_PX {
            return;
        }
        if let Some(object_id) = widget_under_pointer(&context, x, y) {
            show_menu(&context, &object_id, x, y);
        }
    });
    area.add_controller(click);
}

/// Returns the selected widget when exactly one is selected and the point is inside its box.
fn widget_under_pointer(context: &MenuContext, x: f64, y: f64) -> Option<String> {
    let object_id = {
        let selection = context.selection_state.borrow();
        if !selection.is_single_selection() {
            return None;
        }
        selection.primary_widget_id()?.to_string()
    };
    let (page_index, local_x, local_y) = context.state.borrow().screen_to_page_index(x, y);
    let objects = context.objects.borrow();
    let object = objects.iter().find(|object| object.id == object_id)?;
    // Only a table continues onto the pages beside the first; everything else is on page one.
    if page_index > 0 && !matches!(object.kind, PageObjectKindV1::QueryTable(_)) {
        return None;
    }
    rect_contains_point(&rect_to_points(&object.top_left_rect()), local_x, local_y).then_some(object_id)
}

/// The widget's kind in words, for the delete confirmation.
pub(crate) fn widget_type_name(object: &PageObjectV1) -> &'static str {
    match &object.kind {
        PageObjectKindV1::TextFrame(frame) => {
            if frame.page_number_parts().is_some() {
                "Page Number"
            } else if frame.is_report_title() {
                "Report Title"
            } else if frame.is_database_name() {
                "Database Name"
            } else if frame.runs.iter().any(|run| matches!(run, TextRunV1::GeneratedDate { .. })) {
                "Date"
            } else {
                "Text"
            }
        }
        PageObjectKindV1::CurrentDate(_) => "Current Date",
        PageObjectKindV1::ImageFrame(_) => "Image",
        PageObjectKindV1::Watermark(_) => "Watermark",
        PageObjectKindV1::Line(_) => "Line",
        PageObjectKindV1::QueryTable(_) => "Query Table",
        PageObjectKindV1::Unknown(_) => "Unknown Widget",
    }
}

/// Opens the menu for a widget from a row of the Page Components list. `parent` is a widget that
/// outlives the list's rebuilds, and (x, y) a point in its coordinates.
pub(crate) fn show_menu_for_list_row(object_id: &str, parent: &gtk::Widget, x: f64, y: f64) {
    let Some(context) = ACTIVE_MENU.with(|slot| slot.borrow().clone()) else { return };
    show_menu_at(&context, object_id, parent, x, y);
}

/// Builds the menu for one widget and shows it at the pointer on the page.
fn show_menu(context: &MenuContext, object_id: &str, x: f64, y: f64) {
    // The menu hangs from an ancestor that lays out its children, not from the drawing area, which
    // does not; a popover needs that to be sized to its content.
    let (parent, (menu_x, menu_y)) = menu_parent(&context.area, x, y);
    show_menu_at(context, object_id, &parent, menu_x, menu_y);
}

/// Builds the menu for one widget and shows it at a point of `parent`.
fn show_menu_at(context: &MenuContext, object_id: &str, parent: &gtk::Widget, menu_x: f64, menu_y: f64) {
    let Some(object) = context.objects.borrow().iter().find(|object| object.id == object_id).cloned() else {
        return;
    };
    let locked = object.locked;
    let is_line = matches!(object.kind, PageObjectKindV1::Line(_));
    let can_move = |movement| !locked && !stack_changes(&context.objects.borrow(), object_id, movement).is_empty();

    let group = gio::SimpleActionGroup::new();
    let add_action = |name: &str, enabled: bool, run: Rc<dyn Fn()>| {
        let action = gio::SimpleAction::new(name, None);
        action.set_enabled(enabled);
        action.connect_activate(move |_, _| run());
        group.add_action(&action);
    };
    {
        let (context, id) = (context.clone(), object_id.to_string());
        // Unlocking is the one thing a locked widget still allows.
        add_action("lock", true, Rc::new(move || toggle_lock(&context, &id)));
    }
    for (name, movement) in [
        ("front", StackMove::ToFront),
        ("raise", StackMove::Raise),
        ("lower", StackMove::Lower),
        ("back", StackMove::ToBack),
    ] {
        let (context, id) = (context.clone(), object_id.to_string());
        add_action(name, can_move(movement), Rc::new(move || move_in_stack(&context, &id, movement)));
    }
    {
        let (context, id) = (context.clone(), object_id.to_string());
        add_action("duplicate", !locked, Rc::new(move || duplicate_widget(&context, &id)));
    }
    {
        let (context, id) = (context.clone(), object_id.to_string());
        // A line is placed by its end points, not by a box, so it has no edge to align.
        add_action("align", !locked && !is_line, Rc::new(move || open_align(&context, &id)));
    }
    {
        let (context, id) = (context.clone(), object_id.to_string());
        add_action("delete", !locked, Rc::new(move || ask_to_delete(&context, &id)));
    }
    // The actions go on the widget the menu hangs from.
    parent.insert_action_group("widget", Some(&group));

    let menu = gio::Menu::new();
    let lock_section = gio::Menu::new();
    lock_section.append(Some(if locked { "Unlock" } else { "Lock" }), Some("widget.lock"));
    menu.append_section(None, &lock_section);

    let stacking = gio::Menu::new();
    stacking.append(Some("Bring to Front"), Some("widget.front"));
    stacking.append(Some("Raise"), Some("widget.raise"));
    stacking.append(Some("Lower"), Some("widget.lower"));
    stacking.append(Some("Send to Back"), Some("widget.back"));
    let arrange = gio::Menu::new();
    arrange.append_submenu(Some("Stacking"), &stacking);
    arrange.append(Some("Duplicate"), Some("widget.duplicate"));
    arrange.append(Some("Align\u{2026}"), Some("widget.align"));
    menu.append_section(None, &arrange);

    let delete_section = gio::Menu::new();
    delete_section.append(Some("Delete\u{2026}"), Some("widget.delete"));
    menu.append_section(None, &delete_section);

    let popover = gtk::PopoverMenu::from_model(Some(&menu));
    popover.set_has_arrow(false);
    popover.set_halign(gtk::Align::Start);
    popover.set_parent(parent);
    popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(menu_x as i32, menu_y as i32, 1, 1)));
    // A popover has to leave its parent once it closes, but not while it is handling a click.
    popover.connect_closed(|popover| {
        let popover = popover.clone();
        glib::idle_add_local_once(move || popover.unparent());
    });
    popover.popup();
}

/// Returns the widget the menu hangs from and the point in its coordinates for a click at (x, y)
/// in the drawing area: the nearest ancestor box, whose layout manager sizes a popover correctly.
///
/// A popover attached to a widget with no layout manager is not sized to its content unless that
/// widget presents it itself, and can then show a scrollbar. The drawing area is such a widget.
fn menu_parent(area: &gtk::DrawingArea, x: f64, y: f64) -> (gtk::Widget, (f64, f64)) {
    if let Some(ancestor) = area.ancestor(gtk::Box::static_type())
        && let Some(point) = area.compute_point(&ancestor, &gtk::graphene::Point::new(x as f32, y as f32))
    {
        return (ancestor, (f64::from(point.x()), f64::from(point.y())));
    }
    (area.clone().upcast(), (x, y))
}

/// Locks or unlocks the widget as one undoable step.
fn toggle_lock(context: &MenuContext, object_id: &str) {
    let Some((page_id, before)) = context
        .objects
        .borrow()
        .iter()
        .find(|object| object.id == object_id)
        .map(|object| (object.page_id.clone(), object.locked))
    else {
        return;
    };
    set_object_locked(&context.objects, object_id, !before);
    record_page_editor_edit(
        &context.history,
        &context.history_changed,
        PageEditorEdit::SetLocked { page_id, object_id: object_id.to_string(), before, after: !before },
    );
    finish_change(context);
}

/// Moves the widget in the stack as one undoable step.
fn move_in_stack(context: &MenuContext, object_id: &str, movement: StackMove) {
    let Some(page_id) = page_of(context, object_id) else { return };
    let changes = stack_changes(&context.objects.borrow(), object_id, movement);
    if changes.is_empty() {
        return;
    }
    for change in &changes {
        set_object_z_index(&context.objects, &change.object_id, change.after);
    }
    record_page_editor_edit(
        &context.history,
        &context.history_changed,
        PageEditorEdit::ReorderStack {
            page_id,
            changes: changes.into_iter().map(|change| (change.object_id, change.before, change.after)).collect(),
        },
    );
    finish_change(context);
}

/// Adds a copy of the widget, a little to the side and in front, and selects it.
fn duplicate_widget(context: &MenuContext, object_id: &str) {
    let Some(copy) = duplicate_of(&context.objects.borrow(), object_id) else { return };
    let (page_id, new_id) = (copy.page_id.clone(), copy.id.clone());
    let index = context.objects.borrow().len();
    insert_object_at(&context.objects, copy.clone(), index);
    record_page_editor_edit(
        &context.history,
        &context.history_changed,
        PageEditorEdit::AddObject { page_id, object: copy, index },
    );
    context.state.borrow_mut().selected_object_id = Some(new_id.clone());
    context.selection_state.borrow_mut().replace(SelectionTargetV1::Widget { widget_id: new_id });
    finish_change(context);
}

/// Builds the copy `duplicate_widget` adds: a new id, nudged to the side, in front of the rest and
/// unlocked.
pub(crate) fn duplicate_of(objects: &[PageObjectV1], object_id: &str) -> Option<PageObjectV1> {
    let original = objects.iter().find(|object| object.id == object_id)?;
    let next_number = objects
        .iter()
        .filter_map(|object| object.id.rsplit_once('-').and_then(|(_, suffix)| suffix.parse::<u64>().ok()))
        .max()
        .map_or(1, |highest| highest + 1);
    let mut copy = original.clone();
    copy.id = format!("widget-{next_number}");
    copy.locked = false;
    copy.z_index = objects.iter().map(|object| object.z_index).max().unwrap_or(0) + 1;
    let nudge = |length: &mut LengthV1| *length = LengthV1::points(length_to_points(*length) + DUPLICATE_OFFSET_POINTS);
    nudge(&mut copy.frame.x);
    nudge(&mut copy.frame.y);
    // A line is placed by its end points as well, so they move with the frame.
    if let PageObjectKindV1::Line(line) = &mut copy.kind {
        for point in [&mut line.start, &mut line.end] {
            nudge(&mut point.x);
            nudge(&mut point.y);
        }
    }
    Some(copy)
}

/// Opens the Align window for the widget.
fn open_align(context: &MenuContext, object_id: &str) {
    let parent = context.area.root().and_then(|root| root.downcast::<gtk::Window>().ok());
    // The picture shows the page, its margins and the widget's box at the widget's size.
    let widget_size = context.objects.borrow().iter().find(|object| object.id == object_id).map(|object| {
        let rect = object.top_left_rect();
        (length_to_points(rect.width), length_to_points(rect.height))
    });
    let geometry = {
        let state = context.state.borrow();
        PickerGeometry {
            page_width: state.page_width,
            page_height: state.page_height,
            margins: AlignArea::of_page(state.page_width, state.page_height, &state.page_setup.margins, false),
            widget: widget_size,
        }
    };
    let (context, object_id) = (context.clone(), object_id.to_string());
    show_align_widget_dialog(parent.as_ref(), geometry, move |vertical, horizontal, ignore_margins| {
        align_widget(&context, &object_id, vertical, horizontal, ignore_margins);
    });
}

/// Moves the widget against the chosen place of the page (or its margins) as one undoable step.
fn align_widget(context: &MenuContext, object_id: &str, vertical: AlignV, horizontal: AlignH, ignore_margins: bool) {
    let area = {
        let state = context.state.borrow();
        AlignArea::of_page(state.page_width, state.page_height, &state.page_setup.margins, ignore_margins)
    };
    let Some((page_id, before)) = context
        .objects
        .borrow()
        .iter()
        .find(|object| object.id == object_id && !object.locked)
        .map(|object| (object.page_id.clone(), object.frame.clone()))
    else {
        return;
    };
    let after = align_frame(&before, vertical, horizontal, area);
    if after == before {
        return;
    }
    set_object_frame(&context.objects, object_id, after.clone());
    record_page_editor_edits(
        &context.history,
        &context.history_changed,
        vec![PageEditorEdit::UpdateObjectFrame { page_id, object_id: object_id.to_string(), before, after }],
    );
    finish_change(context);
}

/// Deletes the widget, after asking unless the user opted out of being asked.
fn ask_to_delete(context: &MenuContext, object_id: &str) {
    if !confirm_widget_delete() {
        delete_widget(context, object_id);
        return;
    }
    let Some(widget_type) = context
        .objects
        .borrow()
        .iter()
        .find(|object| object.id == object_id)
        .map(widget_type_name)
    else {
        return;
    };
    let parent = context.area.root().and_then(|root| root.downcast::<gtk::Window>().ok());
    let (context, object_id) = (context.clone(), object_id.to_string());
    show_delete_widget_dialog(parent.as_ref(), widget_type, move |dont_ask_again| {
        if dont_ask_again {
            set_confirm_widget_delete(false);
            context.input_sender.emit(crate::ui::WorkspaceInput::TriggerCommand(
                crate::ui::ShellCommand::SetConfirmWidgetDelete(false),
            ));
        }
        delete_widget(&context, &object_id);
    });
}

/// Removes the widget as one undoable step.
fn delete_widget(context: &MenuContext, object_id: &str) {
    let Some((index, object)) = remove_object_by_id(&context.objects, object_id) else { return };
    record_page_editor_edit(
        &context.history,
        &context.history_changed,
        PageEditorEdit::DeleteObject { page_id: object.page_id.clone(), object, index },
    );
    {
        let mut state = context.state.borrow_mut();
        state.selected_object_id = None;
        state.selected_cells = None;
    }
    context.selection_state.borrow_mut().clear();
    finish_change(context);
}

fn page_of(context: &MenuContext, object_id: &str) -> Option<String> {
    context.objects.borrow().iter().find(|object| object.id == object_id).map(|object| object.page_id.clone())
}

/// Tells the editor something changed so it saves, redraws and rebuilds its side panels.
fn finish_change(context: &MenuContext) {
    (context.objects_changed)();
    (context.refresh_views)();
    context.area.queue_draw();
}

#[cfg(test)]
mod tests {
    use super::{duplicate_of, widget_type_name};
    use crate::state::{LengthV1, PageObjectKindV1, PageObjectV1, RectV1, TextFrameObjectV1, length_to_points};

    fn object(id: &str, z_index: i32, kind: PageObjectKindV1) -> PageObjectV1 {
        let mut object = PageObjectV1::new(
            id.to_string(),
            "page-1".to_string(),
            RectV1::new(LengthV1::points(50.0), LengthV1::points(60.0), LengthV1::points(100.0), LengthV1::points(20.0)),
            kind,
        );
        object.z_index = z_index;
        object
    }

    #[test]
    fn a_duplicate_is_a_new_unlocked_widget_beside_and_in_front_of_the_original() {
        let mut original = object("widget-3", 2, PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("hello".to_string())));
        original.locked = true;
        let other = object("widget-7", 5, PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("other".to_string())));
        let copy = duplicate_of(&[original.clone(), other], "widget-3").expect("the widget exists");

        assert_eq!(copy.id, "widget-8", "one past the highest number in use");
        assert!(!copy.locked, "a copy of a locked widget can be worked on");
        assert_eq!(copy.z_index, 6, "in front of every other widget");
        assert_eq!(copy.kind, original.kind, "the content is the same");
        assert_eq!(length_to_points(copy.frame.x), 62.0);
        assert_eq!(length_to_points(copy.frame.y), 72.0);
        assert!(duplicate_of(&[original], "missing").is_none());
    }

    #[test]
    fn widgets_are_named_by_what_they_are_for_the_delete_confirmation() {
        let text = |frame| object("a", 0, PageObjectKindV1::TextFrame(frame));
        assert_eq!(widget_type_name(&text(TextFrameObjectV1::literal("x".to_string()))), "Text");
        assert_eq!(widget_type_name(&text(TextFrameObjectV1::report_title_widget())), "Report Title");
        assert_eq!(widget_type_name(&text(TextFrameObjectV1::database_name_widget())), "Database Name");
        assert_eq!(
            widget_type_name(&text(TextFrameObjectV1::page_number("Page ", "", crate::state::PageNumberFormatV1::PlainNumbers))),
            "Page Number"
        );
    }
}
