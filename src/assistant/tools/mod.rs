//! The tools of the assistant. Each is defined once, next to what carries it out.
//!
//! Tools run on the GTK thread against [`AppAccess`], which the main window implements.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use akhsia_ai::agent::{ChangeLine, Detail, Execution, Prepared, Preview, Span};
use akhsia_ai::tools::{Registry, ToolSpec};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::assistant::gates::AllowedEdit;
use crate::state::{AppState, ConnectionProfile, OpenReportState, ReportDefinition};

mod app_info;
mod attached_images;
pub(crate) mod changes;
mod connections;
mod context;
mod data;
mod jobs;
mod links;
mod page_edits;
pub(crate) mod permissions;
use crate::redaction as secrets;
mod widget_reference;
mod pages;
mod prompts;
mod queries;
mod reports;
mod run;
mod settings;
pub(crate) mod stored;
mod templates;
pub(crate) mod setting_keys;

pub(crate) use changes::{Change, Target};
pub(crate) use context::describe_app;
pub(crate) use jobs::{JobRecord, JobValue};
pub(crate) use links::{APP_LINK, Link, Screen};
pub(crate) use run::run_outcome;
pub(crate) use templates::not_now;
use stored::{Found, Need, Stored};

/// Work that goes on after a call returns, such as reading from the database. It must be able to be waited for from
/// the GTK thread.
pub(crate) type Pending<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// A template, as far as the assistant is told of it without reading it.
#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct TemplateFacts {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) page_size: String,
    pub(crate) open_in_editor: bool,
}

/// A scheduled job, as far as the assistant is told of it without reading it.
#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct JobFacts {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) report_title: Option<String>,
    pub(crate) enabled: bool,
    pub(crate) last_run_utc: Option<String>,
    pub(crate) last_status: Option<String>,
}

/// What the tools can reach in the app.
pub(crate) trait AppAccess {
    fn state(&self) -> &AppState;

    /// What the page layout view of a report is showing: the screen, and the page set being edited.
    fn page_view(&self, report_id: u64) -> (&'static str, Option<String>);

    /// Changes an open report, and shows the change.
    fn edit_report(&mut self, report_id: u64, edit: &mut dyn FnMut(&mut OpenReportState)) -> Result<(), String>;

    /// Opens a new report that has not been saved or run, and returns its id.
    fn add_report(&mut self, definition: ReportDefinition) -> Result<u64, String>;

    /// Closes a report without saving it.
    fn discard_report(&mut self, report_id: u64) -> Result<(), String>;

    /// Saves a report to the file it already has.
    fn save_report(&mut self, report_id: u64) -> Result<(), String>;

    /// Runs the queries of a report and says how it went, as [`run_outcome`] does.
    fn run_report(&mut self, report_id: u64) -> Pending<Result<Value, String>>;

    /// Cancels the runs of reports that the assistant started and that have not ended, and leaves other runs alone.
    fn cancel_assistant_runs(&mut self);

    /// Notes that a run the assistant started has ended.
    fn assistant_run_ended(&mut self, report_id: u64);

    /// Opens the export window of a report.
    fn export_report(&mut self, report_id: u64) -> Result<(), String>;

    /// An image the user attached to the chat, which is kept for a while: its details and its PNG.
    fn chat_image(&self, id: &str) -> Result<(crate::assistant::chat_images::ChatImage, Vec<u8>), String>;

    /// Changes one setting, given as it is written in the preferences file.
    fn set_setting(&mut self, key: &str, value: &Value) -> Result<(), String>;

    /// Replaces the saved connections.
    fn set_connections(&mut self, connections: Vec<ConnectionProfile>) -> Result<(), String>;

    /// The ODBC drivers that are installed.
    fn odbc_drivers(&self) -> Vec<String>;

    /// The templates open in the template editor, by id and title.
    fn open_templates(&self) -> Vec<(String, String)>;

    /// Shows that the saved templates have changed.
    fn templates_changed(&mut self);

    /// Shows what a link of the assistant leads to. Nothing is changed by it.
    fn follow(&mut self, link: Link);
}

/// What has been told to the assistant about the reports, so that it can be told when one is gone.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    reports: BTreeMap<u64, String>,
    told_closed: BTreeSet<u64>,
}

