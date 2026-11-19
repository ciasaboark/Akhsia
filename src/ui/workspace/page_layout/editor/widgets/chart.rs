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
use super::{chart_series_dialog, chart_style_panel};

use crate::ui::workspace::page_layout::editor::geometry_controls;
use crate::ui::workspace::page_layout::editor::inspector::{build_delete_object_button, pinned_footer};
use crate::ui::workspace::page_layout::editor::interaction::update_object_frame_from_inspector;
use crate::ui::workspace::page_layout::editor::panel_rows::{append_footer, card_column, choice_row, panel_title};
use crate::ui::workspace::page_layout::editor::widget_tree::expand_on_next_build;
use crate::ui::workspace::page_layout::editor::selection::SelectionState;
use crate::ui::workspace::page_layout::editor::{
    EditorViewportState, MIN_OBJECT_SIZE_PT, PageEditorEdit, record_page_editor_edit,
};

/// The label of the row that asks for no chart type.
const NO_CHART_TYPE: &str = "Choose a chart type";

/// Builds the inspector controls for a chart page object.
///
/// `component` is the part of the chart selected in the page components list, if one is; the
/// panel then belongs to that part and not to the whole chart.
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
    };
    if let Some(component) = component {
        host.append(&component_panel(component, &chart, &context));
        return;
    }
    if let Some(group) = group {
        host.append(&group_panel(group, &chart, &context));
        return;
    }
    if let Some(series) = series_id.and_then(|id| chart.series.iter().find(|series| series.id == id)) {
        host.append(&series_panel(series, &chart.series_style, &chart_style_panel::Look::of(&chart), &context));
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
    let row = choice_row("Chart type", &names, selected as u32);
    row.connect_selected_notify(move |row| {
        let chosen = (row.selected() as usize).checked_sub(1).and_then(|index| ChartTypeV1::all().get(index).copied());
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
    group.add(&row);
    group
}

/// Builds the groups for how the chart looks as a whole: its theme and padding, the colour behind
/// it, and a border around its frame.
fn appearance_groups(chart: &ChartObjectV1, context: &SeriesContext) -> Vec<adw::PreferencesGroup> {
    let on_change: chart_style_panel::OnStyleChange = {
        let context = context.clone();
        Rc::new(move |id, value| context.edit_style(|chart| crate::chart_style::set(&mut chart.style, id, value)))
    };
    let mut groups = chart_style_panel::build_chart_groups(&chart.style, on_change, &chart_style_panel::Look::of(chart));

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
            color: Some(chart.next_series_color()),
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
    let group = adw::PreferencesGroup::builder().title("Series").build();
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
            Some(series) => group.add(&series_row(chart, chart_type, &queries, series, false, context)),
        },
    }
    Some(group)
}

/// How many rows of series the list shows before it scrolls.
const MAX_SERIES_ROWS: i32 = 10;
/// How tall a row of a series is, with its two lines of text, in pixels.
const SERIES_ROW_HEIGHT: i32 = 64;
/// How tall the list is while there is nothing in it, so it is plain that something belongs there.
const EMPTY_LIST_HEIGHT: i32 = 168;

/// Builds the list of a chart's series. It is tall even when empty, as a sign that something
/// belongs in it, grows with the series, and scrolls after about ten.
fn series_list(chart: &ChartObjectV1, chart_type: ChartTypeV1, queries: &[AvailableQuery], context: &SeriesContext) -> gtk::Widget {
    if chart.series.is_empty() {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        card.add_css_class("card");
        card.set_size_request(-1, EMPTY_LIST_HEIGHT);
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
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    for series in &chart.series {
        list.append(&series_row(chart, chart_type, queries, series, true, context));
    }
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_propagate_natural_height(true);
    scroller.set_max_content_height(MAX_SERIES_ROWS * SERIES_ROW_HEIGHT);
    scroller.set_min_content_height(EMPTY_LIST_HEIGHT.min(chart.series.len() as i32 * SERIES_ROW_HEIGHT));
    scroller.set_child(Some(&list));
    scroller.upcast()
}

/// Builds the row that stands in for a series that is not there.
fn empty_row(title: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(gtk::glib::markup_escape_text(title)).activatable(false).selectable(false).build();
    row.add_css_class("dim-label");
    row
}

/// Builds one row of the series section: the name and where its data comes from, with buttons to
/// edit and remove it. A chart of several series also shows the colour of each as a swatch.
fn series_row(
    chart: &ChartObjectV1,
    chart_type: ChartTypeV1,
    queries: &[AvailableQuery],
    series: &ChartSeriesV1,
    show_swatch: bool,
    context: &SeriesContext,
) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(gtk::glib::markup_escape_text(&crate::chart_data::series_title(series)))
        .subtitle(gtk::glib::markup_escape_text(&chart_series_dialog::describe_series(chart_type, queries, series)))
        .activatable(false)
        .selectable(false)
        .build();
    row.set_subtitle_lines(2);
    if show_swatch {
        row.add_prefix(&swatch(series.color.as_deref().unwrap_or(crate::state::SERIES_PALETTE[0])));
    }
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
    row.add_suffix(&edit);
    row.add_suffix(&remove);
    row
}

