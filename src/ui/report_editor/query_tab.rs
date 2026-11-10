use std::cell::{Cell, RefCell};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::pango;
use relm4::gtk::prelude::*;

use crate::state::{
    QueryMoveDirection, QueryPart, ReportQuery, can_add_report_query, delete_report_query,
    move_report_query, rename_report_query, unique_report_query_name,
};
use crate::ui::blueprint::discard_dialog::AkhDiscardDialog;
use crate::ui::blueprint::error_dialog::AkhErrorDialog;
use crate::ui::blueprint::rename_item_dialog::AkhRenameItemDialog;

/// Stores query-list editor state shared by the Query tab controls.
#[derive(Clone)]
pub(crate) struct QueryEditorState {
    /// Ordered queries currently being edited.
    pub(crate) queries: Rc<RefCell<Vec<ReportQuery>>>,
    /// Index of the query currently loaded into the SQL editor.
    pub(crate) active_index: Rc<Cell<usize>>,
}

/// Stores widgets that make up the query list panel.
#[derive(Clone)]
pub(crate) struct QueryListPanel {
    /// Root panel inserted into the Query tab.
    pub(crate) root: gtk::Box,
    /// Selectable list of report queries.
    pub(crate) list: gtk::ListBox,
    /// Moves the active query later in the list.
    pub(crate) move_down_button: gtk::Button,
    /// Moves the active query earlier in the list.
    pub(crate) move_up_button: gtk::Button,
    /// Adds a new query after the active query.
    pub(crate) add_button: gtk::Button,
}

/// Supplies callbacks the query-list module needs from the owning editor.
pub(crate) struct QueryListBehavior {
    /// Parent window used for modal query action dialogs.
    pub(crate) parent: gtk::Window,
    /// Query list widgets controlled by this behavior.
    pub(crate) panel: QueryListPanel,
    /// Shared query state currently edited by the report dialog.
    pub(crate) query_editor_state: QueryEditorState,
    /// Saves current editor controls into the active query before switching.
    pub(crate) on_save_active: Rc<dyn Fn()>,
    /// Loads the supplied query into the owning editor controls.
    pub(crate) on_load_query: Rc<dyn Fn(ReportQuery)>,
    /// Updates Create/Apply sensitivity after query-list mutations.
    pub(crate) on_refresh_submit: Rc<dyn Fn()>,
}

/// Builds the left-side query list shown on the Query tab.
pub(crate) fn build_query_list_panel(query_editor_state: &QueryEditorState) -> QueryListPanel {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 6);
    panel.set_width_request(220);
    // A fixed width: when the window resizes, the SQL editor takes the difference.
    panel.set_hexpand(false);
    panel.set_vexpand(true);
    panel.add_css_class("query-list-panel");

    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let title = gtk::Label::new(Some("Queries"));
    title.set_xalign(0.0);
    title.add_css_class("heading");
    title.set_hexpand(true);
    toolbar.append(&title);

    let move_down_button = gtk::Button::from_icon_name("go-down-symbolic");
    move_down_button.add_css_class("flat");
    move_down_button.set_tooltip_text(Some("Move selected query down"));
    let move_up_button = gtk::Button::from_icon_name("go-up-symbolic");
    move_up_button.add_css_class("flat");
    move_up_button.set_tooltip_text(Some("Move selected query up"));
    let add_button = gtk::Button::from_icon_name("list-add-symbolic");
    add_button.add_css_class("flat");
    add_button.set_tooltip_text(Some("Add query"));
    toolbar.append(&move_down_button);
    toolbar.append(&move_up_button);
    toolbar.append(&add_button);
    panel.append(&toolbar);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.set_activate_on_single_click(false);
    list.set_vexpand(true);
    list.add_css_class("query-list");

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    scroller.set_hexpand(true);
    scroller.set_child(Some(&list));

    refresh_query_list_rows(&list, query_editor_state);
    if let Some(row) = list.row_at_index(0) {
        list.select_row(Some(&row));
    }
    update_add_query_button_sensitivity(&add_button, query_editor_state);

    panel.append(&scroller);
    QueryListPanel {
        root: panel,
        list,
        move_down_button,
        move_up_button,
        add_button,
    }
}

