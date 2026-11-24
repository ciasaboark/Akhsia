//! Page render target identity and label helpers.

use crate::ui::workspace::page_layout::renderer::render_plan::{
    PageRenderPageV1, PageRenderPlanV1,
};

use super::render_plan::PageRenderError;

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
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_primary(&self) -> bool {
        self.continuation_index == 0
    }

    /// Returns `true` if this target is a continuation slice (continuation index is non-zero).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_continuation(&self) -> bool {
        self.continuation_index > 0
    }
}

/// Derives a display label for the page render target.
///
/// When the page has no continuation slices, the label is the plain page number.
/// When continuation slices exist, the label uses letter suffixes: `1A`, `1B`, etc.
/// For continuation indices beyond `Z`, the suffix expands to multi-letter labels:
/// `AA`, `AB`, `AC`, etc.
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
///
/// // Multi-letter continuation
/// let target = PageRenderTargetV1::new("page-1", 26, 26);
/// assert_eq!(page_render_target_display_label(&target, true), "1AA");
/// ```
pub fn page_render_target_display_label(
    target: &PageRenderTargetV1,
    has_continuations: bool,
) -> String {
    if !has_continuations {
        return (target.page_index + 1).to_string();
    }

    let base_page_number = target.page_index - target.continuation_index + 1;
    let suffix = continuation_index_to_label(target.continuation_index);
    format!("{}{}", base_page_number, suffix)
}

/// Converts a continuation index to a label suffix.
///
/// Single-letter suffixes: A, B, C, ..., Z
/// Multi-letter suffixes: AA, AB, AC, ..., AZ, BA, BB, ..., ZZ, AAA, ...
fn continuation_index_to_label(index: usize) -> String {
    if index < 26 {
        let letter =
            char::from_u32('A' as u32 + (index as u32)).expect("index must be within A-Z range");
        return letter.to_string();
    }

    // Convert to base-26 representation using letters A-Z (0-indexed)
    // This is like converting to a base-26 number where A=0, B=1, ..., Z=25
    let mut result = String::new();
    let mut value = index;
    while value >= 26 {
        let remainder = value % 26;
        let letter = char::from_u32('A' as u32 + (remainder as u32))
            .expect("remainder must be within A-Z range");
        result.insert(0, letter);
        value /= 26;
    }
    // Handle the remaining value (0-indexed, so A=0 gives 'A')
    let letter =
        char::from_u32('A' as u32 + ((value - 1) as u32)).expect("value must be within A-Z range");
    result.insert(0, letter);
    result
}

/// Returns the derived page that matches the given render target.
///
/// Returns `PageRenderError` if the page ID is not found in the plan or if the
/// continuation index exceeds the available continuation slices for that page.
///
/// # Arguments
///
/// * `plan` - The render plan to search.
/// * `target` - The page render target to resolve.
///
/// # Examples
///
/// ```
/// use crate::ui::workspace::page_layout::renderer::render_target::{page_render_page_for_target, PageRenderTargetV1};
/// use crate::ui::workspace::page_layout::renderer::render_plan::{PageRenderPlanV1, PageRenderPageV1, PageRenderPageRoleV1};
///
/// let plan = PageRenderPlanV1 {
///     report_title: "Test".to_string(),
///     assets: Default::default(),
///     attachments: Default::default(),
///     report_file_path: None,
///     query_results_by_query_id: Default::default(),
///     pages: vec![
///         PageRenderPageV1 {
///             page_id: "page-1".to_string(),
///             page_index: 0,
///             role: PageRenderPageRoleV1::Primary,
///             label: "Page 1".to_string(),
///             page_setup: Default::default(),
///             widgets: vec![],
///         },
///     ],
/// };
///
/// let target = PageRenderTargetV1::new("page-1", 0, 0);
/// let page = page_render_page_for_target(&plan, &target).unwrap();
/// assert_eq!(page.page_id, "page-1");
/// ```
pub fn page_render_page_for_target<'a>(
    plan: &'a PageRenderPlanV1,
    target: &PageRenderTargetV1,
) -> Result<&'a PageRenderPageV1, PageRenderError> {
    // Find all pages with matching page_id
    let pages: Vec<&PageRenderPageV1> = plan
        .pages
        .iter()
        .filter(|p| p.page_id == target.page_id)
        .collect();

    // Check if the continuation_index is valid
    if target.continuation_index >= pages.len() {
        return Err(PageRenderError::new(format!(
            "continuation index {} is out of range for page '{}'. Found {} continuation(s)",
            target.continuation_index,
            target.page_id,
            pages.len()
        )));
    }

    // Find the page with matching page_index
    let page = pages
        .iter()
        .find(|p| p.page_index == target.page_index)
        .ok_or_else(|| {
            PageRenderError::new(format!(
                "page with id '{}' and page_index {} not found in render plan",
                target.page_id, target.page_index
            ))
        })?;

    Ok(page)
}

