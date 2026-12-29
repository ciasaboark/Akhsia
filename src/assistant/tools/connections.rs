//! Database connections.
//!
//! Sensitive values are never shown to the model and can never be written by it. Credentials found inside other
//! values are hidden as far as they are recognized. Any change to a connection empties
//! all of them, so that a secret can never end up being sent somewhere new; the user enters them again. The assistant
//! can never allow writes on a connection.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use akhsia_ai::agent::{ChangeLine, Detail, Execution};
use akhsia_ai::tools::{Access, Area, ToolSpec};
use relm4::tokio::sync::oneshot;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::secrets;
use super::stored::Need;
use super::{Action, AppAccess, Context, Edit, Outcome, Pending, Plan, Target, Tool, change_list, execution, name, object, preview, text};
use crate::connection_storage::is_sensitive_field;
use crate::query_execution::structure::{self, TableStructure, Wanted};
use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType};
use crate::ui::{ConnectionFieldChoice, connection_field_choices};

/// The most tables, or columns of all described tables together, that one call returns. The rest follows from an offset.
const PAGE: usize = 500;

/// The most schemas that are named along with a list of tables that goes on.
const MAX_SCHEMAS: usize = 200;

/// The most tables whose columns one call asks for, and the longest name one of them can have. A table can be named with
/// its schema.
const MAX_DESCRIBED: usize = 20;
const MAX_TABLE_NAME: usize = 200;
const MAX_SCHEMA_NAME: usize = 200;
const TEST_TIMEOUT: Duration = Duration::from_secs(20);

/// A connection as a change keeps it: with its sensitive values taken out. They are held in memory only, under a name
/// that the record keeps, so that taking a change back within this run of the app restores them.
#[derive(Serialize, Deserialize)]
pub(super) struct ConnectionValue {
    profile: ConnectionProfile,
    secrets: Option<String>,
}

type Secrets = Vec<(String, String)>;

fn held() -> &'static Mutex<Vec<(String, Secrets)>> {
    static HELD: OnceLock<Mutex<Vec<(String, Secrets)>>> = OnceLock::new();
    HELD.get_or_init(Default::default)
}

impl ConnectionValue {
    pub(super) fn of(mut profile: ConnectionProfile) -> Self {
        let mut secrets = Secrets::new();
        for field in profile.fields.iter_mut().filter(|field| is_sensitive_field(field) && !field.value.is_empty()) {
            secrets.push((field.key.clone(), std::mem::take(&mut field.value)));
        }
        let secrets = (!secrets.is_empty()).then(|| {
            let mut held = held().lock().unwrap_or_else(PoisonError::into_inner);
            // The same secrets get the same name, so that an unchanged connection reads the same.
            let kept = held.iter().find(|(_, kept)| *kept == secrets).map(|(token, _)| token.clone());
            kept.unwrap_or_else(|| {
                let token = uuid::Uuid::new_v4().to_string();
                held.push((token.clone(), secrets));
                token
            })
        });
        Self { profile, secrets }
    }

    /// The connection with its sensitive values back.
    pub(super) fn restored(self) -> Result<ConnectionProfile, String> {
        let mut profile = self.profile;
        let Some(token) = self.secrets else { return Ok(profile) };
        let held = held().lock().unwrap_or_else(PoisonError::into_inner);
        let (_, secrets) = held.iter().find(|(kept, _)| *kept == token).ok_or("Its passwords are no longer known, so it was left as it is.")?;
        for (key, value) in secrets {
            if let Some(field) = profile.fields.iter_mut().find(|field| field.key == *key) {
                field.value.clone_from(value);
            }
        }
        Ok(profile)
    }
}

/// Takes the sensitive values of every connection out of a message from a database or driver.
pub(super) fn scrub(profiles: &[ConnectionProfile], message: &str) -> String {
    let mut secrets: Vec<&str> = profiles
        .iter()
        .flat_map(|profile| &profile.fields)
        .filter(|field| is_sensitive_field(field) && field.value.len() >= 3)
        .map(|field| field.value.as_str())
        .collect();
    // Longer ones first, so that one inside another does not leave a part behind.
    secrets.sort_by_key(|secret| std::cmp::Reverse(secret.len()));
    let message = secrets.into_iter().fold(message.to_owned(), |message, secret| message.replace(secret, "REDACTED_SECRET"));
    secrets::redact(&message)
}

fn find<'a>(context: &'a Context<'_>, wanted: &str) -> Result<(usize, &'a ConnectionProfile), String> {
    context
        .app
        .state()
        .connection_profiles
        .iter()
        .enumerate()
        .find(|(_, profile)| profile.name == wanted)
        .ok_or_else(|| format!("This tool call was automatically rejected because there is no connection named \"{wanted}\". Use list_connections."))
}

fn label(field: &ConnectionFieldValue) -> &str {
    field.label.trim_end_matches(['*', ' '])
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    name: String,
}

fn get_connection(context: &mut Context<'_>, input: Named) -> Result<Action, String> {
    let (_, profile) = find(context, &input.name)?;
    let fields: Vec<Value> = profile
        .fields
        .iter()
        .map(|field| {
            let sensitive = is_sensitive_field(field);
            let value = if sensitive && !field.value.is_empty() { secrets::stand_in(&field.key).to_owned() } else { secrets::redact(&field.value) };
            json!({ "key": field.key, "label": label(field), "value": value, "sensitive": sensitive })
        })
        .collect();
    let facts = json!({
        "name": secrets::redact(&profile.name),
        "description": profile.description.as_deref().map(secrets::redact),
        "driver": profile.driver_name,
        "access": profile.access_mode_label(),
        "supports_schemas": profile.supports_schemas,
        "fields": fields,
        "schemas": profile.schemas.iter().map(|schema| json!({ "name": schema.name, "alias": schema.alias, "enabled": schema.enabled })).collect::<Vec<_>>(),
        "note": format!("A value with {} in it stands for something that exists and that you are not shown. Never write it back.", secrets::PREFIX),
    });
    let mut preview = preview("Allow reading a connection?", "Allow Reading", vec![
        text("The assistant wants to read the settings of the connection "),
        name(&profile.name),
        text("."),
    ]);
    preview.warnings.push(disclosure(profile));
    preview.details.push(Detail::Sent(sent_values(&facts)));
    let ticket = facts.clone();
    Ok(Action { preview, ticket, run: Box::new(move |_| Outcome::from_result(Ok(facts))) })
}

