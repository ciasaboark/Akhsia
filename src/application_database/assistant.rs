//! What the optional AI assistant keeps: its connections and their secrets, its preferences, the tokens used, and the
//! audit log.
//!
//! The assistant's preferences live here and not in the preferences file, so that nothing that reads or writes
//! ordinary settings can reach them.
//!
//! Secrets are stored as plain text for now, in a table of their own so that moving them to the system's keyring only
//! has to replace that table. The database is readable by its owner only.

use std::path::Path;

use akhsia_ai::connection::{Deployment, Connection, ConnectionDefaults, ConnectionKind, Secret};
use akhsia_ai::limits::{CallLimits, TokenLimits, TokenTotals};
use akhsia_ai::model::{ReasoningLevel, Usage};
use akhsia_ai::provider::ModelInfo;
use akhsia_ai::tools::{ToolSwitches, UsageKind};
use chrono::{Datelike, Months, NaiveDate};
use sea_orm::{ConnectionTrait, DbBackend, DbErr, QueryResult, Statement, TransactionTrait, Value};
use sea_orm_migration::prelude::*;
use serde::{Deserialize, Serialize};

use super::ApplicationDatabase;

/// How long the audit log is kept, in months.
pub(crate) const AUDIT_RETENTION_MONTHS: u32 = 3;
/// How long token usage is kept, in months.
pub(crate) const USAGE_RETENTION_MONTHS: u32 = 6;

const HOST_KEY: &str = "chatgpt.host_id";
const PREFERENCES_KEY: &str = "preferences";
const DAY_FORMAT: &str = "%Y-%m-%d";

/// The tables of the assistant.
pub(super) struct AssistantSchema;

