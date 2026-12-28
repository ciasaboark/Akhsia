//! The tables and columns of an ODBC database, read with ODBC's own catalog calls, so without SQL for each kind of
//! database.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use odbc_api::handles::{SqlText, Statement, StatementImpl, slice_to_utf8};
use odbc_api::{Connection, Cursor, Error as OdbcError};

use super::structure::{TableStructure, Wanted};
use crate::sql_completion::{SqlMetadata, SqlName, SqlNamesFound, SqlNamesWanted, SqlSchemaMetadata, SqlTableMetadata, SqlWrittenName};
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
        stop: &AtomicBool::new(false),
    };
    let mut tables = wanted.chosen(source.tables(wanted.schema.as_deref())?)?;
    if !wanted.tables.is_empty() {
        for table in &mut tables {
            table.columns = source.columns(table)?;
        }
    }
    Ok(tables)
}

/// Reads names for the SQL editor through a connection that is open already. Setting `stop` ends it early, but not while
/// the driver is waiting for the database.
pub(super) fn names(connection: &Connection<'static>, wanted: &SqlNamesWanted, stop: &AtomicBool) -> Result<SqlNamesFound, String> {
    let source = |catalog| Source { connection, catalog, deadline: Instant::now() + TIMEOUT, stop };
    match wanted {
        SqlNamesWanted::Overview => {
            let source = source(connection.current_catalog().unwrap_or_default());
            let schemas = by_schema(source.tables(None)?);
            Ok(SqlNamesFound::Overview(SqlMetadata {
                schemas,
                quote: connection.identifier_quote_char().ok().flatten().filter(|quote| !quote.is_whitespace()),
                database: source.catalog,
                ..SqlMetadata::default()
            }))
        }
        SqlNamesWanted::Databases => Ok(SqlNamesFound::Databases(source(connection.current_catalog().unwrap_or_default()).databases()?)),
        SqlNamesWanted::Described(name) => Ok(SqlNamesFound::Columns(prepared(source(String::new()).described(name)?))),
        SqlNamesWanted::Database(name) => Ok(SqlNamesFound::Database(by_schema(source(name.clone()).tables(None)?))),
        SqlNamesWanted::Columns(table) => {
            let wanted = TableStructure {
                schema: (!table.schema.is_empty()).then(|| table.schema.clone()),
                name: table.name.clone(),
                kind: String::new(),
                columns: Vec::new(),
            };
            let source = source(table.database.clone());
            let parts = [&table.database, &table.schema, &table.name].into_iter().filter(|part| !part.is_empty());
            let name: Vec<_> = parts.map(|part| SqlWrittenName { name: part.clone(), is_quoted: true }).collect();
            // Describing one table can be far quicker than searching the catalog, but needs the right to read the table.
            let columns = source.described(&name).or_else(|error| {
                log::debug!("A table could not be described, so its fields are looked up: {error}");
                source.columns(&wanted).map(|columns| columns.into_iter().map(|(name, _)| name).collect())
            })?;
            Ok(SqlNamesFound::Columns(prepared(columns)))
        }
    }
}

fn prepared(names: Vec<String>) -> Vec<SqlName> {
    names.into_iter().map(SqlName::from).collect()
}

fn by_schema(tables: Vec<TableStructure>) -> Vec<SqlSchemaMetadata> {
    let tables = Wanted::default().chosen(tables).unwrap_or_default();
    let mut schemas: Vec<SqlSchemaMetadata> = Vec::new();
    for table in tables {
        let name = table.schema.unwrap_or_default();
        if schemas.last().is_none_or(|schema| schema.name != name) {
            schemas.push(SqlSchemaMetadata { name, tables: Vec::new() });
        }
        if let Some(schema) = schemas.last_mut() {
            schema.tables.push(SqlTableMetadata { name: table.name.into(), columns: None });
        }
    }
    schemas
}

/// One row of a catalog call, as far as its positions are asked for.
type Row = Vec<Option<String>>;

