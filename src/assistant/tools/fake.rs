//! An app with whatever a test puts in it.

use serde_json::{Value, json};

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use super::stored::{SavedTemplate, Stored};
use super::{AppAccess, JobFacts, JobRecord, JobValue, Link, Pending, TemplateFacts};
use crate::assistant::service::queue::Asked;
use crate::state::template::AktFileV1;
use crate::state::default_page_report::build_default_page_layout_for_queries;
use crate::state::{AppState, ConnectionProfile, OpenReportState, QueryPart, ReportAssetsV1, ReportAttachmentsV1, ReportDefinition, ReportLayout, ReportPrompt, ReportQuery};

pub(crate) fn query(name: &str, sql: &str) -> ReportQuery {
    ReportQuery {
        query_uuid: ReportQuery::new_uuid(),
        name: name.to_owned(),
        sql_variant: "Generic SQL".to_owned(),
        query_text: sql.to_owned(),
        query_parts: QueryPart::from_query_text(sql.to_owned()),
        connection_name: Some("Warehouse".to_owned()),
    }
}

pub(crate) fn report(title: &str, queries: Vec<ReportQuery>) -> ReportDefinition {
    let names: Vec<String> = queries.iter().map(|query| query.name.clone()).collect();
    let ids: Vec<uuid::Uuid> = queries.iter().map(|query| query.query_uuid).collect();
    ReportDefinition {
        title: title.to_owned(),
        description: None,
        author: None,
        sql_variant: queries[0].sql_variant.clone(),
        query_text: queries[0].query_text.clone(),
        query_parts: queries[0].query_parts.clone(),
        safe_mode: true,
        connection_name: queries[0].connection_name.clone(),
        selected_schema: None,
        layout: ReportLayout::Page,
        page_layout: Some(build_default_page_layout_for_queries(&names, &ids)),
        assets: ReportAssetsV1::default(),
        attachments: ReportAttachmentsV1::default(),
        zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
        prompts: Vec::<ReportPrompt>::new(),
        queries,
    }
}

/// Templates and jobs that are kept in memory.
#[derive(Default)]
pub(crate) struct Kept {
    pub(crate) jobs_on_connections: Vec<String>,
    pub(crate) saved_jobs: BTreeMap<String, JobValue>,
    /// The kept copy of the report of every job.
    pub(crate) job_report: Option<ReportDefinition>,
    pub(crate) queued: Vec<String>,
    pub(crate) files: BTreeMap<String, AktFileV1>,
    /// Makes everything that is asked fail, as a database that cannot be used does.
    pub(crate) broken: bool,
}

#[derive(Default)]
pub(crate) struct FakeStored(Mutex<Kept>);

impl FakeStored {
    pub(crate) fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap()
    }

    fn answer<T: Send + 'static>(&self, work: impl FnOnce(&mut Kept) -> Result<T, String>) -> Asked<T> {
        let mut kept = self.kept();
        let result = if kept.broken { Err(String::from("the database is broken")) } else { work(&mut kept) };
        Box::pin(async { result })
    }
}

fn id_or_new(id: &str, first: char, count: usize) -> String {
    if id.is_empty() { format!("{first}{}", count + 1) } else { id.to_owned() }
}

impl Stored for FakeStored {
    fn templates(&self) -> Asked<Vec<TemplateFacts>> {
        self.answer(|kept| {
            let facts = |(id, file): (&String, &AktFileV1)| TemplateFacts { id: id.clone(), title: file.template.title.clone(), description: String::new(), page_size: String::new(), open_in_editor: false };
            Ok(kept.files.iter().map(facts).collect())
        })
    }

    fn template(&self, id: &str) -> Asked<Option<SavedTemplate>> {
        self.answer(|kept| Ok(kept.files.get(id).map(|file| SavedTemplate { file: file.clone(), revision: 1 })))
    }

    fn write_template(&self, id: &str, _: Option<i64>, file: Option<AktFileV1>) -> Asked<String> {
        self.answer(|kept| {
            let id = id_or_new(id, 't', kept.files.len());
            match file {
                Some(file) => drop(kept.files.insert(id.clone(), file)),
                None => drop(kept.files.remove(&id)),
            }
            Ok(id)
        })
    }

    fn jobs(&self) -> Asked<Vec<JobFacts>> {
        self.answer(|_| Ok(Vec::new()))
    }

    fn job(&self, id: &str) -> Asked<Option<JobRecord>> {
        self.answer(|kept| Ok(kept.saved_jobs.get(id).map(|value| JobRecord { value: value.clone(), last_status: None, last_result: Some("wrote /home/sam/out/report.csv".into()) })))
    }

