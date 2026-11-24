use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{
    PageObjectKindV1, PageObjectV1, QueryColumnSourceV1, QueryTableColumnV1, TextFrameObjectV1,
    TextRunV1,
};
use crate::ui::workspace::page_layout::common::layout_adapter::AvailableQuery;
use crate::ui::workspace::page_layout::editor::selection::{SelectionState, SelectionTargetV1};

/// Identifies a new widget the page-tree popup can create.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PageWidgetCreationKindV1 {
    /// Creates a blank literal text frame.
    Text,
    /// Creates a report title widget.
    ReportTitle,
    /// Creates a database name widget.
    DatabaseName,
    /// Creates a page number widget.
    PageNumber,
    /// Creates a current-date widget.
    CurrentDate,
    /// Creates a line widget.
    Line,
    /// Creates an image widget.
    Image,
    /// Creates a watermark widget.
    Watermark,
    /// Creates a query table widget.
    QueryTable,
    /// Creates a chart widget.
    Chart,
}

impl PageWidgetCreationKindV1 {
    /// Returns the user-facing label shown in the add-widget popup.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::ReportTitle => "Report Title",
            Self::DatabaseName => "Database Name",
            Self::PageNumber => "Page Number",
            Self::CurrentDate => "Current Date",
            Self::Line => "Line",
            Self::Image => "Image",
            Self::Watermark => "Watermark",
            Self::QueryTable => "Query Table",
            Self::Chart => "Chart",
        }
    }

    /// Returns the bundled icon shown beside the label in the add-widget list.
    pub(crate) fn icon_name(self) -> &'static str {
        match self {
            Self::Text => "widget-text-symbolic",
            Self::ReportTitle => "widget-report-title-symbolic",
            Self::DatabaseName => "widget-database-name-symbolic",
            Self::PageNumber => "widget-page-number-symbolic",
            Self::CurrentDate => "widget-date-time-symbolic",
            Self::Line => "widget-vertical-divider-symbolic",
            Self::Image => "widget-image-symbolic",
            Self::Watermark => "widget-watermark-symbolic",
            Self::QueryTable => "widget-query-table-symbolic",
            Self::Chart => "widget-chart-symbolic",
        }
    }

    /// Returns the popup choices in the order the UI should display them.
    pub(crate) fn all() -> [Self; 10] {
        [
            Self::Text,
            Self::ReportTitle,
            Self::DatabaseName,
            Self::PageNumber,
            Self::CurrentDate,
            Self::Line,
            Self::Image,
            Self::Watermark,
            Self::QueryTable,
            Self::Chart,
        ]
    }
}

/// Describes one row in the page-set widget tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SelectableNodeV1 {
    /// Selection target associated with this row.
    pub(crate) target: SelectionTargetV1,
    /// Row classification used by the sidebar tree.
    pub(crate) kind: TreeRowKindV1,
    /// Label shown to the user.
    pub(crate) label: String,
    /// Name of the icon drawn before the label, for top-level widgets.
    pub(crate) icon_name: Option<&'static str>,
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
    /// Whether the label is struck through, as the row of something left out of a chart is.
    pub(crate) struck: bool,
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
    /// One component of a chart, such as its legend or an axis.
    ChartComponent,
}

