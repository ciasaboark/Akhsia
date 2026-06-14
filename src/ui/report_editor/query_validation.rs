use std::collections::HashSet;

use crate::state::ReportQuery;

/// Returns whether all query names are unique after trimming whitespace.
pub(crate) fn query_names_are_unique(queries: &[ReportQuery]) -> bool {
    first_duplicate_query_name(queries).is_none()
}

/// Returns the first duplicate query name found in query-list order.
pub(crate) fn first_duplicate_query_name(queries: &[ReportQuery]) -> Option<String> {
    let mut seen = HashSet::new();
    for query in queries {
        let name = query.name.trim();
        if name.is_empty() {
            continue;
        }
        if !seen.insert(name.to_string()) {
            return Some(name.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{first_duplicate_query_name, query_names_are_unique};
    use crate::state::{QueryPart, ReportQuery};

    /// Builds one minimal query for query-name validation tests.
    fn report_query(name: &str) -> ReportQuery {
        ReportQuery {
            query_uuid: ReportQuery::new_uuid(),
            name: name.to_string(),
            sql_variant: String::from("Generic SQL"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            connection_name: Some(String::from("Local")),
        }
    }

    /// Confirms duplicate names are detected using user-visible trimmed names.
    #[test]
    fn detects_duplicate_query_names_after_trimming() {
        /*
         * The editor shows query names without meaningful leading/trailing
         * whitespace. Treating "Audit" and " Audit " as different names would
         * make result tabs ambiguous even though they look identical to users.
         */
        let queries = vec![
            report_query("Query 1"),
            report_query(" Audit "),
            report_query("Audit"),
        ];

        assert_eq!(
            first_duplicate_query_name(&queries).as_deref(),
            Some("Audit"),
            "Duplicate detection should return the first duplicate visible query name."
        );
        assert!(
            !query_names_are_unique(&queries),
            "Query-list submit validation should reject duplicate visible names."
        );
    }

    /// Confirms unique query names pass validation.
    #[test]
    fn accepts_unique_query_names() {
        /*
         * Normal multi-query reports should not be blocked by the name helper
         * when each visible tab label is unique.
         */
        let queries = vec![report_query("Query 1"), report_query("Audit")];

        assert!(
            query_names_are_unique(&queries),
            "Distinct query names should be accepted by query-list validation."
        );
        assert_eq!(
            first_duplicate_query_name(&queries),
            None,
            "No duplicate query name should be reported for a valid list."
        );
    }
}
