//! The dialog that adds a series to a chart, or edits one.
//!
//! A series reads one report query, so the choices come in an order: first the query, then the
//! columns of its result, then a name and a look at what will be drawn. The dialog is a short
//! workflow of three steps along the top, like the schedule editor. A step opens once the ones
//! before it have what they need, and the button at the end moves on to the next step and, on the
//! last one, adds the series (or applies the changes to it).
//!
//! What a series needs depends on the chart type: the dialog asks for the roles the type declares.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::chart_data::{DataCheck, check_series, column_index, column_source, columns_for_role, default_columns};
use crate::formatting::DataKind;
use crate::state::{
    ChartSeriesV1, ChartSummaryV1, ChartTypeV1, QueryResult, ROLE_CATEGORIES, ROLE_LABELS, ROLE_SPLIT_BY, ROLE_VALUES,
};
use crate::ui::workspace::page_layout::common::layout_adapter::AvailableQuery;

/// The steps of the dialog, in order: the id used for the page and the name on the tab.
const STEPS: [(&str, &str); 3] = [("source", "Source"), ("data", "Data"), ("details", "Details")];

/// What the user has chosen so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Draft {
    /// The query, as a position in the list of queries the dialog was given.
    pub(crate) query: Option<usize>,
    /// The column of each role of the chart type, as a position in the query's result.
    pub(crate) columns: Vec<(&'static str, Option<usize>)>,
    /// How rows that share a category are combined.
    pub(crate) summary: ChartSummaryV1,
    /// The name of the series.
    pub(crate) name: String,
}

impl Draft {
    /// Returns the column chosen for a role.
    pub(crate) fn column(&self, role: &str) -> Option<usize> {
        self.columns.iter().find(|(id, _)| *id == role).and_then(|(_, column)| *column)
    }

    /// Chooses the column of a role.
    pub(crate) fn set_column(&mut self, role: &str, column: Option<usize>) {
        if let Some(entry) = self.columns.iter_mut().find(|(id, _)| *id == role) {
            entry.1 = column;
        }
    }
}

/// Returns the result of the query a draft has chosen, when it has one with columns.
pub(crate) fn chosen_result<'a>(queries: &'a [AvailableQuery], draft: &Draft) -> Option<&'a QueryResult> {
    let result = queries.get(draft.query?)?.result.as_deref()?;
    (!result.columns.is_empty()).then_some(result)
}

/// Whether the first step has what it needs: a query whose result has columns to choose from.
pub(crate) fn source_is_complete(queries: &[AvailableQuery], draft: &Draft) -> bool {
    chosen_result(queries, draft).is_some()
}

/// Whether the second step has what it needs: a column for every role the chart type requires, of
/// a kind the role takes.
pub(crate) fn data_is_complete(chart_type: ChartTypeV1, queries: &[AvailableQuery], draft: &Draft) -> bool {
    let Some(result) = chosen_result(queries, draft) else {
        return false;
    };
    chart_type.roles().iter().filter(|role| role.required).all(|role| {
        draft
            .column(role.id)
            .and_then(|index| result.columns.get(index))
            .is_some_and(|column| crate::chart_data::kind_fits(role.column, column.kind))
    })
}

/// Returns the columns a series starts with for a query: the defaults for the roles the type
/// requires, and nothing for the rest.
pub(crate) fn start_columns(chart_type: ChartTypeV1, result: Option<&QueryResult>) -> Vec<(&'static str, Option<usize>)> {
    let defaults = result.map(|result| default_columns(result, chart_type)).unwrap_or_default();
    chart_type
        .roles()
        .iter()
        .map(|role| (role.id, defaults.iter().find(|(id, _)| *id == role.id).map(|(_, index)| *index)))
        .collect()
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
            let index = series.column(role.id).zip(result).and_then(|(source, result)| column_index(result, source));
            (role.id, index)
        })
        .collect();
    Draft { query, columns, summary: series.summary, name: series.name.clone() }
}

