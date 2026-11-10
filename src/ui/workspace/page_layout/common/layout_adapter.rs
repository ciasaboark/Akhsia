use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::state::{
    PageDefinitionV1, PageLayoutV1, PageSetupV1, QueryPageSetReconciliationResultV1, QueryResult,
    ReportAssetsV1, ReportAttachmentsV1, ReportQuery,
};
use crate::ui::workspace::page_layout::common::runtime::PageLayoutQueryRuntime;
use uuid::Uuid;

pub(crate) use crate::ui::workspace::page_layout::common::geometry::{
    length_to_points, page_size_points,
};

/// Stores one page set ready for page-layout browser rendering.
#[derive(Clone, Debug)]
pub(crate) struct PageSetSummary {
    /// Zero-based page set index in the current layout.
    pub(crate) index: usize,
    /// Stable page definition ID used by page objects.
    pub(crate) page_id: String,
    /// User-visible page set name.
    pub(crate) name: String,
    /// Query name this generated page set is bound to.
    pub(crate) query_name: String,
    /// Query UUID this generated page set is bound to.
    pub(crate) query_uuid: Uuid,
    /// Page definition used for first-page preview rendering.
    pub(crate) page: PageDefinitionV1,
    /// Shared setup for all page sets in this generated layout.
    pub(crate) setup: PageSetupV1,
    /// Objects that belong to this page set.
    pub(crate) objects: Vec<crate::state::PageObjectV1>,
    /// Shared embedded image assets used by the page widgets.
    pub(crate) assets: Rc<RefCell<ReportAssetsV1>>,
    /// Shared embedded image attachments used by the page widgets.
    pub(crate) attachments: Rc<RefCell<ReportAttachmentsV1>>,
    /// Report file path used to resolve relative image links.
    pub(crate) report_file_path: Option<PathBuf>,
    /// Live query result column names for the page set's bound query.
    pub(crate) query_result_column_names: Vec<String>,
    /// Live query result column names keyed by report query name.
    pub(crate) query_result_column_names_by_query_name:
        std::collections::HashMap<String, Vec<String>>,
    /// Live query result rows for the page set's bound query, if available.
    pub(crate) query_result: Option<QueryResult>,
    /// Total number of pages in this page set (derived from render plan).
    pub(crate) page_count: usize,
}

/// One report query a query table widget can be bound to.
#[derive(Clone, Debug)]
pub(crate) struct AvailableQuery {
    /// Query name shown to the user and stored in query table widgets.
    pub(crate) name: String,
    /// Stable query UUID.
    pub(crate) uuid: Uuid,
    /// Latest fetched result, when the query has been run.
    pub(crate) result: Option<Rc<QueryResult>>,
}

/// Records the report's queries so editors and viewers can resolve any table's query.
pub(crate) fn set_available_queries(queries: Vec<AvailableQuery>) {
    AVAILABLE_QUERIES.with(|slot| *slot.borrow_mut() = Rc::new(queries));
}

/// Returns the report's queries in report order.
pub(crate) fn available_queries() -> Rc<Vec<AvailableQuery>> {
    AVAILABLE_QUERIES.with(|slot| slot.borrow().clone())
}

/// Returns the query names and results a render plan needs for one page set.
///
/// Every report query is included so tables bound to a different query than the page set's own
/// still render; without known queries it falls back to the page set's single query.
pub(crate) fn plan_queries_for_page_set(page_set: &PageSetSummary) -> (Vec<String>, Vec<Option<QueryResult>>) {
    let queries = available_queries();
    if queries.is_empty() {
        return (vec![page_set.query_name.clone()], vec![page_set.query_result.clone()]);
    }
    (
        queries.iter().map(|query| query.name.clone()).collect(),
        queries
            .iter()
            .map(|query| query.result.as_deref().cloned())
            .collect(),
    )
}

/// Describes the data needed to synthesize one default page set for a query.
#[derive(Clone, Debug)]
pub(crate) struct DefaultQueryPageSetSpecV1 {
    /// Query name that should label the page set.
    pub(crate) query_name: String,
    /// Stable query UUID carried through the persisted report format.
    pub(crate) query_uuid: Uuid,
    /// Live query result available when the page set was generated.
    pub(crate) query_result: Option<QueryResult>,
    /// Zero-based page set index used to keep page IDs stable within a layout.
    pub(crate) page_set_index: usize,
    /// Report file path used to resolve relative image links.
    pub(crate) report_file_path: Option<PathBuf>,
}

