//! Chart widget inspector controls and edit helpers.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::state::{
    ChartComponentV1, ChartObjectV1, ChartSeriesV1, ChartTypeV1, EditHistory, PageFrameV1, PageObjectKindV1, PageObjectV1,
    SeriesLimitV1,
};
use crate::ui::workspace::page_layout::common::layout_adapter::AvailableQuery;
use crate::ui::workspace::page_layout::editor::EditorMode;
use super::{chart_entries_dialog, chart_series_dialog, chart_style_panel};
use crate::ui::blueprint::resettable_row::{ResettableDropDownRow, ResettableSwitchRow, ResettableTextRow, resettable_card_row};

use crate::ui::workspace::page_layout::editor::geometry_controls;
use crate::ui::workspace::page_layout::editor::inspector::{build_delete_object_button, pinned_footer};
use crate::ui::workspace::page_layout::editor::interaction::update_object_frame_from_inspector;
use crate::ui::workspace::page_layout::editor::panel_rows::{append_footer, card_column, panel_title};
use crate::ui::workspace::page_layout::editor::widget_tree::expand_on_next_build;
use crate::ui::workspace::page_layout::editor::selection::SelectionState;
use crate::ui::workspace::page_layout::editor::{
    EditorViewportState, MIN_OBJECT_SIZE_PT, PageEditorEdit, record_page_editor_edit,
};

/// The label of the row that asks for no chart type.
const NO_CHART_TYPE: &str = "Choose a chart type";

/// Something told when a chart's style is edited without the panel being built again.
type StyleWatcher = Rc<dyn Fn(&ChartObjectV1)>;
type StyleWatchers = Rc<RefCell<Vec<StyleWatcher>>>;

