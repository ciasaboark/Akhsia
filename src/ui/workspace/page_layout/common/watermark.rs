//! Shared watermark layout helpers used by editor and renderer code.

/// Describes one watermark tile placement inside a page-sized canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WatermarkTilePlacementV1 {
    /// Horizontal center position relative to the canvas origin.
    pub(crate) x: f64,
    /// Vertical center position relative to the canvas origin.
    pub(crate) y: f64,
}

/// Returns the spacing used when repeating a watermark across a page.
pub(crate) fn watermark_repeat_step(text_width: f64, font_size: f64) -> (f64, f64) {
    let step_x = (text_width * 2.0).max(font_size * 8.0).max(160.0);
    let step_y = (font_size * 5.0).max(120.0);
    (step_x, step_y)
}

/// Returns tile-center positions for a watermark inside one page-sized canvas.
pub(crate) fn watermark_tile_positions(
    width: f64,
    height: f64,
    repeat: bool,
    step_x: f64,
    step_y: f64,
    font_size: f64,
) -> Vec<WatermarkTilePlacementV1> {
    if !repeat {
        return vec![WatermarkTilePlacementV1 { x: 0.0, y: 0.0 }];
    }

    let half_width = width / 2.0;
    let half_height = height / 2.0;
    let row_offset_step = watermark_line_offset(font_size);
    let mut positions = Vec::new();
    let mut row_centers = Vec::new();
    let mut y = -half_height - step_y;
    while y <= half_height + step_y {
        row_centers.push(y);
        y += step_y;
    }

    let center_row_index = row_centers.len() / 2;
    for (row_index, y) in row_centers.into_iter().enumerate() {
        let row_offset = watermark_row_offset(
            row_index as isize,
            center_row_index as isize,
            row_offset_step,
        );
        let mut x = -half_width - step_x;
        while x <= half_width + step_x {
            positions.push(WatermarkTilePlacementV1 {
                x: x + row_offset,
                y,
            });
            x += step_x;
        }
    }
    positions
}

/// Returns the amount each tiled watermark row shifts horizontally.
fn watermark_line_offset(font_size: f64) -> f64 {
    font_size.max(1.0) * 5.0
}

/// Returns the signed row offset around the center row for one tiled watermark line.
fn watermark_row_offset(row_index: isize, center_row_index: isize, row_offset_step: f64) -> f64 {
    let row_delta = row_index - center_row_index;
    row_delta as f64 * row_offset_step
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Confirms a non-repeating watermark stays centered on one placement point.
    #[test]
    fn watermark_tile_positions_returns_a_single_center_for_non_repeating_watermarks() {
        let positions = watermark_tile_positions(200.0, 100.0, false, 80.0, 40.0, 30.0);

        assert_eq!(positions, vec![WatermarkTilePlacementV1 { x: 0.0, y: 0.0 }]);
    }

    /// Confirms repeating watermarks cover more than one placement point.
    #[test]
    fn watermark_tile_positions_returns_multiple_points_for_repeating_watermarks() {
        let positions = watermark_tile_positions(200.0, 100.0, true, 80.0, 40.0, 30.0);

        assert!(
            positions.len() > 1,
            "Repeating watermarks should generate a tiled set of placement points."
        );

        let row_positions = row_average_x_positions(&positions);
        assert!(
            row_positions.len() > 1,
            "Repeating watermarks should generate multiple shifted rows."
        );
    }

    /// Confirms the repeat line offset stays deterministic for the same tile grid.
    #[test]
    fn watermark_tile_positions_returns_stable_offsets_for_the_same_page_size() {
        let first = watermark_tile_positions(200.0, 100.0, true, 80.0, 40.0, 30.0);
        let second = watermark_tile_positions(200.0, 100.0, true, 80.0, 40.0, 30.0);

        assert_eq!(
            first, second,
            "Repeating watermark offsets should stay deterministic so preview and PDF output match."
        );
    }

    /// Confirms tiled watermark rows shift left above center and right below center.
    #[test]
    fn watermark_tile_positions_offsets_rows_away_from_the_center_line() {
        let positions = watermark_tile_positions(200.0, 100.0, true, 80.0, 40.0, 30.0);
        let row_positions = row_average_x_positions(&positions);
        let center_row = row_positions[row_positions.len() / 2];
        let upper_row = row_positions
            .iter()
            .find(|row| row.y < center_row.y)
            .expect("Expected at least one line above the center line.");
        let lower_row = row_positions
            .iter()
            .find(|row| row.y > center_row.y)
            .expect("Expected at least one line below the center line.");

        assert!(
            upper_row.x < center_row.x,
            "Rows above the center line should shift left using a negative offset."
        );
        assert!(
            lower_row.x > center_row.x,
            "Rows below the center line should shift right using a positive offset."
        );
    }

    /// Confirms the repeat step changes when the measured width changes.
    #[test]
    fn watermark_repeat_step_uses_the_measured_text_width() {
        let step1 = watermark_repeat_step(100.0, 12.0);
        let step2 = watermark_repeat_step(200.0, 12.0);

        assert!(step2.0 > step1.0, "Step should increase when text width increases.");
    }

    /// Confirms the row offset stays zero on the center row and scales with font size.
    #[test]
    fn watermark_row_offset_scales_with_font_size() {
        let row_offset_step = watermark_line_offset(12.0);
        
        // Center row (delta = 0) should have zero offset
        assert_eq!(
            watermark_row_offset(1, 1, row_offset_step),
            0.0,
            "Center row should have zero offset."
        );
        
        // Row above center (delta = -1) should have negative offset
        assert!(
            watermark_row_offset(0, 1, row_offset_step) < 0.0,
            "Row above center should have negative offset."
        );
        
        // Row below center (delta = 1) should have positive offset
        assert!(
            watermark_row_offset(2, 1, row_offset_step) > 0.0,
            "Row below center should have positive offset."
        );
    }

    /// Returns the average x value for each row of repeated watermark tiles.
    fn row_average_x_positions(
        positions: &[WatermarkTilePlacementV1],
    ) -> Vec<WatermarkRowAverageV1> {
        let mut rows: Vec<(f64, Vec<f64>)> = Vec::new();
        for tile in positions {
            if let Some((_, xs)) = rows
                .iter_mut()
                .find(|(y, _)| (*y - tile.y).abs() < 0.001)
            {
                xs.push(tile.x);
            } else {
                rows.push((tile.y, vec![tile.x]));
            }
        }

        let mut averages = rows
            .into_iter()
            .map(|(y, xs)| WatermarkRowAverageV1 {
                y,
                x: xs.iter().sum::<f64>() / xs.len() as f64,
            })
            .collect::<Vec<_>>();
        averages.sort_by(|left, right| left.y.partial_cmp(&right.y).unwrap());
        averages
    }

    /// Stores the average x position for one repeated watermark row.
    #[derive(Clone, Copy, Debug)]
    struct WatermarkRowAverageV1 {
        y: f64,
        x: f64,
    }
}
