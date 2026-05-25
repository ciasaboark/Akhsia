use relm4::gtk;

use super::super::common::{AxisMetrics, MinimapViewportRect};
use super::{MinimapCellTone, MinimapTileCell, MinimapTileSet, simplified_virtual_offset};

/// Draws generated table tiles into the simplified minimap coordinate space.
pub(in crate::ui::workspace::table::minimap) fn draw_simplified(
    context: &gtk::cairo::Context,
    tiles: &MinimapTileSet,
    horizontal: AxisMetrics,
    vertical: AxisMetrics,
    width: f64,
    height: f64,
) {
    if tiles.is_empty() || horizontal.page_size <= 0.0 || vertical.upper <= 0.0 {
        return;
    }

    draw_tile_rows(
        context,
        tiles,
        tile_render_area_for_simplified(horizontal, vertical, width, height),
    );
}

/// Draws generated table tiles into the scaled/full-surface minimap coordinate space.
pub(in crate::ui::workspace::table::minimap) fn draw_scaled(
    context: &gtk::cairo::Context,
    tiles: &MinimapTileSet,
    width: f64,
    height: f64,
) {
    if tiles.is_empty() {
        return;
    }

    draw_tile_rows(context, tiles, tile_render_area_for_scaled(width, height));
}

/// Builds the render area used by the simplified minimap coordinate space.
pub(in crate::ui::workspace::table::minimap) fn tile_render_area_for_simplified(
    horizontal: AxisMetrics,
    vertical: AxisMetrics,
    width: f64,
    height: f64,
) -> TileRenderArea {
    let content_width = (width - 12.0).max(1.0);
    let scale = if horizontal.page_size > 0.0 {
        content_width / horizontal.page_size
    } else {
        1.0
    };
    let content_height = (vertical.upper * scale).max(1.0);
    let y_offset = simplified_virtual_offset(horizontal, vertical, content_width, height);

    TileRenderArea {
        left: 6.0,
        top: -y_offset,
        width: content_width,
        height: content_height,
        visible_top: 0.0,
        visible_bottom: height,
    }
}

/// Builds the render area used by the scaled/full-surface minimap coordinate space.
pub(in crate::ui::workspace::table::minimap) fn tile_render_area_for_scaled(
    width: f64,
    height: f64,
) -> TileRenderArea {
    TileRenderArea {
        left: 6.0,
        top: 0.0,
        width: (width - 12.0).max(1.0),
        height: height.max(1.0),
        visible_top: 0.0,
        visible_bottom: height,
    }
}

/// Draws generated table tiles into the provided minimap coordinate space.
pub(in crate::ui::workspace::table::minimap) fn draw_tile_rows(
    context: &gtk::cairo::Context,
    tiles: &MinimapTileSet,
    area: TileRenderArea,
) {
    for tile in pseudo_text_tiles(tiles, area) {
        draw_pseudo_text_tile(context, tile);
    }
}

/// Calculates every visible pseudo-text rectangle for the supplied render area.
pub(in crate::ui::workspace::table::minimap) fn pseudo_text_tiles(
    tiles: &MinimapTileSet,
    area: TileRenderArea,
) -> Vec<PseudoTextTile> {
    let row_count = tiles.rows.len();
    if row_count == 0 {
        return Vec::new();
    }

    /*
     * The app already materializes report data, but the minimap should not
     * spend one Cairo call per cell for very large results. Sampling keeps the
     * draw path bounded while preserving the coarse table structure.
     */
    let row_height = (area.height / row_count as f64).max(0.6);
    let row_step =
        ((row_count as f64 / (area.visible_bottom.max(1.0) * 2.0)).ceil() as usize).max(1);
    let column_positions = column_positions(tiles, area.left, area.width);
    let mut rendered_tiles = Vec::new();

    for row_index in (0..row_count).step_by(row_step) {
        let y = area.top + (row_index as f64 * row_height);
        let height = (row_height * row_step as f64).max(0.6);
        if y + height < area.visible_top || y > area.visible_bottom {
            continue;
        }

        for (column_index, cell) in tiles.rows[row_index].cells.iter().enumerate() {
            if cell.tone == MinimapCellTone::Empty {
                continue;
            }
            let Some(column) = column_positions.get(column_index).copied() else {
                continue;
            };
            rendered_tiles.push(pseudo_text_tile(
                row_index,
                column_index,
                cell,
                column,
                y,
                height,
            ));
        }
    }

    rendered_tiles
}