thread_local! {
    /// Widgets whose rows should be opened the next time the tree is built, such as a chart that
    /// has just been given a type and so has components to show.
    static EXPAND_ON_NEXT_BUILD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Asks for a widget's row to be open the next time the tree is built.
pub(crate) fn expand_on_next_build(widget_id: &str) {
    EXPAND_ON_NEXT_BUILD.with(|pending| pending.borrow_mut().push(widget_id.to_string()));
}

/// Opens the rows that were asked for.
fn apply_expand_requests(expanded_widget_ids: &mut BTreeSet<String>) {
    EXPAND_ON_NEXT_BUILD.with(|pending| expanded_widget_ids.extend(pending.borrow_mut().drain(..)));
}

/// The id of a chart component's row under its widget: the part before the colon is the group a
/// range selection stays within.
pub(crate) fn chart_component_row_id(component: crate::state::ChartComponentV1) -> String {
    format!("component:{}", component.id())
}

/// Returns the component a selection id names, when it is one of a chart's.
pub(crate) fn chart_component_of_row_id(row_id: &str) -> Option<crate::state::ChartComponentV1> {
    crate::state::ChartComponentV1::from_id(row_id.strip_prefix("component:")?)
}

/// The id of a series' row under its chart.
pub(crate) fn chart_series_row_id(series_id: &str) -> String {
    format!("series:{series_id}")
}

/// Returns the id of the series a selection id names, when it is one of a chart's.
pub(crate) fn chart_series_of_row_id(row_id: &str) -> Option<&str> {
    row_id.strip_prefix("series:").filter(|id| !id.is_empty())
}

/// The id of an entry's row under its series: the series' id and the entry's key.
pub(crate) fn chart_entry_row_id(series_id: &str, key: &str) -> String {
    format!("entry:{series_id}/{key}")
}

/// Returns the series id and the entry key a selection id names, when it is an entry's.
pub(crate) fn chart_entry_of_row_id(row_id: &str) -> Option<(&str, &str)> {
    row_id.strip_prefix("entry:").and_then(|rest| rest.split_once('/')).filter(|(series_id, _)| !series_id.is_empty())
}

/// How many entries of a series the tree lists before it says how many more there are.
const MAX_LISTED_ENTRIES: usize = 25;

/// The id of the row that stands for the entries a series' row does not list.
pub(crate) fn chart_more_row_id(series_id: &str) -> String {
    format!("more:{series_id}")
}

/// Returns the id of the series whose unlisted entries a selection id stands for.
pub(crate) fn chart_more_of_row_id(row_id: &str) -> Option<&str> {
    row_id.strip_prefix("more:").filter(|id| !id.is_empty())
}

/// Builds the widget-tree sidebar as a scrollable GTK widget.
pub(crate) fn build_widget_tree_sidebar(
    _report_title: &str,
    objects: &[PageObjectV1],
    query_result_column_names: &[String],
    query_result_column_names_by_query_id: &HashMap<String, Vec<String>>,
    queries: &[AvailableQuery],
    selection_state: Rc<RefCell<SelectionState>>,
    expanded_widget_ids: Rc<RefCell<BTreeSet<String>>>,
    on_widget_added: impl Fn(PageWidgetCreationKindV1) + Clone + 'static,
    on_move_selection_z: impl Fn(i32) + Clone + 'static,
    on_selection_changed: impl Fn(SelectionTargetV1) + Clone + 'static,
    on_tree_changed: impl Fn() + Clone + 'static,
    on_context_menu: impl Fn(SelectionTargetV1, &gtk::Widget, f64, f64) + Clone + 'static,
) -> gtk::Widget {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.add_css_class("page-layout-widget-tree");

    let header = build_widget_tree_header(
        selection_state.clone(),
        on_widget_added,
        on_move_selection_z,
    );
    root.append(&header);

    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    list.set_hexpand(true);
    list.set_vexpand(true);
    list.set_margin_start(6);
    list.set_margin_end(6);
    list.set_margin_bottom(10);

    apply_expand_requests(&mut expanded_widget_ids.borrow_mut());
    let nodes = build_widget_tree_nodes(
        objects,
        query_result_column_names,
        query_result_column_names_by_query_id,
        &expanded_widget_ids.borrow(),
        queries,
    );
    let flattened_targets = flatten_tree_targets(&nodes);
    for (index, node) in nodes.iter().enumerate() {
        append_tree_node(
            &list,
            node,
            index + 1 == nodes.len(),
            &selection_state,
            &expanded_widget_ids,
            &flattened_targets,
            on_tree_changed.clone(),
            on_selection_changed.clone(),
            on_context_menu.clone(),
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

/// Builds the widget-tree header line with move and add controls.
fn build_widget_tree_header(
    _selection_state: Rc<RefCell<SelectionState>>,
    on_widget_added: impl Fn(PageWidgetCreationKindV1) + Clone + 'static,
    on_move_selection_z: impl Fn(i32) + Clone + 'static,
) -> gtk::Box {
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header.set_margin_top(14);
    header.set_margin_bottom(8);
    header.set_margin_start(14);
    header.set_margin_end(14);

    let title = gtk::Label::new(Some("Page Components"));
    title.set_xalign(0.0);
    title.add_css_class("heading");
    header.append(&title);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    header.append(&spacer);

    let move_up = gtk::Button::new();
    move_up.set_tooltip_text(Some("Move selected widget up"));
    move_up.set_child(Some(&gtk::Image::from_icon_name("go-up-symbolic")));
    move_up.add_css_class("flat");
    move_up.add_css_class("page-layout-tree-icon");
    move_up.set_sensitive(false);
    {
        let on_move_selection_z = on_move_selection_z.clone();
        move_up.connect_clicked(move |_| {
            on_move_selection_z(1);
        });
    }
    header.append(&move_up);

    let move_down = gtk::Button::new();
    move_down.set_tooltip_text(Some("Move selected widget down"));
    move_down.set_child(Some(&gtk::Image::from_icon_name("go-down-symbolic")));
    move_down.add_css_class("flat");
    move_down.add_css_class("page-layout-tree-icon");
    move_down.set_sensitive(false);
    {
        let on_move_selection_z = on_move_selection_z.clone();
        move_down.connect_clicked(move |_| {
            on_move_selection_z(-1);
        });
    }
    header.append(&move_down);

    let add_button = gtk::MenuButton::new();
    add_button.set_tooltip_text(Some("Add page widget"));
    add_button.set_child(Some(&gtk::Image::from_icon_name("list-add-symbolic")));
    add_button.set_has_frame(false);
    add_button.add_css_class("flat");
    add_button.add_css_class("page-layout-tree-icon");
    add_button.set_popover(Some(&build_widget_creation_popover(on_widget_added)));
    header.append(&add_button);

    header
}

/// Builds the add-widget popup attached to the widget-tree header.
fn build_widget_creation_popover(
    on_widget_added: impl Fn(PageWidgetCreationKindV1) + Clone + 'static,
) -> gtk::Popover {
    let popover = gtk::Popover::new();
    // A list of rows, each an icon and a name, all starting at the left edge.
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("navigation-sidebar");
    for kind in PageWidgetCreationKindV1::all() {
        let row = gtk::ListBoxRow::new();
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        line.set_halign(gtk::Align::Start);
        line.set_margin_top(2);
        line.set_margin_bottom(2);
        let icon = gtk::Image::from_icon_name(kind.icon_name());
        icon.set_pixel_size(16);
        line.append(&icon);
        let name = gtk::Label::new(Some(kind.label()));
        name.set_xalign(0.0);
        line.append(&name);
        row.set_child(Some(&line));
        list.append(&row);
    }
    {
        let popover = popover.clone();
        list.connect_row_activated(move |_, row| {
            let Some(kind) = usize::try_from(row.index())
                .ok()
                .and_then(|index| PageWidgetCreationKindV1::all().get(index).copied())
            else {
                return;
            };
            popover.popdown();
            on_widget_added(kind);
        });
    }
    popover.set_child(Some(&list));
    popover
}

/// Builds the pure tree model used by the widget tree and its tests.
pub(crate) fn build_widget_tree_nodes(
    objects: &[PageObjectV1],
    query_result_column_names: &[String],
    query_result_column_names_by_query_id: &HashMap<String, Vec<String>>,
    expanded_widget_ids: &BTreeSet<String>,
    queries: &[AvailableQuery],
) -> Vec<SelectableNodeV1> {
    let mut widgets = objects.to_vec();
    widgets.sort_by(|a, b| b.z_index.cmp(&a.z_index).then_with(|| a.id.cmp(&b.id)));

    widgets
        .into_iter()
        .map(|object| {
            build_widget_tree_node(
                object,
                query_result_column_names,
                query_result_column_names_by_query_id,
                expanded_widget_ids,
                queries,
            )
        })
        .collect()
}

/// Builds one top-level tree node and its nested selectable children.
fn build_widget_tree_node(
    object: PageObjectV1,
    query_result_column_names: &[String],
    query_result_column_names_by_query_id: &HashMap<String, Vec<String>>,
    expanded_widget_ids: &BTreeSet<String>,
    queries: &[AvailableQuery],
) -> SelectableNodeV1 {
    // A chart has components once it has a type.
    let has_chart_components = matches!(&object.kind, PageObjectKindV1::Chart(chart) if chart.chart_type.is_some());
    let has_children = matches!(object.kind, PageObjectKindV1::QueryTable(_)) || has_chart_components;
    let expanded = has_children && expanded_widget_ids.contains(&object.id);
    let children = if !expanded {
        Vec::new()
    } else if let PageObjectKindV1::Chart(chart) = &object.kind {
        chart_component_nodes(&object, chart, expanded_widget_ids, queries)
    } else {
        query_table_child_nodes(
            &object,
            query_result_column_names,
            query_result_column_names_by_query_id,
        )
    };

    SelectableNodeV1 {
        target: SelectionTargetV1::Widget {
            widget_id: object.id.clone(),
        },
        kind: TreeRowKindV1::TopLevelWidget,
        label: widget_tree_label(&object, queries),
        icon_name: Some(widget_icon_name(&object)),
        depth: 0,
        z_index: object.z_index,
        has_children,
        expanded,
        children,
        struck: false,
    }
}

/// A row of a chart's tree that holds others and has settings of its own: the settings that apply
/// to everything under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChartGroupV1 {
    /// The axes.
    Axes,
    /// The series.
    Series,
}

impl ChartGroupV1 {
    fn id(self) -> &'static str {
        match self {
            Self::Axes => "axes",
            Self::Series => "series",
        }
    }

    /// What the group is called for a chart of one type.
    pub(crate) fn label_for(self, chart_type: crate::state::ChartTypeV1) -> &'static str {
        match self {
            Self::Axes => "Axes",
            Self::Series => chart_type.series_group_label(),
        }
    }
}

/// The id of a group's row under its chart.
pub(crate) fn chart_group_row_id(group: ChartGroupV1) -> String {
    format!("group:{}", group.id())
}

/// Returns the group a selection id names.
pub(crate) fn chart_group_of_row_id(row_id: &str) -> Option<ChartGroupV1> {
    [ChartGroupV1::Axes, ChartGroupV1::Series].into_iter().find(|group| row_id.strip_prefix("group:") == Some(group.id()))
}

/// The key a row is opened and closed under. A widget's is its id; a group's also names the group.
fn expand_key(target: &SelectionTargetV1) -> String {
    match target {
        SelectionTargetV1::SubComponent { widget_id, component_id }
            if chart_group_of_row_id(component_id).is_some() || chart_series_of_row_id(component_id).is_some() =>
        {
            format!("{widget_id}/{component_id}")
        }
        other => other.widget_id().to_string(),
    }
}

/// Builds the rows of a chart's components, which depend on the chart type. The axes and the series
/// are each under a row of their own that can be opened and closed.
fn chart_component_nodes(
    object: &PageObjectV1,
    chart: &crate::state::ChartObjectV1,
    expanded_widget_ids: &BTreeSet<String>,
    queries: &[AvailableQuery],
) -> Vec<SelectableNodeV1> {
    use crate::state::ChartComponentV1 as C;
    let Some(chart_type) = chart.chart_type else {
        return Vec::new();
    };
    let leaf = |component_id: String, label: String, depth: usize| SelectableNodeV1 {
        target: SelectionTargetV1::SubComponent { widget_id: object.id.clone(), component_id },
        kind: TreeRowKindV1::ChartComponent,
        label,
        icon_name: None,
        depth,
        z_index: object.z_index,
        has_children: false,
        expanded: false,
        children: Vec::new(),
        struck: false,
    };
    // A row that opens onto others: a group, or a series with several entries.
    let parent = |component_id: String, label: String, depth: usize, children: Vec<SelectableNodeV1>| {
        let target = SelectionTargetV1::SubComponent { widget_id: object.id.clone(), component_id };
        let expanded = expanded_widget_ids.contains(&expand_key(&target));
        SelectableNodeV1 {
            target,
            kind: TreeRowKindV1::ChartComponent,
            label,
            icon_name: None,
            depth,
            z_index: object.z_index,
            has_children: true,
            expanded,
            children: if expanded { children } else { Vec::new() },
            struck: false,
        }
    };
    let group = |group: ChartGroupV1, children: Vec<SelectableNodeV1>| parent(chart_group_row_id(group), group.label_for(chart_type).to_string(), 1, children);
    let mut rows = Vec::new();
    let mut axes_done = false;
    for component in chart_type.components() {
        if matches!(component, C::XAxis | C::XValueAxis | C::YAxis) {
            if !axes_done {
                axes_done = true;
                let mut axes: Vec<SelectableNodeV1> = Vec::new();
                for component in chart_type.components().iter().filter(|component| matches!(component, C::XAxis | C::XValueAxis | C::YAxis)) {
                    axes.push(leaf(chart_component_row_id(*component), super::widgets::chart::component_title(*component, chart).to_string(), 2));
                    // The second value axis is there only when series use both.
                    if *component == C::YAxis && chart.uses_both_y_axes() {
                        axes.push(leaf(chart_component_row_id(C::YAxisRight), C::YAxisRight.label().to_string(), 2));
                    }
                }
                rows.push(group(ChartGroupV1::Axes, axes));
            }
            continue;
        }
        rows.push(leaf(chart_component_row_id(*component), component.label().to_string(), 1));
    }
    let series = chart
        .series
        .iter()
        .map(|series| {
            let result = series.query_uuid().and_then(|uuid| queries.iter().find(|query| query.uuid == uuid)).and_then(|query| query.result.as_deref());
            let keys = crate::chart_data::listed_entries(series, chart_type, result);
            // A series without a group makes one entry and has no rows under it: its panel holds that entry's colour.
            let struck = |mut node: SelectableNodeV1, hidden: bool| {
                node.struck = hidden;
                node
            };
            if !series.has_entry_rows(chart_type) || keys.is_empty() {
                return struck(leaf(chart_series_row_id(&series.id), crate::chart_data::series_title(series), 2), series.hidden);
            }
            let more = keys.len().saturating_sub(MAX_LISTED_ENTRIES);
            let mut entries: Vec<SelectableNodeV1> = keys
                .iter()
                .take(MAX_LISTED_ENTRIES)
                .map(|(key, present)| {
                    let title = crate::chart_data::entry_title(series, key);
                    let label = if *present { title } else { format!("{title} (not in the data)") };
                    let hidden = series.entries.get(key).is_some_and(|entry| entry.hidden);
                    struck(leaf(chart_entry_row_id(&series.id, key), label, 3), hidden)
                })
                .collect();
            if more > 0 {
                // Selecting it shows the series' panel, which has the list of every entry.
                entries.push(leaf(chart_more_row_id(&series.id), format!("\u{2026} {more} more"), 3));
            }
            struck(parent(chart_series_row_id(&series.id), crate::chart_data::series_title(series), 2, entries), series.hidden)
        })
        .collect();
    rows.push(group(ChartGroupV1::Series, series));
    rows
}

/// Builds the nested query-table child rows for one table widget.
fn query_table_child_nodes(
    object: &PageObjectV1,
    query_result_column_names: &[String],
    query_result_column_names_by_query_id: &HashMap<String, Vec<String>>,
) -> Vec<SelectableNodeV1> {
    let Some(query_table_frame) = query_table_frame_object(object) else {
        return Vec::new();
    };
    let query_table = &query_table_frame.table;
    let live_column_names = live_query_result_column_names(
        query_table_frame,
        query_result_column_names,
        query_result_column_names_by_query_id,
    );

    let mut rows = Vec::new();
    let source_labels = if query_table.columns.is_empty() && !live_column_names.is_empty() {
        live_column_names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                QueryTableColumnV1::field(format!("live-{index}"), name.clone(), name.clone())
            })
            .collect::<Vec<_>>()
    } else {
        query_table.columns.clone()
    };

    for (index, column) in source_labels.iter().enumerate() {
        // Hidden columns are listed in the inspector, not in the tree.
        if !column.visible {
            continue;
        }
        let header_label = query_table_child_label("Header", column, index);
        let body_label = query_table_child_label("Column", column, index);
        rows.push(SelectableNodeV1 {
            target: SelectionTargetV1::SubComponent {
                widget_id: object.id.clone(),
                component_id: format!("header:{index}"),
            },
            kind: TreeRowKindV1::QueryTableHeader,
            label: header_label,
            icon_name: None,
            depth: 1,
            z_index: object.z_index,
            has_children: false,
            expanded: false,
            children: Vec::new(),
            struck: false,
        });
        rows.push(SelectableNodeV1 {
            target: SelectionTargetV1::SubComponent {
                widget_id: object.id.clone(),
                component_id: format!("column:{index}"),
            },
            kind: TreeRowKindV1::QueryTableBodyColumn,
            label: body_label,
            icon_name: None,
            depth: 1,
            z_index: object.z_index,
            has_children: false,
            expanded: false,
            children: Vec::new(),
            struck: false,
        });
    }

    rows
}

