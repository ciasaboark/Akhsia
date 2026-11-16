//! Versioned job configuration, kept separate from connection credentials and run results.

use super::recurrence::ScheduleRule;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    pub(crate) prompts: BTreeMap<String, PromptRule>,
    pub(crate) output: super::outputs::OutputDefinition,
}

/// Reads earlier branch drafts without rewriting them until the user saves successfully.
#[derive(Deserialize)]
struct StoredJobConfiguration {
    version: u32,
    schedule: ScheduleRule,
    missed: MissedRunPolicy,
    catch_up_selection: Option<CatchUpSelection>,
    prompts: BTreeMap<String, PromptRule>,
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
            prompts: value.prompts,
            output,
        })
    }
}

impl JobConfiguration {
    /// Validates persisted options even when they did not originate in the editor.
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("Unsupported scheduled job configuration version.".into());
        }
        self.schedule.validate()?;
        if matches!(self.missed, MissedRunPolicy::All) && self.catch_up_selection.is_none() {
            return Err("Choose which occurrences to retain when more than 50 were missed.".into());
        }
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
        prompts: BTreeMap::new(),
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
