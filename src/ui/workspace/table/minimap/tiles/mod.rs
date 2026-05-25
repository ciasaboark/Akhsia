use super::common::AxisMetrics;

pub(super) mod diff;
pub(super) mod diff_renderer;
pub(super) mod renderer;
pub(super) mod table;

/// Describes the coarse visual category for one minimap cell tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::workspace::table::minimap) enum MinimapCellTone {
    /// The database returned SQL NULL or the visible cell text is otherwise blank.
    Empty,
    /// The cell appears to contain a numeric value.
    Numeric,
    /// The cell contains non-numeric text.
    Text,
}

/// Stores one row of generated minimap cell tones.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::workspace::table::minimap) struct MinimapTileRow {
    /// One tone per result column, preserving the query result column order.
    pub(super) cells: Vec<MinimapTileCell>,
}

/// Stores one generated minimap cell tile.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::workspace::table::minimap) struct MinimapTileCell {
    /// Coarse content category used to pick a pseudo-text color.
    pub(super) tone: MinimapCellTone,
    /// Approximate rendered text width in table coordinates.
    pub(super) text_width: f64,
    /// Stable content fingerprint used by diff-oriented minimap renderers.
    pub(super) value_fingerprint: u64,
    /// Displayed cell content used by exact-content minimap diff renderers.
    pub(super) display_text: Option<String>,
}

/// Stores a generated, table-shaped minimap data model.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::workspace::table) struct MinimapTileSet {
    /// Approximate column widths in table coordinates.
    pub(super) column_widths: Vec<f64>,
    /// Generated row tiles in query result order.
    pub(super) rows: Vec<MinimapTileRow>,
}

impl MinimapTileSet {
    /// Returns an empty tile set used when no result data is available.
    pub(super) fn empty() -> Self {
        Self {
            column_widths: Vec::new(),
            rows: Vec::new(),
        }
    }

    /// Returns the total approximate table width represented by this tile set.
    pub(super) fn total_width(&self) -> f64 {
        self.column_widths.iter().sum::<f64>().max(1.0)
    }

    /// Returns true when there are no meaningful tiles to draw.
    pub(super) fn is_empty(&self) -> bool {
        self.column_widths.is_empty() || self.rows.is_empty()
    }
}

/// Maps the current vertical scroll into the simplified minimap's virtual offset.
pub(super) fn simplified_virtual_offset(
    horizontal: AxisMetrics,
    vertical: AxisMetrics,
    marker_width: f64,
    minimap_height: f64,
) -> f64 {
    if horizontal.page_size <= 0.0 || vertical.upper <= 0.0 || vertical.page_size <= 0.0 {
        return 0.0;
    }

    let scale = marker_width / horizontal.page_size;
    let scaled_content_height = vertical.upper * scale;
    let scrollable = (vertical.upper - vertical.page_size).max(0.0);
    if scaled_content_height <= minimap_height || scrollable <= 0.0 {
        return 0.0;
    }

    let scroll_ratio = (vertical.value / scrollable).clamp(0.0, 1.0);
    scroll_ratio * (scaled_content_height - minimap_height)
}
