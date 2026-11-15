//! Platform-specific ODBC result text buffers and strict Unicode decoding.

#[cfg(not(windows))]
pub(super) type TextBuffer = odbc_api::buffers::TextRowSet;
#[cfg(windows)]
pub(super) type TextBuffer = odbc_api::buffers::ColumnarBuffer<odbc_api::buffers::WCharColumn>;

/// Allocates narrow buffers on Unix, where our supported path expects UTF-8,
/// and explicit SQL_C_WCHAR buffers on Windows, independent of ANSI code pages.
pub(super) fn buffer(cursor: &mut impl odbc_api::ResultSetMetadata, rows: usize, width: usize)
    -> Result<TextBuffer, String>
{
    #[cfg(windows)]
    { wide_buffer(cursor, rows, width) }
    #[cfg(not(windows))]
    { TextBuffer::for_cursor(rows, cursor, Some(width)).map_err(|error| format!("Unable to allocate ODBC text buffers: {error}")) }
}

/// Counts capacity in UTF-16 code units. ODBC reports byte lengths; the library
/// handles that distinction when checking truncation, including surrogate pairs.
#[cfg(any(windows, test))]
fn wide_buffer(cursor: &mut impl odbc_api::ResultSetMetadata, rows: usize, width: usize)
    -> Result<odbc_api::buffers::ColumnarBuffer<odbc_api::buffers::WCharColumn>, String>
{
    let count = cursor.num_result_cols().map_err(|error| format!("Unable to inspect ODBC columns: {error}"))?;
    let columns = (1..=count).map(|index| {
        odbc_api::buffers::WCharColumn::try_new(rows, width)
            .map(|column| (index as u16, column))
            .map_err(|_| String::from("Unable to allocate ODBC Unicode text buffers."))
    }).collect::<Result<Vec<_>, _>>()?;
    Ok(odbc_api::buffers::ColumnarBuffer::new(columns))
}

/// Decodes a fetched value without silently replacing malformed characters.
/// NULL is separate from empty text, and diagnostic text never includes data.
pub(super) fn value(batch: &TextBuffer, column: usize, row: usize) -> Result<Option<String>, String> {
    #[cfg(windows)]
    { decode_wide(batch.column(column).get(row)) }
    #[cfg(not(windows))]
    {
        batch.at(column, row).map(|bytes| std::str::from_utf8(bytes).map(String::from)
            .map_err(|_| String::from("The ODBC driver returned invalid UTF-8 text. Configure the driver for UTF-8.")))
            .transpose()
    }
}

/// UTF-16 decoding is explicit so malformed or split surrogate pairs cannot
/// silently corrupt displayed values, exports, or discovered schema identifiers.
#[cfg(any(windows, test))]
fn decode_wide(value: Option<&[u16]>) -> Result<Option<String>, String> {
    value.map(|units| String::from_utf16(units)
        .map_err(|_| String::from("The ODBC driver returned invalid UTF-16 text."))).transpose()
}

#[cfg(test)]
mod tests {
    /// Binds the same wide buffers used on Windows to a real driver. This can
    /// run on Linux too, so the UTF-16 fetch path is exercised in local CI.
    /// Only known SELECT literals run; the SQL safety audit corpus is untouched.
    #[test]
    #[ignore = "Requires the SQLite3 ODBC driver"]
    fn live_wide_odbc_values_and_truncation() {
        use odbc_api::Cursor;
        let path = std::env::temp_dir().join(format!("akhsia-unicode-{}.sqlite", uuid::Uuid::new_v4()));
        drop(rusqlite::Connection::open(&path).unwrap());
        let environment = odbc_api::Environment::new().unwrap();
        let connection = environment.connect_with_connection_string(
            &format!("Driver={{SQLite3}};Database={}", path.display()),
            odbc_api::ConnectionOptions::default()).unwrap();
        let sql = "SELECT 'café 中文 😀 é' AS unicode_text, NULL AS null_text, '' AS empty_text, printf('%05000d',1) AS long_text";
        let mut cursor = connection.execute(sql, (), None).unwrap().unwrap();
        let mut buffer = super::wide_buffer(&mut cursor, 2, 6000).unwrap();
        let mut bound = cursor.bind_buffer(&mut buffer).unwrap();
        let batch = bound.fetch_with_truncation_check(true).unwrap().unwrap();
        assert_eq!(super::decode_wide(batch.column(0).get(0)).unwrap().as_deref(), Some("café 中文 😀 é"));
        assert_eq!(super::decode_wide(batch.column(1).get(0)).unwrap(), None);
        assert_eq!(super::decode_wide(batch.column(2).get(0)).unwrap().as_deref(), Some(""));
        assert_eq!(super::decode_wide(batch.column(3).get(0)).unwrap().unwrap().len(), 5000);
        drop(bound);

        // A too-small buffer must report truncation rather than returning a
        // partial value which would silently corrupt a report or an export.
        let mut cursor = connection.execute("SELECT '😀😀'", (), None).unwrap().unwrap();
        let mut buffer = super::wide_buffer(&mut cursor, 1, 3).unwrap();
        let mut bound = cursor.bind_buffer(&mut buffer).unwrap();
        assert!(bound.fetch_with_truncation_check(true).is_err());
        drop(bound);
        drop(connection);
        std::fs::remove_file(path).unwrap();
    }

    /// Unicode content must survive decoding exactly, while invalid UTF-16 must
    /// fail rather than introducing replacement characters into exported data.
    #[test]
    fn wide_results_preserve_unicode_and_reject_malformed_text() {
        for text in ["", "NULL", "café", "中文", "😀", "e\u{301}", "schema_東京", "a\0b"] {
            let units: Vec<_> = text.encode_utf16().collect();
            assert_eq!(super::decode_wide(Some(&units)).unwrap().as_deref(), Some(text));
        }
        assert_eq!(super::decode_wide(None).unwrap(), None);
        for units in [&[0xD800][..], &[0xDC00][..], &[0xD800, 0x41][..]] {
            assert!(super::decode_wide(Some(units)).is_err());
        }
        let long = "😀é中".repeat(2000);
        assert_eq!(super::decode_wide(Some(&long.encode_utf16().collect::<Vec<_>>())).unwrap(), Some(long));
    }
}
