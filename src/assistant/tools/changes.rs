//! What the assistant changed, and how it is taken back.
//!
//! Everything a tool edits is a [`Target`] whose value can be read and written. A change records the value before and
//! after, so taking it back is writing the old value, which is only done while the new one is still there.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::AppAccess;
use crate::prompt_validation::validate_report_prompts;
use crate::state::{
    OpenReportState, PageDefinitionV1, PageLayoutV1, PageObjectV1, QueryPart, ReportDefinition, ReportLayout,
    ReportPrompt, ReportQuery,
};

/// Tells this run of the app from earlier ones. Open reports are only numbered within one run.
pub(crate) fn this_run() -> &'static str {
    static RUN: OnceLock<String> = OnceLock::new();
    RUN.get_or_init(|| uuid::Uuid::new_v4().to_string())
}

/// Something a tool can change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Target {
    /// An open report as a whole, which can only be made, and closed again. An id of zero is a report not made yet.
    Report { run: String, report_id: u64 },
    /// The title, description and author of an open report.
    ReportDetails { run: String, report_id: u64 },
    /// One query. The position is where it goes when it has to be put back.
    Query { run: String, report_id: u64, query_id: String, position: usize },
    Prompt { run: String, report_id: u64, name: String, position: usize },
    /// One page set with its widgets.
    PageSet { run: String, report_id: u64, page_set_id: String, position: usize },
    /// One picture that a report keeps as an attachment, named by its hash.
    ReportImage { run: String, report_id: u64, hash: String },
    /// One setting of the app.
    Setting { key: String },
    /// One saved template. An empty id is a template not made yet.
    Template { template_id: String },
    /// One scheduled job. An empty id is a job not made yet.
    Job { job_id: String },
    /// One saved connection.
    Connection { run: String, connection_id: u64, position: usize },
}

impl Target {
    pub(crate) fn connection(connection_id: u64, position: usize) -> Self {
        Self::Connection { run: this_run().to_owned(), connection_id, position }
    }

    pub(crate) fn new_template() -> Self {
        Self::Template { template_id: String::new() }
    }

    pub(crate) fn template(template_id: &str) -> Self {
        Self::Template { template_id: template_id.to_owned() }
    }

    pub(crate) fn new_job() -> Self {
        Self::Job { job_id: String::new() }
    }

    pub(crate) fn job(job_id: &str) -> Self {
        Self::Job { job_id: job_id.to_owned() }
    }

    pub(crate) fn setting(key: &str) -> Self {
        Self::Setting { key: key.to_owned() }
    }

    /// The id of the report, when this is a report as a whole.
    pub(crate) fn report_id(&self) -> Option<u64> {
        match self {
            Self::Report { report_id, .. } => Some(*report_id),
            _ => None,
        }
    }

    pub(crate) fn new_report() -> Self {
        Self::Report { run: this_run().to_owned(), report_id: 0 }
    }

    pub(crate) fn report_details(report_id: u64) -> Self {
        Self::ReportDetails { run: this_run().to_owned(), report_id }
    }

    pub(crate) fn query(report_id: u64, query_id: &str, position: usize) -> Self {
        Self::Query { run: this_run().to_owned(), report_id, query_id: query_id.to_owned(), position }
    }

    pub(crate) fn prompt(report_id: u64, name: &str, position: usize) -> Self {
        Self::Prompt { run: this_run().to_owned(), report_id, name: name.to_owned(), position }
    }

    pub(crate) fn page_set(report_id: u64, page_set_id: &str, position: usize) -> Self {
        Self::PageSet { run: this_run().to_owned(), report_id, page_set_id: page_set_id.to_owned(), position }
    }

    pub(crate) fn report_image(report_id: u64, hash: &str) -> Self {
        Self::ReportImage { run: this_run().to_owned(), report_id, hash: hash.to_owned() }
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

/// A query as a change keeps it.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct QueryValue {
    pub(crate) name: String,
    pub(crate) sql_dialect: String,
    pub(crate) connection: Option<String>,
    pub(crate) sql: String,
}

impl QueryValue {
    pub(crate) fn of(query: &ReportQuery) -> Self {
        Self {
            name: query.name.clone(),
            sql_dialect: query.sql_variant.clone(),
            connection: query.connection_name.clone(),
            sql: super::reports::sql_of(query),
        }
    }

