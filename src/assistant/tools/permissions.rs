//! Which calls may be let through a gate, and what each one is about.
//!
//! This is the whole list. A tool that is not named here is asked about every time, which is what a new tool gets until
//! someone decides otherwise.

use serde_json::Value;

use super::reports::find_query;
use super::run::runnable;
use super::stored::{Found, Need};
use super::{AppAccess, setting_keys};
use crate::assistant::gates::{AllowedEdit, Gate, NEW_REPORT_GATES, Offer, Permission, Subject, Thing, ThingState};
use crate::state::{ConnectionProfile, OpenReportState};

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

/// All that decides what running a report would do.
struct RunFacts {
    /// Each query by its id, with its name, its SQL and its connection.
    queries: Vec<(uuid::Uuid, String, String, String)>,
    /// All connections in use, and the one chosen for the report.
    connections: String,
    schema: String,
    prompts: String,
}

impl RunFacts {
    fn state(&self) -> ThingState {
        let queries: Vec<_> = self.queries.iter().map(|(_, name, sql, connection)| (name, sql, connection)).collect();
        ThingState::new(vec![
            ("the connections the report uses were changed", self.connections.clone()),
            ("the report's schema was changed", self.schema.clone()),
            ("the report's prompts were changed", self.prompts.clone()),
            ("the report's queries were changed", hash(&format!("{queries:?}"))),
        ])
    }

    /// Whether `after` differs from this only in queries that were added or edited, each on a connection it may use:
    /// an edited one on the connection it had, and a new one on any that was already in use.
    fn only_queries_differ(&self, after: &Self) -> bool {
        let on = |id: &uuid::Uuid| self.queries.iter().find(|(known, ..)| known == id).map(|(.., connection)| connection);
        self.connections == after.connections
            && self.schema == after.schema
            && self.prompts == after.prompts
            && self.queries.iter().all(|(id, ..)| after.queries.iter().any(|(kept, ..)| kept == id))
            && after.queries.iter().all(|(id, _, _, connection)| match on(id) {
                Some(before) => before == connection,
                None => self.queries.iter().any(|(.., used)| used == connection),
            })
    }
}

/// What a run of a report depends on, or why it may not be run without asking: it is not known to only read, or it
/// would be run through a connection that allows writes.
fn run_facts(app: &dyn AppAccess, report: &OpenReportState) -> Result<RunFacts, String> {
    let state = app.state();
    let runnable = runnable(state, &report.report, report.active_connection_name.as_deref()).map_err(|_| {
        let reason = if report.report.safe_mode { "the report has a query that is not known to only read, or that has no connection" } else { "the report was flagged as unsafe" };
        reason.to_owned()
    })?;
    if runnable.iter().any(|(_, _, profile)| profile.allow_writes) {
        return Err("a connection the report uses allows writes".to_owned());
    }
    // Every query is runnable, so there is one entry for each, in the same order.
    let queries: Vec<_> = report
        .report
        .queries_for_storage()
        .iter()
        .zip(runnable)
        .map(|(query, (name, sql, profile))| (query.query_uuid, name, sql, hash(&format!("{:?}", run_profile(profile)))))
        .collect();
    let connections: std::collections::BTreeSet<&String> = queries.iter().map(|(.., connection)| connection).collect();
    let connections = hash(&format!("{connections:?}{:?}", report.active_connection_name));
    Ok(RunFacts {
        connections,
        schema: hash(&format!("{:?}", report.active_schema_name)),
        prompts: hash(&format!("{:?}", report.report.prompts)),
        queries,
    })
}

/// Whether a tool adds or changes a query, after which a permission to run the report may stay open.
pub(crate) fn edits_queries(tool: &str) -> bool {
    matches!(tool, "create_query" | "edit_query")
}

fn run_subject(report: &OpenReportState, facts: &RunFacts) -> Subject {
    Subject { thing: Thing::Report(report.id), name: report.title().to_owned(), state: facts.state() }
}

/// A report as it is just before a query of it is added or changed.
pub(crate) struct BeforeEdit(Subject, RunFacts);

/// Notes how a report is before a call that adds or changes a query. Nothing for other calls, and for a report that
/// may not be run anyway.
pub(crate) fn before_edit(app: &dyn AppAccess, tool: &str, input: &Value) -> Option<BeforeEdit> {
    let report = open_report(app, input["report_id"].as_u64().filter(|_| edits_queries(tool))?)?;
    let facts = run_facts(app, report).ok()?;
    Some(BeforeEdit(run_subject(report, &facts), facts))
}

