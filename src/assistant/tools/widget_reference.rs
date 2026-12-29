//! What the assistant is told about page widgets: every setting each kind takes, and a sample of each. The lists of
//! values come from the application's own types and tables, and the tests read every sample back as a widget.

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::chart_style::{self, StyleKind, StyleOption};
use crate::state::{
    ChartRankV1, ChartSliceOrderV1, ChartSummaryV1, ChartTypeV1, ChartYAxisV1, LengthV1, PageFrameV1, PageObjectKindV1,
    RectV1, SeriesLimitV1,
};

pub(super) const WIDGET_TYPES: [&str; 7] = ["text_frame", "current_date", "line", "query_table", "chart", "image_frame", "watermark"];

pub(super) const WIDGET_FORM: &str = "A widget is {\"type\", \"frame\", \"config\"}. Optional: z_index (higher is drawn on top), visible, locked. Ids are given by the application. See get_widget_reference with a type, and for a chart also a chart_type.";

/// The id a sample gives where the id of a report query belongs.
pub(super) const SAMPLE_QUERY: &str = "<query_id from list_queries>";

/// The settings every widget has, and the shapes that several settings share.
fn common() -> Value {
    json!({
        "frame": "{x, y, width, height}: where the widget is, each a length. x and y are its top left corner, measured from the top left corner of the page. To stay inside the margins, take them from the page setup shown by get_page_set.",
        "length": "{\"value\": number, \"unit\": \"pt\"|\"in\"|\"mm\"}. 72 pt = 1 in.",
        "color": "\"#rrggbb\", or \"#rrggbbaa\" with opacity.",
        "text_style": "{font_family, font_size (a length), bold, italic, underline, color, alignment: left|center|right}.",
        "stroke": "{color, width (a length), dash: solid|dashed|dotted, dash_length (a length, optional), alpha: 0 to 255, optional}. color, width and dash are required.",
        "changing": "edit_widgets replaces each setting of config that you give, as a whole, and leaves the others. To change one series or one style option, give the whole series list or style map with the change in it.",
    })
}

fn length(points: f64) -> Value {
    json!({ "value": points, "unit": "pt" })
}

fn field(name: &str) -> Value {
    json!({ "kind": "field", "source_id": null, "name": name })
}

fn default_config(kind: &str) -> Value {
    let frame = PageFrameV1::from_top_left_rect(RectV1::new(
        LengthV1::points(36.0),
        LengthV1::points(96.0),
        LengthV1::points(300.0),
        LengthV1::points(200.0),
    ));
    PageObjectKindV1::load(kind, None, &frame).0.config_value().unwrap_or_default()
}

/// A widget as `add_widgets` takes it, with `settings` in place of the defaults.
fn widget(kind: &str, settings: Value) -> Value {
    let mut config = default_config(kind);
    if let (Some(config), Value::Object(settings)) = (config.as_object_mut(), settings) {
        config.extend(settings);
    }
    json!({ "type": kind, "frame": { "x": length(36.0), "y": length(96.0), "width": length(300.0), "height": length(200.0) }, "config": config })
}

fn text_style(size: f64) -> Value {
    json!({ "font_family": "Sans", "font_size": length(size), "bold": false, "italic": false, "underline": false, "color": "#111111", "alignment": "left" })
}

fn stroke() -> Value {
    json!({ "color": "#444444", "width": length(1.0), "dash": "solid" })
}

