//! Remembers what checking a piece of SQL found, so that SQL that has not changed is not parsed again.
//!
//! The check is asked for on every change of the application's state, and parsing a long query takes long enough to be
//! felt. A result depends on nothing but the dialect and the SQL, and both are compared in full, so a remembered result
//! is never one for other SQL.

use std::cell::RefCell;
use std::collections::HashMap;

/// How much SQL is remembered, in bytes, before what was not asked for lately is forgotten.
const REMEMBERED_BYTES: usize = 2 * 1024 * 1024;

/// The unsafe statements found in SQL, or nothing when it could not be parsed.
type Found = Option<Vec<String>>;

/// Results by the SQL they are for, with their dialects. When `recent` is full it takes the place of `older`, so that
/// what is still being asked for stays and the rest goes.
struct SqlCheckMemo {
    recent: HashMap<String, Vec<(String, Found)>>,
    older: HashMap<String, Vec<(String, Found)>>,
    recent_bytes: usize,
    limit: usize,
}

impl SqlCheckMemo {
    fn new(limit: usize) -> Self {
        Self { recent: HashMap::new(), older: HashMap::new(), recent_bytes: 0, limit }
    }

    fn find(&mut self, dialect: &str, sql: &str) -> Option<Found> {
        let of_dialect = |results: &Vec<(String, Found)>| {
            results.iter().find(|(known, _)| known == dialect).map(|(_, found)| found.clone())
        };
        if let Some(found) = self.recent.get(sql).and_then(of_dialect) {
            return Some(found);
        }
        let found = self.older.get(sql).and_then(of_dialect)?;
        self.keep(dialect, sql, found.clone());
        Some(found)
    }

    fn keep(&mut self, dialect: &str, sql: &str, found: Found) {
        if self.recent_bytes >= self.limit {
            self.older = std::mem::take(&mut self.recent);
            self.recent_bytes = 0;
        }
        self.recent_bytes += sql.len();
        self.recent.entry(sql.to_owned()).or_default().push((dialect.to_owned(), found));
    }
}

thread_local! {
    static MEMO: RefCell<SqlCheckMemo> = RefCell::new(SqlCheckMemo::new(REMEMBERED_BYTES));
    /// How many checks were made, and not remembered, on this thread.
    #[cfg(test)]
    static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Returns what checking `sql` found, making the check with `check` only when its result is not known yet.
pub(super) fn remembered(dialect: &str, sql: &str, check: impl FnOnce() -> Found) -> Found {
    if let Some(found) = MEMO.with_borrow_mut(|memo| memo.find(dialect, sql)) {
        return found;
    }
    #[cfg(test)]
    MADE.set(MADE.get() + 1);
    let found = check();
    MEMO.with_borrow_mut(|memo| memo.keep(dialect, sql, found.clone()));
    found
}

#[cfg(test)]
pub(crate) fn checks_made() -> usize {
    MADE.get()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{sql_execution_review_reasons, unsafe_sql_statement_names};

    #[test]
    fn sql_is_checked_again_only_when_it_or_its_dialect_differs() {
        let start = checks_made();
        let ask = |dialect, sql, found: &str| {
            let answer = Some(vec![found.to_owned()]);
            remembered(dialect, sql, move || answer).unwrap()
        };
        assert_eq!(ask("SQLite", "memo 1", "first"), ["first"]);
        assert_eq!(ask("SQLite", "memo 1", "again"), ["first"]);
        assert_eq!(checks_made() - start, 1);

        assert_eq!(ask("SQLite", "memo 2", "other SQL"), ["other SQL"]);
        assert_eq!(ask("MySQL", "memo 1", "other dialect"), ["other dialect"]);
        assert_eq!(ask("SQLite", "memo 1", "again"), ["first"]);
        assert_eq!(checks_made() - start, 3);
    }

    #[test]
    fn sql_that_cannot_be_parsed_still_needs_review_when_it_is_remembered() {
        let start = checks_made();
        for _ in 0..2 {
            assert!(unsafe_sql_statement_names("SQLite", "selekt memo from").is_empty());
            assert_eq!(sql_execution_review_reasons("SQLite", "selekt memo from"), ["SQL that could not be classified"]);
        }
        assert_eq!(checks_made() - start, 1, "both questions are answered by one check");
        assert!(!sql_execution_review_reasons("SQLite", "select 'memo\0'").is_empty());
    }

    #[test]
    fn what_is_still_asked_for_is_kept_and_the_rest_is_forgotten() {
        let mut memo = SqlCheckMemo::new(40);
        let kept = Some(vec![String::from("kept")]);
        memo.keep("SQLite", "select 'in use'", kept.clone());
        memo.keep("SQLite", "select 'not in use'", None);
        for number in 0..50 {
            memo.keep("SQLite", &format!("select {number:08}"), None);
            assert_eq!(memo.find("SQLite", "select 'in use'"), Some(kept.clone()));
        }
        assert_eq!(memo.find("SQLite", "select 'not in use'"), None);
        assert!(memo.recent.len() + memo.older.len() < 12, "old results are let go");
    }
}
