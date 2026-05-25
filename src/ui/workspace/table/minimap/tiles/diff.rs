use super::{MinimapCellTone, MinimapTileCell, MinimapTileSet};

/// Default configuration used by the experimental row-diff minimap renderer.
pub(in crate::ui::workspace::table::minimap) const DEFAULT_DIFF_CONFIG: DiffMinimapConfig =
    DiffMinimapConfig {
        group_size: 5,
        sensitivity: 0.8,
    };

/// Controls how row-difference overlays are calculated for the minimap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::workspace::table::minimap) struct DiffMinimapConfig {
    /// Number of adjacent rows compared as a single block.
    pub(in crate::ui::workspace::table::minimap) group_size: usize,
    /// Overlay sensitivity, where 0 disables overlays and 1 makes any change red.
    pub(in crate::ui::workspace::table::minimap) sensitivity: f64,
}

/// Stores grouped per-cell diff scores used by the diff minimap renderer.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::workspace::table::minimap) struct MinimapDiffOverlay {
    /// Number of source rows represented by one diff group.
    pub(in crate::ui::workspace::table::minimap) group_size: usize,
    /// One score row per source row, preserving the tile row order.
    pub(in crate::ui::workspace::table::minimap) rows: Vec<Vec<f64>>,
    /// One collapsed score per row group.
    pub(in crate::ui::workspace::table::minimap) groups: Vec<f64>,
}

/// Builds the row-diff overlay model for one minimap tile set.
pub(in crate::ui::workspace::table::minimap) fn build_overlay(
    tiles: &MinimapTileSet,
    config: DiffMinimapConfig,
) -> MinimapDiffOverlay {
    let group_size = config.group_size.max(1);
    if tiles.rows.is_empty() || tiles.column_widths.is_empty() {
        return MinimapDiffOverlay {
            group_size,
            rows: Vec::new(),
            groups: Vec::new(),
        };
    }

    let groups = grouped_signatures(tiles, group_size);
    let mut group_scores = Vec::with_capacity(groups.len());
    let empty_scores = vec![0.0; tiles.column_widths.len()];
    for group_index in 0..groups.len() {
        if group_index == 0 {
            group_scores.push(empty_scores.clone());
        } else {
            group_scores.push(compare_group_signatures(
                &groups[group_index - 1],
                &groups[group_index],
                config.sensitivity,
            ));
        }
    }

    let rows = tiles
        .rows
        .iter()
        .enumerate()
        .map(|(row_index, _)| {
            group_scores
                .get(row_index / group_size)
                .cloned()
                .unwrap_or_else(|| empty_scores.clone())
        })
        .collect();

    let group_bands = group_scores
        .iter()
        .map(|scores| scores.iter().copied().fold(0.0, f64::max))
        .collect();

    MinimapDiffOverlay {
        group_size,
        rows,
        groups: group_bands,
    }
}

/// Stores one grouped content signature for every column.
#[derive(Clone, Debug, PartialEq)]
struct GroupSignature {
    /// Per-column signatures for this source row group.
    columns: Vec<ColumnSignature>,
}

/// Stores a coarse content signature for one column over a row group.
#[derive(Clone, Debug, PartialEq)]
struct ColumnSignature {
    /// Number of non-empty text-like cells in this group.
    text_count: usize,
    /// Number of non-empty numeric cells in this group.
    numeric_count: usize,
    /// Number of empty cells in this group.
    empty_count: usize,
    /// Sum of pseudo-text widths for visible cells in this group.
    text_width_sum: f64,
    /// Sum of squared pseudo-text widths for visible cells in this group.
    text_width_square_sum: f64,
    /// Mixed fingerprint of all visible values in this group.
    value_fingerprint_mix: u64,
    /// Actual displayed values in row order for this group/column.
    values: Vec<Option<String>>,
}

