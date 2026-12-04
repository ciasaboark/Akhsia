//! Running and exporting reports.
//!
//! The assistant only ever runs queries that are known to only read. A run is refused as a whole, before the user is
//! asked, when the report is flagged unsafe, and then when any one of its queries is not known to be safe.

use akhsia_ai::agent::Detail;
use akhsia_ai::tools::{Access, Area, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

use super::queries::unsafe_reasons;
use super::reports::sql_of;
use super::{Action, Context, Outcome, Tool, execution, name, object, preview, report_property, text};
use crate::state::{AppState, ConnectionProfile, DataLoadStage, ExecutionState, OpenReportState};

/// Longer error messages from a database are cut short.
const MAX_ERROR_CHARS: usize = 1000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ForReport {
    report_id: u64,
}

fn refused(reason: String) -> String {
    format!("This tool call was automatically rejected: {reason} No query was run.")
}

/// Checks that every query of a report may be run for the assistant, and returns each with its connection.
fn runnable<'a>(state: &'a AppState, report: &OpenReportState) -> Result<Vec<(String, String, &'a ConnectionProfile)>, String> {
    // First: nothing of a report that is flagged unsafe is run.
    if !report.report.safe_mode {
        return Err(refused("the report is flagged as unsafe. Only the user can run it.".into()));
    }
    // Then: every query has to be known to only read, flagged or not.
    let prompts: Vec<String> = report.report.prompts.iter().map(|prompt| prompt.variable_name.clone()).collect();
    let mut found = Vec::new();
    let mut failures = Vec::new();
    for query in report.report.queries_for_storage() {
        let connection = report
            .active_connection_name
            .as_deref()
            .filter(|_| query.connection_name.is_none())
            .or(query.connection_name.as_deref());
        let Some(profile) = connection.and_then(|name| state.connection_profile_by_name(name)) else {
            failures.push(format!("query \"{}\" has no connection that exists", query.name));
            continue;
        };
        let sql = sql_of(&query);
        let reasons = unsafe_reasons(&sql, &query.sql_variant, Some(profile), &prompts);
        if reasons.is_empty() {
            found.push((query.name, sql, profile));
        } else {
            failures.push(format!("query \"{}\" is not known to only read ({})", query.name, reasons.join("; ")));
        }
    }
    if failures.is_empty() { Ok(found) } else { Err(refused(format!("{}.", failures.join(", ")))) }
}

fn run_report(context: &mut Context<'_>, input: ForReport) -> Result<Action, String> {
    context.report(input.report_id)?;
    let state = context.app.state();
    let report = state.loaded_reports.iter().find(|report| report.id == input.report_id).ok_or("The report is not open.")?;
    let queries = runnable(state, report)?;
    if report.active_execution_token.is_some() {
        return Err(String::from("The report is already loading data."));
    }
    let mut preview = preview("Allow running the report?", "Run Report", vec![
        text("The assistant wants to run the report "),
        name(report.title()),
        text("."),
    ]);
    preview.details.push(Detail::Facts(
        queries.iter().map(|(query, _, profile)| (query.clone(), format!("on {}", profile.name))).collect(),
    ));
    preview.warnings.push("Row counts and any error messages from the database are sent to the AI provider. Rows are not.".into());
    let key: Vec<Value> = queries.iter().map(|(query, sql, profile)| json!([query, sql, profile.name])).collect();
    let ticket = json!(blake3::hash(json!([key, report.active_schema_name]).to_string().as_bytes()).to_hex().to_string());
    let id = input.report_id;
    Ok(Action {
        preview,
        ticket,
        run: Box::new(move |app| {
            let waiting = app.run_report(id);
            Outcome::Later(Box::pin(async move { execution(waiting.await) }))
        }),
    })
}

/// How a run went, or nothing while it is still going on.
pub(crate) fn run_outcome(state: &AppState, report_id: u64) -> Option<Result<Value, String>> {
    let Some(report) = state.loaded_reports.iter().find(|report| report.id == report_id) else {
        return Some(Err(String::from("The report was closed while it was running.")));
    };
    let failed = matches!(report.execution_state, ExecutionState::Failed { .. });
    let waiting = report.active_execution_token.is_some()
        || report.data_load_stage == DataLoadStage::PromptShowing
        || (report.data_load_stage == DataLoadStage::Checking && !failed);
    if waiting {
        return None;
    }
    if report.data_load_stage == DataLoadStage::BackedOut {
        return Some(Err(String::from("The user cancelled the run, or closed the window asking for prompt values.")));
    }
    let error = |run: &ExecutionState| match run {
        ExecutionState::Failed { message, .. } => Some(super::connections::scrub(&state.connection_profiles, message).chars().take(MAX_ERROR_CHARS).collect::<String>()),
        _ => None,
    };
    let queries: Vec<Value> = report
        .report
        .queries_for_storage()
        .iter()
        .enumerate()
        .map(|(index, query)| {
            let run = report.query_states.get(index);
            json!({
                "query": query.name,
                "rows": run.and_then(|run| run.current_result.as_ref()).map(|result| result.row_count),
                "error": run.and_then(|run| error(&run.execution_state)),
            })
        })
        .collect();
    Some(Ok(json!({ "succeeded": !failed, "error": error(&report.execution_state), "queries": queries })))
}

fn export_report(context: &mut Context<'_>, input: ForReport) -> Result<Action, String> {
    let report = context.report(input.report_id)?;
    if report.active_query_result().is_none() {
        return Err(String::from("The report has no data to export. It has to be run first."));
    }
    let preview = preview("Allow opening the export window?", "Open Export", vec![
        text("The assistant wants to open the export window for the report "),
        name(report.title()),
        text(". You choose the format and where to save."),
    ]);
    let id = input.report_id;
    Ok(Action {
        preview,
        ticket: json!(report.title()),
        run: Box::new(move |app| {
            Outcome::from_result(app.export_report(id).map(|()| {
                json!({ "opened": true, "note": "The export window is open. The user decides whether and where to export; you are not told." })
            }))
        }),
    })
}

pub(super) fn tools() -> Vec<Tool> {
    let for_report = || object(json!({ "report_id": report_property() }), &["report_id"]);
    vec![
        Tool::act(
            ToolSpec::action(
                "run_report",
                Area::RunAndExport,
                Access::Run,
                "Run the queries of an open report. Only reports known to only read can be run.",
                "Runs all queries of a report and waits for them. Refused if the report is flagged unsafe or any query is not known to only read. If the report asks for prompt values, the user enters them. Returns row counts and errors, no rows.",
                for_report(),
            ),
            run_report,
        ),
        Tool::act(
            ToolSpec::action(
                "export_report",
                Area::RunAndExport,
                Access::Run,
                "Open the export window for a report. You still choose the format and the file.",
                "Opens the export window of a report that has data. The user chooses everything in it.",
                for_report(),
            ),
            export_report,
        ),
    ]
}
