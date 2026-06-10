//! Page render target identity and label helpers.

/// Identifies one renderable page slice in the shared renderer.
///
/// The render target carries the logical page number, the continuation index
/// (for pages split across multiple physical pages), and the stable page
/// definition ID the target belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRenderTargetV1 {
    /// Stable source page definition ID.
    pub page_id: String,
    /// Zero-based logical page number in the derived plan.
    pub page_index: usize,
    /// Zero-based continuation index within the page sequence.
    pub continuation_index: usize,
}

impl PageRenderTargetV1 {
    /// Creates a new page render target.
    pub fn new(page_id: impl Into<String>, page_index: usize, continuation_index: usize) -> Self {
        Self {
            page_id: page_id.into(),
            page_index,
            continuation_index,
        }
    }

    /// Returns `true` if this target is the primary slice (continuation index is zero).
    pub fn is_primary(&self) -> bool {
        self.continuation_index == 0
    }

    /// Returns `true` if this target is a continuation slice (continuation index is non-zero).
    pub fn is_continuation(&self) -> bool {
        self.continuation_index > 0
    }
}

/// Derives a display label for the page render target.
///
/// When the page has no continuation slices, the label is the plain page number.
/// When continuation slices exist, the label uses letter suffixes: `1A`, `1B`, etc.
///
/// # Arguments
///
/// * `target` - The page render target to derive a label for.
/// * `has_continuations` - Whether the page has continuation slices.
///
/// # Examples
///
/// ```
/// use crate::ui::workspace::page_layout::renderer::render_target::{PageRenderTargetV1, page_render_target_display_label};
///
/// // Primary page with no continuations
/// let target = PageRenderTargetV1::new("page-1", 0, 0);
/// assert_eq!(page_render_target_display_label(&target, false), "1");
///
/// // Primary page with continuations
/// let target = PageRenderTargetV1::new("page-1", 0, 0);
/// assert_eq!(page_render_target_display_label(&target, true), "1A");
///
/// // Continuation page
/// let target = PageRenderTargetV1::new("page-1", 1, 1);
/// assert_eq!(page_render_target_display_label(&target, true), "1B");
/// ```
pub fn page_render_target_display_label(target: &PageRenderTargetV1, has_continuations: bool) -> String {
    if !has_continuations {
        return (target.page_index + 1).to_string();
    }

    let base_page_number = target.page_index - target.continuation_index + 1;
    let letter = char::from_u32('A' as u32 + (target.continuation_index as u32))
        .expect("continuation index must be within A-Z range");
    format!("{}{}", base_page_number, letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_render_target_display_label_uses_plain_number_when_no_continuations_exist() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let label = page_render_target_display_label(&target, false);
        assert_eq!(label, "1");
    }

    #[test]
    fn page_render_target_display_label_uses_letter_suffixes_when_continuations_exist() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let label = page_render_target_display_label(&target, true);
        assert_eq!(label, "1A");

        let target = PageRenderTargetV1::new("page-1", 1, 1);
        let label = page_render_target_display_label(&target, true);
        assert_eq!(label, "1B");

        let target = PageRenderTargetV1::new("page-1", 2, 2);
        let label = page_render_target_display_label(&target, true);
        assert_eq!(label, "1C");
    }

    #[test]
    fn page_render_target_is_primary_only_when_continuation_index_is_zero() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        assert!(target.is_primary());

        let target = PageRenderTargetV1::new("page-1", 1, 1);
        assert!(!target.is_primary());

        let target = PageRenderTargetV1::new("page-1", 2, 2);
        assert!(!target.is_primary());
    }

    #[test]
    fn page_render_target_is_continuation_only_when_continuation_index_is_nonzero() {
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        assert!(!target.is_continuation());

        let target = PageRenderTargetV1::new("page-1", 1, 1);
        assert!(target.is_continuation());

        let target = PageRenderTargetV1::new("page-1", 2, 2);
        assert!(target.is_continuation());
    }
}
