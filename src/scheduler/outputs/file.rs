//! File-output-owned options, validation, and export execution.
use crate::scheduler::output::CollisionPolicy;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Reads this branch's earlier flat file settings; new saves always use the output envelope.
pub(crate) fn read_earlier_options(
    options: serde_json::Map<String, serde_json::Value>,
) -> Result<super::OutputDefinition, String> {
    let options: FileOptions = serde_json::from_value(serde_json::Value::Object(options))
        .map_err(|error| format!("Invalid earlier file output settings: {error}"))?;
    Ok(super::OutputDefinition::file(options))
}

/// Export settings refer to stable query/page-set identities in the frozen report.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "format", rename_all = "snake_case")]
pub(crate) enum ScheduledExport {
    Csv {
        query_index: usize,
        delimiter: u8,
        include_headers: bool,
    },
    Xlsx,
    Pdf {
        page_set_id: Option<String>,
        #[serde(default)]
        page_set_ids: Option<Vec<String>>,
    },
}

/// Settings owned by file output; the scheduler stores their serialized representation.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct FileOptions {
    pub(crate) folder: PathBuf,
    #[serde(default = "default_filename")]
    pub(crate) filename: String,
    #[serde(default = "default_collision")]
    pub(crate) collision: CollisionPolicy,
    #[serde(default = "default_export")]
    pub(crate) export: ScheduledExport,
    /// Earlier schedules exported raw values; new panels explicitly choose formatted output.
    #[serde(default = "legacy_raw_values")]
    pub(crate) raw_values: bool,
}
/// Preserves the output of previously saved schedules that predate formatting support.
fn legacy_raw_values() -> bool {
    true
}
/// A useful filename when older/minimal file options omit the optional field.
fn default_filename() -> String {
    "report-${date}-${time}.xlsx".into()
}
/// Avoids overwriting files unless the user explicitly requests it.
fn default_collision() -> CollisionPolicy {
    CollisionPolicy::NumberedSuffix
}
/// Workbook output includes all report queries by default.
fn default_export() -> ScheduledExport {
    ScheduledExport::Xlsx
}
impl FileOptions {
    /// Validates report-dependent choices and resolves the file name before database dispatch.
    pub(crate) fn prepare(
        &self,
        report: &crate::state::ReportDefinition,
        scheduled_at: i64,
    ) -> Result<String, String> {
        self.validate()?;
        if !self.folder.is_dir() {
            return Err("The export folder no longer exists or is inaccessible.".into());
        }
        let filename = crate::scheduler::output::expand_filename(
            &self.filename,
            &crate::scheduler::output::FilenameContext {
                scheduled_at,
                schema: report.selected_schema.as_deref(),
            },
        )?;
        match &self.export {
            ScheduledExport::Csv { query_index, .. } if *query_index >= report.queries.len() => {
                return Err(
                    "The selected export query no longer exists. Set Run Options again.".into(),
                );
            }
            ScheduledExport::Pdf { page_set_id, page_set_ids } => {
                let layout = report
                    .page_layout
                    .as_ref()
                    .ok_or("This report has no page layout for PDF export.")?;
                if page_set_ids.as_ref().is_some_and(|ids| ids.is_empty() || ids.iter().any(|id| !layout.page_definitions.iter().any(|page| &page.id == id))) || page_set_id
                    .as_ref()
                    .is_some_and(|id| !layout.page_definitions.iter().any(|page| &page.id == id))
                {
                    return Err(
                        "The selected page set no longer exists. Choose export options again."
                            .into(),
                    );
                }
            }
            _ => (),
        }
        Ok(filename)
    }
    /// Validates untrusted persisted settings before dispatch, independently of the panel.
    pub(crate) fn validate(&self) -> Result<(), String> {
        if !self.folder.is_absolute() {
            return Err("Select an absolute export folder.".into());
        }
        crate::scheduler::output::expand_filename(
            &self.filename,
            &crate::scheduler::output::FilenameContext {
                scheduled_at: 1_700_000_000,
                schema: Some("schema"),
            },
        )?;
        if let ScheduledExport::Csv { delimiter, .. } = self.export {
            if matches!(delimiter, 0 | b'\r' | b'\n' | b'"') {
                return Err("Invalid CSV delimiter.".into());
            }
        }
        Ok(())
    }
}