/// Turns a finished draft into the series it describes, keeping what the draft does not decide
/// (its id and colour) from `base`.
pub(crate) fn series_of(queries: &[AvailableQuery], draft: &Draft, base: &ChartSeriesV1) -> Option<ChartSeriesV1> {
    let query = queries.get(draft.query?)?;
    let result = query.result.as_deref()?;
    let mut series = base.clone();
    series.query_id = query.uuid.to_string();
    series.roles.clear();
    for (role, column) in &draft.columns {
        if let Some(source) = column.and_then(|index| column_source(result, index)) {
            series.set_column(role, Some(source));
        }
    }
    series.summary = draft.summary;
    let name = draft.name.trim();
    if !name.is_empty() {
        series.name = name.to_string();
    }
    Some(series)
}

/// Returns a short description of a series for its row in the list: where its data comes from.
pub(crate) fn describe_series(chart_type: ChartTypeV1, queries: &[AvailableQuery], series: &ChartSeriesV1) -> String {
    let query = series
        .query_uuid()
        .and_then(|uuid| queries.iter().find(|query| query.uuid == uuid))
        .map_or("Query not found", |query| query.name.as_str());
    let name_of = |role: &str| match series.column(role) {
        Some(crate::state::QueryColumnSourceV1::Field { name, .. }) => Some(name.as_str()),
        _ => None,
    };
    let labels = if chart_type == ChartTypeV1::Pie { ROLE_LABELS } else { ROLE_CATEGORIES };
    let mut text = query.to_string();
    if let (Some(labels), Some(values)) = (name_of(labels), name_of(ROLE_VALUES)) {
        text.push_str(&format!(" · {labels} → {values}"));
        if series.summary != ChartSummaryV1::AsIs {
            text.push_str(&format!(" ({})", series.summary.label()));
        }
        if let Some(split) = name_of(ROLE_SPLIT_BY) {
            text.push_str(&format!(" by {split}"));
        }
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

/// Returns the lines that say what a series would draw, and whether there is something to warn about.
pub(crate) fn check_text(check: DataCheck, summary: ChartSummaryV1) -> (String, Vec<String>) {
    let plural = |count: usize, one: &str, many: &str| if count == 1 { one.to_string() } else { many.to_string() };
    let headline = format!(
        "{} {} from {} {}",
        check.points,
        plural(check.points, "point", "points"),
        check.rows,
        plural(check.rows, "row", "rows")
    );
    let mut warnings = Vec::new();
    if check.skipped > 0 {
        warnings.push(format!(
            "{} {} not {} and will be left out.",
            check.skipped,
            plural(check.skipped, "value is", "values are"),
            plural(check.skipped, "a number", "numbers")
        ));
    }
    if check.repeated_categories && summary == ChartSummaryV1::AsIs {
        warnings.push(String::from("Some categories appear in several rows. Choose how to combine them on the Data tab, or every row is drawn as its own point."));
    }
    if check.points == 0 {
        warnings.push(String::from("Nothing would be drawn. Check that the query has returned rows."));
    }
    (headline, warnings)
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
    step: Cell<usize>,
    /// Set while the dialog changes the tabs itself, so that is not mistaken for a click.
    syncing: Cell<bool>,
    stack: gtk::Stack,
    tabs: adw::ToggleGroup,
    back: gtk::Button,
    next: gtk::Button,
    data_page: gtk::Box,
    name_row: adw::EntryRow,
    review: RefCell<Vec<(&'static str, gtk::Label)>>,
    check_row: adw::ActionRow,
    check_icon: gtk::Image,
}

/// Opens the dialog for a series of a chart.
///
/// `base` is the series to edit, or, when adding, a blank one with the id, name and colour the new
/// series is given. `on_done` receives the finished series.
pub(crate) fn show(
    parent: Option<&gtk::Window>,
    chart_type: ChartTypeV1,
    queries: Rc<Vec<AvailableQuery>>,
    base: ChartSeriesV1,
    editing: bool,
    on_done: impl Fn(ChartSeriesV1) + 'static,
) {
    let window = gtk::Window::new();
    window.set_title(Some(&format!("{} {}", if editing { "Edit" } else { "Add" }, chart_type.series_name())));
    window.set_modal(true);
    window.set_transient_for(parent);
    window.set_default_size(580, 600);

    let draft = if editing {
        draft_of(chart_type, &queries, &base)
    } else {
        Draft {
            query: None,
            columns: start_columns(chart_type, None),
            summary: ChartSummaryV1::AsIs,
            name: base.name.clone(),
        }
    };

    let header = gtk::HeaderBar::new();
    crate::ui::dialog_header::add_cancel_closing(&header, &window);
    let next = gtk::Button::with_label("Next");
    next.add_css_class("suggested-action");
    let back = gtk::Button::with_label("Back");
    header.pack_end(&next);
    header.pack_end(&back);
    window.set_titlebar(Some(&header));

    // The tabs along the top, as a segmented control: a tab that is not open yet is dimmed.
    crate::ui::scheduler_editor::install_tab_strip_style();
    let tabs = adw::ToggleGroup::new();
    for (name, label) in STEPS {
        tabs.add(adw::Toggle::builder().name(name).label(label).build());
    }
    tabs.set_halign(gtk::Align::Center);
    tabs.set_margin_top(8);
    tabs.set_margin_bottom(8);
    let strip = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    strip.add_css_class("schedule-tab-strip");
    strip.set_hexpand(true);
    let strip_inner = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    strip_inner.set_hexpand(true);
    strip_inner.set_halign(gtk::Align::Center);
    strip_inner.append(&tabs);
    strip.append(&strip_inner);

    let stack = gtk::Stack::new();
    stack.set_vexpand(true);
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(120);

    let data_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let name_row = adw::EntryRow::builder().title("Name").build();
    name_row.set_text(&draft.name);
    let check_icon = gtk::Image::from_icon_name("object-select-symbolic");
    let check_row = adw::ActionRow::builder().title("").build();
    check_row.add_prefix(&check_icon);

    let dialog = Rc::new(SeriesDialog {
        window: window.clone(),
        chart_type,
        queries,
        base,
        editing,
        on_done: Rc::new(on_done),
        draft: RefCell::new(draft),
        step: Cell::new(0),
        syncing: Cell::new(false),
        stack: stack.clone(),
        tabs: tabs.clone(),
        back: back.clone(),
        next: next.clone(),
        data_page: data_page.clone(),
        name_row: name_row.clone(),
        review: RefCell::new(Vec::new()),
        check_row,
        check_icon,
    });

    stack.add_named(&dialog.source_page(), Some("source"));
    stack.add_named(&page_of(&data_page), Some("data"));
    stack.add_named(&dialog.details_page(), Some("details"));
    dialog.rebuild_data_page();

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
            let step = tabs.active_name().and_then(|name| STEPS.iter().position(|(id, _)| *id == name.as_str()));
            if let Some(step) = step {
                dialog.go_to(step);
            }
        });
    }
    {
        let dialog = dialog.clone();
        back.connect_clicked(move |_| dialog.go_to(dialog.step.get().saturating_sub(1)));
    }
    {
        let dialog = dialog.clone();
        next.connect_clicked(move |_| {
            if dialog.step.get() + 1 < STEPS.len() {
                dialog.go_to(dialog.step.get() + 1);
            } else {
                dialog.finish();
            }
        });
    }
    {
        let dialog = dialog.clone();
        name_row.connect_changed(move |row| {
            dialog.draft.borrow_mut().name = row.text().to_string();
        });
    }
    dialog.go_to(0);
    window.present();
}