struct Source<'a> {
    connection: &'a Connection<'static>,
    catalog: String,
    deadline: Instant,
    stop: &'a AtomicBool,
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

    /// The other databases that the connection can read. The standard has a call of its own for this: all catalogs, with
    /// the schema and the table empty.
    fn databases(&self) -> Result<Vec<String>, String> {
        let rows = self.rows(&[CATALOG], |statement| statement.tables_cursor("%", "", "", ""))?;
        let mut names: Vec<String> = rows.into_iter().filter_map(|mut row| row[0].take()).filter(|name| !name.is_empty() && *name != self.catalog).collect();
        names.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
        names.dedup();
        Ok(names)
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

    /// The columns that a query on the table would have. The query is prepared but not run, and would find no rows.
    fn described(&self, name: &[SqlWrittenName]) -> Result<Vec<String>, String> {
        let quote = self.connection.identifier_quote_char().ok().flatten().filter(|quote| !quote.is_whitespace()).unwrap_or('"');
        let sql = format!("SELECT * FROM {} WHERE 1 = 0", written(name, quote));
        let refused = |error: OdbcError| failed("The database could not describe the table", TIMEOUT, &error);
        let left = self.time_left()?;
        let mut statement = self.connection.preallocate().map_err(refused)?.into_handle();
        let _ = statement.set_query_timeout_sec(left);
        let columns = column_names(&mut statement, &sql).map_err(refused);
        if columns.is_err() && self.connection.is_dead().unwrap_or(true) {
            // See `rows`.
            std::mem::forget(statement);
        }
        columns
    }

    /// In seconds.
    fn time_left(&self) -> Result<usize, String> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() { Err(too_slow(TIMEOUT)) } else { Ok(left.as_secs().max(1) as usize) }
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
        let left = self.time_left()?;
        let mut statement = self.connection.preallocate().map_err(refused)?;
        // Not every driver has this limit; the thread that waits for this one always does.
        let _ = statement.set_query_timeout_sec(left);
        let rows = self.fetch(&mut statement, positions, call, refused);
        if rows.is_err() && self.connection.is_dead().unwrap_or(true) {
            // Freeing a statement of a lost connection fails, and the library panics then. The driver frees it with the
            // connection.
            std::mem::forget(statement);
        }
        rows
    }

    fn fetch<'s>(
        &self,
        statement: &mut odbc_api::Preallocated<odbc_api::handles::StatementImpl<'s>>,
        positions: &[usize],
        call: impl for<'c> FnOnce(&'c mut odbc_api::Preallocated<odbc_api::handles::StatementImpl<'s>>) -> Result<odbc_api::CursorImpl<odbc_api::handles::StatementRef<'c>>, OdbcError>,
        refused: impl Fn(OdbcError) -> String,
    ) -> Result<Vec<Row>, String> {
        let mut cursor = call(statement).map_err(&refused)?;
        let mut buffer = super::odbc_text::buffer(&mut cursor, 100, TEXT_WIDTH)?;
        let mut cursor = cursor.bind_buffer(&mut buffer).map_err(&refused)?;
        let mut rows = Vec::new();
        while let Some(batch) = cursor.fetch().map_err(&refused)? {
            if Instant::now() >= self.deadline {
                return Err(too_slow(TIMEOUT));
            }
            if self.stop.load(Ordering::Relaxed) {
                return Err(String::from("The names are not needed any more."));
            }
            for row in 0..batch.num_rows() {
                rows.push(positions.iter().map(|&column| super::odbc_text::value(batch, column, row)).collect::<Result<Row, _>>()?);
            }
        }
        Ok(rows)
    }
}

fn column_names(statement: &mut StatementImpl<'_>, sql: &str) -> Result<Vec<String>, OdbcError> {
    statement.prepare(&SqlText::new(sql)).into_result(statement)?;
    let count = statement.num_result_cols().into_result(statement)?;
    let mut names = Vec::new();
    for column in 1..=u16::try_from(count).unwrap_or_default() {
        let mut name = Vec::with_capacity(TEXT_WIDTH);
        statement.col_name(column, &mut name).into_result(statement)?;
        names.extend(slice_to_utf8(&name));
    }
    Ok(names)
}

/// A name for use in SQL. What is not in quotes consists of letters, digits, `_` and `$`.
fn written(name: &[SqlWrittenName], quote: char) -> String {
    let part = |part: &SqlWrittenName| match part.is_quoted {
        true => format!("{quote}{}{quote}", part.name.replace(quote, &format!("{quote}{quote}"))),
        false => part.name.clone(),
    };
    name.iter().map(part).collect::<Vec<_>>().join(".")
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
    use crate::sql_completion::SqlTableId;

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
    fn tables_are_put_together_by_schema() {
        let tables = [(Some("b"), "Two"), (None, "loose"), (Some("a"), "x"), (Some("b"), "one"), (Some("b"), "one")];
        let schemas = by_schema(tables.iter().filter_map(|(schema, name)| table_of(row(*schema, name, "TABLE"), None)).collect());
        let written: Vec<String> = schemas.iter().map(|schema| format!("{}:{}", schema.name, schema.tables.iter().map(|table| &*table.name).collect::<Vec<_>>().join(","))).collect();
        assert_eq!(written, [":loose", "a:x", "b:one,Two"]);
    }

    #[test]
    fn names_are_written_so_that_they_stay_names() {
        let part = |name: &str, is_quoted| SqlWrittenName { name: name.to_owned(), is_quoted };
        assert_eq!(written(&[part("foo", false), part("a\"; drop table b", true)], '"'), "foo.\"a\"\"; drop table b\"");
        assert_eq!(written(&[part("My Table", true)], '`'), "`My Table`");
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
        // The same through a connection that is open already, as the SQL editor reads it.
        let connection = super::super::odbc::open_within(&profile, CONNECT_TIMEOUT).unwrap().unwrap();
        let names = |wanted| names(&connection, &wanted, &AtomicBool::new(false)).unwrap();
        let SqlNamesFound::Overview(overview) = names(SqlNamesWanted::Overview) else { panic!() };
        assert_eq!(overview.schemas.iter().flat_map(|schema| &schema.tables).map(|table| &*table.name).collect::<Vec<_>>(), ["order_items", "orderXitems", "totals"]);
        assert!(overview.schemas.iter().flat_map(|schema| &schema.tables).all(|table| table.columns.is_none()));
        let table = SqlTableId { database: overview.database.clone(), schema: overview.schemas[0].name.clone(), name: "order_items".into() };
        assert_eq!(names(SqlNamesWanted::Columns(table)), SqlNamesFound::Columns(vec!["id".into(), "note".into()]));
        let part = |name: &str, is_quoted| SqlWrittenName { name: name.to_owned(), is_quoted };
        assert_eq!(names(SqlNamesWanted::Described(vec![part("ORDER_ITEMS", false)])), SqlNamesFound::Columns(vec!["id".into(), "note".into()]));
        let missing = SqlNamesWanted::Described(vec![part("nothing", true)]);
        assert!(super::names(&connection, &missing, &AtomicBool::new(false)).is_err());
        let one = ask(&["ORDER_ITEMS"]);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].columns.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["id", "note"]);
        assert!(one[0].columns.iter().all(|(_, kind)| !kind.is_empty()), "{:?}", one[0].columns);
        std::fs::remove_file(path).unwrap();
    }
}
