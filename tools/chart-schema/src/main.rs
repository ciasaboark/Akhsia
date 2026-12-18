//! Prints the option tables of charts-rs as JSON, by compiling the library's own schema.rs (see README.md).
#[allow(dead_code, unused_imports)]
mod charts {
    pub mod schema;
}
use charts::schema::{self, Field, Kind};
use serde_json::{Value, json};

fn kind(k: Kind) -> Value {
    match k {
        Kind::Number => json!({"type":"number"}),
        Kind::Size => json!({"type":"number","min_exclusive":0}),
        Kind::Uint => json!({"type":"integer","min":0}),
        Kind::Count => json!({"type":"integer","min":0,"max":1000}),
        Kind::Index => json!({"type":"integer","min":0,"max":1_000_000}),
        Kind::Bool => json!({"type":"bool"}),
        Kind::String => json!({"type":"string"}),
        Kind::Color => json!({"type":"color"}),
        Kind::Enum(v) => json!({"type":"enum","values":v}),
        Kind::Margin => json!({"type":"margin"}),
        Kind::Scale => json!({"type":"scale"}),
        Kind::Any => json!({"type":"any"}),
        Kind::Array => json!({"type":"array"}),
        Kind::NumberArray => json!({"type":"number_array"}),
        Kind::StringArray => json!({"type":"string_array"}),
        Kind::ColorArray => json!({"type":"color_array"}),
        Kind::Object(f) => json!({"type":"object","fields":fields(f)}),
        Kind::ArrayOf(f) => json!({"type":"array_of","fields":fields(f)}),
        Kind::MarkValue => json!({"type":"mark_value"}),
        Kind::XValue => json!({"type":"x_value"}),
        Kind::XValues => json!({"type":"x_values"}),
        Kind::SelfArray => json!({"type":"self_array"}),
    }
}
fn fields(f: &[Field]) -> Value {
    Value::Array(f.iter().map(|x| { let mut v = kind(x.kind); v["name"] = json!(x.name); v }).collect())
}
fn main() {
    let out = json!({
        "base": fields(schema::BASE_FIELDS),
        "series": fields(schema::SERIES_FIELDS),
        "y_axis": fields(schema::Y_AXIS_FIELDS),
        "bar": fields(schema::BAR_FIELDS),
        "horizontal_bar": fields(schema::HORIZONTAL_BAR_FIELDS),
        "pie": fields(schema::PIE_FIELDS),
        "waterfall": fields(schema::WATERFALL_FIELDS),
        "gauge": fields(schema::GAUGE_FIELDS),
        "scatter": fields(schema::SCATTER_FIELDS),
        "histogram": fields(schema::HISTOGRAM_FIELDS),
        "funnel": fields(schema::FUNNEL_FIELDS),
        "heatmap": fields(schema::HEATMAP_FIELDS),
        "treemap": fields(schema::TREEMAP_FIELDS),
        "radar": fields(schema::RADAR_FIELDS),
    });
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
