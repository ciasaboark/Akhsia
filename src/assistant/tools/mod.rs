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

use crate::state::{AppState, OpenReportState};

mod app_info;
pub(crate) mod changes;
mod context;
mod links;
mod pages;
mod reports;
pub(crate) mod setting_keys;

pub(crate) use changes::{Change, Target};
pub(crate) use context::describe_app;
pub(crate) use links::{APP_LINK, Link, Screen};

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

    fn templates(&self) -> Vec<TemplateFacts>;

    /// A saved template as the assistant is shown it, with no folder names.
    fn template(&self, id: &str) -> Result<Value, String>;

    fn jobs(&self) -> Pending<Result<Vec<JobFacts>, String>>;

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
}

impl From<Execution> for Executed {
    fn from(execution: Execution) -> Self {
        Self { execution, changes: Vec::new() }
    }
}

pub(crate) enum Outcome {
    Done(Executed),
    Later(Pending<Execution>),
}

impl Outcome {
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
type RunFn = Arc<dyn Fn(&mut Context<'_>, &Value, &Value) -> Outcome + Send + Sync>;

#[derive(Clone)]
pub(crate) struct Tool {
    pub(crate) spec: ToolSpec,
    /// Refuses a call that cannot be carried out, and for a gated tool describes what the user is asked to approve.
    pub(crate) prepare: PrepareFn,
    /// Carries the call out. The last argument is the ticket `prepare` gave.
    pub(crate) run: RunFn,
}

/// Reads the arguments of a call, saying what is wrong with them.
pub(crate) fn arguments<T: DeserializeOwned>(input: &Value) -> Result<T, String> {
    serde_json::from_value(input.clone()).map_err(|error| format!("The arguments are not valid: {error}."))
}

impl Tool {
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
        Self { spec, prepare: Arc::new(|_, _| Ok(Prepared::default())), run: Arc::new(move |context, input, _| run(context, input)) }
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
                let ticket = plan.ticket(context.app)?;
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
                Ok((plan, now)) if now == *ticket => Outcome::Done(plan.carry_out(context.app)),
                Ok(_) => stale("What this was about changed while waiting for approval, so nothing was done. Read it again."),
                Err(reason) => stale(&reason),
            }),
        }
    }
}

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
    fn ticket(&self, app: &dyn AppAccess) -> Result<Value, String> {
        let mut state = Vec::new();
        for edit in &self.edits {
            state.push(json!([edit.target, changes::read(app, &edit.target)?, edit.after]));
        }
        let text = Value::from(state).to_string();
        Ok(json!(blake3::hash(text.as_bytes()).to_hex().to_string()))
    }

    fn carry_out(self, app: &mut dyn AppAccess) -> Executed {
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
        Executed { execution: Execution::done(self.result.to_string()), changes: made }
    }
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
    tools.extend(pages::tools());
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
