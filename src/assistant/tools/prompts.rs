//! Creating, changing and removing the prompts of a report.

use akhsia_ai::agent::{ChangeKind, ChangeLine};
use akhsia_ai::tools::{Access, Area, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Context, Edit, Plan, Target, Tool, change_list, name, object, preview, report_property, text};
use crate::prompt_validation::{PromptValidationStatus, validate_report_prompts};
use crate::state::{ReportDefinition, ReportPrompt};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WritePrompt {
    report_id: u64,
    prompt: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeletePrompt {
    report_id: u64,
    variable_name: String,
}

/// Reads a prompt and checks it as the report editor would.
fn read_prompt(definition: &ReportDefinition, given: &Value) -> Result<ReportPrompt, String> {
    let mut given = given.clone();
    // Without this the format would be taken for one of an old report, which had other tokens.
    if let Some(data_type) = given.get_mut("data_type").and_then(Value::as_object_mut)
        && data_type.get("kind").and_then(Value::as_str).is_some_and(|kind| matches!(kind, "date" | "time" | "date_time"))
    {
        data_type.insert(String::from("tokens"), Value::from("moment"));
    }
    let given = &given;
    let prompt: ReportPrompt = serde_json::from_value(given.clone()).map_err(|error| format!("The prompt is not valid: {error}."))?;
    super::unknown_setting(given, &|value| {
        serde_json::from_value::<ReportPrompt>(value.clone()).ok().and_then(|prompt| serde_json::to_value(prompt).ok())
    })?;
    let variable = &prompt.variable_name;
    if variable.is_empty() || variable == "schema" || !variable.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Err(String::from("A variable name is made of letters, digits and underscores, and cannot be \"schema\"."));
    }
    let mut alone = definition.clone();
    alone.prompts = vec![prompt.clone()];
    if let Some(PromptValidationStatus::Invalid(issues)) = validate_report_prompts(&alone).prompts.get(variable) {
        let issues: Vec<&str> = issues.iter().map(|issue| issue.message.as_str()).collect();
        return Err(format!("The prompt is not valid: {}", issues.join(" ")));
    }
    Ok(prompt)
}

/// What a prompt says, one setting to a line.
fn lines(prompt: &ReportPrompt) -> Vec<(String, String)> {
    let value = serde_json::to_value(prompt).unwrap_or_default();
    let mut lines = Vec::new();
    flatten("", &value, &mut lines);
    lines
}

fn flatten(path: &str, value: &Value, lines: &mut Vec<(String, String)>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                let path = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
                flatten(&path, value, lines);
            }
        }
        Value::String(text) => lines.push((path.to_owned(), text.clone())),
        other => lines.push((path.to_owned(), other.to_string())),
    }
}

fn plan(context: &mut Context<'_>, input: WritePrompt, creating: bool) -> Result<Plan, String> {
    let report = context.report(input.report_id)?;
    let prompt = read_prompt(&report.report, &input.prompt)?;
    let variable = prompt.variable_name.clone();
    let found = report.report.prompts.iter().position(|old| old.variable_name == variable);
    let title = report.title().to_owned();
    let changes = match (found, creating) {
        (Some(_), true) => return Err(format!("The report already has a prompt named {variable}. Use edit_prompt.")),
        (None, false) => return Err(format!("The report has no prompt named {variable}. A prompt cannot be renamed; delete it and create another.")),
        (None, true) => vec![ChangeLine::new(ChangeKind::Add, format!("Prompt {variable}: {}", prompt.prompt_message))],
        (Some(index), false) => {
            let (old, new) = (lines(&report.report.prompts[index]), lines(&prompt));
            let of = |lines: &[(String, String)], key: &str| lines.iter().find(|(name, _)| name == key).map(|(_, value)| value.clone());
            let mut keys: Vec<&String> = old.iter().chain(&new).map(|(key, _)| key).collect();
            keys.sort();
            keys.dedup();
            keys.into_iter()
                .filter_map(|key| {
                    let (before, after) = (of(&old, key), of(&new, key));
                    (before != after).then(|| ChangeLine::modified(key.clone(), before.unwrap_or_else(|| "(none)".into()), after.unwrap_or_else(|| "(none)".into())))
                })
                .collect()
        }
    };
    if changes.is_empty() {
        return Err(String::from("Nothing would change: the call gives no value that differs from the current one. Give the settings of the prompt that should differ, with a new value. list_prompts shows the current values."));
    }
    let (heading, approve, verb) = if creating {
        ("Allow new prompt?", "Allow New Prompt", "add the prompt ")
    } else {
        ("Allow prompt edit?", "Allow Prompt Edit", "edit the prompt ")
    };
    let mut preview = preview(heading, approve, vec![
        text(format!("The assistant wants to {verb}")),
        name(&variable),
        text(" of the report "),
        name(&title),
        text("."),
    ]);
    preview.details.push(change_list(changes));
    let position = found.unwrap_or(report.report.prompts.len());
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::prompt(input.report_id, &variable, position),
            label: format!("{} \"{variable}\" in \"{title}\"", if creating { "New prompt" } else { "Prompt" }),
            after: Some(serde_json::to_value(&prompt).map_err(|_| "The prompt cannot be recorded.")?),
        }],
        result: json!({ "changed": true }),
    })
}

