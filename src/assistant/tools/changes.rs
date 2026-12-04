//! What the assistant changed, and how it is taken back.
//!
//! Everything a tool edits is a [`Target`] whose value can be read and written. A change records the value before and
//! after, so taking it back is writing the old value, which is only done while the new one is still there.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::AppAccess;
use crate::state::OpenReportState;

/// Tells this run of the app from earlier ones. Open reports are only numbered within one run.
pub(crate) fn this_run() -> &'static str {
    static RUN: OnceLock<String> = OnceLock::new();
    RUN.get_or_init(|| uuid::Uuid::new_v4().to_string())
}

/// Something a tool can change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Target {
    /// The title, description and author of an open report.
    ReportDetails { run: String, report_id: u64 },
}

impl Target {
    pub(crate) fn report_details(report_id: u64) -> Self {
        Self::ReportDetails { run: this_run().to_owned(), report_id }
    }
}

/// One change to one target. No value means the target did not exist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Change {
    pub(crate) target: Target,
    /// What was changed, for the user.
    pub(crate) label: String,
    pub(crate) before: Option<Value>,
    pub(crate) after: Option<Value>,
}

#[derive(Deserialize)]
struct Details {
    title: String,
    description: Option<String>,
    author: Option<String>,
}

fn open_report<'a>(app: &'a dyn AppAccess, run: &str, id: u64) -> Result<&'a OpenReportState, String> {
    app.state()
        .loaded_reports
        .iter()
        .find(|report| run == this_run() && report.id == id)
        .ok_or_else(|| String::from("The report is no longer open."))
}

/// The value a target has now.
pub(crate) fn read(app: &dyn AppAccess, target: &Target) -> Result<Option<Value>, String> {
    match target {
        Target::ReportDetails { run, report_id } => {
            let report = &open_report(app, run, *report_id)?.report;
            Ok(Some(json!({ "title": report.title, "description": report.description, "author": report.author })))
        }
    }
}

fn write(app: &mut dyn AppAccess, target: &Target, value: Option<&Value>) -> Result<(), String> {
    let unreadable = || String::from("The recorded value cannot be read.");
    match target {
        Target::ReportDetails { run, report_id } => {
            open_report(app, run, *report_id)?;
            let details: Details = value.cloned().and_then(|value| serde_json::from_value(value).ok()).ok_or_else(unreadable)?;
            app.edit_report(*report_id, &mut |report| {
                report.report.title.clone_from(&details.title);
                report.report.description.clone_from(&details.description);
                report.report.author.clone_from(&details.author);
                report.mark_model_dirty();
            })
        }
    }
}

/// Gives a target a new value and records the change.
pub(crate) fn apply(app: &mut dyn AppAccess, target: Target, label: String, after: Option<Value>) -> Result<Change, String> {
    let before = read(app, &target)?;
    write(app, &target, after.as_ref())?;
    // What is there now, which is what must still be there for the change to be taken back.
    let after = read(app, &target)?;
    Ok(Change { target, label, before, after })
}

/// Takes a change back, unless the target has been changed again since.
pub(crate) fn revert(app: &mut dyn AppAccess, change: &Change) -> Result<(), String> {
    if read(app, &change.target)? != change.after {
        return Err(String::from("It has been changed again since, so it was left as it is."));
    }
    write(app, &change.target, change.before.as_ref())
}