/// Updates whether another query can be added to the edited report.
fn update_add_query_button_sensitivity(
    button: &gtk::Button,
    query_editor_state: &QueryEditorState,
) {
    let can_add = {
        let queries = query_editor_state.queries.borrow();
        can_add_report_query(&queries)
    };
    button.set_sensitive(can_add);
}

/// Rebuilds query-list rows from the current draft query state.
pub(crate) fn refresh_query_list_rows(list: &gtk::ListBox, query_editor_state: &QueryEditorState) {
    while let Some(row) = list.row_at_index(0) {
        list.remove(&row);
    }

    for query in query_editor_state.queries.borrow().iter() {
        list.append(&build_query_list_row(query));
    }

    let active_index = query_editor_state.active_index.get() as i32;
    if let Some(row) = list.row_at_index(active_index) {
        list.select_row(Some(&row));
    }
}

/// Rebuilds query-list rows and wires row-local menu actions.
pub(crate) fn refresh_query_list_rows_with_actions(
    list: &gtk::ListBox,
    query_editor_state: &QueryEditorState,
    on_rename: Rc<dyn Fn(usize)>,
    on_delete: Rc<dyn Fn(usize)>,
) {
    while let Some(row) = list.row_at_index(0) {
        list.remove(&row);
    }

    let queries = query_editor_state.queries.borrow();
    let can_delete = queries.len() > 1;
    for (index, query) in queries.iter().enumerate() {
        list.append(&build_query_list_row_with_actions(
            query,
            index,
            can_delete,
            on_rename.clone(),
            on_delete.clone(),
        ));
    }

    let active_index = query_editor_state.active_index.get() as i32;
    if let Some(row) = list.row_at_index(active_index) {
        list.select_row(Some(&row));
    }
}

/// Builds one query-list row with a persistent overflow-menu affordance.
fn build_query_list_row(query: &ReportQuery) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    content.set_margin_top(4);
    content.set_margin_bottom(4);
    content.set_margin_start(4);
    content.set_margin_end(4);

    let name = gtk::Label::new(Some(&query.name));
    name.set_xalign(0.0);
    name.set_hexpand(true);
    name.set_ellipsize(pango::EllipsizeMode::End);
    content.append(&name);

    let overflow = gtk::MenuButton::new();
    overflow.set_icon_name("view-more-symbolic");
    overflow.add_css_class("flat");
    overflow.set_has_frame(false);
    overflow.set_tooltip_text(Some("Query actions"));
    content.append(&overflow);

    row.set_child(Some(&content));
    row
}

/// Builds a query-list row with active menu callbacks for its current index.
fn build_query_list_row_with_actions(
    query: &ReportQuery,
    index: usize,
    can_delete: bool,
    on_rename: Rc<dyn Fn(usize)>,
    on_delete: Rc<dyn Fn(usize)>,
) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    content.set_margin_top(4);
    content.set_margin_bottom(4);
    content.set_margin_start(4);
    content.set_margin_end(4);

    let name = gtk::Label::new(Some(&query.name));
    name.set_xalign(0.0);
    name.set_hexpand(true);
    name.set_ellipsize(pango::EllipsizeMode::End);
    content.append(&name);

    let overflow = gtk::MenuButton::new();
    overflow.set_icon_name("view-more-symbolic");
    overflow.add_css_class("flat");
    overflow.set_has_frame(false);
    overflow.set_tooltip_text(Some("Query actions"));

    let menu = gtk::Box::new(gtk::Orientation::Vertical, 4);
    menu.set_margin_top(6);
    menu.set_margin_bottom(6);
    menu.set_margin_start(6);
    menu.set_margin_end(6);

    let rename_button = gtk::Button::with_label("Rename");
    rename_button.add_css_class("flat");
    {
        let on_rename = on_rename.clone();
        rename_button.connect_clicked(move |_| {
            on_rename(index);
        });
    }
    menu.append(&rename_button);

    let delete_button = gtk::Button::with_label("Delete");
    delete_button.add_css_class("flat");
    delete_button.add_css_class("destructive-action");
    delete_button.set_sensitive(can_delete);
    if !can_delete {
        delete_button.set_tooltip_text(Some("A report must contain at least one query."));
    }
    {
        let on_delete = on_delete.clone();
        delete_button.connect_clicked(move |_| {
            on_delete(index);
        });
    }
    menu.append(&delete_button);

    let popover = gtk::Popover::builder()
        .autohide(true)
        .has_arrow(true)
        .child(&menu)
        .build();
    overflow.set_popover(Some(&popover));
    content.append(&overflow);

    row.set_child(Some(&content));
    row
}