fn delete_prompt(context: &mut Context<'_>, input: DeletePrompt) -> Result<Plan, String> {
    let report = context.report(input.report_id)?;
    let variable = input.variable_name;
    let position = report
        .report
        .prompts
        .iter()
        .position(|prompt| prompt.variable_name == variable)
        .ok_or_else(|| format!("The report has no prompt named {variable}."))?;
    let using: Vec<String> = report
        .report
        .queries_for_storage()
        .iter()
        .filter(|query| super::reports::sql_of(query).contains(&format!("??{variable}??")))
        .map(|query| query.name.clone())
        .collect();
    if !using.is_empty() {
        return Err(format!("These queries still use the prompt: {}. Change them first.", using.join(", ")));
    }
    let title = report.title().to_owned();
    let mut preview = preview("Allow prompt deletion?", "Delete Prompt", vec![
        text("The assistant wants to delete the prompt "),
        name(&variable),
        text(" from the report "),
        name(&title),
        text("."),
    ]);
    preview.destructive = true;
    preview.details.push(change_list(vec![ChangeLine::new(ChangeKind::Delete, format!("Prompt {variable}"))]));
    Ok(Plan {
        preview,
        edits: vec![Edit {
            target: Target::prompt(input.report_id, &variable, position),
            label: format!("Deleted prompt \"{variable}\" from \"{title}\""),
            after: None,
        }],
        result: json!({ "deleted": true }),
    })
}

const PROMPT_FORM: &str = "A prompt is {\"variable_name\", \"prompt_message\", \"help_text\" (optional), \"data_type\"}. data_type has a \"kind\": string, number, date, time, date_time or predefined_values, with that kind's settings beside it, as list_prompts shows them. Formats of dates and times use Moment.js tokens. Their names are in the \"language\" with that code, such as \"de\"; without it they are in the language of the user's computer.";

pub(super) fn tools() -> Vec<Tool> {
    let prompt = || object(json!({ "report_id": report_property(), "prompt": { "type": "object", "description": PROMPT_FORM } }), &["report_id", "prompt"]);
    vec![
        Tool::edit(
            ToolSpec::action("create_prompt", Area::Prompts, Access::Create, "Add a prompt to an open report.", "Adds a prompt to a report. Queries use it as ??variable_name??.", prompt()),
            |context, input| plan(context, input, true),
        ),
        Tool::edit(
            ToolSpec::action("edit_prompt", Area::Prompts, Access::Edit, "Change a prompt of an open report.", "Replaces the prompt that has this variable_name with the one given, so give all of it.", prompt()),
            |context, input| plan(context, input, false),
        ),
        Tool::edit(
            ToolSpec::action(
                "delete_prompt",
                Area::Prompts,
                Access::Delete,
                "Delete a prompt from an open report.",
                "Deletes a prompt that no query uses.",
                object(json!({ "report_id": report_property(), "variable_name": { "type": "string" } }), &["report_id", "variable_name"]),
            ),
            delete_prompt,
        ),
    ]
}