    fn job_report(&self, _: &str) -> Asked<ReportDefinition> {
        self.answer(|kept| kept.job_report.clone().ok_or_else(|| String::from("no report")))
    }

    fn jobs_using_connection(&self, _: &str) -> Asked<Vec<String>> {
        self.answer(|kept| Ok(kept.jobs_on_connections.clone()))
    }

    fn write_job(&self, id: &str, _: Option<JobValue>, value: Option<JobValue>) -> Asked<String> {
        self.answer(|kept| {
            let id = id_or_new(id, 'j', kept.saved_jobs.len());
            match value {
                Some(mut value) => {
                    if value.snapshot_id.is_empty() {
                        value.snapshot_id = "copy".into();
                    }
                    kept.saved_jobs.insert(id.clone(), value);
                }
                None => drop(kept.saved_jobs.remove(&id)),
            }
            Ok(id)
        })
    }

    fn run_job(&self, id: &str) -> Asked<()> {
        self.answer(|kept| {
            kept.queued.push(id.to_owned());
            Ok(())
        })
    }
}

#[derive(Default)]
pub(crate) struct FakeApp {
    pub(crate) state: AppState,
    pub(crate) view: (&'static str, Option<String>),
    /// The templates open in the editor, by id and title.
    pub(crate) open_templates: Vec<(String, String)>,
    /// How many times the windows were told that the templates changed.
    pub(crate) templates_shown: usize,
    pub(crate) followed: Vec<Link>,
    pub(crate) saved: Vec<u64>,
    pub(crate) ran: Vec<u64>,
    /// How many times the runs the assistant started were cancelled.
    pub(crate) runs_cancelled: usize,
    pub(crate) exported: Vec<u64>,
    pub(crate) stored: Arc<FakeStored>,
    pub(crate) chat_images: std::collections::BTreeMap<String, (crate::assistant::chat_images::ChatImage, Vec<u8>)>,
}

impl FakeApp {
    pub(crate) fn open(&mut self, id: u64, definition: ReportDefinition, file: Option<&str>) {
        self.state.loaded_reports.push(OpenReportState::new(id, definition, None, None, file.map(Into::into), false, Default::default()));
        self.state.active_report_id = Some(id);
    }
}

impl AppAccess for FakeApp {
    fn state(&self) -> &AppState {
        &self.state
    }

    fn page_view(&self, _: u64) -> (&'static str, Option<String>) {
        self.view.clone()
    }

    fn edit_report(&mut self, id: u64, edit: &mut dyn FnMut(&mut OpenReportState)) -> Result<(), String> {
        let report = self.state.loaded_reports.iter_mut().find(|report| report.id == id).ok_or("not open")?;
        edit(report);
        Ok(())
    }

    fn add_report(&mut self, definition: ReportDefinition) -> Result<u64, String> {
        let id = self.state.loaded_reports.iter().map(|report| report.id).max().unwrap_or(0) + 1;
        self.open(id, definition, None);
        Ok(id)
    }

    fn discard_report(&mut self, id: u64) -> Result<(), String> {
        self.state.loaded_reports.retain(|report| report.id != id);
        Ok(())
    }

    fn save_report(&mut self, id: u64) -> Result<(), String> {
        self.saved.push(id);
        Ok(())
    }

    fn run_report(&mut self, id: u64) -> Pending<Result<Value, String>> {
        self.ran.push(id);
        Box::pin(async { Ok(json!({ "succeeded": true })) })
    }

    fn cancel_assistant_runs(&mut self) {
        self.runs_cancelled += 1;
    }

    fn assistant_run_ended(&mut self, _: u64) {}

    fn export_report(&mut self, id: u64) -> Result<(), String> {
        self.exported.push(id);
        Ok(())
    }

    fn chat_image(&self, id: &str) -> Result<(crate::assistant::chat_images::ChatImage, Vec<u8>), String> {
        self.chat_images.get(id).cloned().ok_or_else(|| String::from("There is no such image in this conversation."))
    }

    fn set_setting(&mut self, key: &str, value: &Value) -> Result<(), String> {
        self.state.settings = crate::app_settings::with_preference_json(&self.state.settings, key, value)?.0;
        Ok(())
    }

    fn set_connections(&mut self, connections: Vec<ConnectionProfile>) -> Result<(), String> {
        self.state.connection_profiles = connections;
        Ok(())
    }

    fn odbc_drivers(&self) -> Vec<String> {
        vec![String::from("PostgreSQL Unicode")]
    }

    fn open_templates(&self) -> Vec<(String, String)> {
        self.open_templates.clone()
    }

    fn templates_changed(&mut self) {
        self.templates_shown += 1;
    }

    fn follow(&mut self, link: Link) {
        self.followed.push(link);
    }
}
