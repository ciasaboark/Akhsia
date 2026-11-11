use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{PageLayoutV1, ReportAssetsV1, ReportAttachmentsV1, ReportLayout, ReportPrompt};

/// Maximum number of query tabs a single report can contain.
pub(crate) const MAX_REPORT_QUERIES: usize = 1000;

/// Stores one structured segment of a report query.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum QueryPart {
    /// Plain SQL text that can be read without application-specific decoding.
    Text {
        /// Literal SQL fragment.
        value: String,
    },
    /// Reference to one report prompt variable.
    Prompt {
        /// Unique prompt variable name defined by the report.
        variable_name: String,
    },
    /// Reference to the currently selected schema for the report connection.
    SelectedSchema,
}

impl QueryPart {
    /// Wraps legacy SQL text in a single structured text segment.
    pub(crate) fn from_query_text(query_text: String) -> Vec<Self> {
        vec![Self::Text { value: query_text }]
    }

    /// Converts legacy rendered schema placeholders into structured schema parts.
    pub(crate) fn normalize_reserved_schema_tokens(parts: Vec<Self>) -> Vec<Self> {
        let mut normalized_parts = Vec::new();

        for part in parts {
            match part {
                Self::Text { value } => {
                    append_text_with_schema_tokens(&mut normalized_parts, &value);
                }
                Self::Prompt { variable_name } if variable_name.eq_ignore_ascii_case("schema") => {
                    // Older intermediate builds could save the reserved schema token as a normal
                    // prompt. Normalize on load so the runtime never asks the user for it.
                    normalized_parts.push(Self::SelectedSchema);
                }
                part => normalized_parts.push(part),
            }
        }

        normalized_parts
    }

    /// Renders structured query parts into the editor-visible SQL text.
    pub(crate) fn render(parts: &[Self]) -> String {
        parts
            .iter()
            .map(|part| match part {
                Self::Text { value } => value.clone(),
                Self::Prompt { variable_name } => format!("??{variable_name}??"),
                Self::SelectedSchema => String::from("??schema??"),
            })
            .collect()
    }
}

/// Appends text while splitting any rendered schema placeholder into a structured token.
fn append_text_with_schema_tokens(parts: &mut Vec<QueryPart>, value: &str) {
    let mut remaining = value;
    while let Some(token_index) = remaining.find("??schema??") {
        let (before_token, after_before) = remaining.split_at(token_index);
        if !before_token.is_empty() {
            parts.push(QueryPart::Text {
                value: before_token.to_string(),
            });
        }

        parts.push(QueryPart::SelectedSchema);
        remaining = &after_before["??schema??".len()..];
    }

    if !remaining.is_empty() {
        parts.push(QueryPart::Text {
            value: remaining.to_string(),
        });
    }
}

/// Stores one named query inside a report definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ReportQuery {
    /// Stable identifier used to keep this query distinct across edits and saves.
    #[serde(default = "new_report_query_uuid")]
    pub(crate) query_uuid: Uuid,
    /// User-facing query name shown in the report editor and result tabs.
    pub(crate) name: String,
    /// SQL dialect used to validate and run this query.
    pub(crate) sql_variant: String,
    /// SQL text stored as part of this query definition.
    pub(crate) query_text: String,
    /// Structured SQL parts used to disambiguate prompt variables from text.
    pub(crate) query_parts: Vec<QueryPart>,
    /// Saved connection name embedded in the report file for later lookup.
    pub(crate) connection_name: Option<String>,
}

impl ReportQuery {
    /// Returns a fresh UUID for one report query.
    pub(crate) fn new_uuid() -> Uuid {
        new_report_query_uuid()
    }

    /// Builds the default query wrapper for a legacy single-query report.
    pub(crate) fn default_from_legacy(
        sql_variant: String,
        query_text: String,
        query_parts: Vec<QueryPart>,
        connection_name: Option<String>,
    ) -> Self {
        Self::default_from_legacy_with_uuid(
            new_report_query_uuid(),
            sql_variant,
            query_text,
            query_parts,
            connection_name,
        )
    }

    /// Builds the default query wrapper for a legacy report using a caller-supplied UUID.
    pub(crate) fn default_from_legacy_with_uuid(
        query_uuid: Uuid,
        sql_variant: String,
        query_text: String,
        query_parts: Vec<QueryPart>,
        connection_name: Option<String>,
    ) -> Self {
        Self {
            query_uuid,
            name: ReportDefinition::DEFAULT_QUERY_NAME.to_string(),
            sql_variant,
            query_text,
            query_parts,
            connection_name,
        }
    }
}

