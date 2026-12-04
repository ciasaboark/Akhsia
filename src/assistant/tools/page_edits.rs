//! Creating, changing and removing page sets and their widgets.
//!
//! The assistant gives widgets in the form `get_page_set` shows them. Settings that are not known, or not valid, refuse
//! the call, and it cannot point a widget at a file.

use std::collections::BTreeMap;

use akhsia_ai::agent::{ChangeKind, ChangeLine, Detail};
use akhsia_ai::tools::{Access, Area, ToolSpec};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::changes::PageSetValue;
use super::pages::{find_page_set, layout_of, page_set_property};
use super::reports::find_query;
use super::{Context, Edit, Plan, Target, Tool, change_list, name, object, preview, report_property, text, unknown_setting};
use crate::state::report_layout_validation::{validate_page_layout_with_references, validate_report_for_save};
use crate::state::default_page_report::build_default_page_layout_for_query_with_uuid;
use crate::state::{
    ChartRankV1, ChartSliceOrderV1, ChartSummaryV1, ChartYAxisV1,
    ChartTypeV1, LengthV1, OpenReportState, PageDefinitionV1, PageFrameV1, PageLayoutV1, PageObjectKindV1,
    PageObjectV1, PageSetupV1, RectV1,
};
use crate::ui::workspace::page_layout::common::geometry::page_size_points;
use crate::ui::workspace::page_layout::common::query_table_matching::reconcile_query_table_columns;

/// The most widgets one call may add, change or remove.
pub(super) const MAX_WIDGETS: usize = 50;
const MAX_NAME_CHARS: usize = 200;
/// Longer old and new settings are cut short in an approval.
const MAX_SHOWN_CHARS: usize = 4000;

const WIDGET_TYPES: [&str; 7] = ["text_frame", "current_date", "line", "query_table", "chart", "image_frame", "watermark"];

pub(super) fn shown(value: &Value) -> String {
    let mut shown = serde_json::to_string_pretty(value).unwrap_or_default();
    if let Some((end, _)) = shown.char_indices().nth(MAX_SHOWN_CHARS) {
        shown.truncate(end);
        shown.push_str("\n… (cut short)");
    }
    shown
}

/// What is wrong with a layout, counted, so that a change can be judged by what it adds.
fn problems(report: &OpenReportState, layout: &PageLayoutV1) -> BTreeMap<(String, String), usize> {
    let queries: Vec<uuid::Uuid> = report.report.queries_for_storage().iter().map(|query| query.query_uuid).collect();
    let mut found = validate_page_layout_with_references(layout, &report.report.assets, &queries);
    found.extend(validate_report_for_save(&Some(layout.clone()), &report.report.attachments));
    let mut counted = BTreeMap::new();
    for problem in found {
        *counted.entry((problem.field, problem.message)).or_insert(0) += 1;
    }
    counted
}

/// Refuses a new page set that would leave the layout worse than it is. Widgets still waiting for a query or an image
/// are allowed, as they are in the editor.
fn check_layout(report: &OpenReportState, page_set_id: &str, value: &PageSetValue) -> Result<(), String> {
    let before = report.report.page_layout.clone().unwrap_or_else(empty_layout);
    let mut after = before.clone();
    after.objects.retain(|object| object.page_id != page_set_id);
    after.objects.extend(value.widgets.iter().cloned());
    match after.page_definitions.iter_mut().find(|page| page.id == page_set_id) {
        Some(page) => *page = value.page_set.clone(),
        None => after.page_definitions.push(value.page_set.clone()),
    }
    let old = problems(report, &before);
    let new: Vec<String> = problems(report, &after)
        .into_iter()
        .filter(|(key, count)| *count > old.get(key).copied().unwrap_or(0))
        .filter(|((_, message), _)| message != "query is required" && message != "image attachment hash is required")
        .map(|((field, message), _)| format!("{field}: {message}"))
        .collect();
    if new.is_empty() { Ok(()) } else { Err(format!("The page layout would not be valid: {}.", new.join("; "))) }
}

fn empty_layout() -> PageLayoutV1 {
    PageLayoutV1 { page_definitions: Vec::new(), objects: Vec::new(), ..PageLayoutV1::default() }
}

/// An id starting with `prefix` that nothing has yet.
pub(super) fn unused_id<'a>(prefix: &str, taken: impl Iterator<Item = &'a str>) -> String {
    let next = taken.filter_map(|id| id.rsplit_once('-').and_then(|(_, number)| number.parse::<u64>().ok())).max().unwrap_or(0) + 1;
    format!("{prefix}-{next}")
}

