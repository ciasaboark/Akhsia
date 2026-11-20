//! The dialog that adds a series to a chart, or edits one.
//!
//! A series reads one report query. It is set up on three tabs along the top, like the schedule
//! editor: the series (its name and the query), the data (which columns of the query's result go
//! where), and a preview of what the data will draw. A tab opens once the ones before it have what
//! they need, and a dot on a tab says it needs attention.
//!
//! The data tab works with fields and boxes. The columns of the result are listed, and a column is
//! dragged into the box for the x axis, the y axis or the groups. The boxes also have a menu, so
//! nothing needs dragging. The x axis and y axis take one column each, and dropping another
//! replaces it. The groups take several, in an order the user sets: the series then draws one line
//! for each different combination of their values.
//!
//! What a series needs depends on the chart type: the dialog makes a box for each role it declares.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::chart_data::{
    DataCheck, check_series, column_index, column_source, columns_for_role, default_columns, distinct_values, expand_series, kind_fits,
    resolve_filters,
};
use crate::formatting::DataKind;
use crate::state::{
    ChartFilterV1, ChartRoleV1, ChartSeriesV1, ChartSummaryV1, ChartTypeV1, FilterModeV1, QueryResult, ROLE_CATEGORIES, ROLE_LABELS,
    ROLE_SIZE, ROLE_SPLIT_BY, ROLE_VALUES,
};
use crate::ui::workspace::page_layout::common::layout_adapter::AvailableQuery;

/// The tabs, in order: the id of the tab and its name.
const TABS: [(&str, &str); 3] = [("series", "Series"), ("data", "Data"), ("preview", "Preview")];

/// A filter being set up: the column it looks at and which of its values are kept or left out.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DraftFilter {
    /// The column, as a position in the query's result.
    pub(crate) column: usize,
    /// Whether `values` are kept or left out.
    pub(crate) mode: FilterModeV1,
    /// The listed values.
    pub(crate) values: Vec<String>,
    /// The advanced rules, which a value has to pass before the list applies to it.
    pub(crate) rules: Option<crate::state::FilterRulesV1>,
}

impl DraftFilter {
    /// Whether the filter has advanced rules.
    pub(crate) fn has_rules(&self) -> bool {
        self.rules.as_ref().is_some_and(|rules| !rules.rules.is_empty())
    }

    /// Whether the filter lets every row through: no rules, and every value kept.
    pub(crate) fn is_open(&self) -> bool {
        self.mode == FilterModeV1::Except && self.values.is_empty() && !self.has_rules()
    }
}

/// How many values a filter lists to choose from before it stops.
const MAX_FILTER_VALUES: usize = 500;

/// Returns which of the values a filter keeps, in the order of `all`.
pub(crate) fn checks_of(filter: &DraftFilter, all: &[String]) -> Vec<bool> {
    all.iter()
        .map(|value| {
            let listed = filter.values.iter().any(|listed| listed == value);
            (filter.mode == FilterModeV1::Only) == listed
        })
        .collect()
}

/// Turns the values that are ticked into what a filter saves. With "include new values" the
/// filter lists the ones left out, so a value that turns up later is drawn; without it, the filter
/// lists the ones kept.
pub(crate) fn filter_from_checks(all: &[String], checked: &[bool], include_new: bool) -> (FilterModeV1, Vec<String>) {
    let pick = |wanted: bool| {
        all.iter().zip(checked).filter(|(_, ticked)| **ticked == wanted).map(|(value, _)| value.clone()).collect::<Vec<_>>()
    };
    if include_new { (FilterModeV1::Except, pick(false)) } else { (FilterModeV1::Only, pick(true)) }
}

/// Says what a filter keeps, for its chip: the values themselves when there are few, otherwise how
/// many.
pub(crate) fn filter_summary(filter: &DraftFilter, all: &[String]) -> String {
    let listed = filter_summary_of_values(filter, all);
    match filter.rules.as_ref().map_or(0, |rules| rules.rules.len()) {
        0 => listed,
        1 if listed == "All" => String::from("1 rule"),
        many if listed == "All" => format!("{many} rules"),
        1 => format!("1 rule \u{b7} {listed}"),
        many => format!("{many} rules \u{b7} {listed}"),
    }
}

/// What a filter keeps of the values it lists, before its rules are mentioned.
fn filter_summary_of_values(filter: &DraftFilter, all: &[String]) -> String {
    let names = |values: &[String]| values.join(", ");
    match (filter.mode, filter.values.len()) {
        (FilterModeV1::Except, 0) => String::from("All"),
        (FilterModeV1::Except, 1..=2) => format!("All but {}", names(&filter.values)),
        (FilterModeV1::Except, left_out) => format!("All but {left_out}"),
        (FilterModeV1::Only, 0) => String::from("None"),
        (FilterModeV1::Only, 1..=2) => names(&filter.values),
        (FilterModeV1::Only, kept) if !all.is_empty() => format!("{kept} of {}", all.len()),
        (FilterModeV1::Only, kept) => format!("{kept}"),
    }
}

/// What the user has chosen so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Draft {
    /// The filters that choose which rows are drawn.
    pub(crate) filters: Vec<DraftFilter>,
    /// The query, as a position in the list of queries the dialog was given.
    pub(crate) query: Option<usize>,
    /// The columns of each role of the chart type, as positions in the query's result.
    pub(crate) columns: Vec<(&'static str, Vec<usize>)>,
    /// How rows that share a category are combined.
    pub(crate) summary: ChartSummaryV1,
    /// Which value axis the series is drawn against.
    pub(crate) y_axis: crate::state::ChartYAxisV1,
    /// A name that replaces the one the series gets from its data; empty uses that one.
    pub(crate) name: String,
    /// How the values of a role's column are shown, by role id. A role with none follows the
    /// application's format for its column's type.
    pub(crate) formats: std::collections::BTreeMap<String, crate::formatting::ColumnDataFormatV1>,
}

impl Draft {
    /// Returns the first column chosen for a role.
    pub(crate) fn column(&self, role: &str) -> Option<usize> {
        self.columns_of(role).first().copied()
    }

    /// Returns the columns chosen for a role, in order.
    pub(crate) fn columns_of(&self, role: &str) -> &[usize] {
        self.columns.iter().find(|(id, _)| *id == role).map_or(&[], |(_, columns)| columns.as_slice())
    }

    /// Chooses the columns of a role.
    pub(crate) fn set_columns(&mut self, role: &str, columns: Vec<usize>) {
        if let Some(entry) = self.columns.iter_mut().find(|(id, _)| *id == role) {
            entry.1 = columns;
        }
    }

    /// Moves a column of a role one place earlier or later.
    pub(crate) fn move_column(&mut self, role: &str, position: usize, earlier: bool) {
        let mut columns = self.columns_of(role).to_vec();
        let target = if earlier { position.checked_sub(1) } else { Some(position + 1) };
        if let Some(target) = target.filter(|target| *target < columns.len() && position < columns.len()) {
            columns.swap(position, target);
            self.set_columns(role, columns);
        }
    }

    /// Starts a filter on a column that lets every row through. A column that already has one is
    /// left as it is.
    pub(crate) fn add_filter(&mut self, column: usize) {
        if !self.filters.iter().any(|filter| filter.column == column) {
            self.filters.push(DraftFilter { column, mode: FilterModeV1::Except, values: Vec::new(), rules: None });
        }
    }

    /// Takes a filter away.
    pub(crate) fn remove_filter(&mut self, position: usize) {
        if position < self.filters.len() {
            self.filters.remove(position);
        }
    }

    /// Takes a column out of a role.
    pub(crate) fn remove_column(&mut self, role: &str, position: usize) {
        let mut columns = self.columns_of(role).to_vec();
        if position < columns.len() {
            columns.remove(position);
            self.set_columns(role, columns);
            self.formats.remove(role);
        }
    }
}

/// Puts a column into a role, as a drop or a menu choice does: a role that takes one column has it
/// replaced, and one that takes several gets it added at the end (a column already there stays
/// where it is). A column the role cannot take is refused, with the reason.
pub(crate) fn put_column(
    draft: &mut Draft,
    role: &ChartRoleV1,
    result: &QueryResult,
    column: usize,
) -> Result<(), &'static str> {
    let Some(candidate) = result.columns.get(column) else {
        return Err("That field is not in the result.");
    };
    if !kind_fits(role.column, candidate.kind) {
        return Err("That field is not a number.");
    }
    if role.multiple {
        let mut columns = draft.columns_of(role.id).to_vec();
        if !columns.contains(&column) {
            columns.push(column);
        }
        draft.set_columns(role.id, columns);
    } else {
        draft.set_columns(role.id, vec![column]);
        // The format was for the column that was there; the new one has its own type.
        draft.formats.remove(role.id);
    }
    Ok(())
}

/// Returns the result of the query a draft has chosen, when it has one with columns.
pub(crate) fn chosen_result<'a>(queries: &'a [AvailableQuery], draft: &Draft) -> Option<&'a QueryResult> {
    let result = queries.get(draft.query?)?.result.as_deref()?;
    (!result.columns.is_empty()).then_some(result)
}

/// Whether the first tab has what it needs: a query whose result has columns to choose from.
pub(crate) fn source_is_complete(queries: &[AvailableQuery], draft: &Draft) -> bool {
    chosen_result(queries, draft).is_some()
}

/// Whether the data tab has what it needs: a column for every role the chart type requires, of a
/// kind the role takes.
pub(crate) fn data_is_complete(chart_type: ChartTypeV1, queries: &[AvailableQuery], draft: &Draft) -> bool {
    let Some(result) = chosen_result(queries, draft) else {
        return false;
    };
    chart_type.roles().iter().filter(|role| role.required).all(|role| {
        draft
            .column(role.id)
            .and_then(|index| result.columns.get(index))
            .is_some_and(|column| kind_fits(role.column, column.kind))
    })
}

/// Returns the columns a series starts with for a query: the defaults for the roles the type
/// requires, and nothing for the rest.
pub(crate) fn start_columns(chart_type: ChartTypeV1, result: Option<&QueryResult>) -> Vec<(&'static str, Vec<usize>)> {
    let defaults = result.map(|result| default_columns(result, chart_type)).unwrap_or_default();
    chart_type
        .roles()
        .iter()
        .map(|role| (role.id, defaults.iter().filter(|(id, _)| *id == role.id).map(|(_, index)| *index).collect()))
        .collect()
}

/// Returns the kind of the column chosen for the values of a draft, when there is one.
pub(crate) fn values_kind(queries: &[AvailableQuery], draft: &Draft) -> Option<DataKind> {
    let result = chosen_result(queries, draft)?;
    let column = draft.column(ROLE_VALUES)?;
    result.columns.get(column).map(|column| column.kind)
}

/// Keeps a draft's way of combining rows to what its values column allows: a column that is not a
/// number can only be counted, so it is counted.
pub(crate) fn fit_summary(queries: &[AvailableQuery], draft: &mut Draft) {
    if let Some(kind) = values_kind(queries, draft)
        && !crate::chart_data::summaries_for(kind).contains(&draft.summary)
    {
        draft.summary = ChartSummaryV1::Count;
    }
}

/// Builds the draft for a series that is being edited. A query or column that is no longer there
/// is left unchosen.
pub(crate) fn draft_of(chart_type: ChartTypeV1, queries: &[AvailableQuery], series: &ChartSeriesV1) -> Draft {
    let query = series.query_uuid().and_then(|uuid| queries.iter().position(|query| query.uuid == uuid));
    let result = query.and_then(|index| queries[index].result.as_deref());
    let columns = chart_type
        .roles()
        .iter()
        .map(|role| {
            let found = result
                .map(|result| series.columns(role.id).iter().filter_map(|source| column_index(result, source)).collect())
                .unwrap_or_default();
            (role.id, found)
        })
        .collect();
    let filters = result
        .map(|result| {
            series
                .filters
                .iter()
                .filter_map(|filter| {
                    let column = column_index(result, &filter.column)?;
                    Some(DraftFilter { column, mode: filter.mode, values: filter.values.clone(), rules: filter.rules.clone() })
                })
                .collect()
        })
        .unwrap_or_default();
    let mut draft = Draft { query, columns, filters, summary: series.summary, y_axis: series.y_axis, name: series.name.clone(), formats: series.formats.clone() };
    fit_summary(queries, &mut draft);
    draft
}

/// Returns the filters of a draft in their saved form, found again in the chosen result.
fn saved_filters(result: &QueryResult, draft: &Draft) -> Vec<ChartFilterV1> {
    draft
        .filters
        .iter()
        .filter_map(|filter| {
            Some(ChartFilterV1 { column: column_source(result, filter.column)?, mode: filter.mode, values: filter.values.clone(), rules: filter.rules.clone() })
        })
        .collect()
}

