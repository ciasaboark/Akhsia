//! One-shot connection verification, independent of report-owned sessions.

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
use crate::state::{ConnectionProfile, ConnectionType};

/// Starts a temporary connection test off the UI thread. Backend functions own
/// and drop their handles before the result is sent; tests never enter the
/// persistent connection manager or change a report's runtime connection state.
pub(crate) fn test_connection(profile: ConnectionProfile, timeout: Duration) -> Receiver<Result<(), String>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let result = probe(&profile, timeout);
        match &result {
            Ok(()) => log::info!("The connection \"{}\" ({}) was tested and works ({} ms)", profile.name, profile.driver_name, started.elapsed().as_millis()),
            Err(error) => log::warn!("The connection \"{}\" ({}) was tested and failed: {error}", profile.name, profile.driver_name),
        }
        crate::analytics::track(
            "connection_tested",
            serde_json::json!({
                "driver": match profile.connection_type {
                    ConnectionType::Sqlite => "sqlite",
                    ConnectionType::Odbc => "odbc",
                },
                "result": if result.is_ok() { "ok" } else { "failed" },
                "duration_ms": crate::analytics::millis(started.elapsed()),
            }),
        );
        let _ = sender.send(result);
    });
    receiver
}

/// Connects once and lets go again. This blocks, and tells nobody.
pub(crate) fn probe(profile: &ConnectionProfile, timeout: Duration) -> Result<(), String> {
    match profile.connection_type {
        ConnectionType::Sqlite => test_sqlite(profile, timeout),
        ConnectionType::Odbc => super::odbc::test_connection(profile, timeout),
    }
}

/// Opens an existing SQLite file in the requested mode and verifies a read without creating it.
fn test_sqlite(profile: &ConnectionProfile, timeout: Duration) -> Result<(), String> {
    let connection = super::sqlite::connect_classified(profile).map_err(|error| error.message)?;
    connection.busy_timeout(timeout).map_err(|error| error.to_string())?;
    connection.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get::<_, i64>(0))
        .map(|_| ()).map_err(|error| format!("Unable to read the SQLite database: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Creates a profile without saving it anywhere, like unsaved editor values.
    fn profile(path: &std::path::Path, allow_writes: bool) -> ConnectionProfile {
        serde_json::from_value(serde_json::json!({"id": 1, "name": "Temporary test", "description": null,
            "driver_name": "SQLite", "connection_type": "sqlite", "allow_writes": allow_writes, "fields": [{
                "key": "database_file", "label": "Database File", "value": path.to_str().unwrap(),
                "required": true, "mask_in_ui": false, "exclude_from_export": false
            }]})).unwrap()
    }

    /// Successful tests must leave no persistent session and must not mutate the database.
    #[test]
    fn temporary_sqlite_test_reads_both_modes_and_releases_connection() {
        let path = std::env::temp_dir().join(format!("akhsia-connection-test-{}.sqlite", uuid::Uuid::new_v4()));
        let observer = rusqlite::Connection::open(&path).unwrap();
        observer.execute_batch("CREATE TABLE entries(value INTEGER); INSERT INTO entries VALUES(1)").unwrap();
        for allow_writes in [false, true] {
            test_connection(profile(&path, allow_writes), Duration::from_secs(2))
                .recv_timeout(Duration::from_secs(3)).unwrap().unwrap();
            // An exclusive lock proves the probe has released its connection/read cursor.
            observer.execute_batch("BEGIN EXCLUSIVE; ROLLBACK").unwrap();
        }
        assert_eq!(observer.query_row("SELECT count(*) FROM entries", [], |row| row.get::<_, i64>(0)).unwrap(), 1);
        drop(observer);
        std::fs::remove_file(&path).unwrap();
        for allow_writes in [false, true] {
            assert!(test_connection(profile(&path, allow_writes), Duration::from_secs(2))
                .recv_timeout(Duration::from_secs(3)).unwrap().is_err());
            assert!(!path.exists(), "Testing a missing file must never create a database.");
        }
    }

    /// Opening a non-database file alone can succeed; the read probe must reject it.
    #[test]
    fn sqlite_test_rejects_invalid_database_contents() {
        let path = std::env::temp_dir().join(format!("akhsia-invalid-test-{}.sqlite", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"This is not a SQLite database").unwrap();
        assert!(test_connection(profile(&path, false), Duration::from_secs(2))
            .recv_timeout(Duration::from_secs(3)).unwrap().is_err());
        std::fs::remove_file(path).unwrap();
    }
}