/// The linked image sources anywhere in a value.
fn linked_sources<'a>(value: &'a Value, found: &mut Vec<&'a Value>) {
    match value {
        Value::Object(fields) => {
            if fields.get("source_type").and_then(Value::as_str) == Some("linked") {
                found.push(value);
            }
            fields.values().for_each(|value| linked_sources(value, found));
        }
        Value::Array(items) => items.iter().for_each(|value| linked_sources(value, found)),
        _ => {}
    }
}

/// Puts back the paths of linked images the widget already had, and refuses any other: the assistant never chooses a
/// file.
pub(super) fn keep_links(config: &mut Value, old: Option<&Value>) -> Result<(), String> {
    let mut known = Vec::new();
    if let Some(old) = old {
        linked_sources(old, &mut known);
    }
    restore(config, &known)
}

fn restore(value: &mut Value, known: &[&Value]) -> Result<(), String> {
    if value.get("source_type").and_then(Value::as_str) == Some("linked") {
        let hidden_name = value.get("path").filter(|path| path.get("folder").and_then(Value::as_str) == Some("hidden"));
        let found = known.iter().find(|old| match hidden_name {
            Some(path) => {
                let last = old.get("path").and_then(|path| path.get("components")).and_then(Value::as_array).and_then(|parts| parts.last());
                path.get("file_name") == last
            }
            None => ***old == *value,
        });
        let Some(found) = found else {
            return Err(String::from("This tool call was automatically rejected: a widget cannot be pointed at a file. Only the user can link an image."));
        };
        *value = (*found).clone();
        return Ok(());
    }
    match value {
        Value::Object(fields) => fields.values_mut().try_for_each(|value| restore(value, known)),
        Value::Array(items) => items.iter_mut().try_for_each(|value| restore(value, known)),
        _ => Ok(()),
    }
}

/// Reads one widget as saved, refusing anything that would be dropped or replaced.
pub(super) fn read_widget(widget: &Value) -> Result<PageObjectV1, String> {
    let kind = widget.get("type").and_then(Value::as_str).unwrap_or_default();
    if !WIDGET_TYPES.contains(&kind) {
        return Err(format!("\"{kind}\" is not a kind of widget. The kinds are: {}.", WIDGET_TYPES.join(", ")));
    }
    let parse = |value: &Value| {
        let object: PageObjectV1 = serde_json::from_value(value.clone()).ok()?;
        if object.load_info.has_warnings() || matches!(object.kind, PageObjectKindV1::Unknown(_)) {
            return None;
        }
        serde_json::to_value(&object).ok()
    };
    if parse(widget).is_none() {
        let why = serde_json::from_value::<PageObjectV1>(widget.clone()).err().map(|error| error.to_string());
        return Err(format!(
            "The {kind} widget has settings that are not valid{}. See get_widget_reference.",
            why.map(|why| format!(" ({why})")).unwrap_or_default()
        ) + &if kind == "chart" { format!(" {}", chart_settings_in_short()) } else { String::new() });
    }
    unknown_setting(widget, &parse).map_err(|reason| if kind == "chart" { format!("{reason} {}", chart_settings_in_short()) } else { reason })?;
    let object: PageObjectV1 = serde_json::from_value(widget.clone()).map_err(|error| format!("The widget is not valid: {error}."))?;
    let rect = object.top_left_rect();
    let sizes = [rect.x, rect.y, rect.width, rect.height];
    if sizes.iter().any(|length| !length.value.is_finite() || length.value.abs() > 100_000.0) || rect.width.value < 0.0 || rect.height.value < 0.0 {
        return Err(String::from("A widget's frame needs sensible numbers, with no negative size."));
    }
    Ok(object)
}

/// Gives a query table without columns those of its query's results, spread over its width.
fn fill_columns(report: &OpenReportState, object: &mut PageObjectV1) {
    let width = crate::state::length_to_points(object.top_left_rect().width);
    let PageObjectKindV1::QueryTable(table) = &mut object.kind else { return };
    if !table.table.columns.is_empty() {
        return;
    }
    let Ok((index, _)) = find_query(report, &table.query_id) else { return };
    let Some(result) = report.query_states.get(index).and_then(|state| state.current_result.as_ref()) else { return };
    let mut columns = reconcile_query_table_columns(&[], &result.current_query_columns());
    let each = width / columns.len().max(1) as f64;
    for (index, column) in columns.iter_mut().enumerate() {
        column.id = format!("column-{}", index + 1);
        column.width = each;
    }
    table.table.columns = columns;
}