/// What the user is told before a connection is read: which settings go, and what is only attempted.
fn disclosure(profile: &ConnectionProfile) -> String {
    let mut sent = vec![String::from("name"), String::from("driver"), String::from("access mode")];
    if profile.description.is_some() {
        sent.push(String::from("description"));
    }
    if !profile.schemas.is_empty() {
        sent.push(String::from("schema names"));
    }
    sent.extend(profile.fields.iter().filter(|field| !is_sensitive_field(field) && !field.value.is_empty()).map(|field| label(field).to_owned()));
    format!(
        "Sent to the AI provider: {}.\nNot sent: the app will attempt to strip user names, passwords, tokens and other secrets, but cannot promise that all of them will be redacted.",
        sent.join(", ")
    )
}

/// Everything in the answer, as names and values the user can read through.
fn sent_values(facts: &Value) -> Vec<(String, String)> {
    let text = |value: &Value| match value {
        Value::String(text) if text.is_empty() => String::from("(empty)"),
        Value::String(text) => text.clone(),
        Value::Null => String::from("(none)"),
        Value::Bool(yes) => String::from(if *yes { "yes" } else { "no" }),
        other => other.to_string(),
    };
    let mut sent: Vec<(String, String)> = [("Name", "name"), ("Description", "description"), ("Driver", "driver"), ("Access", "access"), ("Supports schemas", "supports_schemas")]
        .map(|(shown, key)| (shown.to_owned(), text(&facts[key])))
        .into();
    for field in facts["fields"].as_array().into_iter().flatten() {
        sent.push((format!("{} ({})", text(&field["label"]), text(&field["key"])), text(&field["value"])));
    }
    for schema in facts["schemas"].as_array().into_iter().flatten() {
        let state = if schema["enabled"] == json!(true) { "enabled" } else { "disabled" };
        let alias = schema["alias"].as_str().filter(|alias| !alias.is_empty()).map(|alias| format!(", alias {alias}")).unwrap_or_default();
        sent.push((String::from("Schema"), format!("{} ({state}{alias})", text(&schema["name"]))));
    }
    sent.push((String::from("Note to the assistant"), text(&facts["note"])));
    sent
}

/// Runs something slow on a thread of its own.
fn off_thread(work: impl FnOnce() -> Result<Value, String> + Send + 'static) -> Pending<Result<Value, String>> {
    let (reply, answer) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = reply.send(work());
    });
    Box::pin(async { answer.await.unwrap_or_else(|_| Err(String::from("The database could not be reached."))) })
}

/// An action on a connection as it is now, which an approval does not outlive.
fn on_connection(
    context: &mut Context<'_>,
    wanted: &str,
    title: &str,
    approve: &str,
    wants: &str,
    work: impl FnOnce(ConnectionProfile) -> Result<Value, String> + Send + 'static,
) -> Result<Action, String> {
    let (_, profile) = find(context, wanted)?;
    let mut preview = preview(title, approve, vec![text(format!("The assistant wants to {wants} ")), name(&profile.name), text(".")]);
    preview.warnings.push("The app connects to the database with your saved sign-in.".into());
    let ticket = json!(blake3::hash(format!("{profile:?}").as_bytes()).to_hex().to_string());
    let profile = profile.clone();
    let all = context.app.state().connection_profiles.clone();
    Ok(Action {
        preview,
        ticket,
        run: Box::new(move |_| {
            let waiting = off_thread(move || work(profile));
            Outcome::Later(Box::pin(async move {
                match waiting.await {
                    Ok(value) => execution(Ok(value)),
                    Err(reason) => Execution::Failed(scrub(&all, &reason)),
                }
            }))
        }),
    })
}

