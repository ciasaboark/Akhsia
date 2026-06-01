/// Report-display value used by formatting code, not a database type model.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ValueV1 {
    /// Missing or empty value.
    Null,
    /// Text value already represented as displayable text.
    Text(String),
    /// Numeric value used for number, percent, and currency display formatting.
    Number(f64),
    /// Boolean value used for report display.
    Boolean(bool),
    /// Date value stored as text until report-specific date parsing is integrated.
    Date(String),
}

/// Report-display formatting choice, not a database type model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ValueFormatV1 {
    /// Render the value without special formatting.
    Plain,
    /// Render numeric values with a fixed decimal count.
    Number { decimals: usize },
    /// Render numeric values as percentages with a fixed decimal count.
    Percent { decimals: usize },
    /// Render numeric values as currency with a symbol and fixed decimal count.
    Currency { symbol: String, decimals: usize },
    /// Render date values with a report formatting pattern.
    Date { pattern: String },
}

/// Formats a report-display value with the supplied display format.
pub(crate) fn format_value(value: &ValueV1, format: &ValueFormatV1) -> String {
    match value {
        ValueV1::Null => String::new(),
        ValueV1::Text(text) => text.clone(),
        ValueV1::Boolean(value) => value.to_string(),
        ValueV1::Date(date) => {
            // Date pattern support is deferred because this project has not selected
            // a date formatting dependency for report-display values.
            date.clone()
        }
        ValueV1::Number(value) => match format {
            ValueFormatV1::Plain => value.to_string(),
            ValueFormatV1::Number { decimals } => format!("{:.*}", decimals, value),
            ValueFormatV1::Percent { decimals } => format!("{:.*}%", decimals, value * 100.0),
            ValueFormatV1::Currency { symbol, decimals } => {
                format!("{}{:.*}", symbol, decimals, value)
            }
            ValueFormatV1::Date { .. } => value.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{ValueFormatV1, ValueV1, format_value};

    #[test]
    fn value_format_model_stores_currency_symbol_and_decimals() {
        let format = ValueFormatV1::Currency {
            symbol: "$".to_string(),
            decimals: 2,
        };

        /*
         * Currency formatting has two independent pieces of user intent: the
         * visible symbol and the number of decimals. Store both directly so later
         * renderers do not need to infer one from the other.
         */
        match format {
            ValueFormatV1::Currency { symbol, decimals } => {
                assert_eq!(symbol, "$");
                assert_eq!(decimals, 2);
            }
            _ => panic!("expected currency value format"),
        }
    }

    #[test]
    fn format_value_formats_number_percent_and_currency() {
        /*
         * Numeric formats need deterministic rounding because these strings will
         * be used in the report surface, not just debug output.
         */
        assert_eq!(
            format_value(
                &ValueV1::Number(12.345),
                &ValueFormatV1::Number { decimals: 2 },
            ),
            "12.35"
        );

        /*
         * Percent values are stored as ratios, so the renderer owns the multiply
         * by 100 step before applying fixed decimal formatting.
         */
        assert_eq!(
            format_value(
                &ValueV1::Number(0.125),
                &ValueFormatV1::Percent { decimals: 1 },
            ),
            "12.5%"
        );

        /*
         * Currency is intentionally simple at this layer: use the stored symbol
         * verbatim and format the numeric portion with the requested decimals.
         */
        assert_eq!(
            format_value(
                &ValueV1::Number(42.0),
                &ValueFormatV1::Currency {
                    symbol: "$".to_string(),
                    decimals: 2,
                },
            ),
            "$42.00"
        );
    }

    #[test]
    fn format_value_returns_plain_text_boolean_date_and_empty_null() {
        /*
         * Non-numeric values should not be forced through numeric formatting.
         * These assertions preserve the current pass-through behavior for values
         * whose display representation is already known.
         */
        assert_eq!(
            format_value(&ValueV1::Text("abc".to_string()), &ValueFormatV1::Plain,),
            "abc"
        );
        assert_eq!(
            format_value(&ValueV1::Boolean(true), &ValueFormatV1::Plain),
            "true"
        );
        assert_eq!(
            format_value(&ValueV1::Boolean(false), &ValueFormatV1::Plain),
            "false"
        );
        assert_eq!(
            format_value(
                &ValueV1::Date("2026-05-30".to_string()),
                &ValueFormatV1::Date {
                    pattern: "yyyy-MM-dd".to_string(),
                },
            ),
            "2026-05-30"
        );
        assert_eq!(format_value(&ValueV1::Null, &ValueFormatV1::Plain), "");
    }
}
