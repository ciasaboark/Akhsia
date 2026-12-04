//! Creating, changing and removing queries. A query is only saved when it is SQL that is known to only read.

use akhsia_ai::agent::{ChangeKind, ChangeLine, Detail};
use akhsia_ai::tools::{Access, Area, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

use super::changes::QueryValue;
use super::reports::find_query;
use super::{Context, Edit, Plan, Target, Tool, change_list, describe_name, name, object, preview, report_property, text};
use crate::state::{AppState, ConnectionProfile, OpenReportState, QueryPart, can_add_report_query};

/// The longest SQL a query may be given.
const MAX_SQL_CHARS: usize = 100_000;
const MAX_NAME_CHARS: usize = 200;

/// Why SQL may not be saved, if it may not. It is checked as the dialect the query says it is and as the dialect of
/// the connection it would run on.
pub(crate) fn unsafe_reasons(sql: &str, dialect: &str, connection: Option<&ConnectionProfile>, prompts: &[String]) -> Vec<String> {
    // Prompts and the schema stand where a value or a name would.
    let checked: String = crate::ui::query_parts_from_rendered_text(sql, prompts)
        .iter()
        .map(|part| match part {
            QueryPart::Text { value } => value.clone(),
            QueryPart::Prompt { .. } => String::from("?"),
            QueryPart::SelectedSchema => String::from("selected_schema"),
        })
        .collect();
    let mut reasons = crate::ui::sql_execution_review_reasons(dialect, &checked);
    if let Some(profile) = connection {
        match crate::query_execution::target_sql_dialect(profile) {
            Some(target) => reasons.extend(crate::ui::sql_execution_review_reasons(target, &checked)),
            None => reasons.push(String::from("The connection's SQL dialect could not be established")),
        }
    }
    reasons.sort();
    reasons.dedup();
    reasons
}

pub(crate) fn find_connection<'a>(state: &'a AppState, name: &str) -> Result<&'a ConnectionProfile, String> {
    state
        .connection_profiles
        .iter()
        .find(|profile| profile.name == name)
        .ok_or_else(|| format!("This tool call was automatically rejected because there is no connection named \"{name}\". Use list_connections."))
}

/// Checks a query as it would be saved. A connection the call itself names must exist; one the report already named
/// may be missing here, as in a report from another computer.
pub(crate) fn checked(state: &AppState, query: &QueryValue, prompts: &[String], names_connection: bool) -> Result<(), String> {
    if query.name.trim().is_empty() || query.name.chars().count() > MAX_NAME_CHARS {
        return Err(format!("A query needs a name of at most {MAX_NAME_CHARS} characters."));
    }
    if query.sql.chars().count() > MAX_SQL_CHARS {
        return Err(String::from("The SQL is too long."));
    }
    if query.sql.trim().is_empty() {
        return Err(String::from("A query needs SQL."));
    }
    let connection = match query.connection.as_deref().map(|name| find_connection(state, name)) {
        Some(Err(reason)) if names_connection => return Err(reason),
        found => found.and_then(Result::ok),
    };
    let reasons = unsafe_reasons(&query.sql, &query.sql_dialect, connection, prompts);
    if reasons.is_empty() {
        return Ok(());
    }
    Err(format!(
        "This tool call was automatically rejected because the SQL is not known to only read: {}. Nothing was changed. Only queries that read are allowed; a prompt must exist before SQL can use it as ??name??.",
        reasons.join("; ")
    ))
}

fn prompt_names(report: &OpenReportState) -> Vec<String> {
    report.report.prompts.iter().map(|prompt| prompt.variable_name.clone()).collect()
}

fn unused_name(report: &OpenReportState, wanted: &str, except: Option<usize>) -> Result<(), String> {
    let taken = report
        .report
        .queries_for_storage()
        .iter()
        .enumerate()
        .any(|(index, query)| Some(index) != except && query.name.eq_ignore_ascii_case(wanted));
    if taken { Err(format!("The report already has a query named \"{wanted}\".")) } else { Ok(()) }
}

fn not_unsafe_report(report: &OpenReportState) -> Result<(), String> {
    if report.report.safe_mode {
        return Ok(());
    }
    Err(String::from("This tool call was automatically rejected because the report is flagged as unsafe. Only the user can change its queries."))
}