/// Returns the query-table payload stored inside one page object.
fn query_table_frame_object(
    object: &PageObjectV1,
) -> Option<&crate::state::QueryTableFrameObjectV1> {
    let PageObjectKindV1::QueryTable(table) = &object.kind else {
        return None;
    };
    Some(table)
}

/// Returns the live result column names for one query table's bound query.
fn live_query_result_column_names(
    query_table_frame: &crate::state::QueryTableFrameObjectV1,
    query_result_column_names: &[String],
    query_result_column_names_by_query_id: &HashMap<String, Vec<String>>,
) -> Vec<String> {
    if let Some(names) = query_result_column_names_by_query_id.get(&query_table_frame.query_key()) {
        return names.clone();
    }

    query_result_column_names.to_vec()
}

/// Returns a deterministic label for one top-level widget row.
fn widget_tree_label(object: &PageObjectV1, queries: &[AvailableQuery]) -> String {
    match &object.kind {
        PageObjectKindV1::TextFrame(text_frame) => text_frame_label(text_frame),
        PageObjectKindV1::CurrentDate(_) => "Current Date".to_string(),
        PageObjectKindV1::ImageFrame(_) => "Image".to_string(),
        PageObjectKindV1::Watermark(watermark) => {
            let text = watermark.resolved_text();
            if text.trim().is_empty() {
                "Watermark".to_string()
            } else {
                format!("Watermark <{}>", truncate_label(&text, 18))
            }
        }
        PageObjectKindV1::Line(_) => "Line".to_string(),
        PageObjectKindV1::Unknown(unknown) if unknown.type_name.is_empty() => "Unknown Widget".to_string(),
        PageObjectKindV1::Unknown(unknown) => format!("Unknown Widget <{}>", truncate_label(&unknown.type_name, 18)),
        PageObjectKindV1::QueryTable(table) => {
            match crate::ui::workspace::page_layout::common::layout_adapter::query_display_name_in(table, queries) {
                Some(name) => format!("Query Table <{name}>"),
                None => "Query Table".to_string(),
            }
        }
        PageObjectKindV1::Chart(chart) => {
            // The queries the chart's series read, once each, in the order the series use them.
            let mut names: Vec<&str> = Vec::new();
            for series in &chart.series {
                if let Some(query) = series.query_uuid().and_then(|uuid| queries.iter().find(|query| query.uuid == uuid))
                    && !names.contains(&query.name.as_str())
                {
                    names.push(&query.name);
                }
            }
            let label = chart.chart_type.map_or("Chart", crate::state::ChartTypeV1::label);
            match names.as_slice() {
                [] => label.to_string(),
                [name] => format!("{label} <{name}>"),
                _ => format!("{label} <{} queries>", names.len()),
            }
        }
    }
}