pub(super) fn describe_widget(object: &PageObjectV1) -> String {
    format!("{} widget \"{}\"", object.kind.type_name().replace('_', " "), object.id)
}

fn to_value(value: &PageSetValue) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|_| String::from("The page set cannot be recorded."))
}

/// The page set as it is now, with its place among the others.
fn current(report: &OpenReportState, id: &str) -> Result<(usize, PageSetValue), String> {
    let (layout, page) = find_page_set(report, id)?;
    let position = layout.page_definitions.iter().position(|other| other.id == page.id).unwrap_or(0);
    let value = PageSetValue::of(layout, id).ok_or("The page set cannot be read.")?;
    Ok((position, value))
}

fn page_name(layout: Option<&PageLayoutV1>, wanted: &str, except: Option<&str>) -> Result<String, String> {
    let wanted = wanted.trim();
    if wanted.is_empty() || wanted.chars().count() > MAX_NAME_CHARS {
        return Err(format!("A page set needs a name of at most {MAX_NAME_CHARS} characters."));
    }
    let taken = layout
        .iter()
        .flat_map(|layout| &layout.page_definitions)
        .any(|page| Some(page.id.as_str()) != except && page.name.eq_ignore_ascii_case(wanted));
    if taken { Err(format!("The report already has a page set named \"{wanted}\".")) } else { Ok(wanted.to_owned()) }
}

pub(super) fn page_setup(given: &Value) -> Result<PageSetupV1, String> {
    let parse = |value: &Value| serde_json::from_value::<PageSetupV1>(value.clone()).ok().and_then(|setup| serde_json::to_value(setup).ok());
    let setup: PageSetupV1 = serde_json::from_value(given.clone()).map_err(|error| format!("The page setup is not valid: {error}."))?;
    unknown_setting(given, &parse)?;
    Ok(setup)
}

pub(super) fn sized(page: &mut PageDefinitionV1, setup: PageSetupV1) {
    (page.width, page.height) = page_size_points(&setup, page);
    page.setup = Some(setup);
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreatePageSet {
    report_id: u64,
    name: String,
    query_id: Option<String>,
    page_setup: Option<Value>,
    #[serde(default)]
    blank: bool,
}

fn create_page_set(context: &mut Context<'_>, input: CreatePageSet) -> Result<Plan, String> {
    let report = context.report(input.report_id)?;
    let layout = report.report.page_layout.as_ref();
    let page_set_name = page_name(layout, &input.name, None)?;
    let query = match &input.query_id {
        Some(id) => find_query(report, id)?.1,
        None => report.report.queries_for_storage().into_iter().next().ok_or("The report has no query.")?,
    };
    let setup = input.page_setup.as_ref().map(page_setup).transpose()?.unwrap_or_else(PageSetupV1::default_letter_portrait);
    let pages = || layout.iter().flat_map(|layout| &layout.page_definitions);
    let id = unused_id("page", pages().map(|page| page.id.as_str()));
    let mut starting = build_default_page_layout_for_query_with_uuid(page_set_name.clone(), Some(query.query_uuid));
    let mut page = starting.page_definitions.remove(0);
    page.id.clone_from(&id);
    page.name.clone_from(&page_set_name);
    page.query_id = Some(query.query_uuid.to_string());
    let widgets = if input.blank {
        Vec::new()
    } else {
        // The starting widgets are laid out for a letter page, and are stretched to others.
        let (width, _) = page_size_points(&setup, &page);
        let scale = (width / 612.0).min(1.0);
        starting
            .objects
            .into_iter()
            .map(|mut object| {
                object.page_id.clone_from(&id);
                object.id = format!("{id}-{}", object.id);
                if scale < 1.0 {
                    scale_across(&mut object, scale);
                }
                fill_columns(report, &mut object);
                object
            })
            .collect()
    };
    sized(&mut page, setup);
    let value = PageSetValue { page_set: page, widgets };
    check_layout(report, &id, &value)?;
    let title = report.title().to_owned();
    let position = pages().count();
    let mut preview = preview("Allow new page set?", "Allow New Page Set", vec![
        text("The assistant wants to add the page set "),
        name(&page_set_name),
        text(" to the report "),
        name(&title),
        text("."),
    ]);
    let mut lines = vec![ChangeLine::new(ChangeKind::Add, format!("Page set {page_set_name}, showing the query {}", query.name))];
    lines.extend(value.widgets.iter().map(|object| ChangeLine::new(ChangeKind::Add, describe_widget(object))));
    preview.details.push(change_list(lines));
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::page_set(input.report_id, &id, position),
            label: format!("New page set \"{page_set_name}\" in \"{title}\""),
            after: Some(to_value(&value)?),
        }],
        result: json!({ "page_set_id": id, "widget_ids": value.widgets.iter().map(|object| &object.id).collect::<Vec<_>>() }),
    })
}

