use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use super::child::{
    QueryTableChildKindV1, QueryTableChildSelectionV1, query_table_child_kind_label,
    query_table_child_label_values, query_table_child_selection, query_table_child_style_values,
    restore_hidden_query_table_column_to_far_right, update_query_table_frame,
};
use super::controls::append_query_table_style_controls;
use super::table_controls::{
    TableEditContext, append_borders_controls, append_table_background_controls, append_query_binding_controls, append_column_arrangement_controls,
    append_column_format_controls,
};
use crate::state::{EditHistory, PageFrameV1, PageObjectV1, QueryTableFrameObjectV1};
use crate::ui::workspace::page_layout::editor::geometry_controls;
use crate::ui::workspace::page_layout::editor::inspector::{
    build_delete_object_button, pinned_footer, show_selected_object_inspector,
};
use crate::ui::workspace::page_layout::editor::panel_rows::{
    append_footer, card_column, card_row, panel_title, spin_row,
};
use crate::ui::workspace::page_layout::editor::interaction::update_object_frame_from_inspector;
use crate::ui::workspace::page_layout::editor::selection::{
    SelectionPropertyStateV1, SelectionState, SelectionTargetV1,
};
use crate::ui::workspace::page_layout::editor::widget_tree;
use crate::ui::workspace::page_layout::editor::{
    EditorViewportState, MIN_OBJECT_SIZE_PT, PageEditorEdit,
};

/// Builds the top-level inspector controls for a query-table widget.
pub(crate) fn build_query_table_widget_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    _assets: Rc<RefCell<crate::state::ReportAssetsV1>>,
    _attachments: Rc<RefCell<crate::state::ReportAttachmentsV1>>,
    _report_file_path: Option<PathBuf>,
    _assets_changed: Rc<dyn Fn()>,
    _attachments_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    query_table: QueryTableFrameObjectV1,
    canvas: gtk::DrawingArea,
) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = card_column();
    scroller.set_child(Some(&root));

    root.append(&panel_title("Query Table"));

    append_query_binding_controls(
        &root,
        &TableEditContext {
            objects: objects.clone(),
            history: history.clone(),
            history_changed: history_changed.clone(),
            objects_changed: objects_changed.clone(),
            object_id: object_id.clone(),
            canvas: canvas.clone(),
        },
        &query_table.query_id,
        state.borrow().queries.clone(),
    );

    // The columns come from a report's query. A template's table has none to hide or restore.
    if state.borrow().mode == crate::ui::workspace::page_layout::editor::EditorMode::Report {
        let hidden_group = adw::PreferencesGroup::builder().title("Hidden Columns").build();
        let hidden_columns = query_table
            .table
            .columns
            .iter()
            .enumerate()
            .filter(|(_, column)| !column.visible)
            .map(|(index, column)| (index, column.clone()))
            .collect::<Vec<_>>();
        if hidden_columns.is_empty() {
            hidden_group.set_description(Some("No hidden columns"));
        } else {
            for (index, column) in hidden_columns {
                let row = adw::ActionRow::builder()
                    .title(gtk::glib::markup_escape_text(&widget_tree::query_table_child_label(
                        "Hidden", &column, index,
                    )))
                    .build();
                let restore = gtk::Button::from_icon_name("edit-undo-symbolic");
                restore.set_valign(gtk::Align::Center);
                restore.add_css_class("flat");
                restore.set_tooltip_text(Some("Restore column"));
                {
                    let objects = objects.clone();
                    let history = history.clone();
                    let history_changed = history_changed.clone();
                    let objects_changed = objects_changed.clone();
                    let object_id = object_id.clone();
                    let canvas = canvas.clone();
                    restore.connect_clicked(move |_| {
                        update_query_table_frame(
                            &objects,
                            &history,
                            &history_changed,
                            &objects_changed,
                            &object_id,
                            |query_table| {
                                restore_hidden_query_table_column_to_far_right(query_table, &column.id);
                            },
                        );
                        canvas.queue_draw();
                        crate::ui::workspace::page_layout::editor::request_sidebar_refresh();
                    });
                }
                row.add_suffix(&restore);
                hidden_group.add(&row);
            }
        }
        root.append(&hidden_group);
    }

    let geometry_object_id = object_id.clone();
    let geometry_objects = objects.clone();
    let geometry_history = history.clone();
    let geometry_history_changed = history_changed.clone();
    let geometry_objects_changed = objects_changed.clone();
    let geometry_canvas = canvas.clone();
    let alignment = geometry_controls::build(
        &object_frame,
        MIN_OBJECT_SIZE_PT,
        move |frame| {
            update_object_frame_from_inspector(
                &geometry_objects,
                &geometry_history,
                &geometry_history_changed,
                &geometry_objects_changed,
                &geometry_object_id,
                frame,
            );
            geometry_canvas.queue_draw();
        },
    );

    root.append(&alignment);

    append_borders_controls(
        &root,
        &TableEditContext {
            objects: objects.clone(),
            history: history.clone(),
            history_changed: history_changed.clone(),
            objects_changed: objects_changed.clone(),
            object_id: object_id.clone(),
            canvas: canvas.clone(),
        },
        &query_table.table.borders,
    );

    append_table_background_controls(
        &root,
        &TableEditContext {
            objects: objects.clone(),
            history: history.clone(),
            history_changed: history_changed.clone(),
            objects_changed: objects_changed.clone(),
            object_id: object_id.clone(),
            canvas: canvas.clone(),
        },
        query_table.table.background_color.as_deref(),
    );

    content.append(&scroller);
    let footer = pinned_footer();
    footer.append(&build_delete_object_button(
        state,
        objects,
        selection_state,
        history,
        history_changed,
        objects_changed,
        host.clone(),
        canvas,
    ));
    append_footer(&content, &footer);
    host.append(&content);
}