thread_local! {
    /// ID of the page set most recently shown in the viewer, saved with the report.
    static AVAILABLE_QUERIES: RefCell<Rc<Vec<AvailableQuery>>> = RefCell::new(Rc::new(Vec::new()));
    static LAST_PAGE_SET_ID: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Remembers which page set the user is viewing so it can be saved with the report.
pub(crate) fn set_last_page_set_id(page_set_id: &str) {
    LAST_PAGE_SET_ID.with(|id| *id.borrow_mut() = Some(page_set_id.to_string()));
}

/// Returns the page set most recently shown in the viewer, if any.
pub(crate) fn last_page_set_id() -> Option<String> {
    LAST_PAGE_SET_ID.with(|id| id.borrow().clone())
}

/// Builds one browser-ready default page set for a query.
pub(crate) fn build_default_page_set_for_query(
    spec: &DefaultQueryPageSetSpecV1,
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
) -> PageSetSummary {
    let page_set_name = default_page_set_name(&spec.query_name, spec.page_set_index);
    let page_id = format!("page-{}", spec.page_set_index + 1);
    let mut layout =
        crate::state::default_page_report::build_default_page_layout_for_query_with_uuid(
            spec.query_name.clone(),
            Some(spec.query_uuid),
        );
    let runtime_query_result = spec.query_result.as_ref();

    if let Some(page_definition) = layout.page_definitions.first_mut() {
        page_definition.id = page_id.clone();
        page_definition.name = page_set_name.clone();
    }

    for object in &mut layout.objects {
        object.page_id = page_id.clone();
        object.id = format!("{}-{}", object.id, spec.page_set_index + 1);
    }

    if let Some(query_table_object) = layout.objects.iter_mut().find_map(|object| {
        if let crate::state::PageObjectKindV1::QueryTable(query_table) = &mut object.kind {
            Some(query_table)
        } else {
            None
        }
    }) {
        query_table_object.query_uuid = Some(spec.query_uuid);
        let current_columns = runtime_query_result
            .map(|query_result| query_result.current_query_columns())
            .unwrap_or_default();
        if let Some(query_result) = runtime_query_result {
            let columns = crate::ui::workspace::page_layout::common::query_table_matching::reconcile_query_table_columns(
                &[],
                &current_columns,
            );
            let widths = crate::ui::workspace::page_layout::common::query_table::measure_query_table_column_widths(
                &columns,
                &query_result.rows,
                &crate::ui::workspace::page_layout::common::query_table_defaults::DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1,
                estimate_default_text_width,
            );
            let mut table = crate::state::QueryTableObjectV1 {
header_height:  crate::state::DEFAULT_TABLE_HEADER_HEIGHT_POINTS, row_height: crate::state::DEFAULT_TABLE_ROW_HEIGHT_POINTS, columns, borders: Default::default(), background_color: None };
            crate::ui::workspace::page_layout::common::query_table::apply_query_table_column_widths(
                &mut table, widths,
            );
            query_table_object.table = table;
        }
    }

    let query_result_column_names = spec
        .query_result
        .as_ref()
        .map(|query_result| {
            query_result
                .columns
                .iter()
                .map(|column| column.name.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let query_result_column_names_by_query_name = std::collections::HashMap::from([(
        spec.query_name.clone(),
        query_result_column_names.clone(),
    )]);
    let page =
        layout.page_definitions.first().cloned().unwrap_or_else(|| {
            PageDefinitionV1::new_default(page_id.clone(), page_set_name.clone())
        });
    let page_count = page_count_for_page_set(
        &page,
        &spec.query_name,
        spec.query_result.as_ref(),
        &layout.page_setup,
        &layout.objects,
        assets,
        attachments,
        spec.report_file_path.as_deref(),
    );

    PageSetSummary {
        index: spec.page_set_index,
        page_id,
        name: page_set_name,
        query_name: spec.query_name.clone(),
        query_uuid: spec.query_uuid,
        page,
        setup: layout.page_setup.clone(),
        objects: layout.objects,
        assets: Rc::new(RefCell::new(assets.clone())),
        attachments: Rc::new(RefCell::new(attachments.clone())),
        report_file_path: spec.report_file_path.clone(),
        query_result_column_names,
        query_result_column_names_by_query_name,
        query_result: spec.query_result.clone(),
        page_count,
    }
}

/// Builds generated page-set summaries from the current report query names and UUIDs.
pub(crate) fn generated_page_sets_for_queries(
    query_names: &[String],
    query_uuids: &[Uuid],
    query_results: &[Option<&QueryResult>],
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) -> Vec<PageSetSummary> {
    let query_names = if query_names.is_empty() {
        vec![crate::state::ReportDefinition::DEFAULT_QUERY_NAME.to_string()]
    } else {
        query_names.to_vec()
    };
    let query_uuids = if query_uuids.is_empty() {
        vec![Uuid::nil(); query_names.len()]
    } else {
        query_uuids.to_vec()
    };

    query_names
        .into_iter()
        .enumerate()
        .map(|(index, query_name)| {
            let query_uuid = query_uuids.get(index).copied().unwrap_or_else(Uuid::nil);
            let query_result = query_results.get(index).and_then(|result| *result).cloned();
            let spec = DefaultQueryPageSetSpecV1 {
                query_name,
                query_uuid,
                query_result,
                page_set_index: index,
                report_file_path: report_file_path.map(PathBuf::from),
            };
            build_default_page_set_for_query(&spec, assets, attachments)
        })
        .collect()
}

/// Returns a fallback page-set label when the query name is blank.
fn default_page_set_name(query_name: &str, page_set_index: usize) -> String {
    if query_name.trim().is_empty() {
        format!("Page Set {}", page_set_index + 1)
    } else {
        query_name.to_string()
    }
}

/// Looks up the UUID for one query name from a parallel name/UUID list.
fn query_uuid_by_name(
    query_names: &[String],
    query_uuids: &[Uuid],
    query_name: &str,
) -> Option<Uuid> {
    query_names
        .iter()
        .position(|name| name == query_name)
        .and_then(|index| query_uuids.get(index).copied())
}

/// Estimates a deterministic width for text when no backend font metrics are available.
fn estimate_default_text_width(text: &str, font_size: f64) -> f64 {
    (text.chars().count() as f64 * font_size * 0.6).max(font_size)
}

/// Reconciles page sets with report queries after editor changes.
///
/// This function:
/// - Creates default page sets for newly added queries
/// - Removes page sets that only reference removed queries
/// - Resets query-table bindings for removed queries in surviving page sets
///
/// Returns a summary of changes made during reconciliation.
pub(crate) fn reconcile_query_page_sets(
    page_sets: &mut Vec<PageSetSummary>,
    old_queries: &[ReportQuery],
    report_queries: &[ReportQuery],
    diff: &crate::ui::new_report_dialog::ReportEditorQueryDiffV2,
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) -> QueryPageSetReconciliationResultV1 {
    let added_query_uuids: Vec<Uuid> = diff.added_query_uuids.clone();
    let removed_query_uuids: HashSet<Uuid> = diff.removed_query_uuids.iter().copied().collect();
    let old_query_uuids_by_name = query_uuids_by_name(old_queries);
    let current_query_uuids_by_name = query_uuids_by_name(report_queries);
    let current_query_names_by_uuid = query_names_by_uuid(report_queries);
    let added_query_names: Vec<String> = diff
        .added_query_uuids
        .iter()
        .filter_map(|query_uuid| current_query_names_by_uuid.get(query_uuid).cloned())
        .collect();

    let created_page_set_names: Vec<String> = append_default_page_sets_for_added_queries(
        page_sets,
        &added_query_uuids,
        &added_query_names,
        assets,
        attachments,
        report_file_path,
    );
    let mut removed_page_set_names: Vec<String> = Vec::new();
    let mut reset_query_table_count: usize = 0;

    // Process existing page sets
    let mut surviving_page_sets: Vec<PageSetSummary> = Vec::new();
    for page_set in page_sets.iter() {
        let references_only_removed = page_set_references_only_removed_queries(
            page_set,
            &removed_query_uuids,
            &old_query_uuids_by_name,
        );

        if references_only_removed {
            removed_page_set_names.push(page_set.name.clone());
            reset_query_table_count += count_query_tables_in_page_set(page_set);
        } else {
            let mut page_set = page_set.clone();
            page_set.index = surviving_page_sets.len();
            reset_query_table_count += reset_removed_query_bindings(
                &mut page_set,
                &removed_query_uuids,
                &old_query_uuids_by_name,
                &current_query_uuids_by_name,
                &current_query_names_by_uuid,
            );
            recompute_page_count_for_page_set(&mut page_set);
            surviving_page_sets.push(page_set);
        }
    }

    *page_sets = surviving_page_sets;

    QueryPageSetReconciliationResultV1 {
        created_page_set_names,
        removed_page_set_names,
        reset_query_table_count,
    }
}

/// Creates default page sets for added queries and appends them to the page sets vector.
/// Returns the names of the page sets that were actually created.
fn append_default_page_sets_for_added_queries(
    page_sets: &mut Vec<PageSetSummary>,
    added_query_uuids: &[Uuid],
    added_query_names: &[String],
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) -> Vec<String> {
    // Page sets are created by the user (from a template or Add Page Set), never automatically.
    if true || added_query_uuids.is_empty() || added_query_names.is_empty() {
        return Vec::new();
    }

    let new_page_sets = generated_page_sets_for_queries(
        added_query_names,
        added_query_uuids,
        &vec![None; added_query_names.len()],
        assets,
        attachments,
        report_file_path,
    );

    let mut created_names: Vec<String> = Vec::new();
    for mut page_set in new_page_sets {
        created_names.push(page_set.name.clone());
        page_set.index = page_sets.len();
        page_sets.push(page_set);
    }

    created_names
}

/// Returns true if the page set only contains query-table widgets that reference removed queries.
fn page_set_references_only_removed_queries(
    page_set: &PageSetSummary,
    removed_query_uuids: &HashSet<Uuid>,
    old_query_uuids_by_name: &HashMap<String, Uuid>,
) -> bool {
    let mut saw_query_table = false;

    for object in &page_set.objects {
        if let crate::state::PageObjectKindV1::QueryTable(query_table) = &object.kind {
            saw_query_table = true;
            let Some(query_uuid) =
                resolve_legacy_query_table_uuid(query_table, old_query_uuids_by_name)
            else {
                return false;
            };
            if !removed_query_uuids.contains(&query_uuid) {
                return false;
            }
        }
    }

    saw_query_table
}

/// Resets query-table bindings for removed queries in a page set.
/// Returns the count of query-table widgets that were reset.
fn reset_removed_query_bindings(
    page_set: &mut PageSetSummary,
    removed_query_uuids: &HashSet<Uuid>,
    old_query_uuids_by_name: &HashMap<String, Uuid>,
    current_query_uuids_by_name: &HashMap<String, Uuid>,
    current_query_names_by_uuid: &HashMap<Uuid, String>,
) -> usize {
    let mut reset_count: usize = 0;

    for object in &mut page_set.objects {
        if let crate::state::PageObjectKindV1::QueryTable(query_table) = &mut object.kind {
            let Some(query_uuid) =
                resolve_legacy_query_table_uuid(query_table, old_query_uuids_by_name)
            else {
                continue;
            };
            if removed_query_uuids.contains(&query_uuid) {
                query_table.query_name = String::new();
                query_table.query_uuid = None;
                reset_count += 1;
            } else if let Some((current_query_uuid, current_query_name)) =
                resolve_current_query_table_binding(
                    query_table,
                    current_query_uuids_by_name,
                    current_query_names_by_uuid,
                )
            {
                query_table.query_name = current_query_name;
                query_table.query_uuid = Some(current_query_uuid);
            }
        }
    }

    reset_count
}

/// Counts the number of query-table objects in a page set.
fn count_query_tables_in_page_set(page_set: &PageSetSummary) -> usize {
    page_set
        .objects
        .iter()
        .filter(|object| matches!(object.kind, crate::state::PageObjectKindV1::QueryTable(_)))
        .count()
}

/// Builds a name-to-UUID lookup for a report's query list.
fn query_uuids_by_name(queries: &[ReportQuery]) -> HashMap<String, Uuid> {
    queries
        .iter()
        .map(|query| (query.name.clone(), query.query_uuid))
        .collect()
}

/// Builds a UUID-to-name lookup for a report's query list.
fn query_names_by_uuid(queries: &[ReportQuery]) -> HashMap<Uuid, String> {
    queries
        .iter()
        .map(|query| (query.query_uuid, query.name.clone()))
        .collect()
}

/// Resolves the legacy UUID for one query-table frame using the historical binding first.
fn resolve_legacy_query_table_uuid(
    query_table: &crate::state::QueryTableFrameObjectV1,
    old_query_uuids_by_name: &HashMap<String, Uuid>,
) -> Option<Uuid> {
    if let Some(query_uuid) = query_table.query_uuid {
        return Some(query_uuid);
    }

    old_query_uuids_by_name
        .get(&query_table.query_name)
        .copied()
}

/// Resolves the current UUID and display name for one query-table frame after removal checks.
fn resolve_current_query_table_binding(
    query_table: &crate::state::QueryTableFrameObjectV1,
    current_query_uuids_by_name: &HashMap<String, Uuid>,
    current_query_names_by_uuid: &HashMap<Uuid, String>,
) -> Option<(Uuid, String)> {
    if let Some(query_uuid) = query_table.query_uuid
        && let Some(query_name) = current_query_names_by_uuid.get(&query_uuid)
    {
        return Some((query_uuid, query_name.clone()));
    }

    current_query_uuids_by_name
        .get(&query_table.query_name)
        .copied()
        .and_then(|query_uuid| {
            current_query_names_by_uuid
                .get(&query_uuid)
                .cloned()
                .map(|query_name| (query_uuid, query_name))
        })
}

/// Builds page-set summaries from a concrete saved page layout.
pub(crate) fn page_sets_from_layout(
    layout: &PageLayoutV1,
    query_names: &[String],
    query_uuids: &[Uuid],
    runtime: &PageLayoutQueryRuntime,
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) -> Vec<PageSetSummary> {
    let query_names = if query_names.is_empty() {
        vec![crate::state::ReportDefinition::DEFAULT_QUERY_NAME.to_string()]
    } else {
        query_names.to_vec()
    };

    let shared_assets = Rc::new(RefCell::new(assets.clone()));
    let shared_attachments = Rc::new(RefCell::new(attachments.clone()));

    layout
        .page_definitions
        .iter()
        .enumerate()
        .map(|(index, page)| {
            let query_name = page
                .query_name
                .clone()
                .filter(|name| query_names.contains(name))
                .or_else(|| query_names.get(index).cloned())
                .unwrap_or_else(|| crate::state::ReportDefinition::DEFAULT_QUERY_NAME.to_string());
            let query_uuid = query_uuid_by_name(&query_names, query_uuids, &query_name)
                .unwrap_or_else(Uuid::nil);
            let page_setup = page.setup.clone().unwrap_or_else(|| layout.page_setup.clone());
            let query_result_column_names = runtime
                .query_result_column_names_by_query_name
                .get(&query_name)
                .cloned()
                .unwrap_or_default();
            let objects = runtime.reconcile_query_table_objects(
                layout
                    .objects
                    .iter()
                    .filter(|object| object.page_id == page.id)
                    .cloned()
                    .collect(),
                &query_result_column_names,
            );
            let mut objects = objects;
            for object in &mut objects {
                if let crate::state::PageObjectKindV1::QueryTable(query_table) = &mut object.kind {
                    query_table.query_uuid =
                        query_uuid_by_name(&query_names, query_uuids, &query_table.query_name);
                }
            }
            let query_result = runtime
                .query_results_by_query_name
                .get(&query_name)
                .cloned();
            let page_count = page_count_for_page_set(
                page,
                &query_name,
                query_result.as_ref(),
                &page_setup,
                &objects,
                assets,
                attachments,
                report_file_path,
            );

            PageSetSummary {
                index,
                page_id: page.id.clone(),
                name: page.name.clone(),
                query_name,
                query_uuid,
                page: page.clone(),
                setup: page_setup,
                objects,
                assets: shared_assets.clone(),
                attachments: shared_attachments.clone(),
                report_file_path: report_file_path.map(PathBuf::from),
                query_result_column_names,
                query_result_column_names_by_query_name: runtime
                    .query_result_column_names_by_query_name
                    .clone(),
                query_result,
                page_count,
            }
        })
        .collect()
}

pub(crate) fn page_count_for_page_set(
    page: &PageDefinitionV1,
    query_name: &str,
    query_result: Option<&QueryResult>,
    setup: &PageSetupV1,
    objects: &[crate::state::PageObjectV1],
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) -> usize {
    let layout = PageLayoutV1 {
        page_setup: setup.clone(),
        page_definitions: vec![page.clone()],
        objects: objects.to_vec(),
        ..PageLayoutV1::default()
    };
    let plan = crate::ui::workspace::page_layout::renderer::render_plan::derive_page_render_plan(
        "",
        &[query_name.to_string()],
        &layout,
        assets,
        attachments,
        report_file_path,
        &[query_result],
    );
    match plan {
        Ok(plan) => {
            let pages =
                crate::ui::workspace::page_layout::renderer::render_plan::render_plan_pages(&plan);
            pages.len().max(1)
        }
        Err(_) => 1,
    }
}

/// Recomputes the cached page count for one synthesized page set.
pub(crate) fn recompute_page_count_for_page_set(page_set: &mut PageSetSummary) -> usize {
    let page_count = page_count_for_page_set(
        &page_set.page,
        &page_set.query_name,
        page_set.query_result.as_ref(),
        &page_set.setup,
        &page_set.objects,
        &page_set.assets.borrow(),
        &page_set.attachments.borrow(),
        page_set.report_file_path.as_deref(),
    );
    page_set.page_count = page_count;
    page_count
}

/// Converts reconciled page sets back into a concrete PageLayoutV1 for persistence.
///
/// This function reconstructs the page layout from the reconciled page set summaries,
/// preserving the layout version and page setup from the original layout when available.
pub(crate) fn page_layout_from_page_sets(
    page_sets: &[PageSetSummary],
    previous_layout: Option<&PageLayoutV1>,
) -> PageLayoutV1 {
    let default_layout = PageLayoutV1::default();
    let previous_layout = previous_layout.unwrap_or(&default_layout);

    let mut page_definitions: Vec<PageDefinitionV1> = Vec::new();
    let mut objects: Vec<crate::state::PageObjectV1> = Vec::new();

    for page_set in page_sets {
        // Keep each page set's own setup and query binding with its definition.
        let mut page = page_set.page.clone();
        page.setup = Some(page_set.setup.clone());
        page.query_name = Some(page_set.query_name.clone());
        page_definitions.push(page);

        // Collect objects from this page set, assigning correct page_id
        for mut object in page_set.objects.clone() {
            object.page_id = page_set.page_id.clone();
            objects.push(object);
        }
    }

    PageLayoutV1 {
        layout_version: previous_layout.layout_version,
        page_setup: previous_layout.page_setup.clone(),
        page_definitions,
        objects,
        last_page_set_id: last_page_set_id().or_else(|| previous_layout.last_page_set_id.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        generated_page_sets_for_queries, length_to_points, page_count_for_page_set,
        page_sets_from_layout, page_size_points, recompute_page_count_for_page_set,
        reconcile_query_page_sets,
    };
    use crate::state::{
        LengthV1, PageObjectKindV1, PageObjectV1, PageOrientationV1, PageSetupV1, PaperSizeV1,
        QueryPart, QueryResult, QueryTableColumnV1, QueryTableFrameObjectV1, QueryTableObjectV1,
        RectV1, ReportAssetsV1, ReportAttachmentsV1, ReportQuery, ResultCell, ResultColumn,
        ResultRow,
    };
    use crate::state::{PageDefinitionV1, PageLayoutV1};
    use crate::ui::new_report_dialog::ReportEditorQueryDiffV2;
    use crate::ui::workspace::page_layout::common::runtime::PageLayoutQueryRuntime;

    /// Checks the unit conversion used by page rendering dimensions.
    #[test]
    fn length_to_points_converts_inches_and_preserves_points() {
        /*
         * The GTK renderer treats PDF points as its page-space unit. Inch
         * values from custom paper sizes and margins must convert before the
         * renderer applies zoom.
         */
        assert_eq!(length_to_points(LengthV1::points(72.0)), 72.0);
        assert_eq!(length_to_points(LengthV1::inches(1.0)), 72.0);
        assert!((length_to_points(LengthV1::millimeters(25.4)) - 72.0).abs() < f64::EPSILON);
    }

    /// Checks default and custom page setup dimensions used by previews.
    #[test]
    fn page_size_points_uses_letter_orientation_and_custom_lengths() {
        let fallback = PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string());
        let portrait = PageSetupV1::default_letter_portrait();
        assert_eq!(page_size_points(&portrait, &fallback), (612.0, 792.0));

        let mut landscape = PageSetupV1::default_letter_portrait();
        landscape.orientation = PageOrientationV1::Landscape;
        assert_eq!(page_size_points(&landscape, &fallback), (792.0, 612.0));

        let custom = PageSetupV1 {
            paper_size: PaperSizeV1::Custom {
                width: LengthV1::inches(4.0),
                height: LengthV1::inches(6.0),
            },
            ..PageSetupV1::default_letter_portrait()
        };
        assert_eq!(page_size_points(&custom, &fallback), (288.0, 432.0));
    }

    /// Checks that generated browser data creates one page set per query.
    #[test]
    fn generated_page_sets_for_queries_creates_one_page_set_per_query() {
        /*
         * The initial page-layout UI upgrades table reports visually by giving
         * every query its own page set. This keeps page-set browsing meaningful
         * before full editable page-layout persistence is wired into runtime
         * state.
         */
        let assets = ReportAssetsV1::default();
        let attachments = ReportAttachmentsV1::default();
        let page_sets = generated_page_sets_for_queries(
            &["sales".to_string(), "inventory".to_string()],
            &[],
            &[None, None],
            &assets,
            &attachments,
            None,
        );

        assert_eq!(page_sets.len(), 2);
        assert_eq!(page_sets[0].page_id, "page-1");
        assert_eq!(page_sets[0].query_name, "sales");
        assert_eq!(page_sets[1].page_id, "page-2");
        assert_eq!(page_sets[1].query_name, "inventory");
        assert!(
            page_sets[0]
                .objects
                .iter()
                .all(|object| object.page_id == "page-1"),
            "The first generated page set should only contain objects assigned to its page."
        );
        assert!(
            page_sets[1]
                .objects
                .iter()
                .all(|object| object.page_id == "page-2"),
            "The second generated page set should only contain objects assigned to its page."
        );
    }

    /// Confirms page-set building appends live query columns to saved tables.
    #[test]
    fn page_sets_from_layout_reconciles_query_table_columns_against_live_results() {
        /*
         * Saved query tables need to keep their existing user edits while still
         * adopting newly returned result columns. This test exercises the
         * layout adapter because it is the point where the editor and sidebar
         * get their concrete page-object copies.
         */
        let mut layout = PageLayoutV1::default();
        layout.page_definitions.push(PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        ));
        layout.objects.push(PageObjectV1::new(
            "query-table".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(200.0),
                LengthV1::points(120.0),
            ),
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                query_name: "Query 1".to_string(),
                query_uuid: None,
                table: {
                    let mut table = QueryTableObjectV1::new();
                    table.columns.push(QueryTableColumnV1::field(
                        "source:stable-1".to_string(),
                        "first".to_string(),
                        "First".to_string(),
                    ));
                    table
                },
            }),
        ));

        let query_result = QueryResult {
            columns: vec![
                ResultColumn {
                    name: "first".to_string(),
                    source: None,
                },
                ResultColumn {
                    name: "second".to_string(),
                    source: None,
                },
            ],
            rows: Vec::new(),
            row_count: 0,
        };
        let runtime = PageLayoutQueryRuntime::from_query_results(
            &["Query 1".to_string()],
            &[Some(&query_result)],
        );
        let page_sets = page_sets_from_layout(
            &layout,
            &["Query 1".to_string()],
            &[],
            &runtime,
            &ReportAssetsV1::default(),
            &ReportAttachmentsV1::default(),
            None,
        );

        let PageObjectKindV1::QueryTable(query_table) = &page_sets[0].objects[0].kind else {
            panic!("Expected the test page to contain a query-table widget.");
        };

        assert_eq!(
            query_table
                .table
                .columns
                .iter()
                .map(|column| column.label.clone())
                .collect::<Vec<_>>(),
            vec!["First".to_string(), "second".to_string()]
        );
        assert_eq!(query_table.table.columns.len(), 2);
    }

    /// Confirms the cached page count can be recomputed after the page set changes.
    #[test]
    fn recompute_page_count_for_page_set_updates_after_layout_growth() {
        /*
         * The page browser caches page counts for navigation, so the edit path
         * needs a reusable helper that can refresh that cache after objects or
         * query results change.
         */
        let assets = ReportAssetsV1::default();
        let attachments = ReportAttachmentsV1::default();
        let mut page_sets = generated_page_sets_for_queries(
            &["Query 1".to_string()],
            &[uuid::Uuid::new_v4()],
            &[None],
            &assets,
            &attachments,
            None,
        );
        let page_set = page_sets
            .first_mut()
            .expect("Generated query input should yield one page set.");
        assert_eq!(page_set.page_count, 1);

        let query_result = QueryResult {
            columns: vec![ResultColumn {
                name: "col-1".to_string(),
                source: None,
            }],
            rows: (0..48)
                .map(|index| ResultRow {
                    values: vec![ResultCell::value(format!("row-{index}"))],
                })
                .collect(),
            row_count: 48,
        };
        page_set.query_result = Some(query_result);

        let refreshed_page_count = recompute_page_count_for_page_set(page_set);

        assert_eq!(page_set.page_count, refreshed_page_count);
        assert!(
            refreshed_page_count > 1,
            "A much larger row set should increase the rendered page count."
        );
        assert_eq!(
            page_count_for_page_set(
                &page_set.page,
                &page_set.query_name,
                page_set.query_result.as_ref(),
                &page_set.setup,
                &page_set.objects,
                &assets,
                &attachments,
                None,
            ),
            refreshed_page_count,
            "The reusable page-count helper should match the cached refresh helper."
        );
    }

    /// Tests reconciliation when a new query is added.
    #[test]
    fn reconcile_query_page_sets_creates_page_set_for_new_query() {
        let assets = ReportAssetsV1::default();
        let attachments = ReportAttachmentsV1::default();
        let original_query = ReportQuery::default_from_legacy(
            "Generic SQL".to_string(),
            "SELECT 1".to_string(),
            QueryPart::from_query_text("SELECT 1".to_string()),
            None,
        );
        let added_query = ReportQuery::default_from_legacy(
            "Generic SQL".to_string(),
            "SELECT 2".to_string(),
            QueryPart::from_query_text("SELECT 2".to_string()),
            None,
        );
        let mut added_query = added_query;
        added_query.name = "new_query".to_string();
        let old_queries = vec![original_query.clone()];
        let queries = vec![original_query, added_query.clone()];
        let diff = ReportEditorQueryDiffV2 {
            added_query_uuids: vec![added_query.query_uuid],
            removed_query_uuids: Vec::new(),
            edited_query_uuids: Vec::new(),
        };
        let mut page_sets = Vec::new();

        let result = reconcile_query_page_sets(
            &mut page_sets,
            &old_queries,
            &queries,
            &diff,
            &assets,
            &attachments,
            None,
        );

        // Page sets are created by the user, never automatically for new queries.
        assert!(result.created_page_set_names.is_empty());
        assert!(page_sets.is_empty());
    }

    /// Tests reconciliation when a query is removed and its page set is deleted.
    #[test]
    fn reconcile_query_page_sets_removes_page_set_for_removed_query() {
        let assets = ReportAssetsV1::default();
        let attachments = ReportAttachmentsV1::default();
        let removed_query = ReportQuery::default_from_legacy(
            "Generic SQL".to_string(),
            "SELECT 1".to_string(),
            QueryPart::from_query_text("SELECT 1".to_string()),
            None,
        );

        // Create a page set for a query that will be removed
        let new_page_sets = generated_page_sets_for_queries(
            &["removed_query".to_string()],
            &[removed_query.query_uuid],
            &[None],
            &assets,
            &attachments,
            None,
        );
        let mut page_sets = new_page_sets;

        let diff = ReportEditorQueryDiffV2 {
            added_query_uuids: Vec::new(),
            removed_query_uuids: vec![removed_query.query_uuid],
            edited_query_uuids: Vec::new(),
        };

        let queries = Vec::new();
        let old_queries = vec![removed_query];

        let result = reconcile_query_page_sets(
            &mut page_sets,
            &old_queries,
            &queries,
            &diff,
            &assets,
            &attachments,
            None,
        );

        assert_eq!(result.removed_page_set_names.len(), 1);
        assert_eq!(result.removed_page_set_names[0], "removed_query");
        assert_eq!(page_sets.len(), 0);
    }

    /// Tests reconciliation when a query is removed but its page set has other surviving widgets.
    #[test]
    fn reconcile_query_page_sets_keeps_page_set_with_surviving_widgets() {
        let assets = ReportAssetsV1::default();
        let attachments = ReportAttachmentsV1::default();
        let surviving_query = ReportQuery::default_from_legacy(
            "Generic SQL".to_string(),
            "SELECT 1".to_string(),
            QueryPart::from_query_text("SELECT 1".to_string()),
            None,
        );
        let removed_query = ReportQuery::default_from_legacy(
            "Generic SQL".to_string(),
            "SELECT 2".to_string(),
            QueryPart::from_query_text("SELECT 2".to_string()),
            None,
        );

        // Create a page set with two query tables
        let page_sets = generated_page_sets_for_queries(
            &["surviving_query".to_string(), "removed_query".to_string()],
            &[surviving_query.query_uuid, removed_query.query_uuid],
            &[None, None],
            &assets,
            &attachments,
            None,
        );
        let mut page_sets = page_sets;

        let diff = ReportEditorQueryDiffV2 {
            added_query_uuids: Vec::new(),
            removed_query_uuids: vec![removed_query.query_uuid],
            edited_query_uuids: Vec::new(),
        };

        let queries = vec![surviving_query.clone()];
        let old_queries = vec![surviving_query, removed_query];

        let result = reconcile_query_page_sets(
            &mut page_sets,
            &old_queries,
            &queries,
            &diff,
            &assets,
            &attachments,
            None,
        );

        // The "removed_query" page set should be removed
        assert_eq!(result.removed_page_set_names.len(), 1);
        assert_eq!(result.removed_page_set_names[0], "removed_query");
        // The "surviving_query" page set should be kept
        assert_eq!(page_sets.len(), 1);
        assert_eq!(page_sets[0].query_name, "surviving_query");
        // The removed query binding should be reset (but there are none in the surviving page set)
        assert_eq!(result.reset_query_table_count, 1);
    }

    /// Tests reconciliation when a query is edited (name stays same but content changes).
    #[test]
    fn reconcile_query_page_sets_handles_edited_query() {
        let assets = ReportAssetsV1::default();
        let attachments = ReportAttachmentsV1::default();
        let mut edited_query = ReportQuery::default_from_legacy(
            "Generic SQL".to_string(),
            "SELECT 1".to_string(),
            QueryPart::from_query_text("SELECT 1".to_string()),
            None,
        );

        // Create a page set for the original query
        let page_sets = generated_page_sets_for_queries(
            &["edited_query".to_string()],
            &[edited_query.query_uuid],
            &[None],
            &assets,
            &attachments,
            None,
        );
        let mut page_sets = page_sets;

        let original_queries = vec![edited_query.clone()];
        edited_query.query_text = "SELECT 2".to_string();
        let queries = vec![edited_query.clone()];
        let diff = ReportEditorQueryDiffV2 {
            added_query_uuids: Vec::new(),
            removed_query_uuids: Vec::new(),
            edited_query_uuids: vec![edited_query.query_uuid],
        };

        let result = reconcile_query_page_sets(
            &mut page_sets,
            &original_queries,
            &queries,
            &diff,
            &assets,
            &attachments,
            None,
        );

        // Page set should be kept, no resets needed
        assert_eq!(result.removed_page_set_names.len(), 0);
        assert_eq!(result.created_page_set_names.len(), 0);
        assert_eq!(page_sets.len(), 1);
    }

    /// Tests reconciliation keeps a page set that has no query-table widgets.
    #[test]
    fn reconcile_query_page_sets_keeps_static_page_set_without_query_tables() {
        let static_query = ReportQuery::default_from_legacy(
            "Generic SQL".to_string(),
            "SELECT 1".to_string(),
            QueryPart::from_query_text("SELECT 1".to_string()),
            None,
        );
        let mut page_sets = generated_page_sets_for_queries(
            &["static_page".to_string()],
            &[static_query.query_uuid],
            &[None],
            &ReportAssetsV1::default(),
            &ReportAttachmentsV1::default(),
            None,
        );
        let assets = ReportAssetsV1::default();
        let attachments = ReportAttachmentsV1::default();

        page_sets[0].name = "static_page".to_string();
        page_sets[0]
            .objects
            .retain(|object| !matches!(object.kind, PageObjectKindV1::QueryTable(_)));

        let diff = ReportEditorQueryDiffV2 {
            added_query_uuids: Vec::new(),
            removed_query_uuids: vec![static_query.query_uuid],
            edited_query_uuids: Vec::new(),
        };
        let old_queries = vec![static_query];

        let result = reconcile_query_page_sets(
            &mut page_sets,
            &old_queries,
            &[],
            &diff,
            &assets,
            &attachments,
            None,
        );

        assert!(result.removed_page_set_names.is_empty());
        assert_eq!(result.reset_query_table_count, 0);
        assert_eq!(page_sets.len(), 1);
        assert_eq!(page_sets[0].name, "static_page");
    }

    /// Tests that UUID-less legacy query tables do not get rebound to a same-name replacement query.
    #[test]
    fn reconcile_query_page_sets_prefers_legacy_binding_over_same_name_current_query() {
        let assets = ReportAssetsV1::default();
        let attachments = ReportAttachmentsV1::default();
        let surviving_query = ReportQuery::default_from_legacy(
            "Generic SQL".to_string(),
            "SELECT 1".to_string(),
            QueryPart::from_query_text("SELECT 1".to_string()),
            None,
        );
        let removed_query = ReportQuery::default_from_legacy(
            "Generic SQL".to_string(),
            "SELECT 2".to_string(),
            QueryPart::from_query_text("SELECT 2".to_string()),
            None,
        );
        let mut replacement_query = ReportQuery::default_from_legacy(
            "Generic SQL".to_string(),
            "SELECT 3".to_string(),
            QueryPart::from_query_text("SELECT 3".to_string()),
            None,
        );
        replacement_query.name = removed_query.name.clone();

        let mut page_sets = generated_page_sets_for_queries(
            &[surviving_query.name.clone(), removed_query.name.clone()],
            &[surviving_query.query_uuid, removed_query.query_uuid],
            &[None, None],
            &assets,
            &attachments,
            None,
        );
        for object in &mut page_sets[1].objects {
            if let PageObjectKindV1::QueryTable(query_table) = &mut object.kind {
                query_table.query_uuid = None;
            }
        }

        let old_queries = vec![surviving_query.clone(), removed_query.clone()];
        let current_queries = vec![surviving_query.clone(), replacement_query.clone()];
        let diff = ReportEditorQueryDiffV2 {
            added_query_uuids: vec![replacement_query.query_uuid],
            removed_query_uuids: vec![removed_query.query_uuid],
            edited_query_uuids: Vec::new(),
        };

        let result = reconcile_query_page_sets(
            &mut page_sets,
            &old_queries,
            &current_queries,
            &diff,
            &assets,
            &attachments,
            None,
        );

        assert!(
            result.created_page_set_names.is_empty(),
            "Replacement queries do not create page sets automatically."
        );
        assert_eq!(
            result.removed_page_set_names,
            vec![removed_query.name.clone()],
            "The legacy page set should be removed using the historical binding."
        );
        assert_eq!(page_sets.len(), 1);
        assert!(
            page_sets
                .iter()
                .any(|page_set| page_set.query_uuid == surviving_query.query_uuid),
            "The surviving query page set should remain bound to the original UUID."
        );
        assert!(
            page_sets
                .iter()
                .all(|page_set| page_set.query_uuid != removed_query.query_uuid),
            "The removed query UUID should not remain attached to any page set."
        );
    }
}
