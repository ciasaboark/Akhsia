//! The tables and columns of an ODBC database, read with ODBC's own catalog calls, so without SQL for each kind of
//! database.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use odbc_api::{Connection, Cursor, Error as OdbcError};

use super::structure::{TableStructure, Wanted};
use crate::state::ConnectionProfile;

/// How long connecting may take, and connecting and reading together.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const TIMEOUT: Duration = Duration::from_secs(30);

/// The longest name that is read. Longer texts, such as remarks, are not used and may be cut.
const TEXT_WIDTH: usize = 1024;

/// Positions in the results of the catalog calls, which the ODBC standard sets.
const CATALOG: usize = 0;
const SCHEMA: usize = 1;
const TABLE: usize = 2;
const TABLE_KIND: usize = 3;
const COLUMN: usize = 3;
const COLUMN_TYPE: usize = 5;

/// Schemas in which databases describe themselves. They are left out unless they are asked for.
const OWN_SCHEMAS: [&str; 2] = ["information_schema", "sys"];

/// Reads on a thread of its own, because a driver may not keep to the time limits it is given. One that does not is left
/// behind, and what it still finds is dropped.
pub(super) fn read(profile: &ConnectionProfile, wanted: Wanted) -> Result<Vec<TableStructure>, String> {
    let profile = profile.clone();
    within(TIMEOUT, move |deadline| read_until(&profile, &wanted, deadline))
}

fn within<T: Send + 'static>(limit: Duration, work: impl FnOnce(Instant) -> Result<T, String> + Send + 'static) -> Result<T, String> {
    let (sender, receiver) = mpsc::channel();
    let deadline = Instant::now() + limit;
    std::thread::spawn(move || {
        let _ = sender.send(work(deadline));
    });
    receiver.recv_timeout(limit).unwrap_or_else(|error| {
        Err(match error {
            RecvTimeoutError::Timeout => too_slow(limit),
            RecvTimeoutError::Disconnected => String::from("The ODBC driver stopped unexpectedly while it read the database's structure."),
        })
    })
}

fn too_slow(limit: Duration) -> String {
    format!("The database did not answer within {} seconds.", limit.as_secs())
}

fn failed(what: &str, limit: Duration, error: &OdbcError) -> String {
    match error {
        OdbcError::Diagnostics { record, .. } if ["HYT00", "HYT01"].contains(&record.state.as_str()) => too_slow(limit),
        _ => format!("{what}: {error}"),
    }
}

fn read_until(profile: &ConnectionProfile, wanted: &Wanted, deadline: Instant) -> Result<Vec<TableStructure>, String> {
    let connection = super::odbc::open_within(profile, CONNECT_TIMEOUT)?
        .map_err(|error| failed("Unable to connect", CONNECT_TIMEOUT, &error))?;
    let source = Source {
        // Only the database that the connection is for, and not others that the same sign-in can see.
        catalog: connection.current_catalog().unwrap_or_default(),
        connection: &connection,
        deadline,
    };
    let mut tables = wanted.chosen(source.tables(wanted.schema.as_deref())?)?;
    if !wanted.tables.is_empty() {
        for table in &mut tables {
            table.columns = source.columns(table)?;
        }
    }
    Ok(tables)
}

/// One row of a catalog call, as far as its positions are asked for.
type Row = Vec<Option<String>>;

struct Source<'a> {
    connection: &'a Connection<'static>,
    catalog: String,
    deadline: Instant,
}

impl Source<'_> {
    fn tables(&self, schema: Option<&str>) -> Result<Vec<TableStructure>, String> {
        let mut rows = Vec::new();
        // The schema as it was written first, which is quick. Then all of them, as it may be written in another case.
        // Then without patterns, for drivers that do not match a table without a schema to one.
        let as_written = schema.map(pattern);
        for (schema, table) in as_written.as_deref().map(|schema| (schema, "%")).into_iter().chain([("%", "%"), ("", "")]) {
            rows = self.rows(&[CATALOG, SCHEMA, TABLE, TABLE_KIND], |statement| statement.tables_cursor(&self.catalog, schema, table, ""))?;
            rows.retain(|row| self.is_here(row));
            if !rows.is_empty() {
                break;
            }
        }
        Ok(rows.into_iter().filter_map(|row| table_of(row, schema)).collect())
    }

    fn columns(&self, table: &TableStructure) -> Result<Vec<(String, String)>, String> {
        let schema = table.schema.as_deref().map_or_else(String::new, pattern);
        let name = pattern(&table.name);
        let rows = self.rows(&[CATALOG, SCHEMA, TABLE, COLUMN, COLUMN_TYPE], |statement| statement.columns_cursor(&self.catalog, &schema, &name, "%"))?;
        Ok(rows
            .into_iter()
            // The names are patterns to the driver, so that others can fit them as well.
            .filter(|row| self.is_here(row) && filled(&row[SCHEMA]) == table.schema.as_deref() && row[TABLE].as_ref() == Some(&table.name))
            .filter_map(|mut row| Some((row[3].take()?, row[4].take().unwrap_or_default())))
            .collect())
    }

    fn is_here(&self, row: &Row) -> bool {
        self.catalog.is_empty() || filled(&row[0]).is_none_or(|catalog| catalog == self.catalog)
    }

    /// The columns at `positions` of all rows that a catalog call gives.
    fn rows<'s>(
        &'s self,
        positions: &[usize],
        call: impl for<'c> FnOnce(&'c mut odbc_api::Preallocated<odbc_api::handles::StatementImpl<'s>>) -> Result<odbc_api::CursorImpl<odbc_api::handles::StatementRef<'c>>, OdbcError>,
    ) -> Result<Vec<Row>, String> {
        let refused = |error: OdbcError| failed("The ODBC driver could not list tables and columns", TIMEOUT, &error);
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(too_slow(TIMEOUT));
        }
        let mut statement = self.connection.preallocate().map_err(refused)?;
        // Not every driver has this limit; the thread that waits for this one always does.
        let _ = statement.set_query_timeout_sec(left.as_secs().max(1) as usize);
        let mut cursor = call(&mut statement).map_err(refused)?;
        let mut buffer = super::odbc_text::buffer(&mut cursor, 100, TEXT_WIDTH)?;
        let mut cursor = cursor.bind_buffer(&mut buffer).map_err(refused)?;
        let mut rows = Vec::new();
        while let Some(batch) = cursor.fetch().map_err(refused)? {
            if Instant::now() >= self.deadline {
                return Err(too_slow(TIMEOUT));
            }
            for row in 0..batch.num_rows() {
                rows.push(positions.iter().map(|&column| super::odbc_text::value(batch, column, row)).collect::<Result<Row, _>>()?);
            }
        }
        Ok(rows)
    }
}

