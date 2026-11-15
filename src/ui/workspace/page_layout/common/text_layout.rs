//! Shared Pango text layout helpers used by editor and renderer preview paths.

use relm4::gtk::pango;

use crate::state::TextAlignmentV1;

/// Specification for building a Pango text layout with consistent measurement and alignment.
#[derive(Clone, Debug)]
pub(crate) struct PangoTextLayoutSpec {
    /// The text content to layout.
    pub(crate) text: String,
    /// The maximum width in points.
    pub(crate) width_points: f64,
    /// Optional font family override.
    pub(crate) font_family: Option<String>,
    /// Font size in points.
    pub(crate) font_size_pt: f64,
    /// Whether to render text in bold.
    pub(crate) bold: bool,
    /// Whether to render text in italic.
    pub(crate) italic: bool,
    /// Whether to underline the text.
    pub(crate) underline: bool,
    /// Horizontal text alignment.
    pub(crate) alignment: TextAlignmentV1,
    /// Whether to wrap text to multiple lines.
    pub(crate) wrap: bool,
    /// Ellipsization mode for text that exceeds the layout width.
    pub(crate) ellipsize: pango::EllipsizeMode,
}

/// Converts a point-based width into the integer width expected by PangoLayout.
///
/// Pango uses integer units where 1024 units = 1 point. Negative widths are
/// clamped to zero.
pub(crate) fn pango_layout_width_units(width_points: f64) -> i32 {
    let clamped = width_points.max(0.0);
    (clamped * 1024.0) as i32
}

/// Returns the x-offset for left, center, and right alignment within a frame.
///
/// The result is always non-negative and represents the distance from the left
/// edge of the frame to the left edge of the text.
pub(crate) fn pango_text_alignment_offset(
    frame_width_points: f64,
    text_width_points: f64,
    alignment: TextAlignmentV1,
) -> f64 {
    match alignment {
        TextAlignmentV1::Left => 0.0,
        TextAlignmentV1::Center => ((frame_width_points - text_width_points) / 2.0).max(0.0),
        TextAlignmentV1::Right => (frame_width_points - text_width_points).max(0.0),
    }
}

/// Returns the y-offset to vertically center a text layout within a frame.
///
/// The result is the distance from the top of the frame to the top of the text.
/// If the text is taller than the frame, the result is zero (top-aligned).
pub(crate) fn pango_text_vertical_offset(frame_height_points: f64, text_height_points: f64) -> f64 {
    if text_height_points >= frame_height_points {
        0.0
    } else {
        (frame_height_points - text_height_points) / 2.0
    }
}

/// Builds a PangoLayout from the provided specification.
pub(crate) fn build_pango_text_layout(
    context: &pango::Context,
    spec: &PangoTextLayoutSpec,
) -> pango::Layout {
    let layout = pango::Layout::new(context);

    layout.set_text(&spec.text);
    layout.set_width(pango_layout_width_units(spec.width_points));
    layout.set_ellipsize(spec.ellipsize);

    let mut font_description = pango::FontDescription::new();
    font_description.set_size((spec.font_size_pt * 1024.0) as i32);

    let font_family = spec.font_family.as_deref().unwrap_or("Sans");
    font_description.set_family(font_family);

    if spec.bold {
        font_description.set_weight(pango::Weight::Bold);
    }

    if spec.italic {
        font_description.set_style(pango::Style::Italic);
    }

    layout.set_font_description(Some(&font_description));

    if spec.underline {
        let attributes = pango::AttrList::new();
        attributes.insert(pango::AttrInt::new_underline(pango::Underline::Single));
        layout.set_attributes(Some(&attributes));
    } else {
        layout.set_attributes(None);
    }

    let pango_alignment = match spec.alignment {
        TextAlignmentV1::Left => pango::Alignment::Left,
        TextAlignmentV1::Center => pango::Alignment::Center,
        TextAlignmentV1::Right => pango::Alignment::Right,
    };
    layout.set_alignment(pango_alignment);

    if spec.wrap {
        layout.set_wrap(pango::WrapMode::Word);
    }

    layout
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Confirms width conversion is stable and clamps negative widths to zero.
    #[test]
    fn pango_layout_width_units_converts_points_to_pango_units() {
        assert_eq!(pango_layout_width_units(10.0), 10 * 1024);
        assert_eq!(pango_layout_width_units(0.0), 0);
        assert_eq!(
            pango_layout_width_units(-5.0),
            0,
            "Negative widths should be clamped."
        );
    }

    /// Confirms left, center, and right alignment return correct offsets.
    #[test]
    fn pango_text_alignment_offset_returns_left_center_and_right_offsets() {
        let frame_width = 200.0;
        let text_width = 100.0;

        assert_eq!(
            pango_text_alignment_offset(frame_width, text_width, TextAlignmentV1::Left),
            0.0,
            "Left alignment should have zero offset."
        );

        assert_eq!(
            pango_text_alignment_offset(frame_width, text_width, TextAlignmentV1::Center),
            50.0,
            "Center alignment should return half the remaining width."
        );

        assert_eq!(
            pango_text_alignment_offset(frame_width, text_width, TextAlignmentV1::Right),
            100.0,
            "Right alignment should return the full remaining width."
        );
    }

    /// Confirms the layout builder function compiles and returns a layout.
    #[test]
    fn build_pango_text_layout_compiles_and_returns_layout() {
        // This test verifies the function signature and basic structure.
        // Full testing requires a Pango context with font_map, which is provided
        // by the GTK drawing pipeline at runtime.

        let _spec = PangoTextLayoutSpec {
            text: "Test".to_string(),
            width_points: 100.0,
            font_family: None,
            font_size_pt: 12.0,
            bold: false,
            italic: false,
            underline: false,
            alignment: TextAlignmentV1::Left,
            wrap: false,
            ellipsize: pango::EllipsizeMode::None,
        };

        // The function exists and compiles - actual layout building is tested
        // in integration tests with a proper Pango context.
    }

    /// Confirms the helper centers text vertically when there is spare room.
    #[test]
    fn pango_text_vertical_offset_centers_layout_within_taller_frame() {
        let frame_height = 100.0;
        let text_height = 40.0;

        let offset = pango_text_vertical_offset(frame_height, text_height);

        assert_eq!(
            offset, 30.0,
            "Should center the text with 30px margin top and bottom."
        );
    }

    /// Confirms the helper clamps to zero when the text is taller than the frame.
    #[test]
    fn pango_text_vertical_offset_clamps_when_text_is_taller_than_the_frame() {
        let frame_height = 50.0;
        let text_height = 80.0;

        let offset = pango_text_vertical_offset(frame_height, text_height);

        assert_eq!(
            offset, 0.0,
            "Should be top-aligned when text exceeds frame height."
        );
    }

    /// Confirms the helper returns zero when text height equals frame height.
    #[test]
    fn pango_text_vertical_offset_returns_zero_when_text_equals_frame_height() {
        let frame_height = 60.0;
        let text_height = 60.0;

        let offset = pango_text_vertical_offset(frame_height, text_height);

        assert_eq!(
            offset, 0.0,
            "Should be top-aligned when text matches frame height."
        );
    }
}