impl MigrationName for AssistantSchema {
    fn name(&self) -> &str {
        "m20261203_000003_assistant"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for AssistantSchema {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for sql in [
            "CREATE TABLE ai_connections (id TEXT PRIMARY KEY NOT NULL, kind TEXT NOT NULL, name TEXT NOT NULL DEFAULT '', base_url TEXT, account TEXT, default_model TEXT, default_reasoning TEXT, show_thinking INTEGER NOT NULL DEFAULT 0 CHECK(show_thinking IN (0,1)), daily_limit INTEGER, monthly_limit INTEGER, models_json TEXT NOT NULL DEFAULT '[]', created_at INTEGER NOT NULL)",
            // Only Ollama and OpenAI Compatible may be set up more than once, and then under different names.
            "CREATE UNIQUE INDEX ai_connections_single ON ai_connections(kind) WHERE kind <> 'ollama'",
            "CREATE UNIQUE INDEX ai_connections_name ON ai_connections(lower(trim(name))) WHERE kind = 'ollama'",
            "CREATE TABLE ai_secrets (connection_id TEXT PRIMARY KEY NOT NULL REFERENCES ai_connections(id) ON DELETE CASCADE, api_key TEXT, access_token TEXT, refresh_token TEXT, expires_at INTEGER, client_id TEXT)",
            "CREATE TABLE ai_settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL)",
            // Kept when its connection is removed; retention clears it in time.
            "CREATE TABLE ai_usage (connection_id TEXT NOT NULL, day TEXT NOT NULL, kind TEXT NOT NULL, input INTEGER NOT NULL, output INTEGER NOT NULL, cache_read INTEGER NOT NULL, cache_write INTEGER NOT NULL, PRIMARY KEY (connection_id, day, kind))",
            "CREATE TABLE ai_audit (id INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL, conversation TEXT NOT NULL, event TEXT NOT NULL, connection TEXT NOT NULL DEFAULT '', model TEXT NOT NULL DEFAULT '', tool TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT '', content TEXT NOT NULL DEFAULT '')",
            "CREATE INDEX ai_audit_at ON ai_audit(at)",
        ] {
            manager.get_connection().execute_unprepared(sql).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for table in ["ai_audit", "ai_usage", "ai_settings", "ai_secrets", "ai_connections"] {
            manager.get_connection().execute_unprepared(&format!("DROP TABLE {table}")).await?;
        }
        Ok(())
    }
}

/// What the assistant changed, so that it can be taken back.
pub(super) struct AssistantChanges;

impl MigrationName for AssistantChanges {
    fn name(&self) -> &str {
        "m20261203_000004_assistant_changes"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for AssistantChanges {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for sql in [
            "CREATE TABLE ai_changes (id TEXT PRIMARY KEY NOT NULL, at INTEGER NOT NULL, conversation TEXT NOT NULL, tool TEXT NOT NULL, label TEXT NOT NULL, change_json TEXT NOT NULL, reverted INTEGER NOT NULL DEFAULT 0 CHECK(reverted IN (0,1)))",
            "CREATE INDEX ai_changes_at ON ai_changes(at)",
        ] {
            manager.get_connection().execute_unprepared(sql).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.get_connection().execute_unprepared("DROP TABLE ai_changes").await.map(drop)
    }
}

/// Several connections of the OpenAI Compatible kind may exist too, each under its own name.
pub(super) struct AssistantKinds;

/// Azure OpenAI resources, each with the deployments the user named in it. Several may exist, each under its own name.
pub(super) struct AssistantAzureOpenAi;

impl MigrationName for AssistantAzureOpenAi {
    fn name(&self) -> &str {
        "m20261210_000006_assistant_azure_openai"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for AssistantAzureOpenAi {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for sql in [
            "ALTER TABLE ai_connections ADD COLUMN deployments_json TEXT NOT NULL DEFAULT '[]'",
            "DROP INDEX ai_connections_single",
            "DROP INDEX ai_connections_name",
            "CREATE UNIQUE INDEX ai_connections_single ON ai_connections(kind) WHERE kind NOT IN ('ollama', 'openai_compatible', 'azure_openai')",
            "CREATE UNIQUE INDEX ai_connections_name ON ai_connections(kind, lower(trim(name))) WHERE kind IN ('ollama', 'openai_compatible', 'azure_openai')",
        ] {
            manager.get_connection().execute_unprepared(sql).await?;
        }
        Ok(())
    }

    /// The deployments column is left in place, as an older version ignores it.
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for sql in [
            "DROP INDEX ai_connections_single",
            "DROP INDEX ai_connections_name",
            "CREATE UNIQUE INDEX ai_connections_single ON ai_connections(kind) WHERE kind NOT IN ('ollama', 'openai_compatible')",
            "CREATE UNIQUE INDEX ai_connections_name ON ai_connections(kind, lower(trim(name))) WHERE kind IN ('ollama', 'openai_compatible')",
        ] {
            manager.get_connection().execute_unprepared(sql).await?;
        }
        Ok(())
    }
}

impl MigrationName for AssistantKinds {
    fn name(&self) -> &str {
        "m20261206_000005_assistant_kinds"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for AssistantKinds {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for sql in [
            "DROP INDEX ai_connections_single",
            "DROP INDEX ai_connections_name",
            "CREATE UNIQUE INDEX ai_connections_single ON ai_connections(kind) WHERE kind NOT IN ('ollama', 'openai_compatible')",
            "CREATE UNIQUE INDEX ai_connections_name ON ai_connections(kind, lower(trim(name))) WHERE kind IN ('ollama', 'openai_compatible')",
        ] {
            manager.get_connection().execute_unprepared(sql).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for sql in [
            "DROP INDEX ai_connections_single",
            "DROP INDEX ai_connections_name",
            "CREATE UNIQUE INDEX ai_connections_single ON ai_connections(kind) WHERE kind <> 'ollama'",
            "CREATE UNIQUE INDEX ai_connections_name ON ai_connections(lower(trim(name))) WHERE kind = 'ollama'",
        ] {
            manager.get_connection().execute_unprepared(sql).await?;
        }
        Ok(())
    }
}

/// Makes the database and its backups readable by their owner only, as they hold secrets and what was said to the
/// assistant. Windows keeps a user's application data from other users already.
#[cfg(unix)]
pub(super) fn protect_files(directory: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let restrict = |path: &Path, mode: u32| {
        if path.exists()
            && let Err(error) = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
        {
            log::warn!("Unable to restrict access to the application database: {:?}", error.kind());
        }
    };
    for name in ["application.sqlite", "application.sqlite-wal", "application.sqlite-shm"] {
        restrict(&directory.join(name), 0o600);
    }
    restrict(&directory.join("backups"), 0o700);
}

#[cfg(not(unix))]
pub(super) fn protect_files(_: &Path) {}

/// The settings of the assistant as a whole. It is off until the user turns it on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct AssistantPreferences {
    pub(crate) enabled: bool,
    /// The connection and model used after a restart.
    pub(crate) preferred_connection: Option<String>,
    pub(crate) preferred_model: Option<String>,
    /// What was used last, for the next start when nothing is preferred.
    pub(crate) last_connection: Option<String>,
    pub(crate) last_model: Option<String>,
    pub(crate) calls: CallLimits,
    pub(crate) tools: ToolSwitches,
    /// Whether a request for approval may offer to remember it for a short while.
    pub(crate) remember_approvals: bool,
    /// Whether the chat shows when each message was written.
    pub(crate) show_timestamps: bool,
    /// Whether the chat shows how long responses, tools and whole turns took.
    pub(crate) show_durations: bool,
}

/// One change the assistant made. The values before and after are kept as JSON, and hold no secrets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecordedChange {
    pub(crate) id: String,
    /// Milliseconds since the Unix epoch.
    pub(crate) at: i64,
    pub(crate) conversation: String,
    pub(crate) tool: String,
    pub(crate) label: String,
    pub(crate) change_json: String,
    pub(crate) reverted: bool,
}

/// A connection with what was last learned about its models.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StoredConnection {
    pub(crate) connection: Connection,
    pub(crate) models: Vec<ModelInfo>,
}

/// The secrets of one connection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StoredSecrets {
    pub(crate) api_key: Secret,
    pub(crate) access_token: Secret,
    pub(crate) refresh_token: Secret,
    /// When the access token stops working, in seconds since 1970.
    pub(crate) expires_at: Option<i64>,
    /// The identifier OpenAI issued to this installation for the account.
    pub(crate) client_id: Option<String>,
}

impl StoredSecrets {
    /// Tells the log of these secrets, so that they are replaced wherever they turn up.
    pub(crate) fn remember(&self) {
        for secret in [&self.api_key, &self.access_token, &self.refresh_token] {
            crate::redaction::remember(secret.expose());
        }
    }
}

/// One entry of the audit log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AuditEntry {
    pub(crate) id: i64,
    /// Milliseconds since 1970.
    pub(crate) at: i64,
    pub(crate) conversation: String,
    pub(crate) event: String,
    /// The title the connection had at the time.
    pub(crate) connection: String,
    pub(crate) model: String,
    pub(crate) tool: String,
    pub(crate) status: String,
    pub(crate) content: String,
}

/// Which entries of the audit log to list. Empty fields do not restrict.
#[derive(Clone, Debug, Default)]
pub(crate) struct AuditFilter {
    /// Milliseconds since 1970, inclusive.
    pub(crate) since: Option<i64>,
    pub(crate) connection: Option<String>,
    pub(crate) event: Option<String>,
    /// Looked for in the content and the tool name, ignoring the case of ASCII letters.
    pub(crate) search: String,
    pub(crate) limit: u32,
}

/// The tokens of one day and kind of work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DayUsage {
    pub(crate) day: NaiveDate,
    pub(crate) kind: UsageKind,
    pub(crate) tokens: u64,
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn to_i64(value: u64) -> i64 {
    <i64 as TryFrom<u64>>::try_from(value).unwrap_or(i64::MAX)
}

fn to_u64(value: i64) -> u64 {
    <u64 as TryFrom<i64>>::try_from(value).unwrap_or(0)
}

fn read_connection(row: &QueryResult) -> Result<Option<StoredConnection>, DbErr> {
    let kind: String = row.try_get("", "kind")?;
    // A kind written by a newer version is left alone.
    let Some(kind) = ConnectionKind::from_id(&kind) else { return Ok(None) };
    let limit = |name: &str| -> Result<Option<u64>, DbErr> { Ok(row.try_get::<Option<i64>>("", name)?.map(to_u64)) };
    let connection = Connection {
        id: row.try_get("", "id")?,
        kind,
        name: row.try_get("", "name")?,
        base_url: row.try_get("", "base_url")?,
        account: row.try_get("", "account")?,
        defaults: ConnectionDefaults {
            model: row.try_get("", "default_model")?,
            reasoning: row.try_get::<Option<String>>("", "default_reasoning")?.and_then(|id| ReasoningLevel::from_id(&id)),
            show_thinking: row.try_get::<i64>("", "show_thinking")? != 0,
        },
        limits: TokenLimits { daily: limit("daily_limit")?, monthly: limit("monthly_limit")? },
        deployments: serde_json::from_str(&row.try_get::<String>("", "deployments_json")?).unwrap_or_default(),
    };
    let models: String = row.try_get("", "models_json")?;
    Ok(Some(StoredConnection { connection, models: serde_json::from_str(&models).unwrap_or_default() }))
}

impl ApplicationDatabase {
    async fn ai_execute(&self, sql: &str, values: Vec<Value>) -> Result<u64, String> {
        self.connection
            .execute_raw(Statement::from_sql_and_values(DbBackend::Sqlite, sql, values))
            .await
            .map(|result| result.rows_affected())
            .map_err(text)
    }

