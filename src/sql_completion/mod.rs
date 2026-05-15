use std::collections::BTreeSet;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Describes one database schema available to SQL completion.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SqlSchemaMetadata {
    /// Schema name as exposed by the database.
    pub(crate) name: String,
    /// Tables or views contained by this schema.
    pub(crate) tables: Vec<SqlTableMetadata>,
}

/// Describes one database table or view available to SQL completion.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SqlTableMetadata {
    /// Table or view name as exposed by the database.
    pub(crate) name: String,
    /// Columns contained by this table or view.
    pub(crate) columns: Vec<String>,
}

/// Describes database objects available to SQL completion.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SqlMetadata {
    /// Schemas visible through the selected report connection.
    pub(crate) schemas: Vec<SqlSchemaMetadata>,
}

/// Identifies the syntactic area around the SQL editor cursor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum SqlCompletionContext {
    /// Cursor is in an expression, such as SELECT, WHERE, ON, or ORDER BY.
    Expression,
    /// Cursor is in a table-source position, such as FROM or JOIN.
    TableSource,
    /// Cursor is defining a new alias after a table name or AS.
    AliasDefinition,
    /// Cursor follows a qualifier and dot, such as `alias.` or `schema.`.
    QualifiedMember { qualifier: String },
    /// Cursor context could not be identified confidently.
    Unknown,
}

/// Identifies where one completion item came from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum SqlCompletionKind {
    /// SQL keyword for the selected dialect.
    Keyword,
    /// Alias already defined in the current SQL text.
    Alias,
    /// Database schema name.
    Schema,
    /// Database table or view name.
    Table,
    /// Column name for a resolved table or alias.
    Column,
    /// Common table expression name.
    Cte,
}

/// One SQL completion option returned by the pure completion engine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SqlCompletionItem {
    /// User-facing text shown in the completion popup.
    pub(crate) label: String,
    /// Text inserted into the editor when this completion is accepted.
    pub(crate) insert_text: String,
    /// Completion source used by the UI for future grouping or icons.
    pub(crate) kind: SqlCompletionKind,
}

/// Tracks one alias visible in the current SQL statement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SqlAlias {
    /// Alias users should type in expression contexts.
    pub(crate) alias: String,
    /// Optional schema that qualifies the table.
    pub(crate) schema: Option<String>,
    /// Table name referenced by the alias.
    pub(crate) table: String,
}

/// Tracks one table source visible to expression completion.
#[derive(Clone, Debug, Eq, PartialEq)]
struct SqlSource {
    /// Optional schema that qualifies the source table.
    schema: Option<String>,
    /// Table or view name referenced by the source.
    table: String,
    /// Optional alias assigned to the source.
    alias: Option<String>,
}

impl SqlSource {
    /// Returns the SQL qualifier users should type for this source.
    fn effective_qualifier(&self) -> &str {
        self.alias.as_deref().unwrap_or(&self.table)
    }
}

/// Caches database metadata for one app session so completion stays responsive.
#[derive(Debug)]
pub(crate) struct SqlMetadataCache {
    /// Maximum age before metadata is fetched again.
    ttl: Duration,
    /// Cached metadata keyed by stable connection id.
    entries: HashMap<u64, CachedSqlMetadata>,
}

/// Stores one cached metadata value and when it was read.
#[derive(Clone, Debug)]
struct CachedSqlMetadata {
    /// Metadata returned to the SQL completion engine.
    metadata: SqlMetadata,
    /// Monotonic timestamp used for TTL checks.
    loaded_at: Instant,
}

impl SqlMetadataCache {
    /// Creates an empty metadata cache with one expiration duration.
    pub(crate) fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: HashMap::new(),
        }
    }

    /// Returns cached metadata or loads and stores a fresh copy.
    pub(crate) fn metadata_for_connection<F>(
        &mut self,
        connection_id: u64,
        load_metadata: F,
    ) -> Result<SqlMetadata, String>
    where
        F: FnOnce() -> Result<SqlMetadata, String>,
    {
        if let Some(cached_metadata) = self.entries.get(&connection_id) {
            if cached_metadata.loaded_at.elapsed() <= self.ttl {
                return Ok(cached_metadata.metadata.clone());
            }
        }

        let metadata = load_metadata()?;
        self.entries.insert(
            connection_id,
            CachedSqlMetadata {
                metadata: metadata.clone(),
                loaded_at: Instant::now(),
            },
        );
        Ok(metadata)
    }

    /// Clears every cached metadata entry, usually after connection edits.
    pub(crate) fn invalidate_all(&mut self) {
        self.entries.clear();
    }
}