const NOT_RUN: &str = "The query has not been run, so any data shown is from before.";

fn to_value(query: &QueryValue) -> Result<Value, String> {
    serde_json::to_value(query).map_err(|_| String::from("The query cannot be recorded."))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateQuery {
    report_id: u64,
    name: String,
    sql: String,
    connection: Option<String>,
    sql_dialect: Option<String>,
}

fn create_query(context: &mut Context<'_>, input: CreateQuery) -> Result<Plan, String> {
    let report = context.report(input.report_id)?;
    not_unsafe_report(report)?;
    let queries = report.report.queries_for_storage();
    if !can_add_report_query(&queries) {
        return Err(String::from("The report has as many queries as it can."));
    }
    unused_name(report, input.name.trim(), None)?;
    let first = queries.first();
    let query = QueryValue {
        name: input.name.trim().to_owned(),
        sql_dialect: input.sql_dialect.clone().or_else(|| first.map(|query| query.sql_variant.clone())).unwrap_or_else(|| "Generic SQL".into()),
        connection: input.connection.clone().or_else(|| first.and_then(|query| query.connection_name.clone())),
        sql: input.sql.clone(),
    };
    let prompts = prompt_names(report);
    let (report_name, title, position) = (describe_name(report), report.title().to_owned(), queries.len());
    checked(context.app.state(), &query, &prompts, input.connection.is_some())?;
    // The same call gives the same id, so that preparing it again describes the same thing.
    let seed = format!("{}/{report_name}/{position}/{}/{}", input.report_id, query.name, query.sql);
    let id = uuid::Builder::from_random_bytes(blake3::hash(seed.as_bytes()).as_bytes()[..16].try_into().unwrap_or_default()).into_uuid().to_string();
    let mut preview = preview("Allow new query?", "Allow New Query", vec![
        text("The assistant wants to add the query "),
        name(&query.name),
        text(" to the report "),
        name(&title),
        text("."),
    ]);
    let mut facts = vec![("Dialect".to_owned(), query.sql_dialect.clone())];
    if let Some(connection) = &query.connection {
        facts.push(("Connection".to_owned(), connection.clone()));
    }
    preview.details.push(Detail::Facts(facts));
    preview.details.push(Detail::Diff { label: "SQL".into(), old: String::new(), new: query.sql.clone() });
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::query(input.report_id, &id, position),
            label: format!("New query \"{}\" in \"{title}\"", query.name),
            after: Some(to_value(&query)?),
        }],
        result: json!({ "query_id": id, "note": "No page set shows this query yet. It has not been run." }),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditQuery {
    report_id: u64,
    query_id: String,
    name: Option<String>,
    sql: Option<String>,
    connection: Option<String>,
    sql_dialect: Option<String>,
}

fn edit_query(context: &mut Context<'_>, input: EditQuery) -> Result<Plan, String> {
    let report = context.report(input.report_id)?;
    not_unsafe_report(report)?;
    let (index, found) = find_query(report, &input.query_id)?;
    let old = QueryValue::of(&found);
    let new = QueryValue {
        name: input.name.as_deref().map_or_else(|| old.name.clone(), |name| name.trim().to_owned()),
        sql_dialect: input.sql_dialect.clone().unwrap_or_else(|| old.sql_dialect.clone()),
        connection: input.connection.clone().or_else(|| old.connection.clone()),
        sql: input.sql.clone().unwrap_or_else(|| old.sql.clone()),
    };
    if new.name != old.name {
        unused_name(report, &new.name, Some(index))?;
    }
    let prompts = prompt_names(report);
    let title = report.title().to_owned();
    checked(context.app.state(), &new, &prompts, input.connection.is_some())?;
    let mut lines = Vec::new();
    for (label, before, after) in [
        ("Name", Some(&old.name), Some(&new.name)),
        ("Dialect", Some(&old.sql_dialect), Some(&new.sql_dialect)),
        ("Connection", old.connection.as_ref(), new.connection.as_ref()),
    ] {
        if before != after {
            lines.push(ChangeLine::modified(label, before.map_or("(none)", String::as_str), after.map_or("(none)", String::as_str)));
        }
    }
    if lines.is_empty() && old.sql == new.sql {
        return Err(String::from("Nothing would change: the call gives no value that differs from the current one. Give a new name, SQL or other setting of the query, with a new value. get_query shows the current values."));
    }
    let mut preview = preview("Allow query edit?", "Allow Query Edit", vec![
        text("The assistant wants to edit the query "),
        name(&old.name),
        text(" in the report "),
        name(&title),
        text("."),
    ]);
    if !lines.is_empty() {
        preview.details.push(change_list(lines));
    }
    if old.sql != new.sql {
        preview.details.push(Detail::Diff { label: "SQL".into(), old: old.sql.clone(), new: new.sql.clone() });
    }
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::query(input.report_id, &input.query_id, index),
            label: format!("Query \"{}\" in \"{title}\"", old.name),
            after: Some(to_value(&new)?),
        }],
        result: json!({ "changed": true, "note": NOT_RUN }),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteQuery {
    report_id: u64,
    query_id: String,
}