    async fn ai_query(&self, sql: &str, values: Vec<Value>) -> Result<Vec<QueryResult>, String> {
        self.connection.query_all_raw(Statement::from_sql_and_values(DbBackend::Sqlite, sql, values)).await.map_err(text)
    }

    pub(crate) async fn ai_preferences(&self) -> Result<AssistantPreferences, String> {
        let rows = self.ai_query("SELECT value FROM ai_settings WHERE key = ?", vec![PREFERENCES_KEY.into()]).await?;
        match rows.first() {
            Some(row) => serde_json::from_str(&row.try_get::<String>("", "value").map_err(text)?).map_err(text),
            None => Ok(AssistantPreferences::default()),
        }
    }

    pub(crate) async fn save_ai_preferences(&self, preferences: &AssistantPreferences) -> Result<(), String> {
        let json = serde_json::to_string(preferences).map_err(text)?;
        self.ai_execute(
            "INSERT INTO ai_settings(key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            vec![PREFERENCES_KEY.into(), json.into()],
        )
        .await
        .map(drop)
    }

    /// The connections, in the order they were added.
    pub(crate) async fn ai_connections(&self) -> Result<Vec<StoredConnection>, String> {
        let rows = self.ai_query("SELECT * FROM ai_connections ORDER BY created_at, rowid", Vec::new()).await?;
        rows.iter().filter_map(|row| read_connection(row).map_err(text).transpose()).collect()
    }