impl Seen {
    pub(crate) fn report(&mut self, report: &OpenReportState) {
        self.reports.insert(report.id, describe_name(report));
        self.told_closed.remove(&report.id);
    }

    /// Forgets everything, for a new conversation.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// The reports mentioned before that have been closed since this was last asked.
    pub(crate) fn newly_closed(&mut self, state: &AppState) -> Vec<(u64, String)> {
        let closed: Vec<(u64, String)> = self
            .reports
            .iter()
            .filter(|(id, _)| !self.told_closed.contains(id))
            .filter(|(id, _)| !state.loaded_reports.iter().any(|report| report.id == **id))
            .map(|(id, name)| (*id, name.clone()))
            .collect();
        self.told_closed.extend(closed.iter().map(|(id, _)| *id));
        closed
    }
}

/// Refuses settings that would be silently ignored. `parse` reads a value and writes it back as it would be saved,
/// or gives nothing when the value is not valid. A setting that is not written back is unknown if even nonsense in its
/// place is accepted.
pub(crate) fn unknown_setting(given: &Value, parse: &dyn Fn(&Value) -> Option<Value>) -> Result<(), String> {
    let Some(written) = parse(given) else { return Ok(()) };
    let mut missing = Vec::new();
    find_missing(given, &written, &mut Vec::new(), &mut missing);
    for path in missing {
        let mut probe = given.clone();
        let place = path.iter().try_fold(&mut probe, |value, step| match value {
            Value::Object(fields) => fields.get_mut(step),
            Value::Array(items) => step.parse::<usize>().ok().and_then(|index| items.get_mut(index)),
            _ => None,
        });
        let Some(place) = place else { continue };
        *place = json!([[[null]]]);
        if parse(&probe).is_some() {
            return Err(format!("There is no setting named {}.", path.join(".")));
        }
    }
    Ok(())
}

/// The paths of the values in `given` that `written` has no place for.
fn find_missing(given: &Value, written: &Value, path: &mut Vec<String>, missing: &mut Vec<Vec<String>>) {
    let children: Vec<(String, &Value, Option<&Value>)> = match given {
        Value::Object(fields) => fields.iter().map(|(key, value)| (key.clone(), value, written.get(key))).collect(),
        Value::Array(items) => items.iter().enumerate().map(|(index, value)| (index.to_string(), value, written.get(index))).collect(),
        _ => return,
    };
    for (key, value, kept) in children {
        path.push(key);
        match kept {
            Some(kept) => find_missing(value, kept, path, missing),
            None if !value.is_null() => missing.push(path.clone()),
            None => {}
        }
        path.pop();
    }
}

/// Replaces the folders of linked images in a layout by the file name alone.
pub(crate) fn hide_folders(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            if fields.get("source_type").and_then(Value::as_str) == Some("linked") {
                let name = fields.get("path").and_then(|path| path.get("components")).and_then(Value::as_array).and_then(|parts| parts.last()).cloned();
                fields.insert("path".into(), json!({ "file_name": name, "folder": "hidden" }));
            }
            fields.values_mut().for_each(hide_folders);
        }
        Value::Array(items) => items.iter_mut().for_each(hide_folders),
        _ => {}
    }
}

/// A report as it is named to the assistant: its title, and its file name when it has one. Never its folder.
pub(crate) fn describe_name(report: &OpenReportState) -> String {
    match report.file_path.as_ref().and_then(|path| path.file_name()) {
        Some(file) => format!("\"{}\" ({})", report.title(), file.to_string_lossy()),
        None => format!("\"{}\" (not saved yet)", report.title()),
    }
}

pub(crate) struct Context<'a> {
    pub(crate) app: &'a mut dyn AppAccess,
    pub(crate) seen: &'a mut Seen,
    pub(crate) registry: &'a Registry,
    /// What the tool named among its needs.
    pub(crate) found: &'a Found,
}

impl Context<'_> {
    /// The open report with `id`. A call for one that has been closed is refused with an explanation.
    pub(crate) fn report(&mut self, id: u64) -> Result<&OpenReportState, String> {
        match self.app.state().loaded_reports.iter().find(|report| report.id == id) {
            Some(report) => {
                self.seen.report(report);
                Ok(report)
            }
            None => Err(match self.seen.reports.get(&id) {
                Some(name) => format!(
                    "This tool call was automatically rejected because report {name} is no longer open. Further calls for this report will also be rejected unless the user reopens it. If it is reopened, read it again before making changes."
                ),
                None => format!("This tool call was automatically rejected because there is no open report with id {id}."),
            }),
        }
    }
}