fn test(context: &mut Context<'_>, input: Named) -> Result<Action, String> {
    on_connection(context, &input.name, "Allow a connection test?", "Test Connection", "test the connection", |profile| {
        crate::query_execution::connection_test::probe(&profile, TEST_TIMEOUT).map(|()| json!({ "connected": true }))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Browse {
    name: String,
    #[serde(default)]
    tables: Vec<String>,
    schema: Option<String>,
    contains: Option<String>,
    #[serde(default)]
    offset: usize,
}

/// What a list is of, and what was looked for in it.
struct Listing<'a> {
    /// `tables` or `columns`.
    what: &'a str,
    /// How many there are, whether or not they fit `contains`.
    all: usize,
    contains: Option<&'a str>,
}

impl Listing<'_> {
    /// The part that starts at `offset` of the `total` entries that fit, and what is said about the rest.
    fn page(&self, total: usize, offset: usize) -> Result<(std::ops::Range<usize>, Value), String> {
        let what = self.what;
        if offset > 0 && offset >= total {
            return Err(format!("The offset {offset} is past the end: there are {total} {what}, and the first is at offset 0."));
        }
        let end = total.min(offset.saturating_add(PAGE));
        let mut said = json!({ "counted": what, "total": total, "offset": offset, "returned": end - offset, "remaining": total - end });
        if end < total {
            said["next_offset"] = json!(end);
        }
        let note = self.note(total, offset, end);
        if !note.is_empty() {
            said["note"] = json!(note);
        }
        Ok((offset..end, said))
    }

    /// Tells the model in words where it is in the list, as it may otherwise take a part for the whole. A list that is
    /// complete needs none.
    fn note(&self, total: usize, offset: usize, end: usize) -> String {
        let Self { what, all, contains } = self;
        let mut said = Vec::new();
        if let Some(contains) = contains {
            said.push(format!("All {all} {what} were searched, and {total} of them have {contains:?} in their name."));
        }
        if offset > 0 || end < total {
            let page = if offset.is_multiple_of(PAGE) { format!("page {} of {}: ", offset / PAGE + 1, total.div_ceil(PAGE)) } else { String::new() };
            let order = if *what == "tables" { ", in alphabetical order within each schema" } else { "" };
            said.push(format!("This is {page}{what} {} to {end} of {total}{order}.", offset + 1));
        }
        if end < total {
            said.push(format!("{} after these are not shown. To read on, call browse_database_schema again with offset {end} and everything else the same.", total - end));
        } else if offset > 0 {
            said.push(format!("The list ends here. The {offset} before these are not shown here."));
        }
        if offset > 0 || end < total {
            said.push(String::from("Do not say that something is not there until you have read every page."));
            if contains.is_none() {
                said.push(String::from("To look for a part of a name, use contains instead, which searches all of them at once."));
            }
        }
        said.join(" ")
    }
}

fn has(name: &str, contains: Option<&str>) -> bool {
    contains.is_none_or(|part| name.to_lowercase().contains(&part.to_lowercase()))
}

/// The tables of a database, or the columns of those named in `wanted`, one page of them.
fn tables(profile: &ConnectionProfile, wanted: Wanted, contains: Option<&str>, offset: usize) -> Result<Value, String> {
    let found = structure::read(profile, wanted.clone())?;
    if wanted.tables.is_empty() { list(found, wanted.schema.as_deref(), contains, offset) } else { describe(found, &wanted.tables, contains, offset) }
}

fn list(mut found: Vec<TableStructure>, schema: Option<&str>, contains: Option<&str>, offset: usize) -> Result<Value, String> {
    let listing = Listing { what: "tables", all: found.len(), contains };
    if found.is_empty() {
        return match schema {
            Some(schema) => Err(format!("No tables were found in a schema named \"{schema}\". Call without schema to list those there are.")),
            None => Ok(json!({ "tables": [], "note": "No tables came back. The database may have none, the sign-in may not be allowed to see them, or the driver may not list them." })),
        };
    }
    found.retain(|table| has(&table.name, contains));
    let (shown, said) = listing.page(found.len(), offset)?;
    let more = shown.end < found.len();
    // The tables of a schema are together. What they share is said once, as there can be many.
    let groups = found[shown].chunk_by(|one, next| one.schema == next.schema).map(|tables| {
        let mut group = json!({ "names": tables.iter().map(|table| &table.name).collect::<Vec<_>>() });
        if let Some(schema) = &tables[0].schema {
            group["schema"] = json!(schema);
        }
        let others: BTreeMap<&String, &String> = tables.iter().filter(|table| table.kind != "table").map(|table| (&table.name, &table.kind)).collect();
        if !others.is_empty() {
            group["not_tables"] = json!(others);
        }
        group
    });
    let mut answer = json!({ "tables": groups.collect::<Vec<_>>(), "page": said });
    // Which schemas there are helps to ask for less.
    let schemas: Vec<&[TableStructure]> = found.chunk_by(|one, next| one.schema == next.schema).collect();
    if more && schemas.len() > 1 {
        answer["schemas"] = schemas.iter().take(MAX_SCHEMAS).map(|tables| json!({ "name": tables[0].schema, "tables": tables.len() })).collect();
        if schemas.len() > MAX_SCHEMAS {
            answer["schemas_not_listed"] = json!(schemas.len() - MAX_SCHEMAS);
        }
    }
    Ok(answer)
}

/// The columns of all tables are counted together, so that a page is never longer for more tables.
fn describe(mut found: Vec<TableStructure>, wanted: &[String], contains: Option<&str>, offset: usize) -> Result<Value, String> {
    let missing: Vec<&String> = wanted.iter().filter(|asked| !found.iter().any(|table| table.is_named(asked))).collect();
    if found.is_empty() {
        return Err(format!("There is no table of any of these names: {missing:?}. Call without tables to list those there are, with contains to look for a part of a name."));
    }
    let count = |found: &[TableStructure]| found.iter().map(|table| table.columns.len()).sum::<usize>();
    let listing = Listing { what: "columns", all: count(&found), contains };
    for table in &mut found {
        table.columns.retain(|(name, _)| has(name, contains));
    }
    let (shown, said) = listing.page(count(&found), offset)?;
    let mut listed = Vec::new();
    let mut start = 0;
    for table in &found {
        let count = table.columns.len();
        let from = shown.start.clamp(start, start + count) - start;
        let to = shown.end.clamp(start, start + count) - start;
        start += count;
        // A table without columns is told of once.
        if from == to && !(count == 0 && offset == 0) {
            continue;
        }
        let mut entry = json!({ "table": table.name, "kind": table.kind, "column_count": count, "columns": table.columns[from..to] });
        if let Some(schema) = &table.schema {
            entry["schema"] = json!(schema);
        }
        listed.push(entry);
    }
    Ok(json!({ "tables": listed, "not_found": missing, "page": said }))
}

/// A name that a call gives, without the space around it.
fn asked_name(given: &str, longest: usize) -> Option<&str> {
    let given = given.trim();
    (!given.is_empty() && given.chars().count() <= longest && !given.chars().any(char::is_control)).then_some(given)
}

/// The tables asked for, each once.
fn asked_tables(wanted: Vec<String>) -> Result<Vec<String>, String> {
    let mut tables: Vec<String> = Vec::new();
    for table in wanted {
        let table = asked_name(&table, MAX_TABLE_NAME + 1 + MAX_SCHEMA_NAME).ok_or("Each entry of tables must be the name of a table, as this tool lists them.")?;
        if !tables.iter().any(|known| known.eq_ignore_ascii_case(table)) {
            tables.push(table.to_owned());
        }
    }
    if tables.len() > MAX_DESCRIBED {
        return Err(format!("Ask for at most {MAX_DESCRIBED} tables in one call."));
    }
    Ok(tables)
}

fn browse(context: &mut Context<'_>, input: Browse) -> Result<Action, String> {
    let wanted = asked_tables(input.tables)?;
    // A schema left empty is one left out.
    let schema = match input.schema.as_deref().filter(|schema| !schema.trim().is_empty()) {
        Some(schema) => Some(asked_name(schema, MAX_SCHEMA_NAME).ok_or("schema must be the name of a schema, as this tool lists them.")?.to_owned()),
        None => None,
    };
    let wants = if wanted.is_empty() { "read the names of the tables in" } else { "read the names and types of columns in" };
    let asked = wanted.clone();
    let wanted = Wanted { schema: schema.clone(), tables: wanted, most: MAX_DESCRIBED };
    let contains = match input.contains.as_deref().filter(|part| !part.trim().is_empty()) {
        Some(part) => Some(asked_name(part, MAX_TABLE_NAME).ok_or("contains must be a part of a name.")?.to_owned()),
        None => None,
    };
    let offset = input.offset;
    let mut action = on_connection(context, &input.name, "Allow browsing the database?", "Allow Browsing", wants, move |profile| tables(&profile, wanted, contains.as_deref(), offset))?;
    let description = &mut action.preview.description;
    if let Some(schema) = schema {
        description.pop();
        description.extend([text(", in the schema "), name(schema), text(".")]);
    }
    if !asked.is_empty() {
        description.pop();
        description.push(text(if asked.len() == 1 { ", for the table " } else { ", for the tables " }));
        for (index, table) in asked.into_iter().enumerate() {
            if index > 0 {
                description.push(text(", "));
            }
            description.push(name(table));
        }
        description.push(text("."));
    }
    Ok(action)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    name: String,
    driver: String,
    description: Option<String>,
    #[serde(default)]
    fields: BTreeMap<String, String>,
    #[serde(default)]
    supports_schemas: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    name: String,
    new_name: Option<String>,
    description: Option<String>,
    driver: Option<String>,
    #[serde(default)]
    fields: BTreeMap<String, String>,
    supports_schemas: Option<bool>,
}

fn checked_name(context: &Context<'_>, wanted: &str, own_id: Option<u64>) -> Result<String, String> {
    let wanted = wanted.trim();
    if wanted.is_empty() {
        return Err(String::from("A connection needs a name."));
    }
    if context.app.state().connection_profiles.iter().any(|profile| profile.name == wanted && Some(profile.id) != own_id) {
        return Err(format!("There already is a connection named \"{wanted}\"."));
    }
    Ok(wanted.to_owned())
}

/// A driver the model may name. Only ones that are installed: a driver name can otherwise point the driver manager at
/// any library on the machine.
fn checked_driver(context: &Context<'_>, wanted: &str) -> Result<(), String> {
    let installed = context.app.odbc_drivers();
    if installed.iter().any(|driver| driver == wanted) {
        return Ok(());
    }
    Err(format!("There is no installed driver named \"{wanted}\". Use SQLite, or one of: {}.", installed.join(", ")))
}

fn field_of(choice: &ConnectionFieldChoice, value: String) -> ConnectionFieldValue {
    ConnectionFieldValue {
        key: choice.key.clone(),
        label: choice.label.clone(),
        value,
        required: choice.required,
        mask_in_ui: choice.mask_in_ui,
        exclude_from_export: choice.exclude_from_export,
    }
}

/// The fields of a connection with `driver`, filled from what it had before and from what the call gives. A call that
/// gives a sensitive value is rejected as a whole.
fn fields_for(driver: &str, sqlite: bool, before: &[ConnectionFieldValue], given: &BTreeMap<String, String>) -> Result<Vec<ConnectionFieldValue>, String> {
    let mode = given
        .get("snowflake_authentication_mode")
        .cloned()
        .or_else(|| before.iter().find(|field| field.key == "snowflake_authentication_mode").map(|field| field.value.clone()));
    let choices = connection_field_choices(if sqlite { "SQLite" } else { driver }, mode.as_deref());
    let sensitive: Vec<&str> = given
        .iter()
        .filter(|(key, value)| {
            let known = before.iter().find(|field| field.key == **key).cloned();
            let known = known.or_else(|| choices.iter().find(|choice| choice.key == **key).map(|choice| field_of(choice, String::new())));
            let probe = known.unwrap_or_else(|| ConnectionFieldValue {
                key: (*key).clone(),
                label: (*key).clone(),
                value: String::new(),
                required: false,
                mask_in_ui: false,
                exclude_from_export: false,
            });
            // A stand-in written back, or credentials inside another value, are sensitive too.
            is_sensitive_field(&probe) || value.contains(secrets::PREFIX) || secrets::redact(value) != **value
        })
        .map(|(key, _)| key.as_str())
        .collect();
    if !sensitive.is_empty() {
        return Err(format!(
            "This tool call was automatically rejected: you are not allowed to write to a sensitive value. It was rejected because of: {}. The user enters such values in Manage Connections. Nothing was changed.",
            sensitive.join(", ")
        ));
    }
    let mut fields: Vec<ConnectionFieldValue> = choices
        .iter()
        .map(|choice| {
            let old = before.iter().find(|field| field.key == choice.key).map(|field| field.value.clone());
            let value = given.get(&choice.key).cloned().or(old).unwrap_or_else(|| choice.options.first().cloned().unwrap_or_default());
            field_of(choice, value)
        })
        .collect();
    // Properties the user added are kept.
    fields.extend(before.iter().filter(|field| field.key.starts_with(crate::odbc_properties::PROPERTY_PREFIX)).cloned().map(|mut field| {
        if let Some(value) = given.get(&field.key) {
            field.value.clone_from(value);
        }
        field
    }));
    if let Some(unknown) = given.keys().find(|key| !fields.iter().any(|field| field.key == **key)) {
        let keys: Vec<&str> = fields.iter().map(|field| field.key.as_str()).collect();
        return Err(format!("This kind of connection has no field {unknown}. Its fields are: {}.", keys.join(", ")));
    }
    for choice in &choices {
        let Some(value) = given.get(&choice.key) else { continue };
        if !choice.options.is_empty() && !choice.options.contains(value) {
            return Err(format!("{} has to be one of: {}.", choice.key, choice.options.join(", ")));
        }
        if value.chars().any(char::is_control) {
            return Err(format!("{} has characters that are not allowed.", choice.key));
        }
    }
    if let Some(missing) = fields.iter().find(|field| field.required && !is_sensitive_field(field) && field.value.trim().is_empty()) {
        return Err(format!("{} is required.", missing.key));
    }
    Ok(fields)
}

/// Refuses a text that holds a stand-in, which would replace the real value with it.
fn no_stand_ins(text: &str) -> Result<(), String> {
    if text.contains(secrets::PREFIX) {
        return Err(String::from("This tool call was automatically rejected: the description holds a stand-in for a value you were not shown. Leave the description as it is or write it without that. Nothing was changed."));
    }
    Ok(())
}

/// What the user is told about a connection that scheduled jobs use.
fn warn_of_jobs(context: &Context<'_>, preview: &mut akhsia_ai::agent::Preview, connection: &str, what: &str) {
    match context.found.jobs_using_connection(connection) {
        Ok(jobs) if jobs.is_empty() => {}
        Ok(jobs) => preview.warnings.push(format!("Scheduled jobs use this connection and {what}: {}.", jobs.join(", "))),
        Err(_) => preview.warnings.push(format!("Scheduled jobs that use this connection {what}.")),
    }
}

fn shown(field: &ConnectionFieldValue) -> String {
    if field.value.is_empty() { String::from("(empty)") } else { field.value.clone() }
}

fn next_id(profiles: &[ConnectionProfile]) -> u64 {
    profiles.iter().map(|profile| profile.id).max().unwrap_or(0) + 1
}

fn value_of(profile: ConnectionProfile) -> Result<Value, String> {
    serde_json::to_value(ConnectionValue::of(profile)).map_err(|_| String::from("The connection cannot be recorded."))
}

fn create(context: &mut Context<'_>, input: Create) -> Result<Plan, String> {
    let wanted = checked_name(context, &input.name, None)?;
    let sqlite = input.driver.eq_ignore_ascii_case("sqlite");
    if !sqlite {
        checked_driver(context, &input.driver)?;
    }
    let fields = fields_for(&input.driver, sqlite, &[], &input.fields)?;
    if let Some(description) = &input.description {
        no_stand_ins(description)?;
    }
    let profiles = &context.app.state().connection_profiles;
    let id = next_id(profiles);
    let profile = ConnectionProfile {
        id,
        name: wanted.clone(),
        description: input.description.filter(|text| !text.trim().is_empty()),
        connection_type: if sqlite { ConnectionType::Sqlite } else { ConnectionType::Odbc },
        driver_name: if sqlite { String::from("SQLite") } else { input.driver },
        fields,
        allow_writes: false,
        supports_schemas: input.supports_schemas && !sqlite,
        schemas: Vec::new(),
        schemas_fetched: false,
    };
    let mut preview = preview("Allow new connection?", "Allow New Connection", vec![
        text("The assistant wants to create the read only connection "),
        name(&wanted),
        text("."),
    ]);
    let mut facts = vec![("Driver".to_owned(), profile.driver_name.clone())];
    facts.extend(profile.fields.iter().filter(|field| !is_sensitive_field(field)).map(|field| (label(field).to_owned(), shown(field))));
    preview.details.push(Detail::Facts(facts));
    let enter: Vec<&str> = profile.fields.iter().filter(|field| is_sensitive_field(field)).map(label).collect();
    if !enter.is_empty() {
        preview.warnings.push(format!("You enter these yourself in Manage Connections: {}.", enter.join(", ")));
    }
    let result = json!({ "created": wanted, "the_user_has_to_enter": enter });
    let position = profiles.len();
    Ok(Plan { preview, edits: vec![Edit { target: Target::connection(id, position), label: format!("New connection \"{wanted}\""), after: Some(value_of(profile)?) }], result })
}

fn edit(context: &mut Context<'_>, input: Change) -> Result<Plan, String> {
    let (position, old) = find(context, &input.name)?;
    let old = old.clone();
    let mut new = old.clone();
    if let Some(wanted) = &input.new_name {
        new.name = checked_name(context, wanted, Some(old.id))?;
    }
    if let Some(description) = input.description {
        no_stand_ins(&description)?;
        new.description = Some(description).filter(|text| !text.trim().is_empty());
    }
    let sqlite = old.connection_type == ConnectionType::Sqlite;
    if let Some(driver) = input.driver.filter(|driver| *driver != old.driver_name) {
        if sqlite || driver.eq_ignore_ascii_case("sqlite") {
            return Err(String::from("A connection cannot change between SQLite and a driver. Create a new one."));
        }
        checked_driver(context, &driver)?;
        new.driver_name = driver;
    }
    if let Some(supports) = input.supports_schemas {
        new.supports_schemas = supports && !sqlite;
    }
    if !input.fields.is_empty() || new.driver_name != old.driver_name {
        new.fields = fields_for(&new.driver_name, sqlite, &old.fields, &input.fields)?;
    }

    let mut lines = Vec::new();
    for (what, before, after) in [
        ("Name", old.name.clone(), new.name.clone()),
        ("Description", old.description.clone().unwrap_or_default(), new.description.clone().unwrap_or_default()),
        ("Driver", old.driver_name.clone(), new.driver_name.clone()),
        ("Schemas", old.supports_schemas.to_string(), new.supports_schemas.to_string()),
    ] {
        if before != after {
            lines.push(ChangeLine::modified(what, before, after));
        }
    }
    for field in new.fields.iter().filter(|field| !is_sensitive_field(field)) {
        let before = old.fields.iter().find(|before| before.key == field.key);
        if before.is_none_or(|before| before.value != field.value) {
            lines.push(ChangeLine::modified(label(field), before.map_or_else(|| "(empty)".to_owned(), shown), shown(field)));
        }
    }
    if lines.is_empty() {
        return Err(String::from("The connection already has these settings."));
    }
    // Every change empties every sensitive value.
    let unset: Vec<String> = old.fields.iter().filter(|field| is_sensitive_field(field) && !field.value.is_empty()).map(|field| label(field).to_owned()).collect();
    for field in new.fields.iter_mut().filter(|field| is_sensitive_field(field)) {
        field.value.clear();
    }

    let mut preview = preview("Allow connection edit?", "Allow Connection Edit", vec![
        text("The assistant wants to change the connection "),
        name(&old.name),
        text("."),
    ]);
    preview.details.push(change_list(lines));
    if !unset.is_empty() {
        preview.warnings.push(format!("This empties these saved values, which you then have to enter again: {}.", unset.join(", ")));
        warn_of_jobs(context, &mut preview, &old.name, "will fail until you enter them");
    }
    if new.name != old.name {
        warn_of_jobs(context, &mut preview, &old.name, "do not follow a new name");
    }
    if old.allow_writes {
        preview.warnings.push("This connection allows writes.".into());
    }
    let result = json!({ "changed": new.name, "emptied_the_user_has_to_enter_again": unset });
    Ok(Plan { preview, edits: vec![Edit { target: Target::connection(old.id, position), label: format!("Connection \"{}\"", old.name), after: Some(value_of(new)?) }], result })
}

fn delete(context: &mut Context<'_>, input: Named) -> Result<Plan, String> {
    let (position, old) = find(context, &input.name)?;
    let (id, wanted) = (old.id, old.name.clone());
    let mut preview = preview("Allow deleting a connection?", "Delete Connection", vec![
        text("The assistant wants to delete the connection "),
        name(&wanted),
        text("."),
    ]);
    preview.destructive = true;
    warn_of_jobs(context, &mut preview, &wanted, "will fail");
    preview.warnings.push("It can be restored with its saved passwords only until the app is closed.".into());
    let result = json!({ "deleted": wanted });
    Ok(Plan { preview, edits: vec![Edit { target: Target::connection(id, position), label: format!("Deleted connection \"{wanted}\""), after: None }], result })
}

/// Writes the connection with `id`, or removes it.
pub(super) fn write(app: &mut dyn AppAccess, id: u64, position: usize, value: Option<ConnectionValue>) -> Result<(), String> {
    let mut profiles = app.state().connection_profiles.clone();
    let found = profiles.iter().position(|profile| profile.id == id);
    match value {
        Some(value) => {
            let profile = value.restored()?;
            if profiles.iter().any(|other| other.id != id && other.name == profile.name) {
                return Err(format!("There already is a connection named \"{}\".", profile.name));
            }
            match found {
                Some(index) => profiles[index] = profile,
                None => profiles.insert(position.min(profiles.len()), profile),
            }
        }
        None => {
            if let Some(index) = found {
                profiles.remove(index);
            }
        }
    }
    app.set_connections(profiles)
}

pub(super) fn tools() -> Vec<Tool> {
    let named = || json!({ "name": { "type": "string", "description": "The name of a connection, from list_connections." } });
    let fields = || json!({ "type": "object", "additionalProperties": { "type": "string" }, "description": "Field values by key, as get_connection names them. Never sensitive ones." });
    let browse_input = {
        let mut properties = named();
        properties["tables"] = json!({ "type": "array", "items": { "type": "string" }, "maxItems": MAX_DESCRIBED,
            "description": "Names of tables whose columns to read, each alone or as schema.table. Ask for all you need in one call. Leave out to list the tables." });
        properties["schema"] = json!({ "type": "string", "description": "Only look in this schema." });
        properties["contains"] = json!({ "type": "string", "description": "Only return names with this text anywhere in them, in any case: names of tables, or names of columns when tables is given. Use this to look for something, as it searches all names at once." });
        properties["offset"] = json!({ "type": "integer", "minimum": 0, "description": "Where to go on: next_offset of the page before, with everything else the same. Leave out to start." });
        object(properties, &["name"])
    };
    vec![
        Tool::act(
            ToolSpec::view("get_connection", Area::Connections, "Read the settings of a connection. Passwords and other sensitive values stay hidden.", "Returns the settings of a connection. Sensitive values are redacted.", object(named(), &["name"])).gated(),
            get_connection,
        ),
        Tool::act(
            ToolSpec::view("browse_database_schema", Area::Connections, "Connect to a database and read the names and types of its tables and columns.", "Without tables, lists the tables and views; with tables, gives the columns of each of those as [name, type] (empty when none is known), several at once. To find a table or column by a part of its name, give contains rather than reading everything. Long answers come in pages: page says how many tables, or columns of all those tables together, there are in total and how many remain. To get those, call again with offset set to its next_offset. No data. The connection's own settings are read with get_connection.", browse_input).gated(),
            browse,
        ),
        Tool::act(
            ToolSpec::view("test_connection", Area::Connections, "Check whether a connection works.", "Connects once and says whether it worked.", object(named(), &["name"])).gated(),
            test,
        ),
        Tool::edit(
            ToolSpec::action(
                "create_connection",
                Area::Connections,
                Access::Create,
                "Create a read only connection. You enter any passwords yourself.",
                "Creates a read only connection. driver is SQLite (field database_file) or an installed ODBC driver (fields such as server, database, port). Never give passwords, tokens, user names or key files.",
                object(json!({ "name": { "type": "string" }, "driver": { "type": "string" }, "description": { "type": "string" }, "fields": fields(), "supports_schemas": { "type": "boolean" } }), &["name", "driver"]),
            ),
            create,
        ),
        Tool::edit(
            ToolSpec::action(
                "edit_connection",
                Area::Connections,
                Access::Edit,
                "Change a connection. Its saved passwords are emptied and you enter them again.",
                "Changes settings of a connection. Every change empties all its sensitive values, which only the user can enter again. Read it first.",
                object(json!({ "name": { "type": "string" }, "new_name": { "type": "string" }, "description": { "type": "string" }, "driver": { "type": "string" }, "fields": fields(), "supports_schemas": { "type": "boolean" } }), &["name"]),
            ),
            edit,
        )
        .needing(super::named("name", Need::JobsUsing)),
        Tool::edit(
            ToolSpec::action("delete_connection", Area::Connections, Access::Delete, "Delete a connection.", "Deletes a saved connection.", object(named(), &["name"])),
            delete,
        )
        .needing(super::named("name", Need::JobsUsing)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::ConnectionFieldValue;

    fn names(wanted: &[&str]) -> Vec<String> {
        wanted.iter().map(|name| (*name).to_owned()).collect()
    }

    fn wanted(tables: &[&str]) -> Wanted {
        Wanted { schema: None, tables: names(tables), most: MAX_DESCRIBED }
    }

    fn table(schema: &str, name: &str, columns: usize) -> TableStructure {
        TableStructure { schema: Some(schema.into()), name: name.into(), kind: "table".into(), columns: (0..columns).map(|index| (format!("c{index}"), "int".into())).collect() }
    }

    /// The tables of a list as `schema.name`.
    fn listed(answer: &Value) -> Vec<String> {
        let groups = answer["tables"].as_array().unwrap().iter();
        groups.flat_map(|group| group["names"].as_array().unwrap().iter().map(|name| format!("{}.{}", group["schema"].as_str().unwrap(), name.as_str().unwrap()))).collect()
    }

    fn note(answer: &Value) -> &str {
        answer["page"]["note"].as_str().unwrap_or_default()
    }

    #[test]
    fn a_long_list_of_tables_is_read_page_by_page() {
        let mut all: Vec<TableStructure> = (0..700).map(|index| table("a", &format!("t{index:04}"), 0)).collect();
        all.extend((0..400).map(|index| table("b", &format!("t{index:04}"), 0)));
        let (mut seen, mut offset, mut notes) = (Vec::new(), 0, Vec::new());
        loop {
            let answer = list(all.clone(), None, None, offset).unwrap();
            let shown = listed(&answer);
            seen.extend(shown.iter().cloned());
            notes.push(note(&answer).to_owned());
            let page = &answer["page"];
            assert_eq!((page["total"].as_u64(), page["returned"].as_u64()), (Some(1100), Some(shown.len() as u64)));
            assert_eq!(page["remaining"], json!(1100 - seen.len()));
            let Some(next) = page.get("next_offset") else {
                assert!(answer.get("schemas").is_none());
                break;
            };
            assert_eq!(answer["schemas"], json!([{ "name": "a", "tables": 700 }, { "name": "b", "tables": 400 }]));
            offset = next.as_u64().unwrap() as usize;
        }
        assert_eq!(seen, all.iter().map(|table| format!("{}.{}", table.schema.as_ref().unwrap(), table.name)).collect::<Vec<_>>());
        assert_eq!(notes.len(), 3);
        assert!(notes[0].contains("page 1 of 3: tables 1 to 500 of 1100") && notes[0].contains("600 after these are not shown") && notes[0].contains("with offset 500 "), "{}", notes[0]);
        assert!(notes[1].contains("page 2 of 3: tables 501 to 1000") && notes[1].contains("with offset 1000 "), "{}", notes[1]);
        assert!(notes[2].contains("page 3 of 3") && notes[2].contains("ends here. The 1000 before") && !notes[2].contains("read on"), "{}", notes[2]);
        assert!(notes.iter().all(|note| note.contains("until you have read every page") && note.contains("use contains")));
        // Pages that the model starts elsewhere have no number.
        let between = list(all.clone(), None, None, 650).unwrap();
        assert!(note(&between).contains("This is tables 651 to 1100 of 1100"), "{}", note(&between));
        // A list that just fits is complete, and there is nothing past the end.
        let whole = list(all[..PAGE].to_vec(), None, None, 0).unwrap();
        assert_eq!((&whole["page"]["remaining"], note(&whole)), (&json!(0), ""));
        assert!(list(all.clone(), None, None, 1100).unwrap_err().contains("1100 tables"));
        assert!(list(all, None, None, usize::MAX).is_err());
        assert!(list(Vec::new(), Some("c"), None, 0).unwrap_err().contains("\"c\""));
        assert!(list(Vec::new(), None, None, 0).unwrap()["note"].is_string());
    }

    #[test]
    fn a_part_of_a_name_is_looked_for_in_everything() {
        let mut all: Vec<TableStructure> = (0..1200).map(|index| table("a", &format!("t{index:04}"), 2)).collect();
        all.push(table("b", "umber_Narwhal_12", 1));
        let one = list(all.clone(), None, Some("NARWHAL"), 0).unwrap();
        assert_eq!(listed(&one), ["b.umber_Narwhal_12"]);
        assert_eq!(note(&one), "All 1201 tables were searched, and 1 of them have \"NARWHAL\" in their name.");
        let none = list(all.clone(), None, Some("walrus"), 0).unwrap();
        assert!(none["tables"].as_array().unwrap().is_empty() && note(&none).contains("All 1201 tables were searched, and 0 of them"));
        // What fits can take several pages as well.
        let many = list(all.clone(), None, Some("t"), 500).unwrap();
        assert!(note(&many).contains("page 2 of 3") && !note(&many).contains("use contains"), "{}", note(&many));
        let columns = describe(all[..3].to_vec(), &names(&["t0000", "t0001", "t0002"]), Some("C1"), 0).unwrap();
        assert_eq!((&columns["tables"][2]["columns"], &columns["page"]["total"]), (&json!([["c1", "int"]]), &json!(3)));
        assert!(note(&columns).contains("All 6 columns were searched"));
    }

    #[test]
    fn many_columns_are_read_page_by_page_across_tables() {
        let found = [table("a", "none", 0), table("a", "small", 30), table("a", "wide", 1200), table("b", "small", 5)];
        let asked = names(&["none", "small", "wide", "gone"]);
        let (mut seen, mut offset, mut parts) = (BTreeMap::<String, Vec<String>>::new(), 0, Vec::new());
        loop {
            let answer = describe(found.to_vec(), &asked, None, offset).unwrap();
            assert_eq!(answer["not_found"], json!(["gone"]));
            let tables = answer["tables"].as_array().unwrap();
            parts.push(tables.len());
            for table in tables {
                let columns = seen.entry(format!("{}.{}", table["schema"].as_str().unwrap(), table["table"].as_str().unwrap())).or_default();
                columns.extend(table["columns"].as_array().unwrap().iter().map(|column| column[0].as_str().unwrap().to_owned()));
            }
            let page = &answer["page"];
            assert_eq!((&page["counted"], &page["total"]), (&json!("columns"), &json!(1235)));
            assert_eq!(page["remaining"], json!(1235 - seen.values().map(Vec::len).sum::<usize>()));
            assert!(note(&answer).contains(&format!("page {} of 3: columns", parts.len())));
            let Some(next) = page.get("next_offset") else { break };
            offset = next.as_u64().unwrap() as usize;
        }
        assert_eq!(parts, [3, 1, 2]);
        for table in &found {
            let names: Vec<String> = table.columns.iter().map(|(name, _)| name.clone()).collect();
            assert_eq!(seen[&format!("{}.{}", table.schema.as_ref().unwrap(), table.name)], names);
        }
        assert!(describe(found.to_vec(), &asked, None, 1235).is_err());
    }

    #[test]
    fn the_columns_of_several_tables_are_read_at_once() {
        let path = std::env::temp_dir().join(format!("akhsia-browse-{}.db", uuid::Uuid::new_v4()));
        rusqlite::Connection::open(&path).unwrap().execute_batch("create table orders (id integer, total real); create table people (name text); create table other (x text); create view totals as select total, 1 as one from orders;").unwrap();
        let mut profile: ConnectionProfile = serde_json::from_value(json!({ "id": 1, "name": "Local", "description": null, "connection_type": "sqlite", "driver_name": "SQLite", "fields": [] })).unwrap();
        profile.fields.push(ConnectionFieldValue { key: "database_file".into(), label: "File".into(), value: path.display().to_string(), required: true, mask_in_ui: false, exclude_from_export: false });

        let all = tables(&profile, wanted(&[]), None, 0).unwrap();
        assert_eq!(all["tables"], json!([{ "schema": "main", "names": ["orders", "other", "people", "totals"], "not_tables": { "totals": "view" } }]));

        let some = tables(&profile, wanted(&["People", "main.orders", "missing"]), None, 0).unwrap();
        let described: Vec<&str> = some["tables"].as_array().unwrap().iter().map(|table| table["table"].as_str().unwrap()).collect();
        assert_eq!(described, ["orders", "people"]);
        assert_eq!(some["tables"][0]["columns"], json!([["id", "INTEGER"], ["total", "REAL"]]));
        let view = tables(&profile, wanted(&["totals"]), None, 0).unwrap();
        assert_eq!(view["tables"][0]["columns"], json!([["total", "REAL"], ["one", ""]]));
        assert_eq!(some["not_found"], json!(["missing"]));

        let none = tables(&profile, wanted(&["missing", "gone"]), None, 0).unwrap_err();
        assert!(none.contains("missing") && none.contains("gone"), "{none}");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_call_asks_for_each_table_once_and_not_for_too_many() {
        assert_eq!(asked_tables(names(&[" Orders ", "orders", "people"])).unwrap(), ["Orders", "people"]);
        let many: Vec<String> = (0..=MAX_DESCRIBED).map(|index| format!("t{index}")).collect();
        assert!(asked_tables(many.clone()).is_err());
        assert_eq!(asked_tables(many[1..].to_vec()).unwrap().len(), MAX_DESCRIBED);
        for bad in ["", "  ", "a\nb", &"x".repeat(MAX_TABLE_NAME + MAX_SCHEMA_NAME + 2)] {
            assert!(asked_tables(names(&[bad])).is_err(), "{bad:?}");
        }
    }
}