/// Builds the nested inspector controls for a query-table child selection.
pub(crate) fn build_query_table_child_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    assets: Rc<RefCell<crate::state::ReportAssetsV1>>,
    attachments: Rc<RefCell<crate::state::ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    _object_frame: PageFrameV1,
    query_table: QueryTableFrameObjectV1,
    canvas: gtk::DrawingArea,
    selected_targets: Vec<SelectionTargetV1>,
) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = card_column();
    scroller.set_child(Some(&root));

    let breadcrumb = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    // The panel header takes this over, so the way back to the whole widget is always in view.
    breadcrumb.set_widget_name(crate::ui::workspace::page_layout::editor::inspector::BREADCRUMB_NAME);
    // A link label, not a button, so the text lines up with the heading of a whole widget's panel.
    let back = gtk::Label::new(None);
    back.set_markup("<a href=\"widget\">Query Table</a>");
    back.add_css_class("heading");
    // Returns the inspector to the whole table, e.g. after a column is hidden.
    let go_to_table: Rc<dyn Fn()> = {
        let selection_state = selection_state.clone();
        let object_id = object_id.clone();
        let state = state.clone();
        let objects = objects.clone();
        let assets = assets.clone();
        let attachments = attachments.clone();
        let report_file_path = report_file_path.clone();
        let assets_changed = assets_changed.clone();
        let attachments_changed = attachments_changed.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let host = host.clone();
        let canvas = canvas.clone();
        Rc::new(move || {
            selection_state
                .borrow_mut()
                .replace(SelectionTargetV1::Widget {
                    widget_id: object_id.clone(),
                });
            // Rebuild the tree too, so hidden or moved columns show up correctly.
            if crate::ui::workspace::page_layout::editor::request_sidebar_refresh() {
                return;
            }
            show_selected_object_inspector(
                &host,
                state.clone(),
                objects.clone(),
                selection_state.clone(),
                assets.clone(),
                attachments.clone(),
                report_file_path.clone(),
                assets_changed.clone(),
                attachments_changed.clone(),
                history.clone(),
                history_changed.clone(),
                objects_changed.clone(),
                canvas.clone(),
            );
        })
    };
    {
        let go_to_table = go_to_table.clone();
        back.connect_activate_link(move |_, _| {
            go_to_table();
            gtk::glib::Propagation::Stop
        });
    }
    breadcrumb.append(&back);
    let separator = gtk::Label::new(Some(">"));
    separator.add_css_class("heading");
    breadcrumb.append(&separator);
    let kind = gtk::Label::new(Some(query_table_child_kind_label(&selected_targets)));
    kind.add_css_class("heading");
    breadcrumb.append(&kind);
    root.append(&breadcrumb);

    let Some(selection) = query_table_child_selection(&selection_state.borrow(), &object_id) else {
        let label = gtk::Label::new(Some("No query-table child selected"));
        label.add_css_class("dim-label");
        root.append(&label);
        content.append(&scroller);
        host.append(&content);
        return;
    };

    let selected_styles = query_table_child_style_values(&query_table, &selection);
    let selected_labels = query_table_child_label_values(&query_table, &selection);
    let background_colors = selected_styles
        .iter()
        .map(|style| {
            style
                .as_ref()
                .map(|style| style.style.background_color.clone())
        })
        .collect::<Vec<_>>();
    let background_color_state = SelectionPropertyStateV1::from_values(&background_colors);

    if matches!(selection.kind, QueryTableChildKindV1::HeaderCell) {
        let initial_header_label = selected_labels
            .iter()
            .flatten()
            .next()
            .cloned()
            .unwrap_or_default();
        append_query_table_header_text_editor(
            &root,
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            selection.clone(),
            initial_header_label,
            canvas.clone(),
        );
    }

    append_query_table_style_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        selection.clone(),
        selected_styles
            .iter()
            .flatten()
            .next()
            .cloned()
            .unwrap_or_default(),
        background_color_state,
        canvas.clone(),
    );

    let footer = pinned_footer();
    let hide_button = append_query_table_column_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        selection.clone(),
        query_table
            .table
            .columns
            .get(selection.column_indices.first().copied().unwrap_or(0))
            .map_or(100.0, |column| column.width),
        go_to_table.clone(),
        canvas.clone(),
    );

    let table_context = TableEditContext {
        objects: objects.clone(),
        history: history.clone(),
        history_changed: history_changed.clone(),
        objects_changed: objects_changed.clone(),
        object_id: object_id.clone(),
        canvas: canvas.clone(),
    };
    append_column_arrangement_controls(&footer, &table_context, &selection, go_to_table);
    footer.append(&hide_button);
    let initial_format = query_table
        .table
        .columns
        .get(selection.column_indices.first().copied().unwrap_or(0))
        .map(|column| column.format.clone())
        .unwrap_or_default();
    // The data type and format belong to the column's data cells. A header cell shows its text
    // as typed, so only the column's panel offers them.
    if matches!(selection.kind, QueryTableChildKindV1::Column) {
        append_column_format_controls(&root, &table_context, &selection, &initial_format);
    }

    content.append(&scroller);
    append_footer(&content, &footer);
    host.append(&content);
}