/// Returns all valid page targets for the render plan in render order.
///
/// The targets are returned in the same order as the pages appear in the plan,
/// with primary slices first followed by their continuations.
///
/// # Arguments
///
/// * `plan` - The render plan to enumerate.
///
/// # Examples
///
/// ```
/// use crate::ui::workspace::page_layout::renderer::render_target::{page_render_targets_for_plan, PageRenderTargetV1};
/// use crate::ui::workspace::page_layout::renderer::render_plan::{PageRenderPlanV1, PageRenderPageV1, PageRenderPageRoleV1};
///
/// let plan = PageRenderPlanV1 {
///     report_title: "Test".to_string(),
///     assets: Default::default(),
///     attachments: Default::default(),
///     report_file_path: None,
///     query_results_by_query_id: Default::default(),
///     pages: vec![
///         PageRenderPageV1 {
///             page_id: "page-1".to_string(),
///             page_index: 0,
///             role: PageRenderPageRoleV1::Primary,
///             label: "Page 1".to_string(),
///             page_setup: Default::default(),
///             widgets: vec![],
///         },
///     ],
/// };
///
/// let targets = page_render_targets_for_plan(&plan);
/// assert_eq!(targets.len(), 1);
/// assert_eq!(targets[0].page_id, "page-1");
/// ```
pub fn page_render_targets_for_plan(plan: &PageRenderPlanV1) -> Vec<PageRenderTargetV1> {
    let mut targets = Vec::new();

    // Group pages by page_id, collecting all pages with the same page_id
    let mut pages_by_id: std::collections::HashMap<String, Vec<&PageRenderPageV1>> =
        std::collections::HashMap::new();

    // First pass: group pages by page_id
    for page in &plan.pages {
        pages_by_id
            .entry(page.page_id.clone())
            .or_default()
            .push(page);
    }

    // Track which page_ids we've already processed to avoid duplicates
    let mut processed_page_ids: std::collections::HashSet<String> =
        std::collections::HashSet::new();

    // Second pass: iterate over pages in original order, generating targets for each unique page_id
    for page in &plan.pages {
        // Skip if we've already processed this page_id
        if processed_page_ids.contains(&page.page_id) {
            continue;
        }

        let pages = pages_by_id
            .get(&page.page_id)
            .expect("page_id should exist in map");

        // Generate targets with continuation_index based on position within the page sequence
        for (continuation_index, p) in pages.iter().enumerate() {
            targets.push(PageRenderTargetV1 {
                page_id: p.page_id.clone(),
                page_index: p.page_index,
                continuation_index,
            });
        }

        processed_page_ids.insert(page.page_id.clone());
    }

    targets
}

/// Returns the continuation count for a page with the given page_id.
///
/// This helper returns how many derived pages share the same `page_id` as the
/// requested target, which indicates how many continuation slices exist for that page.
///
/// # Arguments
///
/// * `plan` - The render plan to search.
/// * `page_id` - The page ID to count continuations for.
pub fn page_render_continuation_count(plan: &PageRenderPlanV1, page_id: &str) -> usize {
    plan.pages.iter().filter(|p| p.page_id == page_id).count()
}

/// Returns whether a page render target exists in the plan.
///
/// This helper checks if the requested target matches exactly one derived page
/// in the render plan. It verifies that:
/// - The page_id exists in the plan
/// - The continuation_index is within the range of available continuations
/// - The page_index matches the page at that continuation position
///
/// # Arguments
///
/// * `plan` - The render plan to search.
/// * `target` - The page render target to check.
pub fn page_render_target_exists(plan: &PageRenderPlanV1, target: &PageRenderTargetV1) -> bool {
    // Find all pages with matching page_id
    let pages: Vec<&PageRenderPageV1> = plan
        .pages
        .iter()
        .filter(|p| p.page_id == target.page_id)
        .collect();

    if pages.is_empty() {
        return false;
    }

    // Check continuation index is valid
    if target.continuation_index >= pages.len() {
        return false;
    }

    // Check page_index matches
    let expected_page_index = pages[target.continuation_index].page_index;
    target.page_index == expected_page_index
}