/// Turns a finished draft into the series it describes, keeping what the draft does not decide
/// (its id and colour) from `base`.
pub(crate) fn series_of(queries: &[AvailableQuery], draft: &Draft, base: &ChartSeriesV1) -> Option<ChartSeriesV1> {
    let query = queries.get(draft.query?)?;
    let result = query.result.as_deref()?;
    let mut series = base.clone();
    series.query_id = query.uuid.to_string();
    series.roles.clear();
    for (role, columns) in &draft.columns {
        series.set_columns(role, columns.iter().filter_map(|index| column_source(result, *index)).collect());
    }
    series.summary = draft.summary;
    series.y_axis = draft.y_axis;
    series.filters = saved_filters(result, draft).into_iter().filter(|filter| !filter.is_open()).collect();
    // Only the formats of roles that still have a column are kept.
    series.formats = draft.formats.iter().filter(|(role, _)| !draft.columns_of(role).is_empty()).map(|(role, format)| (role.clone(), format.clone())).collect();
    series.name = draft.name.trim().to_string();
    Some(series)
}

/// Returns a short description of a series for its row in the list: where its data comes from and
/// how many lines it makes.
pub(crate) fn describe_series(chart_type: ChartTypeV1, queries: &[AvailableQuery], series: &ChartSeriesV1) -> String {
    let query = series
        .query_uuid()
        .and_then(|uuid| queries.iter().find(|query| query.uuid == uuid))
        .map_or("Query not found", |query| query.name.as_str());
    let name_of = |role: &str| match series.column(role) {
        Some(crate::state::QueryColumnSourceV1::Field { name, .. }) => Some(name.as_str()),
        _ => None,
    };
    let labels = chart_type.category_role();
    let mut text = query.to_string();
    if chart_type.family() == crate::state::ChartFamilyV1::Dial {
        // A dial has one number, which is the values with the rows combined.
        if let Some(values) = name_of(ROLE_VALUES) {
            let how = if series.summary == ChartSummaryV1::AsIs { ChartSummaryV1::Sum } else { series.summary };
            text.push_str(&format!(" · {values} ({})", how.label()));
        }
    } else if let (Some(labels), Some(values)) = (name_of(labels), name_of(ROLE_VALUES)) {
        text.push_str(&format!(" · {labels} → {values}"));
        if series.summary != ChartSummaryV1::AsIs {
            text.push_str(&format!(" ({})", series.summary.label()));
        }
    }
    if series.filters.iter().any(|filter| !filter.is_open()) {
        text.push_str(" · filtered");
    }
    let result = series.query_uuid().and_then(|uuid| queries.iter().find(|query| query.uuid == uuid)).and_then(|query| query.result.as_deref());
    // What the series makes: a line for each value of its group, or a slice for each label.
    if let Some(result) = result
        && series.has_entry_rows(chart_type)
    {
        let entries = crate::chart_data::entry_keys(series, chart_type, result).len();
        let (one, many) = match chart_type.family() {
            _ => chart_type.entry_noun(),
        };
        text.push_str(&format!(" · {entries} {}", if entries == 1 { one } else { many }));
    }
    text
}

/// The word for a kind of column, shown beside its name.
pub(crate) fn kind_label(kind: DataKind) -> &'static str {
    match kind {
        DataKind::Number => "number",
        DataKind::Date => "date",
        DataKind::Time => "time",
        DataKind::DateTime => "date and time",
        DataKind::Duration => "duration",
        DataKind::Boolean => "yes or no",
        DataKind::Text => "text",
        DataKind::Unknown => "",
    }
}

/// Returns the text that names a column in a list: its name, and its kind when that is known.
fn column_choice(result: &QueryResult, index: usize) -> String {
    let column = &result.columns[index];
    match kind_label(column.kind) {
        "" => column.name.clone(),
        kind => format!("{}  ·  {kind}", column.name),
    }
}

