//! What the model is told to do next after a call that did not work. It goes with the reason in the call's result,
//! and says more, and more firmly, the longer the same tool keeps failing.

use serde_json::Value;

use super::CallStatus;
use crate::model::ToolCall;
use crate::tools::{Registry, ToolSpec, ToolSwitches};

/// A turn ends when a tool has failed in this many responses without working in between.
pub(super) const MAX_FAILED_ATTEMPTS: u32 = 4;

/// The most of a call's arguments that is repeated back; the model has the call itself.
const MAX_ECHOED_CHARS: usize = 1500;

/// How a tool has been doing.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Record {
    /// In how many responses it failed since it last worked.
    pub(super) attempts: u32,
    /// How often this very call, with these arguments, has failed in the turn.
    pub(super) identical: u32,
}

/// Whether a call that ended so counts against its tool.
pub(super) fn is_failure(status: CallStatus) -> bool {
    matches!(status, CallStatus::Rejected | CallStatus::Failed)
}

/// The tools the model can use to find out what a tool of `spec`'s area accepts, named for a sentence.
fn look_up(registry: &Registry, switches: &ToolSwitches, spec: &ToolSpec) -> Option<String> {
    let names: Vec<&str> = spec
        .area
        .look_up()
        .iter()
        .filter(|name| **name != spec.name && registry.get(name).is_some_and(|tool| switches.is_enabled(tool)))
        .copied()
        .collect();
    (!names.is_empty()).then(|| names.join(" or "))
}

fn arguments_of(spec: &ToolSpec, input: &Value) -> String {
    let required: Vec<&str> = spec.input_schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut sent = input.to_string();
    if let Some((end, _)) = sent.char_indices().nth(MAX_ECHOED_CHARS) {
        sent.truncate(end);
        sent.push_str("… (cut short)");
    }
    let mut text = format!("You sent: {sent}\n\nAbout {}: {}\nIt accepts these arguments:", spec.name, spec.instructions);
    let properties = spec.input_schema["properties"].as_object();
    for (name, schema) in properties.into_iter().flatten() {
        let need = if required.contains(&name.as_str()) { "required" } else { "optional" };
        text.push_str(&format!("\n- {name} ({need}): {schema}"));
    }
    if properties.is_none_or(|properties| properties.is_empty()) {
        text.push_str(" none.");
    }
    text
}

fn after_failure(registry: &Registry, switches: &ToolSwitches, spec: &ToolSpec, call: &ToolCall, status: CallStatus, record: Record) -> String {
    let name = spec.name;
    let source = match look_up(registry, switches, spec) {
        Some(tools) => format!("Use {tools} to see correct arguments and current values"),
        None => String::from("Check the arguments listed for the tool"),
    };
    // A call that was approved, or needed no approval, may have failed for reasons outside its arguments.
    let ran = status == CallStatus::Failed && spec.gated;
    let mut text = if record.attempts >= MAX_FAILED_ATTEMPTS {
        format!("{name} has failed {} times, so this turn is being ended early. Do not call it again until the user has replied.", record.attempts)
    } else if record.attempts + 1 == MAX_FAILED_ATTEMPTS {
        format!(
            "{name} has failed {} times. Do not call it again now: tell the user what you were trying to do and why it did not \
             work, and ask how to go on. One more failed call of it will end this turn early.",
            record.attempts
        )
    } else if record.attempts > 1 {
        format!(
            "{name} has failed {} times. Do not call it again until you have found out what is wrong. {source}. Repeated failed \
             tool calls will end this turn early.",
            record.attempts
        )
    } else if ran {
        format!("It was allowed to run and then did not work. {source} before trying again, or tell the user what went wrong.")
    } else {
        format!(
            "The call did not work, so nothing was done. Do not send the same call again: change what the reason is about. {source}. \
             If the reason says that this is not allowed, or you cannot tell what to change, tell the user instead."
        )
    };
    if record.identical > 1 {
        text.push_str(&format!("\n\nWARNING: this exact call has now failed {} times. Sending it again will fail again.", record.identical));
    }
    if !ran && record.attempts < MAX_FAILED_ATTEMPTS {
        text.push_str("\n\n");
        text.push_str(&arguments_of(spec, &call.input));
    }
    text
}

/// What to add to the result of `call`, if anything.
pub(super) fn advice(registry: &Registry, switches: &ToolSwitches, call: &ToolCall, status: CallStatus, record: Record) -> Option<String> {
    let Some(spec) = registry.get(&call.name) else {
        return is_failure(status).then(|| String::from("Only call tools that are in your list of tools."));
    };
    let name = spec.name;
    match status {
        CallStatus::Succeeded | CallStatus::Cancelled | CallStatus::Superseded | CallStatus::Held => None,
        CallStatus::Rejected | CallStatus::Failed if !switches.is_enabled(spec) => {
            Some(format!("Do not call {name} again unless the user says they have enabled it."))
        }
        CallStatus::Rejected | CallStatus::Failed => Some(after_failure(registry, switches, spec, call, status, record)),
        CallStatus::Denied => Some(format!(
            "Do not call {name} with these arguments again unless the user asks you to, and do not try to make the same change \
             another way. Ask the user what they would like instead."
        )),
        CallStatus::Expired => {
            let read = look_up(registry, switches, spec).map_or_else(|| String::from("Read the target again"), |tools| format!("Read it again with {tools}"));
            Some(format!("Nothing was done. {read}, then decide whether the change is still wanted."))
        }
    }
}