/// Builds the inspector controls for a chart page object.
///
/// `component` is the part of the chart selected in the page components list, if one is; the
/// panel then belongs to that part and not to the whole chart.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_chart_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    chart: ChartObjectV1,
    component: Option<ChartComponentV1>,
    series_id: Option<String>,
    entry: Option<(String, String)>,
    group: Option<crate::ui::workspace::page_layout::editor::widget_tree::ChartGroupV1>,
    canvas: gtk::DrawingArea,
) {
    let mode = state.borrow().mode;
    let can_add = mode == EditorMode::Report;
    let context = SeriesContext {
        mode,
        objects: objects.clone(),
        history: history.clone(),
        history_changed: history_changed.clone(),
        objects_changed: objects_changed.clone(),
        object_id: object_id.clone(),
        canvas: canvas.clone(),
        host: host.clone(),
        can_add,
        style_watchers: Rc::new(RefCell::new(Vec::new())),
    };
    if let Some(component) = component {
        host.append(&component_panel(component, &chart, &context));
        return;
    }
    if let Some(group) = group {
        host.append(&group_panel(group, &chart, &context));
        return;
    }
    if let Some((series_id, key)) = entry
        && let Some(series) = chart.series.iter().find(|series| series.id == series_id)
    {
        host.append(&entry_panel(&chart, series, &key, &context));
        return;
    }
    if let Some(series) = series_id.and_then(|id| chart.series.iter().find(|series| series.id == id)) {
        host.append(&series_panel(&chart, series, &context));
        return;
    }
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = card_column();
    scroller.set_child(Some(&root));
    root.append(&panel_title("Chart"));

    root.append(&chart_type_group(
        &chart,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
    ));
    if let Some(series) = series_group(&chart, &context) {
        root.append(&series);
    }
    for group in appearance_groups(&chart, &context) {
        root.append(&group);
    }
    root.append(&reset_style_button(
        &chart,
        &context,
        "Takes every setting off the whole chart: the look, the title and axis text, and the colours and lines of every series. What is drawn stays",
        |chart| chart.reset_all_style(),
    ));

    let geometry_object_id = object_id.clone();
    let geometry_objects = objects.clone();
    let geometry_history = history.clone();
    let geometry_history_changed = history_changed.clone();
    let geometry_objects_changed = objects_changed.clone();
    let geometry_canvas = canvas.clone();
    root.append(&geometry_controls::build(&object_frame, MIN_OBJECT_SIZE_PT, move |frame| {
        update_object_frame_from_inspector(
            &geometry_objects,
            &geometry_history,
            &geometry_history_changed,
            &geometry_objects_changed,
            &geometry_object_id,
            frame,
        );
        geometry_canvas.queue_draw();
    }));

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

/// Builds the drop-down that chooses the chart type. Choosing one rebuilds the series controls and
/// the page components list, since both depend on the type.
fn chart_type_group(
    chart: &ChartObjectV1,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
) -> adw::PreferencesGroup {
    let mut names = vec![NO_CHART_TYPE];
    names.extend(ChartTypeV1::all().iter().map(|chart_type| chart_type.label()));
    let selected = chart
        .chart_type
        .and_then(|chart_type| ChartTypeV1::all().iter().position(|known| *known == chart_type))
        .map_or(0, |index| index + 1);
    let row = ResettableDropDownRow::new("Chart type", &names, selected as u32);
    row.connect_selected_changed(move |index| {
        let chosen = (index as usize).checked_sub(1).and_then(|index| ChartTypeV1::all().get(index).copied());
        update_chart_object(&objects, &history, &history_changed, &objects_changed, &object_id, |chart| {
            chart.set_chart_type(chosen);
        });
        if chosen.is_some() {
            expand_on_next_build(&object_id);
        }
        canvas.queue_draw();
        // The panel and the list are rebuilt once this handler has finished with the row.
        gtk::glib::idle_add_local_once(|| {
            crate::ui::workspace::page_layout::editor::request_sidebar_refresh();
        });
    });
    let group = adw::PreferencesGroup::new();
    group.add(&resettable_card_row(&row));
    group
}

/// Builds the groups for how the chart looks as a whole: its theme and padding, the colour behind
/// it, and a border around its frame.
fn appearance_groups(chart: &ChartObjectV1, context: &SeriesContext) -> Vec<adw::PreferencesGroup> {
    let on_change: chart_style_panel::OnStyleChange = {
        let context = context.clone();
        Rc::new(move |id, value| context.edit_style(|chart| crate::chart_style::set_explicit(&mut chart.style, id, value)))
    };
    let stack = single_stack(chart, context, "Chart");
    let mut groups = chart_style_panel::build_chart_groups(&chart.style, on_change, &chart_style_panel::Look::of(chart), Some(&stack));

    let background = adw::PreferencesGroup::builder().title("Background").build();
    let color = crate::ui::blueprint::color_setting_row::AkhColorSettingRow::configured(
        "Background colour",
        true,
        true,
        chart.background_color.as_deref(),
    );
    color.set_default_hex(Some(&chart_style_panel::Look::of(chart).background()));
    {
        let context = context.clone();
        color.connect_hex_changed(move |hex| context.edit_style(|chart| chart.background_color = hex.clone()));
    }
    background.add(&crate::ui::workspace::page_layout::editor::panel_rows::card_row(&color));
    groups.push(background);

    let context = context.clone();
    groups.push(crate::ui::workspace::page_layout::editor::panel_rows::border_group(chart.border.as_ref(), move |edit| {
        context.edit_style(|chart| {
            chart.border = edit.map(|(color, width)| {
                let mut border = chart.border.take().unwrap_or_default();
                border.color = color;
                border.width = crate::state::LengthV1::points(width);
                border
            });
        });
    }));
    groups
}

/// What the series controls need to change the chart.
#[derive(Clone)]
struct SeriesContext {
    /// Which kind of editor the chart is in, which decides the queries its series can read.
    mode: EditorMode,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    /// The panel the controls are in, to find the window to open dialogs over.
    host: gtk::Box,
    /// Whether series can be added: a template has no queries to read.
    can_add: bool,
    /// What the panel wants told when the chart's style is edited without the panel being built
    /// again, such as the Reset style button, which is only there to press when it would change
    /// something.
    style_watchers: StyleWatchers,
}

impl SeriesContext {
    /// The queries a series of this chart can read, as they are now: the report's, or none in a
    /// template. They are looked up each time, not kept from when the editor opened, so the dialog
    /// and the canvas always work from the same results.
    fn queries(&self) -> Rc<Vec<AvailableQuery>> {
        crate::ui::workspace::page_layout::editor::queries_for_mode(self.mode)
    }

    /// Changes the chart, then rebuilds the panel and the page components list.
    fn change(&self, update: impl FnOnce(&mut ChartObjectV1)) {
        update_chart_object(&self.objects, &self.history, &self.history_changed, &self.objects_changed, &self.object_id, update);
        self.canvas.queue_draw();
        gtk::glib::idle_add_local_once(|| {
            crate::ui::workspace::page_layout::editor::request_sidebar_refresh();
        });
    }

    /// Opens the dialog for a series: a new one when `existing` is `None`.
    fn open_dialog(&self, chart: &ChartObjectV1, existing: Option<ChartSeriesV1>) {
        let Some(chart_type) = chart.chart_type else {
            return;
        };
        let editing = existing.is_some();
        let base = existing.unwrap_or_else(|| ChartSeriesV1 {
            id: chart.next_series_id(),
            ..Default::default()
        });
        let parent = self.host.root().and_then(|root| root.downcast::<gtk::Window>().ok());
        let context = self.clone();
        chart_series_dialog::show(parent.as_ref(), chart_type, self.queries(), base, editing, move |series| {
            context.change(|chart| match chart.series.iter_mut().find(|known| known.id == series.id) {
                Some(known) => *known = series,
                None => chart.series.push(series),
            });
        });
    }

    /// Changes the chart's own settings, such as a text on an axis, and redraws. The panel is left
    /// as it is, so a text can be typed without the field being rebuilt under the cursor.
    fn edit_style(&self, update: impl FnOnce(&mut ChartObjectV1)) {
        update_chart_object(&self.objects, &self.history, &self.history_changed, &self.objects_changed, &self.object_id, update);
        self.canvas.queue_draw();
        // Tell what is watching the chart, with the chart as it is now.
        let chart = self.objects.borrow().iter().find(|object| object.id == self.object_id).and_then(|object| match &object.kind {
            PageObjectKindV1::Chart(chart) => Some(chart.clone()),
            _ => None,
        });
        if let Some(chart) = chart {
            let watchers: Vec<StyleWatcher> = self.style_watchers.borrow().clone();
            for watcher in watchers {
                watcher(&chart);
            }
        }
    }

    /// Removes a series.
    fn remove(&self, id: String) {
        self.change(|chart| chart.series.retain(|series| series.id != id));
    }
}

/// Builds the section for the chart's series, which depends on the chart type: a list with an add
/// button when the chart takes many, a single row when it takes one. Nothing is shown until a type
/// is chosen.
fn series_group(chart: &ChartObjectV1, context: &SeriesContext) -> Option<adw::PreferencesGroup> {
    let chart_type = chart.chart_type?;
    let queries = context.queries();
    let group = adw::PreferencesGroup::builder().title(chart_type.series_group_label()).build();
    let add_tooltip = if context.can_add { None } else { Some("A template has no queries to chart") };
    match chart_type.series_limit() {
        SeriesLimitV1::Many => {
            // A small flat button that sits in the header like a link, not a primary action.
            let add = gtk::Button::new();
            add.set_child(Some(&adw::ButtonContent::builder().icon_name("list-add-symbolic").label("Add").build()));
            add.add_css_class("flat");
            add.set_valign(gtk::Align::Center);
            add.set_sensitive(context.can_add && chart.can_add_series());
            add.set_tooltip_text(Some(add_tooltip.unwrap_or("Add a series")));
            let (add_context, add_chart) = (context.clone(), chart.clone());
            add.connect_clicked(move |_| add_context.open_dialog(&add_chart, None));
            group.set_header_suffix(Some(&add));
            group.add(&series_list(chart, chart_type, &queries, context));
        }
        SeriesLimitV1::One => match chart.series.first() {
            None => {
                let row = empty_row("No series configured");
                let configure = gtk::Button::from_icon_name("emblem-system-symbolic");
                configure.add_css_class("flat");
                configure.set_valign(gtk::Align::Center);
                configure.set_sensitive(context.can_add);
                configure.set_tooltip_text(Some(add_tooltip.unwrap_or("Configure the series")));
                let (add_context, add_chart) = (context.clone(), chart.clone());
                configure.connect_clicked(move |_| add_context.open_dialog(&add_chart, None));
                row.add_suffix(&configure);
                group.add(&row);
            }
            Some(series) => group.add(&series_row(chart, chart_type, &queries, series, context)),
        },
    }
    Some(group)
}

/// How many rows of series the list is tall enough for even when it holds fewer.
const MIN_SERIES_ROWS: i32 = 4;
/// How many rows of series the list shows before it scrolls.
const MAX_SERIES_ROWS: i32 = 10;
/// How tall a row of a series is, with its one line of text, in pixels.
const SERIES_ROW_HEIGHT: i32 = 50;

/// Builds the list of a chart's series as a card like the ones around it. It is tall enough for four
/// rows even when it holds fewer, as a sign that more belong in it, grows with the series, and
/// scrolls after ten.
fn series_list(chart: &ChartObjectV1, chart_type: ChartTypeV1, queries: &[AvailableQuery], context: &SeriesContext) -> gtk::Widget {
    if chart.series.is_empty() {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        card.add_css_class("card");
        card.set_size_request(-1, MIN_SERIES_ROWS * SERIES_ROW_HEIGHT);
        card.set_valign(gtk::Align::Fill);
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 6);
        inner.set_vexpand(true);
        inner.set_valign(gtk::Align::Center);
        let icon = gtk::Image::from_icon_name("view-list-symbolic");
        icon.set_pixel_size(32);
        icon.add_css_class("dim-label");
        let title = gtk::Label::new(Some("No series yet"));
        title.add_css_class("dim-label");
        let hint = gtk::Label::new(Some(if context.can_add { "Add a series to draw data from a query." } else { "A template has no queries to chart." }));
        hint.add_css_class("dim-label");
        hint.add_css_class("caption");
        inner.append(&icon);
        inner.append(&title);
        inner.append(&hint);
        card.append(&inner);
        return card.upcast();
    }
    // The card is the scroller, not the list: a boxed list inside a scroller is clipped square and
    // loses its shadow. Rows are told apart by separators instead of the boxed list's borders.
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.set_header_func(|row, before| {
        row.set_header(before.map(|_| gtk::Separator::new(gtk::Orientation::Horizontal)).as_ref());
    });
    for series in &chart.series {
        list.append(&series_row(chart, chart_type, queries, series, context));
    }
    let scroller = gtk::ScrolledWindow::new();
    scroller.add_css_class("card");
    scroller.set_overflow(gtk::Overflow::Hidden);
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_propagate_natural_height(true);
    scroller.set_min_content_height(MIN_SERIES_ROWS * SERIES_ROW_HEIGHT);
    scroller.set_max_content_height(MAX_SERIES_ROWS * SERIES_ROW_HEIGHT);
    scroller.set_child(Some(&list));
    scroller.upcast()
}