impl ColumnSignature {
    /// Builds an empty column signature.
    fn empty() -> Self {
        Self {
            text_count: 0,
            numeric_count: 0,
            empty_count: 0,
            text_width_sum: 0.0,
            text_width_square_sum: 0.0,
            value_fingerprint_mix: 0,
            values: Vec::new(),
        }
    }

    /// Adds one minimap cell into this column signature.
    fn add_cell(&mut self, cell: &MinimapTileCell) {
        match cell.tone {
            MinimapCellTone::Empty => self.empty_count += 1,
            MinimapCellTone::Numeric => self.numeric_count += 1,
            MinimapCellTone::Text => self.text_count += 1,
        }

        if cell.tone != MinimapCellTone::Empty {
            self.text_width_sum += cell.text_width;
            self.text_width_square_sum += cell.text_width * cell.text_width;
            self.value_fingerprint_mix = self
                .value_fingerprint_mix
                .wrapping_add(cell.value_fingerprint.rotate_left(13));
        }
        self.values.push(cell.display_text.clone());
    }

    /// Returns the total number of cells represented by this signature.
    fn total_count(&self) -> usize {
        self.text_count + self.numeric_count + self.empty_count
    }

    /// Returns the mean visible text width for this signature.
    fn average_text_width(&self) -> f64 {
        let visible_count = self.text_count + self.numeric_count;
        if visible_count == 0 {
            0.0
        } else {
            self.text_width_sum / visible_count as f64
        }
    }
}

/// Builds column signatures for every row group in the tile set.
fn grouped_signatures(tiles: &MinimapTileSet, group_size: usize) -> Vec<GroupSignature> {
    tiles
        .rows
        .chunks(group_size)
        .map(|rows| {
            let mut columns = vec![ColumnSignature::empty(); tiles.column_widths.len()];
            for row in rows {
                for (column_index, cell) in row.cells.iter().enumerate() {
                    if let Some(signature) = columns.get_mut(column_index) {
                        signature.add_cell(cell);
                    }
                }
            }
            GroupSignature { columns }
        })
        .collect()
}

/// Compares two grouped signatures and returns one adjusted score per column.
fn compare_group_signatures(
    previous: &GroupSignature,
    current: &GroupSignature,
    sensitivity: f64,
) -> Vec<f64> {
    current
        .columns
        .iter()
        .enumerate()
        .map(|(column_index, current_column)| {
            let raw_score = previous
                .columns
                .get(column_index)
                .map(|previous_column| raw_column_diff_score(previous_column, current_column))
                .unwrap_or(1.0);
            apply_sensitivity(raw_score, sensitivity)
        })
        .collect()
}

/// Calculates the raw 0-1 difference score between two column signatures.
fn raw_column_diff_score(previous: &ColumnSignature, current: &ColumnSignature) -> f64 {
    if previous == current {
        return 0.0;
    }

    /*
     * Compare several cheap aggregate signals rather than row-by-row values.
     * This is deliberately coarse because the minimap compresses many rows
     * into very few pixels, and exact edit distance would be both slower and
     * visually noisier than a grouped signature difference.
     */
    let count_score = count_distribution_score(previous, current);
    let width_score = normalized_delta(previous.average_text_width(), current.average_text_width());
    let content_score = exact_content_score(previous, current);
    (count_score * 0.25 + width_score * 0.15 + content_score * 0.60).clamp(0.0, 1.0)
}

/// Compares actual displayed values between two grouped column signatures.
fn exact_content_score(previous: &ColumnSignature, current: &ColumnSignature) -> f64 {
    let max_len = previous.values.len().max(current.values.len()).max(1);
    let changed_count = (0..max_len)
        .filter(|index| previous.values.get(*index) != current.values.get(*index))
        .count();
    changed_count as f64 / max_len as f64
}

/// Compares cell-kind distribution between two column signatures.
fn count_distribution_score(previous: &ColumnSignature, current: &ColumnSignature) -> f64 {
    let max_count = previous.total_count().max(current.total_count()).max(1) as f64;
    let text_delta = previous.text_count.abs_diff(current.text_count) as f64 / max_count;
    let numeric_delta = previous.numeric_count.abs_diff(current.numeric_count) as f64 / max_count;
    let empty_delta = previous.empty_count.abs_diff(current.empty_count) as f64 / max_count;
    ((text_delta + numeric_delta + empty_delta) / 2.0).clamp(0.0, 1.0)
}

