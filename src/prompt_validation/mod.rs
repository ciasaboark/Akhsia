mod date;
mod date_time;
mod number;
mod picklist;
mod report;
mod string;
mod time;

use std::collections::HashMap;

use crate::prompt_format::PromptFormat;
use crate::state::ReportPrompt;

pub(crate) use report::{
    PromptExecutionBlocker, validate_prompt_references, validate_report_prompts,
};

/// Stores the validation result for one prompt definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PromptValidationStatus {
    /// The prompt can be shown and used at runtime.
    Valid,
    /// The prompt definition has one or more user-fixable configuration issues.
    Invalid(Vec<PromptValidationIssue>),
}

impl PromptValidationStatus {
    /// Returns whether the prompt is valid.
    pub(crate) fn is_valid(&self) -> bool {
        matches!(self, Self::Valid)
    }
}

/// Describes one validation issue found in a prompt definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PromptValidationIssue {
    /// User-facing validation message.
    pub(crate) message: String,
}

/// Stores all prompt validation results for one report.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PromptValidationReport {
    /// Prompt status keyed by prompt variable name.
    pub(crate) prompts: HashMap<String, PromptValidationStatus>,
}

/// Validates one prompt by dispatching to the prompt type-specific validator.
pub(crate) fn validate_prompt(prompt: &ReportPrompt) -> PromptValidationStatus {
    let issues = match &prompt.data_type {
        crate::state::PromptDataType::String(config) => string::validate(config),
        crate::state::PromptDataType::Number(config) => number::validate(config),
        crate::state::PromptDataType::Date(config) => date::validate(config),
        crate::state::PromptDataType::Time(config) => time::validate(config),
        crate::state::PromptDataType::DateTime(config) => date_time::validate(config),
        crate::state::PromptDataType::PredefinedValues(config) => picklist::validate(config),
    };

    if issues.is_empty() {
        PromptValidationStatus::Valid
    } else {
        PromptValidationStatus::Invalid(issues)
    }
}

/// Builds one prompt validation issue.
fn issue(message: impl Into<String>) -> PromptValidationIssue {
    PromptValidationIssue {
        message: message.into(),
    }
}

/// What is wrong with a default that is typed in, if anything. An empty one is no default.
fn typed_default_issue(format: &PromptFormat, default: Option<&str>) -> Option<PromptValidationIssue> {
    let default = default.map(str::trim).filter(|default| !default.is_empty())?;
    format.read_default(default).err().map(issue)
}