/// Builds the initial query list used by the editor state.
pub(crate) fn initial_queries_for_dialog(
    initial_queries: &[ReportQuery],
    sql_variant: &str,
    query_text: &str,
    query_parts: &[QueryPart],
    connection_name: Option<String>,
) -> Vec<ReportQuery> {
    if !initial_queries.is_empty() {
        return initial_queries.to_vec();
    }

    vec![ReportQuery::default_from_legacy(
        sql_variant.to_string(),
        query_text.to_string(),
        query_parts.to_vec(),
        connection_name,
    )]
}

/// Installs selection, add, reorder, rename, and delete behavior for the query list.
pub(crate) fn install_query_list_handlers(behavior: QueryListBehavior) {
    let is_syncing_selection = Rc::new(Cell::new(false));
    let refresh_row_actions = build_query_row_actions(&behavior, is_syncing_selection.clone());
    refresh_query_list_rows_with_actions(
        &behavior.panel.list,
        &behavior.query_editor_state,
        refresh_row_actions.0.clone(),
        refresh_row_actions.1.clone(),
    );

    {
        let query_editor_state = behavior.query_editor_state.clone();
        let on_save_active = behavior.on_save_active.clone();
        let on_load_query = behavior.on_load_query.clone();
        let on_refresh_submit = behavior.on_refresh_submit.clone();
        let is_syncing_selection = is_syncing_selection.clone();
        behavior
            .panel
            .list
            .connect_row_selected(move |_, selected_row| {
                if is_syncing_selection.get() {
                    return;
                }
                let Some(selected_row) = selected_row else {
                    return;
                };
                let selected_index = selected_row.index();
                if selected_index < 0 {
                    return;
                }
                let selected_index = selected_index as usize;
                if selected_index == query_editor_state.active_index.get() {
                    return;
                }

                on_save_active();
                query_editor_state.active_index.set(selected_index);
                let query_to_load = query_editor_state
                    .queries
                    .borrow()
                    .get(selected_index)
                    .cloned();
                if let Some(query) = query_to_load {
                    /*
                     * Loading a query sets the SQL text buffer, which fires the
                     * buffer's changed signal immediately. Do not hold a RefCell
                     * borrow while doing that, because validation callbacks read
                     * the same query draft state.
                     */
                    on_load_query(query);
                    on_refresh_submit();
                }
            });
    }

    {
        let list = behavior.panel.list.clone();
        let query_editor_state = behavior.query_editor_state.clone();
        let on_save_active = behavior.on_save_active.clone();
        let on_load_query = behavior.on_load_query.clone();
        let on_refresh_submit = behavior.on_refresh_submit.clone();
        let is_syncing_selection = is_syncing_selection.clone();
        let on_rename = refresh_row_actions.0.clone();
        let on_delete = refresh_row_actions.1.clone();
        let add_button = behavior.panel.add_button.clone();
        behavior.panel.add_button.connect_clicked(move |_| {
            if !can_add_report_query(&query_editor_state.queries.borrow()) {
                update_add_query_button_sensitivity(&add_button, &query_editor_state);
                return;
            }

            on_save_active();
            let mut queries = query_editor_state.queries.borrow_mut();
            let active_index = query_editor_state.active_index.get();
            let template = queries.get(active_index).cloned().unwrap_or_else(|| {
                ReportQuery::default_from_legacy(
                    String::from("Generic SQL"),
                    String::new(),
                    QueryPart::from_query_text(String::new()),
                    None,
                )
            });
            let query_name = unique_report_query_name(&queries, "Query");
            queries.push(ReportQuery {
                query_uuid: ReportQuery::new_uuid(),
                name: query_name,
                sql_variant: template.sql_variant,
                query_text: String::new(),
                query_parts: QueryPart::from_query_text(String::new()),
                connection_name: template.connection_name,
            });
            let new_index = queries.len() - 1;
            drop(queries);

            query_editor_state.active_index.set(new_index);
            is_syncing_selection.set(true);
            refresh_query_list_rows_with_actions(
                &list,
                &query_editor_state,
                on_rename.clone(),
                on_delete.clone(),
            );
            is_syncing_selection.set(false);
            update_add_query_button_sensitivity(&add_button, &query_editor_state);
            scroll_query_list_to_index(&list, new_index);
            let query_to_load = query_editor_state.queries.borrow().get(new_index).cloned();
            if let Some(query) = query_to_load {
                /*
                 * Loading the query updates shared editor widgets and can
                 * synchronously run signal handlers. Keep the draft borrow out
                 * of that path to avoid re-entrant RefCell panics.
                 */
                on_load_query(query);
            }
            on_refresh_submit();
        });
    }

    install_query_move_button(
        &behavior.panel.move_up_button,
        &behavior.panel.list,
        &behavior.query_editor_state,
        behavior.on_save_active.clone(),
        behavior.on_refresh_submit.clone(),
        QueryMoveDirection::Up,
        is_syncing_selection.clone(),
        refresh_row_actions.0.clone(),
        refresh_row_actions.1.clone(),
    );
    install_query_move_button(
        &behavior.panel.move_down_button,
        &behavior.panel.list,
        &behavior.query_editor_state,
        behavior.on_save_active.clone(),
        behavior.on_refresh_submit.clone(),
        QueryMoveDirection::Down,
        is_syncing_selection,
        refresh_row_actions.0,
        refresh_row_actions.1,
    );

    (behavior.on_refresh_submit)();
}

