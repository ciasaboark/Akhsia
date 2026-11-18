//! The settings of a chart widget: which query and columns it draws, and how it looks.
//!
//! A chart is bound to one report query. The columns it uses are given by role, not by position:
//! one column for the categories along the x axis, one or more for the values, and optionally one
//! to split the values into separate series. The look is a sparse map of style options that differ
//! from the defaults, keyed by stable option ids, so options can be added without changing the
//! saved format.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::report_layout::{QueryColumnSourceV1, parse_query_id};

/// The kinds of chart a widget can draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ChartTypeV1 {
    /// Lines over categories.
    #[default]
    Line,
}

impl ChartTypeV1 {
    /// The name shown to the user.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Line => "Line",
        }
    }
}

/// How the rows that share a category (and split value) are combined into one point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ChartSummaryV1 {
    /// Every row is a point of its own.
    #[default]
    AsIs,
    /// The values are added up.
    Sum,
    /// The mean of the values.
    Average,
    /// The smallest value.
    Min,
    /// The largest value.
    Max,
    /// How many rows there are.
    Count,
}

impl ChartSummaryV1 {
    /// Whether this is the default, so it is not written.
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::AsIs
    }
}

/// One column of values a chart draws.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ChartValueV1 {
    /// Stable id of this value within the chart.
    pub(crate) id: String,
    /// Where the values come from.
    pub(crate) source: QueryColumnSourceV1,
    /// The name of the series in the legend; the column's name when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) label: Option<String>,
    /// How rows that share a category are combined.
    #[serde(default, skip_serializing_if = "ChartSummaryV1::is_default")]
    pub(crate) summary: ChartSummaryV1,
}

/// The columns a chart draws, by role.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct ChartDataV1 {
    /// The column whose values label the x axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) categories: Option<QueryColumnSourceV1>,
    /// The columns to draw. With no split column, each is a series of its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) values: Vec<ChartValueV1>,
    /// A column whose distinct values each make a series out of the (single) value column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) split_by: Option<QueryColumnSourceV1>,
}

/// A chart widget.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct ChartObjectV1 {
    /// UUID of the report query the chart draws, as text. Empty when none is chosen; anything that
    /// is not the UUID of a current query leaves the chart without data.
    #[serde(default)]
    pub(crate) query_id: String,
    /// Which kind of chart to draw.
    #[serde(default)]
    pub(crate) chart_type: ChartTypeV1,
    /// The columns drawn.
    #[serde(default)]
    pub(crate) data: ChartDataV1,
    /// Style options that differ from the defaults, by option id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) style: BTreeMap<String, Value>,
}

impl ChartObjectV1 {
    /// Returns the UUID of the query this chart draws, if the stored value is one.
    pub(crate) fn query_uuid(&self) -> Option<uuid::Uuid> {
        parse_query_id(&self.query_id)
    }

    /// Returns the key the chart's data is stored under in render plans: the UUID as text.
    ///
    /// Empty when the stored value is not a UUID, which no query data is stored under.
    pub(crate) fn query_key(&self) -> String {
        self.query_uuid().map(|uuid| uuid.to_string()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn field(name: &str) -> QueryColumnSourceV1 {
        QueryColumnSourceV1::Field { source_id: None, name: name.to_string() }
    }

    #[test]
    fn a_new_chart_has_no_query_or_columns_and_writes_almost_nothing() {
        let chart = ChartObjectV1::default();
        assert_eq!(chart.chart_type, ChartTypeV1::Line);
        assert_eq!(chart.query_key(), "");
        assert_eq!(serde_json::to_value(&chart).unwrap(), json!({ "query_id": "", "chart_type": "line", "data": {} }));
    }

    #[test]
    fn a_chart_with_columns_and_style_round_trips() {
        let chart = ChartObjectV1 {
            query_id: "6f9619ff-8b86-d011-b42d-00cf4fc964ff".to_string(),
            chart_type: ChartTypeV1::Line,
            data: ChartDataV1 {
                categories: Some(field("Month")),
                values: vec![ChartValueV1 {
                    id: "v1".to_string(),
                    source: field("Sales"),
                    label: Some("Sales (USD)".to_string()),
                    summary: ChartSummaryV1::Sum,
                }],
                split_by: Some(field("Region")),
            },
            style: BTreeMap::from([("series.smooth".to_string(), json!(true))]),
        };
        let written = serde_json::to_value(&chart).unwrap();
        assert_eq!(written["data"]["values"][0]["summary"], "sum");
        assert_eq!(written["style"]["series.smooth"], true);
        assert_eq!(serde_json::from_value::<ChartObjectV1>(written).unwrap(), chart);
    }

    #[test]
    fn a_value_with_the_default_summary_and_no_label_writes_neither() {
        let value = ChartValueV1 { id: "v1".to_string(), source: field("Sales"), label: None, summary: ChartSummaryV1::AsIs };
        let written = serde_json::to_value(&value).unwrap();
        assert!(written.get("summary").is_none() && written.get("label").is_none());
    }

    #[test]
    fn the_query_key_is_the_uuid_text_only_when_it_is_one() {
        let mut chart = ChartObjectV1 { query_id: " 6F9619FF-8B86-D011-B42D-00CF4FC964FF ".to_string(), ..Default::default() };
        assert_eq!(chart.query_key(), "6f9619ff-8b86-d011-b42d-00cf4fc964ff");
        chart.query_id = "Sales by month".to_string();
        assert_eq!(chart.query_key(), "");
    }
}