/// The table that a row describes, unless it is one that the database keeps for itself or is no table at all.
fn table_of(mut row: Row, asked: Option<&str>) -> Option<TableStructure> {
    let schema = row[SCHEMA].take().filter(|schema| !schema.is_empty());
    let own = |name: &str| OWN_SCHEMAS.iter().any(|own| own.eq_ignore_ascii_case(name));
    if schema.as_deref().is_some_and(own) && !asked.is_some_and(own) {
        return None;
    }
    let kind = row[TABLE_KIND].take().unwrap_or_default().trim().to_lowercase();
    let is_table = ["table", "view", "external", "synonym", "alias"].iter().any(|word| kind.contains(word)) && !kind.contains("system");
    let name = row[TABLE].take().filter(|name| !name.is_empty())?;
    is_table.then(|| TableStructure {
        schema,
        name,
        kind: if kind == "base table" { String::from("table") } else { kind },
        columns: Vec::new(),
    })
}

fn filled(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|value| !value.is_empty())
}

/// `name` as a search pattern that fits it. The characters with a meaning in patterns fit themselves, except for the
/// one that takes such a meaning away, for which any character is allowed.
fn pattern(name: &str) -> String {
    name.replace('\\', "_")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(schema: Option<&str>, name: &str, kind: &str) -> Row {
        vec![None, schema.map(str::to_owned), Some(name.to_owned()), Some(kind.to_owned())]
    }

    #[test]
    fn only_tables_and_views_of_the_user_are_listed() {
        let kind = |schema, kind, asked| table_of(row(schema, "t", kind), asked).map(|table| table.kind);
        assert_eq!(kind(Some("a"), "TABLE", None).as_deref(), Some("table"));
        assert_eq!(kind(Some("a"), "BASE TABLE", None).as_deref(), Some("table"));
        assert_eq!(kind(None, "MATERIALIZED VIEW", None).as_deref(), Some("materialized view"));
        for other in ["SYSTEM TABLE", "SYSTEM VIEW", "INDEX", "SEQUENCE", ""] {
            assert_eq!(kind(Some("a"), other, None), None, "{other}");
        }
        assert_eq!(kind(Some("INFORMATION_SCHEMA"), "VIEW", None), None);
        assert_eq!(kind(Some("INFORMATION_SCHEMA"), "VIEW", Some("information_schema")).as_deref(), Some("view"));
        assert_eq!(table_of(row(Some(""), "t", "TABLE"), None).unwrap().schema, None);
    }

    #[test]
    fn a_driver_that_does_not_answer_is_not_waited_for() {
        let started = Instant::now();
        let slow = within(Duration::from_millis(50), |_| {
            std::thread::sleep(Duration::from_secs(5));
            Ok(())
        });
        assert!(slow.unwrap_err().contains("did not answer") && started.elapsed() < Duration::from_secs(4));
        assert_eq!(within(Duration::from_secs(5), |_| Ok(1)), Ok(1));
        assert!(within::<()>(Duration::from_secs(5), |_| panic!("a driver's fault")).unwrap_err().contains("stopped"));
    }

    #[test]
    #[ignore = "Requires the SQLite3 ODBC driver (libsqliteodbc)"]
    fn live_tables_and_columns_through_a_driver() {
        let path = std::env::temp_dir().join(format!("akhsia-structure-{}.sqlite", uuid::Uuid::new_v4()));
        rusqlite::Connection::open(&path).unwrap().execute_batch("create table order_items (id integer, note varchar(20)); create table orderXitems (other text); create view totals as select id from order_items;").unwrap();
        let profile: ConnectionProfile = serde_json::from_value(serde_json::json!({ "id": 1, "name": "Local", "description": null, "connection_type": "odbc", "driver_name": "SQLite3",
            "fields": [{ "key": "database", "label": "Database", "value": path.to_str().unwrap(), "required": true, "mask_in_ui": false, "exclude_from_export": false }] })).unwrap();
        let ask = |tables: &[&str]| read(&profile, Wanted { schema: None, tables: tables.iter().map(|name| (*name).to_owned()).collect(), most: 20 }).unwrap();
        let all: Vec<(String, String)> = ask(&[]).into_iter().map(|table| (table.name, table.kind)).collect();
        assert_eq!(all, [("order_items", "table"), ("orderXitems", "table"), ("totals", "view")].map(|(name, kind)| (name.to_owned(), kind.to_owned())));
        let one = ask(&["ORDER_ITEMS"]);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].columns.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["id", "note"]);
        assert!(one[0].columns.iter().all(|(_, kind)| !kind.is_empty()), "{:?}", one[0].columns);
        std::fs::remove_file(path).unwrap();
    }
}
