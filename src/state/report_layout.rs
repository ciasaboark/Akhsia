use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Identifies which renderer should present one report inside the workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ReportLayout {
    /// Shows the report as one scrollable spreadsheet-style data table.
    Table,
    /// Shows the report in a print/page-oriented layout.
    Page,
}

impl Default for ReportLayout {
    fn default() -> Self {
        Self::Table
    }
}

/// Alias for ReportLayout to indicate v5+ format.
pub(crate) type ReportLayoutV5 = ReportLayout;

/// Stores embedded assets for a report.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct ReportAssetsV1 {
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub(crate) images: HashMap<String, ImageAssetV1>,
}

impl ReportAssetsV1 {
    /// Returns true when no embedded assets need to be persisted.
    pub(crate) fn is_empty(&self) -> bool {
        self.images.is_empty()
    }
}

/// Returns the serde default for flags that should opt in unless explicitly disabled.
pub(crate) fn default_true() -> bool {
    true
}

/// Returns the default fully opaque alpha channel value.
pub(crate) fn default_alpha() -> u8 {
    255
}

/// Returns the first page number used by default for page reports.
pub(crate) fn default_page_start_number() -> u32 {
    1
}

/// Describes the visual orientation of a report page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PageOrientationV1 {
    /// Uses the page with the shorter edge as the width.
    #[default]
    Portrait,
    /// Uses the page with the longer edge as the width.
    Landscape,
}

/// Identifies the measurement unit used by a layout length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LengthUnitV1 {
    /// Stores the length in inches.
    #[serde(rename = "in")]
    In,
    /// Stores the length in typographic points.
    #[serde(rename = "pt")]
    Pt,
}

/// Stores a numeric layout length and its unit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct LengthV1 {
    /// Numeric magnitude of this length in the selected unit.
    pub(crate) value: f64,
    /// Unit used to interpret `value`.
    pub(crate) unit: LengthUnitV1,
}

impl LengthV1 {
    /// Builds a layout length measured in inches.
    pub(crate) fn inches(value: f64) -> Self {
        Self {
            value,
            unit: LengthUnitV1::In,
        }
    }

    /// Builds a layout length measured in typographic points.
    pub(crate) fn points(value: f64) -> Self {
        Self {
            value,
            unit: LengthUnitV1::Pt,
        }
    }
}

/// Stores page or object insets in top, right, bottom, left order.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct InsetsV1 {
    /// Top inset.
    pub(crate) top: LengthV1,
    /// Right inset.
    pub(crate) right: LengthV1,
    /// Bottom inset.
    pub(crate) bottom: LengthV1,
    /// Left inset.
    pub(crate) left: LengthV1,
}

impl InsetsV1 {
    /// Builds uniform insets on all four sides.
    pub(crate) fn all(length: LengthV1) -> Self {
        Self {
            top: length,
            right: length,
            bottom: length,
            left: length,
        }
    }
}

/// Controls how query table columns choose their display widths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ColumnSizingModeV1 {
    /// Sizes columns from the observed header and value content.
    #[default]
    AutoFitContent,
    /// Uses explicit widths stored on each column.
    Fixed,
}

/// Controls what happens when text exceeds its frame bounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TextOverflowModeV1 {
    /// Hides overflowing text at the frame bounds.
    #[default]
    Clip,
    /// Allows overflowing text to remain visible.
    Visible,
}

/// Controls how page content continues past the bottom edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum VerticalOverflowModeV1 {
    /// Creates additional pages for vertical overflow.
    #[default]
    CreatePages,
    /// Clips content that exceeds the vertical page bounds.
    Clip,
}

/// Controls how page content continues past the right edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum HorizontalOverflowModeV1 {
    /// Creates additional pages for horizontal overflow.
    #[default]
    CreatePages,
    /// Clips content that exceeds the horizontal page bounds.
    Clip,
}

/// Controls how overflow pages are ordered for print/export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PageGridPrintOrderV1 {
    /// Prints across rows before moving down to the next page row.
    #[default]
    RowMajor,
    /// Prints down columns before moving right to the next page column.
    ColumnMajor,
}

/// Controls the dash style used by stroked page objects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StrokeDashV1 {
    /// Draws an uninterrupted stroke.
    #[default]
    Solid,
    /// Draws a dashed stroke.
    Dashed,
    /// Draws a dotted stroke.
    Dotted,
}