/// Wraps the groups of a step in a page that scrolls and keeps a comfortable width.
fn page_of(content: &gtk::Box) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();
    let group = adw::PreferencesGroup::new();
    group.add(content);
    page.add(&group);
    page
}

impl SeriesDialog {
    /// Returns the first step: the list of queries to choose from.
    fn source_page(self: &Rc<Self>) -> adw::PreferencesPage {
        let page = adw::PreferencesPage::new();
        let group = adw::PreferencesGroup::builder()
            .title("Query")
            .description("The series draws the result of one of the report\u{2019}s queries.")
            .build();
        if self.queries.is_empty() {
            let empty = adw::ActionRow::builder()
                .title("This report has no queries")
                .subtitle("Add a query to the report, then come back to chart its data.")
                .build();
            empty.add_css_class("dim-label");
            group.add(&empty);
        }
        let mut leader: Option<gtk::CheckButton> = None;
        for (index, query) in self.queries.iter().enumerate() {
            let check = gtk::CheckButton::new();
            match &leader {
                Some(leader) => check.set_group(Some(leader)),
                None => leader = Some(check.clone()),
            }
            check.set_active(self.draft.borrow().query == Some(index));
            let ready = query.result.as_deref().is_some_and(|result| !result.columns.is_empty());
            let mut subtitle = match (&query.database_label, query.result.as_deref()) {
                (Some(label), Some(result)) if ready => format!("{label} · {} rows", result.rows.len()),
                (None, Some(result)) if ready => format!("{} rows", result.rows.len()),
                (Some(label), _) => format!("{label} · not run yet"),
                (None, _) => String::from("Not run yet"),
            };
            if !ready {
                subtitle.push_str(". Run the query to choose its columns.");
            }
            let row = adw::ActionRow::builder()
                .title(gtk::glib::markup_escape_text(&query.name))
                .subtitle(gtk::glib::markup_escape_text(&subtitle))
                .activatable(ready)
                .sensitive(ready)
                .build();
            row.add_prefix(&check);
            row.set_activatable_widget(Some(&check));
            let dialog = self.clone();
            check.connect_toggled(move |check| {
                if check.is_active() {
                    dialog.choose_query(index);
                }
            });
            group.add(&row);
        }
        page.add(&group);
        page
    }