/// Returns completion items for one SQL editor cursor position.
pub(crate) fn complete_sql(
    sql_variant: &str,
    sql_text: &str,
    cursor_char_offset: usize,
    metadata: Option<&SqlMetadata>,
) -> Vec<SqlCompletionItem> {
    let completion_input = completion_input_at(sql_text, cursor_char_offset);
    let context = detect_completion_context(sql_text, cursor_char_offset);
    let sources = extract_sql_sources(sql_text);
    let aliases = aliases_from_sources(&sources);
    let ctes = extract_cte_names(sql_text);
    let mut items = Vec::new();

    match context {
        SqlCompletionContext::TableSource => {
            items.extend(table_source_completions(
                metadata,
                &ctes,
                completion_input.qualifier.as_deref(),
                &completion_input.prefix,
            ));
            items.extend(keyword_completions(
                sql_variant,
                &completion_input.prefix,
                &["SELECT", "WITH"],
            ));
        }
        SqlCompletionContext::QualifiedMember { qualifier } => {
            items.extend(qualified_member_completions(
                metadata,
                &sources,
                &qualifier,
                &completion_input.prefix,
            ));
        }
        SqlCompletionContext::AliasDefinition => {
            /*
             * Alias definitions should not offer existing aliases; accepting
             * one would usually create a duplicate or confusing alias.
             */
            items.extend(keyword_completions(
                sql_variant,
                &completion_input.prefix,
                &["AS"],
            ));
        }
        SqlCompletionContext::Expression | SqlCompletionContext::Unknown => {
            items.extend(alias_completions(&aliases, &completion_input.prefix));
            items.extend(source_qualifier_completions(
                &sources,
                &completion_input.prefix,
            ));
            items.extend(visible_source_column_completions(
                metadata,
                &sources,
                &completion_input.prefix,
            ));
            if let Some(metadata) = metadata {
                items.extend(schema_completions(metadata, &completion_input.prefix));
            }
            items.extend(keyword_completions(
                sql_variant,
                &completion_input.prefix,
                &[],
            ));
        }
    }

    dedupe_completion_items(items)
        .into_iter()
        .take(12)
        .collect()
}

/// Detects the SQL completion context at one cursor character offset.
pub(crate) fn detect_completion_context(
    sql_text: &str,
    cursor_char_offset: usize,
) -> SqlCompletionContext {
    let input = completion_input_at(sql_text, cursor_char_offset);
    if let Some(qualifier) = input.qualifier {
        return SqlCompletionContext::QualifiedMember { qualifier };
    }

    let before_prefix = slice_to_char(sql_text, input.prefix_start_char);
    let tokens = sql_words(before_prefix);
    let Some(last_token) = tokens.last().map(|value| value.to_ascii_lowercase()) else {
        return SqlCompletionContext::Unknown;
    };

    if matches!(last_token.as_str(), "from" | "join" | "update" | "into") {
        return SqlCompletionContext::TableSource;
    }

    if last_token == "as" && previous_token_is_table_source(&tokens) {
        return SqlCompletionContext::AliasDefinition;
    }

    if looks_like_alias_definition_without_as(&tokens) {
        return SqlCompletionContext::AliasDefinition;
    }

    SqlCompletionContext::Expression
}

/// Extracts table aliases from FROM/JOIN clauses using a tolerant scanner.
pub(crate) fn extract_sql_aliases(sql_text: &str) -> Vec<SqlAlias> {
    aliases_from_sources(&extract_sql_sources(sql_text))
}

/// Extracts visible table sources from FROM/JOIN clauses using a tolerant scanner.
fn extract_sql_sources(sql_text: &str) -> Vec<SqlSource> {
    let tokens = sql_words(sql_text);
    let mut sources = Vec::new();
    let mut index = 0;

    while index < tokens.len() {
        let token = tokens[index].to_ascii_lowercase();
        if token != "from" && token != "join" {
            index += 1;
            continue;
        }

        let Some(table_token) = tokens.get(index + 1) else {
            index += 1;
            continue;
        };

        if is_sql_subquery_start(table_token) {
            index += 1;
            continue;
        }

        let (schema, table) = split_schema_table_name(table_token);
        let alias_index = if tokens
            .get(index + 2)
            .is_some_and(|candidate| candidate.eq_ignore_ascii_case("as"))
        {
            index + 3
        } else {
            index + 2
        };

        let alias = tokens
            .get(alias_index)
            .filter(|alias| is_alias_token(alias))
            .cloned();

        sources.push(SqlSource {
            schema,
            table,
            alias,
        });

        index += 1;
    }

    sources
}

/// Builds alias records from sources that explicitly define an alias.
fn aliases_from_sources(sources: &[SqlSource]) -> Vec<SqlAlias> {
    sources
        .iter()
        .filter_map(|source| {
            source.alias.as_ref().map(|alias| SqlAlias {
                alias: alias.clone(),
                schema: source.schema.clone(),
                table: source.table.clone(),
            })
        })
        .collect()
}

/// Returns keyword completions using the typed prefix casing style.
pub(crate) fn keyword_completions(
    sql_variant: &str,
    prefix: &str,
    extra_keywords: &[&str],
) -> Vec<SqlCompletionItem> {
    let mut keywords = sql_keywords(sql_variant);
    for keyword in extra_keywords {
        keywords.insert(keyword.to_ascii_uppercase());
    }

    keywords
        .into_iter()
        .filter(|keyword| matches_prefix(keyword, prefix))
        .map(|keyword| {
            let display = apply_completion_keyword_case(&keyword, prefix);
            SqlCompletionItem {
                label: display.clone(),
                insert_text: display,
                kind: SqlCompletionKind::Keyword,
            }
        })
        .collect()
}

