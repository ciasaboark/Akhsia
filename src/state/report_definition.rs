use super::{ReportLayout, ReportPrompt};

/// Stores the persisted report definition fields that can be saved to `.akh`.
#[derive(Clone, Debug)]
pub(crate) struct ReportDefinition {
    /// Human-readable report title shown in shell UI.
    pub(crate) title: String,
    /// Optional user-facing description of the report.
    pub(crate) description: Option<String>,
    /// SQL dialect used to validate and run the report query.
    pub(crate) sql_variant: String,
    /// SQL text stored as part of the report definition.
    pub(crate) query_text: String,
    /// Whether the report editor should reject non-SELECT or mutating SQL.
    pub(crate) safe_mode: bool,
    /// Saved connection name embedded in the report file for later lookup.
    pub(crate) connection_name: Option<String>,
    /// Saved renderer choice used to reopen the report in the same presentation mode.
    pub(crate) layout: ReportLayout,
    /// Saved report zoom level persisted with the document.
    pub(crate) zoom_percent: f64,
    /// Prompt variables defined for the report query.
    pub(crate) prompts: Vec<ReportPrompt>,
}

impl ReportDefinition {
    /// Default zoom used when a report does not specify a valid saved value.
    pub(crate) const DEFAULT_ZOOM_PERCENT: f64 = 100.0;

    /// Returns the persisted zoom clamped into the supported report range.
    pub(crate) fn normalized_zoom_percent(&self) -> f64 {
        normalize_report_zoom_percent(self.zoom_percent)
    }
}

/// Clamps a report zoom value into the supported persisted range.
fn normalize_report_zoom_percent(zoom_percent: f64) -> f64 {
    /*
     * Missing or invalid persisted zoom values should fall back to a neutral
     * 100% view so loading an older or malformed report still produces a
     * sensible document.
     */
    if !zoom_percent.is_finite() {
        return ReportDefinition::DEFAULT_ZOOM_PERCENT;
    }

    zoom_percent.clamp(5.0, 500.0)
}