/// Exports resolved results through the file module's own validated settings.
pub(crate) fn execute(
    options: &FileOptions,
    filename: &str,
    report: &crate::state::ReportDefinition,
    profiles: &[crate::state::ConnectionProfile],
    results: &[Option<std::sync::Arc<crate::state::QueryResult>>],
    snapshot_path: &std::path::Path,
    control: &crate::scheduler::runner::RunControl,
) -> Result<Vec<PathBuf>, String> {
    use std::collections::HashMap;
    // Read current preferences for each export rather than freezing application
    // formatting into the retained report or keeping a stale settings copy.
    let formats = crate::app_settings::PreferenceStore::open()?
        .settings()
        .formats
        .clone();
    let output = crate::scheduler::output::publish_export(
        &options.folder,
        filename,
        options.collision,
        |path| {
            if control.is_cancelled() {
                return Err("Run cancelled.".into());
            }
            match &options.export {
                ScheduledExport::Csv {
                    query_index,
                    delimiter,
                    include_headers,
                } => {
                    let result = results
                        .get(*query_index)
                        .and_then(|result| result.as_deref())
                        .ok_or("Missing CSV query result")?;
                    crate::export::csv::export_query_result_to_csv(
                        path,
                        result,
                        &crate::export::CsvExportOptions {
                            delimiter: *delimiter,
                            include_headers: *include_headers,
                            quote_style: crate::export::csv::CsvQuoteStyle::Necessary,
                            raw_values: options.raw_values,
                        },
                        &formats,
                    )?;
                }
                ScheduledExport::Xlsx => {
                    let worksheets = report
                        .queries
                        .iter()
                        .enumerate()
                        .map(|(index, query)| {
                            Ok(crate::export::xlsx::XlsxWorksheetExport {
                                name: query.name.clone(),
                                query_result: results[index]
                                    .as_deref()
                                    .ok_or("Missing worksheet result")?,
                            })
                        })
                        .collect::<Result<Vec<_>, String>>()?;
                    let values = if options.raw_values {
                        crate::export::ExportValues::Raw
                    } else {
                        crate::export::ExportValues::Formatted(&formats)
                    };
                    crate::export::xlsx::export_query_results_to_xlsx(path, &worksheets, values)?;
                }
                ScheduledExport::Pdf { page_set_id, page_set_ids } => {
                    let mut state = crate::state::AppState::default();
                    state.settings.formats = formats.clone();
                    state.replace_connection_profiles(profiles.to_vec());
                    let mut open = crate::state::OpenReportState::new(
                        0,
                        report.clone(),
                        report.connection_name.clone(),
                        report.selected_schema.clone(),
                        Some(snapshot_path.to_path_buf()),
                        false,
                        HashMap::new(),
                    );
                    for (index, result) in results.iter().enumerate() {
                        open.query_states[index].current_result = result.clone();
                    }
                    let plan =
                        crate::ui::workspace::page_layout::renderer::output::plan_for_report(
                            &state, &open,
                        )
                        .ok_or("Unable to build the PDF render plan")?;
                    let selected = page_set_ids.clone().or_else(|| page_set_id.clone().map(|id| vec![id]));
                    let pages = selected.as_ref().map(|ids| {
                        plan.pages
                            .iter()
                            .enumerate()
                            .filter_map(|(index, page)| ids.contains(&page.page_id).then_some(index))
                            .collect::<Vec<_>>()
                    });
                    let bytes = crate::ui::workspace::page_layout::renderer::pdf_parallel::render_plan_pages_to_pdf_parallel(&plan, pages.as_deref(), &crate::export::progress::ProgressSink::none()).map_err(|e| format!("{e:?}"))?;
                    std::fs::write(path, bytes).map_err(|e| e.to_string())?;
                }
            }
            if control.is_cancelled() {
                return Err("Run cancelled.".into());
            }
            Ok(())
        },
    )?;
    Ok(output.into_iter().collect())
}
