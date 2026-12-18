//! Which calls may be let through a gate, and what each one is about.
//!
//! This is the whole list. A tool that is not named here is asked about every time, which is what a new tool gets until
//! someone decides otherwise.

use serde_json::Value;

use super::reports::find_query;
use super::run::runnable;
use super::{AppAccess, setting_keys};
use crate::assistant::gates::{Gate, NEW_REPORT_GATES, Offer, Permission, Subject, Thing};
use crate::state::{ConnectionProfile, OpenReportState};

/// The state of a thing of which only its being there matters.
const THERE: &str = "there";

fn hash(of: &str) -> String {
    blake3::hash(of.as_bytes()).to_hex().to_string()
}

fn open_report(app: &dyn AppAccess, id: u64) -> Option<&OpenReportState> {
    app.state().loaded_reports.iter().find(|report| report.id == id)
}

/// The connection a report uses at the moment.
fn current_connection(report: &OpenReportState) -> Option<String> {
    report
        .active_connection_name
        .clone()
        .or_else(|| report.report.connection_name.clone())
        .or_else(|| report.report.queries_for_storage().first().and_then(|query| query.connection_name.clone()))
}

/// All that decides what running a report would do. Nothing for a report that may not be run, or that would be run
/// through a connection that allows writes.
fn run_state(app: &dyn AppAccess, report: &OpenReportState) -> Option<String> {
    let state = app.state();
    let queries = runnable(state, &report.report, report.active_connection_name.as_deref()).ok()?;
    if queries.iter().any(|(_, _, profile)| profile.allow_writes) {
        return None;
    }
    let queries: Vec<String> = queries.iter().map(|(name, sql, profile)| format!("{name:?}{sql:?}{:?}", run_profile(profile))).collect();
    Some(hash(&format!("{queries:?}{:?}{:?}{:?}", report.report.prompts, report.active_connection_name, report.active_schema_name)))
}

/// The connection as far as a run depends on it. Schema discovery fills in a connection's schemas after the user has
/// allowed a run, so the schemas are left out: the run uses only the schema the report names.
fn run_profile(profile: &ConnectionProfile) -> ConnectionProfile {
    let mut profile = profile.clone();
    profile.schemas.clear();
    profile.schemas_fetched = false;
    profile
}

fn connection(app: &dyn AppAccess, id: u64) -> Option<&ConnectionProfile> {
    app.state().connection_profiles.iter().find(|profile| profile.id == id)
}

/// A thing as it is now, as a gate of this kind sees it. Nothing when there can be no such gate for it.
pub(crate) fn subject(app: &dyn AppAccess, gate: Gate, thing: &Thing) -> Option<Subject> {
    let (name, state) = match (gate, thing) {
        (Gate::PageLayout | Gate::ReportEdits | Gate::QueryEdits | Gate::ViewData, Thing::Report(id)) => {
            (open_report(app, *id)?.title().to_owned(), THERE.to_owned())
        }
        (Gate::RunReport, Thing::Report(id)) => {
            let report = open_report(app, *id)?;
            (report.title().to_owned(), run_state(app, report)?)
        }
        (Gate::TestConnection, Thing::Connection(id)) => {
            let profile = connection(app, *id).filter(|profile| !profile.allow_writes)?;
            (profile.name.clone(), hash(&format!("{profile:?}")))
        }
        (Gate::TemplateEdits, Thing::Template(id)) => (app.template_file(id).ok()??.template.title, THERE.to_owned()),
        (Gate::ReadJob, Thing::Job(id)) => (app.job(id).ok()??.value.name, THERE.to_owned()),
        (Gate::ReadSettings, Thing::Setting(key)) => (setting_keys::find(key)?.key.to_owned(), THERE.to_owned()),
        _ => return None,
    };
    Some(Subject { thing: thing.clone(), name, state })
}

fn permission(app: &dyn AppAccess, gate: Gate, things: &[Thing]) -> Option<Permission> {
    let subjects = things.iter().map(|thing| subject(app, gate, thing)).collect::<Option<Vec<_>>>()?;
    (!subjects.is_empty()).then_some(Permission { gate, subjects })
}

/// Whether a query that is added or changed stays on the connection its report uses at the moment.
fn stays_on_the_connection(app: &dyn AppAccess, input: &Value) -> bool {
    let Some(report) = input["report_id"].as_u64().and_then(|id| open_report(app, id)) else { return false };
    let queries = report.report.queries_for_storage();
    let current = current_connection(report);
    // A new query takes the connection of the first one unless the call names another.
    let kept = match input["query_id"].as_str() {
        Some(id) => match find_query(report, id) {
            Ok((_, query)) => query.connection_name,
            Err(_) => return false,
        },
        None => queries.first().and_then(|query| query.connection_name.clone()),
    };
    let resulting = match &input["connection"] {
        Value::Null => kept.or_else(|| current.clone()),
        Value::String(named) => Some(named.clone()),
        _ => return false,
    };
    resulting == current
}

/// What the user may be offered for a call that needs approval, going by its arguments and the app as it is.
pub(crate) fn offer(app: &dyn AppAccess, tool: &str, input: &Value) -> Offer {
    let report = || input["report_id"].as_u64().map(|id| vec![Thing::Report(id)]);
    let text = |key: &str| input[key].as_str().map(str::to_owned);
    let wanted: Option<(Gate, Vec<Thing>)> = match tool {
        "create_page_set" | "edit_page_set" | "add_widgets" | "edit_widgets" | "delete_widgets" | "add_attached_image" | "remove_attached_image" => {
            report().map(|things| (Gate::PageLayout, things))
        }
        "edit_report" | "create_prompt" | "edit_prompt" | "delete_prompt" | "delete_query" | "delete_page_set" => {
            report().map(|things| (Gate::ReportEdits, things))
        }
        "create_query" | "edit_query" => report().filter(|_| stays_on_the_connection(app, input)).map(|things| (Gate::QueryEdits, things)),
        // The tools that send actual data: summarized rows, individual rows, and pages with their data.
        "summarize_results" | "read_results" | "inspect_rendered_page" => report().map(|things| (Gate::ViewData, things)),
        "run_report" => report().map(|things| (Gate::RunReport, things)),
        "edit_template" => text("template_id").map(|id| (Gate::TemplateEdits, vec![Thing::Template(id)])),
        "test_connection" => text("name")
            .and_then(|name| app.state().connection_profiles.iter().find(|profile| profile.name == name))
            .map(|profile| (Gate::TestConnection, vec![Thing::Connection(profile.id)])),
        "get_job" => text("job_id").map(|id| (Gate::ReadJob, vec![Thing::Job(id)])),
        "get_settings" => input["keys"]
            .as_array()
            .and_then(|keys| keys.iter().map(|key| key.as_str().map(|key| Thing::Setting(key.to_owned()))).collect::<Option<Vec<_>>>())
            .map(|things| (Gate::ReadSettings, things)),
        "create_report" => return Offer::EditNewReport,
        _ => None,
    };
    wanted.and_then(|(gate, things)| permission(app, gate, &things)).map_or(Offer::Nothing, Offer::Remember)
}

/// The gates for a report that was just created.
pub(crate) fn for_new_report(app: &dyn AppAccess, id: u64) -> Vec<Permission> {
    NEW_REPORT_GATES.into_iter().filter_map(|gate| permission(app, gate, &[Thing::Report(id)])).collect()
}