/// Narrows the horizontal measures of a widget.
fn scale_across(object: &mut PageObjectV1, scale: f64) {
    let narrow = |length: &mut LengthV1| length.value *= scale;
    narrow(&mut object.frame.x);
    narrow(&mut object.frame.width);
    if let PageObjectKindV1::Line(line) = &mut object.kind {
        narrow(&mut line.start.x);
        narrow(&mut line.end.x);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditPageSet {
    report_id: u64,
    page_set_id: String,
    name: Option<String>,
    query_id: Option<String>,
    page_setup: Option<Value>,
}

fn edit_page_set(context: &mut Context<'_>, input: EditPageSet) -> Result<Plan, String> {
    let report = context.report(input.report_id)?;
    let (position, mut value) = current(report, &input.page_set_id)?;
    let layout = layout_of(report)?;
    let old = value.page_set.clone();
    let old_setup = old.setup.clone().unwrap_or_else(|| layout.page_setup.clone());
    let mut lines = Vec::new();
    if let Some(wanted) = &input.name {
        value.page_set.name = page_name(Some(layout), wanted, Some(&old.id))?;
        if value.page_set.name != old.name {
            lines.push(ChangeLine::modified("Name", &old.name, &value.page_set.name));
        }
    }
    if let Some(id) = &input.query_id {
        let (_, query) = find_query(report, id)?;
        if old.query_uuid() != Some(query.query_uuid) {
            let before = old.query_uuid().and_then(|uuid| find_query(report, &uuid.to_string()).ok()).map(|(_, query)| query.name);
            lines.push(ChangeLine::modified("Query", before.unwrap_or_else(|| "(none)".into()), query.name));
            value.page_set.query_id = Some(query.query_uuid.to_string());
        }
    }
    let mut detail = None;
    if let Some(given) = &input.page_setup {
        let setup = page_setup(given)?;
        if setup != old_setup {
            detail = Some(Detail::Diff { label: "Page setup".into(), old: shown(&json!(old_setup)), new: shown(&json!(setup)) });
            sized(&mut value.page_set, setup);
        }
    }
    if lines.is_empty() && detail.is_none() {
        return Err(String::from("Nothing would change: the call gives no value that differs from the current one. Besides report_id and page_set_id, give name, query_id or page_setup with a new value; get_page_set shows the current ones. To add, change or remove widgets use add_widgets, edit_widgets or delete_widgets instead."));
    }
    check_layout(report, &input.page_set_id, &value)?;
    let title = report.title().to_owned();
    let mut preview = preview("Allow page set edit?", "Allow Page Set Edit", vec![
        text("The assistant wants to edit the page set "),
        name(&old.name),
        text(" of the report "),
        name(&title),
        text("."),
    ]);
    if !lines.is_empty() {
        preview.details.push(change_list(lines));
    }
    preview.details.extend(detail);
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::page_set(input.report_id, &input.page_set_id, position),
            label: format!("Page set \"{}\" in \"{title}\"", old.name),
            after: Some(to_value(&value)?),
        }],
        result: json!({ "changed": true }),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeletePageSet {
    report_id: u64,
    page_set_id: String,
}

fn delete_page_set(context: &mut Context<'_>, input: DeletePageSet) -> Result<Plan, String> {
    let report = context.report(input.report_id)?;
    let (position, value) = current(report, &input.page_set_id)?;
    let (title, page) = (report.title().to_owned(), value.page_set.name.clone());
    let mut preview = preview("Allow page set deletion?", "Delete Page Set", vec![
        text("The assistant wants to delete the page set "),
        name(&page),
        text(" from the report "),
        name(&title),
        text("."),
    ]);
    preview.destructive = true;
    let mut lines = vec![ChangeLine::new(ChangeKind::Delete, format!("Page set {page}"))];
    lines.extend(value.widgets.iter().map(|object| ChangeLine::new(ChangeKind::Delete, describe_widget(object))));
    preview.details.push(change_list(lines));
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::page_set(input.report_id, &input.page_set_id, position),
            label: format!("Deleted page set \"{page}\" from \"{title}\""),
            after: None,
        }],
        result: json!({ "deleted": true }),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Widgets {
    report_id: u64,
    page_set_id: String,
    widgets: Vec<Value>,
}

