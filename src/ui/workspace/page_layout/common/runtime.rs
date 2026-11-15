use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::state::{
    ColumnValueTypeV1, CurrentQueryColumnV1, PageObjectKindV1, PageObjectV1, QueryResult,
    QueryTableFrameObjectV1,
};
use crate::ui::workspace::page_layout::common::query_table_matching::reconcile_query_table_columns;

/// Reasons a page-set browser preview may need to refresh.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PageSetRefreshReasonV1 {
    /// A query result changed after a rerun or refresh.
    QueryResultUpdate,
}

/// Payload published when page-set rendering needs to be invalidated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReportRefreshInvalidationV1 {
    /// Stable report identifier used to route the invalidation to the active workspace.
    pub(crate) report_id: u64,
    /// Ordered query names that were affected by the invalidation.
    pub(crate) changed_query_names: Vec<String>,
    /// Why the refresh was requested.
    pub(crate) reason: PageSetRefreshReasonV1,
}

/// Callback used to publish report refresh invalidations during tests and live refresh flows.
type ReportRefreshInvalidationHookV1 = Rc<dyn Fn(ReportRefreshInvalidationV1)>;

thread_local! {
    /// Stores the currently installed report refresh invalidation hook.
    static REPORT_REFRESH_INVALIDATION_HOOK: RefCell<Option<ReportRefreshInvalidationHookV1>> =
        const { RefCell::new(None) };
}

/// Installs the callback used to publish report refresh invalidations.
#[allow(dead_code)]
pub(crate) fn install_report_refresh_invalidation_hooks(
    on_invalidate: ReportRefreshInvalidationHookV1,
) {
    REPORT_REFRESH_INVALIDATION_HOOK.with(|hook| {
        hook.replace(Some(on_invalidate));
    });
}

/// Clears the current report refresh invalidation hook.
#[allow(dead_code)]
pub(crate) fn clear_report_refresh_invalidation_hooks() {
    REPORT_REFRESH_INVALIDATION_HOOK.with(|hook| {
        hook.replace(None);
    });
}

/// Publishes one report refresh invalidation event if a hook has been installed.
pub(crate) fn publish_report_refresh_invalidation(
    invalidation: ReportRefreshInvalidationV1,
) -> bool {
    REPORT_REFRESH_INVALIDATION_HOOK.with(|hook| {
        if let Some(callback) = hook.borrow().as_ref() {
            callback(invalidation);
            true
        } else {
            false
        }
    })
}

/// Captures the live query-result metadata needed to build page-layout previews.
#[derive(Clone, Debug, Default)]
pub(crate) struct PageLayoutQueryRuntime {
    /// Live query result column names keyed by report query UUID text.
    pub(crate) query_result_column_names_by_query_id: HashMap<String, Vec<String>>,
    /// Live query result rows keyed by report query UUID text.
    pub(crate) query_results_by_query_id: HashMap<String, QueryResult>,
    /// Live result column metadata, including SQL source expressions, by query UUID text.
    pub(crate) query_result_columns_by_query_id: HashMap<String, Vec<CurrentQueryColumnV1>>,
}

