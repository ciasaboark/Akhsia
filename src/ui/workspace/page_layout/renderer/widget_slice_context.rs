//! Widget slice context for overflow widgets that span multiple page targets.

use crate::ui::workspace::page_layout::renderer::render_target::PageRenderTargetV1;

/// Context for one slice of a widget that spans multiple page targets.
///
/// This context is used by widgets like query tables that can overflow
/// across multiple physical page slices. It carries information about
/// which slice is being rendered and the total number of slices.
#[derive(Debug, Clone, PartialEq)]
pub struct PageRenderWidgetSliceContextV1 {
    /// The page target being rendered.
    target: PageRenderTargetV1,
    /// The widget object ID.
    widget_object_id: String,
    /// Zero-based column slice index.
    column_slice_index: usize,
    /// Total number of column slices for this widget.
    column_slice_count: usize,
    /// Zero-based row slice index.
    row_slice_index: usize,
    /// Total number of row slices for this widget.
    row_slice_count: usize,
}

impl PageRenderWidgetSliceContextV1 {
    /// Creates a new widget slice context.
    ///
    /// # Arguments
    ///
    /// * `target` - The page target being rendered.
    /// * `widget_object_id` - The widget object ID.
    /// * `column_slice_index` - Zero-based column slice index (must be less than `column_slice_count`).
    /// * `column_slice_count` - Total number of column slices for this widget.
    /// * `row_slice_index` - Zero-based row slice index (must be less than `row_slice_count`).
    /// * `row_slice_count` - Total number of row slices for this widget.
    ///
    /// # Panics
    ///
    /// Panics if `column_slice_index >= column_slice_count` or `row_slice_index >= row_slice_count`.
    pub fn new(
        target: PageRenderTargetV1,
        widget_object_id: impl Into<String>,
        column_slice_index: usize,
        column_slice_count: usize,
        row_slice_index: usize,
        row_slice_count: usize,
    ) -> Self {
        if column_slice_index >= column_slice_count {
            panic!(
                "column_slice_index {} is out of range for column_slice_count {}",
                column_slice_index, column_slice_count
            );
        }
        if row_slice_index >= row_slice_count {
            panic!(
                "row_slice_index {} is out of range for row_slice_count {}",
                row_slice_index, row_slice_count
            );
        }

        Self {
            target,
            widget_object_id: widget_object_id.into(),
            column_slice_index,
            column_slice_count,
            row_slice_index,
            row_slice_count,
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

    /// Returns the zero-based column slice index.
    pub fn column_slice_index(&self) -> usize {
        self.column_slice_index
    }

    /// Returns the total number of column slices for this widget.
    pub fn column_slice_count(&self) -> usize {
        self.column_slice_count
    }

    /// Returns the zero-based row slice index.
    pub fn row_slice_index(&self) -> usize {
        self.row_slice_index
    }

    /// Returns the total number of row slices for this widget.
    pub fn row_slice_count(&self) -> usize {
        self.row_slice_count
    }

    /// Returns `true` if this is the primary column slice (column slice index is zero).
    pub fn is_primary_column_slice(&self) -> bool {
        self.column_slice_index == 0
    }

    /// Returns `true` if this is the primary row slice (row slice index is zero).
    pub fn is_primary_row_slice(&self) -> bool {
        self.row_slice_index == 0
    }

    /// Returns `true` if this is the primary slice (both column and row slice indexes are zero).
    pub fn is_primary_slice(&self) -> bool {
        self.column_slice_index == 0 && self.row_slice_index == 0
    }

    /// Returns `true` if this is a continuation column slice (column slice index is non-zero).
    pub fn is_continuation_column_slice(&self) -> bool {
        self.column_slice_index > 0
    }

    /// Returns `true` if this is a continuation row slice (row slice index is non-zero).
    pub fn is_continuation_row_slice(&self) -> bool {
        self.row_slice_index > 0
    }

    /// Returns `true` if this is a continuation slice (either column or row slice index is non-zero).
    pub fn is_continuation_slice(&self) -> bool {
        self.column_slice_index > 0 || self.row_slice_index > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_slice_context_marks_primary_column_and_row_slices() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderWidgetSliceContextV1::new(target.clone(), "widget-1", 0, 1, 0, 3);

        assert!(context.is_primary_column_slice());
        assert!(context.is_primary_row_slice());
        assert!(context.is_primary_slice());
        assert!(!context.is_continuation_column_slice());
        assert!(!context.is_continuation_row_slice());
        assert!(!context.is_continuation_slice());

        let context = PageRenderWidgetSliceContextV1::new(target, "widget-1", 1, 2, 0, 3);

        assert!(!context.is_primary_column_slice());
        assert!(context.is_primary_row_slice());
        assert!(!context.is_primary_slice());
        assert!(context.is_continuation_column_slice());
        assert!(!context.is_continuation_row_slice());
        assert!(context.is_continuation_slice());
    }

    #[test]
    fn widget_slice_context_tracks_column_and_row_slice_counts() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderWidgetSliceContextV1::new(target, "widget-1", 0, 3, 0, 2);

        assert_eq!(context.column_slice_count(), 3);
        assert_eq!(context.row_slice_count(), 2);
        assert_eq!(context.column_slice_index(), 0);
        assert_eq!(context.row_slice_index(), 0);
    }

    #[test]
    #[should_panic(expected = "column_slice_index 3 is out of range for column_slice_count 3")]
    fn widget_slice_context_rejects_column_slice_indexes_past_the_end() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        PageRenderWidgetSliceContextV1::new(target, "widget-1", 3, 3, 0, 1);
    }

    #[test]
    #[should_panic(expected = "row_slice_index 2 is out of range for row_slice_count 2")]
    fn widget_slice_context_rejects_row_slice_indexes_past_the_end() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        PageRenderWidgetSliceContextV1::new(target, "widget-1", 0, 1, 2, 2);
    }

    #[test]
    fn widget_slice_context_returns_target_reference() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderWidgetSliceContextV1::new(target.clone(), "widget-1", 0, 1, 0, 1);

        assert_eq!(context.target().page_id, "page-1");
        assert_eq!(context.target().page_index, 0);
        assert_eq!(context.target().continuation_index, 0);
    }

    #[test]
    fn widget_slice_context_returns_widget_object_id() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderWidgetSliceContextV1::new(target, "widget-1", 0, 1, 0, 1);

        assert_eq!(context.widget_object_id(), "widget-1");
    }
}