/// How a call ended, and what it changed.
#[derive(Debug)]
pub(crate) struct Executed {
    pub(crate) execution: Execution,
    pub(crate) changes: Vec<Change>,
    /// The query edit it was, when a permission to run the report may stay open after it.
    pub(crate) edit: Option<AllowedEdit>,
}

impl From<Execution> for Executed {
    fn from(execution: Execution) -> Self {
        Self { execution, changes: Vec::new(), edit: None }
    }
}

pub(crate) enum Outcome {
    Done(Executed),
    Later(Pending<Execution>),
    /// Goes on with the templates and jobs, once the window is done with the call.
    Stored(StoredWork),
}

pub(crate) type StoredWork = Box<dyn FnOnce(Arc<dyn Stored>) -> Pending<Executed> + Send>;

impl Outcome {
    /// Work with the templates and jobs that changes nothing a change list shows.
    pub(crate) fn stored<F: Future<Output = Result<Value, String>> + Send + 'static>(work: impl FnOnce(Arc<dyn Stored>) -> F + Send + 'static) -> Self {
        Self::Stored(Box::new(move |stored| {
            let work = work(stored);
            Box::pin(async move { execution(work.await).into() })
        }))
    }

    pub(crate) fn from_result(result: Result<Value, String>) -> Self {
        Self::Done(execution(result).into())
    }
}

pub(crate) fn execution(result: Result<Value, String>) -> Execution {
    match result {
        Ok(value) => Execution::done(value.to_string()),
        Err(reason) => Execution::Failed(reason),
    }
}

