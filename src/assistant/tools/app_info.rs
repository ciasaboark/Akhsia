//! Reading what there is outside the open reports: connections, templates, scheduled jobs and setting names.

use akhsia_ai::agent::Execution;
use akhsia_ai::tools::{Area, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Outcome, Tool, execution, object, setting_keys};

#[derive(Deserialize)]
struct Nothing {}

#[derive(Deserialize)]
struct ForTemplate {
    template_id: String,
}

fn nothing() -> Value {
    object(json!({}), &[])
}

pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::view(
            ToolSpec::view(
                "list_connections",
                Area::Connections,
                "List the names and kinds of your database connections. No addresses, user names or passwords.",
                "Lists the saved database connections by name, with their kind, driver, description and whether they allow writes. Use get_connection for their settings.",
                nothing(),
            ),
            |context, _: Nothing| {
                let connections: Vec<Value> = context
                    .app
                    .state()
                    .connection_profiles
                    .iter()
                    .map(|profile| {
                        json!({
                            "name": profile.name,
                            "description": profile.description.as_deref().map(super::secrets::redact),
                            "driver": profile.driver_name,
                            "access": profile.access_mode_label(),
                            "supports_schemas": profile.supports_schemas,
                        })
                    })
                    .collect();
                Ok(json!({ "connections": connections }))
            },
        ),
        Tool::view(
            ToolSpec::view(
                "list_templates",
                Area::Templates,
                "List your page set templates.",
                "Lists the saved page set templates, and whether each is open in the template editor.",
                nothing(),
            ),
            |context, _: Nothing| Ok(json!({ "templates": context.app.templates() })),
        ),
        Tool::view(
            ToolSpec::view(
                "get_template",
                Area::Templates,
                "Read the page setup and widgets of a saved template.",
                "Returns one saved template: its title, description, page setup and widgets. Changes not yet saved in an open template editor are not included.",
                object(json!({ "template_id": { "type": "string", "description": "The id of a template, from list_templates." } }), &["template_id"]),
            ),
            |context, input: ForTemplate| context.app.template(&input.template_id),
        ),
        Tool::custom(
            ToolSpec::view(
                "list_jobs",
                Area::Scheduler,
                "List your scheduled jobs and how they last ran.",
                "Lists the scheduled jobs by name, whether they are enabled, and when and how they last ran. Times are UTC.",
                nothing(),
            ),
            |context, _| {
                let jobs = context.app.jobs();
                Outcome::Later(Box::pin(async move {
                    match jobs.await {
                        Ok(jobs) => execution(Ok(json!({ "jobs": jobs }))),
                        Err(reason) => Execution::Failed(reason),
                    }
                }))
            },
        ),
        Tool::view(
            ToolSpec::view(
                "list_setting_keys",
                Area::SettingsAndLinks,
                "See which settings exist, without their values.",
                "Lists the keys of the settings you can know of, with where Preferences shows each. It gives no values.",
                nothing(),
            ),
            |_, _: Nothing| {
                let settings: Vec<Value> = setting_keys::all()
                    .map(|setting| json!({ "key": setting.key, "about": setting.about, "preferences_page": setting.section }))
                    .collect();
                Ok(json!({ "settings": settings }))
            },
        ),
    ]
}