/// Builds the row that stands in for a series that is not there.
fn empty_row(title: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(gtk::glib::markup_escape_text(title)).activatable(false).selectable(false).build();
    row.add_css_class("dim-label");
    row
}

/// Builds one row of the series section: the name, cut short with an ellipsis when it is long,
/// with buttons to edit and remove it. What the series draws is in the tooltip.
fn series_row(
    chart: &ChartObjectV1,
    chart_type: ChartTypeV1,
    queries: &[AvailableQuery],
    series: &ChartSeriesV1,
    context: &SeriesContext,
) -> adw::ActionRow {
    // A hidden series keeps its place in the list, with its name faded, so it is plain what is left out.
    let name = gtk::glib::markup_escape_text(&crate::chart_data::series_title(series));
    let title = if series.hidden { format!("<span alpha=\"50%\">{name}</span>") } else { name.to_string() };
    let row = adw::ActionRow::builder().title(title).activatable(false).selectable(false).build();
    row.set_title_lines(1);
    let visible = gtk::Button::from_icon_name(if series.hidden { "view-conceal-symbolic" } else { "view-reveal-symbolic" });
    visible.add_css_class("flat");
    visible.set_valign(gtk::Align::Center);
    visible.set_tooltip_text(Some(if series.hidden { "Show the series in the chart" } else { "Hide the series from the chart" }));
    let (visible_context, visible_id, now_hidden) = (context.clone(), series.id.clone(), series.hidden);
    visible.connect_clicked(move |_| {
        visible_context.change(|chart| {
            if let Some(series) = chart.series.iter_mut().find(|series| series.id == visible_id) {
                series.hidden = !now_hidden;
            }
        });
    });
    row.add_prefix(&visible);
    row.set_tooltip_text(Some(&chart_series_dialog::describe_series(chart_type, queries, series)));
    let edit = gtk::Button::from_icon_name("document-edit-symbolic");
    edit.add_css_class("flat");
    edit.set_valign(gtk::Align::Center);
    edit.set_tooltip_text(Some("Edit the series"));
    let (edit_context, edit_chart, edit_series) = (context.clone(), chart.clone(), series.clone());
    edit.connect_clicked(move |_| edit_context.open_dialog(&edit_chart, Some(edit_series.clone())));
    let remove = gtk::Button::from_icon_name("user-trash-symbolic");
    remove.add_css_class("flat");
    remove.set_valign(gtk::Align::Center);
    remove.set_tooltip_text(Some("Remove the series"));
    let (remove_context, id) = (context.clone(), series.id.clone());
    remove.connect_clicked(move |_| remove_context.remove(id.clone()));
    // What is wrong with the series, said here and on the canvas for the person editing; a page that
    // is viewed or printed says nothing of it.
    let lookup = |key: &str| queries.iter().find(|query| query.uuid.to_string() == key).and_then(|query| query.result.as_deref());
    if let Some(problem) = (!series.hidden).then(|| crate::chart_data::series_problem(series, chart_type, &lookup)).flatten() {
        let warning = gtk::Image::from_icon_name("dialog-warning-symbolic");
        warning.set_tooltip_text(Some(&problem));
        warning.add_css_class("warning");
        row.add_suffix(&warning);
    }
    row.add_suffix(&edit);
    row.add_suffix(&remove);
    row
}

impl SeriesContext {
    /// Returns the colour each entry of the chart is drawn in now, from the query results as they are.
    fn drawn_colors(&self, chart: &ChartObjectV1) -> std::collections::HashMap<(String, String), String> {
        let queries = self.queries();
        // Nothing is hidden for this, so what is hidden still has the colour it will come back in.
        let mut shown = chart.clone();
        for series in &mut shown.series {
            series.hidden = false;
            series.entries.values_mut().for_each(|entry| entry.hidden = false);
        }
        let chart = &shown;
        crate::chart_data::entry_colors(chart, &|key| {
            queries.iter().find(|query| query.uuid.to_string() == key).and_then(|query| query.result.as_deref())
        })
    }

    /// Opens the list of every entry of a series over the window `from` is in.
    fn show_entries(&self, chart: &ChartObjectV1, series_id: &str, from: &impl IsA<gtk::Widget>) {
        let (Some(chart_type), Some(series)) = (chart.chart_type, chart.series.iter().find(|series| series.id == series_id)) else {
            return;
        };
        let queries = self.queries();
        let result = series.query_uuid().and_then(|uuid| queries.iter().find(|query| query.uuid == uuid)).and_then(|query| query.result.clone());
        let items = chart_entries_dialog::items_of(series, chart_type, result.as_deref());
        let parent = from.root().and_then(|root| root.downcast::<gtk::Window>().ok());
        let (context, series_id) = (self.clone(), series_id.to_string());
        chart_entries_dialog::present(
            parent.as_ref(),
            &crate::chart_data::series_title(series),
            items,
            Rc::new(move |key| {
                let id = series_id.clone();
                context.change(move |chart| {
                    if let Some(series) = chart.series.iter_mut().find(|series| series.id == id) {
                        series.entries.remove(&key);
                    }
                });
            }),
        );
    }

    /// Changes one entry of a series, adding it when it is new and taking it out again when it ends
    /// up saying nothing.
    fn edit_entry(&self, series_id: &str, key: &str, update: impl FnOnce(&mut crate::state::ChartEntryV1)) {
        self.edit_style(|chart| {
            if let Some(series) = chart.series.iter_mut().find(|series| series.id == series_id) {
                let mut entry = series.entries.remove(key).unwrap_or_default();
                update(&mut entry);
                if !entry.is_empty() {
                    series.entries.insert(key.to_string(), entry);
                }
            }
        });
    }
}

