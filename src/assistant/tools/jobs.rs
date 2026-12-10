//! Scheduled jobs.
//!
//! A job runs queries and writes files without anyone watching, so the two safety checks of a run apply to making,
//! changing and starting one. The assistant never chooses where files go: a new job writes beside its report file, and
//! the folder of a job cannot be changed from here.

use std::collections::BTreeMap;
use std::path::Path;

use akhsia_ai::agent::{ChangeKind, ChangeLine, Detail};
use akhsia_ai::tools::{Access, Area, ToolSpec};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::connections::scrub;
use super::reports::find_query;
use super::run::runnable;
use super::{Action, AppAccess, Context, Edit, Outcome, Plan, Target, Tool, change_list, name, object, preview, report_property, text};
use crate::scheduler::configuration::{CatchUpSelection, JobConfiguration, MissedRunPolicy, PromptRule, ScheduledExport};
use crate::scheduler::output::CollisionPolicy;
use crate::scheduler::outputs::OutputDefinition;
use crate::scheduler::outputs::file::FileOptions;
use crate::scheduler::recurrence::ScheduleRule;
use crate::state::ReportDefinition;

/// A job as a change keeps it: what is needed to make it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct JobValue {
    pub(crate) name: String,
    pub(crate) enabled: bool,
    pub(crate) configuration: Value,
    /// The kept copy of the report. Empty for a job not made yet, which takes one from `source_path`.
    pub(crate) snapshot_id: String,
    pub(crate) source_path: Option<String>,
    pub(crate) source_filename: Option<String>,
    pub(crate) report_title: Option<String>,
    pub(crate) file_hash: Option<String>,
    pub(crate) imported_at: Option<i64>,
}

/// A saved job with how it last went.
#[derive(Clone, Debug)]
pub(crate) struct JobRecord {
    pub(crate) value: JobValue,
    pub(crate) last_status: Option<String>,
    pub(crate) last_result: Option<String>,
}

const MAX_NAME_CHARS: usize = 200;

fn found(context: &Context<'_>, id: &str) -> Result<JobRecord, String> {
    context.app.job(id)?.ok_or_else(|| format!("This tool call was automatically rejected because there is no scheduled job with id {id}. It may have been deleted. Use list_jobs."))
}

fn configuration_of(job: &JobValue) -> Result<JobConfiguration, String> {
    serde_json::from_value(job.configuration.clone()).map_err(|_| String::from("This job was set up by another version of the app and cannot be changed here."))
}

/// Refuses a job whose report is not known to only read.
fn safe_to_run(context: &Context<'_>, report: &ReportDefinition) -> Result<(), String> {
    runnable(context.app.state(), report, None).map(drop)
}

fn parsed<T: serde::de::DeserializeOwned>(value: &Value, what: &str) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|error| format!("The {what} is not valid: {error}."))
}

fn missed_policy(word: &str) -> Result<MissedRunPolicy, String> {
    parsed(&json!(word), "choice for missed runs")
}

/// Checks a configuration against the report it is for, as the scheduler will.
fn check(report: &ReportDefinition, configuration: &JobConfiguration) -> Result<(), String> {
    configuration.validate()?;
    let mut report = report.clone();
    report.queries = report.queries_for_storage();
    configuration.output.prepare(&report, 1_700_000_000)?;
    crate::ui::blueprint::prompt_dialog::scheduled_values::resolve(&crate::app::used_prompts(&report), &configuration.prompts, 1_700_000_000)?;
    Ok(())
}

fn job_name(wanted: &str) -> Result<String, String> {
    let wanted = wanted.trim();
    if wanted.is_empty() || wanted.chars().count() > MAX_NAME_CHARS || wanted.chars().any(char::is_control) {
        return Err(String::from("Give the job a short name."));
    }
    Ok(wanted.to_owned())
}

