//! Reading page layouts: page sets, their widgets and what is wrong with them.

use akhsia_ai::tools::{Area, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Tool, describe_name, object, report_property};
use crate::state::report_layout_validation::{validate_page_layout_with_references, validate_report_for_save};
use crate::state::{OpenReportState, PageDefinitionV1, PageLayoutV1};

#[derive(Deserialize)]
struct ForReport {
    report_id: u64,
}

#[derive(Deserialize)]
struct ForPageSet {
    report_id: u64,
    page_set_id: String,
}

fn for_report() -> Value {
    object(json!({ "report_id": report_property() }), &["report_id"])
}

pub(crate) fn page_set_property() -> Value {
    json!({ "type": "string", "description": "The id of a page set, from list_page_sets." })
}

pub(crate) fn layout_of(report: &OpenReportState) -> Result<&PageLayoutV1, String> {
    report.report.page_layout.as_ref().ok_or_else(|| format!("Report {} has no page layout yet.", describe_name(report)))
}

pub(crate) fn find_page_set<'a>(report: &'a OpenReportState, id: &str) -> Result<(&'a PageLayoutV1, &'a PageDefinitionV1), String> {
    let layout = layout_of(report)?;
    layout
        .page_definitions
        .iter()
        .find(|page| page.id == id)
        .map(|page| (layout, page))
        .ok_or_else(|| format!("Report {} has no page set with id {id}. Use list_page_sets.", describe_name(report)))
}

fn page_set_facts(report: &OpenReportState, layout: &PageLayoutV1, page: &PageDefinitionV1) -> Value {
    let query = page
        .query_uuid()
        .and_then(|uuid| report.report.queries_for_storage().into_iter().find(|query| query.query_uuid == uuid));
    json!({
        "page_set_id": page.id,
        "name": page.name,
        "query_id": query.as_ref().map(|query| query.query_uuid.to_string()),
        "query_name": query.map(|query| query.name),
        "width_points": page.width,
        "height_points": page.height,
        "widget_count": layout.objects.iter().filter(|object| object.page_id == page.id).count(),
    })
}

pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::view(
            ToolSpec::view(
                "list_page_sets",
                Area::PageSets,
                "List the page sets of an open report.",
                "Lists the page sets of a report in order: each repeats its pages for the rows of one query.",
                for_report(),
            ),
            |context, input: ForReport| {
                let report = context.report(input.report_id)?;
                let layout = layout_of(report)?;
                let sets: Vec<Value> = layout.page_definitions.iter().map(|page| page_set_facts(report, layout, page)).collect();
                Ok(json!({ "page_sets": sets }))
            },
        ),
        Tool::view(
            ToolSpec::view(
                "get_page_set",
                Area::PageSets,
                "Read the page setup and widgets of a page set.",
                "Returns the page setup of one page set and all of its widgets, in the form they are saved in.",
                object(json!({ "report_id": report_property(), "page_set_id": page_set_property() }), &["report_id", "page_set_id"]),
            ),
            |context, input: ForPageSet| {
                let report = context.report(input.report_id)?;
                let (layout, page) = find_page_set(report, &input.page_set_id)?;
                let mut facts = page_set_facts(report, layout, page);
                facts["page_setup"] = json!(page.setup.as_ref().unwrap_or(&layout.page_setup));
                facts["widgets"] = json!(layout.objects.iter().filter(|object| object.page_id == page.id).collect::<Vec<_>>());
                super::hide_folders(&mut facts);
                Ok(facts)
            },
        ),
        Tool::view(
            ToolSpec::view(
                "validate_page_set",
                Area::PageSets,
                "Check a report's page layout for problems.",
                "Checks the page layout of a report and returns what is wrong with it, if anything.",
                for_report(),
            ),
            |context, input: ForReport| {
                let report = context.report(input.report_id)?;
                let layout = layout_of(report)?;
                let queries: Vec<uuid::Uuid> = report.report.queries_for_storage().iter().map(|query| query.query_uuid).collect();
                let mut problems = validate_page_layout_with_references(layout, &report.report.assets, &report.report.attachments, &queries);
                problems.extend(validate_report_for_save(&report.report.page_layout, &report.report.attachments));
                let problems: Vec<Value> = problems.into_iter().map(|problem| json!({ "field": problem.field, "problem": problem.message })).collect();
                Ok(json!({ "valid": problems.is_empty(), "problems": problems }))
            },
        ),
    ]
}