    /// Adds or updates a connection, and with `secrets` replaces its secrets, together.
    pub(crate) async fn save_ai_connection(
        &self,
        connection: &Connection,
        secrets: Option<&StoredSecrets>,
        now: i64,
    ) -> Result<(), String> {
        let others: Vec<Connection> = self.ai_connections().await?.into_iter().map(|stored| stored.connection).collect();
        connection.validate(&others)?;
        let transaction = self.connection.begin().await.map_err(text)?;
        let limit = |limit: Option<u64>| -> Value { limit.map(to_i64).into() };
        transaction
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "INSERT INTO ai_connections(id, kind, name, base_url, account, default_model, default_reasoning, show_thinking, daily_limit, monthly_limit, deployments_json, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, base_url = excluded.base_url, account = excluded.account, default_model = excluded.default_model, default_reasoning = excluded.default_reasoning, show_thinking = excluded.show_thinking, daily_limit = excluded.daily_limit, monthly_limit = excluded.monthly_limit, deployments_json = excluded.deployments_json",
                [
                    connection.id.clone().into(),
                    connection.kind.id().into(),
                    connection.name.trim().into(),
                    connection.base_url.clone().into(),
                    connection.account.clone().into(),
                    connection.defaults.model.clone().into(),
                    connection.defaults.reasoning.map(|level| level.id().to_owned()).into(),
                    i64::from(connection.defaults.show_thinking).into(),
                    limit(connection.limits.daily),
                    limit(connection.limits.monthly),
                    serde_json::to_string(&connection.deployments).map_err(text)?.into(),
                    now.into(),
                ],
            ))
            .await
            .map_err(text)?;
        if let Some(secrets) = secrets {
            secrets.remember();
            let secret = |secret: &Secret| -> Value { (!secret.is_empty()).then(|| secret.expose().to_owned()).into() };
            transaction
                .execute_raw(Statement::from_sql_and_values(
                    DbBackend::Sqlite,
                    "INSERT INTO ai_secrets(connection_id, api_key, access_token, refresh_token, expires_at, client_id) VALUES (?, ?, ?, ?, ?, ?) \
                     ON CONFLICT(connection_id) DO UPDATE SET api_key = excluded.api_key, access_token = excluded.access_token, refresh_token = excluded.refresh_token, expires_at = excluded.expires_at, client_id = excluded.client_id",
                    [
                        connection.id.clone().into(),
                        secret(&secrets.api_key),
                        secret(&secrets.access_token),
                        secret(&secrets.refresh_token),
                        secrets.expires_at.into(),
                        secrets.client_id.clone().into(),
                    ],
                ))
                .await
                .map_err(text)?;
        }
        transaction.commit().await.map_err(text)
    }

    pub(crate) async fn set_ai_models(&self, id: &str, models: &[ModelInfo]) -> Result<(), String> {
        let json = serde_json::to_string(models).map_err(text)?;
        self.ai_execute("UPDATE ai_connections SET models_json = ? WHERE id = ?", vec![json.into(), id.into()]).await.map(drop)
    }

    /// Removes a connection and its secrets.
    pub(crate) async fn delete_ai_connection(&self, id: &str) -> Result<(), String> {
        self.ai_execute("DELETE FROM ai_connections WHERE id = ?", vec![id.into()]).await.map(drop)
    }

    pub(crate) async fn ai_secrets(&self, id: &str) -> Result<StoredSecrets, String> {
        let rows = self.ai_query("SELECT * FROM ai_secrets WHERE connection_id = ?", vec![id.into()]).await?;
        let Some(row) = rows.first() else { return Ok(StoredSecrets::default()) };
        let secret = |name: &str| -> Result<Secret, String> {
            Ok(Secret::new(row.try_get::<Option<String>>("", name).map_err(text)?.unwrap_or_default()))
        };
        let secrets = StoredSecrets {
            api_key: secret("api_key")?,
            access_token: secret("access_token")?,
            refresh_token: secret("refresh_token")?,
            expires_at: row.try_get("", "expires_at").map_err(text)?,
            client_id: row.try_get("", "client_id").map_err(text)?,
        };
        secrets.remember();
        Ok(secrets)
    }

    /// Replaces the tokens of a connection, unless somebody else replaced or removed `old` meanwhile.
    pub(crate) async fn replace_ai_tokens(&self, id: &str, old: &Secret, secrets: &StoredSecrets) -> Result<(), String> {
        secrets.remember();
        let secret = |secret: &Secret| -> Value { (!secret.is_empty()).then(|| secret.expose().to_owned()).into() };
        self.ai_execute(
            "UPDATE ai_secrets SET access_token = ?, refresh_token = ?, expires_at = ? WHERE connection_id = ? AND refresh_token = ?",
            vec![secret(&secrets.access_token), secret(&secrets.refresh_token), secrets.expires_at.into(), id.into(), old.expose().into()],
        )
        .await
        .map(drop)
    }

    /// A random identifier of this installation, made the first time it is asked for. It says nothing about the user.
    pub(crate) async fn ai_host_id(&self) -> Result<String, String> {
        let made = format!("urn:uuid:{}", uuid::Uuid::new_v4());
        self.ai_execute("INSERT INTO ai_settings(key, value) VALUES (?, ?) ON CONFLICT(key) DO NOTHING", vec![HOST_KEY.into(), made.into()]).await?;
        let rows = self.ai_query("SELECT value FROM ai_settings WHERE key = ?", vec![HOST_KEY.into()]).await?;
        rows.first().ok_or_else(|| String::from("This installation has no identifier."))?.try_get("", "value").map_err(text)
    }

    pub(crate) async fn add_ai_usage(&self, connection: &str, day: NaiveDate, kind: UsageKind, usage: Usage) -> Result<(), String> {
        self.ai_execute(
            "INSERT INTO ai_usage(connection_id, day, kind, input, output, cache_read, cache_write) VALUES (?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(connection_id, day, kind) DO UPDATE SET input = input + excluded.input, output = output + excluded.output, cache_read = cache_read + excluded.cache_read, cache_write = cache_write + excluded.cache_write",
            vec![
                connection.into(),
                day.format(DAY_FORMAT).to_string().into(),
                kind.id().into(),
                to_i64(usage.input).into(),
                to_i64(usage.output).into(),
                to_i64(usage.cache_read).into(),
                to_i64(usage.cache_write).into(),
            ],
        )
        .await
        .map(drop)
    }

    /// The tokens a connection used on `today` and in its calendar month.
    pub(crate) async fn ai_usage_totals(&self, connection: &str, today: NaiveDate) -> Result<TokenTotals, String> {
        let first = today.with_day(1).unwrap_or(today);
        let day = today.format(DAY_FORMAT).to_string();
        let rows = self
            .ai_query(
                "SELECT COALESCE(SUM(input + output + cache_read + cache_write), 0) AS month, \
                 COALESCE(SUM(CASE WHEN day = ? THEN input + output + cache_read + cache_write ELSE 0 END), 0) AS today \
                 FROM ai_usage WHERE connection_id = ? AND day >= ? AND day <= ?",
                vec![day.clone().into(), connection.into(), first.format(DAY_FORMAT).to_string().into(), day.into()],
            )
            .await?;
        let Some(row) = rows.first() else { return Ok(TokenTotals::default()) };
        Ok(TokenTotals {
            today: to_u64(row.try_get("", "today").map_err(text)?),
            this_month: to_u64(row.try_get("", "month").map_err(text)?),
        })
    }

    /// The usage of a connection from `since`, by day and kind of work, oldest first.
    pub(crate) async fn ai_usage_days(&self, connection: &str, since: NaiveDate) -> Result<Vec<DayUsage>, String> {
        let rows = self
            .ai_query(
                "SELECT day, kind, input + output + cache_read + cache_write AS tokens FROM ai_usage WHERE connection_id = ? AND day >= ? ORDER BY day, kind",
                vec![connection.into(), since.format(DAY_FORMAT).to_string().into()],
            )
            .await?;
        let mut days = Vec::new();
        for row in rows {
            let day: String = row.try_get("", "day").map_err(text)?;
            let kind: String = row.try_get("", "kind").map_err(text)?;
            if let (Ok(day), Some(kind)) = (NaiveDate::parse_from_str(&day, DAY_FORMAT), UsageKind::from_id(&kind)) {
                days.push(DayUsage { day, kind, tokens: to_u64(row.try_get("", "tokens").map_err(text)?) });
            }
        }
        Ok(days)
    }

    pub(crate) async fn add_ai_audit(&self, entry: &AuditEntry) -> Result<(), String> {
        self.ai_execute(
            "INSERT INTO ai_audit(at, conversation, event, connection, model, tool, status, content) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            vec![
                entry.at.into(),
                entry.conversation.clone().into(),
                entry.event.clone().into(),
                entry.connection.clone().into(),
                entry.model.clone().into(),
                entry.tool.clone().into(),
                entry.status.clone().into(),
                entry.content.clone().into(),
            ],
        )
        .await
        .map(drop)
    }

    /// The entries that match, newest first.
    pub(crate) async fn ai_audit(&self, filter: &AuditFilter) -> Result<Vec<AuditEntry>, String> {
        let mut clauses = vec!["1 = 1"];
        let mut values: Vec<Value> = Vec::new();
        if let Some(since) = filter.since {
            clauses.push("at >= ?");
            values.push(since.into());
        }
        if let Some(connection) = &filter.connection {
            clauses.push("connection = ?");
            values.push(connection.clone().into());
        }
        if let Some(event) = &filter.event {
            clauses.push("event = ?");
            values.push(event.clone().into());
        }
        if !filter.search.is_empty() {
            clauses.push("(instr(lower(content), lower(?)) > 0 OR instr(lower(tool), lower(?)) > 0)");
            values.push(filter.search.clone().into());
            values.push(filter.search.clone().into());
        }
        values.push(i64::from(Ord::max(filter.limit, 1)).into());
        let sql = format!("SELECT * FROM ai_audit WHERE {} ORDER BY at DESC, id DESC LIMIT ?", clauses.join(" AND "));
        let rows = self.ai_query(&sql, values).await?;
        rows.iter()
            .map(|row| {
                let get = |name: &str| row.try_get::<String>("", name).map_err(text);
                Ok(AuditEntry {
                    id: row.try_get("", "id").map_err(text)?,
                    at: row.try_get("", "at").map_err(text)?,
                    conversation: get("conversation")?,
                    event: get("event")?,
                    connection: get("connection")?,
                    model: get("model")?,
                    tool: get("tool")?,
                    status: get("status")?,
                    content: get("content")?,
                })
            })
            .collect()
    }

    pub(crate) async fn add_ai_change(&self, change: &RecordedChange) -> Result<(), String> {
        self.ai_execute(
            "INSERT INTO ai_changes(id, at, conversation, tool, label, change_json, reverted) VALUES (?, ?, ?, ?, ?, ?, ?)",
            vec![
                change.id.clone().into(),
                change.at.into(),
                change.conversation.clone().into(),
                change.tool.clone().into(),
                change.label.clone().into(),
                change.change_json.clone().into(),
                i32::from(change.reverted).into(),
            ],
        )
        .await
        .map(drop)
    }

    /// The records of changes, newest first.
    pub(crate) async fn ai_changes(&self, limit: u32) -> Result<Vec<RecordedChange>, String> {
        let rows = self.ai_query("SELECT * FROM ai_changes ORDER BY at DESC, rowid DESC LIMIT ?", vec![i64::from(limit).into()]).await?;
        rows.iter().map(recorded_change).collect()
    }

    /// The records with these ids, newest first.
    pub(crate) async fn ai_changes_by_id(&self, ids: &[String]) -> Result<Vec<RecordedChange>, String> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let marks = vec!["?"; ids.len()].join(", ");
        let values = ids.iter().map(|id| id.clone().into()).collect();
        let rows = self.ai_query(&format!("SELECT * FROM ai_changes WHERE id IN ({marks}) ORDER BY at DESC, rowid DESC"), values).await?;
        rows.iter().map(recorded_change).collect()
    }

    pub(crate) async fn set_ai_change_reverted(&self, id: &str) -> Result<(), String> {
        self.ai_execute("UPDATE ai_changes SET reverted = 1 WHERE id = ?", vec![id.into()]).await.map(drop)
    }

    pub(crate) async fn clear_ai_audit(&self) -> Result<(), String> {
        self.ai_execute("DELETE FROM ai_audit", Vec::new()).await?;
        self.ai_execute("DELETE FROM ai_changes", Vec::new()).await?;
        // Gives the space back, so that what was cleared does not stay in the file.
        self.ai_execute("VACUUM", Vec::new()).await.map(drop)
    }

    /// Removes what is older than it is kept for.
    pub(crate) async fn prune_ai(&self, now_ms: i64, today: NaiveDate) -> Result<(), String> {
        let before = |months: u32| today.checked_sub_months(Months::new(months)).unwrap_or(today);
        let day_start = |day: NaiveDate| day.and_time(chrono::NaiveTime::MIN).and_utc().timestamp_millis();
        // As much time before now as the date is before today.
        let audit_cutoff = now_ms - (day_start(today) - day_start(before(AUDIT_RETENTION_MONTHS)));
        self.ai_execute("DELETE FROM ai_audit WHERE at < ?", vec![audit_cutoff.into()]).await?;
        self.ai_execute("DELETE FROM ai_changes WHERE at < ?", vec![audit_cutoff.into()]).await?;
        self.ai_execute("DELETE FROM ai_usage WHERE day < ?", vec![before(USAGE_RETENTION_MONTHS).format(DAY_FORMAT).to_string().into()])
            .await
            .map(drop)
    }
}

fn recorded_change(row: &QueryResult) -> Result<RecordedChange, String> {
    let get = |name: &str| row.try_get::<String>("", name).map_err(text);
    Ok(RecordedChange {
        id: get("id")?,
        at: row.try_get("", "at").map_err(text)?,
        conversation: get("conversation")?,
        tool: get("tool")?,
        label: get("label")?,
        change_json: get("change_json")?,
        reverted: row.try_get::<i32>("", "reverted").map_err(text)? != 0,
    })
}

#[cfg(test)]
mod tests;