/// Returns a normalized absolute difference between two numeric signals.
fn normalized_delta(previous: f64, current: f64) -> f64 {
    if previous == current {
        return 0.0;
    }

    let denominator = previous.abs().max(current.abs()).max(1.0);
    ((previous - current).abs() / denominator).clamp(0.0, 1.0)
}

/// Applies user-tunable sensitivity to one raw difference score.
fn apply_sensitivity(raw_score: f64, sensitivity: f64) -> f64 {
    if raw_score <= 0.0 || sensitivity <= 0.0 {
        0.0
    } else if sensitivity >= 1.0 {
        1.0
    } else {
        /*
         * The minimap's raw content score is often already moderate-to-high
         * because SQL rows commonly differ in at least one value. Use a soft
         * exponential scale instead of a gain curve so low sensitivity values
         * remain genuinely subtle while upper values still become prominent.
         */
        let curved_sensitivity = sensitivity.clamp(0.0, 1.0).powf(1.5);
        (raw_score * curved_sensitivity * 1.5).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::super::MinimapTileRow;
    use super::{
        DiffMinimapConfig, MinimapCellTone, MinimapTileCell, MinimapTileSet, apply_sensitivity,
        build_overlay,
    };

    #[test]
    fn diff_overlay_does_not_mark_the_first_group() {
        /*
         * The first group has no prior group to compare against. Treating it
         * as different would make every minimap start with a false-positive
         * red or green band, which would make the diff view less trustworthy.
         */
        let tiles = tile_set(vec![vec![text_cell(40.0)], vec![text_cell(40.0)]]);

        let overlay = build_overlay(
            &tiles,
            DiffMinimapConfig {
                group_size: 1,
                sensitivity: 1.0,
            },
        );

        assert_eq!(overlay.rows[0][0], 0.0);
    }

    #[test]
    fn diff_overlay_groups_adjacent_rows_before_comparing() {
        /*
         * The minimap compresses rows aggressively. Comparing small row groups
         * prevents tiny row-by-row differences from dominating the display and
         * gives the renderer a signal that better matches what the user sees.
         */
        let tiles = tile_set(vec![
            vec![text_cell(20.0)],
            vec![text_cell(20.0)],
            vec![text_cell(80.0)],
            vec![text_cell(80.0)],
        ]);

        let overlay = build_overlay(
            &tiles,
            DiffMinimapConfig {
                group_size: 2,
                sensitivity: 1.0,
            },
        );

        assert_eq!(overlay.rows[0][0], 0.0);
        assert_eq!(overlay.rows[1][0], 0.0);
        assert_eq!(overlay.rows[2][0], 1.0);
        assert_eq!(overlay.rows[3][0], 1.0);
        assert_eq!(overlay.groups, vec![0.0, 1.0]);
    }

    #[test]
    fn diff_overlay_sensitivity_zero_hides_all_changes() {
        /*
         * Sensitivity 0 is a useful hard-off mode for future preferences. Even
         * when source data changes dramatically, the overlay model should
         * produce no visible scores at this setting.
         */
        assert_eq!(apply_sensitivity(0.9, 0.0), 0.0);
    }

    #[test]
    fn diff_overlay_sensitivity_one_promotes_any_change_to_red() {
        /*
         * Sensitivity 1 means any non-zero difference should be rendered at
         * maximum intensity. Keeping this behavior explicit makes the future
         * preference easy to explain and verify.
         */
        assert_eq!(apply_sensitivity(0.01, 1.0), 1.0);
    }

    #[test]
    fn diff_overlay_mid_sensitivity_uses_curved_gain() {
        /*
         * A direct linear scale made most slider positions look nearly
         * identical until the user reached 1.0. Mid-range sensitivity should
         * now amplify moderate changes enough to be visible, while still
         * keeping the score below the max-intensity behavior reserved for 1.0.
         */
        let adjusted_score = apply_sensitivity(0.2, 0.5);

        assert!(
            adjusted_score > 0.1,
            "A mid sensitivity should still make a moderate raw score visible; got {adjusted_score}."
        );
        assert!(
            adjusted_score < 0.2,
            "A mid sensitivity should not over-amplify moderate differences; got {adjusted_score}."
        );
    }

    #[test]
    fn diff_overlay_low_sensitivity_keeps_common_changes_subtle() {
        /*
         * A previous gain curve made the low end of the slider nearly useless:
         * common row differences were still drawn at high intensity even near
         * the minimum value. Protect the low end so users can dial the overlay
         * back without disabling it entirely.
         */
        let adjusted_score = apply_sensitivity(0.6, 0.1);

        assert!(
            adjusted_score < 0.05,
            "Low sensitivity should keep a common row change subtle; got {adjusted_score}."
        );
    }

    #[test]
    fn diff_overlay_detects_equal_width_value_changes() {
        /*
         * Real reports often have fixed-width identifiers or repeated status
         * strings. Equal visual length should still produce a diff overlay
         * when the value itself changed between row groups.
         */
        let tiles = tile_set(vec![
            vec![text_cell_with_fingerprint(28.0, 11)],
            vec![text_cell_with_fingerprint(28.0, 22)],
        ]);

        let overlay = build_overlay(
            &tiles,
            DiffMinimapConfig {
                group_size: 1,
                sensitivity: 1.0,
            },
        );

        assert_eq!(overlay.rows[0][0], 0.0);
        assert_eq!(overlay.rows[1][0], 1.0);
    }

    #[test]
    fn diff_overlay_uses_actual_content_not_just_hash_mixes() {
        /*
         * Aggregate hash mixes can miss reordered values or repeated values
         * that happen to produce the same broad group signal. The diff minimap
         * should compare the displayed content in row order so it can flag
         * real row-level changes.
         */
        let tiles = tile_set(vec![
            vec![text_cell_with_text(28.0, "alpha")],
            vec![text_cell_with_text(28.0, "beta")],
        ]);

        let overlay = build_overlay(
            &tiles,
            DiffMinimapConfig {
                group_size: 1,
                sensitivity: 1.0,
            },
        );

        assert_eq!(overlay.rows[1][0], 1.0);
    }

    /// Builds a test tile set with one width per supplied cell.
    fn tile_set(rows: Vec<Vec<MinimapTileCell>>) -> MinimapTileSet {
        let column_count = rows.first().map(|row| row.len()).unwrap_or_default();
        MinimapTileSet {
            column_widths: vec![100.0; column_count],
            rows: rows
                .into_iter()
                .map(|cells| MinimapTileRow { cells })
                .collect(),
        }
    }

    /// Builds a visible text cell with the requested pseudo-text width.
    fn text_cell(text_width: f64) -> MinimapTileCell {
        MinimapTileCell {
            tone: MinimapCellTone::Text,
            text_width,
            value_fingerprint: text_width.to_bits(),
            display_text: Some(format!("text-{text_width}")),
        }
    }

    /// Builds a visible text cell with a caller-controlled fingerprint.
    fn text_cell_with_fingerprint(text_width: f64, value_fingerprint: u64) -> MinimapTileCell {
        MinimapTileCell {
            tone: MinimapCellTone::Text,
            text_width,
            value_fingerprint,
            display_text: Some(format!("value-{value_fingerprint}")),
        }
    }

    /// Builds a visible text cell with exact displayed content.
    fn text_cell_with_text(text_width: f64, display_text: &str) -> MinimapTileCell {
        MinimapTileCell {
            tone: MinimapCellTone::Text,
            text_width,
            value_fingerprint: 1,
            display_text: Some(display_text.to_owned()),
        }
    }
}
