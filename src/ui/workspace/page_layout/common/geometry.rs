use crate::state::{LengthV1, PageDefinitionV1, PageOrientationV1, PageSetupV1, PaperSizeV1};

/// Converts one layout length into PDF points.
pub(crate) fn length_to_points(length: LengthV1) -> f64 {
    crate::state::length_to_points(length)
}

/// Returns the rendered page size in points for one page setup.
pub(crate) fn page_size_points(setup: &PageSetupV1, fallback: &PageDefinitionV1) -> (f64, f64) {
    let (mut width, mut height) =
        setup
            .paper_size
            .points()
            .unwrap_or_else(|| match &setup.paper_size {
                PaperSizeV1::Custom { width, height } => {
                    (length_to_points(*width), length_to_points(*height))
                }
                _ => (612.0, 792.0),
            });

    if matches!(setup.orientation, PageOrientationV1::Landscape) {
        std::mem::swap(&mut width, &mut height);
    }

    if width <= 0.0 || height <= 0.0 {
        return (fallback.width.max(1.0), fallback.height.max(1.0));
    }

    (width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Confirms the geometry helper preserves point-based lengths and converts inches.
    #[test]
    fn length_to_points_converts_inches_and_preserves_points() {
        assert_eq!(length_to_points(LengthV1::points(72.0)), 72.0);
        assert_eq!(length_to_points(LengthV1::inches(1.0)), 72.0);
        assert!((length_to_points(LengthV1::millimeters(25.4)) - 72.0).abs() < f64::EPSILON);
    }

    /// Confirms page sizing honors orientation and custom dimensions.
    #[test]
    fn page_size_points_uses_letter_orientation_and_custom_lengths() {
        let fallback = PageDefinitionV1::default();
        let mut portrait = PageSetupV1::default();
        portrait.paper_size = PaperSizeV1::Letter;
        assert_eq!(page_size_points(&portrait, &fallback), (612.0, 792.0));

        let mut landscape = portrait.clone();
        landscape.orientation = PageOrientationV1::Landscape;
        assert_eq!(page_size_points(&landscape, &fallback), (792.0, 612.0));

        let mut custom = PageSetupV1::default();
        custom.paper_size = PaperSizeV1::Custom {
            width: LengthV1::inches(4.0),
            height: LengthV1::inches(6.0),
        };
        assert_eq!(page_size_points(&custom, &fallback), (288.0, 432.0));
    }
}