impl PageLayoutQueryRuntime {
    /// Builds a runtime metadata snapshot from the current ordered query UUID texts and results.
    pub(crate) fn from_query_results(
        query_ids: &[String],
        query_results: &[Option<&QueryResult>],
    ) -> Self {
        let query_result_column_names_by_query_id = query_ids
            .iter()
            .enumerate()
            .map(|(index, query_id)| {
                let query_result_column_names = query_results
                    .get(index)
                    .and_then(|result| result.as_ref())
                    .map(|result| {
                        result
                            .columns
                            .iter()
                            .map(|column| column.name.clone())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                (query_id.clone(), query_result_column_names)
            })
            .collect::<HashMap<_, _>>();
        let query_results_by_query_id = query_ids
            .iter()
            .enumerate()
            .filter_map(|(index, query_id)| {
                query_results
                    .get(index)
                    .and_then(|result| *result)
                    .cloned()
                    .map(|result| (query_id.clone(), result))
            })
            .collect::<HashMap<_, _>>();

        let query_result_columns_by_query_id = query_results_by_query_id
            .iter()
            .map(|(name, result)| (name.clone(), result.current_query_columns()))
            .collect();

        Self {
            query_result_column_names_by_query_id,
            query_results_by_query_id,
            query_result_columns_by_query_id,
        }
    }

    /// Returns the live query result column names for one query table's bound query.
    pub(crate) fn live_query_result_column_names(
        &self,
        query_table_frame: &QueryTableFrameObjectV1,
        fallback_query_result_column_names: &[String],
    ) -> Vec<String> {
        let Some(query_uuid) = query_table_frame.query_uuid() else {
            return fallback_query_result_column_names.to_vec();
        };
        self.query_result_column_names_by_query_id
            .get(&query_uuid.to_string())
            .cloned()
            .unwrap_or_else(|| fallback_query_result_column_names.to_vec())
    }

    /// Converts the live query result names for one query table into runtime metadata.
    pub(crate) fn live_query_result_columns(
        &self,
        query_table_frame: &QueryTableFrameObjectV1,
        fallback_query_result_column_names: &[String],
    ) -> Vec<CurrentQueryColumnV1> {
        let names = self
            .live_query_result_column_names(query_table_frame, fallback_query_result_column_names);
        if let Some(columns) = self
            .query_result_columns_by_query_id
            .get(&query_table_frame.query_uuid().map(|uuid| uuid.to_string()).unwrap_or_default())
            && columns.len() == names.len()
        {
            return columns.clone();
        }
        names
            .into_iter()
            .enumerate()
            .map(|(index, name)| {
                CurrentQueryColumnV1::new(None, name, index, ColumnValueTypeV1::Unknown)
            })
            .collect()
    }

    /// Reconciles query-table widgets in one page set against the live query result columns.
    pub(crate) fn reconcile_query_table_objects(
        &self,
        objects: Vec<PageObjectV1>,
        fallback_query_result_column_names: &[String],
    ) -> Vec<PageObjectV1> {
        objects
            .into_iter()
            .map(|mut object| {
                if let Some(query_table_frame) = query_table_frame_object_mut(&mut object) {
                    let live_columns = self.live_query_result_columns(
                        query_table_frame,
                        fallback_query_result_column_names,
                    );
                    query_table_frame.table.columns = reconcile_query_table_columns(
                        &query_table_frame.table.columns,
                        &live_columns,
                    );
                }
                object
            })
            .collect()
    }
}

/// Returns the query-table payload stored inside one page object for mutation.
fn query_table_frame_object_mut(object: &mut PageObjectV1) -> Option<&mut QueryTableFrameObjectV1> {
    let PageObjectKindV1::QueryTable(table) = &mut object.kind else {
        return None;
    };
    Some(table)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::PageLayoutQueryRuntime;
    use super::{
        PageSetRefreshReasonV1, ReportRefreshInvalidationV1,
        clear_report_refresh_invalidation_hooks, install_report_refresh_invalidation_hooks,
        publish_report_refresh_invalidation,
    };
    use crate::state::{
        LengthV1, PageObjectKindV1, PageObjectV1, QueryResult, QueryTableColumnV1,
        QueryTableFrameObjectV1, QueryTableObjectV1, RectV1, ResultColumn,
    };

    /// Confirms the runtime keeps query results keyed by the saved query name.
    #[test]
    fn runtime_maps_results_by_query_name() {
        let runtime = PageLayoutQueryRuntime::from_query_results(
            &["Sales".to_string(), "Inventory".to_string()],
            &[
                Some(&QueryResult {
                    columns: vec![ResultColumn {
                        name: "amount".to_string(),
                        source: None,
                    }],
                    rows: Vec::new(),
                    row_count: 0,
                }),
                None,
            ],
        );

        assert_eq!(
            runtime
                .query_result_column_names_by_query_id
                .get("Sales")
                .cloned()
                .unwrap_or_default(),
            vec!["amount".to_string()]
        );
        assert!(
            runtime
                .query_result_column_names_by_query_id
                .get("Inventory")
                .map(|names| names.is_empty())
                .unwrap_or(false),
            "Missing results should still produce an entry for the query name."
        );
    }

    /// Confirms query-table reconciliation uses live query names when available.
    #[test]
    fn runtime_reconciles_query_tables_against_live_results() {
        let runtime = PageLayoutQueryRuntime::from_query_results(
            &["2d0040ad-214e-54bf-88ef-80c9f0c84ebd".to_string()],
            &[Some(&QueryResult {
                columns: vec![
                    ResultColumn {
                        name: "first".to_string(),
                        source: None,
                    },
                    ResultColumn {
                        name: "second".to_string(),
                        source: None,
                    },
                ],
                rows: Vec::new(),
                row_count: 0,
            })],
        );
        let objects = vec![PageObjectV1::new(
            "query-table".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(200.0),
                LengthV1::points(120.0),
            ),
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                query_id: "2d0040ad-214e-54bf-88ef-80c9f0c84ebd".to_string(),
                table: {
                    let mut table = QueryTableObjectV1::new();
                    table.columns.push(QueryTableColumnV1::field(
                        "source:stable-1".to_string(),
                        "first".to_string(),
                        "First".to_string(),
                    ));
                    table
                },
            }),
        )];

        let reconciled = runtime.reconcile_query_table_objects(objects, &[]);
        let PageObjectKindV1::QueryTable(query_table) = &reconciled[0].kind else {
            panic!("Expected the test object to remain a query-table widget.");
        };
        assert_eq!(query_table.table.columns.len(), 2);
        assert_eq!(query_table.table.columns[0].label, "First");
        assert_eq!(query_table.table.columns[1].label, "second");
    }

    /// Confirms the report refresh invalidation hook receives the published payload.
    #[test]
    fn report_refresh_invalidation_hook_receives_query_result_updates() {
        let captured = Rc::new(RefCell::new(Vec::new()));
        let captured_for_hook = captured.clone();
        install_report_refresh_invalidation_hooks(Rc::new(move |invalidation| {
            captured_for_hook.borrow_mut().push(invalidation);
        }));

        let published = publish_report_refresh_invalidation(ReportRefreshInvalidationV1 {
            report_id: 17,
            changed_query_names: vec!["Sales".to_string()],
            reason: PageSetRefreshReasonV1::QueryResultUpdate,
        });

        clear_report_refresh_invalidation_hooks();

        assert!(published);
        assert_eq!(captured.borrow().len(), 1);
        assert_eq!(captured.borrow()[0].report_id, 17);
        assert_eq!(captured.borrow()[0].changed_query_names, vec!["Sales"]);
        assert!(matches!(
            captured.borrow()[0].reason,
            PageSetRefreshReasonV1::QueryResultUpdate
        ));
    }

    /// Confirms publish returns false when no invalidation hook has been installed.
    #[test]
    fn report_refresh_invalidation_publish_without_hook_is_noop() {
        clear_report_refresh_invalidation_hooks();

        let published = publish_report_refresh_invalidation(ReportRefreshInvalidationV1 {
            report_id: 1,
            changed_query_names: vec![],
            reason: PageSetRefreshReasonV1::QueryResultUpdate,
        });

        assert!(!published);
    }
}