/// Defines the numbering scope for page-number text objects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PageNumberScopeV1 {
    /// Numbers pages from the beginning of the whole report.
    #[default]
    WholeReport,
    /// Numbers pages relative to the current report section.
    Section,
}

/// Metadata for an embedded image asset.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ImageAssetV1 {
    pub(crate) data_base64: String,
    pub(crate) mime_type: String,
}

/// Defines the canvas properties for a page-oriented report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PageDefinitionV1 {
    pub(crate) width: f64,
    pub(crate) height: f64,
}

/// Configuration for the page editor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PageSetupV1 {
    pub(crate) margins: f64,
}

/// Settings for controlling page rendering/editing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PageEditorSettingsV1 {
    pub(crate) show_grid: bool,
}

/// Represents a generic object placed on a page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum PageObjectV1 {
    Image(String),
    Table(String),
}

/// Defines a view of a query as a table on a page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct QueryTableObjectV1 {
    pub(crate) query_id: String,
    pub(crate) columns: Vec<QueryTableColumnV1>,
}

/// Defines how a column appears in a table object.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct QueryTableColumnV1 {
    pub(crate) name: String,
    pub(crate) width: f64,
}

#[cfg(test)]
mod tests {
    use super::{
        ColumnSizingModeV1, HorizontalOverflowModeV1, InsetsV1, LengthUnitV1, LengthV1,
        PageGridPrintOrderV1, PageNumberScopeV1, PageOrientationV1, StrokeDashV1,
        TextOverflowModeV1, VerticalOverflowModeV1, default_alpha, default_page_start_number,
        default_true,
    };

    /// Confirms v5 layout defaults match the persisted file contract.
    #[test]
    fn v5_layout_defaults_use_first_implementation_choices() {
        /*
         * These defaults are intentionally boring because they are used when a
         * saved file omits optional layout details. A missing value should
         * reopen into the same practical page behavior that the first page
         * implementation writes for new reports.
         */
        assert_eq!(PageOrientationV1::default(), PageOrientationV1::Portrait);
        assert_eq!(
            ColumnSizingModeV1::default(),
            ColumnSizingModeV1::AutoFitContent
        );
        assert_eq!(TextOverflowModeV1::default(), TextOverflowModeV1::Clip);
        assert_eq!(
            VerticalOverflowModeV1::default(),
            VerticalOverflowModeV1::CreatePages
        );
        assert_eq!(
            HorizontalOverflowModeV1::default(),
            HorizontalOverflowModeV1::CreatePages
        );
        assert_eq!(
            PageGridPrintOrderV1::default(),
            PageGridPrintOrderV1::RowMajor
        );
        assert_eq!(StrokeDashV1::default(), StrokeDashV1::Solid);
        assert_eq!(PageNumberScopeV1::default(), PageNumberScopeV1::WholeReport);
    }

    /// Confirms the small serde helper defaults are stable.
    #[test]
    fn v5_serde_helper_defaults_return_expected_values() {
        /*
         * These helpers are referenced by serde attributes in later layout
         * structs. Keeping them as tiny named functions avoids repeating magic
         * numbers or closures in every field annotation.
         */
        assert!(default_true());
        assert_eq!(default_alpha(), 255);
        assert_eq!(default_page_start_number(), 1);
    }

    /// Confirms layout length convenience constructors set units correctly.
    #[test]
    fn v5_length_and_inset_constructors_preserve_units() {
        /*
         * Layout constructors should not convert units implicitly. Later
         * validation/rendering code can decide how to normalize values, while
         * these helpers only make authoring the persisted model less noisy.
         */
        let inches = LengthV1::inches(8.5);
        let points = LengthV1::points(72.0);
        let insets = InsetsV1::all(points);

        assert_eq!(inches.value, 8.5);
        assert_eq!(inches.unit, LengthUnitV1::In);
        assert_eq!(points.value, 72.0);
        assert_eq!(points.unit, LengthUnitV1::Pt);
        assert_eq!(insets.top, points);
        assert_eq!(insets.right, points);
        assert_eq!(insets.bottom, points);
        assert_eq!(insets.left, points);
    }
}