/// Scrolls the query list enough to reveal the supplied row index.
fn scroll_query_list_to_index(list: &gtk::ListBox, index: usize) {
    let list = list.clone();
    glib::idle_add_local_once(move || {
        if let Some(row) = list.row_at_index(index as i32) {
            /*
             * The row allocation is only reliable after GTK has processed the
             * refreshed list. Grabbing focus on the idle pass asks the scrolled
             * window to reveal the selected row without hand-maintaining a
             * second scroll offset.
             */
            row.grab_focus();
        }
    });
}

/// Wires one query move button to reorder the active query.
fn install_query_move_button(
    button: &gtk::Button,
    list: &gtk::ListBox,
    query_editor_state: &QueryEditorState,
    on_save_active: Rc<dyn Fn()>,
    on_refresh_submit: Rc<dyn Fn()>,
    direction: QueryMoveDirection,
    is_syncing_selection: Rc<Cell<bool>>,
    on_rename: Rc<dyn Fn(usize)>,
    on_delete: Rc<dyn Fn(usize)>,
) {
    let list = list.clone();
    let query_editor_state = query_editor_state.clone();
    button.connect_clicked(move |_| {
        on_save_active();
        let active_index = query_editor_state.active_index.get();
        let next_index = move_report_query(
            &mut query_editor_state.queries.borrow_mut(),
            active_index,
            direction,
        );
        let Some(next_index) = next_index else {
            return;
        };
        query_editor_state.active_index.set(next_index);
        is_syncing_selection.set(true);
        refresh_query_list_rows_with_actions(
            &list,
            &query_editor_state,
            on_rename.clone(),
            on_delete.clone(),
        );
        is_syncing_selection.set(false);
        on_refresh_submit();
    });
}

