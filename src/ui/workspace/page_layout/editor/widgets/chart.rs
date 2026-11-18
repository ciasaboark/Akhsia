//! Chart widget inspector controls and edit helpers.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::state::{
    ChartComponentV1, ChartObjectV1, ChartTypeV1, EditHistory, PageFrameV1, PageObjectKindV1, PageObjectV1, SeriesLimitV1,
};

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
    canvas: gtk::DrawingArea,
) {
    if let Some(component) = component {
        host.append(&component_panel(component));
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
    if let Some(series) = series_group(&chart) {
        root.append(&series);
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

/// Builds the section for the chart's series, which depends on the chart type: a list with an add
/// button when the chart takes many, a single row when it takes one. Nothing is shown until a type
/// is chosen.
fn series_group(chart: &ChartObjectV1) -> Option<adw::PreferencesGroup> {
    let chart_type = chart.chart_type?;
    let group = adw::PreferencesGroup::builder().title("Series").build();
    match chart_type.series_limit() {
        SeriesLimitV1::Many => {
            let add = gtk::Button::with_label("Add Series");
            add.add_css_class("suggested-action");
            add.set_valign(gtk::Align::Center);
            add.set_sensitive(false);
            add.set_tooltip_text(Some("Adding a series is not available yet"));
            group.set_header_suffix(Some(&add));
            if chart.series.is_empty() {
                group.add(&series_row("No series yet", false));
            }
            for series in &chart.series {
                group.add(&series_row(&series.name, true));
            }
        }
        SeriesLimitV1::One => match chart.series.first() {
            None => {
                let row = series_row("No series configured", false);
                let configure = flat_icon_button("emblem-system-symbolic", "Configure the series");
                row.add_suffix(&configure);
                group.add(&row);
            }
            Some(series) => {
                let row = series_row(&series.name, true);
                row.add_suffix(&flat_icon_button("document-edit-symbolic", "Edit the series"));
                row.add_suffix(&flat_icon_button("user-trash-symbolic", "Remove the series"));
                group.add(&row);
            }
        },
    }
    Some(group)
}

/// Builds one row of the series section.
fn series_row(title: &str, has_series: bool) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(gtk::glib::markup_escape_text(title)).activatable(false).selectable(false).build();
    if !has_series {
        row.add_css_class("dim-label");
    }
    row
}

/// Builds a flat icon button for a row. It does nothing yet, so it is not clickable.
fn flat_icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon);
    button.add_css_class("flat");
    button.set_valign(gtk::Align::Center);
    button.set_sensitive(false);
    button.set_tooltip_text(Some(&format!("{tooltip} (not available yet)")));
    button
}

/// Builds the panel of one component of the chart, such as its legend. Components have no settings
/// yet.
fn component_panel(component: ChartComponentV1) -> gtk::Box {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.set_vexpand(true);
    let root = card_column();
    root.append(&panel_title(component.label()));
    panel.append(&root);
    let status = adw::StatusPage::builder()
        .icon_name("preferences-system-symbolic")
        .title("No settings yet")
        .description("This part of the chart has no settings yet.")
        .vexpand(true)
        .build();
    status.add_css_class("compact");
    panel.append(&status);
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