/// Writes a number the way a person would: no trailing zeros.
fn number_text(value: f64) -> String {
    let text = format!("{value:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Returns the lines that say what a series would draw, and whether there is something to warn about.
/// `lines` is what the chart's entries are called, as many: lines, bars.
pub(crate) fn check_text(check: DataCheck, summary: ChartSummaryV1, lines: &str) -> (String, Vec<String>) {
    let plural = |count: usize, one: &str, many: &str| if count == 1 { one.to_string() } else { many.to_string() };
    let mut headline = format!(
        "{} {} from {} {}",
        check.points,
        plural(check.points, "point", "points"),
        check.rows_used,
        plural(check.rows_used, "row", "rows")
    );
    if check.rows_used < check.rows {
        headline.push_str(&format!(" ({} left out by filters)", check.rows - check.rows_used));
    }
    if check.lines > 1 {
        headline = format!("{} {lines}, {headline}", check.lines);
    }
    let mut warnings = Vec::new();
    if check.skipped > 0 && summary != ChartSummaryV1::Count {
        warnings.push(format!(
            "{} {} not {} and will be left out.",
            check.skipped,
            plural(check.skipped, "value is", "values are"),
            plural(check.skipped, "a number", "numbers")
        ));
    }
    if check.repeated_categories && summary == ChartSummaryV1::AsIs {
        warnings.push(String::from("Some categories appear in several rows. Choose how to combine them, or every row is drawn as its own point."));
    }
    if check.lines > 12 {
        warnings.push(format!("This makes {} {lines}, which may be hard to read.", check.lines));
    }
    if check.points == 0 && check.rows > 0 && check.rows_used == 0 {
        warnings.push(String::from("The filters leave no rows, so nothing would be drawn."));
    } else if check.points == 0 {
        warnings.push(String::from("Nothing would be drawn. Check that the query has returned rows."));
    }
    (headline, warnings)
}

/// Returns the preview text for a draft: what the series draws, line by line.
pub(crate) fn preview_lines(chart_type: ChartTypeV1, queries: &[AvailableQuery], draft: &Draft) -> (String, Vec<String>, Vec<String>) {
    let labels_role = chart_type.category_role();
    match chart_type.family() {
        crate::state::ChartFamilyV1::Round => return preview_slices(chart_type, queries, draft),
        crate::state::ChartFamilyV1::Dial => return preview_dial(queries, draft),
        crate::state::ChartFamilyV1::Axis => {}
    }
    let (Some(result), Some(categories), Some(values)) = (chosen_result(queries, draft), draft.column(labels_role), draft.column(ROLE_VALUES)) else {
        return (String::from("Nothing to draw yet"), vec![], vec![]);
    };
    let groups = draft.columns_of(ROLE_SPLIT_BY);
    let saved = saved_filters(result, draft);
    let filters = resolve_filters(result, &saved);
    let (headline, warnings) = check_text(check_series(result, categories, values, groups, &filters, draft.summary), draft.summary, chart_type.entry_noun().1);
    let lines = expand_series(result, categories, values, groups, &filters, draft.summary);
    let labels = crate::chart_data::column_formatter(result, categories, draft.formats.get(labels_role));
    let shown: Vec<String> = lines
        .iter()
        .take(10)
        .map(|line| {
            let name = if line.group.is_empty() { chart_type.entry_noun().0[..1].to_uppercase() + &chart_type.entry_noun().0[1..] } else { line.group.clone() };
            let points: Vec<String> = line
                .points
                .iter()
                .take(6)
                .map(|point| format!("{} {}", labels.text(Some(&point.category)), point.value.map_or_else(|| String::from("–"), number_text)))
                .collect();
            let more = if line.points.len() > 6 { format!(", … ({} points)", line.points.len()) } else { String::new() };
            format!("{name}:  {}{more}", points.join(", "))
        })
        .collect();
    let mut shown = shown;
    if lines.len() > 10 {
        shown.push(format!("… and {} more {}", lines.len() - 10, chart_type.entry_noun().1));
    }
    (headline, warnings, shown)
}

/// Returns the preview text for a draft of a gauge value: the number it puts on the dial.
fn preview_dial(queries: &[AvailableQuery], draft: &Draft) -> (String, Vec<String>, Vec<String>) {
    let (Some(series), Some(result), Some(_)) = (series_of(queries, draft, &ChartSeriesV1::default()), chosen_result(queries, draft), draft.column(ROLE_VALUES)) else {
        return (String::from("Nothing to draw yet"), vec![], vec![]);
    };
    match crate::chart_data::dial_value(&series, result) {
        Some(value) => (format!("{} on the dial", number_text(value)), vec![], vec![]),
        None => (
            String::from("Nothing to show on the dial"),
            vec![String::from("There is no number to show. Check the query, the filters and the values column.")],
            vec![],
        ),
    }
}

/// Returns the preview text for a draft of a ring: the slices it would draw, biggest first or in the
/// order it asks for, with each one's share of the ring.
fn preview_slices(chart_type: ChartTypeV1, queries: &[AvailableQuery], draft: &Draft) -> (String, Vec<String>, Vec<String>) {
    let Some(series) = series_of(queries, draft, &ChartSeriesV1::default()) else {
        return (String::from("Nothing to draw yet"), vec![], vec![]);
    };
    let Some(result) = chosen_result(queries, draft) else {
        return (String::from("Nothing to draw yet"), vec![], vec![]);
    };
    let slices = crate::chart_data::slices_of(&series, result);
    let total: f64 = slices.iter().map(|slice| slice.value).sum();
    let labels = draft.column(chart_type.category_role()).map(|column| crate::chart_data::column_formatter(result, column, draft.formats.get(chart_type.category_role())));
    let shown: Vec<String> = slices
        .iter()
        .take(12)
        .map(|slice| {
            let name = labels.as_ref().map_or_else(|| slice.key.clone(), |labels| labels.text(Some(&slice.key)).into_owned());
            format!("{name}:  {}  ({:.1}%)", number_text(slice.value), slice.value / total * 100.0)
        })
        .chain((slices.len() > 12).then(|| format!("… and {} more slices", slices.len() - 12)))
        .collect();
    let headline = format!("{} {}, {} in all", slices.len(), if slices.len() == 1 { "slice" } else { "slices" }, number_text(total));
    let mut warnings = Vec::new();
    if slices.len() > 12 {
        warnings.push(format!("This makes {} slices, which may be hard to read. Show only the biggest ones, if that is what you want.", slices.len()));
    }
    if slices.is_empty() {
        warnings.push(String::from("Nothing would be drawn: a slice needs a value above nothing. Check the query, the filters and the values column."));
    }
    (headline, warnings, shown)
}

/// Installs the styles of the boxes the data tab uses, once.
fn install_styles() {
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    INSTALLED.call_once(|| {
        if let Some(display) = gtk::gdk::Display::default() {
            let provider = gtk::CssProvider::new();
            provider.load_from_data(
                ".chart-bucket { padding: 12px; } \
                 .chart-bucket.drop-hover { outline: 2px solid @accent_bg_color; outline-offset: -2px; } \
                 .chart-chip { background-color: alpha(@accent_bg_color, 0.14); border-radius: 8px; padding: 4px 4px 4px 10px; } \
                 .chart-drop-zone { border: 1px dashed alpha(@window_fg_color, 0.35); border-radius: 8px; padding: 8px 10px; } \
                 .chart-attention-dot { color: @accent_bg_color; }",
            );
            gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
    });
}

/// Everything the open dialog works with.
struct SeriesDialog {
    window: gtk::Window,
    chart_type: ChartTypeV1,
    queries: Rc<Vec<AvailableQuery>>,
    base: ChartSeriesV1,
    editing: bool,
    on_done: Rc<dyn Fn(ChartSeriesV1)>,
    draft: RefCell<Draft>,
    /// Set while the dialog changes widgets itself, so that is not mistaken for the user.
    syncing: Cell<bool>,
    /// The Format sections the user opened, by role, so one stays open while the boxes are built
    /// again after a change. They all start closed.
    open_formats: RefCell<std::collections::HashSet<&'static str>>,
    stack: gtk::Stack,
    tabs: adw::ToggleGroup,
    dots: Vec<gtk::Image>,
    primary: gtk::Button,
    name_row: adw::EntryRow,
    name_hint: gtk::Label,
    query_row: adw::ComboRow,
    query_status: gtk::Label,
    fields: gtk::ListBox,
    buckets: Vec<Bucket>,
    /// What is inside the filters box, and why the last drop on it was refused.
    filter_body: gtk::Box,
    filter_message: gtk::Label,
    /// The text of each filter's chip, so it can change while its list is open.
    filter_labels: RefCell<Vec<gtk::Label>>,
    preview_headline: gtk::Label,
    preview_warnings: gtk::Label,
    preview_lines: gtk::Label,
}

/// The box of one role on the data tab.
struct Bucket {
    role: ChartRoleV1,
    /// What changes as the draft changes.
    body: gtk::Box,
    /// Why the last drop was refused, when it was.
    message: gtk::Label,
}

/// Opens the dialog for a series of a chart.
///
/// `base` is the series to edit, or, when adding, a blank one with the id and colour the new
/// series is given. `on_done` receives the finished series.
pub(crate) fn show(
    parent: Option<&gtk::Window>,
    chart_type: ChartTypeV1,
    queries: Rc<Vec<AvailableQuery>>,
    base: ChartSeriesV1,
    editing: bool,
    on_done: impl Fn(ChartSeriesV1) + 'static,
) {
    install_styles();
    crate::ui::scheduler_editor::install_tab_strip_style();
    let window = gtk::Window::new();
    window.set_title(Some(&format!("{} {}", if editing { "Edit" } else { "Add" }, chart_type.series_name())));
    window.set_modal(true);
    window.set_transient_for(parent);
    window.set_default_size(680, 640);

    let draft = if editing {
        draft_of(chart_type, &queries, &base)
    } else {
        Draft { query: None, columns: start_columns(chart_type, None), filters: Vec::new(), summary: chart_type.default_summary(), y_axis: Default::default(), name: String::new(), formats: Default::default() }
    };

    let header = gtk::HeaderBar::new();
    crate::ui::dialog_header::add_cancel_closing(&header, &window);
    let primary = gtk::Button::with_label(if editing { "Apply" } else { "Add Series" });
    primary.add_css_class("suggested-action");
    header.pack_end(&primary);
    window.set_titlebar(Some(&header));

    // The tabs along the top. A tab that is not open yet is dimmed, and a dot marks the one that
    // needs attention.
    let tabs = adw::ToggleGroup::new();
    let mut dots = Vec::new();
    for (name, label) in TABS {
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        content.set_margin_start(14);
        content.set_margin_end(14);
        content.append(&gtk::Label::new(Some(label)));
        let dot = gtk::Image::from_icon_name("media-record-symbolic");
        dot.add_css_class("chart-attention-dot");
        dot.set_pixel_size(10);
        dot.set_visible(false);
        content.append(&dot);
        dots.push(dot);
        tabs.add(adw::Toggle::builder().name(name).child(&content).build());
    }
    tabs.set_halign(gtk::Align::Center);
    tabs.set_margin_top(8);
    tabs.set_margin_bottom(8);
    let strip = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    strip.add_css_class("schedule-tab-strip");
    strip.set_halign(gtk::Align::Fill);
    let strip_inner = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    strip_inner.set_hexpand(true);
    strip_inner.set_halign(gtk::Align::Center);
    strip_inner.append(&tabs);
    strip.append(&strip_inner);

    let stack = gtk::Stack::new();
    stack.set_vexpand(true);
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(120);

    let name_row = adw::EntryRow::builder().title("Name (optional)").build();
    name_row.set_text(&draft.name);
    let name_hint = gtk::Label::new(None);
    let query_row = adw::ComboRow::builder().title("Query").build();
    let query_status = gtk::Label::new(None);
    let fields = gtk::ListBox::new();
    let preview_headline = gtk::Label::new(None);
    let preview_warnings = gtk::Label::new(None);
    let preview_lines = gtk::Label::new(None);

    let mut bucket_widgets = Vec::new();
    for role in chart_type.roles() {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let message = gtk::Label::new(None);
        bucket_widgets.push(Bucket { role: *role, body, message });
    }

    let dialog = Rc::new(SeriesDialog {
        window: window.clone(),
        chart_type,
        queries,
        base,
        editing,
        on_done: Rc::new(on_done),
        draft: RefCell::new(draft),
        syncing: Cell::new(false),
        open_formats: RefCell::new(std::collections::HashSet::new()),
        stack: stack.clone(),
        tabs: tabs.clone(),
        dots,
        primary: primary.clone(),
        name_row: name_row.clone(),
        name_hint,
        query_row,
        query_status,
        fields,
        buckets: bucket_widgets,
        filter_body: gtk::Box::new(gtk::Orientation::Vertical, 6),
        filter_message: gtk::Label::new(None),
        filter_labels: RefCell::new(Vec::new()),
        preview_headline,
        preview_warnings,
        preview_lines,
    });

    stack.add_named(&dialog.series_page(), Some("series"));
    stack.add_named(&dialog.data_page(), Some("data"));
    stack.add_named(&dialog.preview_page(), Some("preview"));
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.append(&strip);
    body.append(&stack);
    window.set_child(Some(&body));
    install_escape_closes(&window);

    {
        let dialog = dialog.clone();
        tabs.connect_active_name_notify(move |tabs| {
            if dialog.syncing.get() {
                return;
            }
            if let Some(name) = tabs.active_name() {
                dialog.stack.set_visible_child_name(&name);
                dialog.after_change();
            }
        });
    }
    {
        let dialog = dialog.clone();
        primary.connect_clicked(move |_| dialog.finish());
    }
    {
        let dialog = dialog.clone();
        name_row.connect_changed(move |row| {
            dialog.draft.borrow_mut().name = row.text().to_string();
            dialog.update_name_hint();
        });
    }
    dialog.rebuild_fields();
    dialog.rebuild_buckets();
    dialog.update_name_hint();
    dialog.stack.set_visible_child_name(TABS[0].0);
    dialog.after_change();
    window.present();
}

impl SeriesDialog {
    /// The first tab: the name and the query.
    fn series_page(self: &Rc<Self>) -> adw::PreferencesPage {
        let page = adw::PreferencesPage::new();
        let name = adw::PreferencesGroup::builder().title("Name").build();
        name.add(&self.name_row);
        self.name_hint.add_css_class("dim-label");
        self.name_hint.add_css_class("caption");
        self.name_hint.set_xalign(0.0);
        self.name_hint.set_wrap(true);
        self.name_hint.set_margin_top(4);
        name.add(&self.name_hint);
        page.add(&name);

        let query = adw::PreferencesGroup::builder()
            .title("Data")
            .description("The series draws the result of one of the report\u{2019}s queries.")
            .build();
        let mut names = vec![String::from("Choose a query")];
        names.extend(self.queries.iter().map(|query| {
            let ready = query.result.as_deref().is_some_and(|result| !result.columns.is_empty());
            if ready { query.name.clone() } else { format!("{} (not run)", query.name) }
        }));
        self.query_row.set_model(Some(&gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())));
        self.query_row.set_selected(self.draft.borrow().query.map_or(0, |index| index as u32 + 1));
        query.add(&self.query_row);
        self.query_status.set_xalign(0.0);
        self.query_status.set_wrap(true);
        self.query_status.add_css_class("caption");
        self.query_status.set_margin_top(4);
        query.add(&self.query_status);
        page.add(&query);
        self.update_query_status();
        let dialog = self.clone();
        self.query_row.connect_selected_notify(move |row| {
            if dialog.syncing.get() {
                return;
            }
            let selected = row.selected() as usize;
            dialog.choose_query(selected.checked_sub(1));
        });
        page
    }

    /// Takes a query: the columns start over from the defaults for its result.
    fn choose_query(self: &Rc<Self>, index: Option<usize>) {
        {
            let mut draft = self.draft.borrow_mut();
            if draft.query == index {
                return;
            }
            draft.query = index;
            let result = index.and_then(|index| self.queries.get(index)).and_then(|query| query.result.as_deref());
            draft.columns = start_columns(self.chart_type, result);
            draft.filters.clear();
            draft.formats.clear();
            fit_summary(&self.queries, &mut draft);
        }
        self.update_query_status();
        self.rebuild_fields();
        self.rebuild_buckets();
        self.update_name_hint();
        self.after_change();
    }

    /// Says what is known about the chosen query: where it is and how big, or why it cannot be used.
    fn update_query_status(&self) {
        let draft = self.draft.borrow();
        for class in ["error", "warning", "dim-label"] {
            self.query_status.remove_css_class(class);
        }
        match draft.query.and_then(|index| self.queries.get(index)) {
            None => {
                self.query_status.set_text(if self.queries.is_empty() {
                    "This report has no queries. Add a query to the report to chart its data."
                } else {
                    "Choose the query this series draws."
                });
                self.query_status.add_css_class("dim-label");
            }
            Some(query) => match query.result.as_deref().filter(|result| !result.columns.is_empty()) {
                Some(result) => {
                    let place = query.database_label.as_deref().map(|label| format!("{label} · ")).unwrap_or_default();
                    self.query_status.set_text(&format!("{place}{} {}", result.rows.len(), if result.rows.len() == 1 { "row" } else { "rows" }));
                    self.query_status.add_css_class("dim-label");
                }
                None => {
                    self.query_status.set_text("This query has not been run, so its columns are not known. Run it, then choose it again.");
                    self.query_status.add_css_class("warning");
                }
            },
        }
    }

    /// Shows how the series will be named: the name it was given, or the one it gets from its data.
    fn update_name_hint(&self) {
        let draft = self.draft.borrow();
        let result = chosen_result(&self.queries, &draft);
        let name_of = |index: Option<usize>| index.and_then(|index| result.and_then(|result| result.columns.get(index))).map(|column| column.name.clone());
        let groups = draft.columns_of(ROLE_SPLIT_BY);
        let text = if !groups.is_empty() {
            let names: Vec<String> = groups.iter().filter_map(|index| name_of(Some(*index))).collect();
            format!("The {} are named after their groups ({}).", self.chart_type.entry_noun().1, names.join(", "))
        } else if !draft.name.trim().is_empty() {
            format!("Shown in the legend as \u{201c}{}\u{201d}.", draft.name.trim())
        } else {
            match name_of(draft.column(ROLE_VALUES)) {
                Some(values) => format!("Shown in the legend as \u{201c}{values}\u{201d}, unless you give it a name."),
                None => String::from("Without a name, the series is named after its values."),
            }
        };
        self.name_hint.set_text(&text);
    }

    /// The second tab: the fields of the result on the left, which scroll on their own, and a box
    /// for each role and for the filters on the right, which scroll on their own too.
    fn data_page(self: &Rc<Self>) -> gtk::Box {
        let page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        page.set_vexpand(true);

        let left = gtk::Box::new(gtk::Orientation::Vertical, 6);
        left.set_size_request(240, -1);
        left.set_margin_top(12);
        left.set_margin_bottom(12);
        left.set_margin_start(16);
        left.set_margin_end(8);
        let title = gtk::Label::new(Some("Fields"));
        title.add_css_class("heading");
        title.set_xalign(0.0);
        let hint = gtk::Label::new(Some("Drag a field into a box, or use a box\u{2019}s menu."));
        hint.add_css_class("dim-label");
        hint.add_css_class("caption");
        hint.set_xalign(0.0);
        hint.set_wrap(true);
        left.append(&title);
        left.append(&hint);
        self.fields.add_css_class("boxed-list");
        self.fields.set_selection_mode(gtk::SelectionMode::None);
        self.fields.set_valign(gtk::Align::Start);
        let fields_scroller = gtk::ScrolledWindow::new();
        fields_scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        fields_scroller.set_vexpand(true);
        fields_scroller.set_child(Some(&self.fields));
        left.append(&fields_scroller);

        let right = gtk::Box::new(gtk::Orientation::Vertical, 12);
        right.set_hexpand(true);
        right.set_margin_top(12);
        right.set_margin_bottom(16);
        right.set_margin_start(8);
        right.set_margin_end(16);
        for bucket in &self.buckets {
            let card = self.bucket_card(bucket.role.label, bucket.role.hint, bucket.role.required, bucket.role.id == ROLE_SPLIT_BY, &bucket.body, &bucket.message);
            right.append(&card);
            let role = bucket.role;
            let dialog = self.clone();
            self.accept_drops(&card, move |index| dialog.put_field(&role, index));
        }
        let filters = self.bucket_card("Filters", "Only draw rows whose value is ticked.", false, false, &self.filter_body, &self.filter_message);
        right.append(&filters);
        let dialog = self.clone();
        self.accept_drops(&filters, move |index| dialog.add_filter(index));

        let right_scroller = gtk::ScrolledWindow::new();
        right_scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        right_scroller.set_hexpand(true);
        right_scroller.set_vexpand(true);
        right_scroller.set_child(Some(&right));
        page.append(&left);
        page.append(&right_scroller);
        page
    }

    /// Builds the card of one box: its name, what it is for, and where its contents go.
    fn bucket_card(&self, name: &str, hint: &str, required: bool, with_help: bool, body: &gtk::Box, message: &gtk::Label) -> gtk::Box {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        card.add_css_class("card");
        card.add_css_class("chart-bucket");
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let title = gtk::Label::new(Some(name));
        title.add_css_class("heading");
        title.set_xalign(0.0);
        header.append(&title);
        if with_help {
            header.append(&group_help_button());
        }
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        header.append(&spacer);
        if required {
            let required = gtk::Label::new(Some("required"));
            required.add_css_class("dim-label");
            required.add_css_class("caption");
            header.append(&required);
        }
        card.append(&header);
        let hint = gtk::Label::new(Some(hint));
        hint.add_css_class("dim-label");
        hint.add_css_class("caption");
        hint.set_xalign(0.0);
        card.append(&hint);
        card.append(body);
        message.add_css_class("error");
        message.add_css_class("caption");
        message.set_xalign(0.0);
        message.set_visible(false);
        card.append(message);
        card
    }

    /// Makes a card take a field dropped on it; `take` says whether the field was used.
    fn accept_drops(&self, card: &gtk::Box, take: impl Fn(usize) -> bool + 'static) {
        let target = gtk::DropTarget::new(u32::static_type(), gtk::gdk::DragAction::COPY);
        target.connect_drop(move |target, value, _, _| {
            if let Some(widget) = target.widget() {
                widget.remove_css_class("drop-hover");
            }
            value.get::<u32>().is_ok_and(|index| take(index as usize))
        });
        target.connect_enter(|target, _, _| {
            if let Some(widget) = target.widget() {
                widget.add_css_class("drop-hover");
            }
            gtk::gdk::DragAction::COPY
        });
        target.connect_leave(|target| {
            if let Some(widget) = target.widget() {
                widget.remove_css_class("drop-hover");
            }
        });
        card.add_controller(target);
    }

    /// Fills the list of fields from the chosen query's result.
    fn rebuild_fields(self: &Rc<Self>) {
        while let Some(row) = self.fields.first_child() {
            self.fields.remove(&row);
        }
        let draft = self.draft.borrow().clone();
        let Some(result) = chosen_result(&self.queries, &draft) else {
            let row = adw::ActionRow::builder().title("No query chosen").subtitle("Choose a query on the Series tab.").activatable(false).build();
            row.add_css_class("dim-label");
            self.fields.append(&row);
            return;
        };
        for index in 0..result.columns.len() {
            let column = &result.columns[index];
            let row = adw::ActionRow::builder()
                .title(gtk::glib::markup_escape_text(&column.name))
                .subtitle(kind_label(column.kind))
                .activatable(false)
                .build();
            row.add_prefix(&gtk::Image::from_icon_name("list-drag-handle-symbolic"));
            let source = gtk::DragSource::new();
            source.set_actions(gtk::gdk::DragAction::COPY);
            source.connect_prepare(move |_, _, _| Some(gtk::gdk::ContentProvider::for_value(&(index as u32).to_value())));
            row.add_controller(source);
            self.fields.append(&row);
        }
    }

    /// Puts a field into a role's box. A refused drop says why, below the box.
    fn put_field(self: &Rc<Self>, role: &ChartRoleV1, column: usize) -> bool {
        let outcome = {
            let mut draft = self.draft.borrow_mut();
            let snapshot = draft.clone();
            match chosen_result(&self.queries, &snapshot) {
                Some(result) => put_column(&mut draft, role, result, column),
                None => Err("Choose a query first."),
            }
        };
        match outcome {
            Ok(()) => {
                self.rebuild_buckets();
                self.update_name_hint();
                self.after_change();
                true
            }
            Err(reason) => {
                if let Some(bucket) = self.buckets.iter().find(|bucket| bucket.role.id == role.id) {
                    bucket.message.set_text(reason);
                    bucket.message.set_visible(true);
                }
                false
            }
        }
    }

    /// Builds what is inside each box again from the draft.
    fn rebuild_buckets(self: &Rc<Self>) {
        self.rebuild_filters();
        let draft = self.draft.borrow().clone();
        let result = chosen_result(&self.queries, &draft);
        for bucket in &self.buckets {
            while let Some(child) = bucket.body.first_child() {
                bucket.body.remove(&child);
            }
            bucket.message.set_visible(false);
            let columns = draft.columns_of(bucket.role.id);
            if columns.is_empty() {
                bucket.body.append(&self.empty_zone(&bucket.role, result));
            } else {
                for (position, column) in columns.iter().enumerate() {
                    let name = result.and_then(|result| result.columns.get(*column)).map_or_else(|| String::from("Unknown field"), |column| column.name.clone());
                    bucket.body.append(&self.chip(&bucket.role, position, columns.len(), &name, result));
                }
                if bucket.role.multiple {
                    bucket.body.append(&self.field_menu(&bucket.role, result, "Add a field"));
                }
            }
            if bucket.role.id == ROLE_VALUES {
                // Every row of a scatter chart is a point, so there is no combining them.
                if self.chart_type != ChartTypeV1::Scatter {
                    bucket.body.append(&self.summary_choice());
                }
                if self.chart_type.family() == crate::state::ChartFamilyV1::Axis && !matches!(self.chart_type, ChartTypeV1::HorizontalBar | ChartTypeV1::Waterfall | ChartTypeV1::Scatter) {
                    bucket.body.append(&self.side_choice());
                }
            }
            // The labels along the axis can be shown in a format, such as a date for a timestamp.
            if (bucket.role.id == ROLE_CATEGORIES || bucket.role.id == ROLE_LABELS) && !columns.is_empty() {
                bucket.body.append(&self.format_controls(bucket.role.id, columns[0], result));
            }
        }
    }

    /// Starts a filter on a field dropped on the filters box or chosen from its menu.
    fn add_filter(self: &Rc<Self>, column: usize) -> bool {
        let known = chosen_result(&self.queries, &self.draft.borrow()).is_some_and(|result| column < result.columns.len());
        if !known {
            self.filter_message.set_text("Choose a query first.");
            self.filter_message.set_visible(true);
            return false;
        }
        self.draft.borrow_mut().add_filter(column);
        self.changed_columns();
        true
    }

    /// Builds what is inside the filters box again from the draft.
    fn rebuild_filters(self: &Rc<Self>) {
        while let Some(child) = self.filter_body.first_child() {
            self.filter_body.remove(&child);
        }
        self.filter_labels.borrow_mut().clear();
        self.filter_message.set_visible(false);
        let draft = self.draft.borrow().clone();
        let result = chosen_result(&self.queries, &draft);
        if draft.filters.is_empty() {
            let zone = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            zone.add_css_class("chart-drop-zone");
            let text = gtk::Label::new(Some("Drop a field here"));
            text.add_css_class("dim-label");
            text.set_hexpand(true);
            text.set_xalign(0.0);
            zone.append(&text);
            zone.append(&self.filter_field_menu(result, "Filter on a field"));
            self.filter_body.append(&zone);
            return;
        }
        for position in 0..draft.filters.len() {
            self.filter_body.append(&self.filter_chip(position, result));
        }
        self.filter_body.append(&self.filter_field_menu(result, "Filter on another field"));
    }

    /// A menu of the fields that can be filtered on.
    fn filter_field_menu(self: &Rc<Self>, result: Option<&QueryResult>, tip: &str) -> gtk::MenuButton {
        let button = gtk::MenuButton::new();
        button.set_icon_name("list-add-symbolic");
        button.add_css_class("flat");
        button.set_valign(gtk::Align::Center);
        button.set_tooltip_text(Some(tip));
        let popover = gtk::Popover::new();
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        let taken: Vec<usize> = self.draft.borrow().filters.iter().map(|filter| filter.column).collect();
        if let Some(result) = result {
            for index in (0..result.columns.len()).filter(|index| !taken.contains(index)) {
                let row = gtk::ListBoxRow::new();
                let label = gtk::Label::new(Some(&column_choice(result, index)));
                label.set_xalign(0.0);
                label.set_margin_top(6);
                label.set_margin_bottom(6);
                label.set_margin_start(10);
                label.set_margin_end(10);
                row.set_child(Some(&label));
                list.append(&row);
                let click = gtk::GestureClick::new();
                let (dialog, popover) = (self.clone(), popover.downgrade());
                click.connect_released(move |_, _, _, _| {
                    if let Some(popover) = popover.upgrade() {
                        popover.popdown();
                    }
                    dialog.add_filter(index);
                });
                row.add_controller(click);
            }
        }
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_max_content_height(260);
        scroller.set_propagate_natural_height(true);
        scroller.set_child(Some(&list));
        popover.set_child(Some(&scroller));
        button.set_popover(Some(&popover));
        button
    }

    /// A filter in its box: its field and how much it keeps, which opens the list of its values.
    fn filter_chip(self: &Rc<Self>, position: usize, result: Option<&QueryResult>) -> gtk::Box {
        let filter = self.draft.borrow().filters[position].clone();
        let chip = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        chip.add_css_class("chart-chip");
        let (values, _) = result.map(|result| distinct_values(result, filter.column, MAX_FILTER_VALUES)).unwrap_or_default();
        let name = result.and_then(|result| result.columns.get(filter.column)).map_or_else(|| String::from("Unknown field"), |column| column.name.clone());
        let label = gtk::Label::new(Some(&format!("{name}  ·  {}", filter_summary(&filter, &values))));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let button = gtk::MenuButton::new();
        button.add_css_class("flat");
        button.set_hexpand(true);
        button.set_child(Some(&label));
        let rules_text = filter.rules.as_ref().map(|rules| {
            rules.rules.iter().map(|rule| format!("\u{2022} {}", crate::chart_rules::catalog::describe(rule))).collect::<Vec<_>>().join("\n")
        });
        let combiner = if filter.rules.as_ref().is_some_and(|rules| rules.any) { "any of" } else { "all of" };
        button.set_tooltip_text(Some(&match rules_text.filter(|text| !text.is_empty()) {
            Some(text) => format!("Choose which values are drawn\nValues must match {combiner}:\n{text}"),
            None => String::from("Choose which values are drawn"),
        }));
        if let Some(result) = result {
            button.set_popover(Some(&self.filter_values_popover(position, result, &name, &label)));
        }
        self.filter_labels.borrow_mut().push(label);
        chip.append(&button);
        let remove = icon_button("window-close-symbolic", "Take the filter away");
        let dialog = self.clone();
        remove.connect_clicked(move |_| {
            dialog.draft.borrow_mut().remove_filter(position);
            dialog.changed_columns();
        });
        chip.append(&remove);
        chip
    }

    /// The list of a filter's values, with a tick for each that is drawn.
    fn filter_values_popover(self: &Rc<Self>, position: usize, result: &QueryResult, name: &str, chip_label: &gtk::Label) -> gtk::Popover {
        let filter = self.draft.borrow().filters[position].clone();
        // The advanced rules apply first, so the list shows the values that pass them.
        let compiled = filter
            .rules
            .as_ref()
            .filter(|rules| !rules.rules.is_empty())
            .map(|rules| crate::chart_rules::compile(rules, result, filter.column, chrono::Local::now().date_naive()));
        let (values, more) = crate::chart_data::distinct_values_passing(result, filter.column, MAX_FILTER_VALUES, compiled.as_ref());
        let values = Rc::new(values);
        let popover = gtk::Popover::new();
        let ticked = checks_of(&filter, &values);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
        content.set_margin_top(10);
        content.set_margin_bottom(10);
        content.set_margin_start(10);
        content.set_margin_end(10);
        content.set_size_request(280, -1);
        // Taking every choice back, and the way in to the rules.
        if !filter.is_open() {
            let clear = gtk::Button::with_label("Clear Filters");
            clear.add_css_class("flat");
            clear.set_halign(gtk::Align::Start);
            let (dialog, popover) = (self.clone(), popover.clone());
            clear.connect_clicked(move |_| {
                popover.popdown();
                if let Some(filter) = dialog.draft.borrow_mut().filters.get_mut(position) {
                    filter.mode = FilterModeV1::Except;
                    filter.values.clear();
                    filter.rules = None;
                }
                dialog.changed_columns();
            });
            content.append(&clear);
        }
        let advanced = gtk::Button::new();
        let advanced_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let advanced_label = gtk::Label::new(Some(if filter.has_rules() { "Advanced filters (on)" } else { "Advanced filters" }));
        advanced_label.set_hexpand(true);
        advanced_label.set_xalign(0.0);
        advanced_row.append(&advanced_label);
        advanced_row.append(&gtk::Image::from_icon_name("emblem-system-symbolic"));
        advanced.set_child(Some(&advanced_row));
        advanced.add_css_class("flat");
        advanced.set_tooltip_text(Some("Show only the values that pass rules such as starts with, greater than or this week"));
        {
            let (dialog, popover, column_name) = (self.clone(), popover.clone(), name.to_string());
            let kind = {
                let column = filter.column;
                let samples = result.rows.iter().take(200).filter_map(|row| row.values.get(column).and_then(|cell| cell.text.as_deref()));
                crate::chart_rules::catalog::kind_of(result.columns.get(column).map_or(crate::formatting::DataKind::Unknown, |column| column.kind), samples)
            };
            advanced.connect_clicked(move |_| {
                popover.popdown();
                let rules = dialog.draft.borrow().filters.get(position).and_then(|filter| filter.rules.clone());
                let on_rules: crate::ui::workspace::page_layout::editor::widgets::chart_filter_rules_dialog::OnRules = {
                    let dialog = dialog.clone();
                    Rc::new(move |rules| {
                        if let Some(filter) = dialog.draft.borrow_mut().filters.get_mut(position) {
                            filter.rules = rules;
                        }
                        dialog.update_after_filter();
                    })
                };
                // Closing it shows the list again, with the values that pass.
                let on_close: Rc<dyn Fn()> = {
                    let dialog = dialog.clone();
                    Rc::new(move || dialog.changed_columns())
                };
                crate::ui::workspace::page_layout::editor::widgets::chart_filter_rules_dialog::present(&dialog.window, &column_name, kind, rules, on_rules, on_close);
            });
        }
        content.append(&advanced);
        content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let search = gtk::SearchEntry::new();
        search.set_placeholder_text(Some("Search values"));
        content.append(&search);
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let all = gtk::Button::with_label("All");
        let none = gtk::Button::with_label("None");
        all.add_css_class("flat");
        none.add_css_class("flat");
        actions.append(&all);
        actions.append(&none);
        content.append(&actions);

        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        let checks: Rc<Vec<gtk::CheckButton>> = Rc::new(
            values
                .iter()
                .zip(&ticked)
                .map(|(value, ticked)| {
                    let check = gtk::CheckButton::with_label(value);
                    check.set_active(*ticked);
                    check.set_margin_top(4);
                    check.set_margin_bottom(4);
                    check.set_margin_start(6);
                    let row = gtk::ListBoxRow::new();
                    row.set_child(Some(&check));
                    row.set_activatable(false);
                    list.append(&row);
                    check
                })
                .collect(),
        );
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_max_content_height(260);
        scroller.set_min_content_height(80);
        scroller.set_propagate_natural_height(true);
        scroller.set_child(Some(&list));
        content.append(&scroller);
        if more {
            let note = gtk::Label::new(Some(&format!("Showing the first {MAX_FILTER_VALUES} values of {name}.")));
            note.add_css_class("dim-label");
            note.add_css_class("caption");
            note.set_xalign(0.0);
            content.append(&note);
        }
        let include_new = gtk::CheckButton::with_label("Include new values");
        include_new.set_active(filter.mode == FilterModeV1::Except);
        include_new.set_tooltip_text(Some("Draw values that are not in the list yet, such as ones that turn up later"));
        content.append(&include_new);

        // Search hides the values that do not match.
        {
            let (search_entry, values) = (search.clone(), values.clone());
            list.set_filter_func(move |row| {
                let wanted = search_entry.text().to_lowercase();
                wanted.is_empty() || usize::try_from(row.index()).ok().and_then(|index| values.get(index)).is_some_and(|value| value.to_lowercase().contains(&wanted))
            });
            let list = list.clone();
            search.connect_search_changed(move |_| list.invalidate_filter());
        }

        // Every change is kept at once, and the chip says how much is drawn.
        let bulk = Rc::new(Cell::new(false));
        let apply: Rc<dyn Fn()> = {
            let (dialog, values, checks, include_new, chip_label, name) =
                (self.clone(), values.clone(), checks.clone(), include_new.clone(), chip_label.clone(), name.to_string());
            Rc::new(move || {
                let flags: Vec<bool> = checks.iter().map(|check| check.is_active()).collect();
                let (mode, listed) = filter_from_checks(&values, &flags, include_new.is_active());
                let summary = {
                    let mut draft = dialog.draft.borrow_mut();
                    let Some(filter) = draft.filters.get_mut(position) else {
                        return;
                    };
                    filter.mode = mode;
                    filter.values = listed;
                    filter_summary(filter, &values)
                };
                chip_label.set_text(&format!("{name}  ·  {summary}"));
                dialog.update_after_filter();
            })
        };
        for check in checks.iter() {
            let (apply, bulk) = (apply.clone(), bulk.clone());
            check.connect_toggled(move |_| {
                if !bulk.get() {
                    apply();
                }
            });
        }
        {
            let apply_new = apply.clone();
            include_new.connect_toggled(move |_| apply_new());
            let (checks_all, list_all, bulk_all, apply_all) = (checks.clone(), list.clone(), bulk.clone(), apply.clone());
            all.connect_clicked(move |_| {
                bulk_all.set(true);
                for (index, check) in checks_all.iter().enumerate() {
                    if list_all.row_at_index(index as i32).is_some_and(|row| row.is_child_visible()) {
                        check.set_active(true);
                    }
                }
                bulk_all.set(false);
                apply_all();
            });
            let (checks_none, list_none, bulk_none, apply_none) = (checks.clone(), list.clone(), bulk.clone(), apply.clone());
            none.connect_clicked(move |_| {
                bulk_none.set(true);
                for (index, check) in checks_none.iter().enumerate() {
                    if list_none.row_at_index(index as i32).is_some_and(|row| row.is_child_visible()) {
                        check.set_active(false);
                    }
                }
                bulk_none.set(false);
                apply_none();
            });
        }
        popover.set_child(Some(&content));
        popover
    }

    /// Takes in a change to a filter without rebuilding the boxes, which would close its list.
    fn update_after_filter(self: &Rc<Self>) {
        self.after_change();
    }

    /// The dashed place a box shows while it is empty.
    fn empty_zone(self: &Rc<Self>, role: &ChartRoleV1, result: Option<&QueryResult>) -> gtk::Box {
        let zone = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        zone.add_css_class("chart-drop-zone");
        let text = gtk::Label::new(Some("Drop a field here"));
        text.add_css_class("dim-label");
        text.set_hexpand(true);
        text.set_xalign(0.0);
        zone.append(&text);
        zone.append(&self.field_menu(role, result, "Choose a field"));
        zone
    }

    /// A field in a box: its name, with buttons to change it, move it and take it out.
    fn chip(self: &Rc<Self>, role: &ChartRoleV1, position: usize, count: usize, name: &str, result: Option<&QueryResult>) -> gtk::Box {
        let chip = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        chip.add_css_class("chart-chip");
        let label = gtk::Label::new(Some(name));
        label.set_hexpand(true);
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        chip.append(&label);
        if role.multiple {
            for (icon, earlier, tip) in [("go-up-symbolic", true, "Move earlier"), ("go-down-symbolic", false, "Move later")] {
                let button = icon_button(icon, tip);
                button.set_sensitive(if earlier { position > 0 } else { position + 1 < count });
                let (dialog, role_id) = (self.clone(), role.id);
                button.connect_clicked(move |_| {
                    dialog.draft.borrow_mut().move_column(role_id, position, earlier);
                    dialog.changed_columns();
                });
                chip.append(&button);
            }
        } else {
            chip.append(&self.field_menu(role, result, "Choose another field"));
        }
        let remove = icon_button("window-close-symbolic", "Take the field out");
        let (dialog, role_id) = (self.clone(), role.id);
        remove.connect_clicked(move |_| {
            dialog.draft.borrow_mut().remove_column(role_id, position);
            dialog.changed_columns();
        });
        chip.append(&remove);
        chip
    }

    /// A menu of the fields a role can take, for choosing without dragging.
    fn field_menu(self: &Rc<Self>, role: &ChartRoleV1, result: Option<&QueryResult>, tip: &str) -> gtk::MenuButton {
        let button = gtk::MenuButton::new();
        button.set_icon_name(if role.multiple { "list-add-symbolic" } else { "pan-down-symbolic" });
        button.add_css_class("flat");
        button.set_valign(gtk::Align::Center);
        button.set_tooltip_text(Some(tip));
        let popover = gtk::Popover::new();
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        let taken: Vec<usize> = self.draft.borrow().columns_of(role.id).to_vec();
        if let Some(result) = result {
            for index in columns_for_role(result, role.column) {
                if role.multiple && taken.contains(&index) {
                    continue;
                }
                let row = gtk::ListBoxRow::new();
                let label = gtk::Label::new(Some(&column_choice(result, index)));
                label.set_xalign(0.0);
                label.set_margin_top(6);
                label.set_margin_bottom(6);
                label.set_margin_start(10);
                label.set_margin_end(10);
                row.set_child(Some(&label));
                list.append(&row);
                let click = gtk::GestureClick::new();
                let (dialog, role, popover) = (self.clone(), *role, popover.downgrade());
                click.connect_released(move |_, _, _, _| {
                    if let Some(popover) = popover.upgrade() {
                        popover.popdown();
                    }
                    dialog.put_field(&role, index);
                });
                row.add_controller(click);
            }
        }
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_max_content_height(260);
        scroller.set_propagate_natural_height(true);
        scroller.set_child(Some(&list));
        popover.set_child(Some(&scroller));
        button.set_popover(Some(&popover));
        button
    }

    /// The Format section of a box: the data type and format its field is shown in. The type starts
    /// as the one the column declares (a column that declares none is detected), and the format
    /// starts as the application's.
    fn format_controls(self: &Rc<Self>, role: &'static str, column: usize, result: Option<&QueryResult>) -> gtk::Expander {
        let declared = result.and_then(|result| result.columns.get(column)).map_or(DataKind::Unknown, |column| column.kind);
        let initial = self
            .draft
            .borrow()
            .formats
            .get(role)
            .cloned()
            .unwrap_or_else(|| crate::ui::workspace::page_layout::editor::column_format_controls::format_for_kind(declared));
        let dialog = self.clone();
        let controls = crate::ui::workspace::page_layout::editor::column_format_controls::column_format_controls(
            &initial,
            Rc::new(move |format| {
                {
                    let mut draft = dialog.draft.borrow_mut();
                    if format.is_autodetect() {
                        draft.formats.remove(role);
                    } else {
                        draft.formats.insert(role.to_string(), format);
                    }
                }
                dialog.after_change();
            }),
        );
        // The section starts closed, and says which type is set when one is, so it is plain that a
        // format is in use without taking up room.
        let title = match self.draft.borrow().formats.get(role) {
            Some(format) => format!("Format \u{b7} {}", crate::ui::workspace::page_layout::editor::column_format_controls::data_type_name(format)),
            None => "Format".to_string(),
        };
        let expander = gtk::Expander::new(Some(&title));
        expander.set_margin_top(6);
        expander.set_child(Some(&controls));
        expander.set_expanded(self.open_formats.borrow().contains(role));
        let dialog = self.clone();
        expander.connect_expanded_notify(move |expander| {
            let mut open = dialog.open_formats.borrow_mut();
            if expander.is_expanded() {
                open.insert(role);
            } else {
                open.remove(role);
            }
        });
        expander
    }

    /// The choice of which value axis the series is drawn against, under the y axis. A chart with
    /// series on both sides has two value axes; with all on one side it has one.
    fn side_choice(self: &Rc<Self>) -> gtk::Box {
        use crate::state::ChartYAxisV1;
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_margin_top(4);
        let label = gtk::Label::new(Some("Side"));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.set_tooltip_text(Some("Which value axis the series is measured against. With series on both sides the chart has two."));
        row.append(&label);
        // Two buttons joined into one control, one of which is always pressed.
        let toggles = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        toggles.add_css_class("linked");
        let mut first: Option<gtk::ToggleButton> = None;
        for side in ChartYAxisV1::ALL {
            let button = gtk::ToggleButton::with_label(side.label());
            match &first {
                Some(group) => button.set_group(Some(group)),
                None => first = Some(button.clone()),
            }
            button.set_active(self.draft.borrow().y_axis == side);
            let dialog = self.clone();
            button.connect_toggled(move |button| {
                if button.is_active() && !dialog.syncing.get() && dialog.draft.borrow().y_axis != side {
                    dialog.draft.borrow_mut().y_axis = side;
                    dialog.after_change();
                }
            });
            toggles.append(&button);
        }
        row.append(&toggles);
        row
    }

    /// The choice of how rows that share a category are combined, under the y axis.
    fn summary_choice(self: &Rc<Self>) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_margin_top(4);
        let label = gtk::Label::new(Some("Combine rows"));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        row.append(&label);
        // A column that is not a number can only be counted; the list says so by offering only that.
        let kind = values_kind(&self.queries, &self.draft.borrow());
        let allowed: Vec<ChartSummaryV1> = kind.map_or(&ChartSummaryV1::ALL[..], crate::chart_data::summaries_for).to_vec();
        let choices: Vec<&str> = allowed.iter().map(|summary| summary.label()).collect();
        let drop_down = gtk::DropDown::from_strings(&choices);
        drop_down.set_selected(allowed.iter().position(|summary| *summary == self.draft.borrow().summary).unwrap_or(0) as u32);
        let restricted = allowed.len() < ChartSummaryV1::ALL.len();
        drop_down.set_sensitive(!restricted);
        drop_down.set_tooltip_text(Some(if restricted {
            "This column is not a number, so its rows can only be counted"
        } else {
            "How rows that share a category become one point"
        }));
        let dialog = self.clone();
        drop_down.connect_selected_notify(move |drop_down| {
            if dialog.syncing.get() {
                return;
            }
            if let Some(summary) = allowed.get(drop_down.selected() as usize) {
                dialog.draft.borrow_mut().summary = *summary;
                dialog.after_change();
            }
        });
        row.append(&drop_down);
        row
    }

    /// Takes in a change to the columns chosen.
    fn changed_columns(self: &Rc<Self>) {
        fit_summary(&self.queries, &mut self.draft.borrow_mut());
        self.rebuild_buckets();
        self.update_name_hint();
        self.after_change();
    }

    /// The third tab: what the series would draw, as text.
    fn preview_page(self: &Rc<Self>) -> adw::PreferencesPage {
        let page = adw::PreferencesPage::new();
        let group = adw::PreferencesGroup::builder().title("What will be drawn").build();
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.add_css_class("card");
        card.set_margin_top(2);
        card.set_margin_bottom(2);
        card.set_margin_start(2);
        card.set_margin_end(2);
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 8);
        inner.set_margin_top(14);
        inner.set_margin_bottom(14);
        inner.set_margin_start(14);
        inner.set_margin_end(14);
        self.preview_headline.add_css_class("title-4");
        self.preview_headline.set_xalign(0.0);
        self.preview_warnings.add_css_class("warning");
        self.preview_warnings.set_xalign(0.0);
        self.preview_warnings.set_wrap(true);
        self.preview_lines.add_css_class("monospace");
        self.preview_lines.set_xalign(0.0);
        self.preview_lines.set_wrap(true);
        self.preview_lines.set_selectable(true);
        inner.append(&self.preview_headline);
        inner.append(&self.preview_warnings);
        inner.append(&self.preview_lines);
        card.append(&inner);
        group.add(&card);
        page.add(&group);
        page
    }

    /// Fills in the preview from the draft.
    fn update_preview(&self) {
        let (headline, warnings, lines) = preview_lines(self.chart_type, &self.queries, &self.draft.borrow());
        self.preview_headline.set_text(&headline);
        self.preview_warnings.set_text(&warnings.join("\n"));
        self.preview_warnings.set_visible(!warnings.is_empty());
        self.preview_lines.set_text(&lines.join("\n\n"));
        self.preview_lines.set_visible(!lines.is_empty());
    }

    /// Whether each tab has what it needs.
    fn completion(&self) -> [bool; 3] {
        let draft = self.draft.borrow();
        let source = source_is_complete(&self.queries, &draft);
        let data = source && data_is_complete(self.chart_type, &self.queries, &draft);
        [source, data, data]
    }

    /// Brings the tabs and the button in line with the draft: a tab opens once the ones before it
    /// are complete, the first tab that is not complete has a dot, and the series can be added once
    /// every tab is complete.
    fn after_change(self: &Rc<Self>) {
        let completion = self.completion();
        let open = [true, completion[0], completion[0] && completion[1]];
        let first_incomplete = (0..2).find(|index| !completion[*index]);
        self.syncing.set(true);
        for (index, (name, _)) in TABS.iter().enumerate() {
            if let Some(toggle) = self.tabs.toggle_by_name(name) {
                toggle.set_enabled(open[index]);
            }
            self.dots[index].set_visible(first_incomplete == Some(index));
        }
        // A tab that has closed because an earlier one needs attention cannot stay open.
        let current = self.stack.visible_child_name().and_then(|name| TABS.iter().position(|(id, _)| *id == name.as_str())).unwrap_or(0);
        let shown = if open[current] { current } else { first_incomplete.unwrap_or(0) };
        self.stack.set_visible_child_name(TABS[shown].0);
        self.tabs.set_active_name(Some(TABS[shown].0));
        self.syncing.set(false);
        self.primary.set_sensitive(completion[0] && completion[1]);
        if shown == 2 {
            self.update_preview();
        }
    }

    /// Hands the finished series over and closes the dialog.
    fn finish(self: &Rc<Self>) {
        let series = series_of(&self.queries, &self.draft.borrow(), &self.base);
        if let Some(series) = series {
            (self.on_done)(series);
            self.window.close();
        }
    }
}