    /// Takes a query: the columns start over from the defaults for its result.
    fn choose_query(self: &Rc<Self>, index: usize) {
        {
            let mut draft = self.draft.borrow_mut();
            if draft.query == Some(index) {
                return;
            }
            draft.query = Some(index);
            let result = self.queries.get(index).and_then(|query| query.result.as_deref());
            draft.columns = start_columns(self.chart_type, result);
        }
        self.rebuild_data_page();
        self.refresh();
    }

    /// Builds the second step again for the chosen query: a list of columns for each role, and
    /// how rows are combined.
    fn rebuild_data_page(self: &Rc<Self>) {
        while let Some(child) = self.data_page.first_child() {
            self.data_page.remove(&child);
        }
        let draft = self.draft.borrow().clone();
        let Some(result) = chosen_result(&self.queries, &draft) else {
            let note = gtk::Label::new(Some("Choose a query first."));
            note.add_css_class("dim-label");
            self.data_page.append(&note);
            return;
        };
        let columns = adw::PreferencesGroup::builder()
            .title("Columns")
            .description("Which columns of the result the series draws.")
            .build();
        for role in self.chart_type.roles() {
            let candidates = columns_for_role(result, role.column);
            let mut names: Vec<String> = Vec::new();
            if !role.required {
                names.push(String::from("None"));
            }
            names.extend(candidates.iter().map(|index| column_choice(result, *index)));
            let selected = draft
                .column(role.id)
                .and_then(|column| candidates.iter().position(|candidate| *candidate == column))
                .map(|position| position + usize::from(!role.required))
                .unwrap_or(0);
            let model = gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>());
            let row = adw::ComboRow::builder().title(role.label).subtitle(role.hint).model(&model).build();
            row.set_selected(selected as u32);
            let optional = !role.required;
            let (role_id, dialog) = (role.id, self.clone());
            row.connect_selected_notify(move |row| {
                let position = row.selected() as usize;
                let column = if optional && position == 0 {
                    None
                } else {
                    candidates.get(position - usize::from(optional)).copied()
                };
                dialog.draft.borrow_mut().set_column(role_id, column);
                dialog.refresh();
            });
            columns.add(&row);
        }
        self.data_page.append(&columns);

