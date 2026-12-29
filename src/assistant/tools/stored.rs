//! The saved templates and scheduled jobs, as the tools reach them.
//!
//! They are kept in the application's database, which can be busy for a while, and a tool is planned on the GTK thread,
//! which must not wait for it. So each tool names what it has to know ([`Need`]), that is looked up first
//! ([`find`]), and the tool is planned with what was found. What it then writes is written afterwards ([`apply`]), and
//! only if what is there is still what the plan was made from.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;

use super::changes::{Change, Target};
use super::{JobFacts, JobRecord, JobValue, TemplateFacts};
use crate::assistant::service::queue::Asked;
use crate::state::ReportDefinition;
use crate::state::template::AktFileV1;

/// Something of the templates or jobs that a call has to know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Need {
    /// The list of templates.
    Templates,
    /// One template, by id.
    Template(String),
    /// One job, by id.
    Job(String),
    /// One job, by id, with the kept copy of its report.
    JobAndReport(String),
    /// The jobs whose reports use the connection with this name.
    JobsUsing(String),
}

impl Need {
    /// What has to be known to tell the value of a target. Nothing for what is not stored, or is not made yet.
    pub(crate) fn of(target: &Target) -> Option<Self> {
        match target {
            Target::Template { template_id } if !template_id.is_empty() => Some(Self::Template(template_id.clone())),
            Target::Job { job_id } if !job_id.is_empty() => Some(Self::Job(job_id.clone())),
            _ => None,
        }
    }
}

/// A template as it is saved, and the revision that is.
#[derive(Clone, Debug)]
pub(crate) struct SavedTemplate {
    pub(crate) file: AktFileV1,
    pub(crate) revision: i64,
}

/// Where templates and jobs are kept. Everything is done elsewhere and answered when it is done.
pub(crate) trait Stored: Send + Sync {
    /// The templates that have not been deleted. Whether one is open in the editor is not known here.
    fn templates(&self) -> Asked<Vec<TemplateFacts>>;

    /// A template that has not been deleted.
    fn template(&self, id: &str) -> Asked<Option<SavedTemplate>>;

    /// Saves a template, a new one when `id` is empty, brings a deleted one back, or with no file deletes it. With a
    /// `revision`, a template that has been saved again since is left alone. Returns its id.
    fn write_template(&self, id: &str, revision: Option<i64>, file: Option<AktFileV1>) -> Asked<String>;

    fn jobs(&self) -> Asked<Vec<JobFacts>>;

    fn job(&self, id: &str) -> Asked<Option<JobRecord>>;

    /// The kept copy of a report that a job runs.
    fn job_report(&self, snapshot_id: &str) -> Asked<ReportDefinition>;

    /// The names of the scheduled jobs whose reports use a connection.
    fn jobs_using_connection(&self, connection: &str) -> Asked<Vec<String>>;

    /// Saves a job, a new one when `id` is empty, makes a deleted one again, or with no value deletes it. It is left
    /// alone when it is not as it `was`. Returns its id.
    fn write_job(&self, id: &str, was: Option<JobValue>, value: Option<JobValue>) -> Asked<String>;

    /// Queues a job to run now.
    fn run_job(&self, id: &str) -> Asked<()>;
}

/// What was looked up for a call.
#[derive(Default)]
pub(crate) struct Found {
    templates: Option<Result<Vec<TemplateFacts>, String>>,
    template: BTreeMap<String, Result<Option<SavedTemplate>, String>>,
    job: BTreeMap<String, Result<Option<JobRecord>, String>>,
    /// By the id of the job.
    report: BTreeMap<String, Result<ReportDefinition, String>>,
    using: BTreeMap<String, Result<Vec<String>, String>>,
}

/// Looks up what a call has to know.
pub(crate) async fn find(stored: &Arc<dyn Stored>, needs: Vec<Need>) -> Found {
    let mut found = Found::default();
    for need in needs {
        match need {
            Need::Templates => found.templates = Some(stored.templates().await),
            Need::Template(id) => {
                let template = stored.template(&id).await;
                found.template.insert(id, template);
            }
            Need::Job(id) => {
                let job = stored.job(&id).await;
                found.job.insert(id, job);
            }
            Need::JobAndReport(id) => {
                let job = stored.job(&id).await;
                if let Ok(Some(job)) = &job {
                    let report = stored.job_report(&job.value.snapshot_id).await;
                    found.report.insert(id.clone(), report);
                }
                found.job.insert(id, job);
            }
            Need::JobsUsing(connection) => {
                let using = stored.jobs_using_connection(&connection).await;
                found.using.insert(connection, using);
            }
        }
    }
    found
}