type PrepareFn = Arc<dyn Fn(&mut Context<'_>, &Value) -> Result<Prepared, String> + Send + Sync>;
type NeedsFn = Arc<dyn Fn(&Value) -> Vec<Need> + Send + Sync>;
type RunFn = Arc<dyn Fn(&mut Context<'_>, &Value, &Value) -> Outcome + Send + Sync>;

#[derive(Clone)]
pub(crate) struct Tool {
    pub(crate) spec: ToolSpec,
    /// Refuses a call that cannot be carried out, and for a gated tool describes what the user is asked to approve.
    pub(crate) prepare: PrepareFn,
    /// Carries the call out. The last argument is the ticket `prepare` gave.
    pub(crate) run: RunFn,
    /// What has to be looked up for a call before it is prepared, and again before it is carried out.
    pub(crate) needs: NeedsFn,
}

fn no_needs() -> NeedsFn {
    Arc::new(|_| Vec::new())
}

/// The needs of a tool that is about the one thing an argument names.
pub(crate) fn named(argument: &'static str, need: fn(String) -> Need) -> impl Fn(&Value) -> Vec<Need> + Send + Sync + 'static {
    move |input| input[argument].as_str().map(|name| need(name.to_owned())).into_iter().collect()
}

/// Reads the arguments of a call, saying what is wrong with them.
pub(crate) fn arguments<T: DeserializeOwned>(input: &Value) -> Result<T, String> {
    serde_json::from_value(input.clone()).map_err(|error| format!("The arguments are not valid: {error}."))
}

impl Tool {
    /// Names what the tool has to know of the templates and jobs, going by the arguments of a call.
    pub(crate) fn needing(mut self, needs: impl Fn(&Value) -> Vec<Need> + Send + Sync + 'static) -> Self {
        self.needs = Arc::new(needs);
        self
    }

    /// A tool that only reads, without approval.
    pub(crate) fn view<T: DeserializeOwned + 'static>(
        spec: ToolSpec,
        run: impl Fn(&mut Context<'_>, T) -> Result<Value, String> + Send + Sync + 'static,
    ) -> Self {
        Self::custom(spec, move |context, input| match arguments(input) {
            Ok(input) => Outcome::from_result(run(context, input)),
            Err(reason) => Outcome::from_result(Err(reason)),
        })
    }

    /// A tool that needs no approval and says itself how it ends.
    pub(crate) fn custom(spec: ToolSpec, run: impl Fn(&mut Context<'_>, &Value) -> Outcome + Send + Sync + 'static) -> Self {
        Self { spec, prepare: Arc::new(|_, _| Ok(Prepared::default())), run: Arc::new(move |context, input, _| run(context, input)), needs: no_needs() }
    }

    /// A tool that changes things. `plan` checks the call and says what would be written. It is asked again when the
    /// approved call is carried out, and nothing is written unless the answer and the targets are still the same.
    pub(crate) fn edit<T: DeserializeOwned + 'static>(
        spec: ToolSpec,
        plan: impl Fn(&mut Context<'_>, T) -> Result<Plan, String> + Send + Sync + 'static,
    ) -> Self {
        let plan = Arc::new(plan);
        let planned = {
            let plan = plan.clone();
            move |context: &mut Context<'_>, input: &Value| {
                let plan = plan(context, arguments(input)?)?;
                let ticket = plan.ticket(context.app, context.found)?;
                Ok::<_, String>((plan, ticket))
            }
        };
        let again = planned.clone();
        Self {
            spec,
            prepare: Arc::new(move |context, input| {
                planned(context, input).map(|(plan, ticket)| Prepared { preview: Some(plan.preview), ticket })
            }),
            run: Arc::new(move |context, input, ticket| match again(context, input) {
                Ok((plan, now)) if now == *ticket => plan.carry_out(context.app, context.found),
                Ok(_) => stale(OUTDATED),
                Err(reason) => stale(&reason),
            }),
            needs: no_needs(),
        }
    }
}

/// What a tool that acts, rather than writes values, would do once approved.
pub(crate) struct Action {
    pub(crate) preview: Preview,
    /// What the approval was given for. Another value means it no longer applies.
    pub(crate) ticket: Value,
    pub(crate) run: Box<dyn FnOnce(&mut dyn AppAccess) -> Outcome>,
}

impl Tool {
    /// A tool that does something that cannot be taken back. `plan` is asked again when the approved call is carried
    /// out, as for [`Tool::edit`].
    pub(crate) fn act<T: DeserializeOwned + 'static>(
        spec: ToolSpec,
        plan: impl Fn(&mut Context<'_>, T) -> Result<Action, String> + Send + Sync + 'static,
    ) -> Self {
        let plan = Arc::new(plan);
        let again = plan.clone();
        Self {
            spec,
            prepare: Arc::new(move |context, input| {
                plan(context, arguments(input)?).map(|action| Prepared { preview: Some(action.preview), ticket: action.ticket })
            }),
            run: Arc::new(move |context, input, ticket| match arguments(input).and_then(|input| again(context, input)) {
                Ok(action) if action.ticket == *ticket => (action.run)(context.app),
                Ok(_) => stale(OUTDATED),
                Err(reason) => stale(&reason),
            }),
            needs: no_needs(),
        }
    }
}

const OUTDATED: &str = "What this was about changed while waiting for approval, so nothing was done. Read it again.";

fn stale(reason: &str) -> Outcome {
    Outcome::Done(Execution::Stale(reason.to_owned()).into())
}

/// One value to be written.
pub(crate) struct Edit {
    pub(crate) target: Target,
    /// What is changed, for the user.
    pub(crate) label: String,
    pub(crate) after: Option<Value>,
}

/// What an editing call would do.
pub(crate) struct Plan {
    pub(crate) preview: Preview,
    pub(crate) edits: Vec<Edit>,
    /// What the model is told once it is done.
    pub(crate) result: Value,
}

impl Plan {
    /// The state this plan was made from, and what it would write. A changed report or a changed plan gives another.
    fn ticket(&self, app: &dyn AppAccess, found: &Found) -> Result<Value, String> {
        let mut state = Vec::new();
        for edit in &self.edits {
            state.push(json!([edit.target, value_of(app, found, &edit.target)?, edit.after]));
        }
        let text = Value::from(state).to_string();
        Ok(json!(blake3::hash(text.as_bytes()).to_hex().to_string()))
    }

    fn carry_out(self, app: &mut dyn AppAccess, found: &Found) -> Outcome {
        if self.edits.iter().any(|edit| edit.target.is_stored()) {
            return self.carry_out_stored(found);
        }
        Outcome::Done(self.carry_out_here(app))
    }

    /// Hands on the writing of a template or a job. Such a plan has the one edit.
    fn carry_out_stored(mut self, found: &Found) -> Outcome {
        let (Some(edit), true) = (self.edits.pop(), self.edits.is_empty()) else {
            return Outcome::Done(Execution::Failed(String::from("This cannot be done in one step.")).into());
        };
        let before = match found.value(&edit.target) {
            Ok(before) => before,
            Err(reason) => return Outcome::Done(Execution::Failed(reason).into()),
        };
        let result = self.result.to_string();
        Outcome::Stored(Box::new(move |stored| {
            Box::pin(async move {
                match stored::apply(&stored, edit.target, edit.label, before, edit.after).await {
                    Ok(Ok(change)) => Executed { execution: Execution::done(result), changes: vec![change], edit: None },
                    Ok(Err(reason)) => Execution::Failed(reason).into(),
                    Err(()) => Execution::Stale(OUTDATED.to_owned()).into(),
                }
            })
        }))
    }

    fn carry_out_here(self, app: &mut dyn AppAccess) -> Executed {
        let mut made = Vec::new();
        for edit in self.edits {
            match changes::apply(app, edit.target, edit.label, edit.after) {
                Ok(change) => made.push(change),
                Err(reason) => {
                    // All of it or none of it.
                    for change in made.iter().rev() {
                        if changes::revert(app, change).is_err() {
                            log::warn!("Part of a failed change of the assistant could not be taken back.");
                        }
                    }
                    return Execution::Failed(reason).into();
                }
            }
        }
        Executed { execution: Execution::done(self.result.to_string()), changes: made, edit: None }
    }
}

/// The value a target has now.
fn value_of(app: &dyn AppAccess, found: &Found, target: &Target) -> Result<Option<Value>, String> {
    if target.is_stored() { found.value(target) } else { changes::read(app, target) }
}

/// A request for approval, with the parts that every one has.
pub(crate) fn preview(title: &str, approve: &str, description: Vec<Span>) -> Preview {
    Preview {
        title: title.to_owned(),
        description,
        details: Vec::new(),
        warnings: Vec::new(),
        approve_label: approve.to_owned(),
        destructive: false,
    }
}

pub(crate) fn text(text: impl Into<String>) -> Span {
    Span::Text(text.into())
}

pub(crate) fn name(name: impl Into<String>) -> Span {
    Span::Name(name.into())
}

/// A change list, deletions first.
pub(crate) fn change_list(mut lines: Vec<ChangeLine>) -> Detail {
    lines.sort_by_key(|line| line.kind);
    Detail::Changes(lines)
}

/// The input schema of an object with `properties`, of which `required` must be given.
pub(crate) fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

pub(crate) fn report_property() -> Value {
    json!({ "type": "integer", "description": "The id of an open report, as given in app_context." })
}

/// Every tool there is.
pub(crate) fn all() -> Vec<Tool> {
    let mut tools = Vec::new();
    tools.extend(reports::tools());
    tools.extend(queries::tools());
    tools.extend(prompts::tools());
    tools.extend(pages::tools());
    tools.extend(page_edits::tools());
    tools.extend(attached_images::tools());
    tools.extend(data::tools());
    tools.extend(run::tools());
    tools.extend(settings::tools());
    tools.extend(connections::tools());
    tools.extend(templates::tools());
    tools.extend(jobs::tools());
    tools.extend(app_info::tools());
    tools.extend(links::tools());
    tools
}

/// The one catalog of the app's tools.
pub(crate) fn catalog() -> Arc<Catalog> {
    static CATALOG: std::sync::OnceLock<Arc<Catalog>> = std::sync::OnceLock::new();
    CATALOG.get_or_init(|| Arc::new(Catalog::new(all()))).clone()
}

/// The tools by name, and what the model is told of them.
pub(crate) struct Catalog {
    pub(crate) registry: Arc<Registry>,
    tools: BTreeMap<&'static str, Tool>,
}

impl Catalog {
    pub(crate) fn new(tools: Vec<Tool>) -> Self {
        let registry = Arc::new(Registry::new(tools.iter().map(|tool| tool.spec.clone()).collect()));
        Self { registry, tools: tools.into_iter().map(|tool| (tool.spec.name, tool)).collect() }
    }

    pub(crate) fn get(&self, name: &str) -> Option<Tool> {
        self.tools.get(name).cloned()
    }
}

#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod tests;
