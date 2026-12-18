//! What a tool is. The application defines each tool once, next to the code that carries it out, and that one
//! definition drives what the model is told, the list in the settings and the approval rules.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::limits::CallLimits;
use crate::provider::ToolDefinition;

/// The part of the application a tool works on, in the order the settings list them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Area {
    Reports,
    Queries,
    Prompts,
    PageSets,
    QueryData,
    RunAndExport,
    Connections,
    Templates,
    Scheduler,
    SettingsAndLinks,
}

impl Area {
    /// The tools that show what the area's other tools can be given.
    pub fn look_up(self) -> &'static [&'static str] {
        match self {
            Self::Reports | Self::RunAndExport => &["get_report"],
            Self::Queries => &["get_query", "list_queries"],
            Self::Prompts => &["list_prompts"],
            Self::PageSets => &["get_widget_reference", "get_page_set"],
            Self::QueryData => &["get_result_columns"],
            Self::Connections => &["list_connections", "get_connection"],
            Self::Templates => &["get_template", "get_widget_reference"],
            Self::Scheduler => &["get_job", "list_jobs"],
            Self::SettingsAndLinks => &["list_setting_keys", "get_settings"],
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Reports => "Reports",
            Self::Queries => "Queries",
            Self::Prompts => "Prompts",
            Self::PageSets => "Page sets",
            Self::QueryData => "Query data",
            Self::RunAndExport => "Running and exporting",
            Self::Connections => "Database connections",
            Self::Templates => "Templates",
            Self::Scheduler => "Scheduler",
            Self::SettingsAndLinks => "Settings and links",
        }
    }
}

/// What a tool lets the model do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    View,
    Edit,
    Create,
    Delete,
    Run,
}

impl Access {
    pub fn label(self) -> &'static str {
        match self {
            Self::View => "Read-only",
            Self::Edit => "Edits",
            Self::Create => "Creates",
            Self::Delete => "Deletes",
            Self::Run => "Runs actions",
        }
    }
}

/// What the tokens of a request were mostly spent on. A request can involve several kinds of work, so this is the
/// most significant one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageKind {
    Chat,
    Compaction,
    Reading,
    Running,
    SettingsEdit,
    SchedulerEdit,
    ConnectionEdit,
    TemplateEdit,
    ReportEdit,
}

impl UsageKind {
    pub const ALL: [Self; 9] = [
        Self::Chat,
        Self::Compaction,
        Self::Reading,
        Self::Running,
        Self::SettingsEdit,
        Self::SchedulerEdit,
        Self::ConnectionEdit,
        Self::TemplateEdit,
        Self::ReportEdit,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Compaction => "compaction",
            Self::Reading => "tool_call",
            Self::Running => "run_export",
            Self::SettingsEdit => "edit_settings",
            Self::SchedulerEdit => "edit_schedule",
            Self::ConnectionEdit => "edit_connection",
            Self::TemplateEdit => "edit_template",
            Self::ReportEdit => "edit_report",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Chat => "Chat",
            Self::Compaction => "Summarizing",
            Self::Reading => "Reading with tools",
            Self::Running => "Running and exporting",
            Self::SettingsEdit => "Editing settings",
            Self::SchedulerEdit => "Editing schedules",
            Self::ConnectionEdit => "Editing connections",
            Self::TemplateEdit => "Editing templates",
            Self::ReportEdit => "Editing reports",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }
}

/// The definition of one tool.
#[derive(Clone, Debug)]
pub struct ToolSpec {
    pub name: &'static str,
    pub area: Area,
    pub access: Access,
    /// What the tool allows, in plain English, for the user.
    pub summary: &'static str,
    /// What the tool does and when to use it, for the model.
    pub instructions: &'static str,
    /// Whether each call needs the user's approval.
    pub gated: bool,
    pub enabled_by_default: bool,
    /// Whether the tool shows the model values from query results.
    pub reads_data: bool,
    pub input_schema: Value,
}

impl ToolSpec {
    /// A read-only tool that needs no approval.
    pub fn view(name: &'static str, area: Area, summary: &'static str, instructions: &'static str, input_schema: Value) -> Self {
        Self {
            name,
            area,
            access: Access::View,
            summary,
            instructions,
            gated: false,
            enabled_by_default: true,
            reads_data: false,
            input_schema,
        }
    }