fn some_widgets<T>(widgets: &[T]) -> Result<(), String> {
    if widgets.is_empty() || widgets.len() > MAX_WIDGETS {
        return Err(format!("Give from 1 to {MAX_WIDGETS} widgets."));
    }
    Ok(())
}

/// The plan for a changed set of widgets.
fn widget_plan(
    report: &OpenReportState,
    report_id: u64,
    position: usize,
    value: &PageSetValue,
    verb: (&str, &str, &str),
    lines: Vec<ChangeLine>,
    details: Vec<Detail>,
    result: Value,
) -> Result<Plan, String> {
    let (heading, approve, sentence) = verb;
    let id = value.page_set.id.clone();
    check_layout(report, &id, value)?;
    let (title, page) = (report.title().to_owned(), value.page_set.name.clone());
    let mut preview = preview(heading, approve, vec![
        text(format!("The assistant wants to {sentence} the page set ")),
        name(&page),
        text(" of the report "),
        name(&title),
        text("."),
    ]);
    let count = lines.len();
    preview.details.push(change_list(lines));
    preview.details.extend(details);
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::page_set(report_id, &id, position),
            label: format!("{count} widget{} in page set \"{page}\" of \"{title}\"", if count == 1 { "" } else { "s" }),
            after: Some(to_value(value)?),
        }],
        result,
    })
}

fn add_widgets(context: &mut Context<'_>, input: Widgets) -> Result<Plan, String> {
    some_widgets(&input.widgets)?;
    let report = context.report(input.report_id)?;
    let (position, mut value) = current(report, &input.page_set_id)?;
    let layout = layout_of(report)?;
    let mut ids: Vec<String> = layout.objects.iter().map(|object| object.id.clone()).collect();
    let mut top = value.widgets.iter().map(|object| object.z_index).max().unwrap_or(0);
    let mut added = Vec::new();
    let mut lines = Vec::new();
    for given in input.widgets {
        let Value::Object(mut fields) = given else { return Err(String::from("Each widget is an object.")) };
        let id = unused_id("widget", ids.iter().map(String::as_str));
        ids.push(id.clone());
        fields.insert("id".into(), json!(id));
        fields.insert("page_id".into(), json!(input.page_set_id));
        if !fields.contains_key("z_index") {
            top = top.saturating_add(1);
            fields.insert("z_index".into(), json!(top));
        }
        if let Some(config) = fields.get_mut("config") {
            keep_links(config, None)?;
        }
        let mut object = read_widget(&Value::Object(fields))?;
        fill_columns(report, &mut object);
        lines.push(ChangeLine::new(ChangeKind::Add, describe_widget(&object)));
        added.push(object);
    }
    let mut details = Vec::new();
    for object in &added {
        let mut shown_value = json!({ "frame": object.frame, "config": object.kind.config_value() });
        super::hide_folders(&mut shown_value);
        details.push(Detail::Diff { label: describe_widget(object), old: String::new(), new: shown(&shown_value) });
    }
    let result = json!({ "added_widget_ids": added.iter().map(|object| &object.id).collect::<Vec<_>>() });
    value.widgets.extend(added);
    widget_plan(report, input.report_id, position, &value, ("Allow new widgets?", "Allow New Widgets", "add widgets to"), lines, details, result)
}

