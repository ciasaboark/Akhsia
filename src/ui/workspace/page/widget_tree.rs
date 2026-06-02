use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::selection::{SelectionStateV1, SelectionTargetV1};
use crate::state::{
    PageObjectKindV1, PageObjectV1, QueryTableColumnV1, QueryTableObjectV1,
    TextFrameObjectV1, TextRunV1,
};

/// Describes one row in the page-set widget tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SelectableNodeV1 {
    /// Selection target associated with this row.
    pub(crate) target: SelectionTargetV1,
    /// Row classification used by the sidebar tree.
    pub(crate) kind: TreeRowKindV1,
    /// Label shown to the user.
    pub(crate) label: String,
    /// Tree depth used for indentation.
    pub(crate) depth: usize,
    /// Deterministic render order for stable testing.
    pub(crate) z_index: i32,
    /// Whether this row has nested children.
    pub(crate) has_children: bool,
    /// Whether the row is currently expanded.
    pub(crate) expanded: bool,
    /// Nested child rows for widgets that expose selectable sub-components.
    pub(crate) children: Vec<SelectableNodeV1>,
}

/// Identifies the kind of row rendered in the widget tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TreeRowKindV1 {
    /// A top-level widget row.
    TopLevelWidget,
    /// One query-table header row.
    QueryTableHeader,
    /// One query-table body-column row.
    QueryTableBodyColumn,
    /// The expand/collapse control associated with a parent row.
    ExpandCollapse,
}

/// Rebuilds the widget-tree sidebar in place.
pub(crate) fn show_widget_tree_sidebar(
    host: &gtk::Box,
    report_title: &str,
    objects: &[PageObjectV1],
    selection_state: Rc<RefCell<SelectionStateV1>>,
    expanded_widget_ids: Rc<RefCell<BTreeSet<String>>>,
    on_selection_changed: impl Fn(SelectionTargetV1) + Clone + 'static,
    on_tree_changed: impl Fn() + Clone + 'static,
) {
    clear_box_children(host);
    let widget = build_widget_tree_sidebar(
        report_title,
        objects,
        selection_state,
        expanded_widget_ids,
        on_selection_changed,
        on_tree_changed,
    );
    host.append(&widget);
}

/// Builds the widget-tree sidebar as a scrollable GTK widget.
pub(crate) fn build_widget_tree_sidebar(
    report_title: &str,
    objects: &[PageObjectV1],
    selection_state: Rc<RefCell<SelectionStateV1>>,
    expanded_widget_ids: Rc<RefCell<BTreeSet<String>>>,
    on_selection_changed: impl Fn(SelectionTargetV1) + Clone + 'static,
    on_tree_changed: impl Fn() + Clone + 'static,
) -> gtk::Widget {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.add_css_class("page-layout-widget-tree");

    let header = gtk::Label::new(Some("Components"));
    header.set_xalign(0.0);
    header.set_margin_top(14);
    header.set_margin_bottom(8);
    header.set_margin_start(14);
    header.set_margin_end(14);
    header.add_css_class("heading");
    root.append(&header);

    let report_label = gtk::Label::new(Some(report_title));
    report_label.set_xalign(0.0);
    report_label.set_margin_start(14);
    report_label.set_margin_end(14);
    report_label.set_margin_bottom(8);
    report_label.add_css_class("dim-label");
    root.append(&report_label);

    let list = gtk::Box::new(gtk::Orientation::Vertical, 4);
    list.set_hexpand(true);
    list.set_vexpand(true);
    list.set_margin_start(6);
    list.set_margin_end(6);
    list.set_margin_bottom(10);

    let nodes = build_widget_tree_nodes(objects, &expanded_widget_ids.borrow());
    let flattened_targets = flatten_tree_targets(&nodes);
    for node in &nodes {
        append_tree_node(
            &list,
            node,
            &selection_state,
            &expanded_widget_ids,
            &flattened_targets,
            on_selection_changed.clone(),
            on_tree_changed.clone(),
        );
    }

    if nodes.is_empty() {
        let empty = gtk::Label::new(Some("No widgets on this page set"));
        empty.set_margin_start(14);
        empty.set_margin_end(14);
        empty.set_margin_top(10);
        empty.set_xalign(0.0);
        empty.add_css_class("dim-label");
        root.append(&empty);
    } else {
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_vexpand(true);
        scroller.set_child(Some(&list));
        root.append(&scroller);
    }

    root.upcast()
}