    /// A tool that changes or runs something, and so needs approval for each call.
    pub fn action(
        name: &'static str,
        area: Area,
        access: Access,
        summary: &'static str,
        instructions: &'static str,
        input_schema: Value,
    ) -> Self {
        Self { access, gated: true, ..Self::view(name, area, summary, instructions, input_schema) }
    }

    /// Requires approval although the tool only reads.
    pub fn gated(mut self) -> Self {
        self.gated = true;
        self
    }

    /// Shows values from query results: gated, and off until the user turns it on.
    pub fn reads_data(mut self) -> Self {
        self.gated = true;
        self.reads_data = true;
        self.enabled_by_default = false;
        self
    }

    pub fn usage_kind(&self) -> UsageKind {
        if self.access == Access::View {
            return UsageKind::Reading;
        }
        if self.access == Access::Run {
            return UsageKind::Running;
        }
        match self.area {
            Area::Templates => UsageKind::TemplateEdit,
            Area::Connections => UsageKind::ConnectionEdit,
            Area::Scheduler => UsageKind::SchedulerEdit,
            Area::SettingsAndLinks => UsageKind::SettingsEdit,
            Area::Reports | Area::Queries | Area::Prompts | Area::PageSets | Area::QueryData | Area::RunAndExport => {
                UsageKind::ReportEdit
            }
        }
    }
}

/// The user's choices about which tools are on. Tools without a choice follow their default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ToolSwitches(pub BTreeMap<String, bool>);

impl ToolSwitches {
    pub fn is_enabled(&self, spec: &ToolSpec) -> bool {
        self.0.get(spec.name).copied().unwrap_or(spec.enabled_by_default)
    }
}

/// The tools that exist.
#[derive(Clone, Debug, Default)]
pub struct Registry {
    specs: Vec<ToolSpec>,
}

impl Registry {
    pub fn new(mut specs: Vec<ToolSpec>) -> Self {
        specs.sort_by_key(|spec| spec.area);
        debug_assert!(
            specs.iter().enumerate().all(|(index, spec)| specs[index + 1..].iter().all(|other| other.name != spec.name)),
            "tool names must be unique"
        );
        Self { specs }
    }

    pub fn specs(&self) -> &[ToolSpec] {
        &self.specs
    }

    pub fn get(&self, name: &str) -> Option<&ToolSpec> {
        self.specs.iter().find(|spec| spec.name == name)
    }

    /// What the model is told. Tools that are off are listed too, marked as such, so that the model can tell the
    /// user what it could do with them.
    pub fn definitions(&self, switches: &ToolSwitches) -> Vec<ToolDefinition> {
        self.specs
            .iter()
            .map(|spec| {
                let mut description = spec.instructions.to_owned();
                if !switches.is_enabled(spec) {
                    description = format!(
                        "[DISABLED by the user: calling this fails. You may tell the user about it and link to it.] {description}"
                    );
                } else if spec.gated {
                    description.push_str(" The user is asked to approve each call.");
                }
                ToolDefinition { name: spec.name.to_owned(), description, input_schema: spec.input_schema.clone() }
            })
            .collect()
    }
}

/// Counts the calls of one turn against its limits.
#[derive(Clone, Debug)]
pub struct CallCounter {
    limits: CallLimits,
    total: u32,
    by_name: BTreeMap<String, u32>,
}

impl CallCounter {
    pub fn new(limits: CallLimits) -> Self {
        Self { limits, total: 0, by_name: BTreeMap::new() }
    }

    /// Counts one call, or says which limit it would break.
    pub fn count(&mut self, name: &str) -> Result<(), String> {
        if self.total >= self.limits.per_turn {
            return Err(format!("The limit of {} tool calls for one message was reached.", self.limits.per_turn));
        }
        let used = self.by_name.entry(name.to_owned()).or_default();
        if *used >= self.limits.per_tool {
            return Err(format!("The limit of {} calls of {name} for one message was reached.", self.limits.per_tool));
        }
        *used += 1;
        self.total += 1;
        Ok(())
    }
}
