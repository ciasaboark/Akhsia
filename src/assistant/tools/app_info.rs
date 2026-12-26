//! Reading what there is outside the open reports: connections, templates, scheduled jobs and setting names.

use akhsia_ai::tools::{Area, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

use super::stored::Need;
use super::{Outcome, Tool, hide_folders, named, object, setting_keys};
use crate::state::template::AktFileV1;

#[derive(Deserialize)]
struct Nothing {}

#[derive(Deserialize)]
struct ForTemplate {
    template_id: String,
}

fn nothing() -> Value {
    object(json!({}), &[])
}

/// A saved template as the assistant is shown it, with no folder names.
fn shown(id: &str, file: &AktFileV1) -> Result<Value, String> {
    let mut layout = serde_json::to_value(&file.page_layout).map_err(|_| String::from("The template could not be read."))?;
    if let Some(pages) = layout.get_mut("page_definitions").and_then(Value::as_array_mut) {
        for page in pages.iter_mut().filter_map(Value::as_object_mut) {
            page.remove("thumbnail");
        }
    }
    hide_folders(&mut layout);
    Ok(json!({ "template_id": id, "template": file.template, "page_layout": layout }))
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
            |context, _: Nothing| {
                let mut templates = context.found.templates()?.to_vec();
                for template in &mut templates {
                    template.open_in_editor = super::templates::is_open(context.app, &template.id);
                }
                Ok(json!({ "templates": templates }))
            },
        )
        .needing(|_| vec![Need::Templates]),
        Tool::view(
            ToolSpec::view(
                "get_template",
                Area::Templates,
                "Read the page setup and widgets of a saved template.",
                "Returns one saved template: its title, description, page setup and widgets. Changes not yet saved in an open template editor are not included.",
                object(json!({ "template_id": { "type": "string", "description": "The id of a template, from list_templates." } }), &["template_id"]),
            ),
            |context, input: ForTemplate| {
                let id = input.template_id;
                let file = context.found.template(&id)?.ok_or_else(|| format!("There is no template with id {id}. It may have been deleted. Use list_templates."))?;
                shown(&id, file)
            },
        )
        .needing(named("template_id", Need::Template)),
        Tool::custom(
            ToolSpec::view(
                "list_jobs",
                Area::Scheduler,
                "List your scheduled jobs and how they last ran.",
                "Lists the scheduled jobs by name, whether they are enabled, and when and how they last ran. Times are UTC.",
                nothing(),
            ),
            |_, _| Outcome::stored(|stored| async move { Ok(json!({ "jobs": stored.jobs().await? })) }),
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
