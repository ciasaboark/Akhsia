use std::env;
use std::error::Error;
use std::process::ExitCode;

use odbc_api::buffers::TextRowSet;
use odbc_api::{ConnectionOptions, Cursor, Environment};

/// Defines the command line values needed to run a query through ODBC.
struct CliArgs {
    connection_string: String,
    sql: String,
}

/// Starts the standalone ODBC proof-of-concept application.
///
/// The proof of concept remains as a separate binary so the desktop shell can
/// evolve independently without losing the earlier driver validation tool.
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            /*
             * Print failures to stdout because this proof of concept is meant to
             * behave like a simple pipeline tool where callers can capture one
             * stream without worrying about stderr handling yet.
             */
            println!("ERROR: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Parses arguments, opens the ODBC connection, and executes the requested SQL.
fn run() -> Result<(), Box<dyn Error>> {
    let args = parse_args()?;
    let environment = Environment::new()?;
    let connection = environment
        .connect_with_connection_string(&args.connection_string, ConnectionOptions::default())?;

    match connection.execute(&args.sql, (), None)? {
        Some(cursor) => print_result_set(cursor)?,
        None => println!("Statement executed successfully without a result set."),
    }

    Ok(())
}

/// Reads the command line arguments for the connection string and SQL text.
fn parse_args() -> Result<CliArgs, Box<dyn Error>> {
    let mut args = env::args();
    let program = args
        .next()
        .unwrap_or_else(|| String::from("akhsia-odbc-poc"));
    let connection_string = args
        .next()
        .ok_or_else(|| format!("Usage: {program} <odbc-connection-string> <sql>"))?;
    let sql = args
        .next()
        .ok_or_else(|| format!("Usage: {program} <odbc-connection-string> <sql>"))?;

    if args.next().is_some() {
        return Err(format!("Usage: {program} <odbc-connection-string> <sql>").into());
    }

    Ok(CliArgs {
        connection_string,
        sql,
    })
}

/// Prints each row in the result set as a tab-delimited line.
fn print_result_set(mut cursor: impl Cursor) -> Result<(), Box<dyn Error>> {
    let batch_size = 100;
    let max_cell_width = 4096;
    let mut row_set = TextRowSet::for_cursor(batch_size, &mut cursor, Some(max_cell_width))?;
    let mut row_set_cursor = cursor.bind_buffer(&mut row_set)?;

    while let Some(batch) = row_set_cursor.fetch()? {
        for row_index in 0..batch.num_rows() {
            let mut values = Vec::with_capacity(batch.num_cols());

            for column_index in 0..batch.num_cols() {
                /*
                 * Normalize NULL to a visible token so exported shell output is
                 * unambiguous and easy to inspect during early driver testing.
                 */
                let value = batch
                    .at(column_index, row_index)
                    /*
                     * The ODBC text buffer exposes raw bytes so the caller can
                     * decide how strict decoding should be. Lossy decoding keeps
                     * the proof of concept resilient when a driver returns data
                     * that is not clean UTF-8.
                     */
                    .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
                    .unwrap_or_else(|| String::from("NULL"));
                values.push(value);
            }

            println!("{}", values.join("\t"));
        }
    }

    Ok(())
}