/// What is asked for has to be named among the needs of the tool.
fn looked_up<'a, T>(found: Option<&'a Result<T, String>>) -> Result<&'a T, String> {
    debug_assert!(found.is_some(), "the tool does not name this among its needs");
    found.ok_or_else(|| String::from("This was not looked up."))?.as_ref().map_err(Clone::clone)
}

impl Found {
    pub(crate) fn templates(&self) -> Result<&[TemplateFacts], String> {
        looked_up(self.templates.as_ref()).map(Vec::as_slice)
    }

    pub(crate) fn template(&self, id: &str) -> Result<Option<&AktFileV1>, String> {
        Ok(looked_up(self.template.get(id))?.as_ref().map(|template| &template.file))
    }

    pub(crate) fn job(&self, id: &str) -> Result<Option<&JobRecord>, String> {
        Ok(looked_up(self.job.get(id))?.as_ref())
    }

    /// The report of the job with `id`.
    pub(crate) fn job_report(&self, id: &str) -> Result<&ReportDefinition, String> {
        looked_up(self.report.get(id))
    }

    pub(crate) fn jobs_using_connection(&self, connection: &str) -> Result<&[String], String> {
        looked_up(self.using.get(connection)).map(Vec::as_slice)
    }

    /// The value of a template or a job.
    pub(crate) fn value(&self, target: &Target) -> Result<Option<Value>, String> {
        match target {
            Target::Template { template_id } if !template_id.is_empty() => self.template(template_id)?.map(super::templates::value_of).transpose(),
            Target::Job { job_id } if !job_id.is_empty() => {
                self.job(job_id)?.map(|job| serde_json::to_value(&job.value).map_err(|_| String::from("The job cannot be recorded."))).transpose()
            }
            _ => Ok(None),
        }
    }
}

/// Why a value was not written.
enum Refused {
    /// Something else is there than what was expected, or nothing is.
    Changed { gone: bool },
    Failed(String),
}

fn parsed<T: serde::de::DeserializeOwned>(value: Option<&Value>) -> Result<Option<T>, Refused> {
    value.map(|value| serde_json::from_value(value.clone())).transpose().map_err(|_| Refused::Failed(String::from("The recorded value cannot be read.")))
}

/// Writes a template or a job in place of what is `expected` there. Returns the target as it is then known, and the
/// value it has.
async fn replace(stored: &Arc<dyn Stored>, target: Target, expected: Option<&Value>, value: Option<&Value>) -> Result<(Target, Option<Value>), Refused> {
    let found = find(stored, Need::of(&target).into_iter().collect()).await;
    let now = found.value(&target).map_err(Refused::Failed)?;
    if now.as_ref() != expected {
        return Err(Refused::Changed { gone: now.is_none() });
    }
    let target = match target {
        Target::Template { template_id } => {
            let revision = found.template.get(&template_id).and_then(|template| template.as_ref().ok()?.as_ref()).map(|template| template.revision);
            let file = parsed(value)?;
            Target::Template { template_id: stored.write_template(&template_id, revision, file).await.map_err(Refused::Failed)? }
        }
        Target::Job { job_id } => {
            let was = found.job.get(&job_id).and_then(|job| job.as_ref().ok()?.as_ref()).map(|job| job.value.clone());
            let value = parsed(value)?;
            Target::Job { job_id: stored.write_job(&job_id, was, value).await.map_err(Refused::Failed)? }
        }
        _ => return Err(Refused::Failed(String::from("This is not kept in the database."))),
    };
    // What is there now, which is what must still be there for the change to be taken back.
    let after = find(stored, Need::of(&target).into_iter().collect()).await.value(&target).unwrap_or_else(|_| value.cloned());
    Ok((target, after))
}

/// Writes a new value for a template or a job and records the change. The outer error says that what is there is no
/// longer what it was planned from.
pub(crate) async fn apply(stored: &Arc<dyn Stored>, target: Target, label: String, before: Option<Value>, after: Option<Value>) -> Result<Result<Change, String>, ()> {
    match replace(stored, target, before.as_ref(), after.as_ref()).await {
        Ok((target, after)) => Ok(Ok(Change { target, label, before, after })),
        Err(Refused::Changed { .. }) => Err(()),
        Err(Refused::Failed(reason)) => Ok(Err(reason)),
    }
}

/// Takes a change of a template or a job back, unless it has been changed again since.
pub(crate) async fn revert(stored: &Arc<dyn Stored>, change: &Change) -> Result<(), String> {
    match replace(stored, change.target.clone(), change.after.as_ref(), change.before.as_ref()).await {
        Ok(_) => Ok(()),
        Err(Refused::Changed { gone }) => Err(super::changes::no_longer_there(gone)),
        Err(Refused::Failed(reason)) => Err(reason),
    }
}
