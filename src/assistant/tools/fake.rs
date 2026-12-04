//! An app with whatever a test puts in it.

use serde_json::{Value, json};

use super::{AppAccess, JobFacts, Link, Pending, TemplateFacts};
use crate::state::{AppState, ConnectionProfile, OpenReportState, ReportDefinition};

#[derive(Default)]
pub(crate) struct FakeApp {
    pub(crate) state: AppState,
    pub(crate) view: (&'static str, Option<String>),
    pub(crate) templates: Vec<TemplateFacts>,
    pub(crate) followed: Vec<Link>,
    pub(crate) saved: Vec<u64>,
    pub(crate) ran: Vec<u64>,
    pub(crate) exported: Vec<u64>,
    pub(crate) jobs_on_connections: Vec<String>,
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

    fn export_report(&mut self, id: u64) -> Result<(), String> {
        self.exported.push(id);
        Ok(())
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

    fn jobs_using_connection(&self, _: &str) -> Result<Vec<String>, String> {
        Ok(self.jobs_on_connections.clone())
    }

    fn templates(&self) -> Vec<TemplateFacts> {
        self.templates.clone()
    }

    fn template(&self, id: &str) -> Result<Value, String> {
        Ok(json!({ "template_id": id }))
    }

    fn jobs(&self) -> Pending<Result<Vec<JobFacts>, String>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn follow(&mut self, link: Link) {
        self.followed.push(link);
    }
}