/// Builds the row that sets the colour of an entry. An entry without a colour takes a free one, so
/// that colour is shown, and the button gives it back.
fn entry_color_row(chart: &ChartObjectV1, series: &ChartSeriesV1, key: &str, context: &SeriesContext) -> adw::PreferencesRow {
    let own = series.entries.get(key).and_then(|entry| entry.color.clone());
    // What the entry would be drawn in with no colour of its own.
    let automatic = {
        let mut without = chart.clone();
        if let Some(entry) = without.series.iter_mut().find(|known| known.id == series.id)
            && let Some(entry) = entry.entries.get_mut(key)
        {
            entry.color = None;
        }
        context.drawn_colors(&without).get(&(series.id.clone(), key.to_string())).cloned()
    };
    let noun = chart.chart_type.unwrap_or(ChartTypeV1::Line).entry_noun().0;
    let title = format!("{}{} colour", noun[..1].to_uppercase(), &noun[1..]);
    let row = crate::ui::blueprint::color_setting_row::AkhColorSettingRow::configured(&title, false, true, own.as_deref());
    row.set_default_hex(automatic.as_deref());
    let (context, series_id, key) = (context.clone(), series.id.clone(), key.to_string());
    row.connect_hex_changed(move |hex| context.edit_entry(&series_id, &key, |entry| entry.color = hex));
    crate::ui::workspace::page_layout::editor::panel_rows::card_row(&row)
}

/// Builds the switch that shows or hides something in the chart. `changed` is told the new state.
fn visibility_group(shown: bool, what: &str, changed: impl Fn(bool) + 'static) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::new();
    let row = ResettableSwitchRow::new("Show in the chart", shown);
    row.set_subtitle(&format!("Turn off to leave {what} out without deleting it"));
    row.set_subtitle_wrap(true);
    row.connect_toggled(changed);
    group.add(&resettable_card_row(&row));
    group
}

/// Builds the button at the foot of a panel that takes the styling off what the panel is for and
/// everything under it. It is only there to press when it would change something, and the change can
/// be undone like any other.
fn reset_style_button(chart: &ChartObjectV1, context: &SeriesContext, tooltip: &str, reset: impl Fn(&mut ChartObjectV1) + Clone + 'static) -> gtk::Button {
    let mut after = chart.clone();
    reset(&mut after);
    let button = gtk::Button::with_label("Reset style");
    button.add_css_class("pill");
    button.set_halign(gtk::Align::Center);
    button.set_margin_top(6);
    button.set_margin_bottom(12);
    button.set_sensitive(after != *chart);
    button.set_tooltip_text(Some(tooltip));
    // Settings are edited without the panel being built again, so the button follows the edits.
    let (weak, check) = (button.downgrade(), reset.clone());
    context.style_watchers.borrow_mut().push(Rc::new(move |chart| {
        if let Some(button) = weak.upgrade() {
            let mut after = chart.clone();
            check(&mut after);
            button.set_sensitive(after != *chart);
        }
    }));
    let context = context.clone();
    button.connect_clicked(move |_| {
        let reset = reset.clone();
        context.change(move |chart| reset(chart));
    });
    button
}

/// Builds a group with one text row, for what the legend calls a series or an entry. `changed` is
/// told the text as it is typed, so it should redraw without rebuilding the panel.
fn label_group(title: &str, row_title: &str, description: &str, text: &str, changed: impl Fn(String) + 'static) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title(title).description(description).build();
    let row = ResettableTextRow::new(row_title, false);
    row.set_text(text);
    row.connect_text_changed(move |text| changed(text.to_string()));
    group.add(&resettable_card_row(&row));
    group
}

/// Builds the scrolling column that a series' or an entry's panel is made in, with its title.
fn line_panel_shell(title: &str) -> (gtk::Box, gtk::Box) {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.set_vexpand(true);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = card_column();
    scroller.set_child(Some(&root));
    root.append(&panel_title(title));
    panel.append(&scroller);
    (panel, root)
}

/// Builds the group that says how many of a series' entries are drawn, and which ones, and for a
/// chart of rounded slices in what order. What it says follows the type of the chart: lines are ranked
/// by the values they reach, and slices go by their size.
fn entries_group(chart: &ChartObjectV1, series: &ChartSeriesV1, context: &SeriesContext) -> adw::PreferencesGroup {
    use crate::state::{ChartFamilyV1, ChartRankV1, ChartSliceOrderV1};
    use crate::ui::workspace::page_layout::editor::panel_rows::{choice_row, spin_row};
    let round = chart.chart_type.is_some_and(|chart_type| chart_type.family() == ChartFamilyV1::Round);
    let (title, description, limit_title, limit_hint) = if round {
        ("Slices", "Draw only the biggest slices; the others are left out as if they were not in the data", "Show only the biggest", "0 shows every slice")
    } else {
        ("Entries", "Draw only the best entries; the others are left out as if they were not in the data", "Show only the top", "0 shows every entry")
    };
    let group = adw::PreferencesGroup::builder().title(title).description(description).build();
    // The sets of points of a scatter chart are not ranked: there is no one number to rank them by.
    if chart.chart_type == Some(ChartTypeV1::Scatter) {
        group.set_title("Sets of points");
        group.set_description(Some("What the group-by made, in the order of its values"));
        let all = adw::ActionRow::builder().title("Show all entries").subtitle("See every one, and delete the saved settings of ones whose value has gone from the data").activatable(true).build();
        all.set_subtitle_lines(3);
        all.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
        let (all_context, all_chart, all_id) = (context.clone(), chart.clone(), series.id.clone());
        all.connect_activated(move |row| all_context.show_entries(&all_chart, &all_id, row));
        group.add(&all);
        return group;
    }
    let count = spin_row(limit_title, series.entry_limit as f64, 0.0, 500.0, 1.0, 0);
    count.set_subtitle(limit_hint);
    let (count_context, count_id) = (context.clone(), series.id.clone());
    count.connect_value_notify(move |row| {
        let limit = row.value() as usize;
        count_context.change(|chart| {
            if let Some(series) = chart.series.iter_mut().find(|series| series.id == count_id) {
                series.entry_limit = limit;
            }
        });
    });
    group.add(&count);
    if round {
        let labels: Vec<&str> = ChartSliceOrderV1::ALL.iter().map(|order| order.label()).collect();
        let selected = ChartSliceOrderV1::ALL.iter().position(|order| *order == series.slice_order).unwrap_or(0) as u32;
        let order = choice_row("Order", &labels, selected);
        let (order_context, order_id) = (context.clone(), series.id.clone());
        order.connect_selected_notify(move |row| {
            let chosen = ChartSliceOrderV1::ALL.get(row.selected() as usize).copied().unwrap_or_default();
            order_context.change(|chart| {
                if let Some(series) = chart.series.iter_mut().find(|series| series.id == order_id) {
                    series.slice_order = chosen;
                }
            });
        });
        group.add(&order);
    } else {
        let labels: Vec<&str> = ChartRankV1::ALL.iter().map(|rank| rank.label()).collect();
        let selected = ChartRankV1::ALL.iter().position(|rank| *rank == series.rank_by).unwrap_or(0) as u32;
        let rank = choice_row("Rank by", &labels, selected);
        rank.set_sensitive(series.entry_limit > 0);
        let (rank_context, rank_id) = (context.clone(), series.id.clone());
        rank.connect_selected_notify(move |row| {
            let chosen = ChartRankV1::ALL.get(row.selected() as usize).copied().unwrap_or_default();
            rank_context.change(|chart| {
                if let Some(series) = chart.series.iter_mut().find(|series| series.id == rank_id) {
                    series.rank_by = chosen;
                }
            });
        });
        group.add(&rank);
    }
    let all = adw::ActionRow::builder()
        .title(if round { "Show all slices" } else { "Show all entries" })
        .subtitle("See every one, and delete the saved settings of ones whose value has gone from the data")
        .activatable(true)
        .build();
    all.set_subtitle_lines(3);
    all.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    let (all_context, all_chart, all_id) = (context.clone(), chart.clone(), series.id.clone());
    all.connect_activated(move |row| all_context.show_entries(&all_chart, &all_id, row));
    group.add(&all);
    group
}