        let rows = adw::PreferencesGroup::builder().title("Rows").build();
        let choices: Vec<&str> = ChartSummaryV1::ALL.iter().map(|summary| summary.label()).collect();
        let summary_row = adw::ComboRow::builder()
            .title("Combine rows")
            .subtitle("How rows that share a category become one point")
            .model(&gtk::StringList::new(&choices))
            .build();
        summary_row.set_selected(ChartSummaryV1::ALL.iter().position(|summary| *summary == draft.summary).unwrap_or(0) as u32);
        let dialog = self.clone();
        summary_row.connect_selected_notify(move |row| {
            if let Some(summary) = ChartSummaryV1::ALL.get(row.selected() as usize) {
                dialog.draft.borrow_mut().summary = *summary;
                dialog.refresh();
            }
        });
        rows.add(&summary_row);
        self.data_page.append(&rows);
    }

    /// Returns the third step: the name, and a look at what the series will draw.
    fn details_page(self: &Rc<Self>) -> adw::PreferencesPage {
        let page = adw::PreferencesPage::new();
        let name = adw::PreferencesGroup::builder().title("Name").description("Shown in the legend.").build();
        name.add(&self.name_row);
        page.add(&name);

        let check = adw::PreferencesGroup::builder().title("What will be drawn").build();
        check.add(&self.check_row);
        page.add(&check);

        let review = adw::PreferencesGroup::builder().title("Summary").build();
        let mut labels: Vec<&'static str> = vec!["Query"];
        labels.extend(self.chart_type.roles().iter().map(|role| role.label));
        labels.push("Combine rows");
        for label in labels {
            let value = gtk::Label::new(None);
            value.add_css_class("dim-label");
            value.set_ellipsize(gtk::pango::EllipsizeMode::End);
            value.set_xalign(1.0);
            let row = adw::ActionRow::builder().title(label).activatable(false).selectable(false).build();
            row.add_suffix(&value);
            review.add(&row);
            self.review.borrow_mut().push((label, value));
        }
        page.add(&review);
        page
    }

    /// Fills in the review and the check of the data from the draft.
    fn refresh_details(&self) {
        let draft = self.draft.borrow().clone();
        let result = chosen_result(&self.queries, &draft);
        let query_name = draft.query.and_then(|index| self.queries.get(index)).map(|query| query.name.as_str()).unwrap_or("");
        for (label, value_label) in self.review.borrow().iter() {
            let value = match *label {
                "Query" => query_name.to_string(),
                "Combine rows" => draft.summary.label().to_string(),
                other => {
                    let role = self.chart_type.roles().iter().find(|role| role.label == other);
                    role.and_then(|role| draft.column(role.id))
                        .zip(result)
                        .and_then(|(index, result)| result.columns.get(index))
                        .map_or_else(|| String::from("None"), |column| column.name.clone())
                }
            };
            value_label.set_text(&value);
        }
        let labels = if self.chart_type == ChartTypeV1::Pie { ROLE_LABELS } else { ROLE_CATEGORIES };
        match (result, draft.column(labels), draft.column(ROLE_VALUES)) {
            (Some(result), Some(categories), Some(values)) => {
                let (headline, warnings) = check_text(check_series(result, categories, values, draft.summary), draft.summary);
                self.check_row.set_title(&headline);
                self.check_row.set_subtitle(&gtk::glib::markup_escape_text(&warnings.join("\n")));
                self.check_row.set_subtitle_lines(0);
                self.check_icon.set_icon_name(Some(if warnings.is_empty() { "object-select-symbolic" } else { "dialog-warning-symbolic" }));
            }
            _ => {
                self.check_row.set_title("Nothing to draw yet");
                self.check_row.set_subtitle("");
                self.check_icon.set_icon_name(Some("dialog-warning-symbolic"));
            }
        }
    }

    /// Whether each step has what it needs, and so whether the step after it is open.
    fn completion(&self) -> [bool; 3] {
        let draft = self.draft.borrow();
        let source = source_is_complete(&self.queries, &draft);
        let data = source && data_is_complete(self.chart_type, &self.queries, &draft);
        [source, data, data]
    }

    /// Opens a step, if the steps before it are complete.
    fn go_to(self: &Rc<Self>, step: usize) {
        let completion = self.completion();
        let allowed = (0..step).all(|earlier| completion[earlier]);
        let step = if allowed { step.min(STEPS.len() - 1) } else { self.step.get() };
        self.step.set(step);
        if step == 2 {
            self.refresh_details();
        }
        self.stack.set_visible_child_name(STEPS[step].0);
        self.refresh();
    }

    /// Brings the tabs and the buttons in line with the draft.
    fn refresh(&self) {
        let completion = self.completion();
        let step = self.step.get();
        self.syncing.set(true);
        for (index, (name, _)) in STEPS.iter().enumerate() {
            if let Some(toggle) = self.tabs.toggle_by_name(name) {
                toggle.set_enabled(index == 0 || (0..index).all(|earlier| completion[earlier]));
            }
        }
        self.tabs.set_active_name(Some(STEPS[step].0));
        self.syncing.set(false);
        self.back.set_visible(step > 0);
        let last = step + 1 == STEPS.len();
        self.next.set_label(if !last {
            "Next"
        } else if self.editing {
            "Apply"
        } else {
            "Add Series"
        });
        self.next.set_sensitive(completion[step]);
        if step == 2 {
            self.refresh_details();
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

/// Makes the Escape key close the window.
fn install_escape_closes(window: &gtk::Window) {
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
            query("Sales by month", &[("Month", DataKind::Text), ("Sales", DataKind::Number), ("Costs", DataKind::Number)], &[&["Jan", "10", "4"], &["Feb", "12", "5"]]),
            AvailableQuery { name: "Not run".to_string(), uuid: Uuid::new_v4(), result: None, database_label: None },
        ]
    }

    fn fresh() -> Draft {
        Draft { query: None, columns: start_columns(ChartTypeV1::Line, None), summary: ChartSummaryV1::AsIs, name: "Series 1".to_string() }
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
                &[("Month", DataKind::Text), ("Region", DataKind::Text), ("Sales", DataKind::Number), ("Costs", DataKind::Number)],
                &[&["Jan", "North", "10", "4"], &["Jan", "South", "12", "5"], &["Feb", "North", "9", "3"], &["Feb", "South", "x", "2"]],
            ),
            query("Headcount", &[("Team", DataKind::Text), ("People", DataKind::Number)], &[&["A", "3"], &["B", "5"]]),
            AvailableQuery { name: "Quarterly forecast".to_string(), uuid: Uuid::new_v4(), result: None, database_label: Some("Finance DB".to_string()) },
        ]);
        let base = ChartSeriesV1 { id: "series-1".to_string(), name: "Series 1".to_string(), color: Some("#4c78a8".to_string()), ..Default::default() };
        show(None, ChartTypeV1::Line, queries, base, false, |_| {});
        let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
        let context = gtk::glib::MainContext::default();
        while std::time::Instant::now() < end {
            context.iteration(false);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn the_steps_open_one_after_another_as_their_choices_are_made() {
        let queries = queries();
        let mut draft = fresh();
        assert!(!source_is_complete(&queries, &draft), "no query chosen");
        draft.query = Some(1);
        assert!(!source_is_complete(&queries, &draft), "a query that has not run has no columns");
        draft.query = Some(0);
        assert!(source_is_complete(&queries, &draft));
        assert!(!data_is_complete(ChartTypeV1::Line, &queries, &draft), "no columns chosen yet");
        draft.columns = start_columns(ChartTypeV1::Line, queries[0].result.as_deref());
        assert!(data_is_complete(ChartTypeV1::Line, &queries, &draft), "the defaults are enough");
        draft.set_column(ROLE_VALUES, None);
        assert!(!data_is_complete(ChartTypeV1::Line, &queries, &draft), "the values are required");
    }

    #[test]
    fn a_text_column_cannot_be_the_values() {
        let queries = queries();
        let mut draft = fresh();
        draft.query = Some(0);
        draft.columns = start_columns(ChartTypeV1::Line, queries[0].result.as_deref());
        draft.set_column(ROLE_VALUES, Some(0));
        assert!(!data_is_complete(ChartTypeV1::Line, &queries, &draft));
    }

    #[test]
    fn a_new_series_starts_with_the_defaults_of_its_query() {
        let queries = queries();
        let columns = start_columns(ChartTypeV1::Line, queries[0].result.as_deref());
        assert_eq!(columns, [(ROLE_CATEGORIES, Some(0)), (ROLE_VALUES, Some(1)), (ROLE_SPLIT_BY, None)]);
        assert_eq!(start_columns(ChartTypeV1::Line, None), [(ROLE_CATEGORIES, None), (ROLE_VALUES, None), (ROLE_SPLIT_BY, None)]);
    }

    #[test]
    fn a_finished_draft_becomes_a_series_that_keeps_its_id_and_colour() {
        let queries = queries();
        let mut draft = fresh();
        draft.query = Some(0);
        draft.columns = start_columns(ChartTypeV1::Line, queries[0].result.as_deref());
        draft.summary = ChartSummaryV1::Sum;
        draft.name = "  Revenue ".to_string();
        let base = ChartSeriesV1 { id: "series-7".to_string(), name: "Series 7".to_string(), color: Some("#4c78a8".to_string()), ..Default::default() };
        let series = series_of(&queries, &draft, &base).expect("a complete draft makes a series");
        assert_eq!((series.id.as_str(), series.color.as_deref()), ("series-7", Some("#4c78a8")));
        assert_eq!(series.name, "Revenue", "the name is trimmed");
        assert_eq!(series.query_id, queries[0].uuid.to_string());
        assert_eq!(series.summary, ChartSummaryV1::Sum);
        assert_eq!(series.column(ROLE_VALUES), Some(&QueryColumnSourceV1::Field { source_id: None, name: "Sales".to_string() }));
        assert!(series.is_complete(ChartTypeV1::Line));
        draft.name = "   ".to_string();
        assert_eq!(series_of(&queries, &draft, &base).unwrap().name, "Series 7", "a blank name keeps the default");
        assert!(series_of(&queries, &Draft::default(), &base).is_none());
    }

    #[test]
    fn editing_starts_from_the_series_and_drops_what_is_gone() {
        let queries = queries();
        let mut draft = fresh();
        draft.query = Some(0);
        draft.columns = start_columns(ChartTypeV1::Line, queries[0].result.as_deref());
        let base = ChartSeriesV1 { id: "series-1".to_string(), name: "Series 1".to_string(), ..Default::default() };
        let mut series = series_of(&queries, &draft, &base).unwrap();
        series.summary = ChartSummaryV1::Average;
        let again = draft_of(ChartTypeV1::Line, &queries, &series);
        assert_eq!((again.query, again.column(ROLE_CATEGORIES), again.column(ROLE_VALUES)), (Some(0), Some(0), Some(1)));
        assert_eq!(again.summary, ChartSummaryV1::Average);
        // The query is gone: nothing is chosen, so the first step asks again.
        let none = draft_of(ChartTypeV1::Line, &[], &series);
        assert_eq!(none.query, None);
        assert_eq!(none.column(ROLE_VALUES), None);
    }

    #[test]
    fn a_series_is_described_by_where_its_data_comes_from() {
        let queries = queries();
        let mut series = ChartSeriesV1 { id: "s".to_string(), query_id: queries[0].uuid.to_string(), ..Default::default() };
        let field = |name: &str| Some(QueryColumnSourceV1::Field { source_id: None, name: name.to_string() });
        series.set_column(ROLE_CATEGORIES, field("Month"));
        series.set_column(ROLE_VALUES, field("Sales"));
        assert_eq!(describe_series(ChartTypeV1::Line, &queries, &series), "Sales by month · Month → Sales");
        series.summary = ChartSummaryV1::Sum;
        series.set_column(ROLE_SPLIT_BY, field("Region"));
        assert_eq!(describe_series(ChartTypeV1::Line, &queries, &series), "Sales by month · Month → Sales (Sum) by Region");
        series.query_id = Uuid::new_v4().to_string();
        assert!(describe_series(ChartTypeV1::Line, &queries, &series).starts_with("Query not found"));
    }

    #[test]
    fn the_check_says_what_will_be_drawn_and_warns_about_what_is_off() {
        let ok = DataCheck { rows: 12, points: 12, skipped: 0, repeated_categories: false };
        assert_eq!(check_text(ok, ChartSummaryV1::AsIs), (String::from("12 points from 12 rows"), vec![]));
        let one = DataCheck { rows: 1, points: 1, skipped: 1, repeated_categories: false };
        let (headline, warnings) = check_text(one, ChartSummaryV1::AsIs);
        assert_eq!(headline, "1 point from 1 row");
        assert_eq!(warnings, ["1 value is not a number and will be left out."]);
        let repeated = DataCheck { rows: 8, points: 8, skipped: 0, repeated_categories: true };
        assert_eq!(check_text(repeated, ChartSummaryV1::AsIs).1.len(), 1);
        assert!(check_text(repeated, ChartSummaryV1::Sum).1.is_empty(), "a summary answers the repeats");
        assert!(!check_text(DataCheck::default(), ChartSummaryV1::AsIs).1.is_empty(), "nothing to draw is warned about");
    }
}