/// Stores one renderable pseudo-text rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::workspace::table::minimap) struct PseudoTextTile {
    /// Source row index represented by this rectangle.
    pub(in crate::ui::workspace::table::minimap) row_index: usize,
    /// Source column index represented by this rectangle.
    pub(in crate::ui::workspace::table::minimap) column_index: usize,
    /// Coarse content tone used for the base pseudo-text color.
    pub(in crate::ui::workspace::table::minimap) tone: MinimapCellTone,
    /// Rectangle left edge.
    pub(in crate::ui::workspace::table::minimap) x: f64,
    /// Rectangle top edge.
    pub(in crate::ui::workspace::table::minimap) y: f64,
    /// Rectangle width.
    pub(in crate::ui::workspace::table::minimap) width: f64,
    /// Rectangle height.
    pub(in crate::ui::workspace::table::minimap) height: f64,
}

/// Stores the target minimap area used while drawing generated tiles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::workspace::table::minimap) struct TileRenderArea {
    /// Left edge of the drawable tile area.
    pub(in crate::ui::workspace::table::minimap) left: f64,
    /// Top edge of the virtual tile area.
    pub(in crate::ui::workspace::table::minimap) top: f64,
    /// Width available for all columns.
    pub(in crate::ui::workspace::table::minimap) width: f64,
    /// Height available for all rows.
    pub(in crate::ui::workspace::table::minimap) height: f64,
    /// Top clipping threshold in widget coordinates.
    pub(in crate::ui::workspace::table::minimap) visible_top: f64,
    /// Bottom clipping threshold in widget coordinates.
    pub(in crate::ui::workspace::table::minimap) visible_bottom: f64,
}

/// Draws the current viewport marker over generated minimap content.
pub(in crate::ui::workspace::table::minimap) fn draw_viewport(
    context: &gtk::cairo::Context,
    viewport: MinimapViewportRect,
) {
    if viewport.width <= 0.0 || viewport.height <= 0.0 {
        return;
    }

    context.set_source_rgba(0.00, 0.42, 0.40, 0.24);
    context.rectangle(viewport.x, viewport.y, viewport.width, viewport.height);
    let _ = context.fill();

    context.set_source_rgba(0.00, 0.42, 0.40, 0.85);
    context.rectangle(
        viewport.x + 0.5,
        viewport.y + 0.5,
        (viewport.width - 1.0).max(1.0),
        (viewport.height - 1.0).max(1.0),
    );
    let _ = context.stroke();
}

/// Stores one table column mapped into minimap coordinates.
#[derive(Clone, Copy, Debug)]
struct ColumnPosition {
    /// Left edge of this column in minimap coordinates.
    x: f64,
    /// Width of this column in minimap coordinates.
    scaled_width: f64,
    /// Width of this column in the original table coordinate space.
    table_width: f64,
}

/// Calculates minimap x coordinates for every generated column.
fn column_positions(tiles: &MinimapTileSet, left: f64, width: f64) -> Vec<ColumnPosition> {
    let total_width = tiles.total_width();
    let mut cursor = left;
    tiles
        .column_widths
        .iter()
        .map(|column_width| {
            let scaled_width = (column_width / total_width * width).max(0.8);
            let position = ColumnPosition {
                x: cursor,
                scaled_width,
                table_width: (*column_width).max(1.0),
            };
            cursor += scaled_width;
            position
        })
        .collect()
}

/// Builds one pseudo-text rectangle inside a minimap cell.
fn pseudo_text_tile(
    row_index: usize,
    column_index: usize,
    cell: &MinimapTileCell,
    column: ColumnPosition,
    y: f64,
    row_height: f64,
) -> PseudoTextTile {
    let content_width = (cell.text_width / column.table_width * column.scaled_width)
        .clamp(0.8, column.scaled_width.max(0.8));
    let text_height = (row_height * 0.42).clamp(0.6, 2.4);
    let text_y = y + ((row_height - text_height) / 2.0).max(0.0);

    PseudoTextTile {
        row_index,
        column_index,
        tone: cell.tone,
        x: column.x,
        y: text_y,
        width: content_width,
        height: text_height,
    }
}

/// Draws one pseudo-text rectangle.
fn draw_pseudo_text_tile(context: &gtk::cairo::Context, tile: PseudoTextTile) {
    set_tone_color(context, tile.tone);
    context.rectangle(tile.x, tile.y, tile.width, tile.height);
    let _ = context.fill();
}

/// Selects a subtle fill color for one minimap cell category.
fn set_tone_color(context: &gtk::cairo::Context, tone: MinimapCellTone) {
    match tone {
        MinimapCellTone::Empty => context.set_source_rgba(0.0, 0.0, 0.0, 0.0),
        MinimapCellTone::Numeric => context.set_source_rgba(0.16, 0.45, 0.55, 0.36),
        MinimapCellTone::Text => context.set_source_rgba(0.18, 0.18, 0.18, 0.30),
    }
}
