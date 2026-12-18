//! Typed authorization boundary between report preparation and database execution.

use super::ExecutableQuery;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

/// A revocation handle retained by the owner of a run after its requests move
/// into timers or worker queues. Cancellation is monotonic and thread-safe.
#[derive(Clone, Debug, Default)]
pub(crate) struct QueryCancellation {
    cancelled: Arc<AtomicBool>,
}

impl QueryCancellation {
    /// Revokes the request without blocking on a database operation already running.
    pub(crate) fn cancel(&self) { self.cancelled.store(true, Ordering::SeqCst); }

    /// Checks cancellation at a dispatch or database execution boundary.
    pub(super) fn is_cancelled(&self) -> bool { self.cancelled.load(Ordering::SeqCst) }
}

/// An immutable query authorized for one dispatch. Private fields and the absence
/// of Clone prevent callers from editing or duplicating an approved request.
/// Unsafe SQL requires a matching, consumable consent issued by the warning UI.
#[derive(Debug)]
pub(crate) struct ApprovedQuery {
    query: ExecutableQuery,
    cancellation: QueryCancellation,
}

impl ApprovedQuery {
    /// Automatically authorizes SQL only when the existing safety classifier
    /// considers it read-only. Rejection must lead to user review, never fallback.
    pub(crate) fn read_only(query: ExecutableQuery, sql_variant: &str) -> Result<Self, String> {
        if !crate::ui::sql_execution_review_reasons(sql_variant, &query.sql).is_empty() {
            return Err(String::from("This query requires explicit approval before execution."));
        }
        Ok(Self { query, cancellation: QueryCancellation::default() })
    }

    /// Consumes one matching SQL-and-parameters entry from actual UI consent.
    /// A different query or a second use of the same approval is rejected.
    pub(crate) fn after_review(
        query: ExecutableQuery,
        consent: &mut crate::app::ExecutionConsent,
    ) -> Result<Self, String> {
        if !consent.take_query_approval(&query) {
            return Err(String::from("The query or its parameters no longer match the approved execution."));
        }
        Ok(Self { query, cancellation: QueryCancellation::default() })
    }

    /// Retains revocation access while the non-cloneable request is transferred to a queue.
    pub(crate) fn cancellation_handle(&self) -> QueryCancellation { self.cancellation.clone() }

    /// Returns whether dispatch/execution must skip this previously approved request.
    pub(crate) fn is_cancelled(&self) -> bool { self.cancellation.is_cancelled() }

    /// Borrows the immutable payload inside the execution module only.
    pub(super) fn query(&self) -> &ExecutableQuery {
        &self.query
    }

    /// Allows backend enforcement tests to issue intentional writes without a GTK dialog.
    #[cfg(test)]
    pub(super) fn for_test(query: ExecutableQuery) -> Self {
        Self { query, cancellation: QueryCancellation::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All SQL in a request must pass the classifier, including later statements.
    #[test]
    fn automatic_approval_rejects_writes_and_mixed_statements() {
        /*
         * Future callers must not gain write access merely by calling the
         * manager directly. Exercise the automatic constructor, including a
         * harmless first statement that could otherwise hide a later write.
         */
        for sql in ["UPDATE entries SET value = 2", "INSERT INTO entries VALUES(1)",
            "DELETE FROM entries", "SELECT 1; DROP TABLE entries", "unrecognized driver syntax"] {
            assert!(ApprovedQuery::read_only(ExecutableQuery {
                sql: sql.to_string(), params: Vec::new(),
            }, "Generic SQL").is_err(), "Explicit consent is required for {sql}");
        }
        assert!(ApprovedQuery::read_only(ExecutableQuery {
            sql: String::from("SELECT ?"),
            params: vec![super::super::QueryParameter::Text(String::from("DROP TABLE entries"))],
        }, "Generic SQL").is_ok(), "Bound text values are data, not executable statements.");
    }
}
