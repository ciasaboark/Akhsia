/// Returns the initial query execution order for a report with `query_count` queries.
pub(crate) fn initial_query_execution_order(query_count: usize) -> Vec<usize> {
    (0..query_count).collect()
}

/// Returns refresh order starting at the active query, alternating left and right.
pub(crate) fn refresh_query_execution_order(query_count: usize, active_index: usize) -> Vec<usize> {
    if query_count == 0 {
        return Vec::new();
    }

    let active_index = active_index.min(query_count - 1);
    let mut order = vec![active_index];
    let mut distance = 1;

    while order.len() < query_count {
        if let Some(left_index) = active_index.checked_sub(distance) {
            order.push(left_index);
        }

        let right_index = active_index + distance;
        if right_index < query_count {
            order.push(right_index);
        }

        distance += 1;
    }

    order
}

#[cfg(test)]
mod tests {
    use super::{initial_query_execution_order, refresh_query_execution_order};

    /// Confirms initial report load runs query tabs from left to right.
    #[test]
    fn initial_execution_order_runs_queries_in_report_order() {
        /*
         * Initial load should feel deterministic and should populate the first
         * visible tab first, followed by the remaining tabs in the same order
         * the report author configured in the editor.
         */
        assert_eq!(
            initial_query_execution_order(4),
            vec![0, 1, 2, 3],
            "Initial execution should use report query order."
        );
    }

    /// Confirms refresh from a middle tab alternates nearest left and right.
    #[test]
    fn refresh_execution_order_alternates_nearest_queries_from_middle() {
        /*
         * Manual refresh should prioritize what the user is currently viewing,
         * then update nearby tabs so adjacent context becomes fresh before
         * distant tabs.
         */
        assert_eq!(
            refresh_query_execution_order(5, 2),
            vec![2, 1, 3, 0, 4],
            "Refresh should execute active, nearest-left, nearest-right, then continue outward."
        );
    }

    /// Confirms refresh from the first tab falls back to the right side.
    #[test]
    fn refresh_execution_order_from_first_query_runs_rightward() {
        /*
         * There is no left side when the first tab is active, so the scheduler
         * should simply walk right without producing duplicate or invalid
         * indices.
         */
        assert_eq!(
            refresh_query_execution_order(4, 0),
            vec![0, 1, 2, 3],
            "Refresh from the first query should run the active query then the right-side tabs."
        );
    }

    /// Confirms refresh from the last tab falls back to the left side.
    #[test]
    fn refresh_execution_order_from_last_query_runs_leftward() {
        /*
         * There is no right side when the last tab is active. The same outward
         * algorithm should still produce a complete order by walking left.
         */
        assert_eq!(
            refresh_query_execution_order(4, 3),
            vec![3, 2, 1, 0],
            "Refresh from the last query should run the active query then the left-side tabs."
        );
    }

    /// Confirms out-of-range active indices are clamped to the last query.
    #[test]
    fn refresh_execution_order_clamps_invalid_active_index() {
        /*
         * The active tab index can become stale after query deletion. Clamping
         * keeps the scheduler safe until the UI syncs the selected tab.
         */
        assert_eq!(
            refresh_query_execution_order(3, 99),
            vec![2, 1, 0],
            "Out-of-range active indices should behave as if the last query were active."
        );
    }
}
