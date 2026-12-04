//! Reading open reports: their settings, queries, prompts and the columns of their results.

use akhsia_ai::agent::{ChangeLine, Detail};
use akhsia_ai::tools::{Access, Area, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

use super::changes::{QueryValue, ReportQueryValue, ReportValue};
use super::queries::{checked, find_connection};
use super::{Action, Context, Edit, Outcome, Plan, Target, Tool, change_list, describe_name, name, object, preview, report_property, text};
use crate::state::{OpenReportState, QueryPart, ReportLayout, ReportQuery};

#[derive(Deserialize)]
struct ForReport {
    report_id: u64,
}

#[derive(Deserialize)]
struct ForQuery {
    report_id: u64,
    query_id: String,
}

fn for_report() -> Value {
    object(json!({ "report_id": report_property() }), &["report_id"])
}

fn for_query() -> Value {
    object(
        json!({ "report_id": report_property(), "query_id": { "type": "string", "description": "The id of a query, from list_queries." } }),
        &["report_id", "query_id"],
    )
}

/// The query of a report with this id.
pub(crate) fn find_query(report: &OpenReportState, id: &str) -> Result<(usize, ReportQuery), String> {
    report
        .report
        .queries_for_storage()
        .into_iter()
        .enumerate()
        .find(|(_, query)| query.query_uuid.to_string() == id)
        .ok_or_else(|| format!("Report {} has no query with id {id}. Use list_queries.", describe_name(report)))
}

/// The SQL of a query as the report editor shows it, with prompts as `??name??`.
pub(crate) fn sql_of(query: &ReportQuery) -> String {
    if query.query_parts.is_empty() { query.query_text.clone() } else { QueryPart::render(&query.query_parts) }
}

/// What keeps a query from being run without the user's review.
pub(crate) fn safety_of(query: &ReportQuery) -> Vec<String> {
    // Prompts and the schema stand where a value or a name would.
    let sql: String = if query.query_parts.is_empty() {
        query.query_text.clone()
    } else {
        query
            .query_parts
            .iter()
            .map(|part| match part {
                QueryPart::Text { value } => value.clone(),
                QueryPart::Prompt { .. } => String::from("?"),
                QueryPart::SelectedSchema => String::from("selected_schema"),
            })
            .collect()
    };
    crate::ui::sql_execution_review_reasons(&query.sql_variant, &sql)
}

fn report_facts(report: &OpenReportState) -> Value {
    let definition = &report.report;
    json!({
        "report_id": report.id,
        "title": report.title(),
        "description": definition.description,
        "author": definition.author,
        "file_name": report.file_path.as_ref().and_then(|path| path.file_name()).map(|name| name.to_string_lossy()),
        "unsaved_changes": report.dirty,
        "layout": match definition.layout { ReportLayout::Table => "table", ReportLayout::Page => "page" },
        "flagged_unsafe": !definition.safe_mode,
        "connection": report.active_connection_name(),
        "schema": report.active_schema_name,
        "queries": definition.queries_for_storage().iter().map(|query| json!({ "query_id": query.query_uuid.to_string(), "name": query.name })).collect::<Vec<_>>(),
        "prompts": definition.prompts.iter().map(|prompt| prompt.variable_name.clone()).collect::<Vec<_>>(),
        "page_sets": definition.page_layout.as_ref().map_or(0, |layout| layout.page_definitions.len()),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditReport {
    report_id: u64,
    title: Option<String>,
    description: Option<String>,
    author: Option<String>,
}

/// The longest a title, description or author may be.
const MAX_DETAIL_CHARS: usize = 2000;

fn edit_report(context: &mut Context<'_>, input: EditReport) -> Result<Plan, String> {
    let report = context.report(input.report_id)?;
    let definition = &report.report;
    let mut lines = Vec::new();
    let mut after = Vec::new();
    for (label, old, new) in [
        ("Title", Some(definition.title.as_str()), &input.title),
        ("Description", definition.description.as_deref(), &input.description),
        ("Author", definition.author.as_deref(), &input.author),
    ] {
        let wanted = new.as_deref().map(str::trim);
        if wanted.is_some_and(|text| text.chars().count() > MAX_DETAIL_CHARS) {
            return Err(format!("{label} is longer than {MAX_DETAIL_CHARS} characters."));
        }
        // An empty text clears the field.
        let next = wanted.map_or(old, |text| (!text.is_empty()).then_some(text));
        if next != old {
            lines.push(ChangeLine::modified(label, old.unwrap_or("(none)"), next.unwrap_or("(none)")));
        }
        after.push(next.map(str::to_owned));
    }
    if lines.is_empty() {
        return Err(String::from("Nothing would change: the call gives no value that differs from the current one. Give title, description or author, with a new value. get_report shows the current values."));
    }
    let Some(title) = after[0].clone() else { return Err(String::from("A report needs a title.")) };
    let mut preview = preview("Allow report edit?", "Allow Report Edit", vec![
        text("The assistant wants to change the details of the report "),
        name(report.title()),
        text("."),
    ]);
    preview.details.push(change_list(lines));
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::report_details(input.report_id),
            label: format!("Details of the report \"{}\"", report.title()),
            after: Some(json!({ "title": title, "description": after[1], "author": after[2] })),
        }],
        result: json!({ "changed": true, "saved": false, "note": "The report has unsaved changes." }),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateReport {
    title: String,
    description: Option<String>,
    author: Option<String>,
    sql: String,
    query_name: Option<String>,
    connection: Option<String>,
    sql_dialect: Option<String>,
}

fn create_report(context: &mut Context<'_>, input: CreateReport) -> Result<Plan, String> {
    let state = context.app.state();
    let trimmed = |text: &Option<String>| text.as_deref().map(str::trim).filter(|text| !text.is_empty()).map(str::to_owned);
    let (title, description, author) = (input.title.trim().to_owned(), trimmed(&input.description), trimmed(&input.author));
    if title.is_empty() {
        return Err(String::from("A report needs a title."));
    }
    if [Some(&title), description.as_ref(), author.as_ref()].into_iter().flatten().any(|text| text.chars().count() > MAX_DETAIL_CHARS) {
        return Err(format!("The title, description and author are each at most {MAX_DETAIL_CHARS} characters."));
    }
    let connection = input.connection.as_deref().map(|name| find_connection(state, name)).transpose()?;
    let dialect = input
        .sql_dialect
        .clone()
        .or_else(|| connection.and_then(crate::query_execution::target_sql_dialect).map(str::to_owned))
        .unwrap_or_else(|| "Generic SQL".into());
    let query = QueryValue {
        name: trimmed(&input.query_name).unwrap_or_else(|| "Query 1".into()),
        sql_dialect: dialect,
        connection: input.connection.clone(),
        sql: input.sql.clone(),
    };
    checked(state, &query, &[], true)?;
    // The same call gives the same id, so that preparing it again describes the same thing.
    let seed = blake3::hash(format!("{title}/{}", query.sql).as_bytes());
    let id = uuid::Builder::from_random_bytes(seed.as_bytes()[..16].try_into().unwrap_or_default()).into_uuid();
    let mut preview = preview("Allow new report?", "Allow New Report", vec![
        text("The assistant wants to create the report "),
        name(&title),
        text(". It is not saved or run."),
    ]);
    let mut facts = vec![("Query".to_owned(), query.name.clone()), ("Dialect".to_owned(), query.sql_dialect.clone())];
    for (label, value) in [("Connection", &query.connection), ("Description", &description), ("Author", &author)] {
        if let Some(value) = value {
            facts.push((label.to_owned(), value.clone()));
        }
    }
    preview.details.push(Detail::Facts(facts));
    preview.details.push(Detail::Diff { label: "SQL".into(), old: String::new(), new: query.sql.clone() });
    let value = ReportValue {
        title: title.clone(),
        description,
        author,
        queries: vec![ReportQueryValue { query_id: id.to_string(), query }],
        prompts: Vec::new(),
        page_layout: None,
    };
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::new_report(),
            label: format!("New report \"{title}\""),
            after: Some(serde_json::to_value(value).map_err(|_| "The report cannot be recorded.")?),
        }],
        result: json!({ "created": true, "query_id": id.to_string(), "note": "It is now the selected report; app_context in the next message gives its id, and list_page_sets and others need it." }),
    })
}

