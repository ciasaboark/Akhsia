//! Scheduling primitives independent of GTK windows and database connections.

pub(crate) mod configuration;
pub(crate) mod manager;
pub(crate) mod output;
pub(crate) mod outputs;
pub(crate) mod recurrence;
pub(crate) mod runner;

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashSet};

/// Hard limit on catch-up work for a report, not a per-batch dispatch limit.
pub(crate) const MAX_MISSED_OCCURRENCES: usize = 50;

/// Waiting work is ordered by priority, then oldest scheduled occurrence first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct QueuedOccurrence {
    pub(crate) run_id: String,
    pub(crate) job_name: String,
    pub(crate) scheduled_at: i64,
    pub(crate) priority: QueuePriority,
}

/// Newly due work takes precedence over historical catch-up work.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum QueuePriority {
    CatchUp,
    Due,
    Manual,
}

impl Ord for QueuedOccurrence {
    /// Reverses timestamp/identity comparisons because BinaryHeap is a max heap.
    fn cmp(&self, other: &Self) -> Ordering {
        self.priority
            .cmp(&other.priority)
            .then_with(|| other.scheduled_at.cmp(&self.scheduled_at))
            .then_with(|| other.run_id.cmp(&self.run_id))
            .then_with(|| other.job_name.cmp(&self.job_name))
    }
}

impl PartialOrd for QueuedOccurrence {
    /// Uses the same deterministic total ordering as the dispatch heap.
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// In-memory dispatch index; persistent occurrence state remains authoritative.
#[derive(Default)]
pub(crate) struct JobQueue {
    entries: BinaryHeap<QueuedOccurrence>,
    identities: HashSet<String>,
}

impl JobQueue {
    /// Inserts an occurrence once even if reconciliation encounters it again.
    pub(crate) fn enqueue(&mut self, occurrence: QueuedOccurrence) -> bool {
        if !self.identities.insert(occurrence.run_id.clone()) {
            return false;
        }
        self.entries.push(occurrence);
        true
    }

    /// Returns the next waiting occurrence; the dispatcher must claim it in SQLite.
    pub(crate) fn pop(&mut self) -> Option<QueuedOccurrence> {
        let occurrence = self.entries.pop()?;
        self.identities.remove(&occurrence.run_id);
        Some(occurrence)
    }

    /// Removes a waiting occurrence after its cancellation has been persisted.
    pub(crate) fn cancel(&mut self, run_id: &str) -> bool {
        if !self.identities.remove(run_id) {
            return false;
        }
        self.entries.retain(|entry| entry.run_id != run_id);
        true
    }

    /// Lists pending work in the same order the dispatcher will use.
    pub(crate) fn pending(&self) -> Vec<QueuedOccurrence> {
        let mut entries = self.entries.clone().into_sorted_vec();
        entries.reverse();
        entries
    }
}

/// Finds the exclusive lower bound for missed runs, excluding disabled periods.
pub(crate) fn missed_since(last_enabled: i64, last_run: Option<i64>) -> i64 {
    last_enabled.max(last_run.unwrap_or(last_enabled))
}

/// Accepts only schedule expressions, never full crontab command lines.
pub(crate) fn parse_cron(expression: &str) -> Result<croner::Cron, String> {
    if expression.split_whitespace().count() != 5 || expression.contains(['\n', '\r']) {
        return Err(
            "Enter five cron fields: minute hour day-of-month month day-of-week.".to_owned(),
        );
    }
    expression
        .parse()
        .map_err(|error: croner::errors::CronError| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds waiting work without coupling ordering tests to persistence.
    fn occurrence(id: &str, at: i64, priority: QueuePriority) -> QueuedOccurrence {
        QueuedOccurrence {
            run_id: id.into(),
            job_name: "Example".into(),
            scheduled_at: at,
            priority,
        }
    }

    /// Current work must overtake backlogs while each class remains chronological.
    #[test]
    fn priority_order_and_cancellation_are_consistent() {
        let mut queue = JobQueue::default();
        queue.enqueue(occurrence("old", 1, QueuePriority::CatchUp));
        queue.enqueue(occurrence("later", 20, QueuePriority::Due));
        queue.enqueue(occurrence("first", 10, QueuePriority::Due));
        // Reconciliation may see an existing occurrence repeatedly; it must not
        // create duplicate pending entries or replace its original scheduling data.
        assert!(!queue.enqueue(occurrence("first", 30, QueuePriority::Due)));
        assert_eq!(
            queue
                .pending()
                .iter()
                .map(|e| e.run_id.as_str())
                .collect::<Vec<_>>(),
            ["first", "later", "old"]
        );
        assert!(queue.cancel("later"));
        assert!(!queue.cancel("later"));
        assert_eq!(queue.pop().unwrap().run_id, "first");
        assert_eq!(queue.pop().unwrap().run_id, "old");
        assert!(queue.pop().is_none());
    }

    /// Disabled periods and already-run periods are both excluded from catch-up.
    #[test]
    fn cutoff_uses_the_more_recent_boundary() {
        assert_eq!(missed_since(100, None), 100);
        assert_eq!(missed_since(100, Some(50)), 100);
        assert_eq!(missed_since(100, Some(150)), 150);
    }

    /// Keep the public format predictable even though the parser supports extras.
    #[test]
    fn validates_five_field_expressions_without_commands() {
        for expression in ["0 9 * * *", "*/15 * * * *", "0 9 * * MON-FRI"] {
            assert!(parse_cron(expression).is_ok(), "{expression}");
        }
        for expression in [
            "0 0 9 * * *",
            "0 9 * * * command",
            "@daily",
            "61 9 * * *",
            "0 9\n* * *",
        ] {
            assert!(parse_cron(expression).is_err(), "{expression}");
        }
    }
}