/// Creates row menu callbacks that can rebuild the list after mutations.
fn build_query_row_actions(
    behavior: &QueryListBehavior,
    is_syncing_selection: Rc<Cell<bool>>,
) -> (Rc<dyn Fn(usize)>, Rc<dyn Fn(usize)>) {
    let on_rename: Rc<RefCell<Option<Rc<dyn Fn(usize)>>>> = Rc::new(RefCell::new(None));
    let on_delete: Rc<RefCell<Option<Rc<dyn Fn(usize)>>>> = Rc::new(RefCell::new(None));

    let rename_action: Rc<dyn Fn(usize)> = {
        let parent = behavior.parent.clone();
        let panel = behavior.panel.clone();
        let query_editor_state = behavior.query_editor_state.clone();
        let on_refresh_submit = behavior.on_refresh_submit.clone();
        let on_rename = on_rename.clone();
        let on_delete = on_delete.clone();
        Rc::new(move |index| {
            let current_name = query_editor_state
                .queries
                .borrow()
                .get(index)
                .map(|query| query.name.clone())
                .unwrap_or_default();
            if current_name.is_empty() {
                return;
            }

            let on_accept = {
                let parent_for_error = parent.clone();
                let panel = panel.clone();
                let query_editor_state = query_editor_state.clone();
                let on_refresh_submit = on_refresh_submit.clone();
                let on_rename = on_rename.clone();
                let on_delete = on_delete.clone();
                move |new_name: String| {
                    if let Err(error) = rename_report_query(
                        &mut query_editor_state.queries.borrow_mut(),
                        index,
                        &new_name,
                    ) {
                        show_query_error_dialog(
                            &parent_for_error,
                            "Unable to rename query",
                            &error,
                        );
                        return;
                    }
                    if let (Some(on_rename), Some(on_delete)) =
                        (on_rename.borrow().clone(), on_delete.borrow().clone())
                    {
                        refresh_query_list_rows_with_actions(
                            &panel.list,
                            &query_editor_state,
                            on_rename,
                            on_delete,
                        );
                    }
                    on_refresh_submit();
                }
            };
            show_rename_query_dialog(&parent, &current_name, on_accept);
        })
    };

    let delete_action: Rc<dyn Fn(usize)> = {
        let parent = behavior.parent.clone();
        let panel = behavior.panel.clone();
        let query_editor_state = behavior.query_editor_state.clone();
        let on_save_active = behavior.on_save_active.clone();
        let on_load_query = behavior.on_load_query.clone();
        let on_refresh_submit = behavior.on_refresh_submit.clone();
        let on_rename = on_rename.clone();
        let on_delete = on_delete.clone();
        Rc::new(move |index| {
            let query = query_editor_state.queries.borrow().get(index).cloned();
            let Some(query) = query else {
                return;
            };
            let on_confirm = {
                let parent_for_error = parent.clone();
                let panel = panel.clone();
                let query_editor_state = query_editor_state.clone();
                let on_save_active = on_save_active.clone();
                let on_load_query = on_load_query.clone();
                let on_refresh_submit = on_refresh_submit.clone();
                let is_syncing_selection = is_syncing_selection.clone();
                let on_rename = on_rename.clone();
                let on_delete = on_delete.clone();
                move || {
                    on_save_active();
                    if let Err(error) =
                        delete_report_query(&mut query_editor_state.queries.borrow_mut(), index)
                    {
                        show_query_error_dialog(
                            &parent_for_error,
                            "Unable to delete query",
                            &error,
                        );
                        return;
                    }

                    let query_count = query_editor_state.queries.borrow().len();
                    let next_index = if query_count == 0 {
                        0
                    } else {
                        query_editor_state.active_index.get().min(query_count - 1)
                    };
                    query_editor_state.active_index.set(next_index);
                    is_syncing_selection.set(true);
                    if let (Some(on_rename), Some(on_delete)) =
                        (on_rename.borrow().clone(), on_delete.borrow().clone())
                    {
                        refresh_query_list_rows_with_actions(
                            &panel.list,
                            &query_editor_state,
                            on_rename,
                            on_delete,
                        );
                    }
                    is_syncing_selection.set(false);
                    update_add_query_button_sensitivity(&panel.add_button, &query_editor_state);
                    let query_to_load =
                        query_editor_state.queries.borrow().get(next_index).cloned();
                    if let Some(query) = query_to_load {
                        /*
                         * Text-buffer updates emit changed signals before this
                         * callback returns, so the immutable query-list borrow
                         * must be dropped before loading the query controls.
                         */
                        on_load_query(query);
                    }
                    on_refresh_submit();
                }
            };
            show_delete_query_confirmation_dialog(&parent, &query, on_confirm);
        })
    };

    on_rename.replace(Some(rename_action.clone()));
    on_delete.replace(Some(delete_action.clone()));

    {
        let on_rename = rename_action.clone();
        behavior.panel.list.connect_row_activated(move |_, row| {
            let index = row.index();
            if index >= 0 {
                on_rename(index as usize);
            }
        });
    }

    (rename_action, delete_action)
}

