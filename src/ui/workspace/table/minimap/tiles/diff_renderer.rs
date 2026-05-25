use relm4::gtk;

use super::MinimapTileSet;
use super::diff::{DiffMinimapConfig, build_overlay};
use super::renderer::{TileRenderArea, draw_tile_rows};

/// Draws pseudo-text tiles plus a translucent row-diff overlay.
pub(in crate::ui::workspace::table::minimap) fn draw(
    context: &gtk::cairo::Context,
    tiles: &MinimapTileSet,
    area: TileRenderArea,
    config: DiffMinimapConfig,
) {
    draw_tile_rows(context, tiles, area);
    draw_diff_overlay(context, tiles, area, config);
}

/// Draws full-width translucent row-group change bands.
fn draw_diff_overlay(
    context: &gtk::cairo::Context,
    tiles: &MinimapTileSet,
    area: TileRenderArea,
    config: DiffMinimapConfig,
) {
    let overlay = build_overlay(tiles, config);
    let row_count = tiles.rows.len();
    if row_count == 0 {
        return;
    }

    let row_height = (area.height / row_count as f64).max(0.6);
    for (group_index, score) in overlay.groups.iter().copied().enumerate() {
        if score <= 0.0 {
            continue;
        }

        let first_row = group_index * overlay.group_size;
        let row_span = overlay.group_size.min(row_count.saturating_sub(first_row));
        if row_span == 0 {
            continue;
        }

        let y = area.top + (first_row as f64 * row_height);
        let height = (row_height * row_span as f64).max(1.0);
        if y + height < area.visible_top || y > area.visible_bottom {
            continue;
        }

        set_overlay_color(context, score);
        context.rectangle(area.left, y, area.width, height);
        let _ = context.fill();
    }
}

/// Selects a diff overlay color for one adjusted score.
fn set_overlay_color(context: &gtk::cairo::Context, score: f64) {
    /*
     * Keep the diff color stable so users read intensity as opacity instead
     * of trying to interpret multiple hues. Higher scores simply make the red
     * overlay more visible.
     */
    let score = score.clamp(0.0, 1.0);
    let alpha = (0.08 + (score * 0.56)).clamp(0.0, 0.64);
    context.set_source_rgba(0.88, 0.08, 0.08, alpha);
}