/// A sample of each kind of widget other than a chart, using every setting it has where that makes sense.
fn sample(kind: &str) -> Value {
    match kind {
        "text_frame" => widget(kind, json!({
            "runs": [{ "kind": "literal", "value": "Sales for " }, { "kind": "report_title" }],
            "style": text_style(14.0), "background_color": "#f4f4f4", "border": stroke(), "overflow": "clip",
        })),
        "current_date" => widget(kind, json!({ "format": "YYYY-MM-DD HH:mm", "style": text_style(10.0), "background_color": "#ffffff", "border": stroke(), "overflow": "clip" })),
        "line" => widget(kind, json!({ "start": { "x": length(36.0), "y": length(196.0) }, "end": { "x": length(336.0), "y": length(196.0) }, "stroke": stroke() })),
        "query_table" => widget(kind, json!({
            "query_name": SAMPLE_QUERY,
            "table": {
                "columns": [{
                    "id": "column-1", "source": field("total"), "label": "Total", "visible": true, "width": 120.0,
                    "format": { "data_type": "number", "format": { "mode": "number", "template": "#,##0.00", "currency": "", "timezone": "", "pattern": "" } },
                    "header_style": { "enabled": true, "style": { "font_family": null, "size_pt": 10.0, "bold": true, "italic": false, "underline": false, "text_color": "#111111", "background_color": "#eeeeee", "alignment": "right" } },
                }],
                "header_height": 22.0, "row_height": 18.0, "background_color": "#ffffff",
                "borders": { "outer": stroke(), "between_columns": null, "header_body": stroke(), "between_rows": null },
            },
        })),
        "image_frame" => widget(kind, json!({
            "source": { "source_type": "embedded", "attachment_hash": "<copied from an image widget of the report>" },
            "fit_mode": "contain", "opacity_percent": 100, "background_color": "#ffffff",
        })),
        "watermark" => widget(kind, json!({ "preset": "custom", "text": "Internal", "style": text_style(30.0), "repeat": true })),
        _ => chart_sample(ChartTypeV1::Pie),
    }
}

fn chart_sample(chart: ChartTypeV1) -> Value {
    let roles: Map<String, Value> = chart
        .roles()
        .iter()
        .filter(|role| role.required)
        .map(|role| {
            // Columns that hold the labels, and ones that hold the numbers.
            let column = match role.id {
                "values" | "size" => "total",
                "rows" => "year",
                "categories" if chart == ChartTypeV1::Scatter => "quantity",
                _ => "region",
            };
            (role.id.to_owned(), json!([field(column)]))
        })
        .collect();
    let mut series = json!({ "id": "series-1", "query_id": SAMPLE_QUERY, "roles": roles });
    let summary = chart.default_summary();
    if !summary.is_default() {
        series["summary"] = json!(summary);
    }
    widget("chart", json!({ "chart_type": chart, "series": [series], "style": { "title.text": "Totals by region" } }))
}

fn choices<T: Serialize>(all: &[T]) -> Value {
    json!(all)
}

/// The ways a series can combine the rows that share a category or slice.
fn summaries() -> String {
    ChartSummaryV1::ALL.iter().filter_map(|summary| serde_json::to_value(summary).ok()?.as_str().map(str::to_owned)).collect::<Vec<_>>().join(", ")
}

/// Added to the refusal of a chart with a setting that is not valid, so that the right one can be found.
pub(super) fn chart_settings_in_short() -> String {
    format!(
        "A series takes id, name, query_id, roles, summary, filters, formats, entries, entry_limit, rank_by, slice_order, y_axis, hidden and style. A column in roles takes only kind, name and source_id. To count, add up or average rows, set summary on the series (one of {}). A name that is unknown does not mean the thing cannot be done: see get_widget_reference with type \"chart\" and the chart_type.",
        summaries()
    )
}

fn column_format() -> Value {
    json!({
        "about": "{\"data_type\", \"format\"}. Leave format out to use the application's setting for the type. data_type autodetect takes none.",
        "number": "{mode: as_is|number|currency|percentage|epoch_seconds|epoch_milliseconds, template such as \"#,##0.00\", currency such as \"USD\", timezone and pattern (for the epoch modes)}",
        "date, time, date_time": "{mode: system} or {mode: preset|custom, pattern such as \"YYYY-MM-DD\"}",
        "duration": "{mode: as_is|preset|custom, template, source_unit: milliseconds|seconds|minutes|hours|days}",
        "boolean": "{mode: as_is|true_false|yes_no} or {mode: custom, true_label, false_label}",
        "string": "{case: as_is|upper|lower|title, trim}",
    })
}

