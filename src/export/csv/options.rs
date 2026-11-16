#[cfg(test)]
use std::path::Path;

/// Controls how CSV fields are quoted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CsvQuoteStyle {
    /// Quote only fields that require quoting.
    Necessary,
    /// Quote every field.
    Always,
    /// Never quote fields.
    Never,
    /// Quote non-numeric fields.
    NonNumeric,
}

impl CsvQuoteStyle {
    /// Converts the UI-facing quote style into the `csv` crate option.
    pub(super) fn to_csv_quote_style(self) -> csv::QuoteStyle {
        match self {
            Self::Necessary => csv::QuoteStyle::Necessary,
            Self::Always => csv::QuoteStyle::Always,
            Self::Never => csv::QuoteStyle::Never,
            Self::NonNumeric => csv::QuoteStyle::NonNumeric,
        }
    }
}

/// Stores the configurable CSV export options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CsvExportOptions {
    /// Single-byte delimiter used between fields.
    pub(crate) delimiter: u8,
    /// Whether the exported file should include the result column names.
    pub(crate) include_headers: bool,
    /// How field values should be quoted.
    pub(crate) quote_style: CsvQuoteStyle,
    /// Whether to write the values exactly as returned instead of as the table shows them.
    pub(crate) raw_values: bool,
}

impl Default for CsvExportOptions {
    /// Returns the default CSV options used by the export dialog.
    fn default() -> Self {
        Self {
            delimiter: b',',
            include_headers: true,
            quote_style: CsvQuoteStyle::Necessary,
            raw_values: false,
        }
    }
}

/// Parses a single-character delimiter into the byte expected by CSV writers.
pub(crate) fn parse_csv_delimiter(raw_value: &str) -> Result<u8, String> {
    let mut chars = raw_value.chars();
    let Some(delimiter) = chars.next() else {
        return Err(String::from("Enter a delimiter character."));
    };

    if chars.next().is_some() {
        return Err(String::from("The delimiter must be exactly one character."));
    }

    let mut encoded = [0; 4];
    let encoded = delimiter.encode_utf8(&mut encoded);
    if encoded.len() != 1 {
        return Err(String::from(
            "The delimiter must be a single-byte character for CSV compatibility.",
        ));
    }

    Ok(encoded.as_bytes()[0])
}

/// Returns the delimiter that should be preselected for a CSV-like path.
#[cfg(test)]
fn suggested_csv_delimiter_for_path(path: &Path) -> u8 {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) if extension.eq_ignore_ascii_case("tsv") => b'\t',
        Some(extension) if extension.eq_ignore_ascii_case("psv") => b'|',
        _ => b',',
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_csv_delimiter, suggested_csv_delimiter_for_path};

    #[test]
    fn csv_delimiter_parser_accepts_single_byte_characters() {
        /*
         * The csv crate expects a byte delimiter. ASCII punctuation is the
         * common case and should pass through exactly as typed.
         */
        assert_eq!(
            parse_csv_delimiter(";").expect("Semicolon should be a valid CSV delimiter."),
            b';',
            "The parsed delimiter should match the typed ASCII byte."
        );
    }

    #[test]
    fn csv_delimiter_parser_rejects_empty_values() {
        /*
         * An empty delimiter cannot produce a valid delimited file, so the UI
         * needs a clear error instead of falling back silently.
         */
        assert!(
            parse_csv_delimiter("").is_err(),
            "Empty delimiters should be rejected."
        );
    }

    #[test]
    fn csv_delimiter_parser_rejects_multibyte_values() {
        /*
         * Unicode delimiters may look like one character, but they are not one
         * byte. Rejecting them keeps behavior compatible with the writer API.
         */
        assert!(
            parse_csv_delimiter("·").is_err(),
            "Multi-byte delimiters should be rejected."
        );
    }

    #[test]
    fn csv_delimiter_suggestion_uses_common_extension_defaults() {
        /*
         * The CSV options dialog should open with the expected delimiter when
         * the export filename already communicates a delimited-text variant.
         */
        assert_eq!(
            suggested_csv_delimiter_for_path(std::path::Path::new("report.csv")),
            b',',
            "CSV files should default to comma delimiters."
        );
        assert_eq!(
            suggested_csv_delimiter_for_path(std::path::Path::new("report.tsv")),
            b'\t',
            "TSV files should default to tab delimiters."
        );
        assert_eq!(
            suggested_csv_delimiter_for_path(std::path::Path::new("report.psv")),
            b'|',
            "PSV files should default to pipe delimiters."
        );
    }
}