/// Changes one widget: `frame`, `z_index`, `visible` and `locked` replace; the settings given in `config` replace those
/// settings and leave the others.
pub(super) fn changed_widget(old: &PageObjectV1, given: &Map<String, Value>) -> Result<PageObjectV1, String> {
    let Ok(Value::Object(mut fields)) = serde_json::to_value(old) else { return Err(String::from("The widget cannot be read.")) };
    if matches!(old.kind, PageObjectKindV1::Unknown(_)) || old.load_info.is_from_newer_version() {
        return Err(format!("Widget {} was made by a newer version of the app and cannot be changed.", old.id));
    }
    let unlocks = given.get("locked").and_then(Value::as_bool) == Some(false);
    if old.locked && !unlocks {
        return Err(format!("Widget {} is locked. Set \"locked\": false in the same change if the user wants it changed.", old.id));
    }
    for (key, value) in given {
        match key.as_str() {
            "id" => {}
            "frame" | "z_index" | "visible" | "locked" => {
                fields.insert(key.clone(), value.clone());
            }
            "config" => {
                let Value::Object(settings) = value else { return Err(String::from("config is an object.")) };
                let mut value = Value::Object(settings.clone());
                keep_links(&mut value, fields.get("config"))?;
                let config = fields.entry("config").or_insert_with(|| json!({}));
                if let (Some(config), Value::Object(settings)) = (config.as_object_mut(), value) {
                    config.extend(settings);
                }
            }
            other => return Err(format!("\"{other}\" cannot be changed. A widget keeps its type; delete it and add another.")),
        }
    }
    // Settings that are cleared are given as null, and are then as if never set.
    if let Some(config) = fields.get_mut("config").and_then(Value::as_object_mut) {
        config.retain(|_, value| !value.is_null());
    }
    read_widget(&Value::Object(fields))
}

