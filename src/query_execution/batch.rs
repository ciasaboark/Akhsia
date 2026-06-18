/// Connection status for one connection line in the multi-query execution popup.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum QueryExecutionConnectionStatusV1 {
    /// Connection gate is closed (not yet connected).
    Closed,
    /// Connection gate is opening (in the process of connecting).
    Opening,
    /// Connection gate is open and ready.
    Open,
    /// Connection gate failed with a user-facing message.
    Failed { message: String },
}

/// One connection status section in the multi-query execution popup.
#[derive(Debug, Clone)]
pub(crate) struct QueryExecutionConnectionSectionV1 {
    /// User-facing name of the connection.
    pub(crate) connection_name: String,
    /// Short status text shown next to the connection name.
    pub(crate) status_text: String,
    /// Current connection gate status.
    pub(crate) status: QueryExecutionConnectionStatusV1,
}

/// Query status for one row in the multi-query execution popup.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum QueryExecutionQueryStatusV1 {
    /// Query is queued and waiting to execute.
    Queued,
    /// Query is currently running.
    Running,
    /// Query completed successfully.
    Succeeded,
    /// Query failed with an optional flag indicating if the failure is non-recoverable.
    Failed { non_recoverable: bool },
    /// Query was skipped.
    Skipped,
}

/// One query row in the multi-query execution popup.
#[derive(Debug, Clone)]
pub(crate) struct QueryExecutionQueryRowV1 {
    /// Name of the connection that owns this row.
    pub(crate) connection_name: String,
    /// Name of the query being executed.
    pub(crate) query_name: String,
    /// Current status of the query row.
    pub(crate) status: QueryExecutionQueryStatusV1,
}

/// Default maximum concurrent queries per connection.
pub(crate) const DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION: usize = 3;

/// The complete data needed to render the multi-query execution card.
#[derive(Debug, Clone)]
pub(crate) struct QueryExecutionBatchViewModelV1 {
    /// Headline shown at the top of the popup card.
    pub(crate) headline: String,
    /// Current status message shown below the headline.
    pub(crate) status_message: String,
    /// Connection status sections for each connection being executed.
    pub(crate) connection_sections: Vec<QueryExecutionConnectionSectionV1>,
    /// Query rows for all queries being executed.
    pub(crate) query_rows: Vec<QueryExecutionQueryRowV1>,
}

/// One connection-local execution group in the same order the queries will run.
#[derive(Debug, Clone)]
pub(crate) struct QueryExecutionConnectionGroupV1 {
    /// Name of the connection for this group.
    pub(crate) connection_name: String,
    /// Indices of queries in the report's query list, in execution order.
    pub(crate) query_indices: Vec<usize>,
}

/// Groups ordered report queries by database connection while preserving execution order.
pub(crate) fn group_queries_by_connection(
    queries: &[crate::state::ReportQuery],
    execution_order: &[usize],
) -> Vec<QueryExecutionConnectionGroupV1> {
    use std::collections::HashMap;

    // Track connection groups in first-seen order
    let mut connection_groups: Vec<QueryExecutionConnectionGroupV1> = Vec::new();
    // Map connection name to its index in connection_groups
    let mut connection_index_map: HashMap<String, usize> = HashMap::new();

    for &query_index in execution_order {
        if query_index >= queries.len() {
            continue; // Skip invalid indices
        }

        let query = &queries[query_index];
        let connection_name = query.connection_name.clone();

        if let Some(conn_name) = connection_name {
            // Check if we already have a group for this connection
            if let Some(&group_idx) = connection_index_map.get(&conn_name) {
                // Add to existing group
                connection_groups[group_idx].query_indices.push(query_index);
            } else {
                // Create new group
                let new_group = QueryExecutionConnectionGroupV1 {
                    connection_name: conn_name.clone(),
                    query_indices: vec![query_index],
                };
                connection_groups.push(new_group);
                connection_index_map.insert(conn_name, connection_groups.len() - 1);
            }
        }
    }

    connection_groups
}

/// A fully formatted row label that the UI will render.
#[derive(Debug, Clone)]
pub(crate) struct QueryExecutionBatchLabelV1 {
    /// Original connection name before truncation.
    pub(crate) connection_name: String,
    /// Original query name before truncation.
    pub(crate) query_name: String,
    /// Final display text after applying truncation rules.
    pub(crate) display_text: String,
}