fn series_settings() -> Value {
    json!({
        "id": "Required, unique within the chart.",
        "name": "Replaces the name the series gets from its data.",
        "query_id": "The report query the series reads.",
        "roles": "Role id to a list of {\"kind\": \"field\", \"source_id\": null, \"name\": column name}. Nothing else goes on a column. The roles of each chart type are listed under chart_types.",
        "summary": { "about": "How the rows that share a category or slice are combined. as_is draws every row, and is what you get by leaving it out. count is the number of rows, and works on any column. A pie usually needs sum or count.", "values": choices(&ChartSummaryV1::ALL) },
        "slice_order": { "about": "The order of the slices of a pie.", "values": choices(&ChartSliceOrderV1::ALL) },
        "entry_limit": "How many slices, lines or bars are drawn, the best ones by rank_by. 0 draws all.",
        "rank_by": { "values": choices(&ChartRankV1::ALL) },
        "y_axis": { "about": "The value axis the series is drawn against.", "values": choices(&ChartYAxisV1::ALL) },
        "filters": "A list of {column (as in roles), mode: only|except, values: [text], rules: optional}. A blank is the value \"(blank)\". To keep every row that passes some rules, use mode except with no values. rules is {any: true when one rule is enough, rules: [...]}, each rule being {type: text, op: equals|not_equals|contains|not_contains|starts_with|ends_with, value, ignore_case}, {type: number, op: equals|not_equals|greater|less|between, value, upper, low_inclusive, high_inclusive}, {type: date, op: equals|before|after|between|today|yesterday|tomorrow|this_week|last_week|next_week|this_month|last_month|next_month|this_quarter|last_quarter|next_quarter|this_year|last_year|next_year|year_to_date|day_of_week|month|day_of_month, from, to, number}, {type: time, op: equals|not_equals|greater|less|between, from, to}, {type: blank, blank} or {type: boolean, value}.",
        "formats": { "about": "Role id to how that role's values are shown.", "form": column_format() },
        "entries": "How single entries differ: entry name (the group values joined with \" \u{b7} \", or the slice's label) to {name, hidden, color, style}.",
        "style": "How the series' lines are drawn, by the ids under series_style_options.",
        "hidden": "true leaves the series out of the chart.",
        "color": "Left over from older reports. Use entries to colour single entries.",
    })
}

fn describe_option(option: &StyleOption) -> Value {
    let value = match option.kind {
        StyleKind::Toggle { default } => format!("true or false, normally {default}"),
        StyleKind::Text => String::from("text"),
        StyleKind::Choice { choices, default } => {
            let values: Vec<String> = choices.iter().map(|(value, _)| format!("\"{value}\"")).collect();
            format!("one of {}, normally \"{default}\"", values.join(", "))
        }
        StyleKind::Number { min, max, default, .. } => format!("a number from {min} to {max}, normally {default}"),
        StyleKind::OptionalNumber { .. } => String::from("a number; leave out for automatic"),
        StyleKind::Color => String::from("a color"),
        StyleKind::Segments => String::from("a list of {at: where the segment starts (leave out for the first), color: optional}"),
    };
    let hint = if option.hint.is_empty() { String::new() } else { format!(" {}.", option.hint.trim_end_matches('.')) };
    json!(format!("{}: {}.{hint} Value: {value}.", option.group, option.label))
}

fn options<'a>(found: impl Iterator<Item = &'a StyleOption>) -> Value {
    Value::Object(found.map(|option| (option.id.to_owned(), describe_option(option))).collect())
}

/// The style options of one chart type, by the map they go in.
fn style_options(chart: ChartTypeV1) -> (Value, Value) {
    let of_parts = chart.components().iter().flat_map(|component| chart_style::options_for(*component, chart));
    let style = options(chart_style::chart_options_for(chart).chain(of_parts).chain(chart_style::series_wide_options_for(chart)));
    (style, options(chart_style::series_options_for(chart).into_iter()))
}

fn describe_chart_type(chart: ChartTypeV1) -> Value {
    json!({
        "chart_type": chart,
        "series": if chart.series_limit() == SeriesLimitV1::One { "exactly one" } else { "one or more" },
        "usual_summary": chart.default_summary(),
        "roles": chart.roles().iter().map(|role| json!({
            "role": role.id,
            "for": role.hint,
            "required": role.required,
            "numbers_only": role.column == crate::state::RoleColumnV1::Numeric,
            "several_columns": role.multiple,
        })).collect::<Vec<_>>(),
    })
}

