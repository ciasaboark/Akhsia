use relm4::gtk;

/// Width of the first minimap placeholder rail.
pub(crate) const MINIMAP_WIDTH_PX: i32 = 108;
/// Conservative right margin to keep the minimap clear of the native scrollbar.
pub(crate) const MINIMAP_SCROLLBAR_MARGIN_PX: i32 = 24;
/// Top and bottom margins that keep the overlay clear of table scrollbars.
pub(super) const MINIMAP_VERTICAL_MARGIN_PX: i32 = 24;
/// Minimum vertical viewport marker height so long reports remain usable.
pub(super) const MINIMAP_MIN_VERTICAL_VIEWPORT_PX: f64 = 40.0;
/// Minimum horizontal viewport marker width for scaled minimaps.
pub(super) const MINIMAP_MIN_HORIZONTAL_VIEWPORT_PX: f64 = 16.0;

/// Stores one scroll axis snapshot used by minimap layout calculations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AxisMetrics {
    /// Current scroll offset on this axis.
    pub(super) value: f64,
    /// Visible page size on this axis.
    pub(super) page_size: f64,
    /// Total scrollable content extent on this axis.
    pub(super) upper: f64,
}

/// Stores one highlighted viewport rectangle drawn inside the minimap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MinimapViewportRect {
    /// Left edge of the highlighted viewport in minimap coordinates.
    pub(super) x: f64,
    /// Top edge of the highlighted viewport in minimap coordinates.
    pub(super) y: f64,
    /// Width of the highlighted viewport in minimap coordinates.
    pub(super) width: f64,
    /// Height of the highlighted viewport in minimap coordinates.
    pub(super) height: f64,
}

/// Maps one scroll adjustment axis onto a minimap coordinate and size.
pub(super) fn adjustment_axis_rect(
    metrics: AxisMetrics,
    minimap_size: f64,
    edge_padding: f64,
    minimum_size: f64,
) -> (f64, f64) {
    let available_size = (minimap_size - (edge_padding * 2.0)).max(0.0);
    if metrics.upper <= 0.0 || metrics.page_size <= 0.0 || available_size <= 0.0 {
        return (edge_padding, 0.0);
    }

    let viewport_size = (metrics.page_size / metrics.upper * available_size)
        .clamp(minimum_size.min(available_size), available_size);
    let scrollable = (metrics.upper - metrics.page_size).max(0.0);
    let max_position = (available_size - viewport_size).max(0.0);
    let position = if scrollable > 0.0 {
        (metrics.value / scrollable).clamp(0.0, 1.0) * max_position
    } else {
        0.0
    };

    (edge_padding + position, viewport_size)
}

/// Draws the temporary minimap background and one highlighted viewport rectangle.
pub(super) fn draw_placeholder_minimap(
    context: &gtk::cairo::Context,
    width: f64,
    height: f64,
    viewport: MinimapViewportRect,
) {
    context.set_source_rgba(1.0, 0.0, 0.0, 0.20);
    context.rectangle(0.0, 0.0, width, height);
    let _ = context.fill();

    if viewport.width <= 0.0 || viewport.height <= 0.0 {
        return;
    }

    context.set_source_rgba(0.00, 0.42, 0.40, 0.32);
    context.rectangle(viewport.x, viewport.y, viewport.width, viewport.height);
    let _ = context.fill();

    context.set_source_rgba(0.00, 0.42, 0.40, 0.75);
    context.rectangle(
        viewport.x + 0.5,
        viewport.y + 0.5,
        (viewport.width - 1.0).max(1.0),
        (viewport.height - 1.0).max(1.0),
    );
    let _ = context.stroke();
}