/// Truncates a connection name and query name to fit within a character budget.
pub(crate) fn truncate_connection_and_query_label(
    connection_name: &str,
    query_name: &str,
    available_character_budget: usize,
) -> QueryExecutionBatchLabelV1 {
    let mut conn_name = connection_name.to_string();
    let mut query_name = query_name.to_string();

    // Calculate initial total length
    let mut total_length = conn_name.len() + query_name.len();

    // Helper to check if a string needs truncation (more than 10 chars)
    let needs_truncation = |s: &str| s.len() > 10;

    // Helper to truncate a string with ellipsis
    let truncate_with_ellipsis = |s: &mut String| {
        if s.len() > 13 { // 10 chars + "..."
            s.truncate(10);
            s.push_str("...");
        }
    };

    // Step 1: Truncate connection name first until it's at 10 chars or fits
    while total_length > available_character_budget && conn_name.len() > 13 {
        truncate_with_ellipsis(&mut conn_name);
        total_length = conn_name.len() + query_name.len();
    }

    // Step 2: Truncate query name until it's at 10 chars or fits
    while total_length > available_character_budget && query_name.len() > 13 {
        truncate_with_ellipsis(&mut query_name);
        total_length = conn_name.len() + query_name.len();
    }

    // Step 3: Alternate truncation between connection and query when both are at 10 chars
    let mut alternate = true; // Start with connection
    while total_length > available_character_budget {
        let conn_at_min = conn_name.len() <= 13; // 10 + "..."
        let query_at_min = query_name.len() <= 13;

        if conn_at_min && query_at_min {
            // Both at minimum, can't truncate further
            break;
        }

        if alternate && !conn_at_min {
            truncate_with_ellipsis(&mut conn_name);
        } else if !query_at_min {
            truncate_with_ellipsis(&mut query_name);
        } else {
            // Only one side can be truncated
            if !conn_at_min {
                truncate_with_ellipsis(&mut conn_name);
            } else if !query_at_min {
                truncate_with_ellipsis(&mut query_name);
            }
        }

        total_length = conn_name.len() + query_name.len();
        alternate = !alternate;
    }

    QueryExecutionBatchLabelV1 {
        connection_name: conn_name.clone(),
        query_name: query_name.clone(),
        display_text: format!("{} {}", conn_name, query_name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_section_contract_clones_cleanly() {
        let section = QueryExecutionConnectionSectionV1 {
            connection_name: String::from("Production DB"),
            status_text: String::from("Connected"),
            status: QueryExecutionConnectionStatusV1::Open,
        };

        let cloned = section.clone();

        assert_eq!(cloned.connection_name, section.connection_name);
        assert_eq!(cloned.status_text, section.status_text);
        assert_eq!(cloned.status, section.status);
    }

    #[test]
    fn query_row_contract_clones_cleanly() {
        let row = QueryExecutionQueryRowV1 {
            connection_name: String::from("Production DB"),
            query_name: String::from("sales_report"),
            status: QueryExecutionQueryStatusV1::Running,
        };

        let cloned = row.clone();

        assert_eq!(cloned.connection_name, row.connection_name);
        assert_eq!(cloned.query_name, row.query_name);
        assert_eq!(cloned.status, row.status);
    }

    #[test]
    fn batch_view_model_clones_cleanly_and_exports_the_default_limit() {
        let batch = QueryExecutionBatchViewModelV1 {
            headline: String::from("Running queries"),
            status_message: String::from("Executing"),
            connection_sections: vec![QueryExecutionConnectionSectionV1 {
                connection_name: String::from("Production DB"),
                status_text: String::from("Connected"),
                status: QueryExecutionConnectionStatusV1::Open,
            }],
            query_rows: vec![QueryExecutionQueryRowV1 {
                connection_name: String::from("Production DB"),
                query_name: String::from("sales_report"),
                status: QueryExecutionQueryStatusV1::Running,
            }],
        };

        let cloned = batch.clone();

        assert_eq!(cloned.headline, batch.headline);
        assert_eq!(cloned.status_message, batch.status_message);
        assert_eq!(cloned.connection_sections.len(), batch.connection_sections.len());
        assert_eq!(cloned.query_rows.len(), batch.query_rows.len());
        assert_eq!(
            cloned.connection_sections[0].connection_name,
            batch.connection_sections[0].connection_name
        );
        assert_eq!(cloned.query_rows[0].query_name, batch.query_rows[0].query_name);

        assert_eq!(
            DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION,
            3,
            "Default concurrency limit should be 3"
        );
    }

    #[test]
    fn group_queries_by_connection_preserves_query_order_within_each_connection() {
        // Create a report with 5 queries using 2 connections
        let queries = vec![
            crate::state::ReportQuery {
                query_uuid: crate::state::ReportQuery::new_uuid(),
                name: String::from("q1"),
                sql_variant: String::from("Generic SQL"),
                query_text: String::from("SELECT 1"),
                query_parts: Vec::new(),
                connection_name: Some(String::from("conn_a")),
            },
            crate::state::ReportQuery {
                query_uuid: crate::state::ReportQuery::new_uuid(),
                name: String::from("q2"),
                sql_variant: String::from("Generic SQL"),
                query_text: String::from("SELECT 2"),
                query_parts: Vec::new(),
                connection_name: Some(String::from("conn_b")),
            },
            crate::state::ReportQuery {
                query_uuid: crate::state::ReportQuery::new_uuid(),
                name: String::from("q3"),
                sql_variant: String::from("Generic SQL"),
                query_text: String::from("SELECT 3"),
                query_parts: Vec::new(),
                connection_name: Some(String::from("conn_a")),
            },
            crate::state::ReportQuery {
                query_uuid: crate::state::ReportQuery::new_uuid(),
                name: String::from("q4"),
                sql_variant: String::from("Generic SQL"),
                query_text: String::from("SELECT 4"),
                query_parts: Vec::new(),
                connection_name: Some(String::from("conn_b")),
            },
            crate::state::ReportQuery {
                query_uuid: crate::state::ReportQuery::new_uuid(),
                name: String::from("q5"),
                sql_variant: String::from("Generic SQL"),
                query_text: String::from("SELECT 5"),
                query_parts: Vec::new(),
                connection_name: Some(String::from("conn_a")),
            },
        ];

        // Execution order: 0, 2, 4 (conn_a), then 1, 3 (conn_b)
        let execution_order = vec![0, 2, 4, 1, 3];

        let groups = group_queries_by_connection(&queries, &execution_order);

        // Should have 2 groups: conn_a first, then conn_b
        assert_eq!(groups.len(), 2, "Should have 2 connection groups");

        // First group: conn_a with queries 0, 2, 4 in that order
        assert_eq!(groups[0].connection_name, "conn_a");
        assert_eq!(groups[0].query_indices, vec![0, 2, 4]);

        // Second group: conn_b with queries 1, 3 in that order
        assert_eq!(groups[1].connection_name, "conn_b");
        assert_eq!(groups[1].query_indices, vec![1, 3]);
    }

    #[test]
    fn truncate_connection_and_query_label_follows_connection_first_rule() {
        // Use long connection and query names with a small budget
        let connection_name = String::from("production_database_server");
        let query_name = String::from("monthly_sales_report_with_detailed_breakdown");
        let budget = 30; // Total character budget

        let label = truncate_connection_and_query_label(&connection_name, &query_name, budget);

        // The display text should fit within the budget
        assert!(
            label.display_text.len() <= budget,
            "Display text should fit within budget"
        );

        // Connection name should be truncated first
        // The connection name should have ellipsis
        assert!(
            label.connection_name.len() < connection_name.len(),
            "Connection name should be truncated"
        );

        // Neither side should drop below 10 chars until both are at 10
        // (This is verified by the truncation logic)
    }

    #[test]
    fn truncate_connection_and_query_label_preserves_names_when_budget_allows() {
        // Use short names with a large budget
        let connection_name = String::from("conn_a");
        let query_name = String::from("query_1");
        let budget = 100;

        let label = truncate_connection_and_query_label(&connection_name, &query_name, budget);

        // Both names should be preserved when budget allows
        assert_eq!(label.connection_name, "conn_a");
        assert_eq!(label.query_name, "query_1");
    }
}
