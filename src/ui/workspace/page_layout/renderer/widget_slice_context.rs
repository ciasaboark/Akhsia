//! Widget slice context for overflow widgets that span multiple page targets.

use crate::ui::workspace::page_layout::renderer::render_target::PageRenderTargetV1;

/// Context for one slice of a widget that spans multiple page targets.
///
/// This context is used by widgets like query tables that can overflow
/// across multiple physical page slices. It carries information about
/// which slice is being rendered and the total number of slices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRenderWidgetSliceContextV1 {
    /// The page target being rendered.
    target: PageRenderTargetV1,
    /// The widget object ID.
    widget_object_id: String,
    /// Zero-based slice index.
    slice_index: usize,
    /// Total number of slices for this widget.
    total_slices: usize,
}

impl PageRenderWidgetSliceContextV1 {
    /// Creates a new widget slice context.
    ///
    /// # Arguments
    ///
    /// * `target` - The page target being rendered.
    /// * `widget_object_id` - The widget object ID.
    /// * `slice_index` - Zero-based slice index (must be less than `total_slices`).
    /// * `total_slices` - Total number of slices for this widget.
    ///
    /// # Panics
    ///
    /// Panics if `slice_index >= total_slices`.
    pub fn new(
        target: PageRenderTargetV1,
        widget_object_id: impl Into<String>,
        slice_index: usize,
        total_slices: usize,
    ) -> Self {
        if slice_index >= total_slices {
            panic!(
                "slice_index {} is out of range for total_slices {}",
                slice_index, total_slices
            );
        }

        Self {
            target,
            widget_object_id: widget_object_id.into(),
            slice_index,
            total_slices,
        }
    }

    /// Returns the page target being rendered.
    pub fn target(&self) -> &PageRenderTargetV1 {
        &self.target
    }

    /// Returns the widget object ID.
    pub fn widget_object_id(&self) -> &str {
        &self.widget_object_id
    }

    /// Returns the zero-based slice index.
    pub fn slice_index(&self) -> usize {
        self.slice_index
    }

    /// Returns the total number of slices for this widget.
    pub fn total_slices(&self) -> usize {
        self.total_slices
    }

    /// Returns `true` if this is the primary slice (slice index is zero).
    pub fn is_primary_slice(&self) -> bool {
        self.slice_index == 0
    }

    /// Returns `true` if this is a continuation slice (slice index is non-zero).
    pub fn is_continuation_slice(&self) -> bool {
        self.slice_index > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_slice_context_marks_primary_and_continuation_slices() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderWidgetSliceContextV1::new(target.clone(), "widget-1", 0, 3);

        assert!(context.is_primary_slice());
        assert!(!context.is_continuation_slice());

        let context = PageRenderWidgetSliceContextV1::new(target, "widget-1", 1, 3);

        assert!(!context.is_primary_slice());
        assert!(context.is_continuation_slice());
    }

    #[test]
    fn widget_slice_context_tracks_total_slice_count() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderWidgetSliceContextV1::new(target, "widget-1", 0, 3);

        assert_eq!(context.total_slices(), 3);
        assert_eq!(context.slice_index(), 0);
    }

    #[test]
    #[should_panic(expected = "slice_index 3 is out of range for total_slices 3")]
    fn widget_slice_context_rejects_slice_indexes_past_the_end() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        PageRenderWidgetSliceContextV1::new(target, "widget-1", 3, 3);
    }

    #[test]
    fn widget_slice_context_returns_target_reference() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderWidgetSliceContextV1::new(target.clone(), "widget-1", 0, 1);

        assert_eq!(context.target().page_id, "page-1");
        assert_eq!(context.target().page_index, 0);
        assert_eq!(context.target().continuation_index, 0);
    }

    #[test]
    fn widget_slice_context_returns_widget_object_id() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderWidgetSliceContextV1::new(target, "widget-1", 0, 1);

        assert_eq!(context.widget_object_id(), "widget-1");
    }
}
