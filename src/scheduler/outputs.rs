//! Versioned output routing. Scheduler definitions retain module-owned JSON without interpreting it.

pub(crate) mod file;

use serde::{Deserialize, Serialize};

/// Stable output identity and opaque settings; unknown types round-trip without losing data.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct OutputDefinition {
    #[serde(rename = "type")]
    pub(crate) kind: String,
    pub(crate) version: u32,
    #[serde(default)]
    pub(crate) options: serde_json::Value,
}

impl OutputDefinition {
    /// Delegates report-dependent preparation before any report query is dispatched.
    pub(crate) fn prepare(
        &self,
        report: &crate::state::ReportDefinition,
        scheduled_at: i64,
    ) -> Result<String, String> {
        self.file_options()?.prepare(report, scheduled_at)
    }

    /// Dispatches the opaque settings to their owning exporter after query execution.
    pub(crate) fn execute(
        &self,
        filename: &str,
        report: &crate::state::ReportDefinition,
        profiles: &[crate::state::ConnectionProfile],
        results: &[Option<std::sync::Arc<crate::state::QueryResult>>],
        snapshot_path: &std::path::Path,
        control: &crate::scheduler::runner::RunControl,
    ) -> Result<Vec<std::path::PathBuf>, String> {
        file::execute(
            &self.file_options()?,
            filename,
            report,
            profiles,
            results,
            snapshot_path,
            control,
        )
    }
    /// Dispatches validation to the output implementation, including version checks and defaults.
    pub(crate) fn validate(&self) -> Result<(), String> {
        self.file_options()?.validate()
    }

    /// Resolves file options only inside the file output implementation and its panel.
    pub(crate) fn file_options(&self) -> Result<file::FileOptions, String> {
        if self.kind != "file" {
            return Err(format!("Unsupported scheduled output type: {}", self.kind));
        }
        if self.version != 1 {
            return Err(format!(
                "Unsupported file output settings version: {}",
                self.version
            ));
        }
        serde_json::from_value(self.options.clone())
            .map_err(|error| format!("Invalid file output settings: {error}"))
    }

    /// Records values returned by the file panel in the same envelope consumed at runtime.
    pub(crate) fn file(options: file::FileOptions) -> Self {
        Self {
            kind: "file".into(),
            version: 1,
            options: serde_json::to_value(options).expect("File options are JSON serializable"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Existing branch schedules remain editable; successful saves adopt the new envelope.
    #[test]
    fn earlier_flat_file_settings_load_and_save_as_an_envelope() {
        let old = serde_json::json!({"version":1,"schedule":{"kind":"once","at":1700000000},"missed":"skip","catch_up_selection":null,"prompts":{},"folder":std::env::temp_dir(),"filename":"existing.csv","collision":"numbered_suffix","export":{"format":"csv","query_index":0,"delimiter":44,"include_headers":true}});
        let configuration: crate::scheduler::configuration::JobConfiguration =
            serde_json::from_value(old).unwrap();
        configuration.validate().unwrap();
        assert!(configuration.schema.is_none(),"Earlier settings must inherit the report schema");
        assert!(configuration.output.file_options().unwrap().raw_values,"Existing schedules must retain their previous raw export behavior");
        let saved = serde_json::to_value(configuration).unwrap();
        assert_eq!(saved["output"]["type"], "file");
        assert_eq!(saved["output"]["options"]["filename"], "existing.csv");
        assert!(
            saved.get("folder").is_none(),
            "The generic schedule must not serialize file-owned fields at its top level"
        );
    }
    /// Unknown output data must remain readable and round-trip without being reinterpreted as File.
    #[test]
    fn unknown_output_roundtrips_but_cannot_execute() {
        let json = serde_json::json!({"type":"future-email","version":7,"options":{"recipients":["example@example.invalid"],"nested":{"keep":true}}});
        let output: OutputDefinition = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(
            serde_json::to_value(&output).unwrap(),
            json,
            "Unsupported output options must be preserved for a future implementation"
        );
        assert!(
            output
                .validate()
                .unwrap_err()
                .contains("Unsupported scheduled output type")
        );
    }
    /// Parsing/defaults and runtime checks belong to File, even for settings that bypass the UI.
    #[test]
    fn file_module_applies_defaults_and_rejects_invalid_options() {
        let mut output = OutputDefinition {
            kind: "file".into(),
            version: 1,
            options: serde_json::json!({"folder":std::env::temp_dir()}),
        };
        output.validate().unwrap();
        assert!(matches!(
            output.file_options().unwrap().export,
            file::ScheduledExport::Xlsx
        ));
        output.version = 99;
        assert!(output.validate().unwrap_err().contains("version"));
        output.version = 1;
        output.options = serde_json::json!({"folder":"relative","filename":"report.xlsx"});
        assert!(output.validate().is_err());
        output.options =
            serde_json::json!({"folder":std::env::temp_dir(),"filename":"../../outside.csv"});
        assert!(output.validate().is_err());
        output.options = serde_json::json!({"folder":std::env::temp_dir(),"export":{"format":"csv","query_index":0,"delimiter":10,"include_headers":true}});
        assert!(output.validate().is_err());
        output.options = serde_json::json!({"folder":45});
        assert!(
            output
                .validate()
                .unwrap_err()
                .contains("Invalid file output settings")
        );
    }
}