/// Builds the panel of one series: how its lines are drawn, over the chart's defaults for series.
/// A series without a group makes one entry, so its colour is here. For one with a group the
/// colours are in the panels of its entries, and a button keeps the ones in use.
fn series_panel(chart: &ChartObjectV1, series: &ChartSeriesV1, context: &SeriesContext) -> gtk::Box {
    let look = chart_style_panel::Look::of(chart);
    let shown = crate::chart_style::series_style_over(&chart.series_style, &series.style);
    let (panel, root) = line_panel_shell(&crate::chart_data::series_title(series));
    let chart_type = chart.chart_type.unwrap_or(ChartTypeV1::Line);
    let grouped = series.has_entry_rows(chart_type);
    let (shown_context, shown_id) = (context.clone(), series.id.clone());
    root.append(&visibility_group(!series.hidden, "the series", move |shown| {
        shown_context.change(|chart| {
            if let Some(series) = chart.series.iter_mut().find(|series| series.id == shown_id) {
                series.hidden = !shown;
            }
        });
    }));
    let name_context = context.clone();
    let series_id = series.id.clone();
    root.append(&label_group(
        "Name",
        "Name (optional)",
        match (chart_type.family(), grouped) {
            (crate::state::ChartFamilyV1::Round, _) => "What the ring is called in the list",
            _ if chart_type == ChartTypeV1::Waterfall => "What the series is called in the list",
            (_, true) => "Starts the label of each entry when the chart has several series",
            (_, false) => "What the legend calls the series",
        },
        &series.name,
        move |text| {
            name_context.edit_style(|chart| {
                if let Some(series) = chart.series.iter_mut().find(|series| series.id == series_id) {
                    series.name = text;
                }
            });
        },
    ));
    if chart_type == ChartTypeV1::Waterfall {
        // The bars of a waterfall are coloured by whether they rise, fall or total, which is set for the
        // chart in its Bars part, so a series has no colour of its own.
    } else if !grouped {
        let color_group = adw::PreferencesGroup::builder().title("Colour").build();
        color_group.add(&entry_color_row(chart, series, "", context));
        root.append(&color_group);
    } else {
        let colors = adw::PreferencesGroup::builder().title("Colours").build();
        let row = adw::ActionRow::builder()
            .title("Keep the current colours")
            .subtitle("Gives each entry now in the data the colour it has, so the colours stay put when values come and go")
            .activatable(false)
            .build();
        row.set_subtitle_lines(3);
        let pin = gtk::Button::with_label("Keep");
        pin.set_valign(gtk::Align::Center);
        let (pin_context, pin_chart, series_id) = (context.clone(), chart.clone(), series.id.clone());
        pin.connect_clicked(move |_| {
            let drawn = pin_context.drawn_colors(&pin_chart);
            pin_context.change(|chart| {
                if let Some(series) = chart.series.iter_mut().find(|series| series.id == series_id) {
                    for ((id, key), color) in &drawn {
                        if *id == series_id {
                            series.entries.entry(key.clone()).or_default().color.get_or_insert_with(|| color.clone());
                        }
                    }
                }
            });
        });
        row.add_suffix(&pin);
        colors.add(&row);
        root.append(&colors);
        root.append(&entries_group(chart, series, context));
    }
    let on_change: chart_style_panel::OnStyleChange = {
        let (context, id) = (context.clone(), series.id.clone());
        Rc::new(move |option, value| {
            context.edit_style(|chart| {
                if let Some(series) = chart.series.iter_mut().find(|series| series.id == id) {
                    crate::chart_style::set_series_override(&mut series.style, option, value);
                }
            })
        })
    };
    let stack = chart_style_panel::Stack::layers(
        vec![(chart_type.series_group_label().to_string(), all_series_values(chart)), (crate::chart_data::series_title(series), series.style.clone())],
        1,
        if grouped { vec!["its entries".to_string()] } else { Vec::new() },
        {
            let (context, id) = (context.clone(), series.id.clone());
            Rc::new(move |option| {
                context.change(|chart| {
                    if let Some(series) = chart.series.iter_mut().find(|series| series.id == id) {
                        crate::chart_style::set_series_override(&mut series.style, option, None);
                    }
                })
            })
        },
    );
    for group in chart_style_panel::collapsible(chart_style_panel::build_series_groups(&shown, on_change, &look, Some(&stack))) {
        root.append(&group);
    }
    let id = series.id.clone();
    root.append(&reset_style_button(chart, context, "Takes the colours and line settings off this series and all its entries", move |chart| chart.reset_series_style(&id)));
    panel
}

