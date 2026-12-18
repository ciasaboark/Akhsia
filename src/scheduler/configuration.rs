//! Versioned job configuration, kept separate from connection credentials and run results.

use super::recurrence::ScheduleRule;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Avoids publishing repeated catch-up filenames unless explicitly disabled.
fn default_avoid_collisions() -> bool {
    true
}

#[cfg(test)]
mod collision_tests {
    /// Catch-up must retain the newest filename, not repeatedly publish the same destination.
    #[test]
    fn newest_unique_file_outputs_and_output_type_boundary() {
        let mut configuration = super::test_configuration(std::env::temp_dir());
        configuration.avoid_output_collisions = true;
        let occurrences = vec![1700000000, 1700000060, 1700000120];
        assert_eq!(
            configuration.unique_catch_up_outputs(occurrences.clone(), None),
            vec![1700000120]
        );
        // Date/time tokens can distinguish occurrences even with collision
        // avoidance enabled. The scheduler must retain all unique filenames.
        let mut file = configuration.output.file_options().unwrap();
        file.filename = "report-${hour}-${minute}.csv".into();
        configuration.output = crate::scheduler::outputs::OutputDefinition::file(file.clone());
        assert_eq!(
            configuration.unique_catch_up_outputs(occurrences.clone(), None),
            occurrences
        );
        file.filename = "${schema}.csv".into();
        configuration.output = crate::scheduler::outputs::OutputDefinition::file(file);
        assert_eq!(
            configuration.unique_catch_up_outputs(occurrences.clone(), Some("sales")),
            vec![1700000120]
        );
        // An unresolved token must produce a visible run failure later, rather
        // than causing reconciliation to silently remove the occurrences.
        assert_eq!(
            configuration.unique_catch_up_outputs(occurrences.clone(), None),
            occurrences
        );
        configuration.avoid_output_collisions = false;
        assert_eq!(
            configuration.unique_catch_up_outputs(occurrences.clone(), Some("sales")),
            occurrences
        );
        configuration.avoid_output_collisions = true;
        configuration.output.kind = "future-output".into();
        assert_eq!(
            configuration.unique_catch_up_outputs(occurrences.clone(), Some("sales")),
            occurrences
        );
    }

    /// Older serialized jobs adopt the checked-by-default collision option without a migration.
    #[test]
    fn missing_collision_option_defaults_on_and_backlog_choice_is_optional() {
        let configuration = super::test_configuration(std::env::temp_dir());
        let mut json = serde_json::to_value(configuration).unwrap();
        json.as_object_mut()
            .unwrap()
            .remove("avoid_output_collisions");
        json.as_object_mut().unwrap().remove("catch_up_selection");
        let restored: super::JobConfiguration = serde_json::from_value(json).unwrap();
        assert!(restored.avoid_output_collisions);
        restored.validate().unwrap();
    }
}

/// Policy applied only to occurrences missed since the current enabled/run boundary.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MissedRunPolicy {
    Skip,
    Latest,
    All,
}

/// Explicit selection when a backlog exceeds the hard-coded fifty-run limit.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CatchUpSelection {
    Newest,
    Oldest,
}

/// User-specified prompt rule; automatic values are resolved and audited per occurrence.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub(crate) enum PromptRule {
    Fixed(String),
    Automatic,
}

pub(crate) use super::outputs::file::ScheduledExport;

/// Everything needed to configure one job, excluding managed connection/authentication data.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(try_from = "StoredJobConfiguration")]
pub(crate) struct JobConfiguration {
    pub(crate) version: u32,
    pub(crate) schedule: ScheduleRule,
    pub(crate) missed: MissedRunPolicy,
    pub(crate) catch_up_selection: Option<CatchUpSelection>,
    /// File catch-up runs retain only the newest occurrence for each resolved filename.
    pub(crate) avoid_output_collisions: bool,
    pub(crate) prompts: BTreeMap<String, PromptRule>,
    /// None preserves the frozen report's selected schema; an override is checked at each run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) schema: Option<String>,
    /// Retains the chosen friendly editor when several controls produce equivalent cron.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) frequency_hint: Option<String>,
    pub(crate) output: super::outputs::OutputDefinition,
}