/// Builds the pure tree model used by the widget tree and its tests.
pub(crate) fn build_widget_tree_nodes(
    objects: &[PageObjectV1],
    expanded_widget_ids: &BTreeSet<String>,
) -> Vec<SelectableNodeV1> {
    let mut widgets = objects.to_vec();
    widgets.sort_by(|a, b| b.z_index.cmp(&a.z_index).then_with(|| a.id.cmp(&b.id)));

    widgets
        .into_iter()
        .map(|object| build_widget_tree_node(object, expanded_widget_ids))
        .collect()
}

/// Builds one top-level tree node and its nested selectable children.
fn build_widget_tree_node(
    object: PageObjectV1,
    expanded_widget_ids: &BTreeSet<String>,
) -> SelectableNodeV1 {
    let has_children = matches!(object.kind, PageObjectKindV1::QueryTable(_));
    let expanded = has_children && expanded_widget_ids.contains(&object.id);
    let children = if expanded {
        query_table_child_nodes(&object)
    } else {
        Vec::new()
    };

    SelectableNodeV1 {
        target: SelectionTargetV1::Widget {
            widget_id: object.id.clone(),
        },
        kind: TreeRowKindV1::TopLevelWidget,
        label: widget_tree_label(&object),
        depth: 0,
        z_index: object.z_index,
        has_children,
        expanded,
        children,
    }
}

/// Builds the nested query-table child rows for one table widget.
fn query_table_child_nodes(object: &PageObjectV1) -> Vec<SelectableNodeV1> {
    let Some(query_table) = query_table_object(object) else {
        return Vec::new();
    };

    let mut rows = Vec::new();
    for (index, column) in query_table.columns.iter().enumerate() {
        rows.push(SelectableNodeV1 {
            target: SelectionTargetV1::SubComponent {
                widget_id: object.id.clone(),
                component_id: format!("header:{index}"),
            },
            kind: TreeRowKindV1::QueryTableHeader,
            label: query_table_header_label(column, index),
            depth: 1,
            z_index: object.z_index,
            has_children: false,
            expanded: false,
            children: Vec::new(),
        });
        rows.push(SelectableNodeV1 {
            target: SelectionTargetV1::SubComponent {
                widget_id: object.id.clone(),
                component_id: format!("column:{index}"),
            },
            kind: TreeRowKindV1::QueryTableBodyColumn,
            label: format!("Column {}", index + 1),
            depth: 1,
            z_index: object.z_index,
            has_children: false,
            expanded: false,
            children: Vec::new(),
        });
    }

    rows
}

/// Returns the query-table payload stored inside one page object.
fn query_table_object(object: &PageObjectV1) -> Option<&QueryTableObjectV1> {
    let PageObjectKindV1::QueryTable(table) = &object.kind else {
        return None;
    };
    Some(&table.table)
}

/// Returns a deterministic label for one top-level widget row.
fn widget_tree_label(object: &PageObjectV1) -> String {
    match &object.kind {
        PageObjectKindV1::TextFrame(text_frame) => text_frame_label(text_frame),
        PageObjectKindV1::ImageFrame(_) => "Image".to_string(),
        PageObjectKindV1::Line(_) => "Line".to_string(),
        PageObjectKindV1::QueryTable(table) => {
            if table.query_name.trim().is_empty() {
                "Query Table".to_string()
            } else {
                format!("Query Table <{}>", table.query_name)
            }
        }
    }
}

/// Returns a short summary for a text frame so the tree can distinguish common widgets.
fn text_frame_label(text_frame: &TextFrameObjectV1) -> String {
    match text_frame.runs.as_slice() {
        [TextRunV1::Literal { value }] if !value.trim().is_empty() => {
            format!("Text <{}>", truncate_label(value, 18))
        }
        [TextRunV1::GeneratedDate { .. }] => "Current Date".to_string(),
        [TextRunV1::ReportTitle] => "Report Title".to_string(),
        [TextRunV1::PageNumber] => "Page Number".to_string(),
        _ => "Text".to_string(),
    }
}