fn delete_query(context: &mut Context<'_>, input: DeleteQuery) -> Result<Plan, String> {
    let report = context.report(input.report_id)?;
    not_unsafe_report(report)?;
    let (index, found) = find_query(report, &input.query_id)?;
    if report.report.queries_for_storage().len() == 1 {
        return Err(String::from("A report needs at least one query."));
    }
    let title = report.title().to_owned();
    let mut preview = preview("Allow query deletion?", "Delete Query", vec![
        text("The assistant wants to delete the query "),
        name(&found.name),
        text(" from the report "),
        name(&title),
        text("."),
    ]);
    preview.destructive = true;
    preview.details.push(change_list(vec![ChangeLine::new(ChangeKind::Delete, format!("Query {}", found.name))]));
    preview.details.push(Detail::Diff { label: "SQL".into(), old: QueryValue::of(&found).sql, new: String::new() });
    let showing: Vec<String> = report
        .report
        .page_layout
        .iter()
        .flat_map(|layout| &layout.page_definitions)
        .filter(|page| page.query_uuid() == Some(found.query_uuid))
        .map(|page| page.name.clone())
        .collect();
    if !showing.is_empty() {
        preview.warnings.push(format!("These page sets show this query and will have no data: {}.", showing.join(", ")));
    }
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::query(input.report_id, &input.query_id, index),
            label: format!("Deleted query \"{}\" from \"{title}\"", found.name),
            after: None,
        }],
        result: json!({ "deleted": true }),
    })
}

fn properties(required: &[&str]) -> Value {
    object(
        json!({
            "report_id": report_property(),
            "query_id": { "type": "string", "description": "The id of a query, from list_queries." },
            "name": { "type": "string" },
            "sql": { "type": "string", "description": "SQL that only reads. Use ??name?? for a prompt and ??schema?? for the selected schema." },
            "connection": { "type": "string", "description": "The name of a saved connection." },
            "sql_dialect": { "type": "string" },
        }),
        required,
    )
}

pub(super) fn tools() -> Vec<Tool> {
    let mut create = properties(&["report_id", "name", "sql"]);
    if let Some(fields) = create["properties"].as_object_mut() {
        fields.remove("query_id");
    }
    vec![
        Tool::edit(
            ToolSpec::action(
                "create_query",
                Area::Queries,
                Access::Create,
                "Add a query to an open report. Only queries that read are accepted.",
                "Adds a query to an open report. SQL that is not known to only read is rejected. The connection and dialect default to those of the first query. The query is not run.",
                create,
            ),
            create_query,
        ),
        Tool::edit(
            ToolSpec::action(
                "edit_query",
                Area::Queries,
                Access::Edit,
                "Change a query of an open report. Changes that would leave it unsafe are rejected.",
                "Changes the name, SQL, connection or dialect of a query. Give only what should change, and the whole new SQL when the SQL changes. SQL that is not known to only read is rejected. The query is not run.",
                properties(&["report_id", "query_id"]),
            ),
            edit_query,
        ),
        Tool::edit(
            ToolSpec::action(
                "delete_query",
                Area::Queries,
                Access::Delete,
                "Delete a query from an open report.",
                "Deletes one query from an open report.",
                object(json!({ "report_id": report_property(), "query_id": { "type": "string" } }), &["report_id", "query_id"]),
            ),
            delete_query,
        ),
    ]
}