/// Returns the canonical uppercase keyword seed text used by UI tests.
#[cfg(test)]
pub(crate) fn sql_keyword_seed_text(sql_variant: &str) -> String {
    sql_keywords(sql_variant)
        .into_iter()
        .collect::<Vec<_>>()
        .join("\n")
}

/// Returns whether a candidate matches the typed prefix ignoring case.
fn matches_prefix(candidate: &str, prefix: &str) -> bool {
    candidate
        .to_ascii_lowercase()
        .starts_with(&prefix.to_ascii_lowercase())
}

/// Returns whether one character can be part of a SQL completion token.
fn is_sql_completion_identifier_char(value: char) -> bool {
    value.is_ascii_alphanumeric() || value == '_'
}

/// Applies the user's current keyword casing preference to one completion.
pub(crate) fn apply_completion_keyword_case(keyword: &str, prefix: &str) -> String {
    if prefix
        .chars()
        .all(|value| !value.is_ascii_alphabetic() || value.is_ascii_lowercase())
    {
        return keyword.to_ascii_lowercase();
    }

    if prefix
        .chars()
        .all(|value| !value.is_ascii_alphabetic() || value.is_ascii_uppercase())
    {
        return keyword.to_ascii_uppercase();
    }

    if is_title_case_completion_prefix(prefix) {
        return format!(
            "{}{}",
            &keyword[..1].to_ascii_uppercase(),
            keyword[1..].to_ascii_lowercase()
        );
    }

    keyword.to_ascii_uppercase()
}

/// Returns alias completions for expression contexts.
fn alias_completions(aliases: &[SqlAlias], prefix: &str) -> Vec<SqlCompletionItem> {
    aliases
        .iter()
        .filter(|alias| matches_prefix(&alias.alias, prefix))
        .map(|alias| SqlCompletionItem {
            label: alias.alias.clone(),
            insert_text: alias.alias.clone(),
            kind: SqlCompletionKind::Alias,
        })
        .collect()
}

/// Returns visible source qualifiers for expression contexts.
fn source_qualifier_completions(sources: &[SqlSource], prefix: &str) -> Vec<SqlCompletionItem> {
    sources
        .iter()
        .filter(|source| matches_prefix(source.effective_qualifier(), prefix))
        .map(|source| SqlCompletionItem {
            label: source.effective_qualifier().to_string(),
            insert_text: source.effective_qualifier().to_string(),
            kind: if source.alias.is_some() {
                SqlCompletionKind::Alias
            } else {
                SqlCompletionKind::Table
            },
        })
        .collect()
}

/// Returns table, schema, and CTE completions for table-source contexts.
fn table_source_completions(
    metadata: Option<&SqlMetadata>,
    ctes: &[String],
    qualifier: Option<&str>,
    prefix: &str,
) -> Vec<SqlCompletionItem> {
    let mut items = Vec::new();

    if let Some(metadata) = metadata {
        if let Some(schema_name) = qualifier {
            items.extend(schema_table_completions(metadata, schema_name, prefix));
        } else {
            items.extend(schema_completions(metadata, prefix));
            items.extend(all_table_completions(metadata, prefix));
        }
    }

    if qualifier.is_none() {
        items.extend(
            ctes.iter()
                .filter(|cte| matches_prefix(cte, prefix))
                .map(|cte| SqlCompletionItem {
                    label: cte.clone(),
                    insert_text: cte.clone(),
                    kind: SqlCompletionKind::Cte,
                }),
        );
    }

    items
}

/// Returns table completions from one schema qualifier.
fn schema_table_completions(
    metadata: &SqlMetadata,
    schema_name: &str,
    prefix: &str,
) -> Vec<SqlCompletionItem> {
    metadata
        .schemas
        .iter()
        .filter(|schema| schema.name.eq_ignore_ascii_case(schema_name))
        .flat_map(|schema| {
            schema
                .tables
                .iter()
                .filter(|table| matches_prefix(&table.name, prefix))
                .map(|table| SqlCompletionItem {
                    label: table.name.clone(),
                    insert_text: table.name.clone(),
                    kind: SqlCompletionKind::Table,
                })
        })
        .collect()
}

/// Returns schema completions when a table source may be schema-qualified.
fn schema_completions(metadata: &SqlMetadata, prefix: &str) -> Vec<SqlCompletionItem> {
    metadata
        .schemas
        .iter()
        .filter(|schema| matches_prefix(&schema.name, prefix))
        .map(|schema| SqlCompletionItem {
            label: schema.name.clone(),
            insert_text: schema.name.clone(),
            kind: SqlCompletionKind::Schema,
        })
        .collect()
}

/// Returns all visible table completions without requiring a schema qualifier.
fn all_table_completions(metadata: &SqlMetadata, prefix: &str) -> Vec<SqlCompletionItem> {
    metadata
        .schemas
        .iter()
        .flat_map(|schema| {
            schema
                .tables
                .iter()
                .filter(|table| matches_prefix(&table.name, prefix))
                .map(|table| SqlCompletionItem {
                    label: table.name.clone(),
                    insert_text: table.name.clone(),
                    kind: SqlCompletionKind::Table,
                })
        })
        .collect()
}