thread_local! {
    /// Set by a double click on a header cell: the next Header Text field takes the focus.
    static FOCUS_HEADER_TEXT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Asks for the Header Text field of the next inspector to take the focus with its text selected,
/// so a header can be retyped straight away.
pub(crate) fn request_header_text_focus() {
    FOCUS_HEADER_TEXT.with(|flag| flag.set(true));
}

/// Appends the editable header title field for selected query-table header cells.
fn append_query_table_header_text_editor(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    selection: QueryTableChildSelectionV1,
    initial_label: String,
    canvas: gtk::DrawingArea,
) {
    let text_view = gtk::TextView::new();
    text_view.set_wrap_mode(gtk::WrapMode::WordChar);
    text_view.set_hexpand(true);
    text_view.set_vexpand(false);
    text_view.set_size_request(-1, 56);
    text_view.add_css_class("page-layout-text-entry");

    let buffer = gtk::TextBuffer::new(None);
    buffer.set_text(&initial_label);
    text_view.set_buffer(Some(&buffer));
    if FOCUS_HEADER_TEXT.with(|flag| flag.replace(false)) {
        // Once the inspector is on screen, focus the field and select what is in it.
        let (text_view, buffer) = (text_view.clone(), buffer.clone());
        gtk::glib::idle_add_local_once(move || {
            text_view.grab_focus();
            let (start, end) = (buffer.start_iter(), buffer.end_iter());
            buffer.select_range(&start, &end);
        });
    }
    buffer.connect_changed(move |buffer| {
        let start = buffer.start_iter();
        let end = buffer.end_iter();
        let label = buffer.text(&start, &end, true).to_string();
        super::child::update_query_table_child_labels(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            &selection,
            move |current| {
                *current = label.clone();
            },
        );
        canvas.queue_draw();
    });
    let group = adw::PreferencesGroup::builder().title("Header Text").build();
    group.add(&card_row(&text_view));
    root.append(&group);
}

/// Appends the width field and Hide Column button for the selected column.
fn append_query_table_column_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    selection: QueryTableChildSelectionV1,
    initial_width: f64,
    go_to_table: Rc<dyn Fn()>,
    canvas: gtk::DrawingArea,
) -> gtk::Button {
    let width = spin_row(
        "Width (pt)",
        initial_width.clamp(MIN_COLUMN_WIDTH_PT, MAX_COLUMN_WIDTH_PT),
        MIN_COLUMN_WIDTH_PT,
        MAX_COLUMN_WIDTH_PT,
        5.0,
        0,
    );
    width.set_tooltip_text(Some(
        "Columns that no longer fit on the page move to the next page. A column is never wider than the table.",
    ));
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let selection = selection.clone();
        let canvas = canvas.clone();
        width.connect_value_notify(move |spin| {
            let value = spin.value();
            update_query_table_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |query_table| {
                    for index in &selection.column_indices {
                        if let Some(column) = query_table.table.columns.get_mut(*index) {
                            column.width = value;
                        }
                    }
                },
            );
            canvas.queue_draw();
        });
    }
    let column_group = adw::PreferencesGroup::builder().title("Column").build();
    column_group.add(&width);
    root.append(&column_group);

    let hide = gtk::Button::with_label("Hide Column");
    hide.set_tooltip_text(Some("Hide this column. Restore it from the table's Hidden Columns list."));
    hide.connect_clicked(move |_| {
        update_query_table_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |query_table| {
                for index in &selection.column_indices {
                    if let Some(column) = query_table.table.columns.get_mut(*index) {
                        column.visible = false;
                    }
                }
            },
        );
        canvas.queue_draw();
        go_to_table();
    });
    hide
}