fn edit_widgets(context: &mut Context<'_>, input: Widgets) -> Result<Plan, String> {
    some_widgets(&input.widgets)?;
    let report = context.report(input.report_id)?;
    let (position, mut value) = current(report, &input.page_set_id)?;
    let mut lines = Vec::new();
    let mut details = Vec::new();
    for given in &input.widgets {
        let id = given.get("id").and_then(Value::as_str).ok_or("Each change needs the id of its widget.")?;
        let widget = value
            .widgets
            .iter_mut()
            .find(|object| object.id == id)
            .ok_or_else(|| format!("The page set has no widget with id {id}. Use get_page_set."))?;
        let new = changed_widget(widget, given.as_object().ok_or("Each change is an object.")?)?;
        if new == *widget {
            continue;
        }
        let facts = |object: &PageObjectV1| {
            let mut facts = serde_json::to_value(object).unwrap_or_default();
            super::hide_folders(&mut facts);
            shown(&facts)
        };
        lines.push(ChangeLine::new(ChangeKind::Modify, describe_widget(widget)));
        details.push(Detail::Diff { label: describe_widget(widget), old: facts(widget), new: facts(&new) });
        *widget = new;
    }
    if lines.is_empty() {
        return Err(String::from("Nothing would change: every widget given already is as described. Give, for each widget, its id and the values that should differ; get_page_set shows the current ones."));
    }
    widget_plan(report, input.report_id, position, &value, ("Allow widget edits?", "Allow Widget Edits", "change widgets of"), lines, details, json!({ "changed": true }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteWidgets {
    report_id: u64,
    page_set_id: String,
    widget_ids: Vec<String>,
}

fn delete_widgets(context: &mut Context<'_>, input: DeleteWidgets) -> Result<Plan, String> {
    some_widgets(&input.widget_ids)?;
    let report = context.report(input.report_id)?;
    let (position, mut value) = current(report, &input.page_set_id)?;
    let mut lines = Vec::new();
    for id in &input.widget_ids {
        let index = value
            .widgets
            .iter()
            .position(|object| object.id == *id)
            .ok_or_else(|| format!("The page set has no widget with id {id}. Use get_page_set."))?;
        if value.widgets[index].locked {
            return Err(format!("Widget {id} is locked. Unlock it first with edit_widgets if the user wants it deleted."));
        }
        let removed = value.widgets.remove(index);
        lines.push(ChangeLine::new(ChangeKind::Delete, describe_widget(&removed)));
    }
    let mut plan = widget_plan(report, input.report_id, position, &value, ("Allow widget deletion?", "Delete Widgets", "delete widgets from"), lines, Vec::new(), json!({ "deleted": true }))?;
    plan.preview.destructive = true;
    Ok(plan)
}

/// The ways a series can combine the rows that share a category or slice.
fn summaries() -> String {
    ChartSummaryV1::ALL.iter().filter_map(|summary| serde_json::to_value(summary).ok()?.as_str().map(str::to_owned)).collect::<Vec<_>>().join(", ")
}

/// Added to the refusal of a chart with an unknown setting, so that the right one can be found.
fn chart_settings_in_short() -> String {
    format!(
        "A series takes id, name, query_id, roles, summary, filters, formats, entries, entry_limit, rank_by, slice_order, y_axis, hidden and style. A column in roles takes only kind, name and source_id. To count, add up or average rows, set summary on the series (one of {}). A name that is unknown does not mean the thing cannot be done: see get_widget_reference with type \"chart\".",
        summaries()
    )
}

/// What a series can be given besides its columns.
fn series_settings() -> Value {
    fn choices<T: serde::Serialize>(all: &[T]) -> Value {
        json!(all)
    }
    json!({
        "id": "Required, unique within the chart.",
        "name": "Replaces the name the series gets from its data.",
        "query_id": "The report query the series reads.",
        "roles": "Role id to a list of {\"kind\": \"field\", \"source_id\": null, \"name\": column name}. Nothing else goes on a column.",
        "summary": { "about": "How the rows that share a category or slice are combined. as_is draws every row, and is what you get by leaving it out. count is the number of rows, and works on any column. A pie usually needs sum or count.", "values": choices(&ChartSummaryV1::ALL) },
        "slice_order": { "about": "The order of the slices of a pie.", "values": choices(&ChartSliceOrderV1::ALL) },
        "entry_limit": "How many slices, lines or bars are drawn, the best ones by rank_by. 0 draws all.",
        "rank_by": { "values": choices(&ChartRankV1::ALL) },
        "y_axis": { "values": choices(&ChartYAxisV1::ALL) },
        "filters": "A list of {\"column\": a column as in roles, \"mode\": only|except, \"values\": [text]}.",
        "hidden": "true leaves the series out of the chart.",
        "formats, entries, style": "How values and single entries look. Copy their form from a chart read with get_page_set.",
    })
}

/// What can be said about each kind of widget.
fn reference(kind: &str) -> Value {
    let frame = PageFrameV1::from_top_left_rect(RectV1::new(
        LengthV1::points(36.0),
        LengthV1::points(96.0),
        LengthV1::points(300.0),
        LengthV1::points(200.0),
    ));
    let defaults = PageObjectKindV1::load(kind, None, &frame).0.config_value();
    let style = "style is {font_family, font_size (a length), bold, italic, underline, color \"#rrggbb\", alignment left|center|right}.";
    let border = "border is {color, width (a length), dash solid|dashed|dotted}.";
    let notes = match kind {
        "text_frame" => format!(
            "runs is a list of {{\"kind\": \"literal\", \"value\": text}}, {{\"kind\": \"report_title\"}}, {{\"kind\": \"generated_date\", \"format\": optional}}, {{\"kind\": \"database_name\", \"query_id\"}} or {{\"kind\": \"page_number\", \"format\": decimal|plain_numbers|roman_lower|roman_upper, \"include_set_name\", \"include_total\"}}. {style} Optional background_color, {border} overflow clip|visible."
        ),
        "current_date" => format!("format is an optional date pattern. {style} Optional background_color, {border} overflow clip|visible."),
        "line" => "start and end are {x, y}, each a length, measured on the page; give them to match the frame. stroke is {color, width, dash solid|dashed|dotted}.".to_owned(),
        "query_table" => "query_id binds the table to a query. table.columns may be left empty for a query that has results: they are then filled in. Read an existing table with get_page_set to see a column; do not invent column sources. table also takes header_height, row_height, background_color and borders.".to_owned(),
        "chart" => "chart_type is one of those under chart_types. series is a list; each takes the settings under series_settings. Counting, adding up or averaging is done by the series' summary, not by the query or the column. Column names come from get_result_columns.".to_owned(),
        "image_frame" => "Only an image the report already holds can be used: source is {\"source_type\": \"embedded\", \"attachment_hash\"} copied from another image widget. Files cannot be linked. fit_mode none|fill|contain|cover, opacity_percent, optional background_color.".to_owned(),
        "watermark" => format!("preset is confidential|draft|internal_use_only|for_review|do_not_distribute|sample|specimen|proof|uncontrolled_copy|preliminary|rejected|approved|final|private|sensitive|custom; text is used with custom. {style} The color may carry opacity as #rrggbbaa. repeat is a boolean."),
        _ => String::new(),
    };
    let mut reference = json!({ "type": kind, "default_config": defaults, "notes": notes });
    if kind == "chart" {
        let types: Vec<Value> = ChartTypeV1::all()
            .iter()
            .map(|chart| {
                json!({
                    "chart_type": chart,
                    "roles": chart.roles().iter().map(|role| json!({ "role": role.id, "for": role.hint, "required": role.required, "several_columns": role.multiple })).collect::<Vec<_>>(),
                })
            })
            .collect();
        reference["chart_types"] = json!(types);
        reference["series_settings"] = series_settings();
    }
    reference
}

#[derive(Deserialize)]
struct Reference {
    #[serde(rename = "type")]
    kind: Option<String>,
}

const WIDGET_FORM: &str = "A widget is {\"type\", \"frame\": {\"x\", \"y\", \"width\", \"height\"}, \"config\"}, where each length is {\"value\", \"unit\": pt|in|mm} and the origin is the page's top left corner. Optional: z_index, visible, locked. See get_widget_reference for config.";

pub(super) fn tools() -> Vec<Tool> {
    let page_set = |extra: Value, required: &[&str]| {
        let mut properties = json!({ "report_id": report_property(), "page_set_id": page_set_property() });
        if let (Some(properties), Value::Object(extra)) = (properties.as_object_mut(), extra) {
            properties.extend(extra);
        }
        object(properties, required)
    };
    let setup = json!({ "type": "object", "description": "A page setup, as get_page_set shows it. Give all of it." });
    let widgets = |description: &str| json!({ "widgets": { "type": "array", "items": { "type": "object" }, "description": description } });
    vec![
        Tool::view(
            ToolSpec::view(
                "get_widget_reference",
                Area::PageSets,
                "Learn which widgets there are and what settings they take.",
                "Describes the settings of each kind of page widget. Give a type for one kind, or none for all.",
                object(json!({ "type": { "type": "string", "enum": WIDGET_TYPES } }), &[]),
            ),
            |_, input: Reference| {
                Ok(match input.kind.as_deref() {
                    Some(kind) if WIDGET_TYPES.contains(&kind) => json!({ "widget": reference(kind), "form": WIDGET_FORM }),
                    Some(kind) => return Err(format!("\"{kind}\" is not a kind of widget.")),
                    None => json!({ "widgets": WIDGET_TYPES.map(reference), "form": WIDGET_FORM }),
                })
            },
        ),
        Tool::edit(
            ToolSpec::action(
                "create_page_set",
                Area::PageSets,
                Access::Create,
                "Add a page set to an open report.",
                "Adds a page set showing one query (the first when none is given). It starts with a title, date, divider and table unless blank is true. The default page is US letter, portrait.",
                object(
                    json!({ "report_id": report_property(), "name": { "type": "string" }, "query_id": { "type": "string" }, "page_setup": setup.clone(), "blank": { "type": "boolean" } }),
                    &["report_id", "name"],
                ),
            ),
            create_page_set,
        ),
        Tool::edit(
            ToolSpec::action(
                "edit_page_set",
                Area::PageSets,
                Access::Edit,
                "Change the name, query or page setup of a page set.",
                "Changes the name, query or page setup of a page set. Give only what should change. Widgets are not moved.",
                page_set(json!({ "name": { "type": "string" }, "query_id": { "type": "string" }, "page_setup": setup }), &["report_id", "page_set_id"]),
            ),
            edit_page_set,
        ),
        Tool::edit(
            ToolSpec::action(
                "delete_page_set",
                Area::PageSets,
                Access::Delete,
                "Delete a page set and its widgets.",
                "Deletes one page set with all its widgets.",
                page_set(json!({}), &["report_id", "page_set_id"]),
            ),
            delete_page_set,
        ),
        Tool::edit(
            ToolSpec::action(
                "add_widgets",
                Area::PageSets,
                Access::Create,
                "Add widgets to a page set.",
                "Adds widgets to a page set. Ids are given by the app.",
                page_set(widgets(WIDGET_FORM), &["report_id", "page_set_id", "widgets"]),
            ),
            add_widgets,
        ),
        Tool::edit(
            ToolSpec::action(
                "edit_widgets",
                Area::PageSets,
                Access::Edit,
                "Change widgets of a page set.",
                "Changes widgets. Each change is {\"id\"} with any of frame, z_index, visible, locked and config. The settings given in config replace those settings and leave the others; null clears one.",
                page_set(widgets("The changes, one object for each widget."), &["report_id", "page_set_id", "widgets"]),
            ),
            edit_widgets,
        ),
        Tool::edit(
            ToolSpec::action(
                "delete_widgets",
                Area::PageSets,
                Access::Delete,
                "Delete widgets from a page set.",
                "Deletes widgets from a page set.",
                page_set(json!({ "widget_ids": { "type": "array", "items": { "type": "string" } } }), &["report_id", "page_set_id", "widget_ids"]),
            ),
            delete_widgets,
        ),
    ]
}