/// Builds the panel of one entry of a series: its colour, and how its line is drawn where that
/// differs from the series, which in turn differs from the chart's defaults for series.
fn entry_panel(chart: &ChartObjectV1, series: &ChartSeriesV1, key: &str, context: &SeriesContext) -> gtk::Box {
    let look = chart_style_panel::Look::of(chart);
    let inherited = crate::chart_style::series_style_over(&chart.series_style, &series.style);
    let own = series.entries.get(key).map(|entry| entry.style.clone()).unwrap_or_default();
    let shown = crate::chart_style::series_style_over(&inherited, &own);
    let (panel, root) = line_panel_shell(&crate::chart_data::entry_title(series, key));
    let (shown_context, shown_id, shown_key) = (context.clone(), series.id.clone(), key.to_string());
    let hidden = series.entries.get(key).is_some_and(|entry| entry.hidden);
    root.append(&visibility_group(!hidden, "the entry", move |shown| {
        // Rebuilds the panel and the tree, which strikes the row through.
        let (id, key) = (shown_id.clone(), shown_key.clone());
        shown_context.change(|chart| {
            if let Some(series) = chart.series.iter_mut().find(|series| series.id == id) {
                let mut entry = series.entries.remove(&key).unwrap_or_default();
                entry.hidden = !shown;
                if !entry.is_empty() {
                    series.entries.insert(key, entry);
                }
            }
        });
    }));
    let current = series.entries.get(key).map(|entry| entry.name.clone()).unwrap_or_default();
    let label_context = context.clone();
    let (series_id, entry_key) = (series.id.clone(), key.to_string());
    root.append(&label_group("Legend", "Label (optional)", "What the legend calls the entry instead of its group values", &current, move |text| {
        label_context.edit_entry(&series_id, &entry_key, |entry| entry.name = text);
    }));
    let color_group = adw::PreferencesGroup::builder().title("Colour").build();
    color_group.add(&entry_color_row(chart, series, key, context));
    root.append(&color_group);
    let on_change: chart_style_panel::OnStyleChange = {
        let (context, series_id, key) = (context.clone(), series.id.clone(), key.to_string());
        Rc::new(move |option, value| {
            context.edit_entry(&series_id, &key, |entry| {
                crate::chart_style::set_series_override(&mut entry.style, option, value);
            })
        })
    };
    let chart_type = chart.chart_type.unwrap_or(ChartTypeV1::Line);
    let stack = chart_style_panel::Stack::layers(
        vec![
            (chart_type.series_group_label().to_string(), all_series_values(chart)),
            (crate::chart_data::series_title(series), series.style.clone()),
            (crate::chart_data::entry_title(series, key), own.clone()),
        ],
        2,
        Vec::new(),
        {
            let (context, series_id, key) = (context.clone(), series.id.clone(), key.to_string());
            Rc::new(move |option| {
                context.change(|chart| {
                    if let Some(series) = chart.series.iter_mut().find(|series| series.id == series_id)
                        && let Some(entry) = series.entries.get_mut(&key)
                    {
                        crate::chart_style::set_series_override(&mut entry.style, option, None);
                    }
                })
            })
        },
    );
    for group in chart_style_panel::collapsible(chart_style_panel::build_series_groups(&shown, on_change, &look, Some(&stack))) {
        root.append(&group);
    }
    let (id, entry_key) = (series.id.clone(), key.to_string());
    root.append(&reset_style_button(chart, context, "Takes the colour and line settings off this entry", move |chart| chart.reset_entry_style(&id, &entry_key)));
    panel
}

/// Builds the panel of a group of rows: the settings that apply to everything under it. Choosing
/// one changes it for all of them.
fn group_panel(
    group: crate::ui::workspace::page_layout::editor::widget_tree::ChartGroupV1,
    chart: &ChartObjectV1,
    context: &SeriesContext,
) -> gtk::Box {
    use crate::ui::workspace::page_layout::editor::widget_tree::ChartGroupV1;
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.set_vexpand(true);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = card_column();
    scroller.set_child(Some(&root));
    root.append(&panel_title(group.label_for(chart.chart_type.unwrap_or(ChartTypeV1::Line))));
    let groups = match group {
        ChartGroupV1::Axes => {
            use crate::chart_style::{AxisLevel, axis_key, set_explicit};
            // What the axes have together is saved on its own, and each axis takes it unless it has a value of its own.
            let on_change: chart_style_panel::OnStyleChange = {
                let context = context.clone();
                Rc::new(move |id, value| context.edit_style(|chart| set_explicit(&mut chart.style, &axis_key(AxisLevel::Axes, id), value)))
            };
            let stack = chart_style_panel::Stack::axis(&chart.style, AxisLevel::Axes, axes_children(chart), {
                let context = context.clone();
                Rc::new(move |id| context.change(|chart| set_explicit(&mut chart.style, &axis_key(AxisLevel::Axes, id), None)))
            });
            chart_style_panel::build_axes_groups(&chart.style, on_change, &chart_style_panel::Look::of(chart), &stack)
        }
        ChartGroupV1::Series => {
            // What every series is drawn with unless it says otherwise.
            let on_change: chart_style_panel::OnStyleChange = {
                let context = context.clone();
                Rc::new(move |id, value| {
                    context.edit_style(|chart| {
                        // The width of the lines is the chart's, since the library has one for all of them.
                        let style = if id == crate::chart_style::ID_SERIES_WIDTH { &mut chart.style } else { &mut chart.series_style };
                        crate::chart_style::set_explicit(style, id, value);
                    })
                })
            };
            let chart_type = chart.chart_type.unwrap_or(ChartTypeV1::Line);
            let below = if chart.series.iter().any(|series| series.has_entry_rows(chart_type)) { "each series and entry" } else { "each series" };
            let stack = chart_style_panel::Stack::layers(vec![(chart_type.series_group_label().to_string(), all_series_values(chart))], 0, vec![below.to_string()], {
                let context = context.clone();
                Rc::new(move |id| {
                    context.change(|chart| {
                        let style = if id == crate::chart_style::ID_SERIES_WIDTH { &mut chart.style } else { &mut chart.series_style };
                        crate::chart_style::set_explicit(style, id, None);
                    })
                })
            });
            chart_style_panel::build_all_series_groups(&chart.series_style, &chart.style, on_change, &chart_style_panel::Look::of(chart), Some(&stack))
        }
    };
    let groups = chart_style_panel::collapsible(groups);
    if groups.is_empty() {
        let status = adw::StatusPage::builder()
            .icon_name("preferences-system-symbolic")
            .title("No settings yet")
            .description("This part of the chart has no settings yet.")
            .vexpand(true)
            .build();
        status.add_css_class("compact");
        panel.append(&status);
        return panel;
    }
    for group in groups {
        root.append(&group);
    }
    root.append(&match group {
        ChartGroupV1::Axes => reset_style_button(chart, context, "Takes the settings off both axes", |chart| {
            crate::chart_style::reset_components(&mut chart.style, &[ChartComponentV1::XAxis, ChartComponentV1::XValueAxis, ChartComponentV1::YAxis, ChartComponentV1::YAxisRight]);
        }),
        ChartGroupV1::Series => reset_style_button(chart, context, "Takes the colours and line settings off every series and entry", |chart| chart.reset_all_series_style()),
    });
    panel.append(&scroller);
    panel
}

/// Returns the stack of a part of the chart that has nothing above it but the theme: a value is its own or the
/// theme's. A value is taken away by removing it from the chart's style.
fn single_stack(chart: &ChartObjectV1, context: &SeriesContext, name: &str) -> chart_style_panel::Stack {
    let context = context.clone();
    chart_style_panel::Stack::layers(
        vec![(name.to_string(), chart.style.clone())],
        0,
        Vec::new(),
        Rc::new(move |id| context.change(|chart| crate::chart_style::set_explicit(&mut chart.style, id, None))),
    )
}