/// Returns column or table completions after a qualifier and dot.
fn qualified_member_completions(
    metadata: Option<&SqlMetadata>,
    sources: &[SqlSource],
    qualifier: &str,
    prefix: &str,
) -> Vec<SqlCompletionItem> {
    let Some(metadata) = metadata else {
        return Vec::new();
    };

    if let Some(source) = sources
        .iter()
        .find(|source| source.effective_qualifier().eq_ignore_ascii_case(qualifier))
    {
        return source_column_completions(metadata, source, prefix);
    }

    schema_table_completions(metadata, qualifier, prefix)
}

/// Returns columns from visible sources in expression contexts.
fn visible_source_column_completions(
    metadata: Option<&SqlMetadata>,
    sources: &[SqlSource],
    prefix: &str,
) -> Vec<SqlCompletionItem> {
    let Some(metadata) = metadata else {
        return Vec::new();
    };

    sources
        .iter()
        .flat_map(|source| source_column_completions(metadata, source, prefix))
        .collect()
}

/// Returns column completions for a resolved source.
fn source_column_completions(
    metadata: &SqlMetadata,
    source: &SqlSource,
    prefix: &str,
) -> Vec<SqlCompletionItem> {
    metadata
        .schemas
        .iter()
        .filter(|schema| {
            source
                .schema
                .as_ref()
                .is_none_or(|source_schema| schema.name.eq_ignore_ascii_case(source_schema))
        })
        .flat_map(|schema| schema.tables.iter())
        .find(|table| table.name.eq_ignore_ascii_case(&source.table))
        .map(|table| {
            table
                .columns
                .iter()
                .filter(|column| matches_prefix(column, prefix))
                .map(|column| SqlCompletionItem {
                    label: column.clone(),
                    insert_text: column.clone(),
                    kind: SqlCompletionKind::Column,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Removes duplicate labels while preserving first-match priority.
fn dedupe_completion_items(items: Vec<SqlCompletionItem>) -> Vec<SqlCompletionItem> {
    let mut seen = BTreeSet::new();
    let mut deduped = Vec::new();

    for item in items {
        let key = format!("{:?}:{}", item.kind, item.label.to_ascii_lowercase());
        if seen.insert(key) {
            deduped.push(item);
        }
    }

    deduped
}

/// Captures the typed prefix and optional qualifier at the cursor.
fn completion_input_at(sql_text: &str, cursor_char_offset: usize) -> CompletionInput {
    let cursor_byte_offset = byte_offset_for_char(sql_text, cursor_char_offset);
    let before_cursor = &sql_text[..cursor_byte_offset];
    let prefix_start_byte = before_cursor
        .char_indices()
        .rev()
        .find_map(|(index, value)| {
            if is_sql_completion_identifier_char(value) {
                None
            } else {
                Some(index + value.len_utf8())
            }
        })
        .unwrap_or(0);

    let prefix = before_cursor[prefix_start_byte..].to_string();
    let before_prefix = &before_cursor[..prefix_start_byte];
    let qualifier = qualifier_before_dot(before_prefix);

    CompletionInput {
        prefix,
        prefix_start_char: before_cursor[..prefix_start_byte].chars().count(),
        qualifier,
    }
}

/// Stores parsed input around the cursor for context detection and matching.
#[derive(Clone, Debug, Eq, PartialEq)]
struct CompletionInput {
    /// Text fragment immediately before the cursor.
    prefix: String,
    /// Character offset where the current prefix starts.
    prefix_start_char: usize,
    /// Qualifier before a dot, if the cursor is completing `qualifier.prefix`.
    qualifier: Option<String>,
}

/// Returns the identifier immediately before a trailing dot.
fn qualifier_before_dot(before_prefix: &str) -> Option<String> {
    let trimmed = before_prefix.trim_end();
    let without_dot = trimmed.strip_suffix('.')?;
    let qualifier = without_dot
        .chars()
        .rev()
        .take_while(|value| is_sql_completion_identifier_char(*value))
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>();

    if qualifier.is_empty() {
        None
    } else {
        Some(qualifier)
    }
}

/// Converts a character offset into a safe byte offset.
fn byte_offset_for_char(value: &str, char_offset: usize) -> usize {
    value
        .char_indices()
        .nth(char_offset)
        .map(|(index, _)| index)
        .unwrap_or(value.len())
}

/// Returns text up to one character offset.
fn slice_to_char(value: &str, char_offset: usize) -> &str {
    &value[..byte_offset_for_char(value, char_offset)]
}

/// Tokenizes SQL-ish text for tolerant, incomplete-query scanning.
fn sql_words(sql_text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();

    for value in sql_text.chars() {
        if is_sql_completion_identifier_char(value) || value == '.' {
            current.push(value);
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
}

/// Returns whether the AS token appears after a table source target.
fn previous_token_is_table_source(tokens: &[String]) -> bool {
    let Some(as_index) = tokens.len().checked_sub(1) else {
        return false;
    };

    tokens[..as_index]
        .iter()
        .rev()
        .take(3)
        .any(|token| matches!(token.to_ascii_lowercase().as_str(), "from" | "join"))
}

/// Returns whether the token stream looks like `FROM table alias_prefix`.
fn looks_like_alias_definition_without_as(tokens: &[String]) -> bool {
    let Some(table_source_index) = tokens.len().checked_sub(2) else {
        return false;
    };

    matches!(
        tokens[table_source_index].to_ascii_lowercase().as_str(),
        "from" | "join"
    )
}

/// Returns whether one token starts a subquery rather than a table name.
fn is_sql_subquery_start(token: &str) -> bool {
    token.starts_with('(')
}

/// Splits `schema.table` into schema/table parts.
fn split_schema_table_name(token: &str) -> (Option<String>, String) {
    let mut parts = token.rsplitn(2, '.');
    let table = parts.next().unwrap_or_default().to_string();
    let schema = parts.next().map(str::to_string);
    (schema, table)
}

/// Returns whether one token is acceptable as an alias candidate.
fn is_alias_token(token: &str) -> bool {
    let lowered = token.to_ascii_lowercase();
    !matches!(
        lowered.as_str(),
        "on" | "where"
            | "join"
            | "left"
            | "right"
            | "inner"
            | "outer"
            | "full"
            | "cross"
            | "group"
            | "order"
            | "limit"
            | "union"
    )
}

/// Extracts CTE names from simple WITH clauses.
fn extract_cte_names(sql_text: &str) -> Vec<String> {
    let tokens = sql_words(sql_text);
    let mut ctes = Vec::new();

    for window in tokens.windows(2) {
        if window[0].eq_ignore_ascii_case("with") || window[0].ends_with(',') {
            if !window[1].eq_ignore_ascii_case("recursive") {
                ctes.push(window[1].trim_end_matches(',').to_string());
            }
        }
    }

    ctes
}

/// Returns whether the typed prefix looks like title-case SQL.
fn is_title_case_completion_prefix(prefix: &str) -> bool {
    let mut chars = prefix.chars().filter(|value| value.is_ascii_alphabetic());
    let Some(first_char) = chars.next() else {
        return false;
    };

    first_char.is_ascii_uppercase() && chars.all(|value| value.is_ascii_lowercase())
}

/// Returns canonical uppercase SQL keywords for one variant.
fn sql_keywords(sql_variant: &str) -> BTreeSet<String> {
    let mut keywords = BTreeSet::new();

    for keyword in generic_sql_keywords() {
        keywords.insert(keyword.to_ascii_uppercase());
    }

    for keyword in dialect_sql_keywords(sql_variant) {
        keywords.insert(keyword.to_ascii_uppercase());
    }

    keywords
}

/// Returns baseline SQL keywords shared by all supported variants.
fn generic_sql_keywords() -> &'static [&'static str] {
    &[
        "ALL",
        "ALTER",
        "AND",
        "AS",
        "ASC",
        "AVG",
        "BETWEEN",
        "BY",
        "CASE",
        "CAST",
        "COUNT",
        "CREATE",
        "CROSS",
        "DELETE",
        "DESC",
        "DISTINCT",
        "DROP",
        "ELSE",
        "END",
        "EXCEPT",
        "EXISTS",
        "FALSE",
        "FOREIGN",
        "FROM",
        "FULL",
        "GROUP",
        "HAVING",
        "IN",
        "INDEX",
        "INNER",
        "INSERT",
        "INTERSECT",
        "INTO",
        "IS",
        "JOIN",
        "KEY",
        "LEFT",
        "LIKE",
        "LIMIT",
        "MAX",
        "MIN",
        "NOT",
        "NULL",
        "OFFSET",
        "ON",
        "OR",
        "ORDER",
        "OUTER",
        "PRIMARY",
        "REFERENCES",
        "RIGHT",
        "SELECT",
        "SET",
        "SUM",
        "TABLE",
        "THEN",
        "TRUE",
        "UNION",
        "UPDATE",
        "VALUES",
        "VIEW",
        "WHEN",
        "WHERE",
        "WITH",
    ]
}

/// Returns keywords that are especially useful for one selected SQL variant.
fn dialect_sql_keywords(sql_variant: &str) -> &'static [&'static str] {
    match sql_variant {
        "Snowflake" => &[
            "ARRAY",
            "CONNECT",
            "COPY",
            "DATABASE",
            "FLATTEN",
            "ILIKE",
            "LATERAL",
            "MATCH_RECOGNIZE",
            "MERGE",
            "MINUS",
            "OBJECT",
            "PIVOT",
            "PRIOR",
            "QUALIFY",
            "RLIKE",
            "SAMPLE",
            "SCHEMA",
            "STREAM",
            "TASK",
            "TRY_CAST",
            "UNPIVOT",
            "VARIANT",
            "WAREHOUSE",
        ],
        "PostgreSQL" => &[
            "BIGSERIAL",
            "CONFLICT",
            "DO",
            "ILIKE",
            "JSONB",
            "LATERAL",
            "MATERIALIZED",
            "NOTHING",
            "OVER",
            "PARTITION",
            "RETURNING",
            "SERIAL",
            "SIMILAR",
            "UNNEST",
            "WINDOW",
        ],
        "MySQL" => &[
            "AUTO_INCREMENT",
            "DATABASES",
            "DESCRIBE",
            "DUPLICATE",
            "EXPLAIN",
            "IGNORE",
            "REPLACE",
            "SHOW",
            "UNSIGNED",
            "USE",
        ],
        "SQLite" => &[
            "ATTACH",
            "AUTOINCREMENT",
            "CONFLICT",
            "DETACH",
            "EXPLAIN",
            "GLOB",
            "PRAGMA",
            "RECURSIVE",
            "REGEXP",
            "REPLACE",
            "ROWID",
            "VACUUM",
            "WITHOUT",
        ],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::{
        SqlCompletionContext, SqlCompletionItem, SqlCompletionKind, SqlMetadata, SqlMetadataCache,
        SqlSchemaMetadata, SqlTableMetadata, complete_sql, detect_completion_context,
        extract_sql_aliases, sql_keyword_seed_text,
    };
    use std::cell::Cell;
    use std::time::Duration;

    /// Builds fake database metadata so completion can be tested without a live DB.
    fn test_metadata() -> SqlMetadata {
        SqlMetadata {
            schemas: vec![
                SqlSchemaMetadata {
                    name: "public".to_string(),
                    tables: vec![
                        SqlTableMetadata {
                            name: "foo".to_string(),
                            columns: vec![
                                "id".to_string(),
                                "name".to_string(),
                                "created_at".to_string(),
                            ],
                        },
                        SqlTableMetadata {
                            name: "device_log".to_string(),
                            columns: vec![
                                "device_id".to_string(),
                                "timestamp".to_string(),
                                "value".to_string(),
                            ],
                        },
                    ],
                },
                SqlSchemaMetadata {
                    name: "audit".to_string(),
                    tables: vec![SqlTableMetadata {
                        name: "events".to_string(),
                        columns: vec!["event_id".to_string(), "event_type".to_string()],
                    }],
                },
            ],
        }
    }

    /// Returns labels from completion items for compact assertions.
    fn labels(items: Vec<SqlCompletionItem>) -> Vec<String> {
        items.into_iter().map(|item| item.label).collect()
    }

    /// Replaces the underscore marker with the actual cursor position.
    fn sql_with_cursor(sql: &str) -> (String, usize) {
        let cursor = sql
            .find('|')
            .or_else(|| sql.rfind('_'))
            .expect("Test SQL should include a cursor marker.");
        let mut sql_text = sql.to_string();
        sql_text.remove(cursor);
        let cursor_char_offset = sql_text[..cursor].chars().count();
        (sql_text, cursor_char_offset)
    }

    #[test]
    fn keyword_completion_stores_generic_keywords_once_in_canonical_case() {
        /*
         * The keyword completion source stores one canonical uppercase keyword
         * per SQL term. The UI applies the user's typed casing later, which
         * avoids duplicate SELECT/select rows in the popup.
         */
        let seed_text = sql_keyword_seed_text("Generic SQL");

        assert!(
            seed_text.lines().any(|keyword| keyword == "SELECT"),
            "Generic SQL completion should include uppercase SELECT."
        );
        assert!(
            !seed_text.lines().any(|keyword| keyword == "select"),
            "Generic SQL completion should not store duplicate lowercase select."
        );
    }

    #[test]
    fn keyword_completion_matches_typed_prefix_case() {
        /*
         * Users who type lowercase SQL should get lowercase completions, while
         * uppercase users should get uppercase completions. Mixed-case prefixes
         * fall back to canonical uppercase because there is no clear style to
         * infer from text like `SeL`.
         */
        let (sql_text, cursor) = sql_with_cursor("sele_");
        assert_eq!(
            labels(complete_sql("Generic SQL", &sql_text, cursor, None)),
            vec![String::from("select")],
            "Lowercase prefixes should produce lowercase keyword completions."
        );

        let (sql_text, cursor) = sql_with_cursor("SELE_");
        assert_eq!(
            labels(complete_sql("Generic SQL", &sql_text, cursor, None)),
            vec![String::from("SELECT")],
            "Uppercase prefixes should produce uppercase keyword completions."
        );

        let (sql_text, cursor) = sql_with_cursor("Sele_");
        assert_eq!(
            labels(complete_sql("Generic SQL", &sql_text, cursor, None)),
            vec![String::from("Select")],
            "Title-case prefixes should produce title-case keyword completions."
        );

        let (sql_text, cursor) = sql_with_cursor("SeL_");
        assert_eq!(
            labels(complete_sql("Generic SQL", &sql_text, cursor, None)),
            vec![String::from("SELECT")],
            "Mixed-case prefixes should fall back to uppercase keyword completions."
        );
    }

    #[test]
    fn keyword_completion_adds_selected_variant_keywords() {
        /*
         * Dialect-specific completions should follow the selected SQL variant.
         * This catches accidental regressions where all variants only expose
         * the generic SQL keyword list.
         */
        let snowflake_seed_text = sql_keyword_seed_text("Snowflake");
        let sqlite_seed_text = sql_keyword_seed_text("SQLite");

        assert!(
            snowflake_seed_text
                .lines()
                .any(|keyword| keyword == "QUALIFY"),
            "Snowflake completion should include QUALIFY."
        );
        assert!(
            sqlite_seed_text.lines().any(|keyword| keyword == "PRAGMA"),
            "SQLite completion should include PRAGMA."
        );
        assert!(
            !sqlite_seed_text.lines().any(|keyword| keyword == "QUALIFY"),
            "SQLite completion should not include Snowflake-only QUALIFY."
        );
    }

    #[test]
    fn expression_context_offers_alias_not_source_table() {
        /*
         * Once a table has an alias, expression completions should guide users
         * toward the alias. The original table name is only valid in contexts
         * where a new table source can be typed.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select b_ from foo as bar");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            completions
                .iter()
                .any(|item| item.label == "bar" && matches!(item.kind, SqlCompletionKind::Alias)),
            "Expression completion should include alias `bar`."
        );
        assert!(
            !completions.iter().any(|item| item.label == "foo"),
            "Expression completion should not include source table `foo` once alias `bar` exists."
        );
    }

    #[test]
    fn expression_context_offers_unaliased_table_as_implicit_qualifier() {
        /*
         * SQL allows an unaliased table name to be used as a qualifier. Once a
         * source has an alias we suppress the table name, but without an alias
         * the table itself should be available in expression completions.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select de| from device_log");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            completions
                .iter()
                .any(|item| item.label == "device_log"
                    && matches!(item.kind, SqlCompletionKind::Table)),
            "Expression completion should include unaliased table `device_log` as a qualifier."
        );
    }

    #[test]
    fn expression_context_offers_fields_from_visible_unaliased_source() {
        /*
         * When a SELECT reads from a visible source, direct field names are
         * useful completions. This especially helps simple single-table reports
         * where qualifying every column would be unnecessary noise.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select dev| from device_log");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            completions
                .iter()
                .any(|item| item.label == "device_id"
                    && matches!(item.kind, SqlCompletionKind::Column)),
            "Expression completion should include fields from visible table `device_log`."
        );
    }

    #[test]
    fn table_source_context_offers_tables_not_aliases() {
        /*
         * While typing a JOIN target, table names are valid and previously
         * defined aliases are not. This keeps later metadata completion from
         * suggesting `bar` in `left join f_`.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select bar.field from foo as bar left join f_");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            completions
                .iter()
                .any(|item| item.label == "foo" && matches!(item.kind, SqlCompletionKind::Table)),
            "Table-source completion should include table `foo`."
        );
        assert!(
            !completions.iter().any(|item| item.label == "bar"),
            "Table-source completion should not include expression alias `bar`."
        );
    }

    #[test]
    fn schema_qualified_table_source_context_offers_schema_tables() {
        /*
         * If the user has already typed a schema qualifier, only tables inside
         * that schema should be offered after the dot.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select * from public.d_");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert_eq!(
            labels(completions),
            vec![String::from("device_log")],
            "Schema-qualified table completion should offer matching tables in that schema."
        );
    }

    #[test]
    fn qualified_alias_context_offers_columns_for_resolved_table() {
        /*
         * Alias-qualified completion should resolve the alias back to its table
         * so `bar.` can show columns from `foo`.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select bar._ from public.foo as bar");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert_eq!(
            labels(completions),
            vec![
                "id".to_string(),
                "name".to_string(),
                "created_at".to_string()
            ],
            "Alias-qualified completion should offer the aliased table columns."
        );
    }

    #[test]
    fn qualified_unaliased_table_context_offers_columns_for_that_table() {
        /*
         * For unaliased sources the table name itself is the effective
         * qualifier, so typing `device_log.` should immediately show the fields
         * from that table.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select device_log.| from device_log");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert_eq!(
            labels(completions),
            vec![
                "device_id".to_string(),
                "timestamp".to_string(),
                "value".to_string()
            ],
            "Table-qualified completion should offer columns for the unaliased source."
        );
    }

    #[test]
    fn unknown_qualified_alias_context_returns_no_columns() {
        /*
         * Unknown qualifiers should not guess columns from every table. That
         * would produce noisy and misleading suggestions.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select missing._ from public.foo as bar");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            completions.is_empty(),
            "Unknown alias completion should not return unrelated columns."
        );
    }

    #[test]
    fn cte_names_are_available_in_table_source_context() {
        /*
         * CTEs behave like local table sources. They should appear where a
         * table name is valid, such as after FROM.
         */
        let (sql_text, cursor) =
            sql_with_cursor("with recent as (select * from foo) select * from r_");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, None);

        assert!(
            completions
                .iter()
                .any(|item| item.label == "recent" && matches!(item.kind, SqlCompletionKind::Cte)),
            "Table-source completion should include local CTE `recent`."
        );
    }

    #[test]
    fn alias_definition_context_does_not_offer_existing_aliases() {
        /*
         * After `AS`, the user is defining a new alias. Suggesting existing
         * aliases would encourage duplicate aliases and invalid SQL.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select * from foo as b_");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            !completions.iter().any(|item| item.label == "bar"),
            "Alias-definition completion should not offer existing aliases."
        );
    }

    #[test]
    fn context_detection_identifies_core_contexts() {
        /*
         * Context detection is intentionally scanner-based so autocomplete can
         * still work while SQL is incomplete. These cases cover the main
         * branches the UI will depend on.
         */
        let (sql_text, cursor) = sql_with_cursor("select b_ from foo as bar");
        assert_eq!(
            detect_completion_context(&sql_text, cursor),
            SqlCompletionContext::Expression
        );

        let (sql_text, cursor) = sql_with_cursor("select * from f_");
        assert_eq!(
            detect_completion_context(&sql_text, cursor),
            SqlCompletionContext::TableSource
        );

        let (sql_text, cursor) = sql_with_cursor("select bar._ from foo as bar");
        assert_eq!(
            detect_completion_context(&sql_text, cursor),
            SqlCompletionContext::QualifiedMember {
                qualifier: "bar".to_string()
            }
        );

        let (sql_text, cursor) = sql_with_cursor("select * from foo as b_");
        assert_eq!(
            detect_completion_context(&sql_text, cursor),
            SqlCompletionContext::AliasDefinition
        );
    }

    #[test]
    fn alias_extraction_supports_as_and_plain_aliases() {
        /*
         * Users commonly write both `foo AS f` and `foo f`. The alias scanner
         * should tolerate both forms because autocomplete runs on incomplete
         * SQL before full parser validation can succeed.
         */
        let aliases = extract_sql_aliases(
            "select * from public.foo as f join audit.events e on e.event_id = f.id",
        );

        assert!(
            aliases.iter().any(|alias| alias.alias == "f"
                && alias.schema.as_deref() == Some("public")
                && alias.table == "foo"),
            "Alias extraction should identify schema-qualified AS aliases."
        );
        assert!(
            aliases
                .iter()
                .any(|alias| alias.alias == "e" && alias.table == "events"),
            "Alias extraction should identify plain JOIN aliases."
        );
    }

    #[test]
    fn completion_items_include_kind_for_future_grouping() {
        /*
         * The GTK popup currently only renders labels, but keeping completion
         * kinds in the pure model lets us add icons or grouped sections later
         * without changing the completion rules.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select bar.i_ from foo as bar");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert_eq!(
            completions.first(),
            Some(&SqlCompletionItem {
                label: "id".to_string(),
                insert_text: "id".to_string(),
                kind: SqlCompletionKind::Column,
            }),
            "Column completions should preserve kind metadata."
        );
    }

    #[test]
    fn metadata_cache_reuses_fresh_entries_and_can_be_invalidated() {
        /*
         * Metadata inspection can touch the database, so the app should reuse a
         * fresh per-connection snapshot. Invalidating the cache after connection
         * edits forces the next completion request to reload metadata.
         */
        let load_count = Cell::new(0);
        let mut cache = SqlMetadataCache::new(Duration::from_secs(60));

        let first = cache
            .metadata_for_connection(10, || {
                load_count.set(load_count.get() + 1);
                Ok(test_metadata())
            })
            .expect("Initial metadata load should succeed.");
        let second = cache
            .metadata_for_connection(10, || {
                load_count.set(load_count.get() + 1);
                Ok(SqlMetadata::default())
            })
            .expect("Fresh cached metadata should be returned.");

        assert_eq!(
            load_count.get(),
            1,
            "Fresh metadata should be reused without calling the loader again."
        );
        assert_eq!(
            first, second,
            "The cache should return the original metadata while it is fresh."
        );

        cache.invalidate_all();
        let _ = cache
            .metadata_for_connection(10, || {
                load_count.set(load_count.get() + 1);
                Ok(SqlMetadata::default())
            })
            .expect("Metadata should reload after invalidation.");

        assert_eq!(
            load_count.get(),
            2,
            "Invalidating the cache should force a subsequent reload."
        );
    }

    #[test]
    fn metadata_cache_reloads_expired_entries() {
        /*
         * A zero-duration TTL gives a deterministic way to exercise expiration
         * without sleeping. Production uses a two-hour TTL.
         */
        let load_count = Cell::new(0);
        let mut cache = SqlMetadataCache::new(Duration::ZERO);

        let _ = cache
            .metadata_for_connection(10, || {
                load_count.set(load_count.get() + 1);
                Ok(test_metadata())
            })
            .expect("Initial metadata load should succeed.");
        let _ = cache
            .metadata_for_connection(10, || {
                load_count.set(load_count.get() + 1);
                Ok(test_metadata())
            })
            .expect("Expired metadata should reload.");

        assert_eq!(
            load_count.get(),
            2,
            "Expired metadata should call the loader again."
        );
    }
}