/// Returns the bundled icon that stands for a widget in the page components list.
fn widget_icon_name(object: &PageObjectV1) -> &'static str {
    match &object.kind {
        PageObjectKindV1::TextFrame(text_frame) => {
            if text_frame.page_number_parts().is_some() {
                "widget-page-number-symbolic"
            } else if crate::ui::workspace::page_layout::editor::widgets::text::generated_date_format(text_frame).is_some() {
                "widget-date-time-symbolic"
            } else if text_frame.runs.iter().any(|run| matches!(run, crate::state::TextRunV1::ReportTitle)) {
                "widget-report-title-symbolic"
            } else if text_frame.is_database_name() {
                "widget-database-name-symbolic"
            } else {
                "widget-text-symbolic"
            }
        }
        PageObjectKindV1::CurrentDate(_) => "widget-date-time-symbolic",
        PageObjectKindV1::ImageFrame(_) => "widget-image-symbolic",
        PageObjectKindV1::Watermark(_) => "widget-watermark-symbolic",
        PageObjectKindV1::Line(_) => "widget-vertical-divider-symbolic",
        PageObjectKindV1::QueryTable(_) => "widget-query-table-symbolic",
        PageObjectKindV1::Chart(_) => "widget-chart-symbolic",
        PageObjectKindV1::Unknown(_) => "dialog-question-symbolic",
    }
}

/// Returns a short summary for a text frame so the tree can distinguish common widgets.
fn text_frame_label(text_frame: &TextFrameObjectV1) -> String {
    match text_frame.runs.as_slice() {
        [TextRunV1::Literal { value }] if !value.trim().is_empty() => {
            format!("Text <{}>", truncate_label(value, 18))
        }
        [TextRunV1::GeneratedDate { .. }] => "Text".to_string(),
        [TextRunV1::ReportTitle] => "Report Title".to_string(),
        [TextRunV1::DatabaseName { .. }] => "Database Name".to_string(),
        _ if text_frame.page_number_parts().is_some() => "Page Number".to_string(),
        _ => "Text".to_string(),
    }
}

/// Returns one deterministic label for a query-table child row.
pub(crate) fn query_table_child_label(
    prefix: &str,
    column: &QueryTableColumnV1,
    index: usize,
) -> String {
    let visible_label = query_table_display_label(column, index);
    let query_result_name = query_table_query_result_name(column, index);
    if visible_label == query_result_name {
        format!("{prefix}: {visible_label}")
    } else {
        format!("{prefix}: {visible_label} ({query_result_name})")
    }
}

/// Returns the label shown for one query-table column in the tree.
fn query_table_display_label(column: &QueryTableColumnV1, index: usize) -> String {
    let label = column.label.trim();
    if label.is_empty() {
        query_table_query_result_name(column, index)
    } else {
        label.to_string()
    }
}

/// Returns the original SQL result name for one saved query-table column.
fn query_table_query_result_name(column: &QueryTableColumnV1, index: usize) -> String {
    let candidate = match &column.source {
        QueryColumnSourceV1::Field { name, .. } => column
            .original_name
            .as_deref()
            .or(column.last_seen_name.as_deref())
            .or_else(|| {
                let trimmed = name.trim();
                (!trimmed.is_empty()).then_some(trimmed)
            }),
        QueryColumnSourceV1::Expression { expression } => column
            .original_name
            .as_deref()
            .or(column.last_seen_name.as_deref())
            .or_else(|| {
                let trimmed = expression.trim();
                (!trimmed.is_empty()).then_some(trimmed)
            }),
    };

    candidate
        .map(|name| name.to_string())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| fallback_query_result_name(index))
}