/// Returns what every series of the chart is drawn with unless it says otherwise: the chart's defaults for
/// series, with the settings the chart keeps for all lines, such as their width.
fn all_series_values(chart: &ChartObjectV1) -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut all = chart.series_style.clone();
    for option in crate::chart_style::series_wide_options_for(chart.chart_type.unwrap_or(ChartTypeV1::Line)) {
        if let Some(value) = chart.style.get(option.id) {
            all.insert(option.id.to_string(), value.clone());
        }
    }
    all
}

/// Returns the names of the parts under the axes together, as the list of parts shows them.
fn axes_children(chart: &ChartObjectV1) -> Vec<&'static str> {
    let Some(chart_type) = chart.chart_type else { return Vec::new() };
    let mut names = Vec::new();
    for component in chart_type.components().iter().filter(|component| matches!(component, ChartComponentV1::XAxis | ChartComponentV1::XValueAxis | ChartComponentV1::YAxis)) {
        names.push(component_title(*component, chart));
        if *component == ChartComponentV1::YAxis && chart.uses_both_y_axes() {
            names.push(ChartComponentV1::YAxisRight.label());
        }
    }
    names
}

/// Returns what a part of the chart is called in its panel and in the tree: the Y axis says which
/// side it is when the chart has two.
pub(crate) fn component_title(component: ChartComponentV1, chart: &ChartObjectV1) -> &'static str {
    match (component, chart.chart_type) {
        // The categories of a horizontal bar chart are down the side, so the axes are not x and y.
        (ChartComponentV1::XAxis, Some(ChartTypeV1::HorizontalBar)) => "Category Axis",
        (ChartComponentV1::YAxis, Some(ChartTypeV1::HorizontalBar)) => "Value Axis",
        (ChartComponentV1::YAxis, _) if chart.uses_both_y_axes() => "Y Axis (Left)",
        (other, _) => other.label(),
    }
}

/// Builds the panel of one part of the chart, such as an axis: the settings the table of style
/// options gives it.
fn component_panel(component: ChartComponentV1, chart: &ChartObjectV1, context: &SeriesContext) -> gtk::Box {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.set_vexpand(true);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = card_column();
    scroller.set_child(Some(&root));
    root.append(&panel_title(component_title(component, chart)));
    // An axis has the settings of the axes together as its base. Its own are saved under ids that say which
    // axis they are for, and are kept exactly as chosen.
    let axis_level = match component {
        ChartComponentV1::XAxis => Some(crate::chart_style::AxisLevel::X),
        ChartComponentV1::YAxis => Some(crate::chart_style::AxisLevel::Y),
        ChartComponentV1::YAxisRight => Some(crate::chart_style::AxisLevel::YRight),
        ChartComponentV1::XValueAxis => Some(crate::chart_style::AxisLevel::XValue),
        _ => None,
    };
    let on_change: chart_style_panel::OnStyleChange = {
        let context = context.clone();
        Rc::new(move |id, value| {
            context.edit_style(|chart| match axis_level {
                Some(level) => crate::chart_style::set_explicit(&mut chart.style, &crate::chart_style::axis_key(level, id), value),
                None => crate::chart_style::set_explicit(&mut chart.style, id, value),
            })
        })
    };
    let look = chart_style_panel::Look::of(chart);
    let groups = match axis_level {
        Some(level) => {
            let stack = chart_style_panel::Stack::axis(&chart.style, level, Vec::new(), {
                let context = context.clone();
                Rc::new(move |id| context.change(|chart| crate::chart_style::set_explicit(&mut chart.style, &crate::chart_style::axis_key(level, id), None)))
            });
            chart_style_panel::build_axis_groups(component, &chart.style, on_change, &look, level, &stack)
        }
        None => {
            let stack = single_stack(chart, context, component_title(component, chart));
            chart_style_panel::build_groups(component, &chart.style, on_change, &look, Some(&stack))
        }
    };
    let groups = chart_style_panel::collapsible(groups);
    if groups.is_empty() {
        let status = adw::StatusPage::builder()
            .icon_name("preferences-system-symbolic")
            .title("No settings yet")
            .description("This part of the chart has no settings yet.")
            .vexpand(true)
            .build();
        status.add_css_class("compact");
        panel.append(&status);
        return panel;
    }
    for group in groups {
        root.append(&group);
    }
    root.append(&reset_style_button(chart, context, "Takes the settings off this part of the chart", move |chart| {
        crate::chart_style::reset_components(&mut chart.style, &[component]);
    }));
    panel.append(&scroller);
    panel
}

/// Updates one chart object, records the change for undo and redo, and reports that the objects changed.
pub(crate) fn update_chart_object<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut ChartObjectV1),
{
    let edit = {
        let mut objects = objects.borrow_mut();
        let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
            return;
        };
        let page_id = object.page_id.clone();
        match &mut object.kind {
            PageObjectKindV1::Chart(chart) => {
                let before = chart.clone();
                update(chart);
                (before != *chart).then(|| (page_id, before, chart.clone()))
            }
            _ => None,
        }
    };
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateChart { page_id, object_id: object_id.to_string(), before, after },
        );
        objects_changed();
    }
}