/// Draws a square of a series' colour, 24 pixels across, that says which colour it has. It is not
/// a control.
fn swatch(color: &str) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(24);
    area.set_content_height(24);
    area.set_valign(gtk::Align::Center);
    let color = gtk::gdk::RGBA::parse(color).unwrap_or(gtk::gdk::RGBA::new(0.5, 0.5, 0.5, 1.0));
    area.set_draw_func(move |_, cr, width, height| {
        let (width, height) = (f64::from(width), f64::from(height));
        let radius = 5.0;
        cr.new_sub_path();
        cr.arc(width - radius, radius, radius, -std::f64::consts::FRAC_PI_2, 0.0);
        cr.arc(width - radius, height - radius, radius, 0.0, std::f64::consts::FRAC_PI_2);
        cr.arc(radius, height - radius, radius, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
        cr.arc(radius, radius, radius, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
        cr.close_path();
        cr.set_source_rgba(f64::from(color.red()), f64::from(color.green()), f64::from(color.blue()), 1.0);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.18);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
    });
    area
}

/// Builds the panel of one series: the colour of its line, and how its lines are drawn.
fn series_panel(
    series: &ChartSeriesV1,
    defaults: &std::collections::BTreeMap<String, serde_json::Value>,
    look: &chart_style_panel::Look,
    context: &SeriesContext,
) -> gtk::Box {
    let shown = crate::chart_style::series_style_over(defaults, &series.style);
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.set_vexpand(true);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = card_column();
    scroller.set_child(Some(&root));
    root.append(&panel_title(&crate::chart_data::series_title(series)));

    let color_group = adw::PreferencesGroup::builder().title("Colour").build();
    let color = crate::ui::blueprint::color_setting_row::AkhColorSettingRow::configured(
        "Line colour",
        false,
        false,
        Some(series.color.as_deref().unwrap_or(crate::state::SERIES_PALETTE[0])),
    );
    let id = series.id.clone();
    {
        let context = context.clone();
        let id = id.clone();
        color.connect_hex_changed(move |hex| {
            if let Some(hex) = hex {
                context.edit_style(|chart| {
                    if let Some(series) = chart.series.iter_mut().find(|series| series.id == id) {
                        series.color = Some(hex);
                    }
                });
            }
        });
    }
    color_group.add(&crate::ui::workspace::page_layout::editor::panel_rows::card_row(&color));
    root.append(&color_group);

    let on_change: chart_style_panel::OnStyleChange = {
        let context = context.clone();
        Rc::new(move |option, value| {
            context.edit_style(|chart| {
                let defaults = chart.series_style.clone();
                if let Some(series) = chart.series.iter_mut().find(|series| series.id == id) {
                    crate::chart_style::set_series_override(&mut series.style, &defaults, option, value);
                }
            })
        })
    };
    for group in chart_style_panel::build_series_groups(&shown, on_change, look) {
        root.append(&group);
    }
    panel.append(&scroller);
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
    root.append(&panel_title(group.label()));
    let groups = match group {
        ChartGroupV1::Axes => {
            let on_change: chart_style_panel::OnStyleChange = {
                let context = context.clone();
                Rc::new(move |id, value| {
                    context.edit_style(|chart| {
                        crate::chart_style::set(&mut chart.style, id, value.clone());
                        if let Some(twin) = crate::chart_style::y_axis_twin(id) {
                            crate::chart_style::set(&mut chart.style, twin, value);
                        }
                    })
                })
            };
            chart_style_panel::build_axes_groups(&chart.style, on_change, &chart_style_panel::Look::of(chart))
        }
        ChartGroupV1::Series => {
            // What every series is drawn with unless it says otherwise.
            let on_change: chart_style_panel::OnStyleChange = {
                let context = context.clone();
                Rc::new(move |id, value| context.edit_style(|chart| crate::chart_style::set(&mut chart.series_style, id, value)))
            };
            chart_style_panel::build_series_groups(&chart.series_style, on_change, &chart_style_panel::Look::of(chart))
        }
    };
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
    panel.append(&scroller);
    panel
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
    root.append(&panel_title(component.label()));
    let on_change: chart_style_panel::OnStyleChange = {
        let context = context.clone();
        Rc::new(move |id, value| context.edit_style(|chart| crate::chart_style::set(&mut chart.style, id, value)))
    };
    let groups = chart_style_panel::build_groups(component, &chart.style, on_change, &chart_style_panel::Look::of(chart));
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