/// Shows a small modal dialog used to rename one query.
fn show_rename_query_dialog<F>(parent: &gtk::Window, current_name: &str, on_accept: F)
where
    F: Fn(String) + 'static,
{
    AkhRenameItemDialog::new(current_name, move |new_name| {
        // The dialog widget now validates that the name is non-empty
        // and different from the original before invoking the callback
        on_accept(new_name);
    })
    .with_title("Rename Query")
    .with_subtitle("Query name")
    .with_description("Enter a new name for the query.")
    .show_modal(parent);
}

/// Confirms deletion of a named query before mutating the draft list.
fn show_delete_query_confirmation_dialog<F>(
    parent: &gtk::Window,
    query: &ReportQuery,
    on_confirm: F,
) where
    F: Fn() + 'static,
{
    build_delete_query_confirmation_dialog(query, on_confirm).show_modal(parent);
}

/// Builds the discard-style dialog used before deleting one query.
fn build_delete_query_confirmation_dialog<F>(query: &ReportQuery, on_confirm: F) -> AkhDiscardDialog
where
    F: Fn() + 'static,
{
    let detail = if query.query_text.trim().is_empty() {
        "This cannot be undone."
    } else {
        "This query contains SQL text. Deleting it will also delete that SQL. This cannot be undone."
    };
    AkhDiscardDialog::new(format!("Delete query '{}'?", query.name))
        .with_title("Delete Query")
        .with_message(format!("Delete query '{}'?", query.name))
        .with_description(detail)
        .with_cancel_label("Cancel")
        .with_discard_label("Delete")
        .with_save_button_visible(false)
        .with_esc_closable(true)
        .on_discard(on_confirm)
}

/// Builds the reusable error dialog used by query-list actions.
fn build_query_error_dialog(subtitle: &str, message: &str) -> AkhErrorDialog {
    AkhErrorDialog::new(message)
        .with_title("Error")
        .with_subtitle(subtitle)
}

/// Shows a small error dialog for query-list actions.
fn show_query_error_dialog(parent: &gtk::Window, subtitle: &str, message: &str) {
    build_query_error_dialog(subtitle, message).show_modal(parent);
}

#[cfg(test)]
mod tests {
    use super::{build_delete_query_confirmation_dialog, build_query_error_dialog};
    use crate::state::{QueryPart, ReportQuery};
    use relm4::gtk;
    use relm4::gtk::glib;
    use relm4::gtk::prelude::{ButtonExt, GtkWindowExt, WidgetExt};

    /// Builds a minimal query fixture for dialog tests.
    fn test_query(name: &str, query_text: &str) -> ReportQuery {
        ReportQuery {
            query_uuid: ReportQuery::new_uuid(),
            name: name.to_string(),
            sql_variant: "sqlite".to_string(),
            query_text: query_text.to_string(),
            query_parts: Vec::<QueryPart>::new(),
            connection_name: None,
        }
    }