/// Replaces the chart payload of one object when it is still a chart.
pub(crate) fn set_chart_snapshot(objects: &Rc<RefCell<Vec<PageObjectV1>>>, object_id: &str, chart: ChartObjectV1) {
    let mut objects = objects.borrow_mut();
    if let Some(object) = objects.iter_mut().find(|object| object.id == object_id)
        && let PageObjectKindV1::Chart(current) = &mut object.kind
    {
        *current = chart;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{LengthV1, RectV1};

    /// Finds the Reset style button in a panel.
    fn reset_button(widget: &gtk::Widget) -> Option<gtk::Button> {
        if let Some(button) = widget.downcast_ref::<gtk::Button>()
            && button.label().as_deref() == Some("Reset style")
        {
            return Some(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = reset_button(&current) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    #[relm4::gtk::test]
    fn the_reset_style_button_is_there_to_press_exactly_when_the_panel_has_something_to_reset() {
        adw::init().unwrap();
        let mut chart = ChartObjectV1 { chart_type: Some(ChartTypeV1::Line), ..Default::default() };
        chart.series.push(ChartSeriesV1 { id: "s".to_string(), ..Default::default() });
        let object = PageObjectV1::new(
            "chart".to_string(),
            "page-1".to_string(),
            RectV1::new(LengthV1::points(0.0), LengthV1::points(0.0), LengthV1::points(10.0), LengthV1::points(10.0)),
            PageObjectKindV1::Chart(chart.clone()),
        );
        let context = SeriesContext {
            mode: EditorMode::Template,
            objects: Rc::new(RefCell::new(vec![object])),
            history: Rc::new(RefCell::new(crate::state::EditHistory::new(10))),
            history_changed: Rc::new(|_, _, _| {}),
            objects_changed: Rc::new(|| {}),
            object_id: "chart".to_string(),
            canvas: gtk::DrawingArea::new(),
            host: gtk::Box::new(gtk::Orientation::Vertical, 0),
            can_add: false,
            style_watchers: Rc::new(RefCell::new(Vec::new())),
        };
        let panel = component_panel(ChartComponentV1::Title, &chart, &context);
        let button = reset_button(panel.upcast_ref()).expect("the panel has the button");
        assert!(!button.is_sensitive(), "nothing is set, so there is nothing to reset");
        // Editing a setting does not build the panel again, and the button follows the edit.
        context.edit_style(|chart| crate::chart_style::set(&mut chart.style, "title.size", Some(serde_json::json!(30.0))));
        assert!(button.is_sensitive(), "a setting was changed");
        context.edit_style(|chart| crate::chart_style::set(&mut chart.style, "title.size", None));
        assert!(!button.is_sensitive(), "back to the default");
        // Other parts' settings are not this part's to reset.
        context.edit_style(|chart| crate::chart_style::set(&mut chart.style, "grid.width", Some(serde_json::json!(3.0))));
        assert!(!button.is_sensitive());
        // The panel of a series follows its own edits too.
        let series_panel = series_panel(&chart, &chart.series[0], &context);
        let series_button = reset_button(series_panel.upcast_ref()).expect("the series panel has the button");
        assert!(!series_button.is_sensitive());
        context.edit_style(|chart| chart.series[0].style.insert("series.smooth".to_string(), serde_json::json!(true)).map(|_| ()).unwrap_or(()));
        assert!(series_button.is_sensitive());
    }
}

#[cfg(test)]
mod fixture {
    use super::*;
    use crate::state::ChartTypeV1;

    /// Opens the series section for looking at, for as many seconds as `AKHSIA_SHOW_SERIES` says,
    /// with as many series as `AKHSIA_SHOW_COUNT` says (default 6, the third one hidden).
    #[relm4::gtk::test]
    #[ignore = "opens a window; run by hand with AKHSIA_SHOW_SERIES=<seconds>"]
    fn present_the_series_section() {
        let Some(seconds) = std::env::var("AKHSIA_SHOW_SERIES").ok().and_then(|value| value.parse::<u64>().ok()) else {
            return;
        };
        let count: usize = std::env::var("AKHSIA_SHOW_COUNT").ok().and_then(|value| value.parse().ok()).unwrap_or(6);
        adw::init().unwrap();
        // AKHSIA_SHOW_CHART=pie, bar or hbar shows the panels of that chart.
        let chart_type = match std::env::var("AKHSIA_SHOW_CHART").as_deref() {
            Ok("pie") => ChartTypeV1::Pie,
            Ok("bar") => ChartTypeV1::Bar,
            Ok("hbar") => ChartTypeV1::HorizontalBar,
            Ok("waterfall") => ChartTypeV1::Waterfall,
            Ok("gauge") => ChartTypeV1::Gauge,
            Ok("scatter") => ChartTypeV1::Scatter,
            _ => ChartTypeV1::Line,
        };
        let mut chart = ChartObjectV1 { chart_type: Some(chart_type), ..Default::default() };
        for index in 0..count {
            chart.series.push(ChartSeriesV1 {
                id: format!("s{index}"),
                name: if index == 1 { "A series with a name far too long to fit on one line of the panel".to_string() } else { format!("Series {}", index + 1) },
                hidden: index == 2,
                ..Default::default()
            });
        }
        let context = SeriesContext {
            mode: EditorMode::Template,
            objects: Rc::new(RefCell::new(Vec::new())),
            history: Rc::new(RefCell::new(crate::state::EditHistory::new(10))),
            history_changed: Rc::new(|_, _, _| {}),
            objects_changed: Rc::new(|| {}),
            object_id: "chart".to_string(),
            canvas: gtk::DrawingArea::new(),
            host: gtk::Box::new(gtk::Orientation::Vertical, 0),
            can_add: true,
            style_watchers: Rc::new(RefCell::new(Vec::new())),
        };
        // With AKHSIA_SHOW_PANEL=series or entry, shows that panel instead of the section.
        if let Ok(which) = std::env::var("AKHSIA_SHOW_PANEL") {
            let field = crate::state::QueryColumnSourceV1::Field { source_id: None, name: "Region".to_string() };
            chart.series[0].set_columns(crate::state::ROLE_SPLIT_BY, vec![field]);
            chart.series[0].entries.insert(
                "North".to_string(),
                crate::state::ChartEntryV1 { color: Some("#e45756".to_string()), ..Default::default() },
            );
            if which == "entries" {
                let item = |key: &str, in_data: bool, saved: &str| chart_entries_dialog::EntryItem { key: key.to_string(), title: key.to_string(), in_data, saved: saved.to_string() };
                chart_entries_dialog::present(
                    None,
                    "Series 1",
                    vec![item("North", true, "Colour"), item("South", true, ""), item("Location 1", false, "Colour, label"), item("Location 2", false, "Hidden")],
                    Rc::new(|_| {}),
                );
                let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
                let main = gtk::glib::MainContext::default();
                while std::time::Instant::now() < end {
                    main.iteration(false);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                return;
            }
            if let Some(id) = which.strip_prefix("component-")
                && let Some(component) = ChartComponentV1::from_id(id)
            {
                let panel = component_panel(component, &chart, &context);
                let window = gtk::Window::builder().default_width(380).default_height(800).child(&panel).build();
                window.present();
                let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
                let main = gtk::glib::MainContext::default();
                while std::time::Instant::now() < end {
                    main.iteration(false);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                return;
            }
            if which == "group" {
                let panel = group_panel(crate::ui::workspace::page_layout::editor::widget_tree::ChartGroupV1::Series, &chart, &context);
                let window = gtk::Window::builder().default_width(380).default_height(700).child(&panel).build();
                window.present();
                let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
                let main = gtk::glib::MainContext::default();
                while std::time::Instant::now() < end {
                    main.iteration(false);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                return;
            }
            let panel = if which == "entry" { entry_panel(&chart, &chart.series[0], "North", &context) } else { series_panel(&chart, &chart.series[0], &context) };
            let window = gtk::Window::builder().default_width(380).default_height(900).child(&panel).build();
            window.present();
            let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
            let main = gtk::glib::MainContext::default();
            while std::time::Instant::now() < end {
                main.iteration(false);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            return;
        }
        let page = gtk::Box::new(gtk::Orientation::Vertical, 18);
        page.set_margin_top(12);
        page.set_margin_bottom(12);
        page.set_margin_start(12);
        page.set_margin_end(12);
        let above = adw::PreferencesGroup::builder().title("Above").build();
        above.add(&adw::ActionRow::builder().title("Chart type").build());
        page.append(&above);
        page.append(&series_group(&chart, &context).unwrap());
        let below = adw::PreferencesGroup::builder().title("Below").build();
        below.add(&adw::ActionRow::builder().title("Theme").build());
        page.append(&below);
        let window = gtk::Window::builder().default_width(380).default_height(900).child(&page).build();
        window.present();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
        let main = gtk::glib::MainContext::default();
        while std::time::Instant::now() < end {
            main.iteration(false);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