/// What a permission to run the report may follow after the call. It has to be asked in the same step as the call was
/// carried out in, so that nothing the user does can come between.
pub(crate) fn after_edit(app: &dyn AppAccess, BeforeEdit(before, old): BeforeEdit) -> Option<AllowedEdit> {
    let Thing::Report(id) = before.thing else { return None };
    let report = open_report(app, id)?;
    let new = run_facts(app, report).ok()?;
    let after = run_subject(report, &new);
    (before.state != after.state && old.only_queries_differ(&new)).then_some(AllowedEdit { before, after })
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

/// What has to be looked up to tell how a thing is.
pub(crate) fn needs(thing: &Thing) -> Option<Need> {
    match thing {
        Thing::Template(id) => Some(Need::Template(id.clone())),
        Thing::Job(id) => Some(Need::Job(id.clone())),
        _ => None,
    }
}

/// A thing as it is now, as a gate of this kind sees it, or why there can be no such gate for it.
pub(crate) fn subject(app: &dyn AppAccess, found: &Found, gate: Gate, thing: &Thing) -> Result<Subject, String> {
    let report = |id: u64| open_report(app, id).ok_or("the report was closed");
    let (name, state) = match (gate, thing) {
        (Gate::PageLayout | Gate::ReportEdits | Gate::QueryEdits | Gate::ViewData, Thing::Report(id)) => {
            (report(*id)?.title().to_owned(), ThingState::there())
        }
        (Gate::RunReport, Thing::Report(id)) => {
            let report = report(*id)?;
            return Ok(run_subject(report, &run_facts(app, report)?));
        }
        (Gate::TestConnection, Thing::Connection(id)) => {
            let profile = connection(app, *id).ok_or("the connection was deleted")?;
            if profile.allow_writes {
                return Err("the connection allows writes".to_owned());
            }
            (profile.name.clone(), ThingState::new(vec![("the connection was changed", hash(&format!("{profile:?}")))]))
        }
        // Allowed for connections that allow writes too: a database's structure is only ever read.
        (Gate::InspectDatabase, Thing::Connection(id)) => {
            let profile = connection(app, *id).ok_or("the connection was deleted")?;
            (profile.name.clone(), ThingState::new(vec![("the connection was changed", hash(&format!("{:?}", run_profile(profile))))]))
        }
        (Gate::TemplateEdits, Thing::Template(id)) => {
            (found.template(id).ok().flatten().ok_or("the template was deleted")?.template.title.clone(), ThingState::there())
        }
        (Gate::ReadJob, Thing::Job(id)) => (found.job(id).ok().flatten().ok_or("the job was deleted")?.value.name.clone(), ThingState::there()),
        (Gate::ReadSettings, Thing::Setting(key)) => {
            (setting_keys::find(key).ok_or("the setting does not exist")?.key.to_owned(), ThingState::there())
        }
        _ => return Err("it cannot be allowed for a while".to_owned()),
    };
    Ok(Subject { thing: thing.clone(), name, state })
}

fn permission(app: &dyn AppAccess, found: &Found, gate: Gate, things: &[Thing]) -> Option<Permission> {
    let subjects = things.iter().map(|thing| subject(app, found, gate, thing).ok()).collect::<Option<Vec<_>>>()?;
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
pub(crate) fn offer(app: &dyn AppAccess, found: &Found, tool: &str, input: &Value) -> Offer {
    let report = || input["report_id"].as_u64().map(|id| vec![Thing::Report(id)]);
    let text = |key: &str| input[key].as_str().map(str::to_owned);
    let named_connection = || {
        let name = text("name")?;
        let profile = app.state().connection_profiles.iter().find(|profile| profile.name == name)?;
        Some(vec![Thing::Connection(profile.id)])
    };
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
        "test_connection" => named_connection().map(|things| (Gate::TestConnection, things)),
        "browse_database_schema" => named_connection().map(|things| (Gate::InspectDatabase, things)),
        "get_job" => text("job_id").map(|id| (Gate::ReadJob, vec![Thing::Job(id)])),
        "get_settings" => input["keys"]
            .as_array()
            .and_then(|keys| keys.iter().map(|key| key.as_str().map(|key| Thing::Setting(key.to_owned()))).collect::<Option<Vec<_>>>())
            .map(|things| (Gate::ReadSettings, things)),
        "create_report" => return Offer::EditNewReport,
        _ => None,
    };
    wanted.and_then(|(gate, things)| permission(app, found, gate, &things)).map_or(Offer::Nothing, Offer::Remember)
}

/// The gates for a report that was just created.
pub(crate) fn for_new_report(app: &dyn AppAccess, id: u64) -> Vec<Permission> {
    NEW_REPORT_GATES.into_iter().filter_map(|gate| permission(app, &Found::default(), gate, &[Thing::Report(id)])).collect()
}
