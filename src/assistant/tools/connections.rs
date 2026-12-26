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
use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType};
use crate::ui::{ConnectionFieldChoice, connection_field_choices};

/// The most tables one call lists.
const MAX_TABLES: usize = 500;

/// The most tables whose columns one call asks for, and the longest name one of them can have.
const MAX_DESCRIBED: usize = 20;
const MAX_TABLE_NAME: usize = 200;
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
}

/// The tables of a database, or the columns of those named in `wanted`.
fn tables(profile: &ConnectionProfile, wanted: &[String]) -> Result<Value, String> {
    if profile.connection_type != ConnectionType::Sqlite {
        let schemas = crate::query_execution::odbc::discover_schema_names(profile)?;
        let note = if schemas.is_empty() {
            "No schema names came back for this connection; its driver may not provide them. Tables and columns cannot be read for this kind of connection."
        } else {
            "Only the names of schemas can be read for this kind of connection."
        };
        return Ok(json!({ "schemas": schemas, "note": note }));
    }
    let position = |table: &str| wanted.iter().position(|wanted| table.eq_ignore_ascii_case(wanted));
    let mut listed = Vec::new();
    let mut found = vec![false; wanted.len()];
    for table in crate::query_execution::sqlite::read_structure(profile, |table| position(table).is_some())? {
        let mut entry = json!({ "schema": "main", "table": table.name, "kind": table.kind });
        if let Some(index) = position(&table.name) {
            found[index] = true;
            entry["columns"] = table.columns.iter().map(|(name, declared)| json!({ "name": name, "type": declared })).collect();
        } else if !wanted.is_empty() {
            continue;
        }
        listed.push(entry);
    }
    if wanted.is_empty() {
        let more = listed.len() > MAX_TABLES;
        listed.truncate(MAX_TABLES);
        return Ok(json!({ "tables": listed, "more_not_listed": more }));
    }
    let missing: Vec<&String> = wanted.iter().zip(found).filter(|(_, found)| !found).map(|(name, _)| name).collect();
    if listed.is_empty() {
        return Err(format!("There is no table of any of these names: {missing:?}. Call without tables to list those there are."));
    }
    Ok(json!({ "tables": listed, "not_found": missing }))
}

/// The tables asked for, each once.
fn asked_tables(wanted: Vec<String>) -> Result<Vec<String>, String> {
    let mut tables: Vec<String> = Vec::new();
    for table in wanted {
        let table = table.trim();
        if table.is_empty() || table.chars().count() > MAX_TABLE_NAME || table.chars().any(char::is_control) {
            return Err(String::from("Each entry of tables must be the name of a table, as this tool lists them."));
        }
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
    // Refused before the user is asked to allow something that cannot be done.
    if !wanted.is_empty() && find(context, &input.name)?.1.connection_type != ConnectionType::Sqlite {
        return Err(String::from("Columns can only be read from SQLite databases. For this connection only schema names can be read: call without tables."));
    }
    let wants = if wanted.is_empty() { "read the names of tables or schemas of" } else { "read the names and types of columns in" };
    let asked = wanted.clone();
    let mut action = on_connection(context, &input.name, "Allow browsing the database?", "Allow Browsing", wants, move |profile| tables(&profile, &wanted))?;
    if !asked.is_empty() {
        let mut description = std::mem::take(&mut action.preview.description);
        description.pop();
        description.push(text(if asked.len() == 1 { ", for the table " } else { ", for the tables " }));
        for (index, table) in asked.into_iter().enumerate() {
            if index > 0 {
                description.push(text(", "));
            }
            description.push(name(table));
        }
        description.push(text("."));
        action.preview.description = description;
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
            "description": "Names of tables whose columns to read, SQLite only. Ask for all you need in one call. Leave out to list the tables or schemas." });
        object(properties, &["name"])
    };
    vec![
        Tool::act(
            ToolSpec::view("get_connection", Area::Connections, "Read the settings of a connection. Passwords and other sensitive values stay hidden.", "Returns the settings of a connection. Sensitive values are redacted.", object(named(), &["name"])).gated(),
            get_connection,
        ),
        Tool::act(
            ToolSpec::view("browse_database_schema", Area::Connections, "Connect to a database and read the names and types of its tables and columns.", "SQLite: without tables, lists all tables and views; with tables, gives the columns of each of those with their declared types (empty when none was declared), several at once. Other databases: only schema names, and tables must be left out. No data. The connection's own settings are read with get_connection.", browse_input).gated(),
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

    #[test]
    fn the_columns_of_several_tables_are_read_at_once() {
        let path = std::env::temp_dir().join(format!("akhsia-browse-{}.db", uuid::Uuid::new_v4()));
        rusqlite::Connection::open(&path).unwrap().execute_batch("create table orders (id integer, total real); create table people (name text); create table other (x text); create view totals as select total, 1 as one from orders;").unwrap();
        let mut profile: ConnectionProfile = serde_json::from_value(json!({ "id": 1, "name": "Local", "description": null, "connection_type": "sqlite", "driver_name": "SQLite", "fields": [] })).unwrap();
        profile.fields.push(ConnectionFieldValue { key: "database_file".into(), label: "File".into(), value: path.display().to_string(), required: true, mask_in_ui: false, exclude_from_export: false });

        let all = tables(&profile, &[]).unwrap();
        assert_eq!(all["tables"].as_array().unwrap().len(), 4);
        assert_eq!((&all["tables"][0]["kind"], &all["tables"][3]["kind"]), (&json!("table"), &json!("view")));
        assert!(all["tables"][0].get("columns").is_none());

        let some = tables(&profile, &names(&["People", "orders", "missing"])).unwrap();
        let described: Vec<&str> = some["tables"].as_array().unwrap().iter().map(|table| table["table"].as_str().unwrap()).collect();
        assert_eq!(described, ["orders", "people"]);
        assert_eq!(some["tables"][0]["columns"], json!([{ "name": "id", "type": "INTEGER" }, { "name": "total", "type": "REAL" }]));
        let view = tables(&profile, &names(&["totals"])).unwrap();
        assert_eq!(view["tables"][0]["columns"], json!([{ "name": "total", "type": "REAL" }, { "name": "one", "type": "" }]));
        assert_eq!(some["not_found"], json!(["missing"]));

        let none = tables(&profile, &names(&["missing", "gone"])).unwrap_err();
        assert!(none.contains("missing") && none.contains("gone"), "{none}");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_call_asks_for_each_table_once_and_not_for_too_many() {
        assert_eq!(asked_tables(names(&[" Orders ", "orders", "people"])).unwrap(), ["Orders", "people"]);
        let many: Vec<String> = (0..=MAX_DESCRIBED).map(|index| format!("t{index}")).collect();
        assert!(asked_tables(many.clone()).is_err());
        assert_eq!(asked_tables(many[1..].to_vec()).unwrap().len(), MAX_DESCRIBED);
        for bad in ["", "  ", "a\nb", &"x".repeat(MAX_TABLE_NAME + 1)] {
            assert!(asked_tables(names(&[bad])).is_err(), "{bad:?}");
        }
    }
}