/// Builds a small flat icon button.
fn icon_button(icon: &str, tip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon);
    button.add_css_class("flat");
    button.add_css_class("circular");
    button.set_valign(gtk::Align::Center);
    button.set_tooltip_text(Some(tip));
    button
}

/// The (?) button beside the groups, with examples of what grouping does.
fn group_help_button() -> gtk::MenuButton {
    let button = gtk::MenuButton::new();
    button.set_icon_name("help-about-symbolic");
    button.add_css_class("flat");
    button.add_css_class("circular");
    button.set_tooltip_text(Some("What grouping does"));
    let popover = gtk::Popover::new();
    let text = gtk::Label::new(None);
    text.set_use_markup(true);
    text.set_wrap(true);
    text.set_max_width_chars(44);
    text.set_xalign(0.0);
    text.set_margin_top(10);
    text.set_margin_bottom(10);
    text.set_margin_start(12);
    text.set_margin_end(12);
    text.set_markup(
        "<b>No group: one line</b>\n\
         <tt>Month   Sales\nJan     10\nFeb     12</tt>\n\
         A single line of the Sales values.\n\n\
         <b>Group by Region: a line for each region</b>\n\
         <tt>Month   Region   Sales\nJan     North    10\nJan     South    20\nFeb     North    12</tt>\n\
         One line for North and one for South, found from the data. Add more fields to group by several, and use the arrows to set their order.",
    );
    popover.set_child(Some(&text));
    button.set_popover(Some(&popover));
    button
}