/// A file name, never a path.
fn file_name(wanted: &str, extension: &str) -> Result<String, String> {
    if wanted.contains(['/', '\\']) || wanted.starts_with('.') || wanted.trim().is_empty() {
        return Err(String::from("The file name cannot name a folder or start with a dot."));
    }
    if !wanted.to_ascii_lowercase().ends_with(&format!(".{extension}")) {
        return Err(format!("The file name has to end in .{extension}."));
    }
    Ok(wanted.to_owned())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ForJob {
    job_id: String,
}

fn get_job(context: &mut Context<'_>, input: ForJob) -> Result<Action, String> {
    let job = found(context, &input.job_id)?;
    let mut configuration = job.value.configuration.clone();
    let folder = configuration.pointer("/output/options/folder").and_then(Value::as_str).map(str::to_owned);
    if let Some(options) = configuration.pointer_mut("/output/options").and_then(Value::as_object_mut) {
        options.remove("folder");
    }
    let result = job.last_result.map(|result| {
        let result = scrub(&context.app.state().connection_profiles, &result);
        folder.as_deref().filter(|folder| folder.len() > 1).map_or_else(|| result.clone(), |folder| result.replace(folder, "(folder)"))
    });
    let facts = json!({
        "name": job.value.name,
        "enabled": job.value.enabled,
        "report_title": job.value.report_title,
        "report_file": job.value.source_filename,
        "configuration": configuration,
        "last_status": job.last_status,
        "last_result": result,
    });
    let mut preview = preview("Allow reading a scheduled job?", "Allow Reading", vec![text("The assistant wants to read the scheduled job "), name(&job.value.name), text(".")]);
    preview.warnings.push("Its schedule, prompt values and last result are sent to the AI provider.".into());
    let ticket = facts.clone();
    Ok(Action { preview, ticket, run: Box::new(move |_| Outcome::from_result(Ok(facts))) })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    report_id: u64,
    name: String,
    schedule: Value,
    format: String,
    query_id: Option<String>,
    file_name: Option<String>,
    missed: Option<String>,
    #[serde(default)]
    prompts: BTreeMap<String, Value>,
    enabled: Option<bool>,
}

fn prompt_rules(given: &BTreeMap<String, Value>) -> Result<BTreeMap<String, PromptRule>, String> {
    given.iter().map(|(name, rule)| Ok((name.clone(), parsed(rule, &format!("rule for the prompt {name}"))?))).collect()
}

fn export_for(report: &ReportDefinition, format: &str, query_id: Option<usize>) -> Result<ScheduledExport, String> {
    match format {
        "csv" => Ok(ScheduledExport::Csv { query_index: query_id.unwrap_or(0), delimiter: b',', include_headers: true }),
        "xlsx" => Ok(ScheduledExport::Xlsx),
        "pdf" if report.page_layout.is_some() => Ok(ScheduledExport::Pdf { page_set_id: None, page_set_ids: None }),
        "pdf" => Err(String::from("The report has no page layout to make a PDF from.")),
        _ => Err(String::from("format is csv, xlsx or pdf.")),
    }
}

/// The schedule in the words the scheduler window uses.
fn describe(configuration: &JobConfiguration) -> String {
    crate::ui::scheduler_window::detail_schedule(&configuration.schedule)
}

fn create(context: &mut Context<'_>, input: Create) -> Result<Plan, String> {
    let wanted = job_name(&input.name)?;
    let report = context.report(input.report_id)?;
    let Some(path) = report.file_path.clone().filter(|_| !report.dirty) else {
        return Err(String::from("A job runs a saved copy of a report. Save the report first."));
    };
    let query_index = input.query_id.as_deref().map(|id| find_query(report, id).map(|(index, _)| index)).transpose()?;
    let definition = report.report.clone();
    let title = report.title().to_owned();
    safe_to_run(context, &definition)?;
    let folder = path.parent().map(Path::to_path_buf).ok_or("The report file has no folder.")?;
    let format = input.format.to_ascii_lowercase();
    let export = export_for(&definition, &format, query_index)?;
    let default_name = format!("report-${{date}}-${{time}}.{format}");
    let filename = file_name(input.file_name.as_deref().unwrap_or(&default_name), &format)?;
    let configuration = JobConfiguration {
        version: 1,
        schedule: parsed::<ScheduleRule>(&input.schedule, "schedule")?,
        missed: input.missed.as_deref().map_or(Ok(MissedRunPolicy::Skip), missed_policy)?,
        catch_up_selection: Some(CatchUpSelection::Newest),
        avoid_output_collisions: true,
        prompts: prompt_rules(&input.prompts)?,
        schema: None,
        frequency_hint: None,
        output: OutputDefinition::file(FileOptions { folder: folder.clone(), filename: filename.clone(), collision: CollisionPolicy::NumberedSuffix, export, raw_values: false }),
    };
    check(&definition, &configuration)?;
    let enabled = input.enabled.unwrap_or(true);
    let value = JobValue {
        name: wanted.clone(),
        enabled,
        configuration: serde_json::to_value(&configuration).map_err(|error| error.to_string())?,
        snapshot_id: String::new(),
        source_path: Some(path.to_string_lossy().into_owned()),
        source_filename: None,
        report_title: Some(title.clone()),
        file_hash: None,
        imported_at: None,
    };
    let mut preview = preview("Allow new scheduled job?", "Allow New Job", vec![
        text("The assistant wants to schedule the report "),
        name(&title),
        text(" as the job "),
        name(&wanted),
        text("."),
    ]);
    preview.details.push(Detail::Facts(vec![
        ("Schedule".into(), describe(&configuration)),
        ("Writes".into(), filename),
        ("Into".into(), folder.display().to_string()),
        ("Enabled".into(), if enabled { "yes" } else { "no" }.into()),
    ]));
    preview.warnings.push("The job runs queries and writes files on its own. Existing files are not overwritten.".into());
    Ok(Plan {
        preview,
        edits: vec![Edit { target: Target::new_job(), label: format!("New scheduled job \"{wanted}\""), after: Some(serde_json::to_value(value).map_err(|error| error.to_string())?) }],
        result: json!({ "created": wanted, "note": "Use list_jobs for its id." }),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    job_id: String,
    name: Option<String>,
    enabled: Option<bool>,
    schedule: Option<Value>,
    missed: Option<String>,
    prompts: Option<BTreeMap<String, Value>>,
    file_name: Option<String>,
}

fn edit(context: &mut Context<'_>, input: Change) -> Result<Plan, String> {
    let job = found(context, &input.job_id)?.value;
    let mut configuration = configuration_of(&job)?;
    let mut new = job.clone();
    let mut lines = Vec::new();
    if let Some(wanted) = &input.name {
        new.name = job_name(wanted)?;
        if new.name != job.name {
            lines.push(ChangeLine::modified("Name", &job.name, &new.name));
        }
    }
    if let Some(enabled) = input.enabled.filter(|enabled| *enabled != job.enabled) {
        new.enabled = enabled;
        let word = |on: bool| if on { "yes" } else { "no" };
        lines.push(ChangeLine::modified("Enabled", word(job.enabled), word(enabled)));
    }
    let before = serde_json::to_value(&configuration).map_err(|error| error.to_string())?;
    if let Some(schedule) = &input.schedule {
        let (old, old_rule) = (describe(&configuration), json!(configuration.schedule));
        configuration.schedule = parsed(schedule, "schedule")?;
        // The editor's remembered way of showing the old schedule no longer fits.
        configuration.frequency_hint = None;
        if json!(configuration.schedule) != old_rule {
            lines.push(ChangeLine::modified("Schedule", old, describe(&configuration)));
        }
    }
    if let Some(word) = &input.missed {
        let old = json!(configuration.missed);
        configuration.missed = missed_policy(word)?;
        if json!(configuration.missed) != old {
            lines.push(ChangeLine::modified("Missed runs", old.as_str().unwrap_or_default(), word));
        }
    }
    if let Some(prompts) = &input.prompts {
        let old = json!(configuration.prompts);
        configuration.prompts = prompt_rules(prompts)?;
        if json!(configuration.prompts) != old {
            lines.push(ChangeLine::modified("Prompt values", old.to_string(), json!(configuration.prompts).to_string()));
        }
    }
    if let Some(wanted) = &input.file_name {
        let mut options = configuration.output.file_options()?;
        let extension = match options.export {
            ScheduledExport::Csv { .. } => "csv",
            ScheduledExport::Xlsx => "xlsx",
            ScheduledExport::Pdf { .. } => "pdf",
        };
        let wanted = file_name(wanted, extension)?;
        if wanted != options.filename {
            lines.push(ChangeLine::modified("File name", &options.filename, &wanted));
            options.filename = wanted;
            configuration.output = OutputDefinition::file(options);
        }
    }
    if lines.is_empty() {
        return Err(String::from("Nothing would change: the call gives no value that differs from the current one. Give name, enabled, schedule, missed, prompts or file_name, with a new value. get_job shows the current values."));
    }
    let after = serde_json::to_value(&configuration).map_err(|error| error.to_string())?;
    let report = context.app.job_report(&job.snapshot_id)?;
    // Switching a job off is always allowed.
    if new.enabled {
        safe_to_run(context, &report)?;
    }
    if after != before {
        check(&report, &configuration)?;
        new.configuration = after;
    }
    let mut preview = preview("Allow scheduled job edit?", "Allow Job Edit", vec![text("The assistant wants to change the scheduled job "), name(&job.name), text(".")]);
    preview.details.push(change_list(lines));
    Ok(Plan {
        preview,
        edits: vec![Edit { target: Target::job(&input.job_id), label: format!("Scheduled job \"{}\"", job.name), after: Some(serde_json::to_value(new).map_err(|error| error.to_string())?) }],
        result: json!({ "changed": true }),
    })
}

fn delete(context: &mut Context<'_>, input: ForJob) -> Result<Plan, String> {
    let job = found(context, &input.job_id)?.value;
    let mut preview = preview("Allow deleting a scheduled job?", "Delete Job", vec![text("The assistant wants to delete the scheduled job "), name(&job.name), text(".")]);
    preview.destructive = true;
    preview.details.push(change_list(vec![ChangeLine::new(ChangeKind::Delete, format!("Scheduled job {}", job.name))]));
    preview.warnings.push("Its run history is deleted with it and does not come back if the job is restored.".into());
    Ok(Plan {
        preview,
        edits: vec![Edit { target: Target::job(&input.job_id), label: format!("Deleted scheduled job \"{}\"", job.name), after: None }],
        result: json!({ "deleted": true }),
    })
}

fn run_job(context: &mut Context<'_>, input: ForJob) -> Result<Action, String> {
    let job = found(context, &input.job_id)?.value;
    let report = context.app.job_report(&job.snapshot_id)?;
    safe_to_run(context, &report)?;
    let mut preview = preview("Allow running a job now?", "Run Job", vec![text("The assistant wants to run the scheduled job "), name(&job.name), text(" now.")]);
    preview.warnings.push("It runs its queries and writes its files.".into());
    let ticket = json!(blake3::hash(json!(job).to_string().as_bytes()).to_hex().to_string());
    let id = input.job_id;
    Ok(Action {
        preview,
        ticket,
        run: Box::new(move |app| Outcome::from_result(app.run_job(&id).map(|()| json!({ "queued": true, "note": "list_jobs shows how it went once it has run." })))),
    })
}

/// Writes the job with `id`, a new one when the id is empty, or deletes it. Returns its id.
pub(super) fn write(app: &mut dyn AppAccess, id: &str, value: Option<&Value>) -> Result<String, String> {
    let value = value.map(|value| serde_json::from_value::<JobValue>(value.clone()).map_err(|_| String::from("The recorded value cannot be read."))).transpose()?;
    app.write_job(id, value)
}

pub(super) fn tools() -> Vec<Tool> {
    let job = || object(json!({ "job_id": { "type": "string", "description": "The id of a job, from list_jobs." } }), &["job_id"]);
    let schedule = || {
        json!({ "type": "object", "description": "One of {\"kind\":\"cron_local\",\"expression\":\"0 7 * * 1-5\"}, {\"kind\":\"cron_timezone\",\"expression\":\"0 7 * * *\",\"timezone\":\"Europe/Paris\"}, {\"kind\":\"daily_interval\",\"minutes\":30,\"timezone\":null}, {\"kind\":\"once\",\"at\":<unix seconds>}." })
    };
    let missed = || json!({ "type": "string", "enum": ["skip", "latest", "all"] });
    let prompts = || json!({ "type": "object", "description": "By prompt name: {\"kind\":\"fixed\",\"value\":\"x\"} or {\"kind\":\"automatic\"}." });
    vec![
        Tool::act(ToolSpec::view("get_job", Area::Scheduler, "Read the settings of a scheduled job.", "Returns one job: schedule, prompt values, output and last result.", job()).gated(), get_job),
        Tool::edit(
            ToolSpec::action(
                "create_job",
                Area::Scheduler,
                Access::Create,
                "Schedule a saved report. Files are written beside the report.",
                "Schedules a saved report that only reads. Files go into the folder of the report file; you only name the file, and ${date} and ${time} may be used in it.",
                object(json!({ "report_id": report_property(), "name": { "type": "string" }, "schedule": schedule(), "format": { "type": "string", "enum": ["csv", "xlsx", "pdf"] }, "query_id": { "type": "string", "description": "The query a csv file holds." }, "file_name": { "type": "string" }, "missed": missed(), "prompts": prompts(), "enabled": { "type": "boolean" } }), &["report_id", "name", "schedule", "format"]),
            ),
            create,
        ),
        Tool::edit(
            ToolSpec::action(
                "edit_job",
                Area::Scheduler,
                Access::Edit,
                "Change a scheduled job.",
                "Changes the name, whether it is enabled, the schedule, missed runs, prompt values or file name of a job. Read it first.",
                object(json!({ "job_id": { "type": "string" }, "name": { "type": "string" }, "enabled": { "type": "boolean" }, "schedule": schedule(), "missed": missed(), "prompts": prompts(), "file_name": { "type": "string" } }), &["job_id"]),
            ),
            edit,
        ),
        Tool::edit(ToolSpec::action("delete_job", Area::Scheduler, Access::Delete, "Delete a scheduled job.", "Deletes a scheduled job and its history.", job()), delete),
        Tool::act(ToolSpec::action("run_job", Area::Scheduler, Access::Run, "Run a scheduled job now.", "Queues a job to run now. Refused if its report is not known to only read.", job()), run_job),
    ]
}