/// Narrowest width a column can be given in the inspector.
const MIN_COLUMN_WIDTH_PT: f64 = 20.0;
/// Widest width a column can be given in the inspector; the renderer also clamps to the table.
const MAX_COLUMN_WIDTH_PT: f64 = 2000.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{LengthV1, PageSetupV1, QueryTableObjectV1};
    use crate::ui::workspace::page_layout::common::layout_adapter::AvailableQuery;
    use crate::ui::workspace::page_layout::editor::EditorMode;

    fn labels(widget: &gtk::Widget, found: &mut Vec<String>) {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            found.push(label.text().to_string());
        }
        if let Some(row) = widget.downcast_ref::<adw::PreferencesGroup>() {
            if let Some(title) = Some(row.title()).filter(|title| !title.is_empty()) {
                found.push(title.to_string());
            }
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            labels(&current, found);
            child = current.next_sibling();
        }
    }

    /// What the panel of a query table shows, for an editor of this kind.
    fn panel_labels(mode: EditorMode, queries: Vec<AvailableQuery>) -> Vec<String> {
        let mut state =
            EditorViewportState::new(PageSetupV1::default(), 612.0, 792.0);
        state.mode = mode;
        state.queries = Rc::new(queries);
        let host = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let frame = PageFrameV1 {
            origin: Default::default(),
            x: LengthV1::points(0.0),
            y: LengthV1::points(0.0),
            width: LengthV1::points(200.0),
            height: LengthV1::points(100.0),
        };
        build_query_table_widget_inspector(
            &host,
            Rc::new(RefCell::new(state)),
            Rc::new(RefCell::new(Vec::new())),
            Rc::new(RefCell::new(SelectionState::new())),
            Default::default(),
            Default::default(),
            None,
            Rc::new(|| {}),
            Rc::new(|| {}),
            Rc::new(RefCell::new(EditHistory::new(10))),
            Rc::new(|_, _, _| {}),
            Rc::new(|| {}),
            "table".to_string(),
            frame,
            QueryTableFrameObjectV1 { query_id: String::new(), table: QueryTableObjectV1::new() },
            gtk::DrawingArea::new(),
        );
        let mut found = Vec::new();
        labels(host.upcast_ref(), &mut found);
        found
    }

    /// A report's table can be linked to a query and has hidden columns to restore; a template's has
    /// no query and no columns, so neither is offered.
    #[gtk::test]
    fn a_templates_query_table_panel_offers_no_query_and_no_hidden_columns() {
        adw::init().unwrap();
        let query = AvailableQuery { name: "Sales".to_string(), uuid: uuid::Uuid::new_v4(), result: None, database_label: None };
        let report = panel_labels(EditorMode::Report, vec![query]);
        assert!(report.iter().any(|text| text == "Query"), "{report:?}");
        assert!(report.iter().any(|text| text == "Hidden Columns"), "{report:?}");

        let template = panel_labels(EditorMode::Template, Vec::new());
        assert!(!template.iter().any(|text| text == "Query" || text == "Hidden Columns"), "{template:?}");
        // Its look is still editable.
        assert!(template.iter().any(|text| text == "Borders"), "{template:?}");
    }
}