/// Returns a deterministic header label for one query-table header row.
fn query_table_header_label(column: &QueryTableColumnV1, index: usize) -> String {
    let label = column.label.trim();
    if label.is_empty() {
        return format!("Header <unnamed #{}>", index + 1);
    }
    format!("Header <#{} {}>", index + 1, truncate_label(label, 18))
}

/// Truncates one label to a stable short length for tree display.
fn truncate_label(value: &str, max_chars: usize) -> String {
    let mut text = value.chars().take(max_chars).collect::<String>();
    if value.chars().count() > max_chars {
        text.push('…');
    }
    text
}

/// Appends one tree node and its children to the sidebar list.
fn append_tree_node(
    list: &gtk::Box,
    node: &SelectableNodeV1,
    selection_state: &Rc<RefCell<SelectionStateV1>>,
    expanded_widget_ids: &Rc<RefCell<BTreeSet<String>>>,
    flattened_targets: &[SelectionTargetV1],
    on_selection_changed: impl Fn(SelectionTargetV1) + Clone + 'static,
    on_tree_changed: impl Fn() + Clone + 'static,
) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.set_hexpand(true);
    row.set_margin_start((node.depth as i32) * 18 + 6);
    row.set_margin_top(2);
    row.set_margin_bottom(2);

    if node.has_children {
        let toggle = gtk::Button::with_label(if node.expanded { "−" } else { "+" });
        toggle.set_width_request(28);
        let widget_id = node.target.widget_id().to_string();
        let expanded_widget_ids_for_toggle = expanded_widget_ids.clone();
        let on_tree_changed_for_toggle = on_tree_changed.clone();
        toggle.connect_clicked(move |_| {
            toggle_widget_tree_expanded(
                &widget_id,
                &expanded_widget_ids_for_toggle,
                on_tree_changed_for_toggle.clone(),
            );
        });
        row.append(&toggle);
    } else {
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_width_request(28);
        row.append(&spacer);
    }

    let button = gtk::Button::with_label(&node.label);
    button.set_halign(gtk::Align::Start);
    button.set_hexpand(true);
    button.add_css_class("flat");
    if is_target_selected(selection_state.borrow().selected_targets(), &node.target) {
        button.add_css_class("suggested-action");
    }
    if node.has_children {
        button.set_tooltip_text(Some("Click to select this widget. Click the arrow to expand or collapse its sub-components."));
    } else {
        button.set_tooltip_text(Some("Click to select this sub-component."));
    }
    {
        let selection_state = selection_state.clone();
        let expanded_widget_ids = expanded_widget_ids.clone();
        let on_selection_changed = on_selection_changed.clone();
        let target = node.target.clone();
        let flattened_targets = flattened_targets.to_vec();
        let gesture = gtk::GestureClick::new();
        gesture.connect_pressed(move |gesture, _, _, _| {
            let modifiers = gesture.current_event_state();
            let mut selection = selection_state.borrow_mut();
            if modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
                selection.extend(target.clone(), &flattened_targets);
            } else if modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
                selection.toggle(target.clone());
            } else {
                selection.replace(target.clone());
            }
            drop(selection);
            on_selection_changed(target.clone());
            let _ = &expanded_widget_ids;
        });
        button.add_controller(gesture);
    }
    row.append(&button);

    list.append(&row);

    for child in &node.children {
        append_tree_node(
            list,
            child,
            selection_state,
            expanded_widget_ids,
            flattened_targets,
            on_selection_changed.clone(),
            on_tree_changed.clone(),
        );
    }
}

/// Returns a flattened list of targets in the same order they are displayed.
fn flatten_tree_targets(nodes: &[SelectableNodeV1]) -> Vec<SelectionTargetV1> {
    let mut targets = Vec::new();
    for node in nodes {
        targets.push(node.target.clone());
        targets.extend(flatten_tree_targets(&node.children));
    }
    targets
}

/// Returns true when a target is already selected.
fn is_target_selected(selected_targets: &[SelectionTargetV1], target: &SelectionTargetV1) -> bool {
    selected_targets.iter().any(|selected| selected == target)
}