impl ReportQuery {
    /// Returns the text a database name widget shows for this query: the connection's name, with
    /// the selected schema in square brackets when the query uses one.
    ///
    /// `None` when the query has no connection. A schema is shown only when the query refers to
    /// it, so a connection without schemas never shows brackets.
    pub(crate) fn database_label(&self, selected_schema: Option<&str>) -> Option<String> {
        let connection = self.connection_name.as_deref()?.trim();
        if connection.is_empty() {
            return None;
        }
        let uses_schema = self.query_parts.iter().any(|part| matches!(part, QueryPart::SelectedSchema));
        match selected_schema.map(str::trim).filter(|schema| uses_schema && !schema.is_empty()) {
            Some(schema) => Some(format!("{connection} [{schema}]")),
            None => Some(connection.to_string()),
        }
    }
}

/// Returns a fresh UUID for a new report query.
fn new_report_query_uuid() -> Uuid {
    Uuid::new_v4()
}

/// Direction used when reordering report queries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum QueryMoveDirection {
    /// Move the selected query toward the beginning of the report.
    Up,
    /// Move the selected query toward the end of the report.
    Down,
}

/// Builds a query name that is unique within the supplied query list.
pub(crate) fn unique_report_query_name(queries: &[ReportQuery], preferred_name: &str) -> String {
    let trimmed_name = preferred_name.trim();
    if trimmed_name.is_empty()
        || trimmed_name == "Query"
        || trimmed_name == ReportDefinition::DEFAULT_QUERY_NAME
    {
        return first_available_numbered_query_name(queries);
    }

    let base_name = trimmed_name;

    if !queries.iter().any(|query| query.name == base_name) {
        return base_name.to_string();
    }

    let mut suffix = 2;
    loop {
        let candidate = format!("{base_name} {suffix}");
        if !queries.iter().any(|query| query.name == candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

/// Returns whether a report query list can accept another query.
pub(crate) fn can_add_report_query(queries: &[ReportQuery]) -> bool {
    queries.len() < MAX_REPORT_QUERIES
}

/// Returns the first available `Query <n>` name in the numbered default series.
fn first_available_numbered_query_name(queries: &[ReportQuery]) -> String {
    for suffix in 1..=9999 {
        let candidate = format!("Query {suffix}");
        if !queries.iter().any(|query| query.name == candidate) {
            return candidate;
        }
    }

    /*
     * This should be unreachable for real report editing. Keep the return
     * deterministic instead of panicking inside a GTK signal callback.
     */
    String::from("Query 9999")
}

/// Renames one query while keeping names non-empty and unique.
pub(crate) fn rename_report_query(
    queries: &mut [ReportQuery],
    index: usize,
    new_name: &str,
) -> Result<(), String> {
    let trimmed_name = new_name.trim();
    if trimmed_name.is_empty() {
        return Err(String::from("Query name cannot be blank."));
    }
    if queries
        .iter()
        .enumerate()
        .any(|(query_index, query)| query_index != index && query.name == trimmed_name)
    {
        return Err(format!("A query named '{trimmed_name}' already exists."));
    }

    let Some(query) = queries.get_mut(index) else {
        return Err(String::from("Query index is out of range."));
    };
    query.name = trimmed_name.to_string();
    Ok(())
}

/// Deletes one query unless doing so would leave the report without queries.
pub(crate) fn delete_report_query(
    queries: &mut Vec<ReportQuery>,
    index: usize,
) -> Result<ReportQuery, String> {
    if queries.len() <= 1 {
        return Err(String::from("A report must contain at least one query."));
    }
    if index >= queries.len() {
        return Err(String::from("Query index is out of range."));
    }

    Ok(queries.remove(index))
}

/// Moves one query up or down and returns its new index.
pub(crate) fn move_report_query(
    queries: &mut [ReportQuery],
    index: usize,
    direction: QueryMoveDirection,
) -> Option<usize> {
    let target_index = match direction {
        QueryMoveDirection::Up if index > 0 => index - 1,
        QueryMoveDirection::Down if index + 1 < queries.len() => index + 1,
        QueryMoveDirection::Up | QueryMoveDirection::Down => return None,
    };

    queries.swap(index, target_index);
    Some(target_index)
}

/// Stores the persisted report definition fields that can be saved to `.akh`.
#[derive(Clone, Debug)]
pub(crate) struct ReportDefinition {
    /// Human-readable report title shown in shell UI.
    pub(crate) title: String,
    /// Optional user-facing description of the report.
    pub(crate) description: Option<String>,
    /// Optional user-facing author or owner information for the report.
    pub(crate) author: Option<String>,
    /// SQL dialect used to validate and run the report query.
    pub(crate) sql_variant: String,
    /// SQL text stored as part of the report definition.
    pub(crate) query_text: String,
    /// Structured SQL parts used to disambiguate prompt variables from text.
    pub(crate) query_parts: Vec<QueryPart>,
    /// Whether the report editor should reject non-SELECT or mutating SQL.
    pub(crate) safe_mode: bool,
    /// Saved connection name embedded in the report file for later lookup.
    pub(crate) connection_name: Option<String>,
    /// Ordered list of named queries contained in this report.
    pub(crate) queries: Vec<ReportQuery>,
    /// Saved schema name selected for reports that use the reserved schema token.
    pub(crate) selected_schema: Option<String>,
    /// Saved renderer choice used to reopen the report in the same presentation mode.
    pub(crate) layout: ReportLayout,
    /// Concrete page layout edited by the page-layout workspace, when available.
    pub(crate) page_layout: Option<PageLayoutV1>,
    /// Embedded image assets referenced by page widgets.
    pub(crate) assets: ReportAssetsV1,
    /// Embedded attachments referenced by page widgets.
    pub(crate) attachments: ReportAttachmentsV1,
    /// Legacy saved zoom value imported from older report files.
    #[allow(dead_code)]
    pub(crate) zoom_percent: f64,
    /// Prompt variables defined for the report query.
    pub(crate) prompts: Vec<ReportPrompt>,
}

impl ReportDefinition {
    /// Default zoom used when a report does not specify a valid saved value.
    pub(crate) const DEFAULT_ZOOM_PERCENT: f64 = 100.0;
    /// Default query name assigned when creating or upgrading single-query reports.
    pub(crate) const DEFAULT_QUERY_NAME: &'static str = "Query 1";

    /// Returns query entries suitable for persistence and runtime upgrades.
    pub(crate) fn queries_for_storage(&self) -> Vec<ReportQuery> {
        if self.queries.is_empty() {
            return vec![ReportQuery::default_from_legacy(
                self.sql_variant.clone(),
                self.query_text.clone(),
                self.query_parts.clone(),
                self.connection_name.clone(),
            )];
        }

        self.queries.clone()
    }

    /// Updates legacy compatibility fields from the first named query.
    #[allow(dead_code)]
    pub(crate) fn sync_legacy_query_fields_from_first_query(&mut self) {
        let Some(query) = self.queries.first() else {
            return;
        };

        self.sql_variant = query.sql_variant.clone();
        self.query_text = query.query_text.clone();
        self.query_parts = query.query_parts.clone();
        self.connection_name = query.connection_name.clone();
    }

    /// Returns structured query parts across every query in report order.
    pub(crate) fn all_query_parts(&self) -> Vec<&QueryPart> {
        if self.queries.is_empty() {
            return self.query_parts.iter().collect();
        }

        self.queries
            .iter()
            .flat_map(|query| query.query_parts.iter())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_REPORT_QUERIES, QueryMoveDirection, QueryPart, ReportAssetsV1, ReportAttachmentsV1,
        ReportDefinition, ReportQuery, can_add_report_query, delete_report_query,
        move_report_query, rename_report_query, unique_report_query_name,
    };

    #[test]
    fn normalize_reserved_schema_tokens_splits_rendered_tokens_from_text_parts() {
        /*
         * Older files can contain the editor-visible ??schema?? token inside a plain text query
         * part. The runtime needs a structured SelectedSchema part so the footer schema selector
         * is shown and the query builder substitutes the selected schema value.
         */
        let normalized = QueryPart::normalize_reserved_schema_tokens(vec![QueryPart::Text {
            value: String::from("select * from ??schema??.device_log"),
        }]);

        assert_eq!(
            normalized,
            vec![
                QueryPart::Text {
                    value: String::from("select * from "),
                },
                QueryPart::SelectedSchema,
                QueryPart::Text {
                    value: String::from(".device_log"),
                },
            ],
            "The rendered schema token should be upgraded into a structured query part."
        );
    }

    #[test]
    fn normalize_reserved_schema_tokens_converts_prompt_named_schema() {
        /*
         * Some development builds treated ??schema?? as a normal prompt. That would incorrectly
         * show a prompt dialog instead of using the selected schema dropdown.
         */
        let normalized = QueryPart::normalize_reserved_schema_tokens(vec![QueryPart::Prompt {
            variable_name: String::from("schema"),
        }]);

        assert_eq!(
            normalized,
            vec![QueryPart::SelectedSchema],
            "The reserved schema prompt name should be loaded as the selected-schema token."
        );
    }

    #[test]
    fn report_definition_wraps_legacy_query_for_storage() {
        /*
         * The first multi-query migration phase keeps legacy fields in memory
         * while v4 storage expects a query list. A report without explicit
         * queries should still save as one numbered query so old in-memory
         * construction paths do not write invalid files.
         */
        let report = ReportDefinition {
            title: String::from("Legacy"),
            description: None,
            author: None,
            sql_variant: String::from("SQLite"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: Some(String::from("Local")),
            queries: Vec::new(),
            selected_schema: None,
            layout: crate::state::ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        let queries = report.queries_for_storage();

        assert_eq!(queries.len(), 1);
        assert_eq!(queries[0].name, ReportDefinition::DEFAULT_QUERY_NAME);
        assert_eq!(queries[0].query_text, "select 1");
        assert_eq!(queries[0].connection_name.as_deref(), Some("Local"));
    }

    #[test]
    fn report_definition_preserves_named_queries_for_storage_when_legacy_fields_are_stale() {
        /*
         * Once the editor owns a real query list, saved v4 files must preserve
         * that list exactly. Legacy fields are retained for compatibility, but
         * they should not overwrite the first named query during save.
         */
        let report = ReportDefinition {
            title: String::from("Multi"),
            description: None,
            author: None,
            sql_variant: String::from("Generic SQL"),
            query_text: String::from("select stale"),
            query_parts: QueryPart::from_query_text(String::from("select stale")),
            safe_mode: true,
            connection_name: Some(String::from("Old Connection")),
            queries: vec![
                ReportQuery {
                    query_uuid: ReportQuery::new_uuid(),
                    name: String::from("Query 1"),
                    sql_variant: String::from("SQLite"),
                    query_text: String::from("select current"),
                    query_parts: QueryPart::from_query_text(String::from("select current")),
                    connection_name: Some(String::from("Local")),
                },
                ReportQuery {
                    query_uuid: ReportQuery::new_uuid(),
                    name: String::from("Audit"),
                    sql_variant: String::from("SQLite"),
                    query_text: String::from("select audit"),
                    query_parts: QueryPart::from_query_text(String::from("select audit")),
                    connection_name: Some(String::from("Local")),
                },
            ],
            selected_schema: None,
            layout: crate::state::ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        let queries = report.queries_for_storage();

        assert_eq!(
            queries[0].query_text, "select current",
            "The first named query should be saved from the query list, not stale legacy fields."
        );
        assert_eq!(
            queries[1].name, "Audit",
            "Additional named queries should be preserved in order."
        );
    }

    #[test]
    fn report_definition_can_sync_legacy_fields_from_first_query() {
        /*
         * Most of the app still reads the legacy single-query fields during
         * the first migration step. Loading a v4 multi-query report must copy
         * the first query into those fields until the runtime/editor layers are
         * fully query-list aware.
         */
        let mut report = ReportDefinition {
            title: String::from("Multi"),
            description: None,
            author: None,
            sql_variant: String::from("Generic SQL"),
            query_text: String::new(),
            query_parts: Vec::new(),
            safe_mode: true,
            connection_name: None,
            queries: vec![ReportQuery {
                query_uuid: ReportQuery::new_uuid(),
                name: String::from("Query 1"),
                sql_variant: String::from("SQLite"),
                query_text: String::from("select 2"),
                query_parts: QueryPart::from_query_text(String::from("select 2")),
                connection_name: Some(String::from("Warehouse")),
            }],
            selected_schema: None,
            layout: crate::state::ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        };

        report.sync_legacy_query_fields_from_first_query();

        assert_eq!(report.sql_variant, "SQLite");
        assert_eq!(report.query_text, "select 2");
        assert_eq!(report.connection_name.as_deref(), Some("Warehouse"));
    }

    #[test]
    fn unique_report_query_name_appends_numeric_suffixes() {
        /*
         * The add-query button should be deterministic. If Query 1 already
         * exists, the next generated name should use the first available
         * numbered slot and should not depend on hidden IDs.
         */
        let queries = vec![
            test_query("Query 1"),
            test_query("Query 3"),
            test_query("Audit"),
        ];

        assert_eq!(unique_report_query_name(&queries, "Query"), "Query 2");
        assert_eq!(unique_report_query_name(&queries, "Query 1"), "Query 2");
        assert_eq!(unique_report_query_name(&queries, "Audit"), "Audit 2");
        assert_eq!(
            unique_report_query_name(&queries, "   "),
            "Query 2",
            "Blank preferred names should fall back to the numbered default query series."
        );
    }

    #[test]
    fn can_add_report_query_rejects_query_lists_at_the_cap() {
        /*
         * The UI disables the add-query button at the report limit, but this
         * pure helper keeps the boundary easy to test without instantiating the
         * GTK report editor. The exact cap matters because the add button should
         * stop before creating an oversized in-memory report.
         */
        let mut queries = (1..MAX_REPORT_QUERIES)
            .map(|index| test_query(&format!("Query {index}")))
            .collect::<Vec<_>>();

        assert!(
            can_add_report_query(&queries),
            "A report with one slot remaining should still allow another query."
        );

        queries.push(test_query(&format!("Query {MAX_REPORT_QUERIES}")));

        assert!(
            !can_add_report_query(&queries),
            "A report with 1000 queries should not allow the add-query button to create another one."
        );
    }

    #[test]
    fn rename_report_query_rejects_blank_and_duplicate_names() {
        /*
         * Query names are used as result-tab labels. Duplicates or blank names
         * would make those tabs ambiguous, so reject them at the model helper
         * before wiring the GTK rename dialog.
         */
        let mut queries = vec![test_query("Query 1"), test_query("Audit")];

        assert!(rename_report_query(&mut queries, 0, "  ").is_err());
        assert!(rename_report_query(&mut queries, 0, "Audit").is_err());
        rename_report_query(&mut queries, 0, "Summary")
            .expect("A unique non-empty query name should be accepted.");

        assert_eq!(queries[0].name, "Summary");
    }

    #[test]
    fn delete_report_query_keeps_at_least_one_query() {
        /*
         * The report editor can allow deleting individual queries, but the
         * file format and runtime both assume a report has at least one query
         * to execute.
         */
        let mut queries = vec![test_query("Query 1"), test_query("Audit")];

        let removed = delete_report_query(&mut queries, 1)
            .expect("Deleting one of multiple queries should succeed.");
        assert_eq!(removed.name, "Audit");
        assert!(delete_report_query(&mut queries, 0).is_err());
    }

    #[test]
    fn move_report_query_reorders_with_bounds_checks() {
        /*
         * Up/down toolbar buttons should be no-ops at the edges and should
         * return the new selected index when the move succeeds.
         */
        let mut queries = vec![
            test_query("Query 1"),
            test_query("Audit"),
            test_query("Archive"),
        ];

        assert_eq!(
            move_report_query(&mut queries, 1, QueryMoveDirection::Up),
            Some(0)
        );
        assert_eq!(queries[0].name, "Audit");
        assert_eq!(
            move_report_query(&mut queries, 0, QueryMoveDirection::Up),
            None
        );
        assert_eq!(
            move_report_query(&mut queries, 1, QueryMoveDirection::Down),
            Some(2)
        );
        assert_eq!(queries[2].name, "Query 1");
    }

    /// Builds a minimal query for query-list helper tests.
    fn test_query(name: &str) -> ReportQuery {
        ReportQuery {
            query_uuid: ReportQuery::new_uuid(),
            name: name.to_string(),
            sql_variant: String::from("Generic SQL"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            connection_name: None,
        }
    }

    #[test]
    fn a_database_label_is_the_connection_name_with_the_schema_only_when_the_query_uses_one() {
        let mut query = test_query("Orders");
        assert_eq!(query.database_label(Some("PUBLIC")), None, "no connection, no label");

        query.connection_name = Some("Warehouse".to_string());
        assert_eq!(query.database_label(None).as_deref(), Some("Warehouse"));
        assert_eq!(
            query.database_label(Some("PUBLIC")).as_deref(),
            Some("Warehouse"),
            "a query that does not use the schema shows no brackets"
        );

        query.query_parts = vec![
            QueryPart::Text { value: "SELECT * FROM ".to_string() },
            QueryPart::SelectedSchema,
            QueryPart::Text { value: ".orders".to_string() },
        ];
        assert_eq!(query.database_label(Some("PUBLIC")).as_deref(), Some("Warehouse [PUBLIC]"));
        assert_eq!(query.database_label(Some("  ")).as_deref(), Some("Warehouse"), "a blank schema is none");
        assert_eq!(query.database_label(None).as_deref(), Some("Warehouse"));
    }
}