fn save_report(context: &mut Context<'_>, input: ForReport) -> Result<Action, String> {
    let report = context.report(input.report_id)?;
    let Some(file) = report.file_path.as_ref().and_then(|path| path.file_name()) else {
        return Err(String::from("The report has never been saved. Only the user can choose where; ask them to save it."));
    };
    if !report.dirty {
        return Err(String::from("The report has no unsaved changes."));
    }
    let newer = report.report.page_layout.iter().flat_map(|layout| &layout.objects).any(|object| object.load_info.is_from_newer_version());
    if newer {
        return Err(String::from("The report has widgets from a newer version of the app, and saving would lose some of their settings. Only the user can save it."));
    }
    let file = file.to_string_lossy().into_owned();
    let preview = preview("Allow saving the report?", "Save Report", vec![
        text("The assistant wants to save the report "),
        name(report.title()),
        text(" over its file "),
        name(&file),
        text(". This cannot be reverted."),
    ]);
    let model = format!("{:?}", report.report);
    let ticket = json!(blake3::hash(model.as_bytes()).to_hex().to_string());
    let id = input.report_id;
    Ok(Action {
        preview,
        ticket,
        run: Box::new(move |app| Outcome::from_result(app.save_report(id).map(|()| json!({ "saved": true })))),
    })
}

pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::edit(
            ToolSpec::action(
                "create_report",
                Area::Reports,
                Access::Create,
                "Create a new report with one query. It is not saved or run.",
                "Creates and opens a new report with one query. SQL that is not known to only read is rejected. Add prompts, queries and page sets afterwards with their own tools.",
                object(
                    json!({
                        "title": { "type": "string" },
                        "description": { "type": "string" },
                        "author": { "type": "string" },
                        "sql": { "type": "string", "description": "SQL that only reads. ??schema?? is the selected schema." },
                        "query_name": { "type": "string" },
                        "connection": { "type": "string", "description": "The name of a saved connection." },
                        "sql_dialect": { "type": "string" },
                    }),
                    &["title", "sql"],
                ),
            ),
            create_report,
        ),
        Tool::act(
            ToolSpec::action(
                "save_report",
                Area::Reports,
                Access::Edit,
                "Save an open report to the file it already has.",
                "Saves a report that already has a file. It cannot choose or change the file.",
                for_report(),
            ),
            save_report,
        ),
        Tool::edit(
            ToolSpec::action(
                "edit_report",
                Area::Reports,
                Access::Edit,
                "Change the title, description or author of an open report.",
                "Changes the title, description or author of an open report. Give only what should change; an empty text clears a field. The report is not saved.",
                object(
                    json!({
                        "report_id": report_property(),
                        "title": { "type": "string" },
                        "description": { "type": "string" },
                        "author": { "type": "string" },
                    }),
                    &["report_id"],
                ),
            ),
            edit_report,
        ),
        Tool::view(
            ToolSpec::view(
                "get_report",
                Area::Reports,
                "Read the title, description, author and settings of an open report.",
                "Returns the settings of an open report, and the names of its queries and prompts.",
                for_report(),
            ),
            |context, input: ForReport| Ok(report_facts(context.report(input.report_id)?)),
        ),
        Tool::view(
            ToolSpec::view(
                "list_queries",
                Area::Queries,
                "List the queries of an open report.",
                "Lists the queries of an open report with their ids, names, SQL dialect and connection.",
                for_report(),
            ),
            |context, input: ForReport| {
                let report = context.report(input.report_id)?;
                let queries: Vec<Value> = report
                    .report
                    .queries_for_storage()
                    .iter()
                    .map(|query| {
                        json!({
                            "query_id": query.query_uuid.to_string(),
                            "name": query.name,
                            "sql_dialect": query.sql_variant,
                            "connection": query.connection_name,
                        })
                    })
                    .collect();
                Ok(json!({ "queries": queries }))
            },
        ),
        Tool::view(
            ToolSpec::view(
                "get_query",
                Area::Queries,
                "Read the SQL of a query.",
                "Returns the SQL of one query. Prompt values appear as ??name??, and ??schema?? is the selected schema.",
                for_query(),
            ),
            |context, input: ForQuery| {
                let report = context.report(input.report_id)?;
                let (_, query) = find_query(report, &input.query_id)?;
                Ok(json!({
                    "query_id": input.query_id,
                    "name": query.name,
                    "sql_dialect": query.sql_variant,
                    "connection": query.connection_name,
                    "sql": sql_of(&query),
                }))
            },
        ),
        Tool::view(
            ToolSpec::view(
                "validate_query",
                Area::Queries,
                "Check a query for problems, without running it.",
                "Checks whether a saved query is read-only SQL that can be classified. Nothing is run, and a query that passes may still be rejected by the database.",
                for_query(),
            ),
            |context, input: ForQuery| {
                let report = context.report(input.report_id)?;
                let (_, query) = find_query(report, &input.query_id)?;
                let problems = safety_of(&query);
                Ok(json!({ "safe": problems.is_empty(), "problems": problems }))
            },
        ),
        Tool::view(
            ToolSpec::view(
                "list_prompts",
                Area::Prompts,
                "List the prompts of an open report, with their messages, types and defaults.",
                "Lists the prompts a report asks for before running, with their definitions.",
                for_report(),
            ),
            |context, input: ForReport| {
                let report = context.report(input.report_id)?;
                Ok(json!({ "prompts": report.report.prompts }))
            },
        ),
        Tool::view(
            ToolSpec::view(
                "get_result_columns",
                Area::QueryData,
                "See the column names and types of a query's results. No values from the results are shown.",
                "Returns the column names and value types of the results a query currently has, and the number of rows. It returns no values. If the query has not been run, there are no columns.",
                for_query(),
            ),
            |context, input: ForQuery| {
                let report = context.report(input.report_id)?;
                let (index, _) = find_query(report, &input.query_id)?;
                let Some(result) = report.query_states.get(index).and_then(|state| state.current_result.as_ref()) else {
                    return Err(String::from("This query has no results. It has to be run first."));
                };
                Ok(json!({
                    "row_count": result.row_count,
                    "columns": result.columns.iter().map(|column| json!({ "name": column.name, "type": format!("{:?}", column.kind) })).collect::<Vec<_>>(),
                }))
            },
        ),
    ]
}