    /// Verifies query-tab errors build the shared Blueprint-backed dialog with the expected text.
    #[gtk::test]
    fn show_query_error_dialog_uses_akh_error_dialog() {
        let parent = gtk::Window::builder()
            .application(&relm4::main_application())
            .build();
        let dialog = build_query_error_dialog(
            "Unable to rename query",
            "A query named 'Query 1' already exists.",
        );

        assert_eq!(
            dialog.window().title().as_deref(),
            Some("Error"),
            "The query-list dialog should keep the shared error window title."
        );
        assert_eq!(
            dialog.content().subtitle_text().as_deref(),
            Some("Unable to rename query"),
            "The Blueprint dialog subtitle should explain the action that failed."
        );
        assert!(
            dialog.content().is_subtitle_visible(),
            "The subtitle row should be visible when the caller provides text."
        );
        assert_eq!(
            dialog.content().message_text(),
            "A query named 'Query 1' already exists.",
            "The shared Blueprint dialog should preserve the original error text."
        );
        assert_eq!(
            dialog.content().button_label(),
            "OK",
            "The query error dialog should keep the default confirmation copy."
        );

        dialog.show_modal(&parent);
        assert!(
            dialog.window().is_modal(),
            "The query error dialog should still open modally."
        );
        assert!(
            dialog.window().transient_for().is_some(),
            "The query error dialog should remain transient for the supplied parent."
        );
    }

    /// Verifies query-tab delete dialogs build the shared Blueprint-backed discard dialog.
    #[gtk::test]
    fn show_delete_query_confirmation_dialog_uses_akh_discard_dialog() {
        let query_without_sql = test_query("Query 1", "");
        let query_with_sql = test_query("Query 2", "SELECT * FROM example");

        let dialog_without_sql = build_delete_query_confirmation_dialog(&query_without_sql, || {});
        assert_eq!(
            dialog_without_sql.window().title().as_deref(),
            Some("Delete Query"),
            "The query-delete dialog should keep the delete-specific title."
        );
        assert_eq!(
            dialog_without_sql.content().message_text(),
            "Delete query 'Query 1'?",
            "The delete dialog should keep the original query-specific warning."
        );
        assert_eq!(
            dialog_without_sql.content().description_text().as_deref(),
            Some("This cannot be undone."),
            "The dialog should preserve the short warning when the query has no SQL text."
        );
        assert_eq!(
            dialog_without_sql
                .content()
                .cancel_button()
                .label()
                .as_deref(),
            Some("Cancel"),
            "The cancel button label should stay the same."
        );
        assert_eq!(
            dialog_without_sql
                .content()
                .discard_button()
                .label()
                .as_deref(),
            Some("Delete"),
            "The destructive button should keep the delete label."
        );
        assert!(
            !dialog_without_sql.content().save_button().is_visible(),
            "The discard dialog should keep the save button hidden for query deletions."
        );
        assert!(
            dialog_without_sql.window().child().is_some(),
            "The query-delete discard dialog window should contain the Blueprint content widget."
        );

        let dialog_with_sql = build_delete_query_confirmation_dialog(&query_with_sql, || {});
        assert_eq!(
            dialog_with_sql.content().description_text().as_deref(),
            Some(
                "This query contains SQL text. Deleting it will also delete that SQL. This cannot be undone.",
            ),
            "The dialog should preserve the SQL-specific warning when SQL text exists."
        );
        assert!(
            dialog_with_sql.window().child().is_some(),
            "The query-delete discard dialog window should contain the Blueprint content widget when SQL text exists."
        );
    }

    /// Verifies the delete-query dialog closes when the cancel button is clicked.
    #[gtk::test]
    fn show_delete_query_confirmation_dialog_cancel_closes_the_dialog() {
        let query = test_query("Query 1", "");
        let dialog = build_delete_query_confirmation_dialog(&query, || {});
        dialog.show();

        assert!(
            dialog.window().is_visible(),
            "The delete-query dialog should be visible before cancel is clicked."
        );

        dialog.content().cancel_button().emit_clicked();
        glib::MainContext::default().iteration(false);

        assert!(
            !dialog.window().is_visible(),
            "The delete-query dialog should close after cancel is clicked."
        );
    }
}
