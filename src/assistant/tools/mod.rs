//! The tools of the assistant. Each is defined once, next to what carries it out.
//!
//! Tools run on the GTK thread against [`AppAccess`], which the main window implements.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use akhsia_ai::agent::Execution;
use akhsia_ai::tools::{Registry, ToolSpec};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::state::{AppState, OpenReportState};

mod app_info;
mod context;
mod links;
mod pages;
mod reports;
pub(crate) mod setting_keys;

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

pub(crate) enum Outcome {
    Done(Execution),
    Later(Pending<Execution>),
}

impl Outcome {
    pub(crate) fn from_result(result: Result<Value, String>) -> Self {
        Self::Done(execution(result))
    }
}

pub(crate) fn execution(result: Result<Value, String>) -> Execution {
    match result {
        Ok(value) => Execution::done(value.to_string()),
        Err(reason) => Execution::Failed(reason),
    }
}

type CheckFn = Arc<dyn Fn(&mut Context<'_>, &Value) -> Result<(), String> + Send + Sync>;
type RunFn = Arc<dyn Fn(&mut Context<'_>, &Value) -> Outcome + Send + Sync>;

#[derive(Clone)]
pub(crate) struct Tool {
    pub(crate) spec: ToolSpec,
    /// Refuses a call that cannot be carried out, before anything is done for it.
    pub(crate) check: CheckFn,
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
        Self { spec, check: Arc::new(|_, _| Ok(())), run: Arc::new(run) }
    }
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