/// Toggles the expanded state for one widget and rebuilds the displayed tree.
fn toggle_widget_tree_expanded(
    widget_id: &str,
    expanded_widget_ids: &Rc<RefCell<BTreeSet<String>>>,
    on_tree_changed: impl Fn() + Clone + 'static,
) {
    let mut expanded_widget_ids = expanded_widget_ids.borrow_mut();
    if !expanded_widget_ids.insert(widget_id.to_string()) {
        expanded_widget_ids.remove(widget_id);
    }
    drop(expanded_widget_ids);
    on_tree_changed();
}

/// Removes every child from one GTK box.
fn clear_box_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        build_widget_tree_nodes, query_table_header_label, TreeRowKindV1,
    };
    use crate::state::{
        LengthV1, PageObjectKindV1, PageObjectV1, QueryTableColumnV1, QueryTableFrameObjectV1,
        QueryTableObjectV1, RectV1, TextFrameObjectV1,
    };
    use std::collections::BTreeSet;

    /// Builds a point-space rectangle for widget tree fixtures.
    fn rect(x: f64, y: f64, width: f64, height: f64) -> RectV1 {
        RectV1::new(
            LengthV1::points(x),
            LengthV1::points(y),
            LengthV1::points(width),
            LengthV1::points(height),
        )
    }

    /// Builds a widget tree fixture with the requested z-index and kind.
    fn widget(id: &str, z_index: i32, kind: PageObjectKindV1) -> PageObjectV1 {
        let mut object = PageObjectV1::new(id.to_string(), "page-1".to_string(), rect(0.0, 0.0, 10.0, 10.0), kind);
        object.z_index = z_index;
        object
    }

    /// Confirms the tree sorts top-level widgets by descending z-index and stable ID.
    #[test]
    fn widget_tree_orders_top_level_widgets_by_descending_z_index_then_id() {
        let objects = vec![
            widget(
                "b",
                2,
                PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("B".to_string())),
            ),
            widget(
                "a",
                2,
                PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("A".to_string())),
            ),
            widget(
                "front",
                5,
                PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("Front".to_string())),
            ),
        ];
        let expanded = BTreeSet::new();

        let nodes = build_widget_tree_nodes(&objects, &expanded);

        assert_eq!(
            nodes
                .iter()
                .map(|node| node.target.widget_id().to_string())
                .collect::<Vec<_>>(),
            vec!["front", "a", "b"]
        );
    }

    /// Confirms query tables expose nested header and column rows.
    #[test]
    fn widget_tree_includes_query_table_sub_components_as_nested_rows() {
        let mut table = QueryTableObjectV1::new();
        table.columns.push(QueryTableColumnV1::field(
            "column-1".to_string(),
            "first_name".to_string(),
            "First Name".to_string(),
        ));
        table.columns.push(QueryTableColumnV1::field(
            "column-2".to_string(),
            "last_name".to_string(),
            "Last Name".to_string(),
        ));
        let objects = vec![widget(
            "query-table",
            1,
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                query_name: "Query 1".to_string(),
                table,
            }),
        )];
        let mut expanded = BTreeSet::new();
        expanded.insert("query-table".to_string());

        let nodes = build_widget_tree_nodes(&objects, &expanded);

        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].label, "Query Table <Query 1>");
        assert!(nodes[0].has_children);
        assert_eq!(
            nodes[0]
                .children
                .iter()
                .map(|child| (child.kind.clone(), child.label.clone()))
                .collect::<Vec<_>>(),
            vec![
                (TreeRowKindV1::QueryTableHeader, "Header <#1 First Name>".to_string()),
                (TreeRowKindV1::QueryTableBodyColumn, "Column 1".to_string()),
                (TreeRowKindV1::QueryTableHeader, "Header <#2 Last Name>".to_string()),
                (TreeRowKindV1::QueryTableBodyColumn, "Column 2".to_string()),
            ]
        );
    }

    /// Confirms empty query-table headers receive a stable placeholder label.
    #[test]
    fn widget_tree_uses_placeholder_text_when_a_header_label_is_empty() {
        let label = query_table_header_label(
            &QueryTableColumnV1::field(
                "column-1".to_string(),
                "amount".to_string(),
                String::new(),
            ),
            0,
        );

        assert_eq!(label, "Header <unnamed #1>");
    }
}