/// Makes the Escape key close the window.
pub(crate) fn install_escape_closes(window: &gtk::Window) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let closing = window.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape
            && let Some(window) = closing.upgrade()
        {
            window.close();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    window.add_controller(keys);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{QueryColumnSourceV1, ResultCell, ResultColumn, ResultRow};
    use uuid::Uuid;

    fn query(name: &str, columns: &[(&str, DataKind)], rows: &[&[&str]]) -> AvailableQuery {
        AvailableQuery {
            name: name.to_string(),
            uuid: Uuid::new_v4(),
            result: Some(Rc::new(QueryResult {
                columns: columns
                    .iter()
                    .map(|(name, kind)| ResultColumn { name: name.to_string(), source: None, kind: *kind })
                    .collect(),
                rows: rows
                    .iter()
                    .map(|row| ResultRow { values: row.iter().map(|text| ResultCell::value(text.to_string())).collect() })
                    .collect(),
                row_count: rows.len(),
            })),
            database_label: Some("Sales DB".to_string()),
        }
    }

    fn queries() -> Vec<AvailableQuery> {
        vec![
            query(
                "Sales by month",
                &[("Month", DataKind::Text), ("Region", DataKind::Text), ("Sales", DataKind::Number), ("Costs", DataKind::Number)],
                &[&["Jan", "North", "10", "4"], &["Jan", "South", "20", "5"], &["Feb", "North", "12", "5"], &["Feb", "South", "x", "6"]],
            ),
            AvailableQuery { name: "Not run".to_string(), uuid: Uuid::new_v4(), result: None, database_label: None },
        ]
    }

    fn fresh() -> Draft {
        Draft { query: None, columns: start_columns(ChartTypeV1::Line, None), filters: Vec::new(), summary: ChartSummaryV1::AsIs, y_axis: Default::default(), name: String::new(), formats: Default::default() }
    }

    fn started(queries: &[AvailableQuery]) -> Draft {
        let mut draft = fresh();
        draft.query = Some(0);
        draft.columns = start_columns(ChartTypeV1::Line, queries[0].result.as_deref());
        draft
    }

    fn role(id: &str) -> ChartRoleV1 {
        *ChartTypeV1::Line.role(id).expect("the line chart has the role")
    }

    #[test]
    fn the_tabs_open_one_after_another_as_their_choices_are_made() {
        let queries = queries();
        let mut draft = fresh();
        assert!(!source_is_complete(&queries, &draft), "no query chosen");
        draft.query = Some(1);
        assert!(!source_is_complete(&queries, &draft), "a query that has not run has no columns");
        let mut draft = started(&queries);
        assert!(source_is_complete(&queries, &draft));
        assert!(data_is_complete(ChartTypeV1::Line, &queries, &draft), "the defaults are enough");
        draft.set_columns(ROLE_VALUES, vec![]);
        assert!(!data_is_complete(ChartTypeV1::Line, &queries, &draft), "the y axis is required");
    }

    #[test]
    fn a_series_keeps_the_side_of_its_value_axis_and_one_without_a_side_uses_the_left() {
        use crate::state::ChartYAxisV1;
        let queries = queries();
        let mut draft = started(&queries);
        assert_eq!(draft.y_axis, ChartYAxisV1::Left, "a new series starts on the left");
        let base = ChartSeriesV1 { id: "s".to_string(), ..Default::default() };
        assert_eq!(series_of(&queries, &draft, &base).unwrap().y_axis, ChartYAxisV1::Left);
        draft.y_axis = ChartYAxisV1::Right;
        let series = series_of(&queries, &draft, &base).unwrap();
        assert_eq!(series.y_axis, ChartYAxisV1::Right);
        assert_eq!(draft_of(ChartTypeV1::Line, &queries, &series).y_axis, ChartYAxisV1::Right, "editing starts from it");
        // A series saved before there was a choice has none, and the file does not gain one for the left.
        let old: ChartSeriesV1 = serde_json::from_str(r#"{"id":"old"}"#).unwrap();
        assert_eq!(old.y_axis, ChartYAxisV1::Left);
        assert!(!serde_json::to_string(&old).unwrap().contains("y_axis"));
        assert!(serde_json::to_string(&series).unwrap().contains(r#""y_axis":"right""#));
    }

    #[test]
    fn a_pie_ring_is_described_and_previewed_as_slices_with_their_shares() {
        let queries = queries();
        let result = queries[0].result.as_deref();
        let mut draft = fresh();
        draft.summary = ChartTypeV1::Pie.default_summary();
        assert_eq!(draft.summary, ChartSummaryV1::Sum, "a new ring adds up rows with the same label");
        draft.query = Some(0);
        draft.columns = start_columns(ChartTypeV1::Pie, result);
        assert_eq!(draft.columns, [(ROLE_LABELS, vec![0]), (ROLE_VALUES, vec![2])], "the roles of a pie are its labels and values");
        let (headline, warnings, slices) = preview_lines(ChartTypeV1::Pie, &queries, &draft);
        assert_eq!(headline, "2 slices, 42 in all");
        assert_eq!(slices, ["Jan:  30  (71.4%)", "Feb:  12  (28.6%)"]);
        assert!(warnings.is_empty());
        // The description of the ring in the list says how many slices it makes.
        let base = ChartSeriesV1 { id: "s".to_string(), ..Default::default() };
        let ring = series_of(&queries, &draft, &base).unwrap();
        assert!(describe_series(ChartTypeV1::Pie, &queries, &ring).ends_with("2 slices"), "{}", describe_series(ChartTypeV1::Pie, &queries, &ring));
        // Nothing would be drawn from a column of no numbers.
        draft.set_columns(ROLE_VALUES, vec![1]);
        let (_, warnings, slices) = preview_lines(ChartTypeV1::Pie, &queries, &draft);
        assert!(slices.is_empty() && warnings.iter().any(|warning| warning.contains("Nothing would be drawn")));
    }

    #[test]
    fn a_values_column_that_is_not_a_number_is_counted() {
        let queries = queries();
        let mut draft = started(&queries);
        draft.summary = ChartSummaryV1::Sum;
        assert_eq!(values_kind(&queries, &draft), Some(DataKind::Number));
        fit_summary(&queries, &mut draft);
        assert_eq!(draft.summary, ChartSummaryV1::Sum, "a number can be added up");
        // Choosing a text column for the values can only count its rows.
        let region = queries[0].result.as_deref().unwrap().columns.iter().position(|column| column.name == "Region").unwrap();
        draft.set_columns(ROLE_VALUES, vec![region]);
        assert_eq!(values_kind(&queries, &draft), Some(DataKind::Text));
        fit_summary(&queries, &mut draft);
        assert_eq!(draft.summary, ChartSummaryV1::Count);
        assert!(data_is_complete(ChartTypeV1::Line, &queries, &draft), "the column is allowed, and counted");
        // The preview counts, and does not warn that the values are not numbers.
        let (_, warnings, lines) = preview_lines(ChartTypeV1::Line, &queries, &draft);
        assert!(warnings.iter().all(|warning| !warning.contains("not a number")), "{warnings:?}");
        assert!(lines[0].contains("Jan 2"), "{lines:?}");
        // A series saved with another way to combine them opens as counted.
        let base = ChartSeriesV1 { id: "s".to_string(), ..Default::default() };
        let mut saved = series_of(&queries, &draft, &base).unwrap();
        saved.summary = ChartSummaryV1::Average;
        assert_eq!(draft_of(ChartTypeV1::Line, &queries, &saved).summary, ChartSummaryV1::Count);
    }

    #[test]
    fn a_gauge_value_is_described_and_previewed_as_the_number_on_its_dial() {
        let queries = queries();
        let result = queries[0].result.as_deref();
        let mut draft = fresh();
        draft.summary = ChartTypeV1::Gauge.default_summary();
        draft.query = Some(0);
        draft.columns = start_columns(ChartTypeV1::Gauge, result);
        assert_eq!(draft.columns, [(ROLE_VALUES, vec![2])], "a dial has only its value, and starts on the first number");
        let (headline, warnings, lines) = preview_lines(ChartTypeV1::Gauge, &queries, &draft);
        assert_eq!(headline, "42 on the dial", "10 + 20 + 12, and the value that is not a number is left out");
        assert!(warnings.is_empty() && lines.is_empty());
        let base = ChartSeriesV1 { id: "s".to_string(), ..Default::default() };
        let value = series_of(&queries, &draft, &base).unwrap();
        assert!(describe_series(ChartTypeV1::Gauge, &queries, &value).ends_with("Sales (Sum)"), "{}", describe_series(ChartTypeV1::Gauge, &queries, &value));
        draft.summary = ChartSummaryV1::Max;
        assert_eq!(preview_lines(ChartTypeV1::Gauge, &queries, &draft).0, "20 on the dial");
        draft.set_columns(ROLE_VALUES, vec![]);
        assert_eq!(preview_lines(ChartTypeV1::Gauge, &queries, &draft).0, "Nothing to draw yet");
    }

    #[test]
    fn a_scatter_series_takes_numbers_for_its_two_axes_and_its_size_and_anything_to_group_by() {
        let queries = queries();
        let result = queries[0].result.as_deref().unwrap();
        let mut draft = fresh();
        draft.query = Some(0);
        draft.columns = start_columns(ChartTypeV1::Scatter, Some(result));
        assert_eq!(draft.columns, [(ROLE_CATEGORIES, vec![2]), (ROLE_VALUES, vec![3]), (ROLE_SIZE, vec![]), (ROLE_SPLIT_BY, vec![])]);
        let scatter = |id: &str| *ChartTypeV1::Scatter.role(id).expect("a scatter chart has the role");
        // A column of text cannot put a point anywhere, but can say which set it is in.
        assert_eq!(put_column(&mut draft, &scatter(ROLE_CATEGORIES), result, 0), Err("That field is not a number."));
        assert_eq!(put_column(&mut draft, &scatter(ROLE_SIZE), result, 1), Err("That field is not a number."));
        assert_eq!(put_column(&mut draft, &scatter(ROLE_SIZE), result, 3), Ok(()));
        assert_eq!(put_column(&mut draft, &scatter(ROLE_SPLIT_BY), result, 1), Ok(()));
        assert!(data_is_complete(ChartTypeV1::Scatter, &queries, &draft));
        assert!(!ChartTypeV1::Scatter.role(ROLE_SIZE).unwrap().required, "without a size the points are plain");
        // The series keeps all four, and is described as the sets of points it makes.
        let base = ChartSeriesV1 { id: "s".to_string(), ..Default::default() };
        let series = series_of(&queries, &draft, &base).unwrap();
        assert_eq!(draft_of(ChartTypeV1::Scatter, &queries, &series).columns_of(ROLE_SIZE), [3]);
        assert!(describe_series(ChartTypeV1::Scatter, &queries, &series).ends_with("2 point sets"), "{}", describe_series(ChartTypeV1::Scatter, &queries, &series));
    }

    #[test]
    fn a_new_series_starts_with_the_defaults_of_its_query_and_no_groups() {
        let queries = queries();
        let columns = start_columns(ChartTypeV1::Line, queries[0].result.as_deref());
        assert_eq!(columns, [(ROLE_CATEGORIES, vec![0]), (ROLE_VALUES, vec![2]), (ROLE_SPLIT_BY, vec![])]);
        assert!(start_columns(ChartTypeV1::Line, None).iter().all(|(_, columns)| columns.is_empty()));
    }

    #[test]
    fn dropping_on_a_single_box_replaces_the_field() {
        let queries = queries();
        let result = queries[0].result.as_deref().unwrap();
        let mut draft = started(&queries);
        assert_eq!(put_column(&mut draft, &role(ROLE_CATEGORIES), result, 1), Ok(()));
        assert_eq!(draft.columns_of(ROLE_CATEGORIES), [1], "the x axis has the new field only");
        assert_eq!(put_column(&mut draft, &role(ROLE_VALUES), result, 3), Ok(()));
        assert_eq!(draft.columns_of(ROLE_VALUES), [3]);
    }

    #[test]
    fn the_y_axis_takes_a_field_that_is_not_a_number_to_be_counted_but_not_one_that_is_not_there() {
        let queries = queries();
        let result = queries[0].result.as_deref().unwrap();
        let mut draft = started(&queries);
        // Text can be counted, so it is allowed; what can be done with it is what changes.
        assert_eq!(put_column(&mut draft, &role(ROLE_VALUES), result, 1), Ok(()));
        assert_eq!(draft.columns_of(ROLE_VALUES), [1]);
        assert_eq!(values_kind(&queries, &draft), Some(DataKind::Text));
        assert_eq!(put_column(&mut draft, &role(ROLE_VALUES), result, 99), Err("That field is not in the result."));
        assert_eq!(draft.columns_of(ROLE_VALUES), [1], "nothing changed");
    }

    #[test]
    fn the_group_box_takes_several_fields_in_order_without_repeats() {
        let queries = queries();
        let result = queries[0].result.as_deref().unwrap();
        let mut draft = started(&queries);
        let group = role(ROLE_SPLIT_BY);
        for column in [1, 0, 1] {
            put_column(&mut draft, &group, result, column).unwrap();
        }
        assert_eq!(draft.columns_of(ROLE_SPLIT_BY), [1, 0], "a field already there stays where it is");
        draft.move_column(ROLE_SPLIT_BY, 1, true);
        assert_eq!(draft.columns_of(ROLE_SPLIT_BY), [0, 1]);
        draft.move_column(ROLE_SPLIT_BY, 1, false);
        assert_eq!(draft.columns_of(ROLE_SPLIT_BY), [0, 1], "the last cannot move later");
        draft.move_column(ROLE_SPLIT_BY, 0, true);
        assert_eq!(draft.columns_of(ROLE_SPLIT_BY), [0, 1], "the first cannot move earlier");
        draft.remove_column(ROLE_SPLIT_BY, 0);
        assert_eq!(draft.columns_of(ROLE_SPLIT_BY), [1]);
    }

    #[test]
    fn a_finished_draft_becomes_a_series_that_keeps_its_id_and_colour() {
        let queries = queries();
        let result = queries[0].result.as_deref().unwrap();
        let mut draft = started(&queries);
        put_column(&mut draft, &role(ROLE_SPLIT_BY), result, 1).unwrap();
        draft.summary = ChartSummaryV1::Sum;
        draft.name = "  Revenue ".to_string();
        let base = ChartSeriesV1 { id: "series-7".to_string(), color: Some("#4c78a8".to_string()), ..Default::default() };
        let series = series_of(&queries, &draft, &base).expect("a complete draft makes a series");
        assert_eq!((series.id.as_str(), series.color.as_deref()), ("series-7", Some("#4c78a8")));
        assert_eq!(series.name, "Revenue", "the name is trimmed");
        assert_eq!(series.query_id, queries[0].uuid.to_string());
        assert_eq!(series.summary, ChartSummaryV1::Sum);
        assert_eq!(series.column(ROLE_VALUES), Some(&QueryColumnSourceV1::Field { source_id: None, name: "Sales".to_string() }));
        assert_eq!(series.columns(ROLE_SPLIT_BY).len(), 1);
        assert!(series.is_complete(ChartTypeV1::Line));
        draft.name = "   ".to_string();
        assert_eq!(series_of(&queries, &draft, &base).unwrap().name, "", "no name: it is named from its data");
        assert!(series_of(&queries, &Draft::default(), &base).is_none());
    }

    #[test]
    fn editing_starts_from_the_series_and_drops_what_is_gone() {
        let queries = queries();
        let result = queries[0].result.as_deref().unwrap();
        let mut draft = started(&queries);
        put_column(&mut draft, &role(ROLE_SPLIT_BY), result, 1).unwrap();
        let base = ChartSeriesV1 { id: "series-1".to_string(), ..Default::default() };
        let mut series = series_of(&queries, &draft, &base).unwrap();
        series.summary = ChartSummaryV1::Average;
        let again = draft_of(ChartTypeV1::Line, &queries, &series);
        assert_eq!((again.query, again.column(ROLE_CATEGORIES), again.column(ROLE_VALUES)), (Some(0), Some(0), Some(2)));
        assert_eq!((again.columns_of(ROLE_SPLIT_BY), again.summary), ([1].as_slice(), ChartSummaryV1::Average));
        // The query is gone: nothing is chosen, so the first tab asks again.
        let none = draft_of(ChartTypeV1::Line, &[], &series);
        assert_eq!(none.query, None);
        assert!(none.columns_of(ROLE_VALUES).is_empty());
    }

    #[test]
    fn a_series_is_described_by_where_its_data_comes_from_and_how_many_lines_it_makes() {
        let queries = queries();
        let result = queries[0].result.as_deref().unwrap();
        let mut draft = started(&queries);
        let base = ChartSeriesV1 { id: "s".to_string(), ..Default::default() };
        assert_eq!(describe_series(ChartTypeV1::Line, &queries, &series_of(&queries, &draft, &base).unwrap()), "Sales by month · Month → Sales");
        draft.summary = ChartSummaryV1::Sum;
        put_column(&mut draft, &role(ROLE_SPLIT_BY), result, 1).unwrap();
        assert_eq!(
            describe_series(ChartTypeV1::Line, &queries, &series_of(&queries, &draft, &base).unwrap()),
            "Sales by month · Month → Sales (Sum) · 2 lines"
        );
        let mut gone = series_of(&queries, &draft, &base).unwrap();
        gone.query_id = Uuid::new_v4().to_string();
        assert!(describe_series(ChartTypeV1::Line, &queries, &gone).starts_with("Query not found"));
    }

    #[test]
    fn the_check_says_what_will_be_drawn_and_warns_about_what_is_off() {
        let ok = DataCheck { rows: 12, rows_used: 12, lines: 1, points: 12, skipped: 0, repeated_categories: false };
        assert_eq!(check_text(ok, ChartSummaryV1::AsIs, "lines"), (String::from("12 points from 12 rows"), vec![]));
        let grouped = DataCheck { rows: 12, rows_used: 12, lines: 3, points: 12, skipped: 0, repeated_categories: false };
        assert_eq!(check_text(grouped, ChartSummaryV1::AsIs, "lines").0, "3 lines, 12 points from 12 rows");
        let one = DataCheck { rows: 1, rows_used: 1, lines: 1, points: 1, skipped: 1, repeated_categories: false };
        assert_eq!(check_text(one, ChartSummaryV1::AsIs, "lines").1, ["1 value is not a number and will be left out."]);
        let repeated = DataCheck { rows: 8, rows_used: 8, lines: 1, points: 8, skipped: 0, repeated_categories: true };
        assert_eq!(check_text(repeated, ChartSummaryV1::AsIs, "lines").1.len(), 1);
        assert!(check_text(repeated, ChartSummaryV1::Sum, "lines").1.is_empty(), "a summary answers the repeats");
        let many = DataCheck { rows: 100, rows_used: 100, lines: 20, points: 100, skipped: 0, repeated_categories: false };
        assert!(check_text(many, ChartSummaryV1::AsIs, "lines").1.iter().any(|warning| warning.contains("20 lines")));
        assert!(!check_text(DataCheck::default(), ChartSummaryV1::AsIs, "lines").1.is_empty(), "nothing to draw is warned about");
    }

    #[test]
    fn the_preview_lists_each_line_with_its_first_points() {
        let queries = queries();
        let result = queries[0].result.as_deref().unwrap();
        let mut draft = started(&queries);
        put_column(&mut draft, &role(ROLE_SPLIT_BY), result, 1).unwrap();
        let (headline, warnings, lines) = preview_lines(ChartTypeV1::Line, &queries, &draft);
        assert_eq!(headline, "2 lines, 4 points from 4 rows");
        assert_eq!(warnings, ["1 value is not a number and will be left out."]);
        assert_eq!(lines, ["North:  Jan 10, Feb 12", "South:  Jan 20, Feb –"]);
        assert_eq!(preview_lines(ChartTypeV1::Line, &queries, &fresh()).0, "Nothing to draw yet");
    }

    #[test]
    fn ticking_values_makes_a_filter_that_keeps_them_or_one_that_drops_the_rest() {
        let all: Vec<String> = ["East", "North", "South", "West"].map(String::from).to_vec();
        let ticked = [false, true, true, false];
        assert_eq!(filter_from_checks(&all, &ticked, false), (FilterModeV1::Only, vec!["North".to_string(), "South".to_string()]));
        assert_eq!(filter_from_checks(&all, &ticked, true), (FilterModeV1::Except, vec!["East".to_string(), "West".to_string()]));
        // Reading a filter back gives the ticks it was made from, in either mode.
        for include_new in [false, true] {
            let (mode, values) = filter_from_checks(&all, &ticked, include_new);
            assert_eq!(checks_of(&DraftFilter { column: 0, mode, values, rules: None }, &all), ticked);
        }
        assert_eq!(filter_from_checks(&all, &[true; 4], true), (FilterModeV1::Except, vec![]), "everything ticked with new values is no filter");
    }

    #[test]
    fn a_filters_chip_says_how_much_it_keeps() {
        let filter = |mode, values: &[&str]| DraftFilter { column: 0, mode, values: values.iter().map(|value| value.to_string()).collect(), rules: None };
        let all: Vec<String> = ["East", "North", "South", "West"].map(String::from).to_vec();
        assert_eq!(filter_summary(&filter(FilterModeV1::Except, &[]), &all), "All");
        assert_eq!(filter_summary(&filter(FilterModeV1::Except, &["East", "West"]), &all), "All but East, West", "a few values are named");
        assert_eq!(filter_summary(&filter(FilterModeV1::Except, &["East", "North", "West"]), &all), "All but 3");
        assert_eq!(filter_summary(&filter(FilterModeV1::Only, &["North"]), &all), "North");
        assert_eq!(filter_summary(&filter(FilterModeV1::Only, &["North", "South", "West"]), &all), "3 of 4");
        assert_eq!(filter_summary(&filter(FilterModeV1::Only, &[]), &all), "None");
    }

    #[test]
    fn a_column_gets_one_filter_and_filters_can_be_taken_away() {
        let mut draft = fresh();
        draft.add_filter(1);
        draft.add_filter(1);
        draft.add_filter(3);
        assert_eq!(draft.filters.iter().map(|filter| filter.column).collect::<Vec<_>>(), [1, 3]);
        assert!(draft.filters.iter().all(|filter| filter.mode == FilterModeV1::Except && filter.values.is_empty()));
        draft.remove_filter(0);
        assert_eq!(draft.filters.len(), 1);
        draft.remove_filter(9);
        assert_eq!(draft.filters.len(), 1);
    }

    #[test]
    fn filters_are_saved_with_the_series_and_an_open_one_is_not() {
        let queries = queries();
        let mut draft = started(&queries);
        draft.add_filter(1);
        let base = ChartSeriesV1 { id: "s".to_string(), ..Default::default() };
        assert!(series_of(&queries, &draft, &base).unwrap().filters.is_empty(), "a filter that lets everything through is not saved");
        draft.filters[0].mode = FilterModeV1::Only;
        draft.filters[0].values = vec!["North".to_string()];
        let series = series_of(&queries, &draft, &base).unwrap();
        assert_eq!(series.filters.len(), 1);
        assert_eq!(series.filters[0].values, ["North"]);
        let again = draft_of(ChartTypeV1::Line, &queries, &series);
        assert_eq!(again.filters, draft.filters, "editing starts from the saved filter");
        assert!(describe_series(ChartTypeV1::Line, &queries, &series).ends_with("filtered"));
    }

    #[test]
    fn the_preview_counts_the_rows_the_filters_use_and_warns_when_none_are_left() {
        let queries = queries();
        let mut draft = started(&queries);
        draft.add_filter(1);
        draft.filters[0].mode = FilterModeV1::Only;
        draft.filters[0].values = vec!["North".to_string()];
        let (headline, _, lines) = preview_lines(ChartTypeV1::Line, &queries, &draft);
        assert_eq!(headline, "2 points from 2 rows (2 left out by filters)");
        assert_eq!(lines, ["Line:  Jan 10, Feb 12"]);
        draft.filters[0].values = vec!["Nowhere".to_string()];
        let (_, warnings, _) = preview_lines(ChartTypeV1::Line, &queries, &draft);
        assert!(warnings.iter().any(|warning| warning.contains("filters leave no rows")), "{warnings:?}");
    }

    /// The setting of a report that had printers send their properties: one row for each property
    /// of each printer at each time.
    fn printer_settings() -> AvailableQuery {
        query(
            "Printer settings",
            &[("id", DataKind::Number), ("ts", DataKind::Number), ("printer_id", DataKind::Number), ("property", DataKind::Text), ("value", DataKind::Number)],
            &[
                &["1", "1765152000000", "4", "dpi", "203"],
                &["2", "1765152000000", "4", "label_length", "1250"],
                &["3", "1765238400000", "4", "dpi", "203"],
                &["4", "1765238400000", "4", "label_length", "1300"],
                &["5", "1765152000000", "8", "dpi", "300"],
                &["6", "1765152000000", "8", "label_length", "1700"],
                &["7", "1765238400000", "8", "label_length", "1650"],
            ],
        )
    }

    #[test]
    fn a_series_filtered_to_one_property_draws_only_that_property_however_it_is_grouped() {
        let queries = vec![printer_settings()];
        let result = queries[0].result.as_deref().unwrap();
        let property = result.columns.iter().position(|column| column.name == "property").unwrap();
        for groups in [vec![], vec!["property"], vec!["printer_id", "property"]] {
            let mut draft = fresh();
            draft.query = Some(0);
            draft.columns = start_columns(ChartTypeV1::Line, Some(result));
            let column_of = |name: &str| result.columns.iter().position(|column| column.name == name).unwrap();
            draft.set_columns(ROLE_CATEGORIES, vec![column_of("ts")]);
            draft.set_columns(ROLE_VALUES, vec![column_of("value")]);
            draft.set_columns(ROLE_SPLIT_BY, groups.iter().map(|name| column_of(name)).collect());
            draft.filters = vec![DraftFilter { column: property, mode: FilterModeV1::Only, values: vec!["dpi".to_string()], rules: None }];
            let base = ChartSeriesV1 { id: "s".to_string(), color: Some("#4c78a8".to_string()), ..Default::default() };
            let series = series_of(&queries, &draft, &base).expect("a complete draft");
            let mut chart = crate::state::ChartObjectV1::default();
            chart.set_chart_type(Some(ChartTypeV1::Line));
            chart.series = vec![series];
            let input = crate::chart_data::axis_input(&chart, &|_| Some(result)).expect("there are lines");
            // Only the dpi rows reach the chart: 203 and 300, and never a label length.
            let drawn: Vec<f64> = input.series.iter().flat_map(|line| line.values.iter().flatten().copied()).collect();
            assert!(!drawn.is_empty() && drawn.iter().all(|value| *value == 203.0 || *value == 300.0), "{groups:?}: {drawn:?}");
            assert!(input.series.iter().all(|line| !line.name.contains("label_length")), "{groups:?}: {:?}", input.series.iter().map(|line| &line.name).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_format_is_kept_with_the_series_and_dropped_when_its_column_is_replaced() {
        use crate::formatting::{ColumnDataFormatV1, NumberFormat, NumberMode};
        let queries = vec![printer_settings()];
        let result = queries[0].result.as_deref().unwrap();
        let column_of = |name: &str| result.columns.iter().position(|column| column.name == name).unwrap();
        let mut draft = fresh();
        draft.query = Some(0);
        draft.columns = start_columns(ChartTypeV1::Line, Some(result));
        draft.set_columns(ROLE_CATEGORIES, vec![column_of("ts")]);
        draft.set_columns(ROLE_VALUES, vec![column_of("value")]);
        let epoch = ColumnDataFormatV1::Number {
            format: Some(NumberFormat {
                mode: NumberMode::EpochMilliseconds,
                timezone: "UTC".to_string(),
                pattern: "YYYY-MM-DD".to_string(),
                ..NumberFormat::default()
            }),
        };
        draft.formats.insert(ROLE_CATEGORIES.to_string(), epoch.clone());
        // The preview writes the labels the way the chart will.
        let (_, _, lines) = preview_lines(ChartTypeV1::Line, &queries, &draft);
        assert!(lines[0].starts_with("Line:  2025-12-08 203"), "{lines:?}");
        // The series keeps the format, and editing it starts from there.
        let base = ChartSeriesV1 { id: "s".to_string(), ..Default::default() };
        let series = series_of(&queries, &draft, &base).unwrap();
        assert_eq!(series.formats.get(ROLE_CATEGORIES), Some(&epoch));
        assert_eq!(draft_of(ChartTypeV1::Line, &queries, &series).formats.get(ROLE_CATEGORIES), Some(&epoch));
        // Another field on the axis has its own type, so the format that was for ts is dropped.
        put_column(&mut draft, &role(ROLE_CATEGORIES), result, column_of("printer_id")).unwrap();
        assert!(draft.formats.is_empty());
        assert!(series_of(&queries, &draft, &base).unwrap().formats.is_empty());
    }

    #[test]
    fn numbers_in_the_preview_have_no_trailing_zeros() {
        assert_eq!((number_text(10.0), number_text(2.5), number_text(0.1 + 0.2)), ("10".to_string(), "2.5".to_string(), "0.3".to_string()));
    }

    #[test]
    fn a_filter_with_rules_is_not_open_and_says_how_many_rules_it_has() {
        use crate::state::{FilterRuleV1, FilterRulesV1, TextOpV1};
        let all = vec!["North".to_string(), "South".to_string()];
        let rule = FilterRuleV1::Text { op: TextOpV1::Contains, value: "o".to_string(), ignore_case: true };
        let with = |mode, values: &[&str], count: usize| DraftFilter {
            column: 0,
            mode,
            values: values.iter().map(|value| value.to_string()).collect(),
            rules: Some(FilterRulesV1 { any: false, rules: vec![rule.clone(); count] }),
        };
        assert!(DraftFilter { column: 0, mode: FilterModeV1::Except, values: vec![], rules: None }.is_open());
        assert!(DraftFilter { column: 0, mode: FilterModeV1::Except, values: vec![], rules: Some(FilterRulesV1::default()) }.is_open(), "an empty list of rules is no rules");
        assert!(!with(FilterModeV1::Except, &[], 1).is_open());
        assert_eq!(filter_summary(&with(FilterModeV1::Except, &[], 1), &all), "1 rule");
        assert_eq!(filter_summary(&with(FilterModeV1::Except, &[], 3), &all), "3 rules");
        assert_eq!(filter_summary(&with(FilterModeV1::Except, &["South"], 2), &all), "2 rules \u{b7} All but South");
        assert_eq!(filter_summary(&with(FilterModeV1::Only, &["North"], 1), &all), "1 rule \u{b7} North");
    }

    #[test]
    fn rules_are_saved_with_the_filter_and_found_again() {
        use crate::state::{FilterRuleV1, FilterRulesV1, TextOpV1};
        let result = query("Q", &[("Region", DataKind::Text)], &[&["North"], &["South"]]).result.unwrap();
        let rules = FilterRulesV1 { any: true, rules: vec![FilterRuleV1::Text { op: TextOpV1::StartsWith, value: "N".to_string(), ignore_case: true }] };
        let mut draft = Draft { query: Some(0), ..Default::default() };
        draft.filters = vec![DraftFilter { column: 0, mode: FilterModeV1::Except, values: vec![], rules: Some(rules.clone()) }];
        let saved = saved_filters(&result, &draft);
        assert_eq!(saved[0].rules.as_ref(), Some(&rules));
        assert!(!saved[0].is_open(), "a filter that has only rules is kept");
    }

    /// Opens the dialog for looking at, for as many seconds as `AKHSIA_SHOW_DIALOG` says.
    #[relm4::gtk::test]
    #[ignore = "opens a window; run by hand with AKHSIA_SHOW_DIALOG=<seconds>"]
    fn present_the_series_dialog() {
        let Some(seconds) = std::env::var("AKHSIA_SHOW_DIALOG").ok().and_then(|value| value.parse::<u64>().ok()) else {
            return;
        };
        adw::init().unwrap();
        let queries = Rc::new(vec![
            query(
                "Monthly sales",
                &[("Month", DataKind::Text), ("Region", DataKind::Text), ("Product", DataKind::Text), ("Sales", DataKind::Number), ("Costs", DataKind::Number)],
                &[&["Jan", "North", "A", "10", "4"], &["Jan", "South", "A", "12", "5"], &["Feb", "North", "B", "9", "3"], &["Feb", "South", "B", "x", "2"]],
            ),
            query("Headcount", &[("Team", DataKind::Text), ("People", DataKind::Number)], &[&["A", "3"], &["B", "5"]]),
            query(
                "Printer settings",
                &[("id", DataKind::Number), ("ts", DataKind::Number), ("printer_id", DataKind::Number), ("property", DataKind::Text), ("value", DataKind::Number)],
                &[
                    &["1", "1765152000000", "4", "dpi", "203"],
                    &["2", "1765152000000", "4", "label_length", "1250"],
                    &["3", "1765152000000", "4", "speed", "6"],
                    &["4", "1765238400000", "4", "dpi", "203"],
                    &["5", "1765238400000", "4", "label_length", "1300"],
                    &["6", "1765238400000", "4", "speed", "6"],
                    &["7", "1765152000000", "8", "dpi", "300"],
                    &["8", "1765152000000", "8", "label_length", "1700"],
                    &["9", "1765238400000", "8", "dpi", "300"],
                    &["10", "1765238400000", "8", "label_length", "1650"],
                ],
            ),
            AvailableQuery { name: "Quarterly forecast".to_string(), uuid: Uuid::new_v4(), result: None, database_label: Some("Finance DB".to_string()) },
        ]);
        let mut base = ChartSeriesV1 { id: "series-1".to_string(), color: Some("#4c78a8".to_string()), ..Default::default() };
        if std::env::var("AKHSIA_SHOW_FILTER").is_ok() {
            use crate::state::{FilterRuleV1, FilterRulesV1, TextOpV1};
            let uuid = queries[0].uuid.to_string();
            base.query_id = uuid;
            let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
            base.roles.insert("categories".to_string(), vec![field("Month")]);
            base.roles.insert("values".to_string(), vec![field("Sales")]);
            base.filters = vec![ChartFilterV1 {
                column: field("Region"),
                mode: FilterModeV1::Except,
                values: vec![],
                rules: Some(FilterRulesV1 { any: true, rules: vec![FilterRuleV1::Text { op: TextOpV1::StartsWith, value: "N".to_string(), ignore_case: true }] }),
            }];
        }
        // With AKHSIA_SHOW_FORMAT, a series whose x axis has a saved format, to see that its Format
        // section starts closed.
        if std::env::var("AKHSIA_SHOW_FORMAT").is_ok() {
            use crate::formatting::{ColumnDataFormatV1, NumberFormat, NumberMode};
            let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
            base.query_id = queries[2].uuid.to_string();
            base.roles.insert("categories".to_string(), vec![field("ts")]);
            base.roles.insert("values".to_string(), vec![field("value")]);
            base.formats.insert(
                "categories".to_string(),
                ColumnDataFormatV1::Number { format: Some(NumberFormat { mode: NumberMode::EpochMilliseconds, timezone: "UTC".to_string(), pattern: "YYYY-MM-DD".to_string(), ..NumberFormat::default() }) },
            );
        }
        // With AKHSIA_SHOW_TEXTVALUES, a series that counts the rows of a text column.
        if std::env::var("AKHSIA_SHOW_TEXTVALUES").is_ok() {
            let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
            base.query_id = queries[0].uuid.to_string();
            base.roles.insert("categories".to_string(), vec![field("Month")]);
            base.roles.insert("values".to_string(), vec![field("Region")]);
            base.summary = ChartSummaryV1::Sum;
        }
        let open = std::env::var("AKHSIA_SHOW_FILTER").is_ok() || std::env::var("AKHSIA_SHOW_FORMAT").is_ok() || std::env::var("AKHSIA_SHOW_TEXTVALUES").is_ok();
        show(None, ChartTypeV1::Line, queries, base.clone(), open, |_| {});
        let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
        let context = gtk::glib::MainContext::default();
        while std::time::Instant::now() < end {
            context.iteration(false);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