fn settings(kind: &str) -> Value {
    let overflow = "clip|visible: what happens to text that does not fit.";
    match kind {
        "text_frame" => json!({
            "runs": "Required. A list of parts joined into one text: {kind: literal, value}, {kind: report_title}, {kind: generated_date} (its format is not applied; for a date format of your choice use a current_date widget), {kind: database_name, query_id} or {kind: page_number, format: decimal|plain_numbers|roman_lower|roman_upper, include_set_name, include_total}.",
            "style": "A text_style.", "background_color": "A color, optional.", "border": "A stroke, optional.", "overflow": overflow,
        }),
        "current_date" => json!({
            "format": "A date pattern such as \"YYYY-MM-DD HH:mm\" or \"MMMM D, YYYY\", optional.",
            "style": "A text_style.", "background_color": "A color, optional.", "border": "A stroke, optional.", "overflow": overflow,
        }),
        "line" => json!({
            "start": "{x, y}, each a length, measured on the page. Keep it matching the frame.",
            "end": "{x, y}, as start.", "stroke": "A stroke.",
        }),
        "query_table" => json!({
            "query_name": "The query_id of the query the table shows. (The setting is called query_name.)",
            "table": {
                "columns": "A list of columns. Leave it empty for a query that has results: the columns are then filled in. Each column: {id (unique), source: {kind: field, source_id: null, name: column name} or {kind: expression, expression}, label, visible, width (a number of points), format (see column_format), header_style, body_style}.",
                "header_style, body_style": "{enabled: false to use the application's style, style: {font_family or null, size_pt or null, bold, italic, underline, text_color, background_color, alignment: left|center|right}}.",
                "column_format": column_format(),
                "borders": "{outer, between_columns, header_body, between_rows}, each a stroke or null.",
                "header_height": "A number of points.", "row_height": "A number of points.", "background_color": "A color, optional.",
            },
        }),
        "image_frame" => json!({
            "source": "Required. Only an image the report already holds: {source_type: embedded, attachment_hash} copied from another image widget. Files cannot be linked.",
            "fit_mode": "none|fill|contain|cover", "opacity_percent": "0 to 100.", "background_color": "A color, optional.",
            "render": "{dpi, method: {method: normal}, {method: grayscale, levels}, {method: dither, algorithm: floyd_steinberg|atkinson|ordered, color, palette_colors}, {method: halftone, lpi, angle_degrees, shape: round|square|line, ink_color} or {method: newsprint, lpi, dot_gain_percent, misregistration_percent, paper_tone, color}}, optional.",
        }),
        "watermark" => json!({
            "preset": "confidential|draft|internal_use_only|for_review|do_not_distribute|sample|specimen|proof|uncontrolled_copy|preliminary|rejected|approved|final|private|sensitive|custom",
            "text": "The text, used with preset custom.", "style": "A text_style. Give the color some transparency, as #rrggbbaa.",
            "repeat": "true tiles it across the page.",
        }),
        _ => json!({
            "chart_type": "One of those under chart_types.",
            "series": "A list; each takes the settings under series_settings. Counting, adding up or averaging is done by the series' summary, not by the query or the column. Column names come from get_result_columns.",
            "style": "Option id to value, only for what differs from the normal look. Ask for this reference with a chart_type to get the ids. The title is title.text.",
            "series_style": "How lines are drawn where a series does not say otherwise, by the ids under series_style_options.",
            "background_color": "A color, optional.", "border": "A stroke, optional.",
        }),
    }
}

/// The paper, direction and margins of a page set.
fn page_setup() -> Value {
    json!({
        "about": "The page_setup of create_page_set, edit_page_set and templates. Give all of it. Widgets are not moved or resized when it changes.",
        "paper_size": "{kind: letter|legal|tabloid|executive|statement|a3|a4|a5|a6|b4|b5} or {kind: custom, width, height} with lengths. tabloid is 11 x 17 in.",
        "orientation": "portrait|landscape",
        "unit_system": "us_customary|metric",
        "margins": "{top, right, bottom, left}, each a length.",
        "background_color": "A color, optional.",
        "sample": sample_page_setup(),
        "usable_area": "x from the left margin to the page width less the right margin; y the same with top and bottom. Tabloid landscape is 1224 x 792 pt.",
    })
}