    fn query(self, query_uuid: uuid::Uuid) -> ReportQuery {
        ReportQuery {
            query_uuid,
            name: self.name,
            sql_variant: self.sql_dialect,
            query_text: self.sql.clone(),
            query_parts: QueryPart::from_query_text(self.sql),
            connection_name: self.connection,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct ReportQueryValue {
    pub(crate) query_id: String,
    #[serde(flatten)]
    pub(crate) query: QueryValue,
}

/// A whole report as the change that made it keeps it.
#[derive(Serialize, Deserialize)]
pub(crate) struct ReportValue {
    pub(crate) title: String,
    pub(crate) description: Option<String>,
    pub(crate) author: Option<String>,
    pub(crate) queries: Vec<ReportQueryValue>,
    pub(crate) prompts: Vec<ReportPrompt>,
    pub(crate) page_layout: Option<PageLayoutV1>,
}

impl ReportValue {
    fn of(report: &ReportDefinition) -> Self {
        let mut page_layout = report.page_layout.clone();
        for page in page_layout.iter_mut().flat_map(|layout| &mut layout.page_definitions) {
            page.thumbnail = Default::default();
        }
        Self {
            title: report.title.clone(),
            description: report.description.clone(),
            author: report.author.clone(),
            queries: report
                .queries_for_storage()
                .iter()
                .map(|query| ReportQueryValue { query_id: query.query_uuid.to_string(), query: QueryValue::of(query) })
                .collect(),
            prompts: report.prompts.clone(),
            page_layout,
        }
    }

    /// A report to open. It is never flagged unsafe, as it only holds queries that passed the checks.
    fn definition(self) -> Result<ReportDefinition, String> {
        let queries = self
            .queries
            .into_iter()
            .map(|value| {
                let uuid = uuid::Uuid::parse_str(&value.query_id).map_err(|_| String::from("A query has no usable id."))?;
                Ok(value.query.query(uuid))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let first = queries.first().ok_or("A report needs a query.")?;
        let mut definition = ReportDefinition {
            title: self.title,
            description: self.description,
            author: self.author,
            sql_variant: first.sql_variant.clone(),
            query_text: first.query_text.clone(),
            query_parts: first.query_parts.clone(),
            safe_mode: true,
            connection_name: first.connection_name.clone(),
            queries,
            selected_schema: None,
            layout: ReportLayout::Table,
            page_layout: self.page_layout,
            assets: Default::default(),
            attachments: Default::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: self.prompts,
        };
        split_queries(&mut definition);
        definition.sync_legacy_query_fields_from_first_query();
        Ok(definition)
    }
}

/// A page set as a change keeps it.
#[derive(Serialize, Deserialize)]
pub(crate) struct PageSetValue {
    pub(crate) page_set: PageDefinitionV1,
    pub(crate) widgets: Vec<PageObjectV1>,
}

impl PageSetValue {
    pub(crate) fn of(layout: &PageLayoutV1, page_set_id: &str) -> Option<Self> {
        let mut page_set = layout.page_definitions.iter().find(|page| page.id == page_set_id)?.clone();
        // The picture of the page is not part of it.
        page_set.thumbnail = Default::default();
        let widgets = layout.objects.iter().filter(|object| object.page_id == page_set_id).cloned().collect();
        Some(Self { page_set, widgets })
    }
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
    let value = match target {
        Target::Report { report_id: 0, .. } => None,
        Target::Report { run, report_id } => {
            let found = open_report(app, run, *report_id).ok();
            found.map(|report| serde_json::to_value(ReportValue::of(&report.report)))
        }
        Target::ReportDetails { run, report_id } => {
            let report = &open_report(app, run, *report_id)?.report;
            Some(Ok(json!({ "title": report.title, "description": report.description, "author": report.author })))
        }
        Target::Query { run, report_id, query_id, .. } => open_report(app, run, *report_id)?
            .report
            .queries_for_storage()
            .iter()
            .find(|query| query.query_uuid.to_string() == *query_id)
            .map(|query| serde_json::to_value(QueryValue::of(query))),
        Target::Prompt { run, report_id, name, .. } => open_report(app, run, *report_id)?
            .report
            .prompts
            .iter()
            .find(|prompt| prompt.variable_name == *name)
            .map(serde_json::to_value),
        Target::PageSet { run, report_id, page_set_id, .. } => open_report(app, run, *report_id)?
            .report
            .page_layout
            .as_ref()
            .and_then(|layout| PageSetValue::of(layout, page_set_id))
            .map(serde_json::to_value),
        Target::ReportImage { run, report_id, hash } => {
            open_report(app, run, *report_id)?.report.attachments.attachments.get(hash).map(serde_json::to_value)
        }
        // A recorded change may name a setting this build does not offer.
        Target::Setting { key } => super::setting_keys::find(key)
            .and_then(|setting| crate::app_settings::preference_json(&app.state().settings, setting.key))
            .map(Ok),
        Target::Template { template_id } if template_id.is_empty() => None,
        Target::Template { template_id } => app.template_file(template_id)?.map(|file| super::templates::value_of(&file)).transpose()?.map(Ok),
        Target::Job { job_id } if job_id.is_empty() => None,
        Target::Job { job_id } => app.job(job_id)?.map(|job| serde_json::to_value(job.value)),
        Target::Connection { run, connection_id, .. } => {
            if run != this_run() {
                return Err(String::from("The app has been restarted since."));
            }
            app.state()
                .connection_profiles
                .iter()
                .find(|profile| profile.id == *connection_id)
                .map(|profile| serde_json::to_value(super::connections::ConnectionValue::of(profile.clone())))
        }
    };
    value.transpose().map_err(|_| String::from("The value cannot be recorded."))
}

fn parsed<T: serde::de::DeserializeOwned>(value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|_| String::from("The recorded value cannot be read."))
}

/// Splits the SQL of every query again, as which `??name??` is a prompt depends on the prompts there are.
fn split_queries(report: &mut ReportDefinition) {
    let names: Vec<String> = report.prompts.iter().map(|prompt| prompt.variable_name.clone()).collect();
    for query in &mut report.queries {
        let sql = super::reports::sql_of(query);
        query.query_parts = crate::ui::query_parts_from_rendered_text(&sql, &names);
        query.query_text = sql;
    }
}

/// Brings what follows from the queries and prompts up to date.
fn settle(report: &mut OpenReportState) {
    split_queries(&mut report.report);
    report.report.sync_legacy_query_fields_from_first_query();
    report.sync_query_states_to_report();
    report.prompt_validation = validate_report_prompts(&report.report).prompts;
    let names: Vec<&str> = report.report.prompts.iter().map(|prompt| prompt.variable_name.as_str()).collect();
    report.prompt_values.retain(|name, _| names.contains(&name.as_str()));
    report.mark_model_dirty();
}

fn write_query(report: &mut OpenReportState, query_id: &str, position: usize, value: Option<&QueryValue>) -> Result<(), String> {
    if report.active_execution_token.is_some() {
        return Err(String::from("The report is loading data. Try again when it has finished."));
    }
    // A report from an old file has its one query beside the list.
    if report.report.queries.is_empty() {
        report.report.queries = report.report.queries_for_storage();
    }
    let found = report.report.queries.iter().position(|query| query.query_uuid.to_string() == query_id);
    match (found, value) {
        (Some(index), None) => {
            if report.report.queries.len() == 1 {
                return Err(String::from("A report needs at least one query."));
            }
            report.report.queries.remove(index);
            if index < report.query_states.len() {
                report.query_states.remove(index);
            }
        }
        (found, Some(value)) => {
            let uuid = uuid::Uuid::parse_str(query_id).map_err(|_| String::from("The query has no usable id."))?;
            let query = value.clone().query(uuid);
            match found {
                Some(index) => report.report.queries[index] = query,
                None => {
                    let index = position.min(report.report.queries.len());
                    report.report.queries.insert(index, query);
                    // Results belong to their query, so they move along with it.
                    report.sync_query_states_to_report();
                    if let Some(after) = report.query_states.get_mut(index..) {
                        after.rotate_right(1);
                    }
                }
            }
        }
        (None, None) => {}
    }
    settle(report);
    Ok(())
}

fn write_prompt(report: &mut OpenReportState, name: &str, position: usize, value: Option<ReportPrompt>) -> Result<(), String> {
    if report.report.queries.is_empty() {
        report.report.queries = report.report.queries_for_storage();
    }
    let found = report.report.prompts.iter().position(|prompt| prompt.variable_name == name);
    match (found, value) {
        (Some(index), Some(prompt)) => report.report.prompts[index] = prompt,
        (None, Some(prompt)) => {
            let index = position.min(report.report.prompts.len());
            report.report.prompts.insert(index, prompt);
        }
        (Some(index), None) => {
            if report.report.queries.iter().any(|query| super::reports::sql_of(query).contains(&format!("??{name}??"))) {
                return Err(format!("A query still uses the prompt {name}."));
            }
            report.report.prompts.remove(index);
        }
        (None, None) => {}
    }
    settle(report);
    Ok(())
}

fn write_page_set(report: &mut OpenReportState, page_set_id: &str, position: usize, value: Option<PageSetValue>) {
    let layout = report.report.page_layout.get_or_insert_with(|| PageLayoutV1 {
        page_definitions: Vec::new(),
        objects: Vec::new(),
        ..PageLayoutV1::default()
    });
    let found = layout.page_definitions.iter().position(|page| page.id == page_set_id);
    layout.objects.retain(|object| object.page_id != page_set_id);
    match (found, value) {
        (found, Some(value)) => {
            let mut page_set = value.page_set;
            match found {
                Some(index) => {
                    page_set.thumbnail = layout.page_definitions[index].thumbnail.clone();
                    layout.page_definitions[index] = page_set;
                }
                None => layout.page_definitions.insert(position.min(layout.page_definitions.len()), page_set),
            }
            layout.objects.extend(value.widgets);
        }
        (Some(index), None) => {
            layout.page_definitions.remove(index);
        }
        (None, None) => {}
    }
    if layout.page_definitions.is_empty() && layout.objects.is_empty() {
        report.report.page_layout = None;
    }
    report.mark_model_dirty();
}

/// Writes a value, and returns the target as it is then known.
fn write(app: &mut dyn AppAccess, target: Target, value: Option<&Value>) -> Result<Target, String> {
    match &target {
        Target::Report { report_id: 0, .. } => {
            let value: ReportValue = parsed(value.ok_or("There is no report to open.")?)?;
            let report_id = app.add_report(value.definition()?)?;
            return Ok(Target::Report { run: this_run().to_owned(), report_id });
        }
        Target::Report { run, report_id } => {
            if value.is_some() {
                return Err(String::from("A report that was closed cannot be opened again from here."));
            }
            open_report(app, run, *report_id)?;
            app.discard_report(*report_id)?;
        }
        Target::ReportDetails { run, report_id } => {
            open_report(app, run, *report_id)?;
            let details: Details = parsed(value.ok_or("The details of a report cannot be removed.")?)?;
            app.edit_report(*report_id, &mut |report| {
                report.report.title.clone_from(&details.title);
                report.report.description.clone_from(&details.description);
                report.report.author.clone_from(&details.author);
                report.mark_model_dirty();
            })?;
        }
        Target::Query { run, report_id, query_id, position } => {
            open_report(app, run, *report_id)?;
            let value: Option<QueryValue> = value.map(parsed).transpose()?;
            let mut result = Ok(());
            app.edit_report(*report_id, &mut |report| result = write_query(report, query_id, *position, value.as_ref()))?;
            result?;
        }
        Target::Prompt { run, report_id, name, position } => {
            open_report(app, run, *report_id)?;
            let mut value: Option<ReportPrompt> = value.map(parsed).transpose()?;
            let mut result = Ok(());
            app.edit_report(*report_id, &mut |report| result = write_prompt(report, name, *position, value.take()))?;
            result?;
        }
        Target::PageSet { run, report_id, page_set_id, position } => {
            open_report(app, run, *report_id)?;
            let mut value: Option<PageSetValue> = value.map(parsed).transpose()?;
            app.edit_report(*report_id, &mut |report| write_page_set(report, page_set_id, *position, value.take()))?;
        }
        Target::ReportImage { run, report_id, hash } => {
            open_report(app, run, *report_id)?;
            let value: Option<crate::state::ReportAttachmentV1> = value.map(parsed).transpose()?;
            app.edit_report(*report_id, &mut |report| {
                match &value {
                    Some(attachment) => {
                        // The time a picture was added is taken when it is written, not when the change is planned: a
                        // plan is checked again just before approval, and a clock reading there would never match.
                        let mut attachment = attachment.clone();
                        attachment.added_ms.get_or_insert_with(crate::assistant::service::now_millis);
                        report.report.attachments.attachments.insert(hash.clone(), attachment);
                    }
                    None => {
                        report.report.attachments.attachments.remove(hash);
                    }
                }
                report.mark_model_dirty();
            })?;
        }
        Target::Setting { key } => {
            super::setting_keys::find(key).ok_or("There is no such setting.")?;
            app.set_setting(key, value.ok_or("A setting cannot be removed.")?)?;
        }
        Target::Template { template_id } => {
            let template_id = super::templates::write(app, template_id, value)?;
            return Ok(Target::Template { template_id });
        }
        Target::Job { job_id } => {
            let job_id = super::jobs::write(app, job_id, value)?;
            return Ok(Target::Job { job_id });
        }
        Target::Connection { run, connection_id, position } => {
            if run != this_run() {
                return Err(String::from("The app has been restarted since."));
            }
            super::connections::write(app, *connection_id, *position, value.map(parsed).transpose()?)?;
        }
    }
    Ok(target)
}

/// Gives a target a new value and records the change.
pub(crate) fn apply(app: &mut dyn AppAccess, target: Target, label: String, after: Option<Value>) -> Result<Change, String> {
    let before = read(app, &target)?;
    let target = write(app, target, after.as_ref())?;
    // What is there now, which is what must still be there for the change to be taken back.
    let after = read(app, &target)?;
    Ok(Change { target, label, before, after })
}

/// Takes a change back, unless the target has been changed again since.
pub(crate) fn revert(app: &mut dyn AppAccess, change: &Change) -> Result<(), String> {
    let now = read(app, &change.target)?;
    if now != change.after {
        return Err(match now {
            None => String::from("It is no longer there."),
            Some(_) => String::from("It has been changed again since, so it was left as it is."),
        });
    }
    write(app, change.target.clone(), change.before.as_ref()).map(drop)
}
