//! Reading and changing the ordinary settings. Only those listed in [`setting_keys`] exist as far as these tools are
//! concerned, and both reading and writing ask first.

use std::collections::BTreeMap;

use akhsia_ai::agent::{ChangeLine, Detail};
use akhsia_ai::tools::{Access, Area, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Action, Context, Edit, Outcome, Plan, Target, Tool, change_list, name, object, preview, setting_keys, text, unknown_setting};
use crate::app_settings::{AppSettings, preference_json, with_preference_json};

/// The themes there are.
const THEMES: &[&str] = &["default", "windows11", "windows10", "windows98"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    keys: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Write {
    values: BTreeMap<String, Value>,
}

fn known(key: &str) -> Result<&'static setting_keys::SettingKey, String> {
    setting_keys::find(key).ok_or_else(|| format!("There is no setting named {key}. Use list_setting_keys."))
}

fn current(settings: &AppSettings, key: &str) -> Result<Value, String> {
    preference_json(settings, key).ok_or_else(|| format!("The setting {key} cannot be read."))
}

/// A value as a person reads it in a list of changes.
fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(on) => String::from(if *on { "on" } else { "off" }),
        other => other.to_string(),
    }
}

/// Refuses a value the setting would not keep as given.
fn checked(settings: &AppSettings, key: &str, value: &Value) -> Result<(), String> {
    let parse = |value: &Value| with_preference_json(settings, key, value).ok().and_then(|(new, _)| preference_json(&new, key));
    with_preference_json(settings, key, value).map_err(|reason| format!("That is not a value {key} takes: {reason}."))?;
    unknown_setting(value, &parse)?;
    if key == "appearance.theme" && !value.as_str().is_some_and(|theme| THEMES.contains(&theme)) {
        return Err(format!("The theme has to be one of {}.", THEMES.join(", ")));
    }
    Ok(())
}

fn get_settings(context: &mut Context<'_>, input: Read) -> Result<Action, String> {
    if input.keys.is_empty() {
        return Err(String::from("Name at least one setting."));
    }
    let mut found = Vec::new();
    for key in &input.keys {
        let setting = known(key)?;
        found.push((setting, current(&context.app.state().settings, key)?));
    }
    let mut preview = preview("Allow reading settings?", "Allow Reading", vec![text("The assistant wants to read these settings.")]);
    preview.details.push(Detail::Facts(found.iter().map(|(setting, value)| (setting.about.trim_end_matches('.').to_owned(), shown(value))).collect()));
    preview.warnings.push("Their values are sent to the AI provider.".into());
    let values: serde_json::Map<String, Value> = found.into_iter().map(|(setting, value)| (setting.key.to_owned(), value)).collect();
    // What was shown is what is sent.
    let ticket = Value::Object(values.clone());
    Ok(Action { preview, ticket, run: Box::new(move |_| Outcome::from_result(Ok(json!({ "settings": values })))) })
}

fn edit_settings(context: &mut Context<'_>, input: Write) -> Result<Plan, String> {
    let settings = &context.app.state().settings;
    let mut edits = Vec::new();
    let mut lines = Vec::new();
    for (key, value) in input.values {
        let setting = known(&key)?;
        let old = current(settings, &key)?;
        checked(settings, &key, &value)?;
        if old == value {
            continue;
        }
        lines.push(ChangeLine::modified(setting.about.trim_end_matches('.'), shown(&old), shown(&value)));
        edits.push(Edit { target: Target::setting(setting.key), label: format!("Setting {}", setting.title), after: Some(value) });
    }
    if edits.is_empty() {
        return Err(String::from("The settings already have these values."));
    }
    let mut preview = preview("Allow changing settings?", "Allow Changes", vec![
        text("The assistant wants to change settings in "),
        name("Preferences"),
        text("."),
    ]);
    preview.details.push(change_list(lines));
    let result = json!({ "changed": edits.len() });
    Ok(Plan { preview, edits, result })
}

pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::act(
            ToolSpec::view(
                "get_settings",
                Area::SettingsAndLinks,
                "Read the values of settings you name.",
                "Returns the values of the named settings, from list_setting_keys.",
                object(json!({ "keys": { "type": "array", "items": { "type": "string" } } }), &["keys"]),
            )
            .gated(),
            get_settings,
        ),
        Tool::edit(
            ToolSpec::action(
                "edit_settings",
                Area::SettingsAndLinks,
                Access::Edit,
                "Change settings in Preferences.",
                "Changes the values of settings. Read a setting first, and give the whole new value in the same shape.",
                object(json!({ "values": { "type": "object", "description": "New values by setting key." } }), &["values"]),
            ),
            edit_settings,
        ),
    ]
}