fn sample_page_setup() -> Value {
    let inch = json!({ "value": 0.5, "unit": "in" });
    json!({ "paper_size": { "kind": "tabloid" }, "orientation": "landscape", "unit_system": "us_customary", "margins": { "top": inch, "right": inch, "bottom": inch, "left": inch } })
}

/// What can be said about one kind of widget, and for a chart about one type of it.
pub(super) fn reference(kind: &str, chart: Option<ChartTypeV1>) -> Value {
    let mut reference = json!({
        "type": kind,
        "settings": settings(kind),
        "default_config": default_config(kind),
        "sample": chart.map_or_else(|| sample(kind), chart_sample),
    });
    if kind == "chart" {
        reference["series_settings"] = series_settings();
        match chart {
            Some(chart) => {
                reference["chart_types"] = json!([describe_chart_type(chart)]);
                let (style, series) = style_options(chart);
                reference["style_options"] = style;
                reference["series_style_options"] = series;
                reference["other_style_ids"] = json!(
                    "On charts with axes: axes.<name> sets x_axis.<name> and y_axis.<name> together; y_axis_right.<name> is y_axis.<name> for the right axis; on a scatter chart x_value.<name> is y_axis.<name> for the scale along the bottom."
                );
            }
            None => reference["chart_types"] = json!(ChartTypeV1::all().iter().map(|chart| describe_chart_type(*chart)).collect::<Vec<_>>()),
        }
    }
    reference
}

/// The answer to `get_widget_reference`.
pub(super) fn answer(kind: Option<&str>, chart: Option<&str>) -> Result<Value, String> {
    let chart = chart
        .map(|name| {
            serde_json::from_value::<ChartTypeV1>(json!(name)).map_err(|_| {
                let known: Vec<Value> = ChartTypeV1::all().iter().map(|chart| json!(chart)).collect();
                format!("\"{name}\" is not a chart type. The types are: {}.", Value::Array(known))
            })
        })
        .transpose()?;
    match kind.or(chart.map(|_| "chart")) {
        Some(kind) if WIDGET_TYPES.contains(&kind) => {
            Ok(json!({ "widget": reference(kind, chart.filter(|_| kind == "chart")), "common": common(), "form": WIDGET_FORM }))
        }
        Some(kind) => Err(format!("\"{kind}\" is not a kind of widget. The kinds are: {}.", WIDGET_TYPES.join(", "))),
        None => Ok(json!({
            "widgets": WIDGET_TYPES.map(|kind| json!({ "type": kind, "sample": sample(kind) })),
            "chart_types": ChartTypeV1::all().iter().map(|chart| json!(chart)).collect::<Vec<_>>(),
            "common": common(),
            "page_setup": page_setup(),
            "form": WIDGET_FORM,
            "more": "Ask again with a type for every setting of that kind, and with a chart_type for the roles, style options and a sample of that chart.",
        })),
    }
}

/// The option a style id stands for, including the ids that stand for another axis' option.
fn option_for(id: &str) -> Option<&'static StyleOption> {
    chart_style::option(id).or_else(|| {
        let (prefix, name) = id.split_once('.')?;
        let axis = |axis: &str| chart_style::option(&format!("{axis}.{name}"));
        match prefix {
            "y_axis_right" | "x_value" => axis("y_axis"),
            "axes" => axis("x_axis").or_else(|| axis("y_axis")),
            _ => None,
        }
    })
}

/// The style maps of a chart's config, each with where it is.
fn style_maps(config: &Value) -> Vec<(String, &Map<String, Value>)> {
    let mut maps = Vec::new();
    for name in ["style", "series_style"] {
        if let Some(map) = config.get(name).and_then(Value::as_object) {
            maps.push((name.to_owned(), map));
        }
    }
    for (index, series) in config.get("series").and_then(Value::as_array).into_iter().flatten().enumerate() {
        if let Some(map) = series.get("style").and_then(Value::as_object) {
            maps.push((format!("series.{index}.style"), map));
        }
        for (entry, value) in series.get("entries").and_then(Value::as_object).into_iter().flatten() {
            if let Some(map) = value.get("style").and_then(Value::as_object) {
                maps.push((format!("series.{index}.entries.{entry}.style"), map));
            }
        }
    }
    maps
}