/// Reads earlier branch drafts without rewriting them until the user saves successfully.
#[derive(Deserialize)]
struct StoredJobConfiguration {
    version: u32,
    schedule: ScheduleRule,
    missed: MissedRunPolicy,
    catch_up_selection: Option<CatchUpSelection>,
    #[serde(default = "default_avoid_collisions")]
    avoid_output_collisions: bool,
    prompts: BTreeMap<String, PromptRule>,
    #[serde(default)]
    schema: Option<String>,
    #[serde(default)]
    frequency_hint: Option<String>,
    output: Option<super::outputs::OutputDefinition>,
    #[serde(flatten)]
    earlier_options: serde_json::Map<String, serde_json::Value>,
}

impl TryFrom<StoredJobConfiguration> for JobConfiguration {
    type Error = String;
    /// Delegates interpretation of the old file-only fields to their output module.
    fn try_from(value: StoredJobConfiguration) -> Result<Self, Self::Error> {
        let output = match value.output {
            Some(output) => output,
            None => super::outputs::file::read_earlier_options(value.earlier_options)?,
        };
        Ok(Self {
            version: value.version,
            schedule: value.schedule,
            missed: value.missed,
            catch_up_selection: value.catch_up_selection,
            avoid_output_collisions: value.avoid_output_collisions,
            prompts: value.prompts,
            schema: value.schema,
            frequency_hint: value.frequency_hint,
            output,
        })
    }
}

impl JobConfiguration {
    /// Deduplicates file destinations newest-first, leaving other output types untouched.
    pub(crate) fn unique_catch_up_outputs(
        &self,
        occurrences: Vec<i64>,
        schema: Option<&str>,
    ) -> Vec<i64> {
        if !self.avoid_output_collisions || self.output.kind != "file" {
            return occurrences;
        }
        let Ok(file) = self.output.file_options() else {
            return occurrences;
        };
        let mut seen = std::collections::HashSet::new();
        let mut result = Vec::new();
        for at in occurrences.into_iter().rev() {
            let key = super::output::expand_filename(
                &file.filename,
                &super::output::FilenameContext {
                    scheduled_at: at,
                    schema,
                },
            );
            // Invalid output must still reach execution and produce an audited
            // failure; filename errors must not silently discard scheduled work.
            if key.is_err() || seen.insert(key.unwrap()) {
                result.push(at);
            }
        }
        result.reverse();
        result
    }
    /// Validates persisted options even when they did not originate in the editor.
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("Unsupported scheduled job configuration version.".into());
        }
        self.schedule.validate()?;
        self.output.validate()?;
        Ok(())
    }
}

/// Builds complete isolated options for backend regression fixtures.
#[cfg(test)]
pub(crate) fn test_configuration(folder: std::path::PathBuf) -> JobConfiguration {
    JobConfiguration {
        version: 1,
        schedule: ScheduleRule::Interval {
            seconds: 60,
            anchor: 0,
        },
        missed: MissedRunPolicy::All,
        catch_up_selection: Some(CatchUpSelection::Newest),
        // General queue fixtures exercise every occurrence; deduplication has separate tests.
        avoid_output_collisions: false,
        prompts: BTreeMap::new(),
        schema: None,
        frequency_hint: None,
        output: super::outputs::OutputDefinition::file(super::outputs::file::FileOptions {
            raw_values: true,
            folder,
            filename: "report.csv".into(),
            collision: super::output::CollisionPolicy::NumberedSuffix,
            export: ScheduledExport::Csv {
                query_index: 0,
                delimiter: b',',
                include_headers: true,
            },
        }),
    }
}
