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
}
