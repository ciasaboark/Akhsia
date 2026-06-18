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
}