/// Refuses style options that a chart widget would silently ignore. Whatever `old` already had is left alone.
pub(super) fn check_chart_style(widget: &Value, old: Option<&Value>) -> Result<(), String> {
    if widget["type"] != "chart" {
        return Ok(());
    }
    let kept: Vec<(String, &Map<String, Value>)> = old.map(|old| style_maps(&old["config"])).unwrap_or_default();
    for (place, map) in style_maps(&widget["config"]) {
        for (id, value) in map {
            if kept.iter().any(|(_, old)| old.get(id) == Some(value)) {
                continue;
            }
            let Some(option) = option_for(id) else {
                return Err(format!(
                    "There is no chart style option named {id} (in {place}), so it would do nothing. Ask get_widget_reference with the chart_type for the option ids."
                ));
            };
            let wrong = match option.kind {
                StyleKind::Toggle { .. } => !value.is_boolean(),
                StyleKind::Choice { choices, .. } => !value.as_str().is_some_and(|value| choices.iter().any(|(choice, _)| *choice == value)),
                StyleKind::Number { .. } | StyleKind::OptionalNumber { .. } => !value.is_number(),
                StyleKind::Text | StyleKind::Color => !value.is_string(),
                StyleKind::Segments => !value.is_array(),
            };
            if wrong {
                return Err(format!("The chart style option {id} (in {place}) cannot be {value}. {}", describe_option(option).as_str().unwrap_or_default()));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::page_edits::read_widget;
    use super::*;

    /// A sample as it is after the application has given it its ids.
    fn read(mut widget: Value) {
        widget["id"] = json!("widget-1");
        widget["page_id"] = json!("page-1");
        let text = widget.to_string().replace(SAMPLE_QUERY, &uuid::Uuid::new_v4().to_string());
        let widget: Value = serde_json::from_str(&text).unwrap();
        read_widget(&widget).unwrap_or_else(|reason| panic!("{reason}\n{widget}"));
        check_chart_style(&widget, None).unwrap();
    }

    #[test]
    fn every_sample_is_a_widget_and_every_default_setting_is_documented() {
        for kind in WIDGET_TYPES {
            read(sample(kind));
            let documented = settings(kind);
            for key in default_config(kind).as_object().unwrap().keys().filter(|key| *key != "version") {
                assert!(documented.get(key).is_some(), "{kind}: {key} is not documented");
            }
            for key in sample(kind)["config"].as_object().unwrap().keys().filter(|key| *key != "version") {
                assert!(documented.get(key).is_some(), "{kind}: {key} is not documented");
            }
        }
    }

    #[test]
    fn every_chart_type_has_a_sample_and_options_that_are_accepted() {
        for chart in ChartTypeV1::all() {
            read(chart_sample(*chart));
            let (style, series) = style_options(*chart);
            assert!(style.as_object().unwrap().contains_key("title.text"), "{chart:?}");
            for (id, _) in style.as_object().unwrap().iter().chain(series.as_object().unwrap()) {
                assert!(option_for(id).is_some(), "{id}");
            }
        }
    }

    #[test]
    fn every_chart_sample_draws_something_from_its_columns() {
        use crate::formatting::DataKind;
        use crate::state::{QueryResult, ResultCell, ResultColumn, ResultRow};
        let column = |name: &str, kind| ResultColumn { name: name.into(), source: None, kind };
        let columns = vec![column("region", DataKind::Text), column("year", DataKind::Text), column("total", DataKind::Number), column("quantity", DataKind::Number)];
        let rows = [["north", "2025", "10", "1"], ["south", "2026", "32", "4"]]
            .map(|row| ResultRow { values: row.map(|value| ResultCell::value(value.into())).to_vec() })
            .to_vec();
        let result = QueryResult { columns, rows: rows.into(), row_count: 2 };
        for chart in ChartTypeV1::all() {
            let mut sample = chart_sample(*chart);
            sample["id"] = json!("widget-1");
            sample["page_id"] = json!("page-1");
            sample["config"]["series"][0]["query_id"] = json!(uuid::Uuid::new_v4().to_string());
            let PageObjectKindV1::Chart(object) = read_widget(&sample).unwrap().kind else { panic!("not a chart") };
            let result_of = |_: &str| Some(&result);
            // The problems are only worked out, and only shown, for a chart that has nothing to draw.
            let drawn = crate::chart_data::chart_input(&object, &result_of);
            assert!(drawn.is_some(), "{chart:?}: {:?}", crate::chart_data::chart_problems(&object, &result_of));
        }
    }

    /// The lists of values written out in the reference, each put where it belongs in a widget.
    #[test]
    fn every_value_the_reference_lists_is_accepted() {
        let accept = |kind: &str, change: &dyn Fn(&mut Value)| {
            let mut widget = sample(kind);
            change(&mut widget["config"]);
            read(widget);
        };
        for preset in "confidential|draft|internal_use_only|for_review|do_not_distribute|sample|specimen|proof|uncontrolled_copy|preliminary|rejected|approved|final|private|sensitive|custom".split('|') {
            accept("watermark", &|config| config["preset"] = json!(preset));
        }
        for run in [json!({"kind": "report_title"}), json!({"kind": "generated_date", "format": null}), json!({"kind": "database_name", "query_id": SAMPLE_QUERY})] {
            accept("text_frame", &|config| config["runs"] = json!([run]));
        }
        for format in ["decimal", "plain_numbers", "roman_lower", "roman_upper"] {
            accept("text_frame", &|config| config["runs"] = json!([{"kind": "page_number", "format": format, "include_set_name": true, "include_total": true}]));
        }
        for mode in ["none", "fill", "contain", "cover"] {
            accept("image_frame", &|config| config["fit_mode"] = json!(mode));
        }
        for method in [
            json!({"method": "normal"}),
            json!({"method": "grayscale", "levels": 16}),
            json!({"method": "dither", "algorithm": "atkinson", "color": true, "palette_colors": 8}),
            json!({"method": "halftone", "lpi": 90.0, "angle_degrees": 30.0, "shape": "line", "ink_color": "#000000"}),
            json!({"method": "newsprint", "lpi": 80.0, "dot_gain_percent": 10.0, "misregistration_percent": 5.0, "paper_tone": "#eeeeee", "color": false}),
        ] {
            accept("image_frame", &|config| config["render"] = json!({"dpi": 150, "method": method}));
        }
        let formats = |data_type: &str, format: Value| json!({"data_type": data_type, "format": format});
        let mut columns = Vec::new();
        for mode in ["as_is", "number", "currency", "percentage", "epoch_seconds", "epoch_milliseconds"] {
            columns.push(formats("number", json!({"mode": mode, "template": "#,##0.00", "currency": "USD", "timezone": "", "pattern": ""})));
        }
        for data_type in ["date", "time", "date_time"] {
            columns.push(formats(data_type, json!({"mode": "system"})));
            columns.push(formats(data_type, json!({"mode": "custom", "pattern": "YYYY"})));
        }
        for unit in ["milliseconds", "seconds", "minutes", "hours", "days"] {
            columns.push(formats("duration", json!({"mode": "as_is", "template": "", "source_unit": unit})));
        }
        for mode in ["as_is", "true_false", "yes_no"] {
            columns.push(formats("boolean", json!({"mode": mode})));
        }
        columns.push(formats("boolean", json!({"mode": "custom", "true_label": "Y", "false_label": "N"})));
        for case in ["as_is", "upper", "lower", "title"] {
            columns.push(formats("string", json!({"case": case, "trim": true})));
        }
        for format in columns {
            accept("query_table", &|config| config["table"]["columns"][0]["format"] = format.clone());
        }
        accept("query_table", &|config| config["table"]["columns"][0]["source"] = json!({"kind": "expression", "expression": "1 + 1"}));
        let mut rules = vec![json!({"type": "blank", "blank": true}), json!({"type": "boolean", "value": true})];
        for op in "equals|not_equals|contains|not_contains|starts_with|ends_with".split('|') {
            rules.push(json!({"type": "text", "op": op, "value": "a", "ignore_case": true}));
        }
        for op in "equals|not_equals|greater|less|between".split('|') {
            rules.push(json!({"type": "number", "op": op, "value": 1.0, "upper": 2.0, "low_inclusive": true, "high_inclusive": true}));
            rules.push(json!({"type": "time", "op": op, "from": "10:00", "to": "11:00"}));
        }
        for op in "equals|before|after|between|today|yesterday|tomorrow|this_week|last_week|next_week|this_month|last_month|next_month|this_quarter|last_quarter|next_quarter|this_year|last_year|next_year|year_to_date|day_of_week|month|day_of_month".split('|') {
            rules.push(json!({"type": "date", "op": op, "from": "2026-01-01", "to": "2026-02-01", "number": 1}));
        }
        for rule in rules {
            accept("chart", &|config| config["series"][0]["filters"] = json!([{"column": field("region"), "mode": "except", "values": [], "rules": {"any": true, "rules": [rule]}}]));
        }
        for paper in "letter|legal|tabloid|executive|statement|a3|a4|a5|a6|b4|b5".split('|') {
            let mut setup = sample_page_setup();
            setup["paper_size"] = json!({ "kind": paper });
            super::super::page_edits::page_setup(&setup).unwrap_or_else(|reason| panic!("{paper}: {reason}"));
        }
        let mut custom = sample_page_setup();
        custom["paper_size"] = json!({"kind": "custom", "width": length(500.0), "height": length(400.0)});
        super::super::page_edits::page_setup(&custom).unwrap();
    }

    /// Every answer goes into the conversation, which a small local model has little room for.
    #[test]
    fn no_answer_of_the_reference_is_very_long() {
        let length = |kind: Option<&str>, chart: Option<&str>| answer(kind, chart).unwrap().to_string().len();
        let overview = length(None, None);
        assert!(overview < 16_000, "overview: {overview}");
        for chart in ChartTypeV1::all() {
            let name = json!(chart);
            let length = length(Some("chart"), name.as_str());
            assert!(length < 32_000, "{chart:?}: {length}");
        }
    }

    #[test]
    fn every_series_setting_is_documented() {
        let full: crate::state::ChartSeriesV1 = serde_json::from_value(json!({
            "id": "s", "name": "n", "query_id": "q", "roles": { "values": [field("a")] }, "summary": "count",
            "filters": [{ "column": field("a"), "mode": "except", "values": [], "rules": { "any": true, "rules": [{ "type": "blank", "blank": true }] } }],
            "formats": { "values": { "data_type": "number" } }, "entries": { "a": { "hidden": true } }, "entry_limit": 3,
            "y_axis": "right", "rank_by": "total", "slice_order": "as_in_data", "hidden": true, "color": "#000000", "style": { "series.smooth": true },
        }))
        .unwrap();
        let documented = series_settings();
        for key in serde_json::to_value(full).unwrap().as_object().unwrap().keys() {
            assert!(documented.get(key).is_some(), "{key} is not documented");
        }
    }

    #[test]
    fn style_options_that_would_do_nothing_are_refused() {
        let chart = |config: Value| json!({ "type": "chart", "config": config });
        assert!(check_chart_style(&chart(json!({"style": {"title": "x"}})), None).unwrap_err().contains("no chart style option named title"));
        assert!(check_chart_style(&chart(json!({"style": {"legend.show": "yes"}})), None).is_err());
        assert!(check_chart_style(&chart(json!({"series": [{"style": {"nope": 1}}]})), None).is_err());
        let old = chart(json!({"style": {"from.the.future": 1}}));
        check_chart_style(&old, Some(&old)).unwrap();
        check_chart_style(&chart(json!({"style": {"axes.line_color": "#000000", "legend.show": false}})), None).unwrap();
        check_chart_style(&json!({"type": "text_frame", "config": {"style": {"bold": true}}}), None).unwrap();
    }
}