/// Returns a stable fallback result name when the driver did not supply one.
fn fallback_query_result_name(index: usize) -> String {
    format!("Field {}", index + 1)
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
    is_last_sibling: bool,
    selection_state: &Rc<RefCell<SelectionState>>,
    expanded_widget_ids: &Rc<RefCell<BTreeSet<String>>>,
    flattened_targets: &[SelectionTargetV1],
    on_tree_changed: impl Fn() + Clone + 'static,
    on_selection_changed: impl Fn(SelectionTargetV1) + Clone + 'static,
    on_context_menu: impl Fn(SelectionTargetV1, &gtk::Widget, f64, f64) + Clone + 'static,
) {
    let row = gtk::Button::new();
    row.set_hexpand(true);
    row.set_halign(gtk::Align::Fill);
    row.set_margin_start((node.depth as i32) * 18 + 6);
    // Rows touch so the connector lines between them are unbroken.
    row.set_has_frame(false);
    row.add_css_class("flat");
    row.add_css_class("page-layout-tree-row");
    if is_target_selected(selection_state.borrow().selected_targets(), &node.target) {
        row.add_css_class("page-layout-tree-row-selected");
    }
    let motion = gtk::EventControllerMotion::new();
    {
        let row_for_enter = row.clone();
        motion.connect_enter(move |_, _, _| {
            row_for_enter.add_css_class("page-layout-tree-row-hover");
        });
    }
    {
        let row_for_leave = row.clone();
        motion.connect_leave(move |_| {
            row_for_leave.remove_css_class("page-layout-tree-row-hover");
        });
    }
    row.add_controller(motion);

    let prefix = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    prefix.set_width_request(32);
    prefix.set_halign(gtk::Align::Start);
    prefix.set_valign(gtk::Align::Fill);
    if node.has_children {
        let toggle = gtk::Image::from_icon_name(if node.expanded {
            "go-down-symbolic"
        } else {
            "go-next-symbolic"
        });
        toggle.add_css_class("page-layout-tree-icon");
        let widget_id = expand_key(&node.target);
        let expanded_widget_ids_for_toggle = expanded_widget_ids.clone();
        let on_tree_changed_for_toggle = on_tree_changed.clone();
        let toggle_click = gtk::GestureClick::new();
        toggle_click.connect_pressed(move |_, _, _, _| {
            toggle_widget_tree_expanded(
                &widget_id,
                &expanded_widget_ids_for_toggle,
                on_tree_changed_for_toggle.clone(),
            );
        });
        toggle.add_controller(toggle_click);
        prefix.append(&toggle);
    } else if node.depth > 0 {
        // A drawn connector: a vertical line (stopping halfway on the last sibling) and a stub.
        let branch = gtk::DrawingArea::new();
        branch.set_content_width(32);
        branch.set_hexpand(false);
        branch.set_halign(gtk::Align::Start);
        branch.set_content_height(30);
        branch.set_valign(gtk::Align::Fill);
        branch.set_draw_func(move |area, cr, width, height| {
            let color = area.color();
            cr.set_source_rgba(
                f64::from(color.red()),
                f64::from(color.green()),
                f64::from(color.blue()),
                0.35,
            );
            cr.set_line_width(1.0);
            let (x, mid) = (12.5, (f64::from(height) / 2.0).floor() + 0.5);
            cr.move_to(x, 0.0);
            cr.line_to(x, if is_last_sibling { mid } else { f64::from(height) });
            cr.move_to(x, mid);
            cr.line_to(f64::from(width), mid);
            let _ = cr.stroke();
        });
        prefix.append(&branch);
    }
    let button = gtk::Label::new(Some(&node.label));
    if node.struck {
        // Something left out of a chart stays in the tree, struck through and faded.
        let attributes = gtk::pango::AttrList::new();
        attributes.insert(gtk::pango::AttrInt::new_strikethrough(true));
        button.set_attributes(Some(&attributes));
        button.add_css_class("dim-label");
    }
    button.set_halign(gtk::Align::Fill);
    button.set_hexpand(true);
    button.set_xalign(0.0);
    button.add_css_class("page-layout-tree-row-label");
    {
        let selection_state = selection_state.clone();
        let on_selection_changed = on_selection_changed.clone();
        let target = node.target.clone();
        let flattened_targets = flattened_targets.to_vec();
        let gesture = gtk::GestureClick::new();
        gesture.set_button(gtk::gdk::BUTTON_PRIMARY);
        gesture.connect_pressed(move |gesture, _, _, _| {
            let modifiers = gesture.current_event_state();
            let mut selection = selection_state.borrow_mut();
            if modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
                selection.extend(target.clone(), &flattened_targets);
            } else if modifiers.contains(crate::platform::primary_modifier()) {
                selection.toggle(target.clone());
            } else {
                selection.replace(target.clone());
            }
            drop(selection);
            on_selection_changed(target.clone());
        });
        row.add_controller(gesture);
    }
    {
        // A right click opens the widget's menu, the same one the page has.
        let target = node.target.clone();
        // A weak reference, so the row and its own controller do not keep each other alive.
        let row_for_menu = row.downgrade();
        let on_context_menu = on_context_menu.clone();
        let menu_click = gtk::GestureClick::new();
        menu_click.set_button(gtk::gdk::BUTTON_SECONDARY);
        menu_click.connect_pressed(move |_, _, x, y| {
            if let Some(row) = row_for_menu.upgrade() {
                on_context_menu(target.clone(), row.upcast_ref(), x, y);
            }
        });
        row.add_controller(menu_click);
    }
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    content.set_hexpand(true);
    content.set_halign(gtk::Align::Fill);
    content.append(&prefix);
    if let Some(icon_name) = node.icon_name {
        let icon = gtk::Image::from_icon_name(icon_name);
        icon.set_pixel_size(16);
        icon.add_css_class("page-layout-tree-icon");
        content.append(&icon);
    }
    content.append(&button);
    row.set_child(Some(&content));
    list.append(&row);

    for (index, child) in node.children.iter().enumerate() {
        append_tree_node(
            list,
            child,
            index + 1 == node.children.len(),
            selection_state,
            expanded_widget_ids,
            flattened_targets,
            on_tree_changed.clone(),
            on_selection_changed.clone(),
            on_context_menu.clone(),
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

#[cfg(test)]
mod tests {
    use super::{
        PageWidgetCreationKindV1, TreeRowKindV1, build_widget_tree_nodes, query_table_child_label,
    };
    use crate::state::{
        LengthV1, PageObjectKindV1, PageObjectV1, QueryTableColumnV1, QueryTableFrameObjectV1,
        QueryTableObjectV1, RectV1, TextFrameObjectV1,
    };
    use std::collections::BTreeSet;
    use std::collections::HashMap;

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
        let mut object = PageObjectV1::new(
            id.to_string(),
            "page-1".to_string(),
            rect(0.0, 0.0, 10.0, 10.0),
            kind,
        );
        object.z_index = z_index;
        object
    }

    fn chart_widget(chart_type: Option<crate::state::ChartTypeV1>) -> PageObjectV1 {
        let mut chart = crate::state::ChartObjectV1::default();
        chart.set_chart_type(chart_type);
        widget("chart", 1, PageObjectKindV1::Chart(chart))
    }

    #[test]
    fn a_series_with_a_group_lists_an_entry_for_each_value_and_one_without_has_none() {
        use crate::state::{QueryColumnSourceV1, ResultCell, ResultColumn, ResultRow, ROLE_CATEGORIES, ROLE_SPLIT_BY, ROLE_VALUES};
        let column = |name: &str| ResultColumn { name: name.to_string(), source: Some(format!("t.{name}")), kind: crate::formatting::DataKind::Text };
        let rows = [["Jan", "North", "1"], ["Jan", "South", "2"], ["Feb", "North", "3"]];
        let result = crate::state::QueryResult {
            columns: vec![column("Month"), column("Region"), column("Sales")],
            rows: rows.iter().map(|row| ResultRow { values: row.iter().map(|text| ResultCell::value(text.to_string())).collect() }).collect(),
            row_count: rows.len(),
        };
        let uuid = uuid::Uuid::new_v4();
        let queries = [super::AvailableQuery { name: "Q".to_string(), uuid, result: Some(std::rc::Rc::new(result)), database_label: None }];
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let series = |id: &str, groups: &[&str]| {
            let mut series = crate::state::ChartSeriesV1 { id: id.to_string(), query_id: uuid.to_string(), ..Default::default() };
            series.set_column(ROLE_CATEGORIES, Some(field("Month")));
            series.set_column(ROLE_VALUES, Some(field("Sales")));
            series.set_columns(ROLE_SPLIT_BY, groups.iter().map(|name| field(name)).collect());
            series
        };
        let mut chart = crate::state::ChartObjectV1::default();
        chart.set_chart_type(Some(crate::state::ChartTypeV1::Line));
        let mut grouped = series("s1", &["Region"]);
        // An entry with saved settings for a value that is not in today's data is still listed.
        grouped.entries.insert("East".to_string(), crate::state::ChartEntryV1 { color: Some("#112233".to_string()), ..Default::default() });
        grouped.entries.insert("North".to_string(), crate::state::ChartEntryV1 { hidden: true, ..Default::default() });
        let mut plain = series("s2", &[]);
        plain.hidden = true;
        chart.series = vec![grouped, plain];
        let object = widget("chart", 1, PageObjectKindV1::Chart(chart));
        let expanded: BTreeSet<String> = ["chart", "chart/group:series", "chart/series:s1", "chart/series:s2"].iter().map(|id| id.to_string()).collect();
        let nodes = build_widget_tree_nodes(&[object], &[], &HashMap::new(), &expanded, &queries);
        let series_group = nodes[0].children.iter().find(|node| node.label == "Series").unwrap();
        let labels: Vec<&str> = series_group.children.iter().map(|node| node.label.as_str()).collect();
        assert_eq!(labels, ["Sales by Region", "Sales"]);
        let entries: Vec<&str> = series_group.children[0].children.iter().map(|node| node.label.as_str()).collect();
        assert_eq!(entries, ["North", "South", "East (not in the data)"]);
        // What is hidden is struck through, and only the one that was hidden.
        let struck: Vec<bool> = series_group.children[0].children.iter().map(|node| node.struck).collect();
        assert_eq!(struck, [true, false, false], "North is hidden");
        assert!(!series_group.children[0].struck && series_group.children[1].struck);
        assert!(series_group.children[0].has_children);
        assert!(!series_group.children[1].has_children, "a series without a group makes one entry and has no rows under it");
    }

    #[test]
    fn entries_left_out_by_a_limit_or_a_filter_are_not_listed_and_only_those_gone_from_the_data_are_marked() {
        use crate::state::{ChartEntryV1, QueryColumnSourceV1, ResultCell, ResultColumn, ResultRow, ROLE_CATEGORIES, ROLE_SPLIT_BY, ROLE_VALUES};
        let column = |name: &str| ResultColumn { name: name.to_string(), source: Some(format!("t.{name}")), kind: crate::formatting::DataKind::Text };
        let rows = [["Jan", "North", "1"], ["Jan", "South", "9"], ["Jan", "East", "5"]];
        let result = crate::state::QueryResult {
            columns: vec![column("Month"), column("Region"), column("Sales")],
            rows: rows.iter().map(|row| ResultRow { values: row.iter().map(|text| ResultCell::value(text.to_string())).collect() }).collect(),
            row_count: rows.len(),
        };
        let uuid = uuid::Uuid::new_v4();
        let queries = [super::AvailableQuery { name: "Q".to_string(), uuid, result: Some(std::rc::Rc::new(result)), database_label: None }];
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let mut series = crate::state::ChartSeriesV1 { id: "s1".to_string(), query_id: uuid.to_string(), entry_limit: 2, ..Default::default() };
        series.set_column(ROLE_CATEGORIES, Some(field("Month")));
        series.set_column(ROLE_VALUES, Some(field("Sales")));
        series.set_columns(ROLE_SPLIT_BY, vec![field("Region")]);
        // North has settings and is in the data but ranks last; West has settings and is not in the data.
        series.entries.insert("North".to_string(), ChartEntryV1 { color: Some("#112233".to_string()), ..Default::default() });
        series.entries.insert("West".to_string(), ChartEntryV1 { color: Some("#445566".to_string()), ..Default::default() });
        let mut chart = crate::state::ChartObjectV1::default();
        chart.set_chart_type(Some(crate::state::ChartTypeV1::Line));
        chart.series = vec![series];
        let object = widget("chart", 1, PageObjectKindV1::Chart(chart));
        let expanded: BTreeSet<String> = ["chart", "chart/group:series", "chart/series:s1"].iter().map(|id| id.to_string()).collect();
        let nodes = build_widget_tree_nodes(&[object], &[], &HashMap::new(), &expanded, &queries);
        let series_group = nodes[0].children.iter().find(|node| node.label == "Series").unwrap();
        let entries: Vec<&str> = series_group.children[0].children.iter().map(|node| node.label.as_str()).collect();
        assert_eq!(entries, ["East", "South", "West (not in the data)"], "North was left out by the limit, so it is not shown at all");
    }

    #[test]
    fn a_series_with_many_entries_lists_the_first_and_says_how_many_more() {
        use crate::state::{QueryColumnSourceV1, ResultCell, ResultColumn, ResultRow, ROLE_CATEGORIES, ROLE_SPLIT_BY, ROLE_VALUES};
        let column = |name: &str| ResultColumn { name: name.to_string(), source: Some(format!("t.{name}")), kind: crate::formatting::DataKind::Text };
        let rows: Vec<[String; 3]> = (0..30).map(|number| ["Jan".to_string(), format!("Site {number:02}"), number.to_string()]).collect();
        let result = crate::state::QueryResult {
            columns: vec![column("Month"), column("Site"), column("Sales")],
            rows: rows.iter().map(|row| ResultRow { values: row.iter().map(|text| ResultCell::value(text.clone())).collect() }).collect(),
            row_count: rows.len(),
        };
        let uuid = uuid::Uuid::new_v4();
        let queries = [super::AvailableQuery { name: "Q".to_string(), uuid, result: Some(std::rc::Rc::new(result)), database_label: None }];
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let mut series = crate::state::ChartSeriesV1 { id: "s1".to_string(), query_id: uuid.to_string(), ..Default::default() };
        series.set_column(ROLE_CATEGORIES, Some(field("Month")));
        series.set_column(ROLE_VALUES, Some(field("Sales")));
        series.set_columns(ROLE_SPLIT_BY, vec![field("Site")]);
        let mut chart = crate::state::ChartObjectV1::default();
        chart.set_chart_type(Some(crate::state::ChartTypeV1::Line));
        chart.series = vec![series];
        let object = widget("chart", 1, PageObjectKindV1::Chart(chart));
        let expanded: BTreeSet<String> = ["chart", "chart/group:series", "chart/series:s1"].iter().map(|id| id.to_string()).collect();
        let nodes = build_widget_tree_nodes(&[object], &[], &HashMap::new(), &expanded, &queries);
        let entries = &nodes[0].children.iter().find(|node| node.label == "Series").unwrap().children[0].children;
        assert_eq!(entries.len(), super::MAX_LISTED_ENTRIES + 1);
        assert_eq!(entries.last().unwrap().label, "\u{2026} 5 more");
        assert_eq!(entries[0].label, "Site 00");
    }

    #[test]
    fn the_axes_list_a_second_value_axis_only_when_series_use_both_sides() {
        use crate::state::{ChartSeriesV1, ChartYAxisV1};
        let axes_of = |sides: &[ChartYAxisV1]| {
            let mut chart = crate::state::ChartObjectV1::default();
            chart.set_chart_type(Some(crate::state::ChartTypeV1::Line));
            chart.series = sides.iter().enumerate().map(|(index, side)| ChartSeriesV1 { id: format!("s{index}"), y_axis: *side, ..Default::default() }).collect();
            let object = widget("chart", 1, PageObjectKindV1::Chart(chart));
            let expanded: BTreeSet<String> = ["chart", "chart/group:axes"].iter().map(|id| id.to_string()).collect();
            let nodes = build_widget_tree_nodes(&[object], &[], &HashMap::new(), &expanded, &[]);
            let axes = nodes[0].children.iter().find(|node| node.label == "Axes").unwrap();
            axes.children.iter().map(|node| node.label.clone()).collect::<Vec<_>>()
        };
        use ChartYAxisV1::{Left, Right};
        assert_eq!(axes_of(&[]), ["X Axis", "Y Axis"]);
        assert_eq!(axes_of(&[Left, Left]), ["X Axis", "Y Axis"]);
        assert_eq!(axes_of(&[Right]), ["X Axis", "Y Axis"], "one axis is just the Y axis, whichever side");
        assert_eq!(axes_of(&[Left, Right]), ["X Axis", "Y Axis (Left)", "Y Axis (Right)"]);
        assert_eq!(super::chart_component_of_row_id(&super::chart_component_row_id(crate::state::ChartComponentV1::YAxisRight)), Some(crate::state::ChartComponentV1::YAxisRight));
    }

    fn component_labels(object: PageObjectV1, expanded: &[&str]) -> Vec<String> {
        let expanded: BTreeSet<String> = expanded.iter().map(|id| id.to_string()).collect();
        let nodes = build_widget_tree_nodes(&[object], &[], &HashMap::new(), &expanded, &[]);
        fn flatten(nodes: &[super::SelectableNodeV1], out: &mut Vec<String>) {
            for node in nodes {
                out.push(node.label.clone());
                flatten(&node.children, out);
            }
        }
        let mut labels = Vec::new();
        flatten(&nodes[0].children, &mut labels);
        labels
    }

    #[test]
    fn a_chart_without_a_type_has_no_components_to_list() {
        let nodes = build_widget_tree_nodes(
            &[chart_widget(None)],
            &[],
            &HashMap::new(),
            &BTreeSet::from(["chart".to_string()]),
            &[],
        );
        assert!(!nodes[0].has_children && nodes[0].children.is_empty());
        assert_eq!(nodes[0].label, "Chart");
    }

    #[test]
    fn a_charts_components_follow_its_type() {
        use crate::state::ChartTypeV1::*;
        assert_eq!(
            component_labels(chart_widget(Some(Line)), &["chart"]),
            ["Title", "Legend", "Axes", "Grid", "Data Labels", "Series"]
        );
        assert_eq!(
            component_labels(chart_widget(Some(Line)), &["chart", "chart/group:axes"]),
            ["Title", "Legend", "Axes", "X Axis", "Y Axis", "Grid", "Data Labels", "Series"],
            "opening the axes lists them under it"
        );
        use crate::state::ChartTypeV1::{Gauge, Scatter};
        assert_eq!(component_labels(chart_widget(Some(Scatter)), &["chart", "chart/group:axes"]), ["Title", "Legend", "Axes", "X Axis", "Y Axis", "Points", "Grid", "Series"]);
        assert_eq!(component_labels(chart_widget(Some(Gauge)), &["chart"]), ["Title", "Legend", "Gauge", "Data Labels", "Values"], "a gauge has values, not series");
        assert_eq!(component_labels(chart_widget(Some(Pie)), &["chart"]), ["Title", "Legend", "Pie", "Data Labels", "Rings"], "a pie's series are its rings");
        assert_eq!(
            component_labels(chart_widget(Some(Waterfall)), &["chart"]),
            ["Title", "Axes", "Bars", "Grid", "Data Labels", "Series"]
        );
        let nodes = build_widget_tree_nodes(
            &[chart_widget(Some(Bar))],
            &[],
            &HashMap::new(),
            &BTreeSet::from(["chart".to_string()]),
            &[],
        );
        assert_eq!(nodes[0].label, "Bar Chart");
        assert!(nodes[0].has_children && nodes[0].expanded);
        assert!(nodes[0].children.iter().all(|child| child.kind == TreeRowKindV1::ChartComponent && child.depth == 1));
        assert!(nodes[0].children.iter().any(|child| child.label == "Series" && child.has_children));
    }

    #[test]
    fn a_collapsed_chart_lists_none_of_its_components() {
        let nodes = build_widget_tree_nodes(
            &[chart_widget(Some(crate::state::ChartTypeV1::Line))],
            &[],
            &HashMap::new(),
            &BTreeSet::new(),
            &[],
        );
        assert!(nodes[0].has_children && !nodes[0].expanded && nodes[0].children.is_empty());
    }

    #[test]
    fn a_component_is_selected_under_an_id_that_names_it() {
        use super::{
            ChartGroupV1, chart_component_of_row_id, chart_component_row_id, chart_group_of_row_id, chart_group_row_id, chart_series_of_row_id,
            chart_series_row_id, chart_entry_of_row_id, chart_entry_row_id,
        };
        use crate::state::ChartComponentV1;
        for component in [ChartComponentV1::Title, ChartComponentV1::XAxis, ChartComponentV1::DataLabels] {
            assert_eq!(chart_component_of_row_id(&chart_component_row_id(component)), Some(component));
        }
        assert_eq!(chart_group_of_row_id(&chart_group_row_id(ChartGroupV1::Axes)), Some(ChartGroupV1::Axes));
        assert_eq!(chart_group_of_row_id("group:nonsense"), None);
        assert_eq!(chart_component_of_row_id("group:axes"), None, "a group is not a component");
        assert_eq!(chart_series_of_row_id(&chart_series_row_id("s2")), Some("s2"));
        assert_eq!(chart_series_of_row_id("series:"), None);
        assert_eq!(super::chart_more_of_row_id(&super::chart_more_row_id("s3")), Some("s3"));
        assert_eq!(super::chart_more_of_row_id("more:"), None);
        assert_eq!(chart_series_of_row_id("component:title"), None);
        // An entry's id names its series and its key, and the key may hold anything, even a slash.
        let id = chart_entry_row_id("series-2", "North / East");
        assert_eq!(chart_entry_of_row_id(&id), Some(("series-2", "North / East")));
        assert_eq!(chart_entry_of_row_id(&chart_entry_row_id("series-2", "")), Some(("series-2", "")));
        assert_eq!(chart_entry_of_row_id("series:series-2"), None);
        assert_eq!(chart_series_of_row_id(&id), None, "an entry is not mistaken for a series");
        assert_eq!(chart_component_of_row_id("series:s2"), None, "a series is not a component");
        assert_eq!(chart_component_of_row_id("header:3"), None, "a table's row is not a chart component");
        assert_eq!(chart_component_of_row_id("component:nonsense"), None);
    }

    #[test]
    fn a_requested_expansion_is_applied_once() {
        let mut expanded = BTreeSet::new();
        super::expand_on_next_build("chart");
        super::apply_expand_requests(&mut expanded);
        assert!(expanded.contains("chart"));
        expanded.clear();
        super::apply_expand_requests(&mut expanded);
        assert!(expanded.is_empty(), "the request is used up");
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

        let query_results_by_name = HashMap::new();
        let nodes = build_widget_tree_nodes(&objects, &[], &query_results_by_name, &expanded, &[]);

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
        table.columns[0].original_name = Some("First Name".to_string());
        table.columns[0].last_seen_name = Some("First Name".to_string());
        let mut renamed = QueryTableColumnV1::field(
            "column-2".to_string(),
            "last_name".to_string(),
            "Last Name".to_string(),
        );
        renamed.original_name = Some("surname".to_string());
        renamed.last_seen_name = Some("surname".to_string());
        table.columns.push(renamed);
        let objects = vec![widget(
            "query-table",
            1,
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                query_id: "2d0040ad-214e-54bf-88ef-80c9f0c84ebd".to_string(),
                table,
            }),
        )];
        let mut expanded = BTreeSet::new();
        expanded.insert("query-table".to_string());

        let query_results_by_name = HashMap::from([(
            "Query 1".to_string(),
            vec!["first_name".to_string(), "last_name".to_string()],
        )]);
        let queries = vec![crate::ui::workspace::page_layout::common::layout_adapter::AvailableQuery {
            name: "Query 1".to_string(),
            uuid: uuid::Uuid::parse_str("2d0040ad-214e-54bf-88ef-80c9f0c84ebd").unwrap(),
            result: None,
            database_label: None,
        }];
        let nodes = build_widget_tree_nodes(&objects, &[], &query_results_by_name, &expanded, &queries);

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
                (
                    TreeRowKindV1::QueryTableHeader,
                    "Header: First Name".to_string(),
                ),
                (
                    TreeRowKindV1::QueryTableBodyColumn,
                    "Column: First Name".to_string(),
                ),
                (
                    TreeRowKindV1::QueryTableHeader,
                    "Header: Last Name (surname)".to_string(),
                ),
                (
                    TreeRowKindV1::QueryTableBodyColumn,
                    "Column: Last Name (surname)".to_string(),
                ),
            ]
        );
    }

    /// Confirms unnamed query-table columns fall back to a stable placeholder result name.
    #[test]
    fn widget_tree_uses_placeholder_text_when_a_query_result_name_is_missing() {
        let label = query_table_child_label(
            "Header",
            &QueryTableColumnV1::field("column-1".to_string(), "".to_string(), String::new()),
            0,
        );

        assert_eq!(label, "Header: Field 1");
    }

    /// Confirms live query result column names are used when the saved table has no columns yet.
    #[test]
    fn widget_tree_uses_live_query_result_names_for_empty_query_tables() {
        let objects = vec![widget(
            "query-table",
            1,
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                query_id: "2d0040ad-214e-54bf-88ef-80c9f0c84ebd".to_string(),
                table: QueryTableObjectV1::new(),
            }),
        )];
        let mut expanded = BTreeSet::new();
        expanded.insert("query-table".to_string());
        let live_columns = vec!["alpha".to_string(), "beta".to_string()];
        let query_results_by_name = HashMap::from([("2d0040ad-214e-54bf-88ef-80c9f0c84ebd".to_string(), live_columns.clone())]);

        let nodes = build_widget_tree_nodes(&objects, &[], &query_results_by_name, &expanded, &[]);

        assert_eq!(
            nodes[0]
                .children
                .iter()
                .map(|child| child.label.clone())
                .collect::<Vec<_>>(),
            vec![
                "Header: alpha".to_string(),
                "Column: alpha".to_string(),
                "Header: beta".to_string(),
                "Column: beta".to_string(),
            ]
        );
    }

    /// Confirms the add-widget popup exposes only the known page widget types.
    #[test]
    fn widget_tree_add_popup_lists_known_page_widget_types() {
        let labels = PageWidgetCreationKindV1::all()
            .into_iter()
            .map(PageWidgetCreationKindV1::label)
            .collect::<Vec<_>>();

        assert_eq!(
            labels,
            vec![
                "Text",
                "Report Title",
                "Database Name",
                "Page Number",
                "Current Date",
                "Line",
                "Image",
                "Watermark",
                "Query Table",
                "Chart",
            ]
        );
    }

    /// Confirms the Report Title widget starts larger and bold, shows only the title, and is
    /// recognised so its text cannot be edited.
    #[test]
    fn the_report_title_widget_is_large_bold_and_not_editable_text() {
        let frame = TextFrameObjectV1::report_title_widget();
        assert!(frame.is_report_title());
        assert_eq!(frame.style.font_size.value, 14.0);
        assert!(frame.style.bold);
        assert!(!TextFrameObjectV1::literal("Title".to_string()).is_report_title());
        assert_eq!(super::text_frame_label(&frame), "Report Title");
    }

    /// An unknown widget is listed by its type so the user can find it, select it and delete it.
    #[test]
    fn unknown_widgets_have_a_label_and_an_icon_in_the_tree() {
        let unknown = |name: &str| {
            widget(
                "u",
                0,
                PageObjectKindV1::Unknown(crate::state::UnknownWidgetV1 {
                    type_name: name.to_string(),
                    config: None,
                }),
            )
        };
        assert_eq!(super::widget_tree_label(&unknown("bar_chart"), &[]), "Unknown Widget <bar_chart>");
        assert_eq!(super::widget_tree_label(&unknown(""), &[]), "Unknown Widget");
        assert_eq!(
            super::widget_tree_label(&unknown("a_very_long_widget_type_name_indeed"), &[]).chars().count() < 45,
            true,
            "long type names are shortened"
        );
        assert_eq!(super::widget_icon_name(&unknown("x")), "dialog-question-symbolic");
        let nodes = super::build_widget_tree_nodes(&[unknown("x")], &[], &HashMap::new(), &BTreeSet::new(), &[]);
        assert_eq!(nodes.len(), 1, "it is an ordinary row");
    }
}