/// Validates that a page render target exists in the plan.
///
/// Returns `PageRenderError` if the page ID is not found or if the continuation
/// index is out of range. This helper is useful for rejecting invalid targets
/// before any rendering occurs.
///
/// The validation rules match the lookup rules in `page_render_page_for_target`:
/// - The page_id must exist in the plan
/// - The continuation_index must be within the range of pages with that page_id
/// - The page_index must match the page at that continuation position
///
/// # Arguments
///
/// * `plan` - The render plan to validate against.
/// * `target` - The page render target to validate.
pub fn validate_page_render_target(
    plan: &PageRenderPlanV1,
    target: &PageRenderTargetV1,
) -> Result<(), PageRenderError> {
    // Find all pages with matching page_id
    let pages: Vec<&PageRenderPageV1> = plan
        .pages
        .iter()
        .filter(|p| p.page_id == target.page_id)
        .collect();

    if pages.is_empty() {
        return Err(PageRenderError::new(format!(
            "page with id '{}' not found in render plan",
            target.page_id
        )));
    }

    // Validate continuation index
    if target.continuation_index >= pages.len() {
        return Err(PageRenderError::new(format!(
            "continuation index {} is out of range for page '{}'. Found {} continuation(s)",
            target.continuation_index,
            target.page_id,
            pages.len()
        )));
    }

    // Validate page_index matches the page at this continuation position
    let expected_page_index = pages[target.continuation_index].page_index;
    if target.page_index != expected_page_index {
        return Err(PageRenderError::new(format!(
            "page_index {} does not match expected page_index {} for page '{}' continuation {}",
            target.page_index, expected_page_index, target.page_id, target.continuation_index
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1;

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

    #[test]
    fn page_render_plan_lookup_returns_the_matching_page_for_a_valid_target() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-2".to_string(),
                    page_index: 1,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 2".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let page = page_render_page_for_target(&plan, &target).unwrap();
        assert_eq!(page.page_id, "page-1");
        assert_eq!(page.page_index, 0);

        let target = PageRenderTargetV1::new("page-2", 1, 0);
        let page = page_render_page_for_target(&plan, &target).unwrap();
        assert_eq!(page.page_id, "page-2");
        assert_eq!(page.page_index, 1);
    }

    #[test]
    fn page_render_plan_lookup_rejects_missing_page_ids() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            }],
        };

        let target = PageRenderTargetV1::new("page-999", 0, 0);
        let result = page_render_page_for_target(&plan, &target);
        assert!(result.is_err());
    }

    #[test]
    fn page_render_plan_enumeration_returns_all_valid_targets_in_render_order() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-2".to_string(),
                    page_index: 1,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 2".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        let targets = page_render_targets_for_plan(&plan);
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].page_id, "page-1");
        assert_eq!(targets[0].page_index, 0);
        assert_eq!(targets[1].page_id, "page-2");
        assert_eq!(targets[1].page_index, 1);
    }

    #[test]
    fn page_render_plan_enumeration_handles_continuation_pages() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        let targets = page_render_targets_for_plan(&plan);
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].page_id, "page-1");
        assert_eq!(targets[0].page_index, 0);
        assert_eq!(targets[0].continuation_index, 0);
        assert_eq!(targets[1].page_id, "page-1");
        assert_eq!(targets[1].page_index, 1);
        assert_eq!(targets[1].continuation_index, 1);
    }

    #[test]
    fn page_render_plan_validation_rejects_missing_page_ids_and_out_of_range_continuations() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        // Valid target
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        assert!(validate_page_render_target(&plan, &target).is_ok());

        // Invalid page ID
        let target = PageRenderTargetV1::new("page-999", 0, 0);
        assert!(validate_page_render_target(&plan, &target).is_err());

        // Out of range continuation index
        let target = PageRenderTargetV1::new("page-1", 0, 2);
        assert!(validate_page_render_target(&plan, &target).is_err());
    }

    #[test]
    fn page_render_target_display_label_generates_single_and_multi_letter_suffixes() {
        // Single letter suffixes A-Z
        for i in 0..26 {
            let target = PageRenderTargetV1::new("page-1", i, i);
            let label = page_render_target_display_label(&target, true);
            let expected_letter = char::from_u32('A' as u32 + (i as u32)).expect("valid letter");
            assert_eq!(
                label,
                format!("1{}", expected_letter),
                "continuation index {}",
                i
            );
        }

        // Multi-letter suffixes starting at AA (index 26)
        let target = PageRenderTargetV1::new("page-1", 26, 26);
        assert_eq!(page_render_target_display_label(&target, true), "1AA");

        let target = PageRenderTargetV1::new("page-1", 27, 27);
        assert_eq!(page_render_target_display_label(&target, true), "1AB");

        let target = PageRenderTargetV1::new("page-1", 51, 51);
        assert_eq!(page_render_target_display_label(&target, true), "1AZ");

        let target = PageRenderTargetV1::new("page-1", 52, 52);
        assert_eq!(page_render_target_display_label(&target, true), "1BA");
    }

    #[test]
    fn validate_page_render_target_rejects_missing_pages_page_indexes_and_continuation_indexes() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        // Valid target
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        assert!(validate_page_render_target(&plan, &target).is_ok());

        // Invalid page ID
        let target = PageRenderTargetV1::new("page-999", 0, 0);
        let result = validate_page_render_target(&plan, &target);
        assert!(result.is_err());
        assert!(result.unwrap_err().message.contains("not found"));

        // Out of range continuation index
        let target = PageRenderTargetV1::new("page-1", 0, 2);
        let result = validate_page_render_target(&plan, &target);
        assert!(result.is_err());
        assert!(result.unwrap_err().message.contains("continuation index"));

        // Mismatched page_index
        let target = PageRenderTargetV1::new("page-1", 5, 0);
        let result = validate_page_render_target(&plan, &target);
        assert!(result.is_err());
        assert!(result.unwrap_err().message.contains("page_index"));
    }

    #[test]
    fn page_render_page_for_target_matches_the_same_target_checks_as_validation() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        // Valid targets should pass both validation and lookup
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        assert!(validate_page_render_target(&plan, &target).is_ok());
        assert!(page_render_page_for_target(&plan, &target).is_ok());

        let target = PageRenderTargetV1::new("page-1", 1, 1);
        assert!(validate_page_render_target(&plan, &target).is_ok());
        assert!(page_render_page_for_target(&plan, &target).is_ok());

        // Invalid targets should fail both
        let target = PageRenderTargetV1::new("page-999", 0, 0);
        assert!(validate_page_render_target(&plan, &target).is_err());
        assert!(page_render_page_for_target(&plan, &target).is_err());

        let target = PageRenderTargetV1::new("page-1", 0, 2);
        assert!(validate_page_render_target(&plan, &target).is_err());
        assert!(page_render_page_for_target(&plan, &target).is_err());
    }

    #[test]
    fn page_render_target_exists_returns_true_for_valid_targets() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        // Valid primary target
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        assert!(page_render_target_exists(&plan, &target));

        // Valid continuation target
        let target = PageRenderTargetV1::new("page-1", 1, 1);
        assert!(page_render_target_exists(&plan, &target));
    }

    #[test]
    fn page_render_target_exists_returns_false_for_missing_pages_and_invalid_continuations() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            }],
        };

        // Missing page ID
        let target = PageRenderTargetV1::new("page-999", 0, 0);
        assert!(!page_render_target_exists(&plan, &target));

        // Out of range continuation index
        let target = PageRenderTargetV1::new("page-1", 0, 1);
        assert!(!page_render_target_exists(&plan, &target));

        // Mismatched page_index
        let target = PageRenderTargetV1::new("page-1", 5, 0);
        assert!(!page_render_target_exists(&plan, &target));
    }

    #[test]
    fn page_render_continuation_count_returns_the_number_of_derived_pages_for_a_page_id() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-2".to_string(),
                    page_index: 2,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 2".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        assert_eq!(page_render_continuation_count(&plan, "page-1"), 2);
        assert_eq!(page_render_continuation_count(&plan, "page-2"), 1);
        assert_eq!(page_render_continuation_count(&plan, "page-999"), 0);
    }

    #[test]
    fn validate_page_render_target_rejects_out_of_range_continuations() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        // Valid target
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        assert!(validate_page_render_target(&plan, &target).is_ok());

        // Out of range continuation index
        let target = PageRenderTargetV1::new("page-1", 0, 2);
        let result = validate_page_render_target(&plan, &target);
        assert!(result.is_err());
        assert!(result.unwrap_err().message.contains("continuation index"));
    }
}
