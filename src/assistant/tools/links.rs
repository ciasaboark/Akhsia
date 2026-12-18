//! Links into the app. A tool makes the link, the model puts it in its reply, and following it only shows something.

use akhsia_ai::tools::{Area, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Context, Tool, object, setting_keys};

/// The start of the links that lead somewhere inside the app.
pub(crate) const APP_LINK: &str = "akhsia:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Screen {
    Preferences,
    Connections,
    Templates,
    Scheduler,
}

impl Screen {
    const ALL: [(Self, &str, &str); 4] = [
        (Self::Preferences, "preferences", "Preferences"),
        (Self::Connections, "connections", "Database Connections"),
        (Self::Templates, "templates", "Templates"),
        (Self::Scheduler, "scheduler", "Scheduled Jobs"),
    ];

    fn parts(self) -> (&'static str, &'static str) {
        Self::ALL.iter().find(|(screen, ..)| *screen == self).map_or(("", ""), |(_, id, title)| (id, title))
    }
}

/// Where a link leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Link {
    Setting(String),
    /// The switch of a tool in the assistant's settings.
    Tool(String),
    Screen(Screen),
    Report { report_id: u64, page_set: Option<String> },
}

impl Link {
    pub(crate) fn target(&self) -> String {
        let rest = match self {
            Self::Setting(key) => format!("setting:{key}"),
            Self::Tool(name) => format!("ai-tools:{name}"),
            Self::Screen(screen) => format!("screen:{}", screen.parts().0),
            Self::Report { report_id, page_set: None } => format!("report:{report_id}"),
            Self::Report { report_id, page_set: Some(page_set) } => format!("report:{report_id}:{}", encode(page_set)),
        };
        format!("{APP_LINK}{rest}")
    }

    /// Reads a link that was followed. Anything that is not exactly a link of the app is nothing.
    pub(crate) fn parse(target: &str) -> Option<Self> {
        let (kind, rest) = target.strip_prefix(APP_LINK)?.split_once(':')?;
        match kind {
            "setting" => setting_keys::find(rest).map(|setting| Self::Setting(setting.key.to_owned())),
            "ai-tools" => (!rest.is_empty() && rest.chars().all(|c| c.is_ascii_lowercase() || c == '_')).then(|| Self::Tool(rest.to_owned())),
            "screen" => Screen::ALL.iter().find(|(_, id, _)| *id == rest).map(|(screen, ..)| Self::Screen(*screen)),
            "report" => {
                let (id, page_set) = match rest.split_once(':') {
                    Some((id, page_set)) => (id, Some(decode(page_set)?)),
                    None => (rest, None),
                };
                Some(Self::Report { report_id: id.parse().ok()?, page_set })
            }
            _ => None,
        }
    }
}

/// Keeps a value from ending a Markdown link early.
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") })
        .collect()
}

fn decode(value: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = value.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let hex = [rest.next()?, rest.next()?];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

fn made(link: Link, label: &str) -> Value {
    let label: String = label.chars().filter(|c| !"[]\n".contains(*c)).collect();
    json!({ "markdown": format!("[{label}]({})", link.target()), "note": "Put this link in your reply exactly as it is." })
}

#[derive(Deserialize)]
struct ToSetting {
    key: String,
}

#[derive(Deserialize)]
struct ToTool {
    tool: String,
}

#[derive(Deserialize)]
struct ToScreen {
    screen: String,
    report_id: Option<u64>,
    page_set_id: Option<String>,
}

fn to_screen(context: &mut Context<'_>, input: ToScreen) -> Result<Value, String> {
    if input.screen == "report" {
        let id = input.report_id.ok_or("A link to a report needs report_id.")?;
        let report = context.report(id)?;
        let mut label = report.title().to_owned();
        if let Some(page_set) = &input.page_set_id {
            let (_, page) = super::pages::find_page_set(report, page_set)?;
            label = format!("{label}: {}", page.name);
        }
        return Ok(made(Link::Report { report_id: id, page_set: input.page_set_id }, &label));
    }
    let (screen, _, title) = Screen::ALL
        .iter()
        .find(|(_, id, _)| *id == input.screen)
        .ok_or_else(|| format!("There is no screen called \"{}\".", input.screen))?;
    Ok(made(Link::Screen(*screen), title))
}

pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::view(
            ToolSpec::view(
                "link_to_setting",
                Area::SettingsAndLinks,
                "Give you a link to a setting.",
                "Makes a link that opens Preferences at one setting. Use list_setting_keys for the keys.",
                object(json!({ "key": { "type": "string" } }), &["key"]),
            ),
            |_, input: ToSetting| {
                let setting = setting_keys::find(&input.key)
                    .ok_or_else(|| format!("There is no setting with the key \"{}\". Use list_setting_keys.", input.key))?;
                Ok(made(Link::Setting(input.key), &format!("{} › {}", setting.section, setting.title)))
            },
        ),
        Tool::view(
            ToolSpec::view(
                "link_to_ai_tool",
                Area::SettingsAndLinks,
                "Give you a link to the switch of one of the assistant's tools.",
                "Makes a link to the switch that turns one of your tools on or off, for example one that is disabled and would help the user. You cannot change it yourself.",
                object(json!({ "tool": { "type": "string", "description": "The name of a tool." } }), &["tool"]),
            ),
            |context, input: ToTool| {
                if context.registry.get(&input.tool).is_none() {
                    return Err(format!("There is no tool named \"{}\".", input.tool));
                }
                let label = format!("Turn {} on or off", input.tool);
                Ok(made(Link::Tool(input.tool), &label))
            },
        ),
        Tool::view(
            ToolSpec::view(
                "link_to_screen",
                Area::SettingsAndLinks,
                "Give you a link to a part of the app.",
                "Makes a link to Preferences, the connection manager, the templates, the scheduled jobs, or an open report and one of its page sets.",
                object(
                    json!({
                        "screen": { "type": "string", "enum": ["preferences", "connections", "templates", "scheduler", "report"] },
                        "report_id": { "type": "integer", "description": "Needed when screen is report." },
                        "page_set_id": { "type": "string" },
                    }),
                    &["screen"],
                ),
            ),
            to_screen,
        ),
    ]
}
