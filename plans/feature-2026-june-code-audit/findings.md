# Code Audit Findings - 2026-06-29 14:42:49

## cargo clippy Output

warning: Gtk.ComboBox is deprecated
at <stdin> line 23 column 9:
  23 |        ComboBox driver_selector {
     |        ^
hint: Use [class@Gtk.DropDown] instead

warning: Gtk.ComboBox is deprecated
at <stdin> line 35 column 17:
  35 |                ComboBox driver_selector {
     |                ^
hint: Use [class@Gtk.DropDown] instead

warning: unused imports: `RecoveryConfigV1` and `calculate_v1_file_layout`
 --> src/akh_wrapper/read.rs:3:52
  |
3 |     AKH_V1_HEADER_RECOVERY_BLOCK_SIZE, ReadStatus, RecoveryConfigV1, WrappedReadResult,
  |                                                    ^^^^^^^^^^^^^^^^
4 |     WrapperError, blake3_hash, calculate_v1_file_layout, decode_checksum_table, decode_footer_v1,
  |                                ^^^^^^^^^^^^^^^^^^^^^^^^
  |
  = note: `#[warn(unused_imports)]` (part of `#[warn(unused)]`) on by default

warning: unused imports: `PageLayoutV1` and `QueryPageSetReconciliationResultV1`
  --> src/app.rs:49:38
   |
49 |     ExecutionState, OpenReportState, PageLayoutV1, QueryPageSetReconciliationResultV1, QueryPart,
   |                                      ^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `ReportAttachmentsV1`
 --> src/prompt_validation/report.rs:3:31
  |
3 | use crate::state::{QueryPart, ReportAttachmentsV1, ReportDefinition};
  |                               ^^^^^^^^^^^^^^^^^^^

warning: unused import: `ReportAttachmentsV1`
 --> src/query_execution/parameters.rs:3:47
  |
3 | use crate::state::{PromptDataType, QueryPart, ReportAttachmentsV1, ReportDefinition, ReportQuery};
  |                                               ^^^^^^^^^^^^^^^^^^^

warning: unused imports: `QueryExecutionBatchLabelV1`, `QueryExecutionConnectionGroupV1`, and `group_queries_by_connection`
  --> src/query_execution/mod.rs:11:52
   |
11 |     DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION, QueryExecutionBatchLabelV1,
   |                                                    ^^^^^^^^^^^^^^^^^^^^^^^^^^
12 |     QueryExecutionBatchViewModelV1, QueryExecutionConnectionGroupV1,
   |                                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
13 |     QueryExecutionConnectionSectionV1, QueryExecutionConnectionStatusV1, QueryExecutionQueryRowV1,
14 |     QueryExecutionQueryStatusV1, group_queries_by_connection, truncate_connection_and_query_label,
   |                                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `ConnectionBatchGateStateV1`, `ConnectionQueryBatchQueueV1`, and `ConnectionQueryWorkItemV1`
  --> src/query_execution/mod.rs:17:5
   |
17 |     ConnectionBatchGateStateV1, ConnectionManager, ConnectionQueryBatchQueueV1,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^
18 |     ConnectionQueryWorkItemV1,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `ReportAttachmentsV1`
 --> src/state/open_report_state.rs:8:5
  |
8 |     ReportAttachmentsV1, ReportDefinition, ReportEdit, ReportPreview, ReportSelection,
  |     ^^^^^^^^^^^^^^^^^^^

warning: unused imports: `QueryColumnMatchV1`, `match_query_column`, `refresh_query_table_columns`, `saved_query_table_column_from_current`, and `stable_query_column_key`
  --> src/state/mod.rs:33:46
   |
33 |     ColumnValueTypeV1, CurrentQueryColumnV1, QueryColumnMatchV1, match_query_column,
   |                                              ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^
34 |     reconcile_query_table_columns, refresh_query_table_columns,
   |                                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^
35 |     saved_query_table_column_from_current, stable_query_column_key,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `build_connection_editor_validation_updater as build_odbc_connection_editor_validation_updater` and `rebuild_dynamic_fields as rebuild_odbc_dynamic_fields`
  --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:16:5
   |
16 |     build_connection_editor_validation_updater as build_odbc_connection_editor_validation_updater,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
17 |     editor_profile_from_controls as build_odbc_editor_profile_from_controls,
18 |     rebuild_dynamic_fields as rebuild_odbc_dynamic_fields,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `prelude::*`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:11:50
   |
11 | use relm4::gtk::{self, TemplateChild, gdk, glib, prelude::*, subclass::prelude::*};
   |                                                  ^^^^^^^^^^

warning: unused import: `std::cell::RefCell`
 --> src/ui/blueprint/manage_connections/schema_editor/mod.rs:8:5
  |
8 | use std::cell::RefCell;
  |     ^^^^^^^^^^^^^^^^^^

warning: unused import: `std::rc::Rc`
 --> src/ui/blueprint/manage_connections/schema_editor/mod.rs:9:5
  |
9 | use std::rc::Rc;
  |     ^^^^^^^^^^^

warning: unused imports: `add_user_schema`, `delete_schema_entry`, and `set_schema_entry_enabled`
  --> src/ui/blueprint/manage_connections/schema_editor/mod.rs:14:39
   |
14 |     SchemaListState, SchemaUiContext, add_user_schema, delete_schema_entry, rebuild_schema_list,
   |                                       ^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^
15 |     refresh_found_schemas, refresh_parent_panes, set_all_schema_entries_enabled,
16 |     set_schema_entry_enabled, should_auto_fetch_schemas, show_add_schema_dialog,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `time_format_uses_12_hour`
  --> src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs:20:70
   |
20 |     SelectedTime, current_time, format_time, parse_time_with_format, time_format_uses_12_hour,
   |                                                                      ^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `relm4::gtk::prelude::*`
 --> src/ui/blueprint_pipeline.rs:7:5
  |
7 | use relm4::gtk::prelude::*;
  |     ^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `odbc_api::Environment`
 --> src/ui/manage_connections.rs:5:5
  |
5 | use odbc_api::Environment;
  |     ^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `relm4::gtk::glib::types::StaticType`
 --> src/ui/manage_connections.rs:9:5
  |
9 | use relm4::gtk::glib::types::StaticType;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `DialogFieldWidget as OdbcDialogFieldWidget`, `build_connection_editor_validation_updater as build_odbc_connection_editor_validation_updater`, `build_driver_selector as build_odbc_driver_selector`, `populate_driver_selector as populate_odbc_driver_selector`, `rebuild_dynamic_fields as rebuild_odbc_dynamic_fields`, `selected_driver_name as selected_odbc_driver_name`, and `set_driver_selector_to_name as set_odbc_driver_selector_to_name`
  --> src/ui/manage_connections.rs:25:5
   |
25 |     DialogFieldWidget as OdbcDialogFieldWidget,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
26 |     build_connection_editor_validation_updater as build_odbc_connection_editor_validation_updater,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
27 |     build_driver_selector as build_odbc_driver_selector,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
28 |     editor_profile_from_controls as build_odbc_editor_profile_from_controls,
29 |     populate_driver_selector as populate_odbc_driver_selector,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
30 |     rebuild_dynamic_fields as rebuild_odbc_dynamic_fields,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
31 |     selected_driver_name as selected_odbc_driver_name,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
32 |     set_driver_selector_to_name as set_odbc_driver_selector_to_name,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `ERROR_DIALOG_STYLE_CLASS` and `install_error_dialog_css`
  --> src/ui/new_report_dialog.rs:25:17
   |
25 | use crate::ui::{ERROR_DIALOG_STYLE_CLASS, install_error_dialog_css};
   |                 ^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `PageOrientationV1`
 --> src/ui/workspace/page_layout/common/layout_adapter.rs:7:37
  |
7 |     PageDefinitionV1, PageLayoutV1, PageOrientationV1, PageSetupV1,
  |                                     ^^^^^^^^^^^^^^^^^

warning: unused import: `DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1`
 --> src/ui/workspace/page_layout/common/query_table.rs:3:5
  |
3 |     DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1, QueryTableTypographyV1,
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `relm4::gtk`
 --> src/ui/workspace/page_layout/common/text_layout.rs:3:5
  |
3 | use relm4::gtk;
  |     ^^^^^^^^^^

warning: unused import: `crate::state::TextRunV1`
  --> src/ui/workspace/page_layout/editor/canvas.rs:12:5
   |
12 | use crate::state::TextRunV1;
   |     ^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `TextAlignmentV1`, `TextOverflowModeV1`, `TextStyleV1`, and `WatermarkPresetV1`
  --> src/ui/workspace/page_layout/editor/canvas.rs:15:60
   |
15 |     PageSetupV1, QueryResult, RectV1, ReportAttachmentsV1, TextAlignmentV1, TextFrameObjectV1,
   |                                                            ^^^^^^^^^^^^^^^
16 |     TextOverflowModeV1, TextRenderContextV1, TextStyleV1, WatermarkObjectV1, WatermarkPresetV1,
   |     ^^^^^^^^^^^^^^^^^^                       ^^^^^^^^^^^                     ^^^^^^^^^^^^^^^^^

warning: redundant field names in struct initialization
   --> src/ui/workspace/page_layout/editor/canvas.rs:269:9
    |
269 |         text: text,
    |         ^^^^^^^^^^ help: replace it with: `text`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#redundant_field_names
    = note: `#[warn(clippy::redundant_field_names)]` on by default

warning: redundant field names in struct initialization
   --> src/ui/workspace/page_layout/editor/canvas.rs:348:9
    |
348 |         text: text,
    |         ^^^^^^^^^^ help: replace it with: `text`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#redundant_field_names

warning: redundant field names in struct initialization
   --> src/ui/workspace/page_layout/editor/canvas.rs:421:9
    |
421 |         text: text,
    |         ^^^^^^^^^^ help: replace it with: `text`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#redundant_field_names

warning: redundant field names in struct initialization
   --> src/ui/workspace/page_layout/editor/canvas.rs:865:9
    |
865 |         text: text,
    |         ^^^^^^^^^^ help: replace it with: `text`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#redundant_field_names

warning: unused imports: `QueryTableFrameObjectV1` and `TextFrameObjectV1`
  --> src/ui/workspace/page_layout/editor/inspector.rs:9:63
   |
 9 |     EditHistory, PageFrameV1, PageObjectKindV1, PageObjectV1, QueryTableFrameObjectV1,
   |                                                               ^^^^^^^^^^^^^^^^^^^^^^^
10 |     ReportAssetsV1, ReportAttachmentsV1, TextFrameObjectV1,
   |                                          ^^^^^^^^^^^^^^^^^

warning: unused import: `std::rc::Rc`
 --> src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs:1:5
  |
1 | use std::rc::Rc;
  |     ^^^^^^^^^^^

warning: unused import: `LengthUnitV1`
 --> src/ui/workspace/page_layout/editor/page_sets/details.rs:8:5
  |
8 |     LengthUnitV1, LengthV1, PageDefinitionV1, PageOrientationV1, PageSetupV1, PageUnitSystemV1,
  |     ^^^^^^^^^^^^

warning: unused imports: `build` and `install_edit_handler`
 --> src/ui/workspace/page_layout/editor/page_sets/mod.rs:8:47
  |
8 | pub(crate) use browser::{append_new_page_set, build, install_edit_handler};
  |                                               ^^^^^  ^^^^^^^^^^^^^^^^^^^^

warning: unused import: `details::PageSetDetailsPanel`
 --> src/ui/workspace/page_layout/editor/page_sets/mod.rs:9:16
  |
9 | pub(crate) use details::PageSetDetailsPanel;
  |                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `QueryTableObjectV1`
 --> src/ui/workspace/page_layout/editor/widget_tree.rs:9:78
  |
9 |     PageObjectKindV1, PageObjectV1, QueryColumnSourceV1, QueryTableColumnV1, QueryTableObjectV1,
  |                                                                              ^^^^^^^^^^^^^^^^^^

warning: unused imports: `decoded_image_to_cairo_surface`, `fit_image_to_frame`, and `resolve_image_source`
  --> src/ui/workspace/page_layout/editor/mod.rs:22:5
   |
22 |     decoded_image_to_cairo_surface, fit_image_to_frame, resolve_image_source,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^

warning: unused import: `crate::state::FrameOriginV1`
  --> src/ui/workspace/page_layout/editor/mod.rs:24:5
   |
24 | use crate::state::FrameOriginV1;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `LengthUnitV1`, `PageUnitSystemV1`, `TextAlignmentV1`, `TextOverflowModeV1`, `TextRenderContextV1`, `TextRunV1`, `TextStyleV1`, and `WatermarkPresetV1`
  --> src/ui/workspace/page_layout/editor/mod.rs:27:20
   |
27 |     ImageSourceV1, LengthUnitV1, LengthV1, LineObjectV1, PageFrameV1, PageLayoutEdit,
   |                    ^^^^^^^^^^^^
28 |     PageObjectKindV1, PageObjectV1, PageSetupV1, PageUnitSystemV1, QueryResult,
   |                                                  ^^^^^^^^^^^^^^^^
29 |     QueryTableFrameObjectV1, QueryTableObjectV1, RectV1, ReportAssetsV1, ReportAttachmentsV1,
30 |     StrokeV1, TextAlignmentV1, TextFrameObjectV1, TextOverflowModeV1, TextRenderContextV1,
   |               ^^^^^^^^^^^^^^^                     ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^
31 |     TextRunV1, TextStyleV1, WatermarkObjectV1, WatermarkPresetV1,
   |     ^^^^^^^^^  ^^^^^^^^^^^                     ^^^^^^^^^^^^^^^^^

warning: unused imports: `hex_from_rgba`, `parse_hex_color`, and `rgba_from_hex`
  --> src/ui/workspace/page_layout/editor/mod.rs:35:5
   |
35 |     hex_from_rgba, parse_hex_color, rgba_from_hex,
   |     ^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^

warning: unused imports: `draw_page` and `ordered_page_objects_for_draw`
  --> src/ui/workspace/page_layout/editor/mod.rs:41:23
   |
41 |     draw_editor_view, draw_page, ordered_page_objects_for_draw,
   |                       ^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `PointRect`, `cursor_names_for_drag_mode`, `drag_snap_point_for_rect`, `handle_size_points`, `hit_test_objects`, `nearby_object_edges`, `page_height_points`, `page_width_points`, `rect_contains_point`, `rect_from_points`, `rect_to_points`, `resize_handle_centers`, `resized_rect`, `select_object_at`, `selected_object_drag_mode`, `selected_object_interaction`, `selected_resize_handle`, `set_cursor_from_names`, `set_pan_cursor`, `snap_drag_rect`, `snap_margin_axis`, `snap_moving_rect`, `snap_position_to_object_edges`, `snap_resizing_rect`, `snap_value_to_step`, `transformed_drag_rect`, `update_object_frame_from_drag`, and `update_object_frame_from_inspector`
  --> src/ui/workspace/page_layout/editor/mod.rs:48:5
   |
48 |     PointRect, clear_box_children, cursor_names_for_drag_mode, drag_snap_point_for_rect,
   |     ^^^^^^^^^                      ^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^
49 |     handle_size_points, hit_test_objects, nearby_object_edges, page_height_points,
   |     ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^
50 |     page_width_points, rect_contains_point, rect_from_points, rect_to_points,
   |     ^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^
51 |     resize_handle_centers, resized_rect, select_object_at, selected_object_drag_mode,
   |     ^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^
52 |     selected_object_interaction, selected_resize_handle, set_cursor_from_names, set_pan_cursor,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^
53 |     snap_drag_rect, snap_margin_axis, snap_moving_rect, snap_position_to_object_edges,
   |     ^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
54 |     snap_resizing_rect, snap_value_to_step, transformed_drag_rect, update_object_frame_from_drag,
   |     ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
55 |     update_object_frame_from_inspector,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `SelectionPropertyStateV1`
  --> src/ui/workspace/page_layout/editor/mod.rs:58:5
   |
58 |     SelectionPropertyStateV1, SelectionStateV1, SelectionTargetV1,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `build_image_frame_inspector`
  --> src/ui/workspace/page_layout/editor/mod.rs:62:5
   |
62 |     build_image_frame_inspector, set_image_frame_snapshot,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `crate::ui::workspace::page_layout::editor::widgets::query_table::page_continuation_count`
  --> src/ui/workspace/page_layout/editor/mod.rs:65:5
   |
65 | use crate::ui::workspace::page_layout::editor::widgets::query_table::page_continuation_count;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `crate::ui::workspace::page_layout::editor::widgets::query_table::selection::build_query_table_inspector_for_selection`
  --> src/ui/workspace/page_layout/editor/mod.rs:66:5
   |
66 | use crate::ui::workspace::page_layout::editor::widgets::query_table::selection::build_query_table_inspector_for_selection;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `std::collections::HashMap`
 --> src/ui/workspace/page_layout/renderer/page_renderer.rs:3:5
  |
3 | use std::collections::HashMap;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `ImageFrameObjectV1`, `LengthV1`, `PageSetupV1`, `RectV1`, and `TextFrameObjectV1`
 --> src/ui/workspace/page_layout/renderer/page_renderer.rs:5:20
  |
5 | use crate::state::{ImageFrameObjectV1, LengthV1, PageSetupV1, RectV1, TextFrameObjectV1};
  |                    ^^^^^^^^^^^^^^^^^^  ^^^^^^^^  ^^^^^^^^^^^  ^^^^^^  ^^^^^^^^^^^^^^^^^

warning: unused import: `page_render_results_for_plan`
 --> src/ui/workspace/page_layout/renderer/page_renderer.rs:8:48
  |
8 | use super::render_result::{PageRenderResultV1, page_render_results_for_plan};
  |                                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `render_page_widget`
  --> src/ui/workspace/page_layout/renderer/page_renderer.rs:11:54
   |
11 |     PageRenderError, PageRenderableWidgetRegistryV1, render_page_widget,
   |                                                      ^^^^^^^^^^^^^^^^^^

warning: unused import: `PageRenderDrawOperationV1`
  --> src/ui/workspace/page_layout/renderer/page_renderer.rs:15:5
   |
15 |     PageRenderDrawOperationV1, PageRenderDrawSinkRecordingV1, PageRenderDrawSinkV1,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `super::widget_slice_context::PageRenderWidgetSliceContextV1`
  --> src/ui/workspace/page_layout/renderer/page_renderer.rs:17:5
   |
17 | use super::widget_slice_context::PageRenderWidgetSliceContextV1;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `PageRenderWidgetKindV1`
  --> src/ui/workspace/page_layout/renderer/page_renderer.rs:19:41
   |
19 |     PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1, PageRenderWidgetV1,
   |                                         ^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `ReportAssetsV1`
 --> src/ui/workspace/page_layout/renderer/pdf.rs:7:31
  |
7 |     PaperSizeV1, QueryResult, ReportAssetsV1, TextFrameObjectV1, TextRenderContextV1, TextStyleV1,
  |                               ^^^^^^^^^^^^^^

warning: unused import: `relm4::gtk`
  --> src/ui/workspace/page_layout/renderer/pdf.rs:23:5
   |
23 | use relm4::gtk;
   |     ^^^^^^^^^^

warning: unused imports: `TextAlignmentV1` and `TextOverflowModeV1`
  --> src/ui/workspace/page_layout/renderer/preview.rs:9:77
   |
 9 |     PageObjectV1, QueryResult, RectV1, ReportAssetsV1, ReportAttachmentsV1, TextAlignmentV1,
   |                                                                             ^^^^^^^^^^^^^^^
10 |     TextFrameObjectV1, TextOverflowModeV1, TextRenderContextV1, TextStyleV1, WatermarkObjectV1,
   |                        ^^^^^^^^^^^^^^^^^^

warning: unused import: `crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1`
   --> src/ui/workspace/page_layout/renderer/render_plan.rs:334:9
    |
334 |     use crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1;
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `PaperSizeV1`
 --> src/ui/workspace/page_layout/renderer/render_result.rs:3:33
  |
3 | use crate::state::{PageSetupV1, PaperSizeV1, RectV1};
  |                                 ^^^^^^^^^^^

warning: unused import: `super::page_renderer::render_page_layout_target`
 --> src/ui/workspace/page_layout/renderer/tests.rs:3:5
  |
3 | use super::page_renderer::render_page_layout_target;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `super::pdf::render_page_result_to_pdf_bytes`
 --> src/ui/workspace/page_layout/renderer/tests.rs:4:5
  |
4 | use super::pdf::render_page_result_to_pdf_bytes;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `render_page_result_to_preview_cairo` and `render_page_result_to_preview_widget`
 --> src/ui/workspace/page_layout/renderer/tests.rs:5:22
  |
5 | use super::preview::{render_page_result_to_preview_cairo, render_page_result_to_preview_widget};
  |                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `PageRenderResultV1` and `page_render_results_for_plan`
 --> src/ui/workspace/page_layout/renderer/tests.rs:7:28
  |
7 | use super::render_result::{PageRenderResultV1, page_render_results_for_plan};
  |                            ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `PageRenderTargetV1`, `page_render_page_for_target`, and `validate_page_render_target`
 --> src/ui/workspace/page_layout/renderer/tests.rs:9:5
  |
9 |     PageRenderTargetV1, page_render_page_for_target, validate_page_render_target,
  |     ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `super::widget_dispatch::PageRenderableWidgetRegistryV1`
  --> src/ui/workspace/page_layout/renderer/tests.rs:11:5
   |
11 | use super::widget_dispatch::PageRenderableWidgetRegistryV1;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `PageRenderDrawOperationV1` and `PageRenderDrawSinkRecordingV1`
  --> src/ui/workspace/page_layout/renderer/tests.rs:13:5
   |
13 |     PageRenderDrawOperationV1, PageRenderDrawSinkRecordingV1, PageRenderDrawSinkV1,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `super::widget_slice_context::PageRenderWidgetSliceContextV1`
  --> src/ui/workspace/page_layout/renderer/tests.rs:16:5
   |
16 | use super::widget_slice_context::PageRenderWidgetSliceContextV1;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `ImageFrameObjectV1` and `PageSetupV1`
  --> src/ui/workspace/page_layout/renderer/tests.rs:17:20
   |
17 | use crate::state::{ImageFrameObjectV1, LengthV1, PageSetupV1, RectV1};
   |                    ^^^^^^^^^^^^^^^^^^            ^^^^^^^^^^^

warning: unused imports: `PageRenderPageV1`, `PageRenderPlanV1`, `PageRenderWidgetKindV1`, and `PageRenderWidgetV1`
  --> src/ui/workspace/page_layout/renderer/tests.rs:19:5
   |
19 |     PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1, PageRenderWidgetV1,
   |     ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^

warning: unused import: `relm4::gtk`
  --> src/ui/workspace/page_layout/renderer/tests.rs:21:5
   |
21 | use relm4::gtk;
   |     ^^^^^^^^^^

warning: unused imports: `derive_page_render_plan` and `render_plan_pages`
  --> src/ui/workspace/page_layout/renderer/viewer.rs:12:5
   |
12 |     derive_page_render_plan, render_plan_pages,
   |     ^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^

warning: unused imports: `PreviewNavigationDirectionV1` and `move_focus_by_direction`
  --> src/ui/workspace/page_layout/renderer/viewer.rs:19:5
   |
19 |     PreviewNavigationDirectionV1, build_rendered_page_order, install_preview_key_controller,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
20 |     move_focus_by_direction,
   |     ^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `std::cell::RefCell`
 --> src/ui/workspace/page_layout/renderer/viewer_zoom.rs:1:5
  |
1 | use std::cell::RefCell;
  |     ^^^^^^^^^^^^^^^^^^

warning: unused import: `std::rc::Rc`
 --> src/ui/workspace/page_layout/renderer/viewer_zoom.rs:2:5
  |
2 | use std::rc::Rc;
  |     ^^^^^^^^^^^

warning: unused imports: `PageLayoutV1` and `QueryResult`
 --> src/ui/workspace/page_layout/renderer/viewer_zoom.rs:7:20
  |
7 | use crate::state::{PageLayoutV1, QueryResult};
  |                    ^^^^^^^^^^^^  ^^^^^^^^^^^

warning: unused imports: `derive_page_render_plan` and `render_plan_pages`
  --> src/ui/workspace/page_layout/renderer/viewer_zoom.rs:10:5
   |
10 |     derive_page_render_plan, render_plan_pages,
   |     ^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^

warning: unused import: `std::collections::VecDeque`
 --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:3:5
  |
3 | use std::collections::VecDeque;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `super::render_target::PageRenderTargetV1`
 --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:8:5
  |
8 | use super::render_target::PageRenderTargetV1;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `renderer::render_plan::derive_page_render_plan`
  --> src/ui/workspace/page_layout/mod.rs:88:16
   |
88 | pub(crate) use renderer::render_plan::derive_page_render_plan;
   |                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `PageRenderPageRoleV1`, `PageRenderPageV1`, `PageRenderPlanV1`, `PageRenderWidgetKindV1`, and `PageRenderWidgetV1`
  --> src/ui/workspace/page_layout/mod.rs:90:5
   |
90 |     PageRenderPageRoleV1, PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1,
   |     ^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^
91 |     PageRenderWidgetV1,
   |     ^^^^^^^^^^^^^^^^^^

warning: unused imports: `ReportEditorQueryDiffV1` and `compute_report_editor_query_diff`
  --> src/ui/mod.rs:32:62
   |
32 |     EditReportDraft, NewReportDraft, ReportDialogInitialTab, ReportEditorQueryDiffV1,
   |                                                              ^^^^^^^^^^^^^^^^^^^^^^^
33 |     ReportEditorQueryDiffV2, SqlCompletionMetadataProvider, compute_report_editor_query_diff,
   |                                                             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `blueprint_pipeline::init as init_blueprint_pipeline`
  --> src/ui/mod.rs:47:16
   |
47 | pub(crate) use blueprint_pipeline::init as init_blueprint_pipeline;
   |                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `prelude`
 --> src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs:9:45
  |
9 | use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};
  |                                             ^^^^^^^

warning: unused variable: `parent`
    --> src/app.rs:4857:5
     |
4857 |     parent: &gtk::ApplicationWindow,
     |     ^^^^^^ help: if this is intentional, prefix it with an underscore: `_parent`
     |
     = note: `#[warn(unused_variables)]` (part of `#[warn(unused)]`) on by default

warning: unused variable: `parent_for_closure`
    --> src/app.rs:5336:9
     |
5336 |     let parent_for_closure = parent.clone();
     |         ^^^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_parent_for_closure`

warning: unused variable: `parent_for_closure`
    --> src/app.rs:5392:9
     |
5392 |     let parent_for_closure = parent.clone();
     |         ^^^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_parent_for_closure`

warning: unused variable: `original_pixels`
   --> src/image_support.rs:360:9
    |
360 |     let original_pixels = (original_width as f64) * (original_height as f64);
    |         ^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_original_pixels`

warning: unused variable: `report_id`
   --> src/query_execution/connection_manager.rs:278:9
    |
278 |         report_id: u64,
    |         ^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_report_id`

warning: unused variable: `execution_token`
   --> src/query_execution/connection_manager.rs:279:9
    |
279 |         execution_token: u64,
    |         ^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_execution_token`

warning: variable does not need to be mutable
   --> src/report_storage.rs:552:9
    |
552 |     let mut report = stored_report.report;
    |         ----^^^^^^
    |         |
    |         help: remove this `mut`
    |
    = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:472:37
    |
472 |     pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
    |                                     ----^^^^
    |                                     |
    |                                     help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:502:30
    |
502 |     pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
    |                              ----^^^^
    |                              |
    |                              help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:508:32
    |
508 |     pub(crate) fn with_message(mut self, message: impl AsRef<str>) -> Self {
    |                                ----^^^^
    |                                |
    |                                help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:514:39
    |
514 |     pub(crate) fn with_markup_message(mut self, markup: impl AsRef<str>) -> Self {
    |                                       ----^^^^
    |                                       |
    |                                       help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:520:50
    |
520 |     pub(crate) fn with_body<W: IsA<gtk::Widget>>(mut self, widget: &W) -> Self {
    |                                                  ----^^^^
    |                                                  |
    |                                                  help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:527:9
    |
527 |         mut self,
    |         ----^^^^
    |         |
    |         help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:538:9
    |
538 |         mut self,
    |         ----^^^^
    |         |
    |         help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:549:9
    |
549 |         mut self,
    |         ----^^^^
    |         |
    |         help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:560:9
    |
560 |         mut self,
    |         ----^^^^
    |         |
    |         help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:318:37
    |
318 |     pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
    |                                     ----^^^^
    |                                     |
    |                                     help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:345:30
    |
345 |     pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
    |                              ----^^^^
    |                              |
    |                              help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:352:33
    |
352 |     pub(crate) fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
    |                                 ----^^^^
    |                                 |
    |                                 help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:359:36
    |
359 |     pub(crate) fn with_description(mut self, description: impl Into<String>) -> Self {
    |                                    ----^^^^
    |                                    |
    |                                    help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:366:32
    |
366 |     pub(crate) fn with_message(mut self, message: impl Into<String>) -> Self {
    |                                ----^^^^
    |                                |
    |                                help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:373:59
    |
373 |     pub(crate) fn with_extra_content<W: IsA<gtk::Widget>>(mut self, widget: Option<&W>) -> Self {
    |                                                           ----^^^^
    |                                                           |
    |                                                           help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:379:37
    |
379 |     pub(crate) fn with_cancel_label(mut self, label: impl Into<String>) -> Self {
    |                                     ----^^^^
    |                                     |
    |                                     help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:386:38
    |
386 |     pub(crate) fn with_discard_label(mut self, label: impl Into<String>) -> Self {
    |                                      ----^^^^
    |                                      |
    |                                      help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:393:44
    |
393 |     pub(crate) fn with_save_button_visible(mut self, visible: bool) -> Self {
    |                                            ----^^^^
    |                                            |
    |                                            help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:399:35
    |
399 |     pub(crate) fn with_save_label(mut self, label: impl Into<String>) -> Self {
    |                                   ----^^^^
    |                                   |
    |                                   help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:406:48
    |
406 |     pub(crate) fn on_cancel<F: Fn() + 'static>(mut self, callback: F) -> Self {
    |                                                ----^^^^
    |                                                |
    |                                                help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:412:49
    |
412 |     pub(crate) fn on_discard<F: Fn() + 'static>(mut self, callback: F) -> Self {
    |                                                 ----^^^^
    |                                                 |
    |                                                 help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:418:46
    |
418 |     pub(crate) fn on_save<F: Fn() + 'static>(mut self, callback: F) -> Self {
    |                                              ----^^^^
    |                                              |
    |                                              help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:263:30
    |
263 |     pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
    |                              ----^^^^
    |                              |
    |                              help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:270:33
    |
270 |     pub(crate) fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
    |                                 ----^^^^
    |                                 |
    |                                 help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:277:37
    |
277 |     pub(crate) fn with_button_label(mut self, label: impl Into<String>) -> Self {
    |                                     ----^^^^
    |                                     |
    |                                     help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:284:34
    |
284 |     pub(crate) fn with_icon_name(mut self, icon_name: impl Into<String>) -> Self {
    |                                  ----^^^^
    |                                  |
    |                                  help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:291:39
    |
291 |     pub(crate) fn with_markup_message(mut self, markup: impl Into<String>) -> Self {
    |                                       ----^^^^
    |                                       |
    |                                       help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:312:37
    |
312 |     pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
    |                                     ----^^^^
    |                                     |
    |                                     help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:319:58
    |
319 |     pub(crate) fn with_close_callback<F: Fn() + 'static>(mut self, callback: F) -> Self {
    |                                                          ----^^^^
    |                                                          |
    |                                                          help: remove this `mut`

warning: unused variable: `prompt`
   --> src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs:324:9
    |
324 |         prompt: &ReportPrompt,
    |         ^^^^^^ help: if this is intentional, prefix it with an underscore: `_prompt`

warning: unused variable: `validity_state`
   --> src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs:426:13
    |
426 |         let validity_state = self.validity_state.clone();
    |             ^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_validity_state`

warning: variable does not need to be mutable
   --> src/ui/blueprint/rename_item_dialog/mod.rs:250:30
    |
250 |     pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
    |                              ----^^^^
    |                              |
    |                              help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/rename_item_dialog/mod.rs:257:33
    |
257 |     pub(crate) fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
    |                                 ----^^^^
    |                                 |
    |                                 help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/rename_item_dialog/mod.rs:264:36
    |
264 |     pub(crate) fn with_description(mut self, description: impl Into<String>) -> Self {
    |                                    ----^^^^
    |                                    |
    |                                    help: remove this `mut`

warning: unused variable: `next_connection_id`
   --> src/ui/manage_connections.rs:208:21
    |
208 |                 let next_connection_id = next_connection_id.clone();
    |                     ^^^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_next_connection_id`

warning: variable does not need to be mutable
   --> src/ui/manage_connections.rs:423:25
    |
423 |                     let mut updated_profile = ConnectionProfile {
    |                         ----^^^^^^^^^^^^^^^
    |                         |
    |                         help: remove this `mut`

warning: unused variable: `next_connection_id`
   --> src/ui/manage_connections.rs:359:17
    |
359 |             let next_connection_id = next_connection_id.clone();
    |                 ^^^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_next_connection_id`

warning: unused variable: `dialog`
   --> src/ui/report_editor/query_tab.rs:643:9
    |
643 |     let dialog = AkhRenameItemDialog::new(current_name, move |new_name| {
    |         ^^^^^^ help: if this is intentional, prefix it with an underscore: `_dialog`

warning: value assigned to `created_page_set_names` is never read
   --> src/ui/workspace/page_layout/common/layout_adapter.rs:265:51
    |
265 |     let mut created_page_set_names: Vec<String> = Vec::new();
    |                                                   ^^^^^^^^^^
    |
    = help: maybe it is overwritten before being read?
    = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

warning: unused variable: `parent`
  --> src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs:39:14
   |
39 |     let Some(parent) = source_widget
   |              ^^^^^^ help: if this is intentional, prefix it with an underscore: `_parent`

warning: unused variable: `parent`
  --> src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs:73:14
   |
73 |     let Some(parent) = source_widget
   |              ^^^^^^ help: if this is intentional, prefix it with an underscore: `_parent`

warning: unused variable: `assets_changed`
   --> src/ui/workspace/page_layout/editor/widgets/image.rs:248:25
    |
248 |                     let assets_changed = assets_changed.clone();
    |                         ^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_assets_changed`

warning: unused variable: `assets`
  --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:34:5
   |
34 |     assets: Rc<RefCell<crate::state::ReportAssetsV1>>,
   |     ^^^^^^ help: if this is intentional, prefix it with an underscore: `_assets`

warning: unused variable: `attachments`
  --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:35:5
   |
35 |     attachments: Rc<RefCell<crate::state::ReportAttachmentsV1>>,
   |     ^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_attachments`

warning: unused variable: `report_file_path`
  --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:36:5
   |
36 |     report_file_path: Option<PathBuf>,
   |     ^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_report_file_path`

warning: unused variable: `assets_changed`
  --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:37:5
   |
37 |     assets_changed: Rc<dyn Fn()>,
   |     ^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_assets_changed`

warning: unused variable: `attachments_changed`
  --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:38:5
   |
38 |     attachments_changed: Rc<dyn Fn()>,
   |     ^^^^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_attachments_changed`

warning: unused variable: `object_frame`
   --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:167:5
    |
167 |     object_frame: PageFrameV1,
    |     ^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_object_frame`

warning: unused variable: `assets`
   --> src/ui/workspace/page_layout/editor/mod.rs:276:13
    |
276 |         let assets = assets.clone();
    |             ^^^^^^ help: if this is intentional, prefix it with an underscore: `_assets`

warning: unused variable: `pango_context`
   --> src/ui/workspace/page_layout/renderer/pdf.rs:356:5
    |
356 |     pango_context: &pango::Context,
    |     ^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_pango_context`

warning: unused variable: `layout_width`
   --> src/ui/workspace/page_layout/renderer/preview.rs:645:10
    |
645 |     let (layout_width, layout_height) = layout.pixel_size();
    |          ^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_layout_width`

warning: type `ui::blueprint::alert_dialog::AlertDialogButtonState` is more private than the item `ui::blueprint::alert_dialog::imp::AkhAlertDialogContent::cancel_button`
   --> src/ui/blueprint/alert_dialog/mod.rs:143:9
    |
143 |         pub cancel_button: RefCell<Option<AlertDialogButtonState>>,
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::alert_dialog::imp::AkhAlertDialogContent::cancel_button` is reachable at visibility `pub`
    |
note: but type `ui::blueprint::alert_dialog::AlertDialogButtonState` is only usable at visibility `pub(self)`
   --> src/ui/blueprint/alert_dialog/mod.rs:29:1
    |
 29 | struct AlertDialogButtonState {
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    = note: `#[warn(private_interfaces)]` on by default

warning: type `ui::blueprint::alert_dialog::AlertDialogButtonState` is more private than the item `ui::blueprint::alert_dialog::imp::AkhAlertDialogContent::primary_button`
   --> src/ui/blueprint/alert_dialog/mod.rs:145:9
    |
145 |         pub primary_button: RefCell<Option<AlertDialogButtonState>>,
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::alert_dialog::imp::AkhAlertDialogContent::primary_button` is reachable at visibility `pub`
    |
note: but type `ui::blueprint::alert_dialog::AlertDialogButtonState` is only usable at visibility `pub(self)`
   --> src/ui/blueprint/alert_dialog/mod.rs:29:1
    |
 29 | struct AlertDialogButtonState {
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `ui::blueprint::alert_dialog::AlertDialogButtonState` is more private than the item `ui::blueprint::alert_dialog::imp::AkhAlertDialogContent::secondary_buttons`
   --> src/ui/blueprint/alert_dialog/mod.rs:147:9
    |
147 |         pub secondary_buttons: RefCell<Vec<AlertDialogButtonState>>,
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::alert_dialog::imp::AkhAlertDialogContent::secondary_buttons` is reachable at visibility `pub`
    |
note: but type `ui::blueprint::alert_dialog::AlertDialogButtonState` is only usable at visibility `pub(self)`
   --> src/ui/blueprint/alert_dialog/mod.rs:29:1
    |
 29 | struct AlertDialogButtonState {
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::connection_details_action_bar::imp::AkhConnectionDetailsActionBar::profile`
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:31:9
   |
31 |         pub profile: RefCell<Option<ConnectionProfile>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::connection_details_action_bar::imp::AkhConnectionDetailsActionBar::profile` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_export_clicked`
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:33:9
   |
33 |         pub on_export_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_export_clicked` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_clone_clicked`
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:35:9
   |
35 |         pub on_clone_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_clone_clicked` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_edit_requested`
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:37:9
   |
37 |         pub on_edit_requested: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_edit_requested` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_delete_clicked`
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:39:9
   |
39 |         pub on_delete_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_delete_clicked` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `ui::blueprint::manage_connections::create_connection_dialog::ConnectionEditorVariant` is more private than the item `ui::blueprint::manage_connections::create_connection_dialog::imp::AkhCreateConnectionDialogContent::connection_editor`
  --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:65:9
   |
65 |         pub connection_editor: RefCell<Option<ConnectionEditorVariant>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::create_connection_dialog::imp::AkhCreateConnectionDialogContent::connection_editor` is reachable at visibility `pub`
   |
note: but type `ui::blueprint::manage_connections::create_connection_dialog::ConnectionEditorVariant` is only usable at visibility `pub(self)`
  --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:32:1
   |
32 | enum ConnectionEditorVariant {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::create_connection_dialog::imp::AkhCreateConnectionDialogContent::schema_draft_profiles`
  --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:69:9
   |
69 |         pub schema_draft_profiles: RefCell<Option<Rc<RefCell<Vec<ConnectionProfile>>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::create_connection_dialog::imp::AkhCreateConnectionDialogContent::schema_draft_profiles` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `ui::blueprint::manage_connections::edit_connection_dialog::ConnectionEditorVariant` is more private than the item `ui::blueprint::manage_connections::edit_connection_dialog::imp::AkhEditConnectionDialogContent::connection_editor`
  --> src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs:48:9
   |
48 |         pub connection_editor: RefCell<Option<ConnectionEditorVariant>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::edit_connection_dialog::imp::AkhEditConnectionDialogContent::connection_editor` is reachable at visibility `pub`
   |
note: but type `ui::blueprint::manage_connections::edit_connection_dialog::ConnectionEditorVariant` is only usable at visibility `pub(self)`
  --> src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs:23:1
   |
23 | enum ConnectionEditorVariant {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::edit_connection_dialog::imp::AkhEditConnectionDialogContent::schema_draft_profiles`
  --> src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs:52:9
   |
52 |         pub schema_draft_profiles: RefCell<Option<Rc<RefCell<Vec<ConnectionProfile>>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::edit_connection_dialog::imp::AkhEditConnectionDialogContent::schema_draft_profiles` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::manage_connection_dialog::imp::AkhManageConnectionDialogContent::connection_profiles`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:39:9
   |
39 |         pub connection_profiles: RefCell<Vec<ConnectionProfile>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::manage_connection_dialog::imp::AkhManageConnectionDialogContent::connection_profiles` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_export_clicked`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:49:9
   |
49 |         pub on_export_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_export_clicked` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_clone_clicked`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:51:9
   |
51 |         pub on_clone_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_clone_clicked` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_edit_requested`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:53:9
   |
53 |         pub on_edit_requested: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_edit_requested` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_delete_clicked`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:55:9
   |
55 |         pub on_delete_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_delete_clicked` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::blueprint::manage_connections::sidebar::imp::AkhConnectionSidebar::connection_profiles`
  --> src/ui/blueprint/manage_connections/sidebar/mod.rs:33:9
   |
33 |         pub connection_profiles: RefCell<Vec<ConnectionProfile>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::sidebar::imp::AkhConnectionSidebar::connection_profiles` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `ui::blueprint::manage_connections::sqlite_table_list::SqliteTableListRowV1` is more private than the item `ui::blueprint::manage_connections::sqlite_table_list::imp::AkhSqliteTableList::rows`
  --> src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs:31:9
   |
31 |         pub rows: RefCell<Vec<SqliteTableListRowV1>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::blueprint::manage_connections::sqlite_table_list::imp::AkhSqliteTableList::rows` is reachable at visibility `pub`
   |
note: but type `ui::blueprint::manage_connections::sqlite_table_list::SqliteTableListRowV1` is only usable at visibility `pub(crate)`
  --> src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs:73:1
   |
73 | pub(crate) struct SqliteTableListRowV1 {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::manage_connections::schemas::SchemaUiContext::connection_profiles`
  --> src/ui/manage_connections/schemas.rs:40:5
   |
40 |     pub connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::manage_connections::schemas::SchemaUiContext::connection_profiles` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `state::connection_profile::ConnectionProfile` is more private than the item `ui::manage_connections::schemas::SchemaUiContext::on_changed`
  --> src/ui/manage_connections/schemas.rs:44:5
   |
44 |     pub on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)>,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `ui::manage_connections::schemas::SchemaUiContext::on_changed` is reachable at visibility `pub`
   |
note: but type `state::connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `payload_range`, `primary_checksum_range`, `backup_checksum_range`, and `parity_range` are never used
   --> src/akh_wrapper/checksum.rs:351:12
    |
349 | impl V1FileLayout {
    | ----------------- methods in this implementation
350 |     /// Returns the byte range covered by the payload region in the file.
351 |     pub fn payload_range(&self) -> std::ops::Range<usize> {
    |            ^^^^^^^^^^^^^
...
360 |     pub fn primary_checksum_range(&self) -> std::ops::Range<usize> {
    |            ^^^^^^^^^^^^^^^^^^^^^^
...
369 |     pub fn backup_checksum_range(&self) -> std::ops::Range<usize> {
    |            ^^^^^^^^^^^^^^^^^^^^^
...
378 |     pub fn parity_range(&self) -> std::ops::Range<usize> {
    |            ^^^^^^^^^^^^
    |
    = note: `#[warn(dead_code)]` (part of `#[warn(unused)]`) on by default

warning: variants `CorruptButRecoverable` and `PayloadDecodeFailed` are never constructed
  --> src/akh_wrapper/errors.rs:17:5
   |
 3 | pub enum WrapperError {
   |          ------------ variants in this enum
...
17 |     CorruptButRecoverable,
   |     ^^^^^^^^^^^^^^^^^^^^^
...
25 |     PayloadDecodeFailed,
   |     ^^^^^^^^^^^^^^^^^^^
   |
   = note: `WrapperError` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: variant `Failed` is never constructed
   --> src/akh_wrapper/types.rs:112:5
    |
104 | pub enum ReadStatus {
    |          ---------- variant in this enum
...
112 |     Failed,
    |     ^^^^^^
    |
    = note: `ReadStatus` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: type alias `AkhHeaderRecoveryBlockV1` is never used
   --> src/akh_wrapper/types.rs:126:10
    |
126 | pub type AkhHeaderRecoveryBlockV1 = [u8; 256];
    |          ^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `export_active_report`, `export_active_report_as_csv`, and `export_active_report_as_xlsx` are never used
    --> src/app.rs:3012:8
     |
1736 | impl AppModel {
     | ------------- methods in this implementation
...
3012 |     fn export_active_report(
     |        ^^^^^^^^^^^^^^^^^^^^
...
3066 |     fn export_active_report_as_csv(
     |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
3085 |     fn export_active_report_as_xlsx(&self, path: PathBuf) -> Result<(), String> {
     |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `as_integer` and `as_float` are never used
   --> src/app_settings.rs:296:19
    |
277 | impl ExportSettingValue {
    | ----------------------- methods in this implementation
...
296 |     pub(crate) fn as_integer(&self) -> Option<i64> {
    |                   ^^^^^^^^^^
...
304 |     pub(crate) fn as_float(&self) -> Option<f64> {
    |                   ^^^^^^^^

warning: method `format` is never used
  --> src/export/dialog.rs:31:19
   |
29 | impl ExportRequest {
   | ------------------ method in this implementation
30 |     /// Returns the file format selected by the request.
31 |     pub(crate) fn format(&self) -> ExportFormat {
   |                   ^^^^^^

warning: method `as_rgba_image` is never used
  --> src/image_support.rs:65:19
   |
63 | impl DecodedImageV1 {
   | ------------------- method in this implementation
64 |     /// Returns the decoded image as an `image` crate buffer.
65 |     pub(crate) fn as_rgba_image(&self) -> Option<RgbaImage> {
   |                   ^^^^^^^^^^^^^

warning: function `decode_image_asset` is never used
  --> src/image_support.rs:71:15
   |
71 | pub(crate) fn decode_image_asset(asset: &ImageAssetV1) -> Result<DecodedImageV1, String> {
   |               ^^^^^^^^^^^^^^^^^^

warning: function `decoded_image_to_png_bytes` is never used
   --> src/image_support.rs:263:15
    |
263 | pub(crate) fn decoded_image_to_png_bytes(decoded: &DecodedImageV1) -> Result<Vec<u8>, String> {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `validate_image_size` is never used
   --> src/image_support.rs:450:15
    |
450 | pub(crate) fn validate_image_size(bytes: &[u8]) -> Result<(), String> {
    |               ^^^^^^^^^^^^^^^^^^^

warning: function `sanitize_image_bytes` is never used
   --> src/image_support.rs:482:15
    |
482 | pub(crate) fn sanitize_image_bytes(bytes: &[u8]) -> Result<Vec<u8>, String> {
    |               ^^^^^^^^^^^^^^^^^^^^

warning: function `svg_has_external_references` is never used
   --> src/image_support.rs:501:15
    |
501 | pub(crate) fn svg_has_external_references(bytes: &[u8]) -> Result<bool, String> {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: field `host` is never read
  --> src/query_execution/mod.rs:72:9
   |
70 |     Succeeded {
   |     --------- field in this variant
71 |         /// User-facing host or target that served the query.
72 |         host: String,
   |         ^^^^
   |
   = note: `ReportExecutionUpdate` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: field `host` is never read
  --> src/query_execution/mod.rs:81:9
   |
79 |     Failed {
   |     ------ field in this variant
80 |         /// User-facing host or target involved in the failure.
81 |         host: String,
   |         ^^^^
   |
   = note: `ReportExecutionUpdate` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: variant `Running` is never constructed
  --> src/query_execution/batch.rs:31:5
   |
27 | pub(crate) enum QueryExecutionQueryStatusV1 {
   |                 --------------------------- variant in this enum
...
31 |     Running,
   |     ^^^^^^^
   |
   = note: `QueryExecutionQueryStatusV1` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: constant `DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION` is never used
  --> src/query_execution/batch.rs:52:18
   |
52 | pub(crate) const DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION: usize = 3;
   |                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: struct `QueryExecutionConnectionGroupV1` is never constructed
  --> src/query_execution/batch.rs:71:19
   |
71 | pub(crate) struct QueryExecutionConnectionGroupV1 {
   |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `group_queries_by_connection` is never used
  --> src/query_execution/batch.rs:79:15
   |
79 | pub(crate) fn group_queries_by_connection(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: field `display_text` is never read
   --> src/query_execution/batch.rs:126:16
    |
120 | pub(crate) struct QueryExecutionBatchLabelV1 {
    |                   -------------------------- field in this struct
...
126 |     pub(crate) display_text: String,
    |                ^^^^^^^^^^^^
    |
    = note: `QueryExecutionBatchLabelV1` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: fields `report_id`, `execution_token`, `connection_name`, `query_index`, `query`, and `response_sender` are never read
  --> src/query_execution/connection_manager.rs:86:5
   |
84 | pub(crate) struct ConnectionQueryWorkItemV1 {
   |                   ------------------------- fields in this struct
85 |     /// Report id that should receive execution updates.
86 |     report_id: u64,
   |     ^^^^^^^^^
87 |     /// Report execution token used by the UI to discard stale updates.
88 |     execution_token: u64,
   |     ^^^^^^^^^^^^^^^
89 |     /// Connection name for the current batch queue.
90 |     connection_name: String,
   |     ^^^^^^^^^^^^^^^
91 |     /// Query index inside the report definition.
92 |     query_index: usize,
   |     ^^^^^^^^^^^
93 |     /// Query text and bind parameters to execute.
94 |     query: ExecutableQuery,
   |     ^^^^^
95 |     /// Channel receiving the per-report execution events.
96 |     response_sender: Sender<ReportExecutionEvent>,
   |     ^^^^^^^^^^^^^^^
   |
   = note: `ConnectionQueryWorkItemV1` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: variants `Closed`, `Opening`, and `Open` are never constructed
   --> src/query_execution/connection_manager.rs:103:5
    |
101 | pub(crate) enum ConnectionBatchGateStateV1 {
    |                 -------------------------- variants in this enum
102 |     /// The queue is closed and must reconnect before work begins.
103 |     Closed,
    |     ^^^^^^
104 |     /// The queue is opening its gate and waiting on the connection handshake.
105 |     Opening,
    |     ^^^^^^^
106 |     /// The gate is open and work can be dispatched.
107 |     Open,
    |     ^^^^
    |
    = note: `ConnectionBatchGateStateV1` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: fields `queued_queries`, `active_queries`, `max_concurrent_queries`, and `gate_state` are never read
   --> src/query_execution/connection_manager.rs:114:5
    |
112 | pub(crate) struct ConnectionQueryBatchQueueV1 {
    |                   --------------------------- fields in this struct
113 |     /// Queued work items waiting to become active.
114 |     queued_queries: VecDeque<ConnectionQueryWorkItemV1>,
    |     ^^^^^^^^^^^^^^
115 |     /// Number of work items currently active for this connection.
116 |     active_queries: usize,
    |     ^^^^^^^^^^^^^^
117 |     /// Maximum number of active queries allowed for this connection.
118 |     max_concurrent_queries: usize,
    |     ^^^^^^^^^^^^^^^^^^^^^^
119 |     /// Current gate state for the connection batch.
120 |     gate_state: ConnectionBatchGateStateV1,
    |     ^^^^^^^^^^
    |
    = note: `ConnectionQueryBatchQueueV1` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: multiple associated items are never used
   --> src/query_execution/connection_manager.rs:125:8
    |
123 | impl ConnectionQueryBatchQueueV1 {
    | -------------------------------- associated items in this implementation
124 |     /// Creates an empty batch queue with the supplied concurrency cap.
125 |     fn new(max_concurrent_queries: usize) -> Self {
    |        ^^^
...
135 |     fn enqueue(&mut self, work_item: ConnectionQueryWorkItemV1) {
    |        ^^^^^^^
...
140 |     fn mark_opening(&mut self) {
    |        ^^^^^^^^^^^^
...
145 |     fn mark_open(&mut self) {
    |        ^^^^^^^^^
...
150 |     fn is_drained(&self) -> bool {
    |        ^^^^^^^^^^
...
155 |     fn pop_ready_work_item(&mut self) -> Option<ConnectionQueryWorkItemV1> {
    |        ^^^^^^^^^^^^^^^^^^^
...
169 |     fn finish_active_work_item(&mut self) {
    |        ^^^^^^^^^^^^^^^^^^^^^^^
...
176 |     fn drain_ready_work_items(&mut self) -> Vec<ConnectionQueryWorkItemV1> {
    |        ^^^^^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/query_execution/connection_manager.rs:276:19
    |
199 | impl ConnectionManager {
    | ---------------------- methods in this implementation
...
276 |     pub(crate) fn enqueue_report_execution_batch(
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
498 |     fn batch_queue_for_profile(
    |        ^^^^^^^^^^^^^^^^^^^^^^^
...
518 |     fn pump_connection_batch_queue(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
549 |     fn spawn_connection_batch_query_worker(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
563 |     fn execute_connection_batch_work_item(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
640 |     fn send_batch_failure_event(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^
...
661 |     fn finish_connection_batch_work_item(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
676 |     fn fail_connection_batch_queue(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
709 |     fn remove_batch_queue(&self, connection_id: u64) {
    |        ^^^^^^^^^^^^^^^^^^

warning: field `failure_policy` is never read
  --> src/query_execution/odbc.rs:23:16
   |
19 | pub(crate) struct OdbcExecutionFailureV1 {
   |                   ---------------------- field in this struct
...
23 |     pub(crate) failure_policy: QueryExecutionFailurePolicyV1,
   |                ^^^^^^^^^^^^^^
   |
   = note: `OdbcExecutionFailureV1` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: function `execute_query` is never used
  --> src/query_execution/sqlite.rs:15:15
   |
15 | pub(crate) fn execute_query(
   |               ^^^^^^^^^^^^^

warning: function `sqlite_failure_policy` is never used
   --> src/query_execution/sqlite.rs:139:15
    |
139 | pub(crate) fn sqlite_failure_policy() -> QueryExecutionFailurePolicyV1 {
    |               ^^^^^^^^^^^^^^^^^^^^^

warning: struct `StoredReportV4` is never constructed
   --> src/report_storage.rs:256:8
    |
256 | struct StoredReportV4 {
    |        ^^^^^^^^^^^^^^

warning: struct `StoredReportBodyV4` is never constructed
   --> src/report_storage.rs:785:8
    |
785 | struct StoredReportBodyV4 {
    |        ^^^^^^^^^^^^^^^^^^

warning: field `format_version` is never read
   --> src/report_storage.rs:812:5
    |
810 | struct StoredReportV1Imported {
    |        ---------------------- field in this struct
811 |     /// Declares which on-disk schema this file follows.
812 |     format_version: u32,
    |     ^^^^^^^^^^^^^^

warning: field `format_version` is never read
   --> src/report_storage.rs:821:5
    |
819 | struct StoredReportV2Imported {
    |        ---------------------- field in this struct
820 |     /// Declares which on-disk schema this file follows.
821 |     format_version: u32,
    |     ^^^^^^^^^^^^^^

warning: field `format_version` is never read
   --> src/report_storage.rs:830:5
    |
828 | struct StoredReportV3Imported {
    |        ---------------------- field in this struct
829 |     /// Declares which on-disk schema this file follows.
830 |     format_version: u32,
    |     ^^^^^^^^^^^^^^

warning: field `format_version` is never read
   --> src/report_storage.rs:839:5
    |
837 | struct StoredReportV4Imported {
    |        ---------------------- field in this struct
838 |     /// Declares which on-disk schema this file follows.
839 |     format_version: u32,
    |     ^^^^^^^^^^^^^^

warning: struct `StoredLastRun` is never constructed
   --> src/report_storage.rs:974:8
    |
974 | struct StoredLastRun {}
    |        ^^^^^^^^^^^^^

warning: function `extract_sql_aliases` is never used
   --> src/sql_completion/mod.rs:268:15
    |
268 | pub(crate) fn extract_sql_aliases(sql_text: &str) -> Vec<SqlAlias> {
    |               ^^^^^^^^^^^^^^^^^^^

warning: methods `active_report_status_text`, `active_connection_name`, `active_connection_runtime_state`, `active_table_selection_can_copy`, and `active_zoom_percent_text` are never used
   --> src/state/app_state.rs:43:19
    |
 36 | impl AppState {
    | ------------- methods in this implementation
...
 43 |     pub(crate) fn active_report_status_text(&self) -> &str {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^
...
104 |     pub(crate) fn active_connection_name(&self) -> Option<&str> {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
110 |     pub(crate) fn active_connection_runtime_state(&self) -> Option<ConnectionRuntimeState> {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
281 |     pub(crate) fn active_table_selection_can_copy(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
378 |     pub(crate) fn active_zoom_percent_text(&self) -> String {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `format_zoom_percent` is never used
   --> src/state/app_state.rs:443:4
    |
443 | fn format_zoom_percent(zoom_percent: f64) -> String {
    |    ^^^^^^^^^^^^^^^^^^^

warning: enum `CellConditionV1` is never used
 --> src/state/conditional_formatting.rs:5:17
  |
5 | pub(crate) enum CellConditionV1 {
  |                 ^^^^^^^^^^^^^^^

warning: struct `CellStyleV1` is never constructed
  --> src/state/conditional_formatting.rs:22:19
   |
22 | pub(crate) struct CellStyleV1 {
   |                   ^^^^^^^^^^^

warning: struct `ConditionalFormatRuleV1` is never constructed
  --> src/state/conditional_formatting.rs:33:19
   |
33 | pub(crate) struct ConditionalFormatRuleV1 {
   |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: function `condition_matches` is never used
  --> src/state/conditional_formatting.rs:41:15
   |
41 | pub(crate) fn condition_matches(condition: &CellConditionV1, value: &ValueV1) -> bool {
   |               ^^^^^^^^^^^^^^^^^

warning: function `merge_cell_style` is never used
  --> src/state/conditional_formatting.rs:65:15
   |
65 | pub(crate) fn merge_cell_style(base: &CellStyleV1, overlay: &CellStyleV1) -> CellStyleV1 {
   |               ^^^^^^^^^^^^^^^^

warning: function `apply_conditional_format_rules` is never used
  --> src/state/conditional_formatting.rs:80:15
   |
80 | pub(crate) fn apply_conditional_format_rules(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `build_default_page_layout_for_query` is never used
 --> src/state/default_page_report.rs:9:15
  |
9 | pub(crate) fn build_default_page_layout_for_query(query_name: String) -> PageLayoutV1 {
  |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: field `headline` is never read
  --> src/state/execution_state.rs:22:9
   |
20 |     Running {
   |     ------- field in this variant
21 |         /// Short overlay headline shown to the user while work is in progress.
22 |         headline: String,
   |         ^^^^^^^^
   |
   = note: `ExecutionState` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: fields `row_count` and `duration_ms` are never read
  --> src/state/execution_state.rs:29:9
   |
27 |     Succeeded {
   |     --------- fields in this variant
28 |         /// Number of rows returned by the successful execution.
29 |         row_count: usize,
   |         ^^^^^^^^^
30 |         /// Total duration of the execution in milliseconds.
31 |         duration_ms: u64,
   |         ^^^^^^^^^^^
   |
   = note: `ExecutionState` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: fields `headline` and `actions` are never read
  --> src/state/execution_state.rs:36:9
   |
34 |     Failed {
   |     ------ fields in this variant
35 |         /// Short overlay headline shown alongside the failure details.
36 |         headline: String,
   |         ^^^^^^^^
...
40 |         actions: Vec<ExecutionErrorAction>,
   |         ^^^^^^^
   |
   = note: `ExecutionState` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: variants `Text`, `Number`, `Boolean`, and `Date` are never constructed
  --> src/state/query_table_column_matching.rs:5:5
   |
 3 | pub(crate) enum ColumnValueTypeV1 {
   |                 ----------------- variants in this enum
 4 |     /// Text-like values.
 5 |     Text,
   |     ^^^^
 6 |     /// Numeric values.
 7 |     Number,
   |     ^^^^^^
 8 |     /// Boolean values.
 9 |     Boolean,
   |     ^^^^^^^
10 |     /// Date or date/time values.
11 |     Date,
   |     ^^^^
   |
   = note: `ColumnValueTypeV1` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: associated function `render` is never used
  --> src/state/report_definition.rs:55:19
   |
27 | impl QueryPart {
   | -------------- associated function in this implementation
...
55 |     pub(crate) fn render(parts: &[Self]) -> String {
   |                   ^^^^^^

warning: method `workspace_layout` is never used
  --> src/state/report_layout.rs:54:19
   |
52 | impl ReportLayoutV5 {
   | ------------------- method in this implementation
53 |     /// Returns the runtime workspace renderer that should open this saved layout.
54 |     pub(crate) fn workspace_layout(&self) -> ReportLayout {
   |                   ^^^^^^^^^^^^^^^^

warning: method `objects_in_render_order` is never used
   --> src/state/report_layout.rs:153:19
    |
151 | impl PageLayoutV1 {
    | ----------------- method in this implementation
152 |     /// Returns page objects in render order (by z_index, then id as a deterministic tie-breaker).
153 |     pub(crate) fn objects_in_render_order(&self, page_id: &str) -> Vec<&PageObjectV1> {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: method `attachment_hash` is never used
   --> src/state/report_layout.rs:267:19
    |
265 | impl ImageSourceV1 {
    | ------------------ method in this implementation
266 |     /// Returns the attachment hash for embedded images, or None if linked.
267 |     pub(crate) fn attachment_hash(&self) -> Option<&str> {
    |                   ^^^^^^^^^^^^^^^

warning: function `default_page_start_number` is never used
   --> src/state/report_layout.rs:301:15
    |
301 | pub(crate) fn default_page_start_number() -> u32 {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: enum `ColumnSizingModeV1` is never used
   --> src/state/report_layout.rs:575:17
    |
575 | pub(crate) enum ColumnSizingModeV1 {
    |                 ^^^^^^^^^^^^^^^^^^

warning: enum `VerticalOverflowModeV1` is never used
   --> src/state/report_layout.rs:650:17
    |
650 | pub(crate) enum VerticalOverflowModeV1 {
    |                 ^^^^^^^^^^^^^^^^^^^^^^

warning: enum `HorizontalOverflowModeV1` is never used
   --> src/state/report_layout.rs:661:17
    |
661 | pub(crate) enum HorizontalOverflowModeV1 {
    |                 ^^^^^^^^^^^^^^^^^^^^^^^^

warning: enum `PageGridPrintOrderV1` is never used
   --> src/state/report_layout.rs:672:17
    |
672 | pub(crate) enum PageGridPrintOrderV1 {
    |                 ^^^^^^^^^^^^^^^^^^^^

warning: enum `PageNumberScopeV1` is never used
   --> src/state/report_layout.rs:721:17
    |
721 | pub(crate) enum PageNumberScopeV1 {
    |                 ^^^^^^^^^^^^^^^^^

warning: associated function `new` is never used
   --> src/state/report_layout.rs:745:19
    |
743 | impl ImageAssetV1 {
    | ----------------- associated function in this implementation
744 |     /// Creates a new image asset with the given properties.
745 |     pub(crate) fn new(
    |                   ^^^

warning: struct `PageEditorSettingsV1` is never constructed
   --> src/state/report_layout.rs:919:19
    |
919 | pub(crate) struct PageEditorSettingsV1 {
    |                   ^^^^^^^^^^^^^^^^^^^^

warning: associated functions `report_title` and `generated_date` are never used
    --> src/state/report_layout.rs:1100:19
     |
1087 | impl TextFrameObjectV1 {
     | ---------------------- associated functions in this implementation
...
1100 |     pub(crate) fn report_title() -> Self {
     |                   ^^^^^^^^^^^^
...
1111 |     pub(crate) fn generated_date(format: Option<String>) -> Self {
     |                   ^^^^^^^^^^^^^^

warning: function `validate_page_layout` is never used
  --> src/state/report_layout_validation.rs:17:15
   |
17 | pub(crate) fn validate_page_layout(layout: &PageLayoutV1) -> Vec<PageLayoutValidationError> {
   |               ^^^^^^^^^^^^^^^^^^^^

warning: function `validate_page_layout_with_references` is never used
  --> src/state/report_layout_validation.rs:75:15
   |
75 | pub(crate) fn validate_page_layout_with_references(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: fields `texture`, `width`, `height`, and `captured_at` are never read
  --> src/state/report_preview.rs:9:16
   |
 7 | pub(crate) struct ReportPreview {
   |                   ------------- fields in this struct
 8 |     /// Texture snapshot of the currently visible report viewport.
 9 |     pub(crate) texture: gdk::Texture,
   |                ^^^^^^^
10 |     /// Pixel width of the captured preview texture.
11 |     pub(crate) width: i32,
   |                ^^^^^
12 |     /// Pixel height of the captured preview texture.
13 |     pub(crate) height: i32,
   |                ^^^^^^
...
19 |     pub(crate) captured_at: SystemTime,
   |                ^^^^^^^^^^^
   |
   = note: `ReportPreview` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: enum `ValueV1` is never used
 --> src/state/value_formatting.rs:3:17
  |
3 | pub(crate) enum ValueV1 {
  |                 ^^^^^^^

warning: enum `ValueFormatV1` is never used
  --> src/state/value_formatting.rs:18:17
   |
18 | pub(crate) enum ValueFormatV1 {
   |                 ^^^^^^^^^^^^^

warning: function `format_value` is never used
  --> src/state/value_formatting.rs:32:15
   |
32 | pub(crate) fn format_value(value: &ValueV1, format: &ValueFormatV1) -> String {
   |               ^^^^^^^^^^^^

warning: variant `Secondary` is never constructed
  --> src/ui/blueprint/alert_dialog/mod.rs:25:5
   |
19 | enum AlertButtonRole {
   |      --------------- variant in this enum
...
25 |     Secondary,
   |     ^^^^^^^^^
   |
   = note: `AlertButtonRole` has a derived impl for the trait `Clone`, but this is intentionally ignored during dead code analysis

warning: field `window` is never read
  --> src/ui/blueprint/alert_dialog/mod.rs:35:5
   |
29 | struct AlertDialogButtonState {
   |        ---------------------- field in this struct
...
35 |     window: Option<gtk::Window>,
   |     ^^^^^^

warning: associated function `new_without_window` is never used
  --> src/ui/blueprint/alert_dialog/mod.rs:66:8
   |
38 | impl AlertDialogButtonState {
   | --------------------------- associated function in this implementation
...
66 |     fn new_without_window(label: &str, style_class: Option<&str>) -> Self {
   |        ^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/alert_dialog/mod.rs:196:19
    |
184 | impl AkhAlertDialogContent {
    | -------------------------- methods in this implementation
...
196 |     pub(crate) fn button_bar(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^
...
238 |     pub(crate) fn set_markup_message_body(&self, markup: &str) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^
...
252 |     pub(crate) fn set_custom_body<W: IsA<gtk::Widget>>(&self, widget: &W) {
    |                   ^^^^^^^^^^^^^^^
...
267 |     pub(crate) fn primary_button(&self) -> Option<gtk::Button> {
    |                   ^^^^^^^^^^^^^^
...
276 |     pub(crate) fn secondary_buttons(&self) -> Vec<gtk::Button> {
    |                   ^^^^^^^^^^^^^^^^^
...
391 |     pub(crate) fn remove_cancel_button(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^
...
396 |     pub(crate) fn remove_primary_button(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^
...
401 |     pub(crate) fn remove_secondary_button(&self, label_text: &str) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: fields `esc_closable` and `escape_key_ctl_opt` are never read
   --> src/ui/blueprint/alert_dialog/mod.rs:425:5
    |
421 | pub(crate) struct AkhAlertDialog {
    |                   -------------- fields in this struct
...
425 |     esc_closable: Rc<RefCell<bool>>,
    |     ^^^^^^^^^^^^
426 |     /// Escape key controller installed on the dialog window (always installed)
427 |     escape_key_ctl_opt: gtk::EventControllerKey,
    |     ^^^^^^^^^^^^^^^^^^

warning: multiple associated items are never used
   --> src/ui/blueprint/alert_dialog/mod.rs:472:19
    |
430 | impl AkhAlertDialog {
    | ------------------- associated items in this implementation
...
472 |     pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
    |                   ^^^^^^^^^^^^^^^^^
...
479 |     pub(crate) fn handle_escape_keypress(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
484 |     pub(crate) fn should_forward_escape_keypress(
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
492 |     pub(crate) fn is_esc_closable(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^
...
497 |     pub(crate) fn escape_key_ctl(&self) -> &gtk::EventControllerKey {
    |                   ^^^^^^^^^^^^^^
...
514 |     pub(crate) fn with_markup_message(mut self, markup: impl AsRef<str>) -> Self {
    |                   ^^^^^^^^^^^^^^^^^^^
...
520 |     pub(crate) fn with_body<W: IsA<gtk::Widget>>(mut self, widget: &W) -> Self {
    |                   ^^^^^^^^^
...
570 |     pub(crate) fn window(&self) -> &gtk::Window {
    |                   ^^^^^^
...
575 |     pub(crate) fn content(&self) -> &AkhAlertDialogContent {
    |                   ^^^^^^^
...
580 |     pub(crate) fn remove_cancel_button(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^
...
585 |     pub(crate) fn remove_primary_button(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^
...
590 |     pub(crate) fn remove_secondary_button(&self, label_text: &str) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/discard_dialog/mod.rs:110:19
    |
102 | impl AkhDiscardDialogContent {
    | ---------------------------- methods in this implementation
...
110 |     pub(crate) fn set_subtitle_text(&self, subtitle: Option<&str>) {
    |                   ^^^^^^^^^^^^^^^^^
...
125 |     pub(crate) fn is_subtitle_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^
...
145 |     pub(crate) fn is_description_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
150 |     pub(crate) fn description_text(&self) -> Option<String> {
    |                   ^^^^^^^^^^^^^^^^
...
164 |     pub(crate) fn message_text(&self) -> String {
    |                   ^^^^^^^^^^^^
...
169 |     pub(crate) fn set_extra_content<W: IsA<gtk::Widget>>(&self, widget: Option<&W>) {
    |                   ^^^^^^^^^^^^^^^^^
...
217 |     pub(crate) fn extra_content(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^^
...
227 |     pub(crate) fn connect_cancel_clicked<F: Fn() + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
234 |     pub(crate) fn connect_discard_clicked<F: Fn() + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^
...
241 |     pub(crate) fn connect_save_clicked<F: Fn() + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^

warning: field `escape_key_ctl_opt` is never read
   --> src/ui/blueprint/discard_dialog/mod.rs:253:5
    |
247 | pub(crate) struct AkhDiscardDialog {
    |                   ---------------- field in this struct
...
253 |     escape_key_ctl_opt: gtk::EventControllerKey,
    |     ^^^^^^^^^^^^^^^^^^

warning: multiple associated items are never used
   --> src/ui/blueprint/discard_dialog/mod.rs:325:19
    |
262 | impl AkhDiscardDialog {
    | --------------------- associated items in this implementation
...
325 |     pub(crate) fn handle_escape_keypress(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
330 |     pub(crate) fn is_esc_closable(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^
...
335 |     pub(crate) fn window(&self) -> &gtk::Window {
    |                   ^^^^^^
...
340 |     pub(crate) fn content(&self) -> &AkhDiscardDialogContent {
    |                   ^^^^^^^
...
352 |     pub(crate) fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
    |                   ^^^^^^^^^^^^^
...
373 |     pub(crate) fn with_extra_content<W: IsA<gtk::Widget>>(mut self, widget: Option<&W>) -> Self {
    |                   ^^^^^^^^^^^^^^^^^^
...
424 |     pub(crate) fn show(&self) {
    |                   ^^^^
...
436 |     pub(crate) fn escape_key_ctl(&self) -> &gtk::EventControllerKey {
    |                   ^^^^^^^^^^^^^^
...
441 |     pub(crate) fn should_forward_escape_keypress(
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/error_dialog/mod.rs:112:19
    |
 90 | impl AkhErrorDialogContent {
    | -------------------------- methods in this implementation
...
112 |     pub(crate) fn subtitle_text(&self) -> Option<String> {
    |                   ^^^^^^^^^^^^^
...
121 |     pub(crate) fn is_subtitle_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^
...
133 |     pub(crate) fn set_message_markup(&self, markup: &str) {
    |                   ^^^^^^^^^^^^^^^^^^
...
140 |     pub(crate) fn message_text(&self) -> String {
    |                   ^^^^^^^^^^^^
...
145 |     pub(crate) fn message_uses_markup(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^
...
155 |     pub(crate) fn button_label(&self) -> String {
    |                   ^^^^^^^^^^^^
...
164 |     pub(crate) fn action_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^
...
176 |     pub(crate) fn icon_name(&self) -> Option<String> {
    |                   ^^^^^^^^^
...
184 |     pub(crate) fn is_icon_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^

warning: multiple associated items are never used
   --> src/ui/blueprint/error_dialog/mod.rs:248:19
    |
214 | impl AkhErrorDialog {
    | ------------------- associated items in this implementation
...
248 |     pub(crate) fn window(&self) -> &gtk::Window {
    |                   ^^^^^^
...
253 |     pub(crate) fn content(&self) -> &AkhErrorDialogContent {
    |                   ^^^^^^^
...
258 |     pub(crate) fn escape_controller(&self) -> Option<gtk::EventControllerKey> {
    |                   ^^^^^^^^^^^^^^^^^
...
284 |     pub(crate) fn with_icon_name(mut self, icon_name: impl Into<String>) -> Self {
    |                   ^^^^^^^^^^^^^^
...
291 |     pub(crate) fn with_markup_message(mut self, markup: impl Into<String>) -> Self {
    |                   ^^^^^^^^^^^^^^^^^^^
...
298 |     pub(crate) fn show(&self) {
    |                   ^^^^
...
312 |     pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
    |                   ^^^^^^^^^^^^^^^^^
...
319 |     pub(crate) fn with_close_callback<F: Fn() + 'static>(mut self, callback: F) -> Self {
    |                   ^^^^^^^^^^^^^^^^^^^
...
358 |     pub(crate) fn handle_escape_keypress(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
363 |     pub(crate) fn should_forward_escape_keypress(
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: method `is_reveal_enabled` is never used
   --> src/ui/blueprint/export_dialog/mod.rs:228:19
    |
126 | impl AkhExportDialogContent {
    | --------------------------- method in this implementation
...
228 |     pub(crate) fn is_reveal_enabled(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^

warning: methods `csv_panel`, `xlsx_panel`, `export_path_valid`, `options_valid`, `show`, and `csv_options` are never used
   --> src/ui/blueprint/export_dialog/mod.rs:558:19
    |
385 | impl AkhExportDialog {
    | -------------------- methods in this implementation
...
558 |     pub(crate) fn csv_panel(&self) -> &csv_export_config_panel::AkhCsvExportConfigPanel {
    |                   ^^^^^^^^^
...
563 |     pub(crate) fn xlsx_panel(&self) -> &xlsx_export_config_panel::AkhXlsxExportConfigPanel {
    |                   ^^^^^^^^^^
...
568 |     pub(crate) fn export_path_valid(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^
...
573 |     pub(crate) fn options_valid(&self) -> bool {
    |                   ^^^^^^^^^^^^^
...
578 |     pub(crate) fn show(&self) {
    |                   ^^^^
...
590 |     pub(crate) fn csv_options(&self) -> crate::app_settings::ExportPanelSettings {
    |                   ^^^^^^^^^^^

warning: methods `content`, `options`, `set_options`, `set_delimiter`, and `set_quote_style` are never used
   --> src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs:168:19
    |
147 | impl AkhCsvExportConfigPanel {
    | ---------------------------- methods in this implementation
...
168 |     pub(crate) fn content(&self) -> &AkhCsvExportConfigPanelContent {
    |                   ^^^^^^^
...
318 |     pub(crate) fn options(&self) -> ExportPanelSettings {
    |                   ^^^^^^^
...
323 |     pub(crate) fn set_options(&self, options: &CsvExportOptions) {
    |                   ^^^^^^^^^^^
...
606 |     fn set_delimiter(&self, delimiter: u8) {
    |        ^^^^^^^^^^^^^
...
622 |     fn set_quote_style(&self, style: CsvQuoteStyle) {
    |        ^^^^^^^^^^^^^^^

warning: method `content` is never used
   --> src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs:108:19
    |
 87 | impl AkhXlsxExportConfigPanel {
    | ----------------------------- method in this implementation
...
108 |     pub(crate) fn content(&self) -> &AkhXlsxExportConfigPanelContent {
    |                   ^^^^^^^

warning: methods `export_button`, `clone_button`, `edit_button`, and `delete_button` are never used
   --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:107:19
    |
 69 | impl AkhConnectionDetailsActionBar {
    | ---------------------------------- methods in this implementation
...
107 |     pub(crate) fn export_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^
...
112 |     pub(crate) fn clone_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^
...
117 |     pub(crate) fn edit_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^
...
122 |     pub(crate) fn delete_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^

warning: methods `import_button` and `add_button` are never used
  --> src/ui/blueprint/manage_connections/connection_list_action_bar/mod.rs:79:19
   |
58 | impl AkhConnectionListActionBar {
   | ------------------------------- methods in this implementation
...
79 |     pub(crate) fn import_button(&self) -> &gtk::Button {
   |                   ^^^^^^^^^^^^^
...
84 |     pub(crate) fn add_button(&self) -> &gtk::Button {
   |                   ^^^^^^^^^^

warning: methods `row_content`, `row_padding`, `name_value`, `description_value`, `driver_value`, and `emit_double_clicked_for_test` are never used
   --> src/ui/blueprint/manage_connections/connection_list_row/mod.rs:95:19
    |
 63 | impl AkhConnectionListRow {
    | ------------------------- methods in this implementation
...
 95 |     pub(crate) fn row_content(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^
...
100 |     pub(crate) fn row_padding(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^
...
105 |     pub(crate) fn name_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^
...
110 |     pub(crate) fn description_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^^
...
115 |     pub(crate) fn driver_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^
...
127 |     pub(crate) fn emit_double_clicked_for_test(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: method `set_status_text` is never used
   --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:292:19
    |
115 | impl AkhCreateConnectionDialogContent {
    | ------------------------------------- method in this implementation
...
292 |     pub(crate) fn set_status_text(&self, message: Option<&str>) {
    |                   ^^^^^^^^^^^^^^^

warning: function `update_schema_draft_profile` is never used
   --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:475:4
    |
475 | fn update_schema_draft_profile(
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `notebook`, `schema_editor`, and `set_status_text` are never used
   --> src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs:177:19
    |
 98 | impl AkhEditConnectionDialogContent {
    | ----------------------------------- methods in this implementation
...
177 |     pub(crate) fn notebook(&self) -> gtk::Notebook {
    |                   ^^^^^^^^
...
226 |     pub(crate) fn schema_editor(&self) -> Option<AkhConnectionSchemaEditor> {
    |                   ^^^^^^^^^^^^^
...
244 |     pub(crate) fn set_status_text(&self, message: Option<&str>) {
    |                   ^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:149:19
    |
100 | impl AkhManageConnectionDialogContent {
    | ------------------------------------- methods in this implementation
...
149 |     pub(crate) fn split_view(&self) -> &adw::NavigationSplitView {
    |                   ^^^^^^^^^^
...
154 |     pub(crate) fn sidebar_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^
...
218 |     pub(crate) fn selected_connection_id(&self) -> Option<u64> {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
223 |     pub(crate) fn next_connection_id(&self) -> u64 {
    |                   ^^^^^^^^^^^^^^^^^^
...
228 |     pub(crate) fn edit_button(&self) -> Option<gtk::Button> {
    |                   ^^^^^^^^^^^
...
237 |     pub(crate) fn clone_button(&self) -> Option<gtk::Button> {
    |                   ^^^^^^^^^^^^
...
246 |     pub(crate) fn delete_button(&self) -> Option<gtk::Button> {
    |                   ^^^^^^^^^^^^^
...
255 |     pub(crate) fn export_button(&self) -> Option<gtk::Button> {
    |                   ^^^^^^^^^^^^^
...
264 |     pub(crate) fn details_action_bar(&self) -> Option<AkhConnectionDetailsActionBar> {
    |                   ^^^^^^^^^^^^^^^^^^

warning: methods `summary_list` and `schema_summary_host` are never used
   --> src/ui/blueprint/manage_connections/odbc_connection_display/mod.rs:111:19
    |
 63 | impl AkhOdbcConnectionDisplay {
    | ----------------------------- methods in this implementation
...
111 |     pub(crate) fn summary_list(&self) -> &gtk::ListBox {
    |                   ^^^^^^^^^^^^
...
116 |     pub(crate) fn schema_summary_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^^^^^^^^

warning: methods `editor_list` and `dynamic_fields_host` are never used
   --> src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs:165:19
    |
 85 | impl AkhOdbcConnectionEditor {
    | ---------------------------- methods in this implementation
...
165 |     pub(crate) fn editor_list(&self) -> &gtk::ListBox {
    |                   ^^^^^^^^^^^
...
190 |     pub(crate) fn dynamic_fields_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^^^^^^^^

warning: function `build_driver_selector` is never used
   --> src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs:229:15
    |
229 | pub(crate) fn build_driver_selector() -> gtk::ComboBox {
    |               ^^^^^^^^^^^^^^^^^^^^^

warning: method `key` is never used
   --> src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs:741:19
    |
730 | impl ConnectionFieldTemplate {
    | ---------------------------- method in this implementation
...
741 |     pub(crate) fn key(&self) -> &str {
    |                   ^^^

warning: function `build_connection_editor_validation_updater` is never used
   --> src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs:805:15
    |
805 | pub(crate) fn build_connection_editor_validation_updater(
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/manage_connections/schema_editor/mod.rs:228:19
    |
 83 | impl AkhConnectionSchemaEditor {
    | ------------------------------ methods in this implementation
...
228 |     pub(crate) fn title_label(&self) -> String {
    |                   ^^^^^^^^^^^
...
233 |     pub(crate) fn select_all_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^^^^^
...
238 |     pub(crate) fn select_none_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^^^^^^
...
243 |     pub(crate) fn refresh_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^^
...
248 |     pub(crate) fn add_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^
...
253 |     pub(crate) fn list_box(&self) -> &gtk::Box {
    |                   ^^^^^^^^
...
258 |     pub(crate) fn status_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^

warning: methods `title_label`, `header_row`, `action_bar_host`, `import_button`, `add_button`, and `list_box` are never used
   --> src/ui/blueprint/manage_connections/sidebar/mod.rs:151:19
    |
 83 | impl AkhConnectionSidebar {
    | ------------------------- methods in this implementation
...
151 |     pub(crate) fn title_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^
...
156 |     pub(crate) fn header_row(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^
...
161 |     pub(crate) fn action_bar_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^^^^
...
166 |     pub(crate) fn import_button(&self) -> gtk::Button {
    |                   ^^^^^^^^^^^^^
...
177 |     pub(crate) fn add_button(&self) -> gtk::Button {
    |                   ^^^^^^^^^^
...
188 |     pub(crate) fn list_box(&self) -> &gtk::Box {
    |                   ^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs:119:19
    |
 88 | impl AkhSqliteConnectionDisplay {
    | ------------------------------- methods in this implementation
...
119 |     pub(crate) fn summary_list(&self) -> &gtk::ListBox {
    |                   ^^^^^^^^^^^^
...
124 |     pub(crate) fn name_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^
...
129 |     pub(crate) fn description_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^^
...
134 |     pub(crate) fn driver_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^
...
139 |     pub(crate) fn file_path_display(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^^
...
144 |     pub(crate) fn file_size_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^
...
149 |     pub(crate) fn file_size_spinner(&self) -> &gtk::Spinner {
    |                   ^^^^^^^^^^^^^^^^^
...
154 |     pub(crate) fn file_size_error(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^
...
159 |     pub(crate) fn table_list(&self) -> Option<AkhSqliteTableList> {
    |                   ^^^^^^^^^^
...
164 |     pub(crate) fn tables_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^

warning: function `widget_contains_edit_control` is never used
   --> src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs:202:4
    |
202 | fn widget_contains_edit_control(widget: &gtk::Widget) -> bool {
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/manage_connections/sqlite_connection_editor/mod.rs:199:19
    |
106 | impl AkhSqliteConnectionEditor {
    | ------------------------------ methods in this implementation
...
199 |     pub(crate) fn editor_list(&self) -> &gtk::ListBox {
    |                   ^^^^^^^^^^^
...
204 |     pub(crate) fn driver_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^
...
209 |     pub(crate) fn file_path_display(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^^
...
214 |     pub(crate) fn browse_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^
...
219 |     pub(crate) fn metadata_summary(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^
...
224 |     pub(crate) fn file_size_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^
...
229 |     pub(crate) fn file_size_spinner(&self) -> &gtk::Spinner {
    |                   ^^^^^^^^^^^^^^^^^
...
234 |     pub(crate) fn file_size_error(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^
...
239 |     pub(crate) fn tables_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^
...
244 |     pub(crate) fn table_list(&self) -> Option<AkhSqliteTableList> {
    |                   ^^^^^^^^^^
...
283 |     pub(crate) fn update_file_path_display(&self, path: &str) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^
...
288 |     pub(crate) fn update_metadata_label(&self, path: &str) {
    |                   ^^^^^^^^^^^^^^^^^^^^^

warning: methods `heading_label`, `error_label`, `empty_state_label`, `table_grid`, `rows`, and `shows_size_column` are never used
   --> src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs:133:19
    |
 93 | impl AkhSqliteTableList {
    | ----------------------- methods in this implementation
...
133 |     pub(crate) fn heading_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^
...
138 |     pub(crate) fn error_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^
...
143 |     pub(crate) fn empty_state_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^^
...
148 |     pub(crate) fn table_grid(&self) -> &gtk::Grid {
    |                   ^^^^^^^^^^
...
153 |     pub(crate) fn rows(&self) -> Vec<SqliteTableListRowV1> {
    |                   ^^^^
...
158 |     pub(crate) fn shows_size_column(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^

warning: method `value` is never used
  --> src/ui/blueprint/prompt_dialog/mod.rs:30:8
   |
25 | pub(crate) trait PromptWidgetValidity {
   |                  -------------------- method in this trait
...
30 |     fn value(&self) -> String;
   |        ^^^^^

warning: methods `connect_validity_changed` and `connect_content_changed` are never used
  --> src/ui/blueprint/prompt_dialog/mod.rs:76:19
   |
50 | impl PromptWidgetWrapper {
   | ------------------------ methods in this implementation
...
76 |     pub(crate) fn connect_validity_changed<F: Fn(bool) + 'static>(&self, callback: F) {
   |                   ^^^^^^^^^^^^^^^^^^^^^^^^
...
90 |     pub(crate) fn connect_content_changed<F: Fn() + 'static>(&self, callback: F) {
   |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `content`, and `connect_value_changed_listener` are never used
   --> src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs:84:19
    |
 82 | impl AkhDatePromptInput {
    | ----------------------- associated items in this implementation
 83 |     /// Constructs a new date prompt input widget from the supplied config.
 84 |     pub(crate) fn from_config(config: &PromptDateConfig, current_value: Option<&str>) -> Self {
    |                   ^^^^^^^^^^^
...
150 |     pub(crate) fn content(&self) -> &AkhDatePromptInputContent {
    |                   ^^^^^^^
...
165 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `connect_value_changed_listener`, and `apply_date_time_selection` are never used
   --> src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs:92:19
    |
 90 | impl AkhDateTimePromptInput {
    | --------------------------- associated items in this implementation
 91 |     /// Constructs a new date-time prompt input widget from the supplied config.
 92 |     pub(crate) fn from_config(config: &PromptDateTimeConfig, current_value: Option<&str>) -> Self {
    |                   ^^^^^^^^^^^
...
173 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
364 |     pub(super) fn apply_date_time_selection(&self, selection: SelectedDateTime) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: struct `SelectedDateTime` is never constructed
   --> src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs:477:19
    |
477 | pub(super) struct SelectedDateTime {
    |                   ^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `content`, and `connect_value_changed_listener` are never used
   --> src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs:78:19
    |
 76 | impl AkhNumberPromptInput {
    | ------------------------- associated items in this implementation
 77 |     /// Constructs a new number prompt input widget from the supplied config.
 78 |     pub(crate) fn from_config(config: &PromptNumberConfig, current_value: Option<&str>) -> Self {
    |                   ^^^^^^^^^^^
...
150 |     pub(crate) fn content(&self) -> &AkhNumberPromptInputContent {
    |                   ^^^^^^^
...
165 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `content`, and `connect_value_changed_listener` are never used
   --> src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs:80:19
    |
 78 | impl AkhPredefinedValuesPromptInput {
    | ----------------------------------- associated items in this implementation
 79 |     /// Constructs a new predefined-values prompt input widget from the supplied config.
 80 |     pub(crate) fn from_config(
    |                   ^^^^^^^^^^^
...
149 |     pub(crate) fn content(&self) -> &AkhPredefinedValuesPromptInputContent {
    |                   ^^^^^^^
...
164 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `content`, `set_run_report_sensitive`, `update_run_report_sensitivity`, and `validate_all_widgets` are never used
   --> src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs:156:19
    |
124 | impl AkhPromptDialogShell {
    | ------------------------- methods in this implementation
...
156 |     pub(crate) fn content(&self) -> &AkhPromptDialogShellContent {
    |                   ^^^^^^^
...
175 |     pub(crate) fn set_run_report_sensitive(&self, sensitive: bool) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^
...
391 |     fn update_run_report_sensitivity(&self) {
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
418 |     fn validate_all_widgets(&self) -> bool {
    |        ^^^^^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `content`, and `connect_value_changed_listener` are never used
   --> src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs:78:19
    |
 76 | impl AkhStringPromptInput {
    | ------------------------- associated items in this implementation
 77 |     /// Constructs a new string prompt input widget from the supplied config.
 78 |     pub(crate) fn from_config(config: &PromptStringConfig, current_value: Option<&str>) -> Self {
    |                   ^^^^^^^^^^^
...
138 |     pub(crate) fn content(&self) -> &AkhStringPromptInputContent {
    |                   ^^^^^^^
...
156 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `connect_value_changed_listener`, and `apply_time_selection` are never used
   --> src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:80:19
    |
 78 | impl AkhTimePromptInput {
    | ----------------------- associated items in this implementation
 79 |     /// Constructs a new time prompt input widget from the supplied config.
 80 |     pub(crate) fn from_config(config: &PromptTimeConfig, current_value: Option<&str>) -> Self {
    |                   ^^^^^^^^^^^
...
165 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
370 |     pub(super) fn apply_time_selection(&self, time: SelectedTime) {
    |                   ^^^^^^^^^^^^^^^^^^^^

warning: enum `HourStyle` is never used
   --> src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:387:17
    |
387 | pub(super) enum HourStyle {
    |                 ^^^^^^^^^

warning: methods `subtitle_text`, `is_subtitle_visible`, `description_text`, and `is_description_visible` are never used
   --> src/ui/blueprint/rename_item_dialog/mod.rs:117:19
    |
 68 | impl AkhRenameItemDialogContent {
    | ------------------------------- methods in this implementation
...
117 |     pub(crate) fn subtitle_text(&self) -> Option<String> {
    |                   ^^^^^^^^^^^^^
...
126 |     pub(crate) fn is_subtitle_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^
...
146 |     pub(crate) fn description_text(&self) -> Option<String> {
    |                   ^^^^^^^^^^^^^^^^
...
155 |     pub(crate) fn is_description_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^^^^

warning: methods `window`, `content`, and `show` are never used
   --> src/ui/blueprint/rename_item_dialog/mod.rs:240:19
    |
208 | impl AkhRenameItemDialog {
    | ------------------------ methods in this implementation
...
240 |     pub(crate) fn window(&self) -> &gtk::Window {
    |                   ^^^^^^
...
245 |     pub(crate) fn content(&self) -> &AkhRenameItemDialogContent {
    |                   ^^^^^^^
...
271 |     pub(crate) fn show(&self) {
    |                   ^^^^

warning: methods `detail_text`, `explanation_text`, `cancel_button`, `edit_report_button`, and `retry_button` are never used
   --> src/ui/blueprint/workspace_overlay/error_overlay_card/mod.rs:131:19
    |
 70 | impl AkhErrorOverlayCard {
    | ------------------------ methods in this implementation
...
131 |     pub(crate) fn detail_text(&self) -> String {
    |                   ^^^^^^^^^^^
...
136 |     pub(crate) fn explanation_text(&self) -> Option<String> {
    |                   ^^^^^^^^^^^^^^^^
...
145 |     pub(crate) fn cancel_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^
...
150 |     pub(crate) fn edit_report_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^^^^^^
...
155 |     pub(crate) fn retry_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^

warning: methods `batch_execution_token`, `title_label`, `status_label`, `connection_rows`, `query_rows`, and `cancel_button` are never used
   --> src/ui/blueprint/workspace_overlay/running_query_overlay_card/mod.rs:114:19
    |
 71 | impl AkhRunningQueryOverlayCard {
    | ------------------------------- methods in this implementation
...
114 |     pub(crate) fn batch_execution_token(&self) -> u64 {
    |                   ^^^^^^^^^^^^^^^^^^^^^
...
119 |     pub(crate) fn title_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^
...
124 |     pub(crate) fn status_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^
...
129 |     pub(crate) fn connection_rows(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^^^^
...
134 |     pub(crate) fn query_rows(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^
...
139 |     pub(crate) fn cancel_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^

warning: function `init` is never used
  --> src/ui/blueprint_pipeline.rs:13:15
   |
13 | pub(crate) fn init() {
   |               ^^^^

warning: method `without_style` is never used
  --> src/ui/font_style_widget.rs:40:25
   |
27 | impl TextStyleWidgetCapabilities {
   | -------------------------------- method in this implementation
...
40 |     pub(crate) const fn without_style(self) -> Self {
   |                         ^^^^^^^^^^^^^

warning: constant `SQLITE_DRIVER_NAME` is never used
  --> src/ui/manage_connections.rs:40:7
   |
40 | const SQLITE_DRIVER_NAME: &str = "SQLite";
   |       ^^^^^^^^^^^^^^^^^^

warning: constant `DRIVER_MODEL_NAME_COLUMN` is never used
  --> src/ui/manage_connections.rs:42:7
   |
42 | const DRIVER_MODEL_NAME_COLUMN: u32 = 0;
   |       ^^^^^^^^^^^^^^^^^^^^^^^^

warning: constant `DRIVER_MODEL_IS_SEPARATOR_COLUMN` is never used
  --> src/ui/manage_connections.rs:44:7
   |
44 | const DRIVER_MODEL_IS_SEPARATOR_COLUMN: u32 = 1;
   |       ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `should_exclude_connection_field_from_export` is never used
    --> src/ui/manage_connections.rs:1288:4
     |
1288 | fn should_exclude_connection_field_from_export(key: &str) -> bool {
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `profile_field_values` is never used
    --> src/ui/manage_connections.rs:1318:4
     |
1318 | fn profile_field_values(profile: &ConnectionProfile) -> HashMap<String, String> {
     |    ^^^^^^^^^^^^^^^^^^^^

warning: function `update_schema_draft_profile` is never used
    --> src/ui/manage_connections.rs:1422:4
     |
1422 | fn update_schema_draft_profile(
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `reset_discovered_schema_draft` is never used
    --> src/ui/manage_connections.rs:1439:4
     |
1439 | fn reset_discovered_schema_draft(
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `update_schema_tab_visibility` is never used
    --> src/ui/manage_connections.rs:1456:4
     |
1456 | fn update_schema_tab_visibility(
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `driver_is_known_schema_capable` is never used
  --> src/ui/manage_connections/schemas.rs:80:15
   |
80 | pub(super) fn driver_is_known_schema_capable(driver_name: &str) -> bool {
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `build_manager_panel` is never used
   --> src/ui/manage_connections/schemas.rs:143:15
    |
143 | pub(super) fn build_manager_panel(
    |               ^^^^^^^^^^^^^^^^^^^

warning: function `is_sqlite_driver` is never used
  --> src/ui/manage_connections/sqlite.rs:56:15
   |
56 | pub(super) fn is_sqlite_driver(driver_name: &str) -> bool {
   |               ^^^^^^^^^^^^^^^^

warning: function `file_path_field_template` is never used
  --> src/ui/manage_connections/sqlite.rs:61:15
   |
61 | pub(super) fn file_path_field_template(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `attach_file_path_editor_row` is never used
  --> src/ui/manage_connections/sqlite.rs:78:15
   |
78 | pub(super) fn attach_file_path_editor_row(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: struct `ReportEditorQueryDiffV1` is never constructed
  --> src/ui/new_report_dialog.rs:88:19
   |
88 | pub(crate) struct ReportEditorQueryDiffV1 {
   |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: function `compute_report_editor_query_diff` is never used
   --> src/ui/new_report_dialog.rs:102:15
    |
102 | pub(crate) fn compute_report_editor_query_diff(
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `report_queries_match_for_legacy_diff` is never used
   --> src/ui/new_report_dialog.rs:150:4
    |
150 | fn report_queries_match_for_legacy_diff(original: &ReportQuery, current: &ReportQuery) -> bool {
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: variants `ManagePrompts` and `ManageConnections` are never constructed
   --> src/ui/workspace/mod.rs:145:5
    |
135 | pub(crate) enum WorkspaceInput {
    |                 -------------- variants in this enum
...
145 |     ManagePrompts,
    |     ^^^^^^^^^^^^^
146 |     /// Opens the connection manager from the inline error card.
147 |     ManageConnections,
    |     ^^^^^^^^^^^^^^^^^
    |
    = note: `WorkspaceInput` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: function `active_overlay_shows_footer` is never used
    --> src/ui/workspace/mod.rs:1023:4
     |
1023 | fn active_overlay_shows_footer(state: &AppState) -> bool {
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `overlay_headline_visible` is never used
    --> src/ui/workspace/mod.rs:1035:4
     |
1035 | fn overlay_headline_visible(state: &AppState) -> bool {
     |    ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `active_overlay_shows_cancel` is never used
    --> src/ui/workspace/mod.rs:1040:4
     |
1040 | fn active_overlay_shows_cancel(state: &AppState) -> bool {
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `overlay_headline` is never used
    --> src/ui/workspace/mod.rs:1048:4
     |
1048 | fn overlay_headline(state: &AppState) -> String {
     |    ^^^^^^^^^^^^^^^^

warning: function `active_overlay_shows_action` is never used
    --> src/ui/workspace/mod.rs:1127:4
     |
1127 | fn active_overlay_shows_action(state: &AppState, action: ExecutionErrorAction) -> bool {
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `generated_page_layout_for_queries` is never used
   --> src/ui/workspace/page_layout/common/layout_adapter.rs:613:4
    |
613 | fn generated_page_layout_for_queries(query_names: &[String]) -> PageLayoutV1 {
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `query_table_column_text_candidates` is never used
  --> src/ui/workspace/page_layout/common/query_table.rs:56:15
   |
56 | pub(crate) fn query_table_column_text_candidates(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `query_table_column_widths` is never used
  --> src/ui/workspace/page_layout/common/query_table.rs:88:15
   |
88 | pub(crate) fn query_table_column_widths<F>(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `query_table_page_slice_width` is never used
   --> src/ui/workspace/page_layout/common/query_table.rs:236:15
    |
236 | pub(crate) fn query_table_page_slice_width(columns: &[&QueryTableColumnV1]) -> f64 {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `query_table_columns_for_page_slice` is never used
   --> src/ui/workspace/page_layout/common/query_table.rs:244:15
    |
244 | pub(crate) fn query_table_columns_for_page_slice<'a>(
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: struct `QueryTableSliceContextV1` is never constructed
   --> src/ui/workspace/page_layout/common/query_table.rs:307:12
    |
307 | pub struct QueryTableSliceContextV1<'a> {
    |            ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `query_table_slice_context_for_page_index` is never used
   --> src/ui/workspace/page_layout/common/query_table.rs:339:8
    |
339 | pub fn query_table_slice_context_for_page_index<'a>(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `default_query_table_row_height_points` is never used
  --> src/ui/workspace/page_layout/common/query_table_defaults.rs:33:15
   |
33 | pub(crate) fn default_query_table_row_height_points() -> f64 {
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: variants `QueryDelta` and `ThumbnailRetry` are never constructed
  --> src/ui/workspace/page_layout/common/runtime.rs:14:5
   |
12 | pub(crate) enum PageSetRefreshReasonV1 {
   |                 ---------------------- variants in this enum
13 |     /// The report query list changed after an editor apply action.
14 |     QueryDelta,
   |     ^^^^^^^^^^
...
18 |     ThumbnailRetry,
   |     ^^^^^^^^^^^^^^
   |
   = note: `PageSetRefreshReasonV1` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: function `install_report_refresh_invalidation_hooks` is never used
  --> src/ui/workspace/page_layout/common/runtime.rs:39:15
   |
39 | pub(crate) fn install_report_refresh_invalidation_hooks(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `clear_report_refresh_invalidation_hooks` is never used
  --> src/ui/workspace/page_layout/common/runtime.rs:48:15
   |
48 | pub(crate) fn clear_report_refresh_invalidation_hooks() {
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: field `underline` is never read
  --> src/ui/workspace/page_layout/common/text_layout.rs:24:16
   |
10 | pub(crate) struct PangoTextLayoutSpec {
   |                   ------------------- field in this struct
...
24 |     pub(crate) underline: bool,
   |                ^^^^^^^^^
   |
   = note: `PangoTextLayoutSpec` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: constant `HANDLE_SIZE_PX` is never used
  --> src/ui/workspace/page_layout/editor/mod.rs:70:7
   |
70 | const HANDLE_SIZE_PX: f64 = 8.0;
   |       ^^^^^^^^^^^^^^

warning: constant `CONTINUATION_PAGE_GAP_PX` is never used
  --> src/ui/workspace/page_layout/editor/mod.rs:77:7
   |
77 | const CONTINUATION_PAGE_GAP_PX: f64 = 28.0;
   |       ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `set_current_date_snapshot` is never used
    --> src/ui/workspace/page_layout/editor/mod.rs:1301:4
     |
1301 | fn set_current_date_snapshot(
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `text_frame_layout_spec` is never used
   --> src/ui/workspace/page_layout/editor/canvas.rs:853:4
    |
853 | fn text_frame_layout_spec(
    |    ^^^^^^^^^^^^^^^^^^^^^^

warning: variants `Touchscreen` and `Trackpad` are never constructed
  --> src/ui/workspace/page_layout/editor/input.rs:35:5
   |
30 | pub(crate) enum EditorInputProfile {
   |                 ------------------ variants in this enum
...
35 |     Touchscreen,
   |     ^^^^^^^^^^^
36 |     /// A future multi-touch trackpad-oriented control path.
37 |     Trackpad,
   |     ^^^^^^^^
   |
   = note: `EditorInputProfile` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: function `build_warning_window` is never used
  --> src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs:99:4
   |
99 | fn build_warning_window(parent: &gtk::Window, title: &str) -> gtk::Window {
   |    ^^^^^^^^^^^^^^^^^^^^

warning: methods `anchor` and `scope` are never used
   --> src/ui/workspace/page_layout/editor/selection.rs:101:19
    |
 82 | impl SelectionStateV1 {
    | --------------------- methods in this implementation
...
101 |     pub(crate) fn anchor(&self) -> Option<&SelectionTargetV1> {
    |                   ^^^^^^
...
106 |     pub(crate) fn scope(&self) -> Option<&SelectionScopeV1> {
    |                   ^^^^^

warning: methods `is_mixed`, `exact_value`, and `placeholder_text` are never used
   --> src/ui/workspace/page_layout/editor/selection.rs:216:19
    |
214 | impl<T> SelectionPropertyStateV1<T> {
    | ----------------------------------- methods in this implementation
215 |     /// Returns whether the property state represents mixed values.
216 |     pub(crate) fn is_mixed(&self) -> bool {
    |                   ^^^^^^^^
...
221 |     pub(crate) fn exact_value(&self) -> Option<&T> {
    |                   ^^^^^^^^^^^
...
229 |     pub(crate) fn placeholder_text(&self) -> Option<&'static str> {
    |                   ^^^^^^^^^^^^^^^^

warning: function `apply_value_to_supported_items` is never used
   --> src/ui/workspace/page_layout/editor/selection.rs:259:15
    |
259 | pub(crate) fn apply_value_to_supported_items<T: Clone>(values: &mut [Option<T>], next: T) {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: variant `ExpandCollapse` is never constructed
  --> src/ui/workspace/page_layout/editor/widget_tree.rs:88:5
   |
80 | pub(crate) enum TreeRowKindV1 {
   |                 ------------- variant in this enum
...
88 |     ExpandCollapse,
   |     ^^^^^^^^^^^^^^
   |
   = note: `TreeRowKindV1` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: function `query_table_child_breadcrumb_label` is never used
   --> src/ui/workspace/page_layout/editor/widgets/query_table/child.rs:292:15
    |
292 | pub(crate) fn query_table_child_breadcrumb_label(kind: &QueryTableChildKindV1) -> gtk::Label {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: associated function `new` is never used
  --> src/ui/workspace/page_layout/renderer/pdf.rs:35:19
   |
33 | impl PdfExportError {
   | ------------------- associated function in this implementation
34 |     /// Creates a new export error with the supplied message.
35 |     pub(crate) fn new(message: impl Into<String>) -> Self {
   |                   ^^^

warning: function `render_page_result_to_preview_widget` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:267:15
    |
267 | pub(crate) fn render_page_result_to_preview_widget(result: &PageRenderResultV1) -> gtk::Widget {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `render_page_result_to_preview_cairo` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:400:15
    |
400 | pub(crate) fn render_page_result_to_preview_cairo(
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `draw_page_result_background` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:415:4
    |
415 | fn draw_page_result_background(
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `draw_page_result_border` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:436:4
    |
436 | fn draw_page_result_border(context: &gtk::cairo::Context, page_width: f64, page_height: f64) {
    |    ^^^^^^^^^^^^^^^^^^^^^^^

warning: function `draw_page_result_label` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:443:4
    |
443 | fn draw_page_result_label(context: &gtk::cairo::Context, label: &str, page_height: f64) {
    |    ^^^^^^^^^^^^^^^^^^^^^^

warning: function `replay_page_render_operations` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:456:4
    |
456 | fn replay_page_render_operations(
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `report_title`, `report_file_path`, `assets`, and `attachments` are never used
   --> src/ui/workspace/page_layout/renderer/render_context.rs:125:12
    |
 45 | impl PageRenderContextV1 {
    | ------------------------ methods in this implementation
...
125 |     pub fn report_title(&self) -> &str {
    |            ^^^^^^^^^^^^
...
130 |     pub fn report_file_path(&self) -> Option<&std::path::Path> {
    |            ^^^^^^^^^^^^^^^^
...
135 |     pub fn assets(&self) -> &ReportAssetsV1 {
    |            ^^^^^^
...
140 |     pub fn attachments(&self) -> &ReportAttachmentsV1 {
    |            ^^^^^^^^^^^

warning: function `page_render_page_for_target` is never used
   --> src/ui/workspace/page_layout/renderer/render_plan.rs:242:8
    |
242 | pub fn page_render_page_for_target<'a>(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `page_render_target_label` is never used
   --> src/ui/workspace/page_layout/renderer/render_plan.rs:278:8
    |
278 | pub fn page_render_target_label(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `render_plan_context_for_target` is never used
   --> src/ui/workspace/page_layout/renderer/render_plan.rs:308:8
    |
308 | pub fn render_plan_context_for_target(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `render_plan_contexts_in_render_order` is never used
   --> src/ui/workspace/page_layout/renderer/render_plan.rs:331:8
    |
331 | pub fn render_plan_contexts_in_render_order(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: fields `page_target`, `page_id`, `page_index`, `page_role`, `page_bounds`, and `widget_count` are never read
  --> src/ui/workspace/page_layout/renderer/render_result.rs:18:9
   |
16 | pub struct PageRenderResultV1 {
   |            ------------------ fields in this struct
17 |     /// The page target that was rendered.
18 |     pub page_target: PageRenderTargetV1,
   |         ^^^^^^^^^^^
19 |     /// The page ID that was rendered.
20 |     pub page_id: String,
   |         ^^^^^^^
21 |     /// The page index that was rendered.
22 |     pub page_index: usize,
   |         ^^^^^^^^^^
23 |     /// The page role within a horizontal continuation sequence.
24 |     pub page_role: PageRenderPageRoleV1,
   |         ^^^^^^^^^
...
30 |     pub page_bounds: RectV1,
   |         ^^^^^^^^^^^
31 |     /// The number of widgets rendered on this page.
32 |     pub widget_count: usize,
   |         ^^^^^^^^^^^^
   |
   = note: `PageRenderResultV1` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: methods `page_target`, `display_label`, `page_setup`, and `page_bounds` are never used
  --> src/ui/workspace/page_layout/renderer/render_result.rs:67:12
   |
37 | impl PageRenderResultV1 {
   | ----------------------- methods in this implementation
...
67 |     pub fn page_target(&self) -> &PageRenderTargetV1 {
   |            ^^^^^^^^^^^
...
72 |     pub fn display_label(&self) -> &str {
   |            ^^^^^^^^^^^^^
...
77 |     pub fn page_setup(&self) -> &PageSetupV1 {
   |            ^^^^^^^^^^
...
82 |     pub fn page_bounds(&self) -> &RectV1 {
   |            ^^^^^^^^^^^

warning: function `page_render_results_for_plan` is never used
   --> src/ui/workspace/page_layout/renderer/render_result.rs:101:8
    |
101 | pub fn page_render_results_for_plan(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `is_primary` and `is_continuation` are never used
  --> src/ui/workspace/page_layout/renderer/render_target.rs:35:12
   |
24 | impl PageRenderTargetV1 {
   | ----------------------- methods in this implementation
...
35 |     pub fn is_primary(&self) -> bool {
   |            ^^^^^^^^^^
...
40 |     pub fn is_continuation(&self) -> bool {
   |            ^^^^^^^^^^^^^^^

warning: function `page_render_target_display_label` is never used
  --> src/ui/workspace/page_layout/renderer/render_target.rs:78:8
   |
78 | pub fn page_render_target_display_label(
   |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `continuation_index_to_label` is never used
  --> src/ui/workspace/page_layout/renderer/render_target.rs:95:4
   |
95 | fn continuation_index_to_label(index: usize) -> String {
   |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `page_render_page_for_target` is never used
   --> src/ui/workspace/page_layout/renderer/render_target.rs:158:8
    |
158 | pub fn page_render_page_for_target<'a>(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `page_render_continuation_count` is never used
   --> src/ui/workspace/page_layout/renderer/render_target.rs:284:8
    |
284 | pub fn page_render_continuation_count(plan: &PageRenderPlanV1, page_id: &str) -> usize {
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `page_render_target_exists` is never used
   --> src/ui/workspace/page_layout/renderer/render_target.rs:300:8
    |
300 | pub fn page_render_target_exists(plan: &PageRenderPlanV1, target: &PageRenderTargetV1) -> bool {
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `validate_page_render_target` is never used
   --> src/ui/workspace/page_layout/renderer/render_target.rs:337:8
    |
337 | pub fn validate_page_render_target(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: struct `DummyWidgetRendererV1` is never constructed
  --> src/ui/workspace/page_layout/renderer/tests.rs:24:19
   |
24 | pub(crate) struct DummyWidgetRendererV1;
   |                   ^^^^^^^^^^^^^^^^^^^^^

warning: function `apply_placeholder_page_tile_state` is never used
   --> src/ui/workspace/page_layout/renderer/viewer_card.rs:167:15
    |
167 | pub(crate) fn apply_placeholder_page_tile_state(
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `clear_selection_keep_focus` is never used
  --> src/ui/workspace/page_layout/renderer/viewer_selection.rs:82:15
   |
82 | pub(crate) fn clear_selection_keep_focus(state: &mut PreviewCanvasStateV1) {
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: fields `scroll_x` and `scroll_y` are never read
  --> src/ui/workspace/page_layout/renderer/viewer_state.rs:59:16
   |
56 | pub(crate) struct PreviewViewportStateV1 {
   |                   ---------------------- fields in this struct
...
59 |     pub(crate) scroll_x: f64,
   |                ^^^^^^^^
60 |     pub(crate) scroll_y: f64,
   |                ^^^^^^^^
   |
   = note: `PreviewViewportStateV1` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: method `insert` is never used
  --> src/ui/workspace/page_layout/renderer/widget_dispatch.rs:83:12
   |
69 | impl PageRenderableWidgetRegistryV1 {
   | ----------------------------------- method in this implementation
...
83 |     pub fn insert(
   |            ^^^^^^

warning: methods `set_clip_rect` and `operation_count` are never used
  --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:43:8
   |
37 | pub trait PageRenderDrawSinkV1 {
   |           -------------------- methods in this trait
...
43 |     fn set_clip_rect(&mut self, rect: RectV1);
   |        ^^^^^^^^^^^^^
...
92 |     fn operation_count(&self) -> usize;
   |        ^^^^^^^^^^^^^^^

warning: variant `ClipRect` is never constructed
   --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:172:5
    |
170 | pub enum PageRenderDrawOperationV1 {
    |          ------------------------- variant in this enum
171 |     /// A clipping region was set.
172 |     ClipRect(RectV1),
    |     ^^^^^^^^
    |
    = note: `PageRenderDrawOperationV1` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: struct `DummyWidgetV1` is never constructed
   --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:210:12
    |
210 | pub struct DummyWidgetV1 {
    |            ^^^^^^^^^^^^^

warning: associated function `new` is never used
   --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:217:12
    |
215 | impl DummyWidgetV1 {
    | ------------------ associated function in this implementation
216 |     /// Creates a new dummy widget with the specified text.
217 |     pub fn new(text: impl Into<String>) -> Self {
    |            ^^^

warning: multiple methods are never used
   --> src/ui/workspace/page_layout/renderer/widget_slice_context.rs:78:12
    |
 26 | impl PageRenderWidgetSliceContextV1 {
    | ----------------------------------- methods in this implementation
...
 78 |     pub fn widget_object_id(&self) -> &str {
    |            ^^^^^^^^^^^^^^^^
...
 88 |     pub fn column_slice_count(&self) -> usize {
    |            ^^^^^^^^^^^^^^^^^^
...
 98 |     pub fn row_slice_count(&self) -> usize {
    |            ^^^^^^^^^^^^^^^
...
103 |     pub fn is_primary_column_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^^^^^^^^
...
108 |     pub fn is_primary_row_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^^^^^
...
113 |     pub fn is_primary_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^
...
118 |     pub fn is_continuation_column_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
123 |     pub fn is_continuation_row_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^^^^^^^^^^
...
128 |     pub fn is_continuation_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^^^^^^

warning: constant `QUERY_ROW_LABEL_CHARACTER_BUDGET` is never used
  --> src/ui/workspace/query_execution_card.rs:11:7
   |
11 | const QUERY_ROW_LABEL_CHARACTER_BUDGET: usize = 48;
   |       ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: manual implementation of `.is_multiple_of()`
   --> src/akh_wrapper/checksum.rs:233:8
    |
233 |     if bytes.len() % 64 != 0 {
    |        ^^^^^^^^^^^^^^^^^^^^^ help: replace with: `!bytes.len().is_multiple_of(64)`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#manual_is_multiple_of
    = note: `#[warn(clippy::manual_is_multiple_of)]` on by default

warning: manually reimplementing `div_ceil`
   --> src/akh_wrapper/checksum.rs:481:26
    |
481 |     let payload_offset = ((header_recovery_end + 4095) / 4096) * 4096;
    |                          ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ help: consider using `.div_ceil()`: `header_recovery_end.div_ceil(4096)`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#manual_div_ceil
    = note: `#[warn(clippy::manual_div_ceil)]` on by default

warning: this `if` statement can be collapsed
  --> src/akh_wrapper/read.rs:95:5
   |
95 | /     if let Ok(header) = decode_header_v1(header_bytes) {
96 | |         if hash_header_v1(&header) == footer.header_hash {
97 | |             return Ok((header, false));
98 | |         }
99 | |     }
   | |_____^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
   = note: `#[warn(clippy::collapsible_if)]` on by default
help: collapse nested if block
   |
95 ~     if let Ok(header) = decode_header_v1(header_bytes)
96 ~         && hash_header_v1(&header) == footer.header_hash {
97 |             return Ok((header, false));
98 ~         }
   |

warning: unnecessary `if let` since only the `Some` variant of the iterator element is used
  --> src/akh_wrapper/reed_solomon.rs:75:5
   |
75 | /     for shard in shards.iter() {
76 | |         if let Some(bytes) = shard {
77 | |             if bytes.len() != shard_size {
78 | |                 return Err(crate::akh_wrapper::WrapperError::CorruptBeyondRecovery);
...  |
81 | |     }
   | |_____^
   |
help: try `.flatten()` and remove the `if let` statement in the for loop
  --> src/akh_wrapper/reed_solomon.rs:76:9
   |
76 | /         if let Some(bytes) = shard {
77 | |             if bytes.len() != shard_size {
78 | |                 return Err(crate::akh_wrapper::WrapperError::CorruptBeyondRecovery);
79 | |             }
80 | |         }
   | |_________^
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#manual_flatten
   = note: `#[warn(clippy::manual_flatten)]` on by default
help: try
   |
75 ~     for bytes in shards.iter().flatten() {
76 +         if bytes.len() != shard_size {
77 +             return Err(crate::akh_wrapper::WrapperError::CorruptBeyondRecovery);
78 +         }
79 +     }
   |

warning: this `if` statement can be collapsed
  --> src/akh_wrapper/reed_solomon.rs:76:9
   |
76 | /         if let Some(bytes) = shard {
77 | |             if bytes.len() != shard_size {
78 | |                 return Err(crate::akh_wrapper::WrapperError::CorruptBeyondRecovery);
79 | |             }
80 | |         }
   | |_________^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
   |
76 ~         if let Some(bytes) = shard
77 ~             && bytes.len() != shard_size {
78 |                 return Err(crate::akh_wrapper::WrapperError::CorruptBeyondRecovery);
79 ~             }
   |

warning: this `if` can be collapsed into the outer `match`
    --> src/app.rs:2005:17
     |
2005 | /                 if self.state.has_active_report() {
2006 | |                     show_zoom_dialog(
2007 | |                         &self.shell_root_window(),
2008 | |                         self.state.active_zoom_percent(),
2009 | |                         sender.input_sender().clone(),
2010 | |                     );
2011 | |                 }
     | |_________________^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_match
     = note: `#[warn(clippy::collapsible_match)]` on by default
help: collapse nested if block
     |
2004 ~             ShellCommand::Zoom
2005 ~                 if self.state.has_active_report() => {
2006 |                     show_zoom_dialog(
 ...
2010 |                     );
2011 ~                 }
     |

warning: this function has too many arguments (8/7)
    --> src/app.rs:2733:5
     |
2733 | /     fn reconcile_page_sets_for_query_changes(
2734 | |         &mut self,
2735 | |         report_id: u64,
2736 | |         old_queries: &[ReportQuery],
...    |
2741 | |         report_file_path: Option<&Path>,
2742 | |     ) {
     | |_____^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments
     = note: `#[warn(clippy::too_many_arguments)]` on by default

warning: this function has too many arguments (9/7)
    --> src/app.rs:4226:1
     |
4226 | / fn apply_batch_failure_policy_to_view_model(
4227 | |     report_queries: &[ReportQuery],
4228 | |     pending_execution_batches: &mut HashMap<(u64, u64, String), VecDeque<usize>>,
4229 | |     query_execution_batch_state: &mut Option<QueryExecutionBatchViewModelV1>,
...    |
4235 | |     message: &str,
4236 | | ) -> bool {
     | |_________^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: the borrowed expression implements the required traits
    --> src/app.rs:4866:23
     |
4866 |   ...   .with_message(&format!(
     |  _____________________^
4867 | | ...       "Query \"{query_name}\" was created to use connection \"{connection_name}\". That connect...
4868 | | ...   ))
     | |_______^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrows_for_generic_args
     = note: `#[warn(clippy::needless_borrows_for_generic_args)]` on by default
help: change this to
     |
4866 ~         .with_message(format!(
4867 +             "Query \"{query_name}\" was created to use connection \"{connection_name}\". That connection is not available. Do you still want to load the report?"
4868 ~         ))
     |

warning: the borrowed expression implements the required traits
    --> src/app.rs:4869:29
     |
4869 |         .with_cancel_button(&trc("report_open.missing_connection.cancel", "Cancel"), || {
     |                             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ help: change this to: `trc("report_open.missing_connection.cancel", "Cancel")`
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrows_for_generic_args

warning: the borrowed expression implements the required traits
    --> src/app.rs:4872:30
     |
4872 | ...imary_button(&trc("report_open.missing_connection.load_report", "Load Report"), move || {
     |                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ help: change this to: `trc("report_open.missing_connection.load_report", "Load Report")`
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrows_for_generic_args

warning: this `impl` can be derived
  --> src/app_settings.rs:37:1
   |
37 | / impl Default for AppSettings {
38 | |     fn default() -> Self {
39 | |         Self {
40 | |             reports: ReportsSettings::default(),
...  |
48 | | }
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
   = note: `#[warn(clippy::derivable_impls)]` on by default
help: replace the manual implementation with a derive attribute
   |
22 + #[derive(Default)]
23 | pub(crate) struct AppSettings {
   |

warning: this `impl` can be derived
  --> src/app_settings.rs:58:1
   |
58 | / impl Default for ReportsSettings {
59 | |     fn default() -> Self {
60 | |         Self {
61 | |             default_author: AuthorSettings::default(),
...  |
64 | | }
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute
   |
53 + #[derive(Default)]
54 | pub(crate) struct ReportsSettings {
   |

warning: this `impl` can be derived
  --> src/app_settings.rs:76:1
   |
76 | / impl Default for AuthorSettings {
77 | |     fn default() -> Self {
78 | |         Self {
79 | |             name: String::new(),
...  |
83 | | }
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute
   |
69 + #[derive(Default)]
70 | pub(crate) struct AuthorSettings {
   |

warning: this `impl` can be derived
  --> src/app_settings.rs:93:1
   |
93 | / impl Default for ViewSettings {
94 | |     fn default() -> Self {
95 | |         Self {
96 | |             table_layout: TableLayoutSettings::default(),
...  |
99 | | }
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute
   |
88 + #[derive(Default)]
89 | pub(crate) struct ViewSettings {
   |

warning: this `impl` can be derived
   --> src/app_settings.rs:158:1
    |
158 | / impl Default for TableMinimapMode {
159 | |     fn default() -> Self {
160 | |         Self::Simplified
161 | |     }
162 | | }
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute and mark the default variant
    |
151 + #[derive(Default)]
152 | pub(crate) enum TableMinimapMode {
153 |     /// Show a vertical-only overview where the highlighted viewport is always full width.
154 ~     #[default]
155 ~     Simplified,
    |

warning: this `impl` can be derived
   --> src/app_settings.rs:174:1
    |
174 | / impl Default for TableTextStylePreference {
175 | |     fn default() -> Self {
176 | |         Self {
177 | |             enabled: false,
...   |
181 | | }
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute
    |
167 + #[derive(Default)]
168 | pub(crate) struct TableTextStylePreference {
    |

warning: this `impl` can be derived
   --> src/app_settings.rs:230:1
    |
230 | / impl Default for NullDisplayMode {
231 | |     fn default() -> Self {
232 | |         Self::LiteralNull
233 | |     }
234 | | }
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute and mark the default variant
    |
223 + #[derive(Default)]
224 | pub(crate) enum NullDisplayMode {
225 |     /// Render null values as the literal text NULL.
226 ~     #[default]
227 ~     LiteralNull,
    |

warning: this `impl` can be derived
   --> src/app_settings.rs:250:1
    |
250 | / impl Default for FileSettings {
251 | |     fn default() -> Self {
252 | |         Self {
253 | |             last_open_report_dir: None,
...   |
259 | | }
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute
    |
239 + #[derive(Default)]
240 | pub(crate) struct FileSettings {
    |

warning: this `impl` can be derived
   --> src/app_settings.rs:380:1
    |
380 | / impl Default for DesktopIntegrationSettings {
381 | |     fn default() -> Self {
382 | |         Self {
383 | |             last_ran_utc: None,
...   |
388 | | }
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute
    |
371 + #[derive(Default)]
372 | pub(crate) struct DesktopIntegrationSettings {
    |

warning: unneeded `return` statement
   --> src/export/dialog.rs:106:21
    |
106 |                     return;
    |                     ^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_return
    = note: `#[warn(clippy::needless_return)]` on by default
help: remove `return`
    |
105 -                 crate::ui::blueprint::export_dialog::ExportTargetValidationOutcome::Invalid(_) => {
106 -                     return;
105 +                 crate::ui::blueprint::export_dialog::ExportTargetValidationOutcome::Invalid(_) => {
    |

warning: the borrowed expression implements the required traits
  --> src/export/xlsx/writer.rs:34:23
   |
34 |             .set_name(&unique_sheet_name(worksheets, index))
   |                       ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ help: change this to: `unique_sheet_name(worksheets, index)`
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrows_for_generic_args

warning: clamp-like pattern without using clamp function
   --> src/image_support.rs:300:25
    |
300 |               let scale = (frame_width / intrinsic_width)
    |  _________________________^
301 | |                 .min(frame_height / intrinsic_height)
302 | |                 .min(1.0)
303 | |                 .max(0.0);
    | |_________________________^
    |
    = note: clamp will panic if max < min, min.is_nan(), or max.is_nan()
    = note: clamp returns NaN if the input is NaN
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#manual_clamp
    = note: `#[warn(clippy::manual_clamp)]` on by default
help: replace with clamp
    |
300 ~             let scale = (frame_width / intrinsic_width)
301 ~                 .min(frame_height / intrinsic_height).clamp(0.0, 1.0);
    |

warning: this `if` statement can be collapsed
   --> src/import/iqd/mod.rs:104:17
    |
104 | /                 if let Some((_ordinal, column_name)) = value.split_once(',') {
105 | |                     if let Some(column_name) = non_empty(column_name) {
106 | |                         document.columns.push(column_name);
107 | |                     }
108 | |                 }
    | |_________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
104 ~                 if let Some((_ordinal, column_name)) = value.split_once(',')
105 ~                     && let Some(column_name) = non_empty(column_name) {
106 |                         document.columns.push(column_name);
107 ~                     }
    |

warning: this function has too many arguments (8/7)
   --> src/query_execution/connection_manager.rs:222:5
    |
222 | /     pub(crate) fn enqueue_report_execution_with_timeout(
223 | |         &self,
224 | |         report_id: u64,
225 | |         execution_token: u64,
...   |
230 | |         timeout: Duration,
231 | |     ) -> Receiver<ReportExecutionEvent> {
    | |_______________________________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/query_execution/connection_manager.rs:922:5
    |
922 | /     fn execute_connected(
923 | |         &mut self,
924 | |         connection_profile: &ConnectionProfile,
925 | |         query: &ExecutableQuery,
...   |
930 | |         query_index: usize,
931 | |     ) -> Result<usize, String> {
    | |______________________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this `if` statement can be collapsed
  --> src/report_storage.rs:23:13
   |
23 | /             if let PageObjectKindV1::ImageFrame(image_frame) = &object.kind {
24 | |                 if let ImageSourceV1::Embedded { attachment_hash } = &image_frame.source {
25 | |                     referenced_hashes.push(attachment_hash.clone());
26 | |                 }
27 | |             }
   | |_____________^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
   |
23 ~             if let PageObjectKindV1::ImageFrame(image_frame) = &object.kind
24 ~                 && let ImageSourceV1::Embedded { attachment_hash } = &image_frame.source {
25 |                     referenced_hashes.push(attachment_hash.clone());
26 ~                 }
   |

warning: this `if` statement can be collapsed
   --> src/sql_completion/mod.rs:138:9
    |
138 | /         if let Some(cached_metadata) = self.entries.get(&connection_id) {
139 | |             if cached_metadata.loaded_at.elapsed() <= self.ttl {
140 | |                 return Ok(cached_metadata.metadata.clone());
141 | |             }
142 | |         }
    | |_________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
138 ~         if let Some(cached_metadata) = self.entries.get(&connection_id)
139 ~             && cached_metadata.loaded_at.elapsed() <= self.ttl {
140 |                 return Ok(cached_metadata.metadata.clone());
141 ~             }
    |

warning: this `if` statement can be collapsed
   --> src/sql_completion/mod.rs:769:9
    |
769 | /         if window[0].eq_ignore_ascii_case("with") || window[0].ends_with(',') {
770 | |             if !window[1].eq_ignore_ascii_case("recursive") {
771 | |                 ctes.push(window[1].trim_end_matches(',').to_string());
772 | |             }
773 | |         }
    | |_________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
769 ~         if (window[0].eq_ignore_ascii_case("with") || window[0].ends_with(',')) {
770 ~             && !window[1].eq_ignore_ascii_case("recursive") {
771 |                 ctes.push(window[1].trim_end_matches(',').to_string());
772 ~             }
    |

warning: this `if` statement can be collapsed
   --> src/state/app_state.rs:396:9
    |
396 | /         if let Some(active_report) = self.active_report_mut() {
397 | |             if active_report.report.layout != layout {
398 | |                 active_report.report.layout = layout;
399 | |                 active_report.mark_model_dirty();
400 | |             }
401 | |         }
    | |_________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
396 ~         if let Some(active_report) = self.active_report_mut()
397 ~             && active_report.report.layout != layout {
398 |                 active_report.report.layout = layout;
399 |                 active_report.mark_model_dirty();
400 ~             }
    |

warning: this `impl` can be derived
   --> src/state/app_state.rs:405:1
    |
405 | / impl Default for AppState {
406 | |     fn default() -> Self {
407 | |         Self {
408 | |             ui: UiState::default(),
...   |
418 | | }
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute
    |
 17 + #[derive(Default)]
 18 | pub(crate) struct AppState {
    |

warning: field assignment outside of initializer for an instance created with Default::default()
  --> src/state/default_page_report.rs:19:5
   |
19 |     layout.page_setup = PageSetupV1::default_letter_portrait();
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
note: consider initializing the variable with `state::report_layout::PageLayoutV1 { page_setup: PageSetupV1::default_letter_portrait(), page_definitions: vec![PageDefinitionV1::new_default(
              "page-1".to_string(),
              "Page 1".to_string(),
          )], ..Default::default() }` and removing relevant reassignments
  --> src/state/default_page_report.rs:18:5
   |
18 |     let mut layout = PageLayoutV1::default();
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#field_reassign_with_default
   = note: `#[warn(clippy::field_reassign_with_default)]` on by default

warning: field assignment outside of initializer for an instance created with Default::default()
   --> src/state/default_page_report.rs:112:5
    |
112 |     layout.page_setup = PageSetupV1::default_letter_portrait();
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
note: consider initializing the variable with `state::report_layout::PageLayoutV1 { page_setup: PageSetupV1::default_letter_portrait(), ..Default::default() }` and removing relevant reassignments
   --> src/state/default_page_report.rs:111:5
    |
111 |     let mut layout = PageLayoutV1::default();
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#field_reassign_with_default

warning: this `if` statement can be collapsed
  --> src/state/report_layout.rs:11:9
   |
11 | /         if let PageObjectKindV1::ImageFrame(image_frame) = &object.kind {
12 | |             if let ImageSourceV1::Embedded { attachment_hash } = &image_frame.source {
13 | |                 hashes.push(attachment_hash.clone());
14 | |             }
15 | |         }
   | |_________^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
   |
11 ~         if let PageObjectKindV1::ImageFrame(image_frame) = &object.kind
12 ~             && let ImageSourceV1::Embedded { attachment_hash } = &image_frame.source {
13 |                 hashes.push(attachment_hash.clone());
14 ~             }
   |

warning: this `impl` can be derived
  --> src/state/report_layout.rs:30:1
   |
30 | / impl Default for ReportLayout {
31 | |     fn default() -> Self {
32 | |         Self::Table
33 | |     }
34 | | }
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute and mark the default variant
   |
23 + #[derive(Default)]
24 | pub(crate) enum ReportLayout {
25 |     /// Shows the report as one scrollable spreadsheet-style data table.
26 ~     #[default]
27 ~     Table,
   |

warning: this `impl` can be derived
   --> src/state/report_layout.rs:823:1
    |
823 | / impl Default for PaperSizeV1 {
824 | |     fn default() -> Self {
825 | |         Self::Letter
826 | |     }
827 | | }
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute and mark the default variant
    |
801 + #[derive(Default)]
802 | pub(crate) enum PaperSizeV1 {
803 |     /// US Letter, 8.5 by 11 inches.
804 ~     #[default]
805 ~     Letter,
    |

warning: this `impl` can be derived
   --> src/state/report_layout.rs:957:1
    |
957 | / impl Default for ImageFitModeV1 {
958 | |     fn default() -> Self {
959 | |         Self::Contain
960 | |     }
961 | | }
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute and mark the default variant
    |
946 + #[derive(Default)]
947 | pub(crate) enum ImageFitModeV1 {
948 |     /// Leaves the image at its intrinsic size.
...
952 |     /// Scales the image to fit fully within the frame without cropping.
953 ~     #[default]
954 ~     Contain,
    |

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/alert_dialog/mod.rs:33:15
   |
33 |     callback: Rc<RefCell<Option<Box<dyn Fn()>>>>,
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity
   = note: `#[warn(clippy::type_complexity)]` on by default

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/alert_dialog/mod.rs:46:23
   |
46 |         let callback: Rc<RefCell<Option<Box<dyn Fn()>>>> = Rc::new(RefCell::new(None));
   |                       ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/alert_dialog/mod.rs:72:23
   |
72 |         let callback: Rc<RefCell<Option<Box<dyn Fn()>>>> = Rc::new(RefCell::new(None));
   |                       ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/discard_dialog/mod.rs:34:15
   |
34 |     callback: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/blueprint/discard_dialog/mod.rs:255:22
    |
255 |     cancel_callback: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
    |                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/blueprint/discard_dialog/mod.rs:257:23
    |
257 |     discard_callback: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
    |                       ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/blueprint/discard_dialog/mod.rs:259:20
    |
259 |     save_callback: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
    |                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: returning the result of a `let` binding from a block
   --> src/ui/blueprint/discard_dialog/mod.rs:312:9
    |
303 | /         let dialog = Self {
304 | |             window,
305 | |             content,
306 | |             esc_closable,
...   |
310 | |             save_callback,
311 | |         };
    | |__________- unnecessary `let` binding
312 |           dialog
    |           ^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#let_and_return
    = note: `#[warn(clippy::let_and_return)]` on by default
help: return the expression directly
    |
303 ~         
304 ~         Self {
305 +             window,
306 +             content,
307 +             esc_closable,
308 +             escape_key_ctl_opt: key_controller,
309 +             cancel_callback,
310 +             discard_callback,
311 +             save_callback,
312 +         }
    |

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/error_dialog/mod.rs:26:21
   |
26 |     close_callback: &std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
   |                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/blueprint/error_dialog/mod.rs:211:21
    |
211 |     close_callback: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,
    |                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs:142:31
    |
142 |     suffix_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
    |                               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs:143:33
    |
143 |     settings_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(ExportPanelSettings)>>>>,
    |                                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs:144:33
    |
144 |     validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
    |                                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs:82:31
   |
82 |     suffix_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
   |                               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs:83:33
   |
83 |     settings_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(ExportPanelSettings)>>>>,
   |                                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs:84:33
   |
84 |     validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
   |                                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: needless call to `as_bytes`
   --> src/ui/blueprint/export_dialog/mod.rs:824:8
    |
824 |     if trimmed.as_bytes().len() > MAX_EXPORT_FILENAME_BYTES {
    |        ^^^^^^^^^^^^^^^^^^^^^^^^ help: `len()` can be called directly on strings: `trimmed.len()`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_as_bytes
    = note: `#[warn(clippy::needless_as_bytes)]` on by default

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:33:32
   |
33 |         pub on_export_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:35:31
   |
35 |         pub on_clone_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |                               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:37:32
   |
37 |         pub on_edit_requested: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:39:32
   |
39 |         pub on_delete_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: this `if` statement can be collapsed
   --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:138:17
    |
138 | /                 if let Some(callback) = on_export_clicked.borrow().as_ref() {
139 | |                     if let Some(profile) = profile.borrow().as_ref().cloned() {
140 | |                         callback(profile);
141 | |                     }
142 | |                 }
    | |_________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
138 ~                 if let Some(callback) = on_export_clicked.borrow().as_ref()
139 ~                     && let Some(profile) = profile.borrow().as_ref().cloned() {
140 |                         callback(profile);
141 ~                     }
    |

warning: this `if` statement can be collapsed
   --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:150:17
    |
150 | /                 if let Some(callback) = on_clone_clicked.borrow().as_ref() {
151 | |                     if let Some(profile) = profile.borrow().as_ref().cloned() {
152 | |                         callback(profile);
153 | |                     }
154 | |                 }
    | |_________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
150 ~                 if let Some(callback) = on_clone_clicked.borrow().as_ref()
151 ~                     && let Some(profile) = profile.borrow().as_ref().cloned() {
152 |                         callback(profile);
153 ~                     }
    |

warning: this `if` statement can be collapsed
   --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:162:17
    |
162 | /                 if let Some(callback) = on_edit_requested.borrow().as_ref() {
163 | |                     if let Some(profile) = profile.borrow().as_ref().cloned() {
164 | |                         callback(profile);
165 | |                     }
166 | |                 }
    | |_________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
162 ~                 if let Some(callback) = on_edit_requested.borrow().as_ref()
163 ~                     && let Some(profile) = profile.borrow().as_ref().cloned() {
164 |                         callback(profile);
165 ~                     }
    |

warning: this `if` statement can be collapsed
   --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:174:17
    |
174 | /                 if let Some(callback) = on_delete_clicked.borrow().as_ref() {
175 | |                     if let Some(profile) = profile.borrow().as_ref().cloned() {
176 | |                         callback(profile);
177 | |                     }
178 | |                 }
    | |_________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
174 ~                 if let Some(callback) = on_delete_clicked.borrow().as_ref()
175 ~                     && let Some(profile) = profile.borrow().as_ref().cloned() {
176 |                         callback(profile);
177 ~                     }
    |

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/connection_list_action_bar/mod.rs:26:32
   |
26 |         pub on_import_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/connection_list_action_bar/mod.rs:28:29
   |
28 |         pub on_add_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
   |                             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/connection_list_row/mod.rs:33:32
   |
33 |         pub on_double_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: this `if` statement can be collapsed
   --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:556:5
    |
556 | /     if let Some(driver) = initial_driver {
557 | |         if !is_sqlite_driver_type(driver) {
558 | |             selector.set_active(Some(1));
559 | |             return;
560 | |         }
561 | |     }
    | |_____^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
556 ~     if let Some(driver) = initial_driver
557 ~         && !is_sqlite_driver_type(driver) {
558 |             selector.set_active(Some(1));
559 |             return;
560 ~         }
    |

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:47:37
   |
47 |         pub on_connection_selected: Rc<RefCell<Option<Box<dyn Fn(u64)>>>>,
   |                                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:49:32
   |
49 |         pub on_export_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:51:31
   |
51 |         pub on_clone_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |                               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:53:32
   |
53 |         pub on_edit_requested: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:55:32
   |
55 |         pub on_delete_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: this `if` statement can be collapsed
   --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:134:13
    |
134 | /             if let Some(profile) = dialog.profile_for_connection_id(connection_id) {
135 | |                 if let Some(callback) = dialog.imp().on_edit_requested.borrow().as_ref() {
136 | |                     callback(profile);
137 | |                 }
138 | |             }
    | |_____________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
134 ~             if let Some(profile) = dialog.profile_for_connection_id(connection_id)
135 ~                 && let Some(callback) = dialog.imp().on_edit_requested.borrow().as_ref() {
136 |                     callback(profile);
137 ~                 }
    |

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/sidebar/mod.rs:37:37
   |
37 |         pub on_connection_selected: Rc<RefCell<Option<Box<dyn Fn(u64)>>>>,
   |                                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/sidebar/mod.rs:39:32
   |
39 |         pub on_edit_requested: Rc<RefCell<Option<Box<dyn Fn(u64)>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/sidebar/mod.rs:41:32
   |
41 |         pub on_import_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/manage_connections/sidebar/mod.rs:43:29
   |
43 |         pub on_add_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
   |                             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: this `if` statement can be collapsed
   --> src/ui/blueprint/manage_connections/sidebar/mod.rs:276:13
    |
276 | /             if let Some(row) = widget.downcast_ref::<AkhConnectionListRow>() {
277 | |                 if let Some(profile) = profile_iter.next() {
278 | |                     let is_selected = selected_id == Some(profile.id);
279 | |                     row.set_selected(is_selected);
280 | |                 }
281 | |             }
    | |_____________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
276 ~             if let Some(row) = widget.downcast_ref::<AkhConnectionListRow>()
277 ~                 && let Some(profile) = profile_iter.next() {
278 |                     let is_selected = selected_id == Some(profile.id);
279 |                     row.set_selected(is_selected);
280 ~                 }
    |

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs:77:30
   |
77 |     value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
   |                              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs:78:33
   |
78 |     validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
   |                                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs:79:32
   |
79 |     content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs:85:30
   |
85 |     value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
   |                              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs:86:33
   |
86 |     validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
   |                                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs:87:32
   |
87 |     content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: unnecessary map of the identity function
   --> src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs:472:21
    |
472 |           .map(|_| ())
    |  _____________________^
473 | |         .map_err(|error| error)
    | |_______________________________^ help: remove the call to `map_err`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#map_identity
    = note: `#[warn(clippy::map_identity)]` on by default

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs:71:30
   |
71 |     value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
   |                              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs:72:33
   |
72 |     validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
   |                                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs:73:32
   |
73 |     content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs:73:30
   |
73 |     value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
   |                              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs:74:33
   |
74 |     validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
   |                                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs:75:32
   |
75 |     content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: this `if` statement can be collapsed
   --> src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs:406:13
    |
406 | /             if is_enter && modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
407 | |                 if run_button.is_sensitive() {
408 | |                     run_button.emit_clicked();
409 | |                     return glib::Propagation::Stop;
410 | |                 }
411 | |             }
    | |_____________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
406 ~             if is_enter && modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK)
407 ~                 && run_button.is_sensitive() {
408 |                     run_button.emit_clicked();
409 |                     return glib::Propagation::Stop;
410 ~                 }
    |

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs:71:30
   |
71 |     value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
   |                              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs:72:33
   |
72 |     validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
   |                                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs:73:32
   |
73 |     content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:73:30
   |
73 |     value_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
   |                              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:74:33
   |
74 |     validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
   |                                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:75:32
   |
75 |     content_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: the borrowed expression implements the required traits
   --> src/ui/blueprint/rename_item_dialog/mod.rs:223:35
    |
223 |         content.set_original_name(&current_name.into());
    |                                   ^^^^^^^^^^^^^^^^^^^^ help: change this to: `current_name.into()`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrows_for_generic_args

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/workspace_overlay/error_overlay_card/mod.rs:36:32
   |
36 |         pub on_cancel_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/workspace_overlay/error_overlay_card/mod.rs:38:37
   |
38 |         pub on_edit_report_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
   |                                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/workspace_overlay/error_overlay_card/mod.rs:40:31
   |
40 |         pub on_retry_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
   |                               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/blueprint/workspace_overlay/running_query_overlay_card/mod.rs:41:32
   |
41 |         pub on_cancel_clicked: Rc<RefCell<Option<Box<dyn Fn()>>>>,
   |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: this `if` statement can be collapsed
   --> src/ui/font_style_widget.rs:210:13
    |
210 | /             if let Ok(size) = entry.text().as_str().parse::<f64>() {
211 | |                 if update_text_style_state(&selected_style, "font size change", move |style| {
212 | |                     style.size_pt = Some(size.max(1.0));
213 | |                 }) {
...   |
216 | |             }
    | |_____________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
210 ~             if let Ok(size) = entry.text().as_str().parse::<f64>()
211 ~                 && update_text_style_state(&selected_style, "font size change", move |style| {
212 |                     style.size_pt = Some(size.max(1.0));
213 |                 }) {
214 |                     on_change();
215 ~                 }
    |

warning: large size difference between variants
  --> src/ui/main_toolbar.rs:20:1
   |
20 | / pub enum MainToolbarInput {
21 | |     /// Replaces the toolbar snapshot with the latest application state.
22 | |     SyncState(AppState),
   | |     ------------------- the largest variant contains at least 760 bytes
23 | |     /// Reports the shell command associated with the clicked button.
24 | |     Trigger(ShellCommand),
   | |     --------------------- the second-largest variant contains at least 32 bytes
25 | | }
   | |_^ the entire enum is at least 760 bytes
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#large_enum_variant
   = note: `#[warn(clippy::large_enum_variant)]` on by default
help: consider boxing the large fields or introducing indirection in some other way to reduce the total size of the enum
   |
22 -     SyncState(AppState),
22 +     SyncState(Box<AppState>),
   |

warning: calls to `push` immediately after creation
   --> src/ui/manage_connections.rs:413:21
    |
413 | /                     let mut fields = Vec::new();
414 | |                     fields.push(ConnectionFieldValue {
415 | |                         key: String::from("database_file"),
416 | |                         label: String::from("Database File"),
...   |
420 | |                         exclude_from_export: false,
421 | |                     });
    | |_______________________^ help: consider using the `vec![]` macro: `let fields = vec![..];`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#vec_init_then_push
    = note: `#[warn(clippy::vec_init_then_push)]` on by default

warning: calls to `push` immediately after creation
   --> src/ui/manage_connections.rs:589:17
    |
589 | /                 let mut fields = Vec::new();
590 | |                 fields.push(ConnectionFieldValue {
591 | |                     key: String::from("database_file"),
592 | |                     label: String::from("Database File"),
...   |
596 | |                     exclude_from_export: false,
597 | |                 });
    | |___________________^ help: consider using the `vec![]` macro: `let fields = vec![..];`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#vec_init_then_push

warning: this function has too many arguments (9/7)
   --> src/ui/manage_prompts.rs:166:1
    |
166 | / fn build_prompt_list_panel(
167 | |     window: &gtk::Window,
168 | |     list: &gtk::ListBox,
169 | |     detail_area: &gtk::Box,
...   |
175 | |     on_changed: Rc<dyn Fn(Vec<ReportPrompt>)>,
176 | | ) -> gtk::Box {
    | |_____________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (9/7)
   --> src/ui/manage_prompts.rs:297:1
    |
297 | / fn build_prompt_detail_panel(
298 | |     window: &gtk::Window,
299 | |     list: &gtk::ListBox,
300 | |     detail_area: &gtk::Box,
...   |
306 | |     on_changed: Rc<dyn Fn(Vec<ReportPrompt>)>,
307 | | ) -> gtk::Box {
    | |_____________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/menu_bar.rs:641:35
    |
641 |     append_menu_action_with_accel(&menu, "_New", "menu.new", "<Primary>n");
    |                                   ^^^^^ help: change this to: `menu`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow
    = note: `#[warn(clippy::needless_borrow)]` on by default

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/menu_bar.rs:642:35
    |
642 |     append_menu_action_with_accel(&menu, "_Open", "menu.open", "<Primary>o");
    |                                   ^^^^^ help: change this to: `menu`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/menu_bar.rs:643:24
    |
643 |     append_menu_action(&menu, "_Import", "menu.import");
    |                        ^^^^^ help: change this to: `menu`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/menu_bar.rs:644:35
    |
644 |     append_menu_action_with_accel(&menu, "_Close", "menu.close", "<Primary>w");
    |                                   ^^^^^ help: change this to: `menu`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/menu_bar.rs:646:35
    |
646 |     append_menu_action_with_accel(&menu, "_Save", "menu.save", "<Primary>s");
    |                                   ^^^^^ help: change this to: `menu`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/menu_bar.rs:647:35
    |
647 |     append_menu_action_with_accel(&menu, "Save _As", "menu.save-as", "<Primary><Shift>s");
    |                                   ^^^^^ help: change this to: `menu`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/menu_bar.rs:648:35
    |
648 |     append_menu_action_with_accel(&menu, "_Export", "menu.export", "<Primary>e");
    |                                   ^^^^^ help: change this to: `menu`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/menu_bar.rs:651:39
    |
651 |         append_menu_action_with_accel(&menu, "_Print", "menu.print", "<Primary>p");
    |                                       ^^^^^ help: change this to: `menu`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/menu_bar.rs:654:24
    |
654 |     append_menu_action(&menu, "E_xit", "menu.exit");
    |                        ^^^^^ help: change this to: `menu`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this function has too many arguments (8/7)
   --> src/ui/new_report_dialog.rs:373:1
    |
373 | / pub(crate) fn show_imported_report_dialog<F>(
374 | |     parent: &gtk::ApplicationWindow,
375 | |     connection_profiles: &[ConnectionProfile],
376 | |     metadata_provider: SqlCompletionMetadataProvider,
...   |
382 | | ) where
383 | |     F: Fn(NewReportDraft) + 'static,
    | |____________________________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: redundant redefinition of a binding `initial_tab`
   --> src/ui/new_report_dialog.rs:829:9
    |
829 |         let initial_tab = initial_tab;
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
help: `initial_tab` is initially defined here
   --> src/ui/new_report_dialog.rs:480:5
    |
480 |     initial_tab: ReportDialogInitialTab,
    |     ^^^^^^^^^^^
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#redundant_locals
    = note: `#[warn(clippy::redundant_locals)]` on by default

warning: this function has too many arguments (13/7)
   --> src/ui/new_report_dialog.rs:890:1
    |
890 | / fn build_report_dialog_close_request(
891 | |     dialog: &gtk::Window,
892 | |     query_editor_state: &QueryEditorState,
893 | |     title_entry: &gtk::Entry,
...   |
903 | |     close_guard_enabled: bool,
904 | | ) -> Rc<dyn Fn()> {
    | |_________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
    --> src/ui/new_report_dialog.rs:1011:1
     |
1011 | / fn apply_initial_draft(
1012 | |     initial_draft: Option<&NewReportDraft>,
1013 | |     title_entry: &gtk::Entry,
1014 | |     description_buffer: &gtk::TextBuffer,
...    |
1019 | |     editor_buffer: &sourceview5::Buffer,
1020 | | ) {
     | |_^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this `if` statement can be collapsed
    --> src/ui/new_report_dialog.rs:2593:9
     |
2593 | /         if let Some((selection_start, selection_end)) = selection_bounds {
2594 | |             if selection_start == match_start.offset() && selection_end == match_end.offset() {
2595 | |                 current_match = total_matches;
2596 | |             }
2597 | |         }
     | |_________^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
     |
2593 ~         if let Some((selection_start, selection_end)) = selection_bounds
2594 ~             && selection_start == match_start.offset() && selection_end == match_end.offset() {
2595 |                 current_match = total_matches;
2596 ~             }
     |

warning: this function has too many arguments (9/7)
    --> src/ui/new_report_dialog.rs:2724:1
     |
2724 | / fn install_auto_validation(
2725 | |     connection_profiles: &[ConnectionProfile],
2726 | |     variant_selector: &gtk::ComboBoxText,
2727 | |     connection_selector: &gtk::ComboBoxText,
...    |
2733 | |     prompt_names: &[String],
2734 | | ) {
     | |_^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
    --> src/ui/new_report_dialog.rs:2852:1
     |
2852 | / fn schedule_auto_validation(
2853 | |     variant_selector: &gtk::ComboBoxText,
2854 | |     connection_selector: &gtk::ComboBoxText,
2855 | |     safe_mode_check: &gtk::CheckButton,
...    |
2860 | |     prompt_names: &[String],
2861 | | ) {
     | |_^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (19/7)
    --> src/ui/new_report_dialog.rs:2921:1
     |
2921 | / fn build_action_bar(
2922 | |     dialog: &gtk::Window,
2923 | |     query_editor_state: &QueryEditorState,
2924 | |     title_entry: &gtk::Entry,
...    |
2940 | |     close_allowed: Rc<Cell<bool>>,
2941 | | ) -> gtk::Box {
     | |_____________^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (9/7)
    --> src/ui/new_report_dialog.rs:3291:1
     |
3291 | / fn current_draft(
3292 | |     query_editor_state: &QueryEditorState,
3293 | |     title_entry: &gtk::Entry,
3294 | |     description_buffer: &gtk::TextBuffer,
...    |
3300 | |     prompt_state: &Rc<RefCell<Vec<ReportPrompt>>>,
3301 | | ) -> NewReportDraft {
     | |___________________^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: the following explicit lifetimes could be elided: 'a
    --> src/ui/new_report_dialog.rs:3750:42
     |
3750 | fn infer_sql_variant_for_connection_name<'a>(
     |                                          ^^
3751 |     connection_profiles: &'a [ConnectionProfile],
     |                           ^^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_lifetimes
     = note: `#[warn(clippy::needless_lifetimes)]` on by default
help: elide the lifetimes
     |
3750 ~ fn infer_sql_variant_for_connection_name(
3751 ~     connection_profiles: &[ConnectionProfile],
     |

warning: this function has too many arguments (12/7)
   --> src/ui/prompt_editor/mod.rs:380:1
    |
380 | / fn build_validation_updater(
381 | |     variable_name_entry: gtk::Entry,
382 | |     prompt_message_entry: gtk::Entry,
383 | |     data_type_dropdown: gtk::ComboBoxText,
...   |
392 | |     existing_names: Rc<HashSet<String>>,
393 | | ) -> Rc<dyn Fn()> {
    | |_________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (10/7)
   --> src/ui/prompt_editor/mod.rs:416:1
    |
416 | / fn validate_prompt_inputs(
417 | |     variable_name: &str,
418 | |     prompt_message: &str,
419 | |     data_type_id: &str,
...   |
426 | |     existing_names: &HashSet<String>,
427 | | ) -> Option<String> {
    | |___________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (9/7)
   --> src/ui/report_editor/query_tab.rs:448:1
    |
448 | / fn install_query_move_button(
449 | |     button: &gtk::Button,
450 | |     list: &gtk::ListBox,
451 | |     query_editor_state: &QueryEditorState,
...   |
457 | |     on_delete: Rc<dyn Fn(usize)>,
458 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/report_editor/query_tab.rs:489:6
    |
489 | ) -> (Rc<dyn Fn(usize)>, Rc<dyn Fn(usize)>) {
    |      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/report_editor/query_tab.rs:490:20
    |
490 |     let on_rename: Rc<RefCell<Option<Rc<dyn Fn(usize)>>>> = Rc::new(RefCell::new(None));
    |                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/report_editor/query_tab.rs:491:20
    |
491 |     let on_delete: Rc<RefCell<Option<Rc<dyn Fn(usize)>>>> = Rc::new(RefCell::new(None));
    |                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: this let-binding has unit value
   --> src/ui/report_editor/query_tab.rs:643:5
    |
643 | /     let dialog = AkhRenameItemDialog::new(current_name, move |new_name| {
644 | |         // The dialog widget now validates that the name is non-empty
645 | |         // and different from the original before invoking the callback
646 | |         on_accept(new_name);
...   |
650 | |     .with_description("Enter a new name for the query.")
651 | |     .show_modal(parent);
    | |________________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#let_unit_value
    = note: `#[warn(clippy::let_unit_value)]` on by default
help: omit the `let` binding
    |
643 -     let dialog = AkhRenameItemDialog::new(current_name, move |new_name| {
643 +     AkhRenameItemDialog::new(current_name, move |new_name| {
    |

warning: large size difference between variants
  --> src/ui/shell.rs:24:1
   |
24 | / pub(crate) enum ShellInput {
25 | |     /// Replaces the shell snapshot with the latest application state.
26 | |     SyncState(AppState),
   | |     ------------------- the largest variant contains at least 760 bytes
27 | |     /// Handles menu bar output messages.
...  |
34 | |     Workspace(WorkspaceOutput),
   | |     -------------------------- the second-largest variant contains at least 192 bytes
...  |
40 | |     MarkActiveEditSaved { report_id: u64 },
41 | | }
   | |_^ the entire enum is at least 760 bytes
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#large_enum_variant
help: consider boxing the large fields or introducing indirection in some other way to reduce the total size of the enum
   |
26 -     SyncState(AppState),
26 +     SyncState(Box<AppState>),
   |

warning: large size difference between variants
  --> src/ui/status_bar.rs:19:1
   |
19 | / pub(crate) enum StatusBarInput {
20 | |     /// Replaces the rendered status snapshot with the latest application state.
21 | |     SyncState(AppState),
   | |     ------------------- the largest variant contains at least 760 bytes
22 | |     /// Requests a temporary in-memory connection switch for the active report.
...  |
27 | |     TriggerCommand(ShellCommand),
   | |     ---------------------------- the second-largest variant contains at least 32 bytes
28 | | }
   | |_^ the entire enum is at least 760 bytes
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#large_enum_variant
help: consider boxing the large fields or introducing indirection in some other way to reduce the total size of the enum
   |
21 -     SyncState(AppState),
21 +     SyncState(Box<AppState>),
   |

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/common/layout_adapter.rs:456:5
    |
456 | /     if let Some(query_uuid) = query_table.query_uuid {
457 | |         if let Some(query_name) = current_query_names_by_uuid.get(&query_uuid) {
458 | |             return Some((query_uuid, query_name.clone()));
459 | |         }
460 | |     }
    | |_____^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
456 ~     if let Some(query_uuid) = query_table.query_uuid
457 ~         && let Some(query_name) = current_query_names_by_uuid.get(&query_uuid) {
458 |             return Some((query_uuid, query_name.clone()));
459 ~         }
    |

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/common/layout_adapter.rs:561:1
    |
561 | / pub(crate) fn page_count_for_page_set(
562 | |     page: &PageDefinitionV1,
563 | |     query_name: &str,
564 | |     query_result: Option<&QueryResult>,
...   |
569 | |     report_file_path: Option<&Path>,
570 | | ) -> usize {
    | |__________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: field assignment outside of initializer for an instance created with Default::default()
   --> src/ui/workspace/page_layout/common/layout_adapter.rs:615:5
    |
615 |     layout.page_setup = PageSetupV1::default_letter_portrait();
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
note: consider initializing the variable with `state::report_layout::PageLayoutV1 { page_setup: PageSetupV1::default_letter_portrait(), ..Default::default() }` and removing relevant reassignments
   --> src/ui/workspace/page_layout/common/layout_adapter.rs:614:5
    |
614 |     let mut layout = PageLayoutV1::default();
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#field_reassign_with_default

warning: this `if` statement can be collapsed
  --> src/ui/workspace/page_layout/common/query_table.rs:71:13
   |
71 | /             if let Some(index) = column.last_seen_index {
72 | |                 if let Some(cell) = row.values.get(index) {
73 | |                     column_candidates.push(cell.text_or_null().to_string());
74 | |                 }
75 | |             }
   | |_____________^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
   |
71 ~             if let Some(index) = column.last_seen_index
72 ~                 && let Some(cell) = row.values.get(index) {
73 |                     column_candidates.push(cell.text_or_null().to_string());
74 ~                 }
   |

warning: explicit call to `.into_iter()` in function argument accepting `IntoIterator`
   --> src/ui/workspace/page_layout/common/query_table.rs:171:14
    |
171 |         .zip(widths.into_iter())
    |              ^^^^^^^^^^^^^^^^^^
    |
note: this parameter accepts any `IntoIterator`, so you don't need to call `.into_iter()`
   --> /home/ciasaboark/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/lib/rustlib/src/rust/library/core/src/iter/traits/iterator.rs:629:12
    |
629 |         U: IntoIterator,
    |            ^^^^^^^^^^^^
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#useless_conversion
    = note: `#[warn(clippy::useless_conversion)]` on by default
help: consider removing the `.into_iter()`
    |
171 -         .zip(widths.into_iter())
171 +         .zip(widths)
    |

warning: the following explicit lifetimes could be elided: 'a
   --> src/ui/workspace/page_layout/common/query_table.rs:244:50
    |
244 | pub(crate) fn query_table_columns_for_page_slice<'a>(
    |                                                  ^^
245 |     columns: &'a [QueryTableColumnV1],
    |               ^^
...
248 | ) -> Vec<&'a QueryTableColumnV1> {
    |           ^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_lifetimes
help: elide the lifetimes
    |
244 ~ pub(crate) fn query_table_columns_for_page_slice(
245 ~     columns: &[QueryTableColumnV1],
246 |     table_width_points: f64,
247 |     page_index: usize,
248 ~ ) -> Vec<&QueryTableColumnV1> {
    |

warning: the following explicit lifetimes could be elided: 'a
   --> src/ui/workspace/page_layout/common/query_table.rs:256:47
    |
256 | pub(crate) fn query_table_rows_for_page_slice<'a>(
    |                                               ^^
257 |     rows: &'a [ResultRow],
    |            ^^
...
260 | ) -> Vec<&'a ResultRow> {
    |           ^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_lifetimes
help: elide the lifetimes
    |
256 ~ pub(crate) fn query_table_rows_for_page_slice(
257 ~     rows: &[ResultRow],
258 |     table_height_points: f64,
259 |     page_index: usize,
260 ~ ) -> Vec<&ResultRow> {
    |

warning: the following explicit lifetimes could be elided: 'a
   --> src/ui/workspace/page_layout/common/query_table.rs:268:41
    |
268 | pub(crate) fn paginate_query_table_rows<'a>(
    |                                         ^^
269 |     rows: &'a [ResultRow],
    |            ^^
270 |     table_height_points: f64,
271 | ) -> Vec<Vec<&'a ResultRow>> {
    |               ^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_lifetimes
help: elide the lifetimes
    |
268 ~ pub(crate) fn paginate_query_table_rows(
269 ~     rows: &[ResultRow],
270 |     table_height_points: f64,
271 ~ ) -> Vec<Vec<&ResultRow>> {
    |

warning: this `if` statement can be collapsed
  --> src/ui/workspace/page_layout/common/query_table_matching.rs:71:13
   |
71 | /             if let Some(source_id) = source_id {
72 | |                 if let Some(current) = current_columns
73 | |                     .iter()
74 | |                     .find(|current| current.source_id.as_deref() == Some(source_id.as_str()))
...  |
80 | |             }
   | |_____________^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
   |
71 ~             if let Some(source_id) = source_id
72 ~                 && let Some(current) = current_columns
73 |                     .iter()
...
78 |                     };
79 ~                 }
   |

warning: this `if` statement can be collapsed
  --> src/ui/workspace/page_layout/common/query_table_matching.rs:86:5
   |
86 | /     if let Some(last_seen_name) = column.last_seen_name.as_deref() {
87 | |         if let Some(current) = current_columns
88 | |             .iter()
89 | |             .find(|current| current.name == last_seen_name)
...  |
95 | |     }
   | |_____^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
   |
86 ~     if let Some(last_seen_name) = column.last_seen_name.as_deref()
87 ~         && let Some(current) = current_columns
88 |             .iter()
...
93 |             };
94 ~         }
   |

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/common/query_table_matching.rs:97:5
    |
 97 | /     if let Some(original_name) = column.original_name.as_deref() {
 98 | |         if let Some(current) = current_columns
 99 | |             .iter()
100 | |             .find(|current| current.name == original_name)
...   |
106 | |     }
    | |_____^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
 97 ~     if let Some(original_name) = column.original_name.as_deref()
 98 ~         && let Some(current) = current_columns
 99 |             .iter()
...
104 |             };
105 ~         }
    |

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/common/query_table_matching.rs:117:5
    |
117 | /     if let Some(last_seen_index) = column.last_seen_index {
118 | |         if let Some(current) = current_columns.get(last_seen_index) {
...   |
127 | |     }
    | |_____^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
117 ~     if let Some(last_seen_index) = column.last_seen_index
118 ~         && let Some(current) = current_columns.get(last_seen_index) {
119 |             // Index matching is the weakest fallback, so keep it conservative once saved
...
125 |             }
126 ~         }
    |

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/workspace/page_layout/common/runtime.rs:34:46
   |
34 |     static REPORT_REFRESH_INVALIDATION_HOOK: RefCell<Option<Rc<dyn Fn(ReportRefreshInvalidationV1)>>> =
   |                                              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/common/runtime.rs:126:9
    |
126 | /         if !query_name.is_empty() {
127 | |             if let Some(names) = self.query_result_column_names_by_query_name.get(query_name) {
128 | |                 return names.clone();
129 | |             }
130 | |         }
    | |_________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
126 ~         if !query_name.is_empty()
127 ~             && let Some(names) = self.query_result_column_names_by_query_name.get(query_name) {
128 |                 return names.clone();
129 ~             }
    |

warning: this function has too many arguments (13/7)
  --> src/ui/workspace/page_layout/editor/canvas.rs:39:1
   |
39 | / pub(crate) fn draw_page(
40 | |     context: &gtk::cairo::Context,
41 | |     page_width: f64,
42 | |     page_height: f64,
...  |
52 | |     pango_context: &gtk::pango::Context,
53 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (11/7)
   --> src/ui/workspace/page_layout/editor/canvas.rs:90:1
    |
 90 | / pub(crate) fn draw_page_objects(
 91 | |     context: &gtk::cairo::Context,
 92 | |     objects: &[PageObjectV1],
 93 | |     attachments: &ReportAttachmentsV1,
...   |
101 | |     pango_context: &gtk::pango::Context,
102 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (11/7)
   --> src/ui/workspace/page_layout/editor/canvas.rs:168:1
    |
168 | / pub(crate) fn draw_editor_view(
169 | |     context: &gtk::cairo::Context,
170 | |     width: i32,
171 | |     height: i32,
...   |
179 | |     widget: &gtk::DrawingArea,
180 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this lifetime isn't used in the function definition
   --> src/ui/workspace/page_layout/editor/canvas.rs:256:22
    |
256 | fn text_frame_layout<'a>(
    |                      ^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#extra_unused_lifetimes
    = note: `#[warn(clippy::extra_unused_lifetimes)]` on by default

warning: this function has too many arguments (9/7)
   --> src/ui/workspace/page_layout/editor/geometry_controls.rs:217:1
    |
217 | / fn connect_geometry_change(
218 | |     changed: &gtk::SpinButton,
219 | |     x: &gtk::SpinButton,
220 | |     y: &gtk::SpinButton,
...   |
226 | |     on_changed: impl Fn(PageFrameV1) + Clone + 'static,
227 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (15/7)
  --> src/ui/workspace/page_layout/editor/input.rs:41:1
   |
41 | / pub(crate) fn install_editor_input_handlers(
42 | |     profile: EditorInputProfile,
43 | |     area: &gtk::DrawingArea,
44 | |     state: Rc<RefCell<EditorViewportState>>,
...  |
56 | |     refresh_views: Rc<dyn Fn()>,
57 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (14/7)
  --> src/ui/workspace/page_layout/editor/input.rs:81:1
   |
81 | / fn install_mouse_keyboard_input_handlers(
82 | |     area: &gtk::DrawingArea,
83 | |     state: Rc<RefCell<EditorViewportState>>,
84 | |     behavior_state: Rc<RefCell<EditorBehaviorState>>,
...  |
95 | |     refresh_views: Rc<dyn Fn()>,
96 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/workspace/page_layout/editor/input.rs:121:26
    |
121 |     install_hover_cursor(&area, state.clone(), objects.clone());
    |                          ^^^^^ help: change this to: `area`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/workspace/page_layout/editor/input.rs:122:24
    |
122 |     install_wheel_zoom(&area, state.clone());
    |                        ^^^^^ help: change this to: `area`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/workspace/page_layout/editor/input.rs:124:9
    |
124 |         &area,
    |         ^^^^^ help: change this to: `area`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/workspace/page_layout/editor/input.rs:138:30
    |
138 |     install_right_button_pan(&area, state.clone());
    |                              ^^^^^ help: change this to: `area`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this function has too many arguments (9/7)
   --> src/ui/workspace/page_layout/editor/input.rs:142:1
    |
142 | / fn install_primary_selection(
143 | |     area: &gtk::DrawingArea,
144 | |     state: Rc<RefCell<EditorViewportState>>,
145 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...   |
151 | |     suppressed_by_drag: Rc<Cell<bool>>,
152 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (10/7)
   --> src/ui/workspace/page_layout/editor/input.rs:187:1
    |
187 | / fn install_primary_object_drag(
188 | |     area: &gtk::DrawingArea,
189 | |     state: Rc<RefCell<EditorViewportState>>,
190 | |     behavior_state: Rc<RefCell<EditorBehaviorState>>,
...   |
199 | |     suppressed_click: Rc<Cell<bool>>,
200 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (13/7)
   --> src/ui/workspace/page_layout/editor/input.rs:401:1
    |
401 | / fn install_keyboard_navigation(
402 | |     area: &gtk::DrawingArea,
403 | |     state: Rc<RefCell<EditorViewportState>>,
404 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...   |
416 | |     refresh_views: Rc<dyn Fn()>,
417 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (13/7)
  --> src/ui/workspace/page_layout/editor/inspector.rs:35:1
   |
35 | / pub(crate) fn show_selected_object_inspector(
36 | |     host: &gtk::Box,
37 | |     state: Rc<RefCell<EditorViewportState>>,
38 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...  |
48 | |     canvas: gtk::DrawingArea,
49 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (11/7)
   --> src/ui/workspace/page_layout/editor/inspector.rs:199:1
    |
199 | / fn show_multi_object_inspector(
200 | |     host: &gtk::Box,
201 | |     state: Rc<RefCell<EditorViewportState>>,
202 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...   |
210 | |     canvas: gtk::DrawingArea,
211 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/inspector.rs:502:1
    |
502 | / pub(crate) fn build_delete_object_button(
503 | |     state: Rc<RefCell<EditorViewportState>>,
504 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
505 | |     selection_state: Rc<RefCell<SelectionStateV1>>,
...   |
510 | |     canvas: gtk::DrawingArea,
511 | | ) -> gtk::Button {
    | |________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this `let...else` may be rewritten with the `?` operator
   --> src/ui/workspace/page_layout/editor/interaction.rs:643:5
    |
643 | /     let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
644 | |         return None;
645 | |     };
    | |______^ help: replace it with: `let object = objects.iter_mut().find(|object| object.id == object_id)?;`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#question_mark
    = note: `#[warn(clippy::question_mark)]` on by default

warning: very complex type used. Consider factoring parts into `type` definitions
  --> src/ui/workspace/page_layout/editor/page_sets/browser.rs:20:34
   |
20 |     static PENDING_EDIT_HANDLER: RefCell<Option<Rc<dyn Fn(PageSetSummary)>>> = RefCell::new(None);
   |                                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: the borrowed expression implements the required traits
  --> src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs:49:23
   |
49 |           .with_message(&page_size_conversion_warning_text(
   |  _______________________^
50 | |             current_unit_system,
51 | |             new_page_size,
52 | |             new_unit_system,
53 | |         ))
   | |_________^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrows_for_generic_args
help: change this to
   |
49 ~         .with_message(page_size_conversion_warning_text(
50 +             current_unit_system,
51 +             new_page_size,
52 +             new_unit_system,
53 ~         ))
   |

warning: the borrowed expression implements the required traits
  --> src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs:83:23
   |
83 |           .with_message(&unit_system_conversion_warning_text(
   |  _______________________^
84 | |             current_page_size,
85 | |             current_page_unit_system,
86 | |             new_unit_system,
87 | |         ))
   | |_________^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrows_for_generic_args
help: change this to
   |
83 ~         .with_message(unit_system_conversion_warning_text(
84 +             current_page_size,
85 +             current_page_unit_system,
86 +             new_unit_system,
87 ~         ))
   |

warning: returning the result of a `let` binding from a block
   --> src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs:109:5
    |
100 | /     let dialog = gtk::Window::builder()
101 | |         .application(&relm4::main_application())
102 | |         .title(title)
103 | |         .default_width(560)
...   |
106 | |         .transient_for(parent)
107 | |         .build();
    | |_________________- unnecessary `let` binding
108 |
109 |       dialog
    |       ^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#let_and_return
help: return the expression directly
    |
100 ~     
101 |
102 ~     gtk::Window::builder()
103 +         .application(&relm4::main_application())
104 +         .title(title)
105 +         .default_width(560)
106 +         .default_height(220)
107 +         .modal(true)
108 +         .transient_for(parent)
109 +         .build()
    |

warning: this function has too many arguments (9/7)
  --> src/ui/workspace/page_layout/editor/page_sets/page_set_editor.rs:16:1
   |
16 | / pub(crate) fn show_page_set_list(
17 | |     content_host: &gtk::Box,
18 | |     breadcrumb: &gtk::Box,
19 | |     page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
...  |
25 | |     on_close_page_layout: Rc<dyn Fn()>,
26 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (10/7)
  --> src/ui/workspace/page_layout/editor/page_sets/page_set_editor.rs:67:1
   |
67 | / pub(crate) fn show_page_set_editor(
68 | |     content_host: &gtk::Box,
69 | |     breadcrumb: &gtk::Box,
70 | |     page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
...  |
77 | |     on_close_page_layout: Rc<dyn Fn()>,
78 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (10/7)
   --> src/ui/workspace/page_layout/editor/page_sets/page_set_editor.rs:182:1
    |
182 | / fn show_page_set_editor_breadcrumb(
183 | |     breadcrumb: &gtk::Box,
184 | |     content_host: gtk::Box,
185 | |     page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
...   |
192 | |     on_close_page_layout: Rc<dyn Fn()>,
193 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (10/7)
   --> src/ui/workspace/page_layout/editor/widget_tree.rs:92:1
    |
 92 | / pub(crate) fn build_widget_tree_sidebar(
 93 | |     _report_title: &str,
 94 | |     objects: &[PageObjectV1],
 95 | |     query_result_column_names: &[String],
...   |
102 | |     on_tree_changed: impl Fn() + Clone + 'static,
103 | | ) -> gtk::Widget {
    | |________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/editor/widget_tree.rs:384:5
    |
384 | /     if !query_name.is_empty() {
385 | |         if let Some(names) = query_result_column_names_by_query_name.get(query_name) {
386 | |             return names.clone();
387 | |         }
388 | |     }
    | |_____^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
384 ~     if !query_name.is_empty()
385 ~         && let Some(names) = query_result_column_names_by_query_name.get(query_name) {
386 |             return names.clone();
387 ~         }
    |

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widget_tree.rs:498:1
    |
498 | / fn append_tree_node(
499 | |     list: &gtk::Box,
500 | |     node: &SelectableNodeV1,
501 | |     is_last_sibling: bool,
...   |
506 | |     on_selection_changed: impl Fn(SelectionTargetV1) + Clone + 'static,
507 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (11/7)
  --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:30:1
   |
30 | / pub(crate) fn build_current_date_inspector(
31 | |     host: &gtk::Box,
32 | |     state: Rc<RefCell<EditorViewportState>>,
33 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...  |
41 | |     canvas: gtk::DrawingArea,
42 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:153:1
    |
153 | / fn append_current_date_format_controls(
154 | |     root: &gtk::Box,
155 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
156 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
161 | |     canvas: gtk::DrawingArea,
162 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:195:1
    |
195 | / fn append_current_date_font_controls(
196 | |     root: &gtk::Box,
197 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
198 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
203 | |     canvas: gtk::DrawingArea,
204 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (10/7)
   --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:325:1
    |
325 | / fn append_current_date_color_button_row<F>(
326 | |     root: &gtk::Box,
327 | |     label: &str,
328 | |     value: &str,
...   |
336 | | ) where
337 | |     F: Fn(&mut CurrentDateObjectV1, String) + 'static,
    | |______________________________________________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (10/7)
   --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:359:1
    |
359 | / fn append_current_date_optional_color_button_row<F>(
360 | |     root: &gtk::Box,
361 | |     label: &str,
362 | |     value: &str,
...   |
370 | | ) where
371 | |     F: Fn(&mut CurrentDateObjectV1, Option<String>) + 'static,
    | |______________________________________________________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:398:1
    |
398 | / fn append_current_date_border_controls(
399 | |     root: &gtk::Box,
400 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
401 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
406 | |     canvas: gtk::DrawingArea,
407 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: field assignment outside of initializer for an instance created with Default::default()
   --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:444:25
    |
444 |                         border.color = color.text().to_string();
    |                         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
note: consider initializing the variable with `state::report_layout::StrokeV1 { color: color.text().to_string(), width: LengthV1::points(width.value()), ..Default::default() }` and removing relevant reassignments
   --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:443:25
    |
443 |                         let mut border = StrokeV1::default();
    |                         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#field_reassign_with_default

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:481:1
    |
481 | / fn connect_current_date_style_toggle<F>(
482 | |     button: &gtk::ToggleButton,
483 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
484 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
490 | | ) where
491 | |     F: Fn(&mut CurrentDateObjectV1, bool) + 'static,
    | |____________________________________________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:507:1
    |
507 | / fn connect_current_date_border_change(
508 | |     entry: &gtk::Entry,
509 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
510 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
515 | |     width: gtk::SpinButton,
516 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:539:1
    |
539 | / fn connect_current_date_border_width_change(
540 | |     width: &gtk::SpinButton,
541 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
542 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
547 | |     color: gtk::Entry,
548 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this `let...else` may be rewritten with the `?` operator
   --> src/ui/workspace/page_layout/editor/widgets/current_date.rs:605:5
    |
605 | /     let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
606 | |         return None;
607 | |     };
    | |______^ help: replace it with: `let object = objects.iter_mut().find(|object| object.id == object_id)?;`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#question_mark

warning: this function has too many arguments (16/7)
  --> src/ui/workspace/page_layout/editor/widgets/image.rs:27:1
   |
27 | / pub(crate) fn build_image_frame_inspector(
28 | |     host: &gtk::Box,
29 | |     state: Rc<RefCell<EditorViewportState>>,
30 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...  |
45 | |     canvas: gtk::DrawingArea,
46 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this `let...else` may be rewritten with the `?` operator
   --> src/ui/workspace/page_layout/editor/widgets/image.rs:531:5
    |
531 | /     let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
532 | |         return None;
533 | |     };
    | |______^ help: replace it with: `let object = objects.iter_mut().find(|object| object.id == object_id)?;`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#question_mark

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/editor/widgets/image.rs:552:5
    |
552 | /     if let Some(object) = objects.iter_mut().find(|object| object.id == object_id) {
553 | |         if matches!(object.kind, PageObjectKindV1::ImageFrame(_)) {
554 | |             object.kind = PageObjectKindV1::ImageFrame(image_frame);
555 | |         }
556 | |     }
    | |_____^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
552 ~     if let Some(object) = objects.iter_mut().find(|object| object.id == object_id)
553 ~         && matches!(object.kind, PageObjectKindV1::ImageFrame(_)) {
554 |             object.kind = PageObjectKindV1::ImageFrame(image_frame);
555 ~         }
    |

warning: this `let...else` may be rewritten with the `?` operator
  --> src/ui/workspace/page_layout/editor/widgets/query_table/child.rs:52:5
   |
52 | /     let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
53 | |         return None;
54 | |     };
   | |______^ help: replace it with: `let object = objects.iter_mut().find(|object| object.id == object_id)?;`
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#question_mark

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/editor/widgets/query_table/child.rs:100:5
    |
100 | /     if let Some(object) = objects.iter_mut().find(|object| object.id == object_id) {
101 | |         if matches!(object.kind, PageObjectKindV1::QueryTable(_)) {
102 | |             object.kind = PageObjectKindV1::QueryTable(query_table);
103 | |         }
104 | |     }
    | |_____^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
100 ~     if let Some(object) = objects.iter_mut().find(|object| object.id == object_id)
101 ~         && matches!(object.kind, PageObjectKindV1::QueryTable(_)) {
102 |             object.kind = PageObjectKindV1::QueryTable(query_table);
103 ~         }
    |

warning: the following explicit lifetimes could be elided: 'a
   --> src/ui/workspace/page_layout/editor/widgets/query_table/child.rs:154:29
    |
154 | fn query_table_column_style<'a>(
    |                             ^^
155 |     column: &'a QueryTableColumnV1,
    |              ^^
156 |     kind: QueryTableChildKindV1,
157 | ) -> &'a TableTextStylePreference {
    |       ^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_lifetimes
help: elide the lifetimes
    |
154 ~ fn query_table_column_style(
155 ~     column: &QueryTableColumnV1,
156 |     kind: QueryTableChildKindV1,
157 ~ ) -> &TableTextStylePreference {
    |

warning: the following explicit lifetimes could be elided: 'a
   --> src/ui/workspace/page_layout/editor/widgets/query_table/child.rs:165:33
    |
165 | fn query_table_column_style_mut<'a>(
    |                                 ^^
166 |     column: &'a mut QueryTableColumnV1,
    |              ^^
167 |     kind: QueryTableChildKindV1,
168 | ) -> &'a mut TableTextStylePreference {
    |       ^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_lifetimes
help: elide the lifetimes
    |
165 ~ fn query_table_column_style_mut(
166 ~     column: &mut QueryTableColumnV1,
167 |     kind: QueryTableChildKindV1,
168 ~ ) -> &mut TableTextStylePreference {
    |

warning: this function has too many arguments (10/7)
  --> src/ui/workspace/page_layout/editor/widgets/query_table/controls.rs:21:1
   |
21 | / pub(crate) fn append_query_table_style_controls(
22 | |     root: &gtk::Box,
23 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
24 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...  |
31 | |     canvas: gtk::DrawingArea,
32 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (16/7)
  --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:29:1
   |
29 | / pub(crate) fn build_query_table_widget_inspector(
30 | |     host: &gtk::Box,
31 | |     state: Rc<RefCell<EditorViewportState>>,
32 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...  |
45 | |     canvas: gtk::DrawingArea,
46 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (17/7)
   --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:153:1
    |
153 | / pub(crate) fn build_query_table_child_inspector(
154 | |     host: &gtk::Box,
155 | |     state: Rc<RefCell<EditorViewportState>>,
156 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...   |
170 | |     selected_targets: Vec<SelectionTargetV1>,
171 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (9/7)
   --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:317:1
    |
317 | / fn append_query_table_header_text_editor(
318 | |     root: &gtk::Box,
319 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
320 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
326 | |     canvas: gtk::DrawingArea,
327 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (18/7)
  --> src/ui/workspace/page_layout/editor/widgets/query_table/selection.rs:17:1
   |
17 | / pub(crate) fn build_query_table_inspector_for_selection(
18 | |     host: &gtk::Box,
19 | |     state: Rc<RefCell<EditorViewportState>>,
20 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...  |
41 | |     primary_target: &SelectionTargetV1,
42 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: the following explicit lifetimes could be elided: 'a
  --> src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs:26:29
   |
26 | fn query_table_visible_rows<'a>(
   |                             ^^
27 |     query_result: Option<&'a QueryResult>,
   |                           ^^
28 |     table_height: f64,
29 | ) -> Vec<&'a ResultRow> {
   |           ^^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_lifetimes
help: elide the lifetimes
   |
26 ~ fn query_table_visible_rows(
27 ~     query_result: Option<&QueryResult>,
28 |     table_height: f64,
29 ~ ) -> Vec<&ResultRow> {
   |

warning: this let-binding has unit value
   --> src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs:201:9
    |
201 |         let _ = pangocairo::show_layout(context, &layout);
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#let_unit_value
help: omit the `let` binding
    |
201 -         let _ = pangocairo::show_layout(context, &layout);
201 +         pangocairo::show_layout(context, &layout);
    |

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs:233:47
    |
233 |                 &query_table_cell_layout_spec(&cell_text, width, &column.body_style),
    |                                               ^^^^^^^^^^ help: change this to: `cell_text`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this let-binding has unit value
   --> src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs:239:13
    |
239 |             let _ = pangocairo::show_layout(context, &layout);
    |             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#let_unit_value
help: omit the `let` binding
    |
239 -             let _ = pangocairo::show_layout(context, &layout);
239 +             pangocairo::show_layout(context, &layout);
    |

warning: this `let...else` may be rewritten with the `?` operator
  --> src/ui/workspace/page_layout/editor/widgets/text.rs:41:5
   |
41 | /     let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
42 | |         return None;
43 | |     };
   | |______^ help: replace it with: `let object = objects.iter_mut().find(|object| object.id == object_id)?;`
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#question_mark

warning: this function has too many arguments (11/7)
   --> src/ui/workspace/page_layout/editor/widgets/text.rs:113:1
    |
113 | / pub(crate) fn build_text_frame_inspector(
114 | |     host: &gtk::Box,
115 | |     state: Rc<RefCell<EditorViewportState>>,
116 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...   |
124 | |     canvas: gtk::DrawingArea,
125 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/text.rs:238:1
    |
238 | / fn append_literal_text_controls(
239 | |     root: &gtk::Box,
240 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
241 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
246 | |     canvas: gtk::DrawingArea,
247 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/text.rs:270:1
    |
270 | / fn append_date_format_controls(
271 | |     root: &gtk::Box,
272 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
273 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
278 | |     canvas: gtk::DrawingArea,
279 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/text.rs:320:1
    |
320 | / fn append_text_style_widget(
321 | |     root: &gtk::Box,
322 | |     style: &TextStyleV1,
323 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...   |
328 | |     canvas: gtk::DrawingArea,
329 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (10/7)
   --> src/ui/workspace/page_layout/editor/widgets/text.rs:360:1
    |
360 | / fn append_optional_color_button_row<F>(
361 | |     root: &gtk::Box,
362 | |     label: &str,
363 | |     value: &str,
...   |
371 | | ) where
372 | |     F: Fn(&mut TextFrameObjectV1, Option<String>) + 'static,
    | |____________________________________________________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/text.rs:439:1
    |
439 | / fn append_border_controls(
440 | |     root: &gtk::Box,
441 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
442 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
447 | |     canvas: gtk::DrawingArea,
448 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: field assignment outside of initializer for an instance created with Default::default()
   --> src/ui/workspace/page_layout/editor/widgets/text.rs:485:25
    |
485 |                         border.color = color.text().to_string();
    |                         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
note: consider initializing the variable with `state::report_layout::StrokeV1 { color: color.text().to_string(), width: LengthV1::points(width.value()), ..Default::default() }` and removing relevant reassignments
   --> src/ui/workspace/page_layout/editor/widgets/text.rs:484:25
    |
484 |                         let mut border = StrokeV1::default();
    |                         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#field_reassign_with_default

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/text.rs:522:1
    |
522 | / fn connect_border_change(
523 | |     entry: &gtk::Entry,
524 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
525 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
530 | |     width: gtk::SpinButton,
531 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/text.rs:554:1
    |
554 | / fn connect_border_width_change(
555 | |     width: &gtk::SpinButton,
556 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
557 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
562 | |     color: gtk::Entry,
563 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (11/7)
  --> src/ui/workspace/page_layout/editor/widgets/watermark.rs:26:1
   |
26 | / pub(crate) fn build_watermark_inspector(
27 | |     host: &gtk::Box,
28 | |     state: Rc<RefCell<EditorViewportState>>,
29 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
...  |
37 | |     canvas: gtk::DrawingArea,
38 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this `let...else` may be rewritten with the `?` operator
   --> src/ui/workspace/page_layout/editor/widgets/watermark.rs:259:5
    |
259 | /     let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
260 | |         return None;
261 | |     };
    | |______^ help: replace it with: `let object = objects.iter_mut().find(|object| object.id == object_id)?;`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#question_mark

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/watermark.rs:274:1
    |
274 | / fn append_watermark_font_controls(
275 | |     root: &gtk::Box,
276 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
277 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
282 | |     canvas: gtk::DrawingArea,
283 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (10/7)
   --> src/ui/workspace/page_layout/editor/widgets/watermark.rs:343:1
    |
343 | / fn append_watermark_color_row<F>(
344 | |     root: &gtk::Box,
345 | |     label: &str,
346 | |     value: &str,
...   |
354 | | ) where
355 | |     F: Fn(&mut WatermarkObjectV1, String) + 'static,
    | |____________________________________________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/watermark.rs:377:1
    |
377 | / fn append_watermark_opacity_row(
378 | |     root: &gtk::Box,
379 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
380 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
385 | |     canvas: gtk::DrawingArea,
386 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/editor/widgets/watermark.rs:408:1
    |
408 | / fn append_watermark_repeat_row(
409 | |     root: &gtk::Box,
410 | |     objects: Rc<RefCell<Vec<PageObjectV1>>>,
411 | |     history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
...   |
416 | |     canvas: gtk::DrawingArea,
417 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (10/7)
  --> src/ui/workspace/page_layout/editor/windows/image_source_wizard.rs:31:1
   |
31 | / pub(crate) fn prompt_image_source_choice_dialog(
32 | |     transient_parent: Option<gtk::Window>,
33 | |     selected_path: PathBuf,
34 | |     bytes: Vec<u8>,
...  |
41 | |     apply_selection: Rc<dyn Fn(ImageSourceV1, String)>,
42 | | ) {
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: clamp-like pattern without using clamp function
   --> src/ui/workspace/page_layout/editor/windows/image_source_wizard.rs:922:17
    |
922 |       let scale = (f64::from(width) / surface_width)
    |  _________________^
923 | |         .min(f64::from(height) / surface_height)
924 | |         .min(1.0)
925 | |         .max(0.0);
    | |_________________^
    |
    = note: clamp will panic if max < min, min.is_nan(), or max.is_nan()
    = note: clamp returns NaN if the input is NaN
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#manual_clamp
help: replace with clamp
    |
922 ~     let scale = (f64::from(width) / surface_width)
923 ~         .min(f64::from(height) / surface_height).clamp(0.0, 1.0);
    |

warning: this function has too many arguments (12/7)
   --> src/ui/workspace/page_layout/editor/mod.rs:191:1
    |
191 | / fn build_editor_page(
192 | |     page_set: PageSetSummary,
193 | |     report_id: u64,
194 | |     report_title: String,
...   |
203 | |     on_objects_changed: impl Fn(String, Vec<PageObjectV1>) + Clone + 'static,
204 | | ) -> gtk::DrawingArea {
    | |_____________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (13/7)
   --> src/ui/workspace/page_layout/editor/mod.rs:481:1
    |
481 | / fn register_active_page_editor(
482 | |     report_id: u64,
483 | |     report_file_path: Option<PathBuf>,
484 | |     canvas: &gtk::DrawingArea,
...   |
494 | |     inspector_host: gtk::Box,
495 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (19/7)
   --> src/ui/workspace/page_layout/editor/mod.rs:656:1
    |
656 | / fn refresh_editor_sidebars(
657 | |     widget_tree_host: &gtk::Box,
658 | |     inspector_host: &gtk::Box,
659 | |     objects: &Rc<RefCell<Vec<PageObjectV1>>>,
...   |
675 | |     report_title: &str,
676 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/workspace/page_layout/editor/mod.rs:852:22
    |
852 |     history_changed: Option<&Rc<dyn Fn(bool, bool, bool)>>,
    |                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: this function has too many arguments (12/7)
   --> src/ui/workspace/page_layout/editor/mod.rs:840:1
    |
840 | / fn undo_last_page_edit(
841 | |     history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
842 | |     objects: &Rc<RefCell<Vec<PageObjectV1>>>,
843 | |     state: &Rc<RefCell<EditorViewportState>>,
...   |
852 | |     history_changed: Option<&Rc<dyn Fn(bool, bool, bool)>>,
853 | | ) -> bool {
    | |_________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/workspace/page_layout/editor/mod.rs:893:22
    |
893 |     history_changed: Option<&Rc<dyn Fn(bool, bool, bool)>>,
    |                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: this function has too many arguments (12/7)
   --> src/ui/workspace/page_layout/editor/mod.rs:881:1
    |
881 | / fn redo_last_page_edit(
882 | |     history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
883 | |     objects: &Rc<RefCell<Vec<PageObjectV1>>>,
884 | |     state: &Rc<RefCell<EditorViewportState>>,
...   |
893 | |     history_changed: Option<&Rc<dyn Fn(bool, bool, bool)>>,
894 | | ) -> bool {
    | |_________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: very complex type used. Consider factoring parts into `type` definitions
    --> src/ui/workspace/page_layout/editor/mod.rs:1015:22
     |
1015 |     history_changed: Option<Rc<dyn Fn(bool, bool, bool)>>,
     |                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: this function has too many arguments (12/7)
    --> src/ui/workspace/page_layout/editor/mod.rs:1004:1
     |
1004 | / fn refresh_selected_object_inspector(
1005 | |     inspector_host: &gtk::Box,
1006 | |     state: &Rc<RefCell<EditorViewportState>>,
1007 | |     objects: &Rc<RefCell<Vec<PageObjectV1>>>,
...    |
1016 | |     canvas: gtk::DrawingArea,
1017 | | ) {
     | |_^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (9/7)
    --> src/ui/workspace/page_layout/editor/mod.rs:1071:1
     |
1071 | / fn add_widget_to_page(
1072 | |     objects: &Rc<RefCell<Vec<PageObjectV1>>>,
1073 | |     selection_state: &Rc<RefCell<SelectionStateV1>>,
1074 | |     objects_changed: &Rc<dyn Fn()>,
...    |
1080 | |     kind: PageWidgetCreationKindV1,
1081 | | ) -> bool {
     | |_________^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/workspace/page_layout/renderer/page_renderer.rs:158:63
    |
158 |     render_page_widget_with_legacy_fallback(registry, widget, &context, &slice_context, draw_sink)
    |                                                               ^^^^^^^^ help: change this to: `context`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
  --> src/ui/workspace/page_layout/renderer/pdf.rs:69:67
   |
69 |                     build_image_xobject_spec(widget, image_frame, &plan, &mut next_ref)
   |                                                                   ^^^^^ help: change this to: `plan`
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/renderer/pdf.rs:203:1
    |
203 | / fn build_page_content(
204 | |     page: &PageRenderPageV1,
205 | |     page_width: f64,
206 | |     page_height: f64,
...   |
211 | |     pango_context: &pango::Context,
212 | | ) -> Vec<u8> {
    | |____________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/workspace/page_layout/renderer/pdf.rs:241:21
    |
241 |                     &text_frame,
    |                     ^^^^^^^^^^^ help: change this to: `text_frame`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/workspace/page_layout/renderer/pdf.rs:252:21
    |
252 |                     &current_date,
    |                     ^^^^^^^^^^^^^ help: change this to: `current_date`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/workspace/page_layout/renderer/pdf.rs:259:50
    |
259 |                 build_line_content(&mut content, &line, page_height);
    |                                                  ^^^^^ help: change this to: `line`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: field assignment outside of initializer for an instance created with Default::default()
   --> src/ui/workspace/page_layout/renderer/pdf.rs:381:17
    |
381 |                 style.font_size = *font_size;
    |                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
note: consider initializing the variable with `state::report_layout::TextStyleV1 { font_size: *font_size, ..Default::default() }` and removing relevant reassignments
   --> src/ui/workspace/page_layout/renderer/pdf.rs:380:17
    |
380 |                 let mut style = TextStyleV1::default();
    |                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#field_reassign_with_default

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/renderer/pdf.rs:455:5
    |
455 | /     if let Some(color) = &page_setup.background_color {
456 | |         if let Some((red, green, blue)) = parse_hex_color(color) {
457 | |             push_line(content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
458 | |             push_rect_fill(content, 0.0, 0.0, page_width, page_height);
...   |
461 | |     }
    | |_____^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
455 ~     if let Some(color) = &page_setup.background_color
456 ~         && let Some((red, green, blue)) = parse_hex_color(color) {
457 |             push_line(content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
458 |             push_rect_fill(content, 0.0, 0.0, page_width, page_height);
459 |             return;
460 ~         }
    |

warning: this function has too many arguments (9/7)
   --> src/ui/workspace/page_layout/renderer/pdf.rs:908:1
    |
908 | / fn emit_pdf_pango_text(
909 | |     content: &mut String,
910 | |     text: &str,
911 | |     style: &TextStyleV1,
...   |
917 | |     clip_height: f64,
918 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this call to `clone` can be replaced with `std::slice::from_ref`
   --> src/ui/workspace/page_layout/renderer/preview.rs:131:9
    |
131 |         &[request.query_name.clone()],
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ help: try: `std::slice::from_ref(&request.query_name)`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#cloned_ref_to_slice_refs
    = note: `#[warn(clippy::cloned_ref_to_slice_refs)]` on by default

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/renderer/preview.rs:421:5
    |
421 | /     if let Some(color) = &page_setup.background_color {
422 | |         if let Some((red, green, blue, _alpha)) = parse_hex_color(color) {
423 | |             context.set_source_rgb(red, green, blue);
424 | |             context.rectangle(0.0, 0.0, page_width, page_height);
...   |
428 | |     }
    | |_____^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
421 ~     if let Some(color) = &page_setup.background_color
422 ~         && let Some((red, green, blue, _alpha)) = parse_hex_color(color) {
423 |             context.set_source_rgb(red, green, blue);
...
426 |             return;
427 ~         }
    |

warning: this function has too many arguments (8/7)
   --> src/ui/workspace/page_layout/renderer/preview.rs:576:1
    |
576 | / fn draw_page_object(
577 | |     context: &gtk::cairo::Context,
578 | |     object: &PageObjectV1,
579 | |     report_title: &str,
...   |
584 | |     pango_context: &gtk::pango::Context,
585 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this let-binding has unit value
   --> src/ui/workspace/page_layout/renderer/preview.rs:648:5
    |
648 |     let _ = pangocairo::show_layout(context, &layout);
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#let_unit_value
help: omit the `let` binding
    |
648 -     let _ = pangocairo::show_layout(context, &layout);
648 +     pangocairo::show_layout(context, &layout);
    |

warning: this let-binding has unit value
   --> src/ui/workspace/page_layout/renderer/preview.rs:753:9
    |
753 |         let _ = pangocairo::show_layout(context, &layout);
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#let_unit_value
help: omit the `let` binding
    |
753 -         let _ = pangocairo::show_layout(context, &layout);
753 +         pangocairo::show_layout(context, &layout);
    |

warning: enclosing `Ok` and `?` operator are unneeded
   --> src/ui/workspace/page_layout/renderer/render_plan.rs:253:5
    |
253 | /     Ok(super::render_target::page_render_page_for_target(
254 | |         plan, target,
255 | |     )?)
    | |_______^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_question_mark
    = note: `#[warn(clippy::needless_question_mark)]` on by default
help: remove the enclosing `Ok` and `?` operator
    |
253 ~     super::render_target::page_render_page_for_target(
254 |         plan, target,
255 ~     )
    |

warning: deref which would be done by auto-deref
   --> src/ui/workspace/page_layout/renderer/viewer.rs:130:39
    |
130 |                 .drain_completed_jobs(&*page_tiles);
    |                                       ^^^^^^^^^^^^ help: try: `&page_tiles`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#explicit_auto_deref
    = note: `#[warn(clippy::explicit_auto_deref)]` on by default

warning: this function has too many arguments (9/7)
   --> src/ui/workspace/page_layout/renderer/viewer.rs:325:1
    |
325 | / fn rebuild_viewer_sections(
326 | |     content: &gtk::Box,
327 | |     scroller: &gtk::ScrolledWindow,
328 | |     page_sets: &[PageSetSummary],
...   |
334 | |     thumbnail_jobs: &Rc<RefCell<ViewerThumbnailJobQueueV1>>,
335 | | ) {
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/workspace/page_layout/renderer/viewer.rs:387:13
    |
387 |             &canvas_state,
    |             ^^^^^^^^^^^^^ help: change this to: `canvas_state`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this expression creates a reference which is immediately dereferenced by the compiler
   --> src/ui/workspace/page_layout/renderer/viewer.rs:390:13
    |
390 |             &page_widgets,
    |             ^^^^^^^^^^^^^ help: change this to: `page_widgets`
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#needless_borrow

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/renderer/viewer.rs:409:5
    |
409 | /     if let Some(focused_page) = &canvas_state_ref.selection.focused_page {
410 | |         if let Some(tile) = page_widgets.borrow().get(focused_page) {
411 | |             let tile_widget: gtk::Widget = tile.frame().upcast();
412 | |             ensure_focused_page_visible(scroller, &tile_widget, &canvas_state_ref.viewport);
413 | |         }
414 | |     }
    | |_____^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
409 ~     if let Some(focused_page) = &canvas_state_ref.selection.focused_page
410 ~         && let Some(tile) = page_widgets.borrow().get(focused_page) {
411 |             let tile_widget: gtk::Widget = tile.frame().upcast();
412 |             ensure_focused_page_visible(scroller, &tile_widget, &canvas_state_ref.viewport);
413 ~         }
    |

warning: this function has too many arguments (9/7)
   --> src/ui/workspace/page_layout/renderer/viewer.rs:425:1
    |
425 | / fn build_page_set_section(
426 | |     page_set: &PageSetSummary,
427 | |     report_title: &str,
428 | |     visible_rows: usize,
...   |
434 | |     thumbnail_jobs: &Rc<RefCell<ViewerThumbnailJobQueueV1>>,
435 | | ) -> gtk::Box {
    | |_____________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (10/7)
   --> src/ui/workspace/page_layout/renderer/viewer.rs:495:1
    |
495 | / fn build_page_grid(
496 | |     page_labels: &[String],
497 | |     tile_width_px: i32,
498 | |     tile_height_px: i32,
...   |
505 | |     thumbnail_jobs: &Rc<RefCell<ViewerThumbnailJobQueueV1>>,
506 | | ) -> gtk::Widget {
    | |________________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/renderer/viewer_navigation.rs:119:9
    |
119 | /         if let Some(last) = last_id {
120 | |             if p.page_set_id != *last {
121 | |                 set_index += 1;
122 | |             }
123 | |         }
    | |_________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
119 ~         if let Some(last) = last_id
120 ~             && p.page_set_id != *last {
121 |                 set_index += 1;
122 ~             }
    |

warning: this `if` statement can be collapsed
   --> src/ui/workspace/page_layout/renderer/viewer_navigation.rs:140:9
    |
140 | /         if let Some(last) = last_id {
141 | |             if p.page_set_id != *last {
142 | |                 current_set += 1;
143 | |             }
144 | |         }
    | |_________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#collapsible_if
help: collapse nested if block
    |
140 ~         if let Some(last) = last_id
141 ~             && p.page_set_id != *last {
142 |                 current_set += 1;
143 ~             }
    |

warning: this `impl` can be derived
  --> src/ui/workspace/page_layout/renderer/viewer_state.rs:81:1
   |
81 | / impl Default for PreviewSelectionStateV1 {
82 | |     fn default() -> Self {
83 | |         Self {
84 | |             focused_page: None,
...  |
89 | | }
   | |_^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute
   |
75 + #[derive(Default)]
76 | pub(crate) struct PreviewSelectionStateV1 {
   |

warning: this `impl` can be derived
   --> src/ui/workspace/page_layout/renderer/viewer_state.rs:97:1
    |
 97 | / impl Default for PreviewCanvasStateV1 {
 98 | |     fn default() -> Self {
 99 | |         Self {
100 | |             viewport: PreviewViewportStateV1::default(),
...   |
104 | | }
    | |_^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#derivable_impls
help: replace the manual implementation with a derive attribute
    |
 92 + #[derive(Default)]
 93 | pub(crate) struct PreviewCanvasStateV1 {
    |

warning: this loop could be written as a `while let` loop
   --> src/ui/workspace/page_layout/renderer/viewer_thumbnail.rs:136:9
    |
136 | /         loop {
137 | |             match self.receiver.try_recv() {
138 | |                 Ok(PageThumbnailJobMessageV1::Completed {
139 | |                     job_id,
...   |
184 | |         }
    | |_________^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#while_let_loop
    = note: `#[warn(clippy::while_let_loop)]` on by default
help: try
    |
136 ~         while let Ok(PageThumbnailJobMessageV1::Completed {
137 +                     job_id,
138 +                     page_ref,
139 +                     query_name,
140 +                     query_uuid,
141 +                     page_set_name,
142 +                     page_number,
143 +                     result,
144 +                 }) = self.receiver.try_recv() { .. }
    |

warning: casting to the same type is unnecessary (`f64` -> `f64`)
  --> src/ui/workspace/page_layout/renderer/viewer_viewport.rs:22:21
   |
22 |     let current_x = scroller.hadjustment().value() as f64;
   |                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ help: try: `scroller.hadjustment().value()`
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#unnecessary_cast
   = note: `#[warn(clippy::unnecessary_cast)]` on by default

warning: casting to the same type is unnecessary (`f64` -> `f64`)
  --> src/ui/workspace/page_layout/renderer/viewer_viewport.rs:23:21
   |
23 |     let current_y = scroller.vadjustment().value() as f64;
   |                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ help: try: `scroller.vadjustment().value()`
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#unnecessary_cast

warning: this function has too many arguments (9/7)
  --> src/ui/workspace/page_layout/renderer/viewer_viewport.rs:52:1
   |
52 | / pub(crate) fn compute_scroll_target(
53 | |     current_x: f64,
54 | |     current_y: f64,
55 | |     widget_x: f64,
...  |
61 | |     align_top: bool,
62 | | ) -> (f64, f64) {
   | |_______________^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this `if` has identical blocks
  --> src/ui/workspace/page_layout/renderer/viewer_viewport.rs:76:22
   |
76 |           if align_top {
   |  ______________________^
77 | |             widget_y
78 | |         } else if widget_y < current_y {
   | |_________^
   |
note: same as this
  --> src/ui/workspace/page_layout/renderer/viewer_viewport.rs:78:40
   |
78 |           } else if widget_y < current_y {
   |  ________________________________________^
79 | |             widget_y
80 | |         } else if widget_y + widget_height >= current_y + viewport_height {
   | |_________^
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#if_same_then_else
   = note: `#[warn(clippy::if_same_then_else)]` on by default

warning: clamp-like pattern without using clamp function
  --> src/ui/workspace/page_layout/renderer/viewer_zoom.rs:95:13
   |
95 |             page_count.min(5).max(1)
   |             ^^^^^^^^^^^^^^^^^^^^^^^^ help: replace with clamp: `page_count.clamp(1, 5)`
   |
   = note: clamp will panic if max < min
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#manual_clamp

warning: this function has too many arguments (11/7)
  --> src/ui/workspace/page_layout/mod.rs:37:1
   |
37 | / pub(crate) fn build_page_layout_widget(
38 | |     report_id: u64,
39 | |     page_layout: Option<&PageLayoutV1>,
40 | |     report_assets: &ReportAssetsV1,
...  |
48 | |     input_sender: relm4::Sender<WorkspaceInput>,
49 | | ) -> relm4::gtk::Widget {
   | |_______________________^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: very complex type used. Consider factoring parts into `type` definitions
   --> src/ui/workspace/page_layout/mod.rs:169:28
    |
169 |     let add_page_set_slot: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    |                            ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#type_complexity

warning: redundant closure
  --> src/ui/workspace/table/minimap/tiles/table.rs:43:41
   |
43 |                         .unwrap_or_else(|| empty_cell())
   |                                         ^^^^^^^^^^^^^^^ help: replace the closure with the function itself: `empty_cell`
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#redundant_closure
   = note: `#[warn(clippy::redundant_closure)]` on by default

warning: this function has too many arguments (11/7)
  --> src/ui/workspace/table/mod.rs:86:1
   |
86 | / pub(super) fn build_result_widget(
87 | |     query_result: &QueryResult,
88 | |     zoom_percent: f64,
89 | |     null_display: NullDisplayMode,
...  |
97 | |     input_sender: relm4::Sender<WorkspaceInput>,
98 | | ) -> gtk::Widget {
   | |________________^
   |
   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: large size difference between variants
   --> src/ui/workspace/mod.rs:135:1
    |
135 | /  pub(crate) enum WorkspaceInput {
136 | |      /// Replaces the rendered workspace snapshot with the latest application state.
137 | |      SyncState(AppState),
    | |      ------------------- the largest variant contains at least 760 bytes
138 | |      /// Requests a retry of the active report query after an inline failure.
...   |
157 | |/     PageLayoutChanged {
158 | ||         report_id: u64,
159 | ||         page_layout: PageLayoutV1,
160 | ||     },
    | ||_____- the second-largest variant contains at least 192 bytes
...   |
183 | |      MarkActiveEditSaved { report_id: u64 },
184 | |  }
    | |__^ the entire enum is at least 760 bytes
    |
    = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#large_enum_variant
help: consider boxing the large fields or introducing indirection in some other way to reduce the total size of the enum
    |
137 -     SyncState(AppState),
137 +     SyncState(Box<AppState>),
    |

warning: this function has too many arguments (20/7)
    --> src/ui/workspace/mod.rs:1161:1
     |
1161 | / fn build_active_report_widget(
1162 | |     layout: ReportLayout,
1163 | |     zoom_percent: f64,
1164 | |     null_display: NullDisplayMode,
...    |
1181 | |     input_sender: relm4::Sender<WorkspaceInput>,
1182 | | ) -> BuiltActiveReportWidget {
     | |____________________________^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: this function has too many arguments (11/7)
    --> src/ui/workspace/mod.rs:1235:1
     |
1235 | / fn build_table_query_stack(
1236 | |     query_views: &[TableQueryView<'_>],
1237 | |     active_query_index: usize,
1238 | |     zoom_percent: f64,
...    |
1246 | |     input_sender: relm4::Sender<WorkspaceInput>,
1247 | | ) -> gtk::Stack {
     | |_______________^
     |
     = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.95.0/index.html#too_many_arguments

warning: `akhsia` (bin "akhsia") generated 628 warnings (1 duplicate) (run `cargo clippy --fix --bin "akhsia" -p akhsia -- ` to apply 239 suggestions)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.14s

## cargo fmt --check Output


## cargo check Output

    Checking akhsia v0.1.0 (/home/ciasaboark/Projects/Akhsia)
warning: Gtk.ComboBox is deprecated
at <stdin> line 23 column 9:
  23 |        ComboBox driver_selector {
     |        ^
hint: Use [class@Gtk.DropDown] instead

warning: Gtk.ComboBox is deprecated
at <stdin> line 35 column 17:
  35 |                ComboBox driver_selector {
     |                ^
hint: Use [class@Gtk.DropDown] instead

warning: unused imports: `RecoveryConfigV1` and `calculate_v1_file_layout`
 --> src/akh_wrapper/read.rs:3:52
  |
3 |     AKH_V1_HEADER_RECOVERY_BLOCK_SIZE, ReadStatus, RecoveryConfigV1, WrappedReadResult,
  |                                                    ^^^^^^^^^^^^^^^^
4 |     WrapperError, blake3_hash, calculate_v1_file_layout, decode_checksum_table, decode_footer_v1,
  |                                ^^^^^^^^^^^^^^^^^^^^^^^^
  |
  = note: `#[warn(unused_imports)]` (part of `#[warn(unused)]`) on by default

warning: unused imports: `PageLayoutV1` and `QueryPageSetReconciliationResultV1`
  --> src/app.rs:49:38
   |
49 |     ExecutionState, OpenReportState, PageLayoutV1, QueryPageSetReconciliationResultV1, QueryPart,
   |                                      ^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `ReportAttachmentsV1`
 --> src/prompt_validation/report.rs:3:31
  |
3 | use crate::state::{QueryPart, ReportAttachmentsV1, ReportDefinition};
  |                               ^^^^^^^^^^^^^^^^^^^

warning: unused import: `ReportAttachmentsV1`
 --> src/query_execution/parameters.rs:3:47
  |
3 | use crate::state::{PromptDataType, QueryPart, ReportAttachmentsV1, ReportDefinition, ReportQuery};
  |                                               ^^^^^^^^^^^^^^^^^^^

warning: unused imports: `QueryExecutionBatchLabelV1`, `QueryExecutionConnectionGroupV1`, and `group_queries_by_connection`
  --> src/query_execution/mod.rs:11:52
   |
11 |     DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION, QueryExecutionBatchLabelV1,
   |                                                    ^^^^^^^^^^^^^^^^^^^^^^^^^^
12 |     QueryExecutionBatchViewModelV1, QueryExecutionConnectionGroupV1,
   |                                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
13 |     QueryExecutionConnectionSectionV1, QueryExecutionConnectionStatusV1, QueryExecutionQueryRowV1,
14 |     QueryExecutionQueryStatusV1, group_queries_by_connection, truncate_connection_and_query_label,
   |                                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `ConnectionBatchGateStateV1`, `ConnectionQueryBatchQueueV1`, and `ConnectionQueryWorkItemV1`
  --> src/query_execution/mod.rs:17:5
   |
17 |     ConnectionBatchGateStateV1, ConnectionManager, ConnectionQueryBatchQueueV1,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^
18 |     ConnectionQueryWorkItemV1,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `ReportAttachmentsV1`
 --> src/state/open_report_state.rs:8:5
  |
8 |     ReportAttachmentsV1, ReportDefinition, ReportEdit, ReportPreview, ReportSelection,
  |     ^^^^^^^^^^^^^^^^^^^

warning: unused imports: `QueryColumnMatchV1`, `match_query_column`, `refresh_query_table_columns`, `saved_query_table_column_from_current`, and `stable_query_column_key`
  --> src/state/mod.rs:33:46
   |
33 |     ColumnValueTypeV1, CurrentQueryColumnV1, QueryColumnMatchV1, match_query_column,
   |                                              ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^
34 |     reconcile_query_table_columns, refresh_query_table_columns,
   |                                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^
35 |     saved_query_table_column_from_current, stable_query_column_key,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `build_connection_editor_validation_updater as build_odbc_connection_editor_validation_updater` and `rebuild_dynamic_fields as rebuild_odbc_dynamic_fields`
  --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:16:5
   |
16 |     build_connection_editor_validation_updater as build_odbc_connection_editor_validation_updater,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
17 |     editor_profile_from_controls as build_odbc_editor_profile_from_controls,
18 |     rebuild_dynamic_fields as rebuild_odbc_dynamic_fields,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `prelude::*`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:11:50
   |
11 | use relm4::gtk::{self, TemplateChild, gdk, glib, prelude::*, subclass::prelude::*};
   |                                                  ^^^^^^^^^^

warning: unused import: `std::cell::RefCell`
 --> src/ui/blueprint/manage_connections/schema_editor/mod.rs:8:5
  |
8 | use std::cell::RefCell;
  |     ^^^^^^^^^^^^^^^^^^

warning: unused import: `std::rc::Rc`
 --> src/ui/blueprint/manage_connections/schema_editor/mod.rs:9:5
  |
9 | use std::rc::Rc;
  |     ^^^^^^^^^^^

warning: unused imports: `add_user_schema`, `delete_schema_entry`, and `set_schema_entry_enabled`
  --> src/ui/blueprint/manage_connections/schema_editor/mod.rs:14:39
   |
14 |     SchemaListState, SchemaUiContext, add_user_schema, delete_schema_entry, rebuild_schema_list,
   |                                       ^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^
15 |     refresh_found_schemas, refresh_parent_panes, set_all_schema_entries_enabled,
16 |     set_schema_entry_enabled, should_auto_fetch_schemas, show_add_schema_dialog,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `time_format_uses_12_hour`
  --> src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs:20:70
   |
20 |     SelectedTime, current_time, format_time, parse_time_with_format, time_format_uses_12_hour,
   |                                                                      ^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `relm4::gtk::prelude::*`
 --> src/ui/blueprint_pipeline.rs:7:5
  |
7 | use relm4::gtk::prelude::*;
  |     ^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `odbc_api::Environment`
 --> src/ui/manage_connections.rs:5:5
  |
5 | use odbc_api::Environment;
  |     ^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `relm4::gtk::glib::types::StaticType`
 --> src/ui/manage_connections.rs:9:5
  |
9 | use relm4::gtk::glib::types::StaticType;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `DialogFieldWidget as OdbcDialogFieldWidget`, `build_connection_editor_validation_updater as build_odbc_connection_editor_validation_updater`, `build_driver_selector as build_odbc_driver_selector`, `populate_driver_selector as populate_odbc_driver_selector`, `rebuild_dynamic_fields as rebuild_odbc_dynamic_fields`, `selected_driver_name as selected_odbc_driver_name`, and `set_driver_selector_to_name as set_odbc_driver_selector_to_name`
  --> src/ui/manage_connections.rs:25:5
   |
25 |     DialogFieldWidget as OdbcDialogFieldWidget,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
26 |     build_connection_editor_validation_updater as build_odbc_connection_editor_validation_updater,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
27 |     build_driver_selector as build_odbc_driver_selector,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
28 |     editor_profile_from_controls as build_odbc_editor_profile_from_controls,
29 |     populate_driver_selector as populate_odbc_driver_selector,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
30 |     rebuild_dynamic_fields as rebuild_odbc_dynamic_fields,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
31 |     selected_driver_name as selected_odbc_driver_name,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
32 |     set_driver_selector_to_name as set_odbc_driver_selector_to_name,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `ERROR_DIALOG_STYLE_CLASS` and `install_error_dialog_css`
  --> src/ui/new_report_dialog.rs:25:17
   |
25 | use crate::ui::{ERROR_DIALOG_STYLE_CLASS, install_error_dialog_css};
   |                 ^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `PageOrientationV1`
 --> src/ui/workspace/page_layout/common/layout_adapter.rs:7:37
  |
7 |     PageDefinitionV1, PageLayoutV1, PageOrientationV1, PageSetupV1,
  |                                     ^^^^^^^^^^^^^^^^^

warning: unused import: `DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1`
 --> src/ui/workspace/page_layout/common/query_table.rs:3:5
  |
3 |     DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1, QueryTableTypographyV1,
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `relm4::gtk`
 --> src/ui/workspace/page_layout/common/text_layout.rs:3:5
  |
3 | use relm4::gtk;
  |     ^^^^^^^^^^

warning: unused import: `crate::state::TextRunV1`
  --> src/ui/workspace/page_layout/editor/canvas.rs:12:5
   |
12 | use crate::state::TextRunV1;
   |     ^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `TextAlignmentV1`, `TextOverflowModeV1`, `TextStyleV1`, and `WatermarkPresetV1`
  --> src/ui/workspace/page_layout/editor/canvas.rs:15:60
   |
15 |     PageSetupV1, QueryResult, RectV1, ReportAttachmentsV1, TextAlignmentV1, TextFrameObjectV1,
   |                                                            ^^^^^^^^^^^^^^^
16 |     TextOverflowModeV1, TextRenderContextV1, TextStyleV1, WatermarkObjectV1, WatermarkPresetV1,
   |     ^^^^^^^^^^^^^^^^^^                       ^^^^^^^^^^^                     ^^^^^^^^^^^^^^^^^

warning: unused imports: `QueryTableFrameObjectV1` and `TextFrameObjectV1`
  --> src/ui/workspace/page_layout/editor/inspector.rs:9:63
   |
 9 |     EditHistory, PageFrameV1, PageObjectKindV1, PageObjectV1, QueryTableFrameObjectV1,
   |                                                               ^^^^^^^^^^^^^^^^^^^^^^^
10 |     ReportAssetsV1, ReportAttachmentsV1, TextFrameObjectV1,
   |                                          ^^^^^^^^^^^^^^^^^

warning: unused import: `std::rc::Rc`
 --> src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs:1:5
  |
1 | use std::rc::Rc;
  |     ^^^^^^^^^^^

warning: unused import: `LengthUnitV1`
 --> src/ui/workspace/page_layout/editor/page_sets/details.rs:8:5
  |
8 |     LengthUnitV1, LengthV1, PageDefinitionV1, PageOrientationV1, PageSetupV1, PageUnitSystemV1,
  |     ^^^^^^^^^^^^

warning: unused imports: `build` and `install_edit_handler`
 --> src/ui/workspace/page_layout/editor/page_sets/mod.rs:8:47
  |
8 | pub(crate) use browser::{append_new_page_set, build, install_edit_handler};
  |                                               ^^^^^  ^^^^^^^^^^^^^^^^^^^^

warning: unused import: `details::PageSetDetailsPanel`
 --> src/ui/workspace/page_layout/editor/page_sets/mod.rs:9:16
  |
9 | pub(crate) use details::PageSetDetailsPanel;
  |                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `QueryTableObjectV1`
 --> src/ui/workspace/page_layout/editor/widget_tree.rs:9:78
  |
9 |     PageObjectKindV1, PageObjectV1, QueryColumnSourceV1, QueryTableColumnV1, QueryTableObjectV1,
  |                                                                              ^^^^^^^^^^^^^^^^^^

warning: unused imports: `decoded_image_to_cairo_surface`, `fit_image_to_frame`, and `resolve_image_source`
  --> src/ui/workspace/page_layout/editor/mod.rs:22:5
   |
22 |     decoded_image_to_cairo_surface, fit_image_to_frame, resolve_image_source,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^

warning: unused import: `crate::state::FrameOriginV1`
  --> src/ui/workspace/page_layout/editor/mod.rs:24:5
   |
24 | use crate::state::FrameOriginV1;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `LengthUnitV1`, `PageUnitSystemV1`, `TextAlignmentV1`, `TextOverflowModeV1`, `TextRenderContextV1`, `TextRunV1`, `TextStyleV1`, and `WatermarkPresetV1`
  --> src/ui/workspace/page_layout/editor/mod.rs:27:20
   |
27 |     ImageSourceV1, LengthUnitV1, LengthV1, LineObjectV1, PageFrameV1, PageLayoutEdit,
   |                    ^^^^^^^^^^^^
28 |     PageObjectKindV1, PageObjectV1, PageSetupV1, PageUnitSystemV1, QueryResult,
   |                                                  ^^^^^^^^^^^^^^^^
29 |     QueryTableFrameObjectV1, QueryTableObjectV1, RectV1, ReportAssetsV1, ReportAttachmentsV1,
30 |     StrokeV1, TextAlignmentV1, TextFrameObjectV1, TextOverflowModeV1, TextRenderContextV1,
   |               ^^^^^^^^^^^^^^^                     ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^
31 |     TextRunV1, TextStyleV1, WatermarkObjectV1, WatermarkPresetV1,
   |     ^^^^^^^^^  ^^^^^^^^^^^                     ^^^^^^^^^^^^^^^^^

warning: unused imports: `hex_from_rgba`, `parse_hex_color`, and `rgba_from_hex`
  --> src/ui/workspace/page_layout/editor/mod.rs:35:5
   |
35 |     hex_from_rgba, parse_hex_color, rgba_from_hex,
   |     ^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^

warning: unused imports: `draw_page` and `ordered_page_objects_for_draw`
  --> src/ui/workspace/page_layout/editor/mod.rs:41:23
   |
41 |     draw_editor_view, draw_page, ordered_page_objects_for_draw,
   |                       ^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `PointRect`, `cursor_names_for_drag_mode`, `drag_snap_point_for_rect`, `handle_size_points`, `hit_test_objects`, `nearby_object_edges`, `page_height_points`, `page_width_points`, `rect_contains_point`, `rect_from_points`, `rect_to_points`, `resize_handle_centers`, `resized_rect`, `select_object_at`, `selected_object_drag_mode`, `selected_object_interaction`, `selected_resize_handle`, `set_cursor_from_names`, `set_pan_cursor`, `snap_drag_rect`, `snap_margin_axis`, `snap_moving_rect`, `snap_position_to_object_edges`, `snap_resizing_rect`, `snap_value_to_step`, `transformed_drag_rect`, `update_object_frame_from_drag`, and `update_object_frame_from_inspector`
  --> src/ui/workspace/page_layout/editor/mod.rs:48:5
   |
48 |     PointRect, clear_box_children, cursor_names_for_drag_mode, drag_snap_point_for_rect,
   |     ^^^^^^^^^                      ^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^
49 |     handle_size_points, hit_test_objects, nearby_object_edges, page_height_points,
   |     ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^
50 |     page_width_points, rect_contains_point, rect_from_points, rect_to_points,
   |     ^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^
51 |     resize_handle_centers, resized_rect, select_object_at, selected_object_drag_mode,
   |     ^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^
52 |     selected_object_interaction, selected_resize_handle, set_cursor_from_names, set_pan_cursor,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^
53 |     snap_drag_rect, snap_margin_axis, snap_moving_rect, snap_position_to_object_edges,
   |     ^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
54 |     snap_resizing_rect, snap_value_to_step, transformed_drag_rect, update_object_frame_from_drag,
   |     ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
55 |     update_object_frame_from_inspector,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `SelectionPropertyStateV1`
  --> src/ui/workspace/page_layout/editor/mod.rs:58:5
   |
58 |     SelectionPropertyStateV1, SelectionStateV1, SelectionTargetV1,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `build_image_frame_inspector`
  --> src/ui/workspace/page_layout/editor/mod.rs:62:5
   |
62 |     build_image_frame_inspector, set_image_frame_snapshot,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `crate::ui::workspace::page_layout::editor::widgets::query_table::page_continuation_count`
  --> src/ui/workspace/page_layout/editor/mod.rs:65:5
   |
65 | use crate::ui::workspace::page_layout::editor::widgets::query_table::page_continuation_count;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `crate::ui::workspace::page_layout::editor::widgets::query_table::selection::build_query_table_inspector_for_selection`
  --> src/ui/workspace/page_layout/editor/mod.rs:66:5
   |
66 | use crate::ui::workspace::page_layout::editor::widgets::query_table::selection::build_query_table_inspector_for_selection;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `std::collections::HashMap`
 --> src/ui/workspace/page_layout/renderer/page_renderer.rs:3:5
  |
3 | use std::collections::HashMap;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `ImageFrameObjectV1`, `LengthV1`, `PageSetupV1`, `RectV1`, and `TextFrameObjectV1`
 --> src/ui/workspace/page_layout/renderer/page_renderer.rs:5:20
  |
5 | use crate::state::{ImageFrameObjectV1, LengthV1, PageSetupV1, RectV1, TextFrameObjectV1};
  |                    ^^^^^^^^^^^^^^^^^^  ^^^^^^^^  ^^^^^^^^^^^  ^^^^^^  ^^^^^^^^^^^^^^^^^

warning: unused import: `page_render_results_for_plan`
 --> src/ui/workspace/page_layout/renderer/page_renderer.rs:8:48
  |
8 | use super::render_result::{PageRenderResultV1, page_render_results_for_plan};
  |                                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `render_page_widget`
  --> src/ui/workspace/page_layout/renderer/page_renderer.rs:11:54
   |
11 |     PageRenderError, PageRenderableWidgetRegistryV1, render_page_widget,
   |                                                      ^^^^^^^^^^^^^^^^^^

warning: unused import: `PageRenderDrawOperationV1`
  --> src/ui/workspace/page_layout/renderer/page_renderer.rs:15:5
   |
15 |     PageRenderDrawOperationV1, PageRenderDrawSinkRecordingV1, PageRenderDrawSinkV1,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `super::widget_slice_context::PageRenderWidgetSliceContextV1`
  --> src/ui/workspace/page_layout/renderer/page_renderer.rs:17:5
   |
17 | use super::widget_slice_context::PageRenderWidgetSliceContextV1;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `PageRenderWidgetKindV1`
  --> src/ui/workspace/page_layout/renderer/page_renderer.rs:19:41
   |
19 |     PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1, PageRenderWidgetV1,
   |                                         ^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `ReportAssetsV1`
 --> src/ui/workspace/page_layout/renderer/pdf.rs:7:31
  |
7 |     PaperSizeV1, QueryResult, ReportAssetsV1, TextFrameObjectV1, TextRenderContextV1, TextStyleV1,
  |                               ^^^^^^^^^^^^^^

warning: unused import: `relm4::gtk`
  --> src/ui/workspace/page_layout/renderer/pdf.rs:23:5
   |
23 | use relm4::gtk;
   |     ^^^^^^^^^^

warning: unused imports: `TextAlignmentV1` and `TextOverflowModeV1`
  --> src/ui/workspace/page_layout/renderer/preview.rs:9:77
   |
 9 |     PageObjectV1, QueryResult, RectV1, ReportAssetsV1, ReportAttachmentsV1, TextAlignmentV1,
   |                                                                             ^^^^^^^^^^^^^^^
10 |     TextFrameObjectV1, TextOverflowModeV1, TextRenderContextV1, TextStyleV1, WatermarkObjectV1,
   |                        ^^^^^^^^^^^^^^^^^^

warning: unused import: `crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1`
   --> src/ui/workspace/page_layout/renderer/render_plan.rs:334:9
    |
334 |     use crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1;
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `PaperSizeV1`
 --> src/ui/workspace/page_layout/renderer/render_result.rs:3:33
  |
3 | use crate::state::{PageSetupV1, PaperSizeV1, RectV1};
  |                                 ^^^^^^^^^^^

warning: unused import: `super::page_renderer::render_page_layout_target`
 --> src/ui/workspace/page_layout/renderer/tests.rs:3:5
  |
3 | use super::page_renderer::render_page_layout_target;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `super::pdf::render_page_result_to_pdf_bytes`
 --> src/ui/workspace/page_layout/renderer/tests.rs:4:5
  |
4 | use super::pdf::render_page_result_to_pdf_bytes;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `render_page_result_to_preview_cairo` and `render_page_result_to_preview_widget`
 --> src/ui/workspace/page_layout/renderer/tests.rs:5:22
  |
5 | use super::preview::{render_page_result_to_preview_cairo, render_page_result_to_preview_widget};
  |                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `PageRenderResultV1` and `page_render_results_for_plan`
 --> src/ui/workspace/page_layout/renderer/tests.rs:7:28
  |
7 | use super::render_result::{PageRenderResultV1, page_render_results_for_plan};
  |                            ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `PageRenderTargetV1`, `page_render_page_for_target`, and `validate_page_render_target`
 --> src/ui/workspace/page_layout/renderer/tests.rs:9:5
  |
9 |     PageRenderTargetV1, page_render_page_for_target, validate_page_render_target,
  |     ^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `super::widget_dispatch::PageRenderableWidgetRegistryV1`
  --> src/ui/workspace/page_layout/renderer/tests.rs:11:5
   |
11 | use super::widget_dispatch::PageRenderableWidgetRegistryV1;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `PageRenderDrawOperationV1` and `PageRenderDrawSinkRecordingV1`
  --> src/ui/workspace/page_layout/renderer/tests.rs:13:5
   |
13 |     PageRenderDrawOperationV1, PageRenderDrawSinkRecordingV1, PageRenderDrawSinkV1,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `super::widget_slice_context::PageRenderWidgetSliceContextV1`
  --> src/ui/workspace/page_layout/renderer/tests.rs:16:5
   |
16 | use super::widget_slice_context::PageRenderWidgetSliceContextV1;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `ImageFrameObjectV1` and `PageSetupV1`
  --> src/ui/workspace/page_layout/renderer/tests.rs:17:20
   |
17 | use crate::state::{ImageFrameObjectV1, LengthV1, PageSetupV1, RectV1};
   |                    ^^^^^^^^^^^^^^^^^^            ^^^^^^^^^^^

warning: unused imports: `PageRenderPageV1`, `PageRenderPlanV1`, `PageRenderWidgetKindV1`, and `PageRenderWidgetV1`
  --> src/ui/workspace/page_layout/renderer/tests.rs:19:5
   |
19 |     PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1, PageRenderWidgetV1,
   |     ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^

warning: unused import: `relm4::gtk`
  --> src/ui/workspace/page_layout/renderer/tests.rs:21:5
   |
21 | use relm4::gtk;
   |     ^^^^^^^^^^

warning: unused imports: `derive_page_render_plan` and `render_plan_pages`
  --> src/ui/workspace/page_layout/renderer/viewer.rs:12:5
   |
12 |     derive_page_render_plan, render_plan_pages,
   |     ^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^

warning: unused imports: `PreviewNavigationDirectionV1` and `move_focus_by_direction`
  --> src/ui/workspace/page_layout/renderer/viewer.rs:19:5
   |
19 |     PreviewNavigationDirectionV1, build_rendered_page_order, install_preview_key_controller,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
20 |     move_focus_by_direction,
   |     ^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `std::cell::RefCell`
 --> src/ui/workspace/page_layout/renderer/viewer_zoom.rs:1:5
  |
1 | use std::cell::RefCell;
  |     ^^^^^^^^^^^^^^^^^^

warning: unused import: `std::rc::Rc`
 --> src/ui/workspace/page_layout/renderer/viewer_zoom.rs:2:5
  |
2 | use std::rc::Rc;
  |     ^^^^^^^^^^^

warning: unused imports: `PageLayoutV1` and `QueryResult`
 --> src/ui/workspace/page_layout/renderer/viewer_zoom.rs:7:20
  |
7 | use crate::state::{PageLayoutV1, QueryResult};
  |                    ^^^^^^^^^^^^  ^^^^^^^^^^^

warning: unused imports: `derive_page_render_plan` and `render_plan_pages`
  --> src/ui/workspace/page_layout/renderer/viewer_zoom.rs:10:5
   |
10 |     derive_page_render_plan, render_plan_pages,
   |     ^^^^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^

warning: unused import: `std::collections::VecDeque`
 --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:3:5
  |
3 | use std::collections::VecDeque;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `super::render_target::PageRenderTargetV1`
 --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:8:5
  |
8 | use super::render_target::PageRenderTargetV1;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `renderer::render_plan::derive_page_render_plan`
  --> src/ui/workspace/page_layout/mod.rs:88:16
   |
88 | pub(crate) use renderer::render_plan::derive_page_render_plan;
   |                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused imports: `PageRenderPageRoleV1`, `PageRenderPageV1`, `PageRenderPlanV1`, `PageRenderWidgetKindV1`, and `PageRenderWidgetV1`
  --> src/ui/workspace/page_layout/mod.rs:90:5
   |
90 |     PageRenderPageRoleV1, PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1,
   |     ^^^^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^^^^^^^^^
91 |     PageRenderWidgetV1,
   |     ^^^^^^^^^^^^^^^^^^

warning: unused imports: `ReportEditorQueryDiffV1` and `compute_report_editor_query_diff`
  --> src/ui/mod.rs:32:62
   |
32 |     EditReportDraft, NewReportDraft, ReportDialogInitialTab, ReportEditorQueryDiffV1,
   |                                                              ^^^^^^^^^^^^^^^^^^^^^^^
33 |     ReportEditorQueryDiffV2, SqlCompletionMetadataProvider, compute_report_editor_query_diff,
   |                                                             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `blueprint_pipeline::init as init_blueprint_pipeline`
  --> src/ui/mod.rs:47:16
   |
47 | pub(crate) use blueprint_pipeline::init as init_blueprint_pipeline;
   |                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `prelude`
 --> src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs:9:45
  |
9 | use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};
  |                                             ^^^^^^^

warning: unused variable: `parent`
    --> src/app.rs:4857:5
     |
4857 |     parent: &gtk::ApplicationWindow,
     |     ^^^^^^ help: if this is intentional, prefix it with an underscore: `_parent`
     |
     = note: `#[warn(unused_variables)]` (part of `#[warn(unused)]`) on by default

warning: unused variable: `parent_for_closure`
    --> src/app.rs:5336:9
     |
5336 |     let parent_for_closure = parent.clone();
     |         ^^^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_parent_for_closure`

warning: unused variable: `parent_for_closure`
    --> src/app.rs:5392:9
     |
5392 |     let parent_for_closure = parent.clone();
     |         ^^^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_parent_for_closure`

warning: unused variable: `original_pixels`
   --> src/image_support.rs:360:9
    |
360 |     let original_pixels = (original_width as f64) * (original_height as f64);
    |         ^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_original_pixels`

warning: unused variable: `report_id`
   --> src/query_execution/connection_manager.rs:278:9
    |
278 |         report_id: u64,
    |         ^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_report_id`

warning: unused variable: `execution_token`
   --> src/query_execution/connection_manager.rs:279:9
    |
279 |         execution_token: u64,
    |         ^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_execution_token`

warning: variable does not need to be mutable
   --> src/report_storage.rs:552:9
    |
552 |     let mut report = stored_report.report;
    |         ----^^^^^^
    |         |
    |         help: remove this `mut`
    |
    = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:472:37
    |
472 |     pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
    |                                     ----^^^^
    |                                     |
    |                                     help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:502:30
    |
502 |     pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
    |                              ----^^^^
    |                              |
    |                              help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:508:32
    |
508 |     pub(crate) fn with_message(mut self, message: impl AsRef<str>) -> Self {
    |                                ----^^^^
    |                                |
    |                                help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:514:39
    |
514 |     pub(crate) fn with_markup_message(mut self, markup: impl AsRef<str>) -> Self {
    |                                       ----^^^^
    |                                       |
    |                                       help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:520:50
    |
520 |     pub(crate) fn with_body<W: IsA<gtk::Widget>>(mut self, widget: &W) -> Self {
    |                                                  ----^^^^
    |                                                  |
    |                                                  help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:527:9
    |
527 |         mut self,
    |         ----^^^^
    |         |
    |         help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:538:9
    |
538 |         mut self,
    |         ----^^^^
    |         |
    |         help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:549:9
    |
549 |         mut self,
    |         ----^^^^
    |         |
    |         help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/alert_dialog/mod.rs:560:9
    |
560 |         mut self,
    |         ----^^^^
    |         |
    |         help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:318:37
    |
318 |     pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
    |                                     ----^^^^
    |                                     |
    |                                     help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:345:30
    |
345 |     pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
    |                              ----^^^^
    |                              |
    |                              help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:352:33
    |
352 |     pub(crate) fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
    |                                 ----^^^^
    |                                 |
    |                                 help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:359:36
    |
359 |     pub(crate) fn with_description(mut self, description: impl Into<String>) -> Self {
    |                                    ----^^^^
    |                                    |
    |                                    help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:366:32
    |
366 |     pub(crate) fn with_message(mut self, message: impl Into<String>) -> Self {
    |                                ----^^^^
    |                                |
    |                                help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:373:59
    |
373 |     pub(crate) fn with_extra_content<W: IsA<gtk::Widget>>(mut self, widget: Option<&W>) -> Self {
    |                                                           ----^^^^
    |                                                           |
    |                                                           help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:379:37
    |
379 |     pub(crate) fn with_cancel_label(mut self, label: impl Into<String>) -> Self {
    |                                     ----^^^^
    |                                     |
    |                                     help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:386:38
    |
386 |     pub(crate) fn with_discard_label(mut self, label: impl Into<String>) -> Self {
    |                                      ----^^^^
    |                                      |
    |                                      help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:393:44
    |
393 |     pub(crate) fn with_save_button_visible(mut self, visible: bool) -> Self {
    |                                            ----^^^^
    |                                            |
    |                                            help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:399:35
    |
399 |     pub(crate) fn with_save_label(mut self, label: impl Into<String>) -> Self {
    |                                   ----^^^^
    |                                   |
    |                                   help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:406:48
    |
406 |     pub(crate) fn on_cancel<F: Fn() + 'static>(mut self, callback: F) -> Self {
    |                                                ----^^^^
    |                                                |
    |                                                help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:412:49
    |
412 |     pub(crate) fn on_discard<F: Fn() + 'static>(mut self, callback: F) -> Self {
    |                                                 ----^^^^
    |                                                 |
    |                                                 help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/discard_dialog/mod.rs:418:46
    |
418 |     pub(crate) fn on_save<F: Fn() + 'static>(mut self, callback: F) -> Self {
    |                                              ----^^^^
    |                                              |
    |                                              help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:263:30
    |
263 |     pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
    |                              ----^^^^
    |                              |
    |                              help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:270:33
    |
270 |     pub(crate) fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
    |                                 ----^^^^
    |                                 |
    |                                 help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:277:37
    |
277 |     pub(crate) fn with_button_label(mut self, label: impl Into<String>) -> Self {
    |                                     ----^^^^
    |                                     |
    |                                     help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:284:34
    |
284 |     pub(crate) fn with_icon_name(mut self, icon_name: impl Into<String>) -> Self {
    |                                  ----^^^^
    |                                  |
    |                                  help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:291:39
    |
291 |     pub(crate) fn with_markup_message(mut self, markup: impl Into<String>) -> Self {
    |                                       ----^^^^
    |                                       |
    |                                       help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:312:37
    |
312 |     pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
    |                                     ----^^^^
    |                                     |
    |                                     help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/error_dialog/mod.rs:319:58
    |
319 |     pub(crate) fn with_close_callback<F: Fn() + 'static>(mut self, callback: F) -> Self {
    |                                                          ----^^^^
    |                                                          |
    |                                                          help: remove this `mut`

warning: unused variable: `prompt`
   --> src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs:324:9
    |
324 |         prompt: &ReportPrompt,
    |         ^^^^^^ help: if this is intentional, prefix it with an underscore: `_prompt`

warning: unused variable: `validity_state`
   --> src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs:426:13
    |
426 |         let validity_state = self.validity_state.clone();
    |             ^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_validity_state`

warning: variable does not need to be mutable
   --> src/ui/blueprint/rename_item_dialog/mod.rs:250:30
    |
250 |     pub(crate) fn with_title(mut self, title: impl Into<String>) -> Self {
    |                              ----^^^^
    |                              |
    |                              help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/rename_item_dialog/mod.rs:257:33
    |
257 |     pub(crate) fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
    |                                 ----^^^^
    |                                 |
    |                                 help: remove this `mut`

warning: variable does not need to be mutable
   --> src/ui/blueprint/rename_item_dialog/mod.rs:264:36
    |
264 |     pub(crate) fn with_description(mut self, description: impl Into<String>) -> Self {
    |                                    ----^^^^
    |                                    |
    |                                    help: remove this `mut`

warning: unused variable: `next_connection_id`
   --> src/ui/manage_connections.rs:208:21
    |
208 |                 let next_connection_id = next_connection_id.clone();
    |                     ^^^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_next_connection_id`

warning: variable does not need to be mutable
   --> src/ui/manage_connections.rs:423:25
    |
423 |                     let mut updated_profile = ConnectionProfile {
    |                         ----^^^^^^^^^^^^^^^
    |                         |
    |                         help: remove this `mut`

warning: unused variable: `next_connection_id`
   --> src/ui/manage_connections.rs:359:17
    |
359 |             let next_connection_id = next_connection_id.clone();
    |                 ^^^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_next_connection_id`

warning: unused variable: `dialog`
   --> src/ui/report_editor/query_tab.rs:643:9
    |
643 |     let dialog = AkhRenameItemDialog::new(current_name, move |new_name| {
    |         ^^^^^^ help: if this is intentional, prefix it with an underscore: `_dialog`

warning: value assigned to `created_page_set_names` is never read
   --> src/ui/workspace/page_layout/common/layout_adapter.rs:265:51
    |
265 |     let mut created_page_set_names: Vec<String> = Vec::new();
    |                                                   ^^^^^^^^^^
    |
    = help: maybe it is overwritten before being read?
    = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

warning: unused variable: `parent`
  --> src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs:39:14
   |
39 |     let Some(parent) = source_widget
   |              ^^^^^^ help: if this is intentional, prefix it with an underscore: `_parent`

warning: unused variable: `parent`
  --> src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs:73:14
   |
73 |     let Some(parent) = source_widget
   |              ^^^^^^ help: if this is intentional, prefix it with an underscore: `_parent`

warning: unused variable: `assets_changed`
   --> src/ui/workspace/page_layout/editor/widgets/image.rs:248:25
    |
248 |                     let assets_changed = assets_changed.clone();
    |                         ^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_assets_changed`

warning: unused variable: `assets`
  --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:34:5
   |
34 |     assets: Rc<RefCell<crate::state::ReportAssetsV1>>,
   |     ^^^^^^ help: if this is intentional, prefix it with an underscore: `_assets`

warning: unused variable: `attachments`
  --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:35:5
   |
35 |     attachments: Rc<RefCell<crate::state::ReportAttachmentsV1>>,
   |     ^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_attachments`

warning: unused variable: `report_file_path`
  --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:36:5
   |
36 |     report_file_path: Option<PathBuf>,
   |     ^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_report_file_path`

warning: unused variable: `assets_changed`
  --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:37:5
   |
37 |     assets_changed: Rc<dyn Fn()>,
   |     ^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_assets_changed`

warning: unused variable: `attachments_changed`
  --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:38:5
   |
38 |     attachments_changed: Rc<dyn Fn()>,
   |     ^^^^^^^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_attachments_changed`

warning: unused variable: `object_frame`
   --> src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs:167:5
    |
167 |     object_frame: PageFrameV1,
    |     ^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_object_frame`

warning: unused variable: `assets`
   --> src/ui/workspace/page_layout/editor/mod.rs:276:13
    |
276 |         let assets = assets.clone();
    |             ^^^^^^ help: if this is intentional, prefix it with an underscore: `_assets`

warning: unused variable: `pango_context`
   --> src/ui/workspace/page_layout/renderer/pdf.rs:356:5
    |
356 |     pango_context: &pango::Context,
    |     ^^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_pango_context`

warning: unused variable: `layout_width`
   --> src/ui/workspace/page_layout/renderer/preview.rs:645:10
    |
645 |     let (layout_width, layout_height) = layout.pixel_size();
    |          ^^^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_layout_width`

warning: type `alert_dialog::AlertDialogButtonState` is more private than the item `alert_dialog::imp::AkhAlertDialogContent::cancel_button`
   --> src/ui/blueprint/alert_dialog/mod.rs:143:9
    |
143 |         pub cancel_button: RefCell<Option<AlertDialogButtonState>>,
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `alert_dialog::imp::AkhAlertDialogContent::cancel_button` is reachable at visibility `pub`
    |
note: but type `alert_dialog::AlertDialogButtonState` is only usable at visibility `pub(self)`
   --> src/ui/blueprint/alert_dialog/mod.rs:29:1
    |
 29 | struct AlertDialogButtonState {
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    = note: `#[warn(private_interfaces)]` on by default

warning: type `alert_dialog::AlertDialogButtonState` is more private than the item `alert_dialog::imp::AkhAlertDialogContent::primary_button`
   --> src/ui/blueprint/alert_dialog/mod.rs:145:9
    |
145 |         pub primary_button: RefCell<Option<AlertDialogButtonState>>,
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `alert_dialog::imp::AkhAlertDialogContent::primary_button` is reachable at visibility `pub`
    |
note: but type `alert_dialog::AlertDialogButtonState` is only usable at visibility `pub(self)`
   --> src/ui/blueprint/alert_dialog/mod.rs:29:1
    |
 29 | struct AlertDialogButtonState {
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `alert_dialog::AlertDialogButtonState` is more private than the item `alert_dialog::imp::AkhAlertDialogContent::secondary_buttons`
   --> src/ui/blueprint/alert_dialog/mod.rs:147:9
    |
147 |         pub secondary_buttons: RefCell<Vec<AlertDialogButtonState>>,
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `alert_dialog::imp::AkhAlertDialogContent::secondary_buttons` is reachable at visibility `pub`
    |
note: but type `alert_dialog::AlertDialogButtonState` is only usable at visibility `pub(self)`
   --> src/ui/blueprint/alert_dialog/mod.rs:29:1
    |
 29 | struct AlertDialogButtonState {
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `connection_details_action_bar::imp::AkhConnectionDetailsActionBar::profile`
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:31:9
   |
31 |         pub profile: RefCell<Option<ConnectionProfile>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `connection_details_action_bar::imp::AkhConnectionDetailsActionBar::profile` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_export_clicked`
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:33:9
   |
33 |         pub on_export_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_export_clicked` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_clone_clicked`
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:35:9
   |
35 |         pub on_clone_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_clone_clicked` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_edit_requested`
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:37:9
   |
37 |         pub on_edit_requested: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_edit_requested` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_delete_clicked`
  --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:39:9
   |
39 |         pub on_delete_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `connection_details_action_bar::imp::AkhConnectionDetailsActionBar::on_delete_clicked` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `create_connection_dialog::ConnectionEditorVariant` is more private than the item `create_connection_dialog::imp::AkhCreateConnectionDialogContent::connection_editor`
  --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:65:9
   |
65 |         pub connection_editor: RefCell<Option<ConnectionEditorVariant>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `create_connection_dialog::imp::AkhCreateConnectionDialogContent::connection_editor` is reachable at visibility `pub`
   |
note: but type `create_connection_dialog::ConnectionEditorVariant` is only usable at visibility `pub(self)`
  --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:32:1
   |
32 | enum ConnectionEditorVariant {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `create_connection_dialog::imp::AkhCreateConnectionDialogContent::schema_draft_profiles`
  --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:69:9
   |
69 |         pub schema_draft_profiles: RefCell<Option<Rc<RefCell<Vec<ConnectionProfile>>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `create_connection_dialog::imp::AkhCreateConnectionDialogContent::schema_draft_profiles` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `edit_connection_dialog::ConnectionEditorVariant` is more private than the item `edit_connection_dialog::imp::AkhEditConnectionDialogContent::connection_editor`
  --> src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs:48:9
   |
48 |         pub connection_editor: RefCell<Option<ConnectionEditorVariant>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `edit_connection_dialog::imp::AkhEditConnectionDialogContent::connection_editor` is reachable at visibility `pub`
   |
note: but type `edit_connection_dialog::ConnectionEditorVariant` is only usable at visibility `pub(self)`
  --> src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs:23:1
   |
23 | enum ConnectionEditorVariant {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `edit_connection_dialog::imp::AkhEditConnectionDialogContent::schema_draft_profiles`
  --> src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs:52:9
   |
52 |         pub schema_draft_profiles: RefCell<Option<Rc<RefCell<Vec<ConnectionProfile>>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `edit_connection_dialog::imp::AkhEditConnectionDialogContent::schema_draft_profiles` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `manage_connection_dialog::imp::AkhManageConnectionDialogContent::connection_profiles`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:39:9
   |
39 |         pub connection_profiles: RefCell<Vec<ConnectionProfile>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `manage_connection_dialog::imp::AkhManageConnectionDialogContent::connection_profiles` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_export_clicked`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:49:9
   |
49 |         pub on_export_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_export_clicked` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_clone_clicked`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:51:9
   |
51 |         pub on_clone_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_clone_clicked` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_edit_requested`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:53:9
   |
53 |         pub on_edit_requested: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_edit_requested` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_delete_clicked`
  --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:55:9
   |
55 |         pub on_delete_clicked: Rc<RefCell<Option<Box<dyn Fn(ConnectionProfile)>>>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `manage_connection_dialog::imp::AkhManageConnectionDialogContent::on_delete_clicked` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `sidebar::imp::AkhConnectionSidebar::connection_profiles`
  --> src/ui/blueprint/manage_connections/sidebar/mod.rs:33:9
   |
33 |         pub connection_profiles: RefCell<Vec<ConnectionProfile>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `sidebar::imp::AkhConnectionSidebar::connection_profiles` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `sqlite_table_list::SqliteTableListRowV1` is more private than the item `sqlite_table_list::imp::AkhSqliteTableList::rows`
  --> src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs:31:9
   |
31 |         pub rows: RefCell<Vec<SqliteTableListRowV1>>,
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `sqlite_table_list::imp::AkhSqliteTableList::rows` is reachable at visibility `pub`
   |
note: but type `sqlite_table_list::SqliteTableListRowV1` is only usable at visibility `pub(crate)`
  --> src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs:73:1
   |
73 | pub(crate) struct SqliteTableListRowV1 {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `schemas::SchemaUiContext::connection_profiles`
  --> src/ui/manage_connections/schemas.rs:40:5
   |
40 |     pub connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `schemas::SchemaUiContext::connection_profiles` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: type `connection_profile::ConnectionProfile` is more private than the item `schemas::SchemaUiContext::on_changed`
  --> src/ui/manage_connections/schemas.rs:44:5
   |
44 |     pub on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)>,
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `schemas::SchemaUiContext::on_changed` is reachable at visibility `pub`
   |
note: but type `connection_profile::ConnectionProfile` is only usable at visibility `pub(crate)`
  --> src/state/connection_profile.rs:16:1
   |
16 | pub(crate) struct ConnectionProfile {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `payload_range`, `primary_checksum_range`, `backup_checksum_range`, and `parity_range` are never used
   --> src/akh_wrapper/checksum.rs:351:12
    |
349 | impl V1FileLayout {
    | ----------------- methods in this implementation
350 |     /// Returns the byte range covered by the payload region in the file.
351 |     pub fn payload_range(&self) -> std::ops::Range<usize> {
    |            ^^^^^^^^^^^^^
...
360 |     pub fn primary_checksum_range(&self) -> std::ops::Range<usize> {
    |            ^^^^^^^^^^^^^^^^^^^^^^
...
369 |     pub fn backup_checksum_range(&self) -> std::ops::Range<usize> {
    |            ^^^^^^^^^^^^^^^^^^^^^
...
378 |     pub fn parity_range(&self) -> std::ops::Range<usize> {
    |            ^^^^^^^^^^^^
    |
    = note: `#[warn(dead_code)]` (part of `#[warn(unused)]`) on by default

warning: variants `CorruptButRecoverable` and `PayloadDecodeFailed` are never constructed
  --> src/akh_wrapper/errors.rs:17:5
   |
 3 | pub enum WrapperError {
   |          ------------ variants in this enum
...
17 |     CorruptButRecoverable,
   |     ^^^^^^^^^^^^^^^^^^^^^
...
25 |     PayloadDecodeFailed,
   |     ^^^^^^^^^^^^^^^^^^^
   |
   = note: `WrapperError` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: variant `Failed` is never constructed
   --> src/akh_wrapper/types.rs:112:5
    |
104 | pub enum ReadStatus {
    |          ---------- variant in this enum
...
112 |     Failed,
    |     ^^^^^^
    |
    = note: `ReadStatus` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: type alias `AkhHeaderRecoveryBlockV1` is never used
   --> src/akh_wrapper/types.rs:126:10
    |
126 | pub type AkhHeaderRecoveryBlockV1 = [u8; 256];
    |          ^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `export_active_report`, `export_active_report_as_csv`, and `export_active_report_as_xlsx` are never used
    --> src/app.rs:3012:8
     |
1736 | impl AppModel {
     | ------------- methods in this implementation
...
3012 |     fn export_active_report(
     |        ^^^^^^^^^^^^^^^^^^^^
...
3066 |     fn export_active_report_as_csv(
     |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
3085 |     fn export_active_report_as_xlsx(&self, path: PathBuf) -> Result<(), String> {
     |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `as_integer` and `as_float` are never used
   --> src/app_settings.rs:296:19
    |
277 | impl ExportSettingValue {
    | ----------------------- methods in this implementation
...
296 |     pub(crate) fn as_integer(&self) -> Option<i64> {
    |                   ^^^^^^^^^^
...
304 |     pub(crate) fn as_float(&self) -> Option<f64> {
    |                   ^^^^^^^^

warning: method `format` is never used
  --> src/export/dialog.rs:31:19
   |
29 | impl ExportRequest {
   | ------------------ method in this implementation
30 |     /// Returns the file format selected by the request.
31 |     pub(crate) fn format(&self) -> ExportFormat {
   |                   ^^^^^^

warning: method `as_rgba_image` is never used
  --> src/image_support.rs:65:19
   |
63 | impl DecodedImageV1 {
   | ------------------- method in this implementation
64 |     /// Returns the decoded image as an `image` crate buffer.
65 |     pub(crate) fn as_rgba_image(&self) -> Option<RgbaImage> {
   |                   ^^^^^^^^^^^^^

warning: function `decode_image_asset` is never used
  --> src/image_support.rs:71:15
   |
71 | pub(crate) fn decode_image_asset(asset: &ImageAssetV1) -> Result<DecodedImageV1, String> {
   |               ^^^^^^^^^^^^^^^^^^

warning: function `decoded_image_to_png_bytes` is never used
   --> src/image_support.rs:263:15
    |
263 | pub(crate) fn decoded_image_to_png_bytes(decoded: &DecodedImageV1) -> Result<Vec<u8>, String> {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `validate_image_size` is never used
   --> src/image_support.rs:450:15
    |
450 | pub(crate) fn validate_image_size(bytes: &[u8]) -> Result<(), String> {
    |               ^^^^^^^^^^^^^^^^^^^

warning: function `sanitize_image_bytes` is never used
   --> src/image_support.rs:482:15
    |
482 | pub(crate) fn sanitize_image_bytes(bytes: &[u8]) -> Result<Vec<u8>, String> {
    |               ^^^^^^^^^^^^^^^^^^^^

warning: function `svg_has_external_references` is never used
   --> src/image_support.rs:501:15
    |
501 | pub(crate) fn svg_has_external_references(bytes: &[u8]) -> Result<bool, String> {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: field `host` is never read
  --> src/query_execution/mod.rs:72:9
   |
70 |     Succeeded {
   |     --------- field in this variant
71 |         /// User-facing host or target that served the query.
72 |         host: String,
   |         ^^^^
   |
   = note: `ReportExecutionUpdate` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: field `host` is never read
  --> src/query_execution/mod.rs:81:9
   |
79 |     Failed {
   |     ------ field in this variant
80 |         /// User-facing host or target involved in the failure.
81 |         host: String,
   |         ^^^^
   |
   = note: `ReportExecutionUpdate` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: variant `Running` is never constructed
  --> src/query_execution/batch.rs:31:5
   |
27 | pub(crate) enum QueryExecutionQueryStatusV1 {
   |                 --------------------------- variant in this enum
...
31 |     Running,
   |     ^^^^^^^
   |
   = note: `QueryExecutionQueryStatusV1` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: constant `DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION` is never used
  --> src/query_execution/batch.rs:52:18
   |
52 | pub(crate) const DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION: usize = 3;
   |                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: struct `QueryExecutionConnectionGroupV1` is never constructed
  --> src/query_execution/batch.rs:71:19
   |
71 | pub(crate) struct QueryExecutionConnectionGroupV1 {
   |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `group_queries_by_connection` is never used
  --> src/query_execution/batch.rs:79:15
   |
79 | pub(crate) fn group_queries_by_connection(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: field `display_text` is never read
   --> src/query_execution/batch.rs:126:16
    |
120 | pub(crate) struct QueryExecutionBatchLabelV1 {
    |                   -------------------------- field in this struct
...
126 |     pub(crate) display_text: String,
    |                ^^^^^^^^^^^^
    |
    = note: `QueryExecutionBatchLabelV1` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: fields `report_id`, `execution_token`, `connection_name`, `query_index`, `query`, and `response_sender` are never read
  --> src/query_execution/connection_manager.rs:86:5
   |
84 | pub(crate) struct ConnectionQueryWorkItemV1 {
   |                   ------------------------- fields in this struct
85 |     /// Report id that should receive execution updates.
86 |     report_id: u64,
   |     ^^^^^^^^^
87 |     /// Report execution token used by the UI to discard stale updates.
88 |     execution_token: u64,
   |     ^^^^^^^^^^^^^^^
89 |     /// Connection name for the current batch queue.
90 |     connection_name: String,
   |     ^^^^^^^^^^^^^^^
91 |     /// Query index inside the report definition.
92 |     query_index: usize,
   |     ^^^^^^^^^^^
93 |     /// Query text and bind parameters to execute.
94 |     query: ExecutableQuery,
   |     ^^^^^
95 |     /// Channel receiving the per-report execution events.
96 |     response_sender: Sender<ReportExecutionEvent>,
   |     ^^^^^^^^^^^^^^^
   |
   = note: `ConnectionQueryWorkItemV1` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: variants `Closed`, `Opening`, and `Open` are never constructed
   --> src/query_execution/connection_manager.rs:103:5
    |
101 | pub(crate) enum ConnectionBatchGateStateV1 {
    |                 -------------------------- variants in this enum
102 |     /// The queue is closed and must reconnect before work begins.
103 |     Closed,
    |     ^^^^^^
104 |     /// The queue is opening its gate and waiting on the connection handshake.
105 |     Opening,
    |     ^^^^^^^
106 |     /// The gate is open and work can be dispatched.
107 |     Open,
    |     ^^^^
    |
    = note: `ConnectionBatchGateStateV1` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: fields `queued_queries`, `active_queries`, `max_concurrent_queries`, and `gate_state` are never read
   --> src/query_execution/connection_manager.rs:114:5
    |
112 | pub(crate) struct ConnectionQueryBatchQueueV1 {
    |                   --------------------------- fields in this struct
113 |     /// Queued work items waiting to become active.
114 |     queued_queries: VecDeque<ConnectionQueryWorkItemV1>,
    |     ^^^^^^^^^^^^^^
115 |     /// Number of work items currently active for this connection.
116 |     active_queries: usize,
    |     ^^^^^^^^^^^^^^
117 |     /// Maximum number of active queries allowed for this connection.
118 |     max_concurrent_queries: usize,
    |     ^^^^^^^^^^^^^^^^^^^^^^
119 |     /// Current gate state for the connection batch.
120 |     gate_state: ConnectionBatchGateStateV1,
    |     ^^^^^^^^^^
    |
    = note: `ConnectionQueryBatchQueueV1` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: multiple associated items are never used
   --> src/query_execution/connection_manager.rs:125:8
    |
123 | impl ConnectionQueryBatchQueueV1 {
    | -------------------------------- associated items in this implementation
124 |     /// Creates an empty batch queue with the supplied concurrency cap.
125 |     fn new(max_concurrent_queries: usize) -> Self {
    |        ^^^
...
135 |     fn enqueue(&mut self, work_item: ConnectionQueryWorkItemV1) {
    |        ^^^^^^^
...
140 |     fn mark_opening(&mut self) {
    |        ^^^^^^^^^^^^
...
145 |     fn mark_open(&mut self) {
    |        ^^^^^^^^^
...
150 |     fn is_drained(&self) -> bool {
    |        ^^^^^^^^^^
...
155 |     fn pop_ready_work_item(&mut self) -> Option<ConnectionQueryWorkItemV1> {
    |        ^^^^^^^^^^^^^^^^^^^
...
169 |     fn finish_active_work_item(&mut self) {
    |        ^^^^^^^^^^^^^^^^^^^^^^^
...
176 |     fn drain_ready_work_items(&mut self) -> Vec<ConnectionQueryWorkItemV1> {
    |        ^^^^^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/query_execution/connection_manager.rs:276:19
    |
199 | impl ConnectionManager {
    | ---------------------- methods in this implementation
...
276 |     pub(crate) fn enqueue_report_execution_batch(
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
498 |     fn batch_queue_for_profile(
    |        ^^^^^^^^^^^^^^^^^^^^^^^
...
518 |     fn pump_connection_batch_queue(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
549 |     fn spawn_connection_batch_query_worker(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
563 |     fn execute_connection_batch_work_item(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
640 |     fn send_batch_failure_event(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^
...
661 |     fn finish_connection_batch_work_item(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
676 |     fn fail_connection_batch_queue(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
709 |     fn remove_batch_queue(&self, connection_id: u64) {
    |        ^^^^^^^^^^^^^^^^^^

warning: field `failure_policy` is never read
  --> src/query_execution/odbc.rs:23:16
   |
19 | pub(crate) struct OdbcExecutionFailureV1 {
   |                   ---------------------- field in this struct
...
23 |     pub(crate) failure_policy: QueryExecutionFailurePolicyV1,
   |                ^^^^^^^^^^^^^^
   |
   = note: `OdbcExecutionFailureV1` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: function `execute_query` is never used
  --> src/query_execution/sqlite.rs:15:15
   |
15 | pub(crate) fn execute_query(
   |               ^^^^^^^^^^^^^

warning: function `sqlite_failure_policy` is never used
   --> src/query_execution/sqlite.rs:139:15
    |
139 | pub(crate) fn sqlite_failure_policy() -> QueryExecutionFailurePolicyV1 {
    |               ^^^^^^^^^^^^^^^^^^^^^

warning: struct `StoredReportV4` is never constructed
   --> src/report_storage.rs:256:8
    |
256 | struct StoredReportV4 {
    |        ^^^^^^^^^^^^^^

warning: struct `StoredReportBodyV4` is never constructed
   --> src/report_storage.rs:785:8
    |
785 | struct StoredReportBodyV4 {
    |        ^^^^^^^^^^^^^^^^^^

warning: field `format_version` is never read
   --> src/report_storage.rs:812:5
    |
810 | struct StoredReportV1Imported {
    |        ---------------------- field in this struct
811 |     /// Declares which on-disk schema this file follows.
812 |     format_version: u32,
    |     ^^^^^^^^^^^^^^

warning: field `format_version` is never read
   --> src/report_storage.rs:821:5
    |
819 | struct StoredReportV2Imported {
    |        ---------------------- field in this struct
820 |     /// Declares which on-disk schema this file follows.
821 |     format_version: u32,
    |     ^^^^^^^^^^^^^^

warning: field `format_version` is never read
   --> src/report_storage.rs:830:5
    |
828 | struct StoredReportV3Imported {
    |        ---------------------- field in this struct
829 |     /// Declares which on-disk schema this file follows.
830 |     format_version: u32,
    |     ^^^^^^^^^^^^^^

warning: field `format_version` is never read
   --> src/report_storage.rs:839:5
    |
837 | struct StoredReportV4Imported {
    |        ---------------------- field in this struct
838 |     /// Declares which on-disk schema this file follows.
839 |     format_version: u32,
    |     ^^^^^^^^^^^^^^

warning: struct `StoredLastRun` is never constructed
   --> src/report_storage.rs:974:8
    |
974 | struct StoredLastRun {}
    |        ^^^^^^^^^^^^^

warning: function `extract_sql_aliases` is never used
   --> src/sql_completion/mod.rs:268:15
    |
268 | pub(crate) fn extract_sql_aliases(sql_text: &str) -> Vec<SqlAlias> {
    |               ^^^^^^^^^^^^^^^^^^^

warning: methods `active_report_status_text`, `active_connection_name`, `active_connection_runtime_state`, `active_table_selection_can_copy`, and `active_zoom_percent_text` are never used
   --> src/state/app_state.rs:43:19
    |
 36 | impl AppState {
    | ------------- methods in this implementation
...
 43 |     pub(crate) fn active_report_status_text(&self) -> &str {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^
...
104 |     pub(crate) fn active_connection_name(&self) -> Option<&str> {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
110 |     pub(crate) fn active_connection_runtime_state(&self) -> Option<ConnectionRuntimeState> {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
281 |     pub(crate) fn active_table_selection_can_copy(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
378 |     pub(crate) fn active_zoom_percent_text(&self) -> String {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `format_zoom_percent` is never used
   --> src/state/app_state.rs:443:4
    |
443 | fn format_zoom_percent(zoom_percent: f64) -> String {
    |    ^^^^^^^^^^^^^^^^^^^

warning: enum `CellConditionV1` is never used
 --> src/state/conditional_formatting.rs:5:17
  |
5 | pub(crate) enum CellConditionV1 {
  |                 ^^^^^^^^^^^^^^^

warning: struct `CellStyleV1` is never constructed
  --> src/state/conditional_formatting.rs:22:19
   |
22 | pub(crate) struct CellStyleV1 {
   |                   ^^^^^^^^^^^

warning: struct `ConditionalFormatRuleV1` is never constructed
  --> src/state/conditional_formatting.rs:33:19
   |
33 | pub(crate) struct ConditionalFormatRuleV1 {
   |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: function `condition_matches` is never used
  --> src/state/conditional_formatting.rs:41:15
   |
41 | pub(crate) fn condition_matches(condition: &CellConditionV1, value: &ValueV1) -> bool {
   |               ^^^^^^^^^^^^^^^^^

warning: function `merge_cell_style` is never used
  --> src/state/conditional_formatting.rs:65:15
   |
65 | pub(crate) fn merge_cell_style(base: &CellStyleV1, overlay: &CellStyleV1) -> CellStyleV1 {
   |               ^^^^^^^^^^^^^^^^

warning: function `apply_conditional_format_rules` is never used
  --> src/state/conditional_formatting.rs:80:15
   |
80 | pub(crate) fn apply_conditional_format_rules(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `build_default_page_layout_for_query` is never used
 --> src/state/default_page_report.rs:9:15
  |
9 | pub(crate) fn build_default_page_layout_for_query(query_name: String) -> PageLayoutV1 {
  |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: field `headline` is never read
  --> src/state/execution_state.rs:22:9
   |
20 |     Running {
   |     ------- field in this variant
21 |         /// Short overlay headline shown to the user while work is in progress.
22 |         headline: String,
   |         ^^^^^^^^
   |
   = note: `ExecutionState` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: fields `row_count` and `duration_ms` are never read
  --> src/state/execution_state.rs:29:9
   |
27 |     Succeeded {
   |     --------- fields in this variant
28 |         /// Number of rows returned by the successful execution.
29 |         row_count: usize,
   |         ^^^^^^^^^
30 |         /// Total duration of the execution in milliseconds.
31 |         duration_ms: u64,
   |         ^^^^^^^^^^^
   |
   = note: `ExecutionState` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: fields `headline` and `actions` are never read
  --> src/state/execution_state.rs:36:9
   |
34 |     Failed {
   |     ------ fields in this variant
35 |         /// Short overlay headline shown alongside the failure details.
36 |         headline: String,
   |         ^^^^^^^^
...
40 |         actions: Vec<ExecutionErrorAction>,
   |         ^^^^^^^
   |
   = note: `ExecutionState` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: variants `Text`, `Number`, `Boolean`, and `Date` are never constructed
  --> src/state/query_table_column_matching.rs:5:5
   |
 3 | pub(crate) enum ColumnValueTypeV1 {
   |                 ----------------- variants in this enum
 4 |     /// Text-like values.
 5 |     Text,
   |     ^^^^
 6 |     /// Numeric values.
 7 |     Number,
   |     ^^^^^^
 8 |     /// Boolean values.
 9 |     Boolean,
   |     ^^^^^^^
10 |     /// Date or date/time values.
11 |     Date,
   |     ^^^^
   |
   = note: `ColumnValueTypeV1` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: associated function `render` is never used
  --> src/state/report_definition.rs:55:19
   |
27 | impl QueryPart {
   | -------------- associated function in this implementation
...
55 |     pub(crate) fn render(parts: &[Self]) -> String {
   |                   ^^^^^^

warning: method `workspace_layout` is never used
  --> src/state/report_layout.rs:54:19
   |
52 | impl ReportLayoutV5 {
   | ------------------- method in this implementation
53 |     /// Returns the runtime workspace renderer that should open this saved layout.
54 |     pub(crate) fn workspace_layout(&self) -> ReportLayout {
   |                   ^^^^^^^^^^^^^^^^

warning: method `objects_in_render_order` is never used
   --> src/state/report_layout.rs:153:19
    |
151 | impl PageLayoutV1 {
    | ----------------- method in this implementation
152 |     /// Returns page objects in render order (by z_index, then id as a deterministic tie-breaker).
153 |     pub(crate) fn objects_in_render_order(&self, page_id: &str) -> Vec<&PageObjectV1> {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: method `attachment_hash` is never used
   --> src/state/report_layout.rs:267:19
    |
265 | impl ImageSourceV1 {
    | ------------------ method in this implementation
266 |     /// Returns the attachment hash for embedded images, or None if linked.
267 |     pub(crate) fn attachment_hash(&self) -> Option<&str> {
    |                   ^^^^^^^^^^^^^^^

warning: function `default_page_start_number` is never used
   --> src/state/report_layout.rs:301:15
    |
301 | pub(crate) fn default_page_start_number() -> u32 {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: enum `ColumnSizingModeV1` is never used
   --> src/state/report_layout.rs:575:17
    |
575 | pub(crate) enum ColumnSizingModeV1 {
    |                 ^^^^^^^^^^^^^^^^^^

warning: enum `VerticalOverflowModeV1` is never used
   --> src/state/report_layout.rs:650:17
    |
650 | pub(crate) enum VerticalOverflowModeV1 {
    |                 ^^^^^^^^^^^^^^^^^^^^^^

warning: enum `HorizontalOverflowModeV1` is never used
   --> src/state/report_layout.rs:661:17
    |
661 | pub(crate) enum HorizontalOverflowModeV1 {
    |                 ^^^^^^^^^^^^^^^^^^^^^^^^

warning: enum `PageGridPrintOrderV1` is never used
   --> src/state/report_layout.rs:672:17
    |
672 | pub(crate) enum PageGridPrintOrderV1 {
    |                 ^^^^^^^^^^^^^^^^^^^^

warning: enum `PageNumberScopeV1` is never used
   --> src/state/report_layout.rs:721:17
    |
721 | pub(crate) enum PageNumberScopeV1 {
    |                 ^^^^^^^^^^^^^^^^^

warning: associated function `new` is never used
   --> src/state/report_layout.rs:745:19
    |
743 | impl ImageAssetV1 {
    | ----------------- associated function in this implementation
744 |     /// Creates a new image asset with the given properties.
745 |     pub(crate) fn new(
    |                   ^^^

warning: struct `PageEditorSettingsV1` is never constructed
   --> src/state/report_layout.rs:919:19
    |
919 | pub(crate) struct PageEditorSettingsV1 {
    |                   ^^^^^^^^^^^^^^^^^^^^

warning: associated functions `report_title` and `generated_date` are never used
    --> src/state/report_layout.rs:1100:19
     |
1087 | impl TextFrameObjectV1 {
     | ---------------------- associated functions in this implementation
...
1100 |     pub(crate) fn report_title() -> Self {
     |                   ^^^^^^^^^^^^
...
1111 |     pub(crate) fn generated_date(format: Option<String>) -> Self {
     |                   ^^^^^^^^^^^^^^

warning: function `validate_page_layout` is never used
  --> src/state/report_layout_validation.rs:17:15
   |
17 | pub(crate) fn validate_page_layout(layout: &PageLayoutV1) -> Vec<PageLayoutValidationError> {
   |               ^^^^^^^^^^^^^^^^^^^^

warning: function `validate_page_layout_with_references` is never used
  --> src/state/report_layout_validation.rs:75:15
   |
75 | pub(crate) fn validate_page_layout_with_references(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: fields `texture`, `width`, `height`, and `captured_at` are never read
  --> src/state/report_preview.rs:9:16
   |
 7 | pub(crate) struct ReportPreview {
   |                   ------------- fields in this struct
 8 |     /// Texture snapshot of the currently visible report viewport.
 9 |     pub(crate) texture: gdk::Texture,
   |                ^^^^^^^
10 |     /// Pixel width of the captured preview texture.
11 |     pub(crate) width: i32,
   |                ^^^^^
12 |     /// Pixel height of the captured preview texture.
13 |     pub(crate) height: i32,
   |                ^^^^^^
...
19 |     pub(crate) captured_at: SystemTime,
   |                ^^^^^^^^^^^
   |
   = note: `ReportPreview` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: enum `ValueV1` is never used
 --> src/state/value_formatting.rs:3:17
  |
3 | pub(crate) enum ValueV1 {
  |                 ^^^^^^^

warning: enum `ValueFormatV1` is never used
  --> src/state/value_formatting.rs:18:17
   |
18 | pub(crate) enum ValueFormatV1 {
   |                 ^^^^^^^^^^^^^

warning: function `format_value` is never used
  --> src/state/value_formatting.rs:32:15
   |
32 | pub(crate) fn format_value(value: &ValueV1, format: &ValueFormatV1) -> String {
   |               ^^^^^^^^^^^^

warning: variant `Secondary` is never constructed
  --> src/ui/blueprint/alert_dialog/mod.rs:25:5
   |
19 | enum AlertButtonRole {
   |      --------------- variant in this enum
...
25 |     Secondary,
   |     ^^^^^^^^^
   |
   = note: `AlertButtonRole` has a derived impl for the trait `Clone`, but this is intentionally ignored during dead code analysis

warning: field `window` is never read
  --> src/ui/blueprint/alert_dialog/mod.rs:35:5
   |
29 | struct AlertDialogButtonState {
   |        ---------------------- field in this struct
...
35 |     window: Option<gtk::Window>,
   |     ^^^^^^

warning: associated function `new_without_window` is never used
  --> src/ui/blueprint/alert_dialog/mod.rs:66:8
   |
38 | impl AlertDialogButtonState {
   | --------------------------- associated function in this implementation
...
66 |     fn new_without_window(label: &str, style_class: Option<&str>) -> Self {
   |        ^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/alert_dialog/mod.rs:196:19
    |
184 | impl AkhAlertDialogContent {
    | -------------------------- methods in this implementation
...
196 |     pub(crate) fn button_bar(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^
...
238 |     pub(crate) fn set_markup_message_body(&self, markup: &str) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^
...
252 |     pub(crate) fn set_custom_body<W: IsA<gtk::Widget>>(&self, widget: &W) {
    |                   ^^^^^^^^^^^^^^^
...
267 |     pub(crate) fn primary_button(&self) -> Option<gtk::Button> {
    |                   ^^^^^^^^^^^^^^
...
276 |     pub(crate) fn secondary_buttons(&self) -> Vec<gtk::Button> {
    |                   ^^^^^^^^^^^^^^^^^
...
391 |     pub(crate) fn remove_cancel_button(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^
...
396 |     pub(crate) fn remove_primary_button(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^
...
401 |     pub(crate) fn remove_secondary_button(&self, label_text: &str) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: fields `esc_closable` and `escape_key_ctl_opt` are never read
   --> src/ui/blueprint/alert_dialog/mod.rs:425:5
    |
421 | pub(crate) struct AkhAlertDialog {
    |                   -------------- fields in this struct
...
425 |     esc_closable: Rc<RefCell<bool>>,
    |     ^^^^^^^^^^^^
426 |     /// Escape key controller installed on the dialog window (always installed)
427 |     escape_key_ctl_opt: gtk::EventControllerKey,
    |     ^^^^^^^^^^^^^^^^^^

warning: multiple associated items are never used
   --> src/ui/blueprint/alert_dialog/mod.rs:472:19
    |
430 | impl AkhAlertDialog {
    | ------------------- associated items in this implementation
...
472 |     pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
    |                   ^^^^^^^^^^^^^^^^^
...
479 |     pub(crate) fn handle_escape_keypress(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
484 |     pub(crate) fn should_forward_escape_keypress(
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
492 |     pub(crate) fn is_esc_closable(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^
...
497 |     pub(crate) fn escape_key_ctl(&self) -> &gtk::EventControllerKey {
    |                   ^^^^^^^^^^^^^^
...
514 |     pub(crate) fn with_markup_message(mut self, markup: impl AsRef<str>) -> Self {
    |                   ^^^^^^^^^^^^^^^^^^^
...
520 |     pub(crate) fn with_body<W: IsA<gtk::Widget>>(mut self, widget: &W) -> Self {
    |                   ^^^^^^^^^
...
570 |     pub(crate) fn window(&self) -> &gtk::Window {
    |                   ^^^^^^
...
575 |     pub(crate) fn content(&self) -> &AkhAlertDialogContent {
    |                   ^^^^^^^
...
580 |     pub(crate) fn remove_cancel_button(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^
...
585 |     pub(crate) fn remove_primary_button(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^
...
590 |     pub(crate) fn remove_secondary_button(&self, label_text: &str) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/discard_dialog/mod.rs:110:19
    |
102 | impl AkhDiscardDialogContent {
    | ---------------------------- methods in this implementation
...
110 |     pub(crate) fn set_subtitle_text(&self, subtitle: Option<&str>) {
    |                   ^^^^^^^^^^^^^^^^^
...
125 |     pub(crate) fn is_subtitle_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^
...
145 |     pub(crate) fn is_description_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
150 |     pub(crate) fn description_text(&self) -> Option<String> {
    |                   ^^^^^^^^^^^^^^^^
...
164 |     pub(crate) fn message_text(&self) -> String {
    |                   ^^^^^^^^^^^^
...
169 |     pub(crate) fn set_extra_content<W: IsA<gtk::Widget>>(&self, widget: Option<&W>) {
    |                   ^^^^^^^^^^^^^^^^^
...
217 |     pub(crate) fn extra_content(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^^
...
227 |     pub(crate) fn connect_cancel_clicked<F: Fn() + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
234 |     pub(crate) fn connect_discard_clicked<F: Fn() + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^
...
241 |     pub(crate) fn connect_save_clicked<F: Fn() + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^

warning: field `escape_key_ctl_opt` is never read
   --> src/ui/blueprint/discard_dialog/mod.rs:253:5
    |
247 | pub(crate) struct AkhDiscardDialog {
    |                   ---------------- field in this struct
...
253 |     escape_key_ctl_opt: gtk::EventControllerKey,
    |     ^^^^^^^^^^^^^^^^^^

warning: multiple associated items are never used
   --> src/ui/blueprint/discard_dialog/mod.rs:325:19
    |
262 | impl AkhDiscardDialog {
    | --------------------- associated items in this implementation
...
325 |     pub(crate) fn handle_escape_keypress(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
330 |     pub(crate) fn is_esc_closable(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^
...
335 |     pub(crate) fn window(&self) -> &gtk::Window {
    |                   ^^^^^^
...
340 |     pub(crate) fn content(&self) -> &AkhDiscardDialogContent {
    |                   ^^^^^^^
...
352 |     pub(crate) fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
    |                   ^^^^^^^^^^^^^
...
373 |     pub(crate) fn with_extra_content<W: IsA<gtk::Widget>>(mut self, widget: Option<&W>) -> Self {
    |                   ^^^^^^^^^^^^^^^^^^
...
424 |     pub(crate) fn show(&self) {
    |                   ^^^^
...
436 |     pub(crate) fn escape_key_ctl(&self) -> &gtk::EventControllerKey {
    |                   ^^^^^^^^^^^^^^
...
441 |     pub(crate) fn should_forward_escape_keypress(
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/error_dialog/mod.rs:112:19
    |
 90 | impl AkhErrorDialogContent {
    | -------------------------- methods in this implementation
...
112 |     pub(crate) fn subtitle_text(&self) -> Option<String> {
    |                   ^^^^^^^^^^^^^
...
121 |     pub(crate) fn is_subtitle_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^
...
133 |     pub(crate) fn set_message_markup(&self, markup: &str) {
    |                   ^^^^^^^^^^^^^^^^^^
...
140 |     pub(crate) fn message_text(&self) -> String {
    |                   ^^^^^^^^^^^^
...
145 |     pub(crate) fn message_uses_markup(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^
...
155 |     pub(crate) fn button_label(&self) -> String {
    |                   ^^^^^^^^^^^^
...
164 |     pub(crate) fn action_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^
...
176 |     pub(crate) fn icon_name(&self) -> Option<String> {
    |                   ^^^^^^^^^
...
184 |     pub(crate) fn is_icon_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^

warning: multiple associated items are never used
   --> src/ui/blueprint/error_dialog/mod.rs:248:19
    |
214 | impl AkhErrorDialog {
    | ------------------- associated items in this implementation
...
248 |     pub(crate) fn window(&self) -> &gtk::Window {
    |                   ^^^^^^
...
253 |     pub(crate) fn content(&self) -> &AkhErrorDialogContent {
    |                   ^^^^^^^
...
258 |     pub(crate) fn escape_controller(&self) -> Option<gtk::EventControllerKey> {
    |                   ^^^^^^^^^^^^^^^^^
...
284 |     pub(crate) fn with_icon_name(mut self, icon_name: impl Into<String>) -> Self {
    |                   ^^^^^^^^^^^^^^
...
291 |     pub(crate) fn with_markup_message(mut self, markup: impl Into<String>) -> Self {
    |                   ^^^^^^^^^^^^^^^^^^^
...
298 |     pub(crate) fn show(&self) {
    |                   ^^^^
...
312 |     pub(crate) fn with_esc_closable(mut self, esc_closable: bool) -> Self {
    |                   ^^^^^^^^^^^^^^^^^
...
319 |     pub(crate) fn with_close_callback<F: Fn() + 'static>(mut self, callback: F) -> Self {
    |                   ^^^^^^^^^^^^^^^^^^^
...
358 |     pub(crate) fn handle_escape_keypress(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
363 |     pub(crate) fn should_forward_escape_keypress(
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: method `is_reveal_enabled` is never used
   --> src/ui/blueprint/export_dialog/mod.rs:228:19
    |
126 | impl AkhExportDialogContent {
    | --------------------------- method in this implementation
...
228 |     pub(crate) fn is_reveal_enabled(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^

warning: methods `csv_panel`, `xlsx_panel`, `export_path_valid`, `options_valid`, `show`, and `csv_options` are never used
   --> src/ui/blueprint/export_dialog/mod.rs:558:19
    |
385 | impl AkhExportDialog {
    | -------------------- methods in this implementation
...
558 |     pub(crate) fn csv_panel(&self) -> &csv_export_config_panel::AkhCsvExportConfigPanel {
    |                   ^^^^^^^^^
...
563 |     pub(crate) fn xlsx_panel(&self) -> &xlsx_export_config_panel::AkhXlsxExportConfigPanel {
    |                   ^^^^^^^^^^
...
568 |     pub(crate) fn export_path_valid(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^
...
573 |     pub(crate) fn options_valid(&self) -> bool {
    |                   ^^^^^^^^^^^^^
...
578 |     pub(crate) fn show(&self) {
    |                   ^^^^
...
590 |     pub(crate) fn csv_options(&self) -> crate::app_settings::ExportPanelSettings {
    |                   ^^^^^^^^^^^

warning: methods `content`, `options`, `set_options`, `set_delimiter`, and `set_quote_style` are never used
   --> src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs:168:19
    |
147 | impl AkhCsvExportConfigPanel {
    | ---------------------------- methods in this implementation
...
168 |     pub(crate) fn content(&self) -> &AkhCsvExportConfigPanelContent {
    |                   ^^^^^^^
...
318 |     pub(crate) fn options(&self) -> ExportPanelSettings {
    |                   ^^^^^^^
...
323 |     pub(crate) fn set_options(&self, options: &CsvExportOptions) {
    |                   ^^^^^^^^^^^
...
606 |     fn set_delimiter(&self, delimiter: u8) {
    |        ^^^^^^^^^^^^^
...
622 |     fn set_quote_style(&self, style: CsvQuoteStyle) {
    |        ^^^^^^^^^^^^^^^

warning: method `content` is never used
   --> src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs:108:19
    |
 87 | impl AkhXlsxExportConfigPanel {
    | ----------------------------- method in this implementation
...
108 |     pub(crate) fn content(&self) -> &AkhXlsxExportConfigPanelContent {
    |                   ^^^^^^^

warning: methods `export_button`, `clone_button`, `edit_button`, and `delete_button` are never used
   --> src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs:107:19
    |
 69 | impl AkhConnectionDetailsActionBar {
    | ---------------------------------- methods in this implementation
...
107 |     pub(crate) fn export_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^
...
112 |     pub(crate) fn clone_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^
...
117 |     pub(crate) fn edit_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^
...
122 |     pub(crate) fn delete_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^

warning: methods `import_button` and `add_button` are never used
  --> src/ui/blueprint/manage_connections/connection_list_action_bar/mod.rs:79:19
   |
58 | impl AkhConnectionListActionBar {
   | ------------------------------- methods in this implementation
...
79 |     pub(crate) fn import_button(&self) -> &gtk::Button {
   |                   ^^^^^^^^^^^^^
...
84 |     pub(crate) fn add_button(&self) -> &gtk::Button {
   |                   ^^^^^^^^^^

warning: methods `row_content`, `row_padding`, `name_value`, `description_value`, `driver_value`, and `emit_double_clicked_for_test` are never used
   --> src/ui/blueprint/manage_connections/connection_list_row/mod.rs:95:19
    |
 63 | impl AkhConnectionListRow {
    | ------------------------- methods in this implementation
...
 95 |     pub(crate) fn row_content(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^
...
100 |     pub(crate) fn row_padding(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^
...
105 |     pub(crate) fn name_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^
...
110 |     pub(crate) fn description_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^^
...
115 |     pub(crate) fn driver_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^
...
127 |     pub(crate) fn emit_double_clicked_for_test(&self) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: method `set_status_text` is never used
   --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:292:19
    |
115 | impl AkhCreateConnectionDialogContent {
    | ------------------------------------- method in this implementation
...
292 |     pub(crate) fn set_status_text(&self, message: Option<&str>) {
    |                   ^^^^^^^^^^^^^^^

warning: function `update_schema_draft_profile` is never used
   --> src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs:475:4
    |
475 | fn update_schema_draft_profile(
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `notebook`, `schema_editor`, and `set_status_text` are never used
   --> src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs:177:19
    |
 98 | impl AkhEditConnectionDialogContent {
    | ----------------------------------- methods in this implementation
...
177 |     pub(crate) fn notebook(&self) -> gtk::Notebook {
    |                   ^^^^^^^^
...
226 |     pub(crate) fn schema_editor(&self) -> Option<AkhConnectionSchemaEditor> {
    |                   ^^^^^^^^^^^^^
...
244 |     pub(crate) fn set_status_text(&self, message: Option<&str>) {
    |                   ^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs:149:19
    |
100 | impl AkhManageConnectionDialogContent {
    | ------------------------------------- methods in this implementation
...
149 |     pub(crate) fn split_view(&self) -> &adw::NavigationSplitView {
    |                   ^^^^^^^^^^
...
154 |     pub(crate) fn sidebar_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^
...
218 |     pub(crate) fn selected_connection_id(&self) -> Option<u64> {
    |                   ^^^^^^^^^^^^^^^^^^^^^^
...
223 |     pub(crate) fn next_connection_id(&self) -> u64 {
    |                   ^^^^^^^^^^^^^^^^^^
...
228 |     pub(crate) fn edit_button(&self) -> Option<gtk::Button> {
    |                   ^^^^^^^^^^^
...
237 |     pub(crate) fn clone_button(&self) -> Option<gtk::Button> {
    |                   ^^^^^^^^^^^^
...
246 |     pub(crate) fn delete_button(&self) -> Option<gtk::Button> {
    |                   ^^^^^^^^^^^^^
...
255 |     pub(crate) fn export_button(&self) -> Option<gtk::Button> {
    |                   ^^^^^^^^^^^^^
...
264 |     pub(crate) fn details_action_bar(&self) -> Option<AkhConnectionDetailsActionBar> {
    |                   ^^^^^^^^^^^^^^^^^^

warning: methods `summary_list` and `schema_summary_host` are never used
   --> src/ui/blueprint/manage_connections/odbc_connection_display/mod.rs:111:19
    |
 63 | impl AkhOdbcConnectionDisplay {
    | ----------------------------- methods in this implementation
...
111 |     pub(crate) fn summary_list(&self) -> &gtk::ListBox {
    |                   ^^^^^^^^^^^^
...
116 |     pub(crate) fn schema_summary_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^^^^^^^^

warning: methods `editor_list` and `dynamic_fields_host` are never used
   --> src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs:165:19
    |
 85 | impl AkhOdbcConnectionEditor {
    | ---------------------------- methods in this implementation
...
165 |     pub(crate) fn editor_list(&self) -> &gtk::ListBox {
    |                   ^^^^^^^^^^^
...
190 |     pub(crate) fn dynamic_fields_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^^^^^^^^

warning: function `build_driver_selector` is never used
   --> src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs:229:15
    |
229 | pub(crate) fn build_driver_selector() -> gtk::ComboBox {
    |               ^^^^^^^^^^^^^^^^^^^^^

warning: method `key` is never used
   --> src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs:741:19
    |
730 | impl ConnectionFieldTemplate {
    | ---------------------------- method in this implementation
...
741 |     pub(crate) fn key(&self) -> &str {
    |                   ^^^

warning: function `build_connection_editor_validation_updater` is never used
   --> src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs:805:15
    |
805 | pub(crate) fn build_connection_editor_validation_updater(
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/manage_connections/schema_editor/mod.rs:228:19
    |
 83 | impl AkhConnectionSchemaEditor {
    | ------------------------------ methods in this implementation
...
228 |     pub(crate) fn title_label(&self) -> String {
    |                   ^^^^^^^^^^^
...
233 |     pub(crate) fn select_all_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^^^^^
...
238 |     pub(crate) fn select_none_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^^^^^^
...
243 |     pub(crate) fn refresh_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^^
...
248 |     pub(crate) fn add_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^
...
253 |     pub(crate) fn list_box(&self) -> &gtk::Box {
    |                   ^^^^^^^^
...
258 |     pub(crate) fn status_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^

warning: methods `title_label`, `header_row`, `action_bar_host`, `import_button`, `add_button`, and `list_box` are never used
   --> src/ui/blueprint/manage_connections/sidebar/mod.rs:151:19
    |
 83 | impl AkhConnectionSidebar {
    | ------------------------- methods in this implementation
...
151 |     pub(crate) fn title_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^
...
156 |     pub(crate) fn header_row(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^
...
161 |     pub(crate) fn action_bar_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^^^^
...
166 |     pub(crate) fn import_button(&self) -> gtk::Button {
    |                   ^^^^^^^^^^^^^
...
177 |     pub(crate) fn add_button(&self) -> gtk::Button {
    |                   ^^^^^^^^^^
...
188 |     pub(crate) fn list_box(&self) -> &gtk::Box {
    |                   ^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs:119:19
    |
 88 | impl AkhSqliteConnectionDisplay {
    | ------------------------------- methods in this implementation
...
119 |     pub(crate) fn summary_list(&self) -> &gtk::ListBox {
    |                   ^^^^^^^^^^^^
...
124 |     pub(crate) fn name_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^
...
129 |     pub(crate) fn description_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^^
...
134 |     pub(crate) fn driver_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^
...
139 |     pub(crate) fn file_path_display(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^^
...
144 |     pub(crate) fn file_size_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^
...
149 |     pub(crate) fn file_size_spinner(&self) -> &gtk::Spinner {
    |                   ^^^^^^^^^^^^^^^^^
...
154 |     pub(crate) fn file_size_error(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^
...
159 |     pub(crate) fn table_list(&self) -> Option<AkhSqliteTableList> {
    |                   ^^^^^^^^^^
...
164 |     pub(crate) fn tables_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^

warning: function `widget_contains_edit_control` is never used
   --> src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs:202:4
    |
202 | fn widget_contains_edit_control(widget: &gtk::Widget) -> bool {
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: multiple methods are never used
   --> src/ui/blueprint/manage_connections/sqlite_connection_editor/mod.rs:199:19
    |
106 | impl AkhSqliteConnectionEditor {
    | ------------------------------ methods in this implementation
...
199 |     pub(crate) fn editor_list(&self) -> &gtk::ListBox {
    |                   ^^^^^^^^^^^
...
204 |     pub(crate) fn driver_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^
...
209 |     pub(crate) fn file_path_display(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^^
...
214 |     pub(crate) fn browse_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^
...
219 |     pub(crate) fn metadata_summary(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^
...
224 |     pub(crate) fn file_size_value(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^
...
229 |     pub(crate) fn file_size_spinner(&self) -> &gtk::Spinner {
    |                   ^^^^^^^^^^^^^^^^^
...
234 |     pub(crate) fn file_size_error(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^
...
239 |     pub(crate) fn tables_host(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^
...
244 |     pub(crate) fn table_list(&self) -> Option<AkhSqliteTableList> {
    |                   ^^^^^^^^^^
...
283 |     pub(crate) fn update_file_path_display(&self, path: &str) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^
...
288 |     pub(crate) fn update_metadata_label(&self, path: &str) {
    |                   ^^^^^^^^^^^^^^^^^^^^^

warning: methods `heading_label`, `error_label`, `empty_state_label`, `table_grid`, `rows`, and `shows_size_column` are never used
   --> src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs:133:19
    |
 93 | impl AkhSqliteTableList {
    | ----------------------- methods in this implementation
...
133 |     pub(crate) fn heading_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^
...
138 |     pub(crate) fn error_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^
...
143 |     pub(crate) fn empty_state_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^^^^^^
...
148 |     pub(crate) fn table_grid(&self) -> &gtk::Grid {
    |                   ^^^^^^^^^^
...
153 |     pub(crate) fn rows(&self) -> Vec<SqliteTableListRowV1> {
    |                   ^^^^
...
158 |     pub(crate) fn shows_size_column(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^

warning: method `value` is never used
  --> src/ui/blueprint/prompt_dialog/mod.rs:30:8
   |
25 | pub(crate) trait PromptWidgetValidity {
   |                  -------------------- method in this trait
...
30 |     fn value(&self) -> String;
   |        ^^^^^

warning: methods `connect_validity_changed` and `connect_content_changed` are never used
  --> src/ui/blueprint/prompt_dialog/mod.rs:76:19
   |
50 | impl PromptWidgetWrapper {
   | ------------------------ methods in this implementation
...
76 |     pub(crate) fn connect_validity_changed<F: Fn(bool) + 'static>(&self, callback: F) {
   |                   ^^^^^^^^^^^^^^^^^^^^^^^^
...
90 |     pub(crate) fn connect_content_changed<F: Fn() + 'static>(&self, callback: F) {
   |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `content`, and `connect_value_changed_listener` are never used
   --> src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs:84:19
    |
 82 | impl AkhDatePromptInput {
    | ----------------------- associated items in this implementation
 83 |     /// Constructs a new date prompt input widget from the supplied config.
 84 |     pub(crate) fn from_config(config: &PromptDateConfig, current_value: Option<&str>) -> Self {
    |                   ^^^^^^^^^^^
...
150 |     pub(crate) fn content(&self) -> &AkhDatePromptInputContent {
    |                   ^^^^^^^
...
165 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `connect_value_changed_listener`, and `apply_date_time_selection` are never used
   --> src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs:92:19
    |
 90 | impl AkhDateTimePromptInput {
    | --------------------------- associated items in this implementation
 91 |     /// Constructs a new date-time prompt input widget from the supplied config.
 92 |     pub(crate) fn from_config(config: &PromptDateTimeConfig, current_value: Option<&str>) -> Self {
    |                   ^^^^^^^^^^^
...
173 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
364 |     pub(super) fn apply_date_time_selection(&self, selection: SelectedDateTime) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: struct `SelectedDateTime` is never constructed
   --> src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs:477:19
    |
477 | pub(super) struct SelectedDateTime {
    |                   ^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `content`, and `connect_value_changed_listener` are never used
   --> src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs:78:19
    |
 76 | impl AkhNumberPromptInput {
    | ------------------------- associated items in this implementation
 77 |     /// Constructs a new number prompt input widget from the supplied config.
 78 |     pub(crate) fn from_config(config: &PromptNumberConfig, current_value: Option<&str>) -> Self {
    |                   ^^^^^^^^^^^
...
150 |     pub(crate) fn content(&self) -> &AkhNumberPromptInputContent {
    |                   ^^^^^^^
...
165 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `content`, and `connect_value_changed_listener` are never used
   --> src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs:80:19
    |
 78 | impl AkhPredefinedValuesPromptInput {
    | ----------------------------------- associated items in this implementation
 79 |     /// Constructs a new predefined-values prompt input widget from the supplied config.
 80 |     pub(crate) fn from_config(
    |                   ^^^^^^^^^^^
...
149 |     pub(crate) fn content(&self) -> &AkhPredefinedValuesPromptInputContent {
    |                   ^^^^^^^
...
164 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `content`, `set_run_report_sensitive`, `update_run_report_sensitivity`, and `validate_all_widgets` are never used
   --> src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs:156:19
    |
124 | impl AkhPromptDialogShell {
    | ------------------------- methods in this implementation
...
156 |     pub(crate) fn content(&self) -> &AkhPromptDialogShellContent {
    |                   ^^^^^^^
...
175 |     pub(crate) fn set_run_report_sensitive(&self, sensitive: bool) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^
...
391 |     fn update_run_report_sensitivity(&self) {
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
418 |     fn validate_all_widgets(&self) -> bool {
    |        ^^^^^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `content`, and `connect_value_changed_listener` are never used
   --> src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs:78:19
    |
 76 | impl AkhStringPromptInput {
    | ------------------------- associated items in this implementation
 77 |     /// Constructs a new string prompt input widget from the supplied config.
 78 |     pub(crate) fn from_config(config: &PromptStringConfig, current_value: Option<&str>) -> Self {
    |                   ^^^^^^^^^^^
...
138 |     pub(crate) fn content(&self) -> &AkhStringPromptInputContent {
    |                   ^^^^^^^
...
156 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: associated items `from_config`, `connect_value_changed_listener`, and `apply_time_selection` are never used
   --> src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:80:19
    |
 78 | impl AkhTimePromptInput {
    | ----------------------- associated items in this implementation
 79 |     /// Constructs a new time prompt input widget from the supplied config.
 80 |     pub(crate) fn from_config(config: &PromptTimeConfig, current_value: Option<&str>) -> Self {
    |                   ^^^^^^^^^^^
...
165 |     pub(crate) fn connect_value_changed_listener<F: Fn(String) + 'static>(&self, callback: F) {
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
370 |     pub(super) fn apply_time_selection(&self, time: SelectedTime) {
    |                   ^^^^^^^^^^^^^^^^^^^^

warning: enum `HourStyle` is never used
   --> src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:387:17
    |
387 | pub(super) enum HourStyle {
    |                 ^^^^^^^^^

warning: methods `subtitle_text`, `is_subtitle_visible`, `description_text`, and `is_description_visible` are never used
   --> src/ui/blueprint/rename_item_dialog/mod.rs:117:19
    |
 68 | impl AkhRenameItemDialogContent {
    | ------------------------------- methods in this implementation
...
117 |     pub(crate) fn subtitle_text(&self) -> Option<String> {
    |                   ^^^^^^^^^^^^^
...
126 |     pub(crate) fn is_subtitle_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^
...
146 |     pub(crate) fn description_text(&self) -> Option<String> {
    |                   ^^^^^^^^^^^^^^^^
...
155 |     pub(crate) fn is_description_visible(&self) -> bool {
    |                   ^^^^^^^^^^^^^^^^^^^^^^

warning: methods `window`, `content`, and `show` are never used
   --> src/ui/blueprint/rename_item_dialog/mod.rs:240:19
    |
208 | impl AkhRenameItemDialog {
    | ------------------------ methods in this implementation
...
240 |     pub(crate) fn window(&self) -> &gtk::Window {
    |                   ^^^^^^
...
245 |     pub(crate) fn content(&self) -> &AkhRenameItemDialogContent {
    |                   ^^^^^^^
...
271 |     pub(crate) fn show(&self) {
    |                   ^^^^

warning: methods `detail_text`, `explanation_text`, `cancel_button`, `edit_report_button`, and `retry_button` are never used
   --> src/ui/blueprint/workspace_overlay/error_overlay_card/mod.rs:131:19
    |
 70 | impl AkhErrorOverlayCard {
    | ------------------------ methods in this implementation
...
131 |     pub(crate) fn detail_text(&self) -> String {
    |                   ^^^^^^^^^^^
...
136 |     pub(crate) fn explanation_text(&self) -> Option<String> {
    |                   ^^^^^^^^^^^^^^^^
...
145 |     pub(crate) fn cancel_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^
...
150 |     pub(crate) fn edit_report_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^^^^^^
...
155 |     pub(crate) fn retry_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^

warning: methods `batch_execution_token`, `title_label`, `status_label`, `connection_rows`, `query_rows`, and `cancel_button` are never used
   --> src/ui/blueprint/workspace_overlay/running_query_overlay_card/mod.rs:114:19
    |
 71 | impl AkhRunningQueryOverlayCard {
    | ------------------------------- methods in this implementation
...
114 |     pub(crate) fn batch_execution_token(&self) -> u64 {
    |                   ^^^^^^^^^^^^^^^^^^^^^
...
119 |     pub(crate) fn title_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^
...
124 |     pub(crate) fn status_label(&self) -> &gtk::Label {
    |                   ^^^^^^^^^^^^
...
129 |     pub(crate) fn connection_rows(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^^^^^^
...
134 |     pub(crate) fn query_rows(&self) -> &gtk::Box {
    |                   ^^^^^^^^^^
...
139 |     pub(crate) fn cancel_button(&self) -> &gtk::Button {
    |                   ^^^^^^^^^^^^^

warning: function `init` is never used
  --> src/ui/blueprint_pipeline.rs:13:15
   |
13 | pub(crate) fn init() {
   |               ^^^^

warning: method `without_style` is never used
  --> src/ui/font_style_widget.rs:40:25
   |
27 | impl TextStyleWidgetCapabilities {
   | -------------------------------- method in this implementation
...
40 |     pub(crate) const fn without_style(self) -> Self {
   |                         ^^^^^^^^^^^^^

warning: constant `SQLITE_DRIVER_NAME` is never used
  --> src/ui/manage_connections.rs:40:7
   |
40 | const SQLITE_DRIVER_NAME: &str = "SQLite";
   |       ^^^^^^^^^^^^^^^^^^

warning: constant `DRIVER_MODEL_NAME_COLUMN` is never used
  --> src/ui/manage_connections.rs:42:7
   |
42 | const DRIVER_MODEL_NAME_COLUMN: u32 = 0;
   |       ^^^^^^^^^^^^^^^^^^^^^^^^

warning: constant `DRIVER_MODEL_IS_SEPARATOR_COLUMN` is never used
  --> src/ui/manage_connections.rs:44:7
   |
44 | const DRIVER_MODEL_IS_SEPARATOR_COLUMN: u32 = 1;
   |       ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `should_exclude_connection_field_from_export` is never used
    --> src/ui/manage_connections.rs:1288:4
     |
1288 | fn should_exclude_connection_field_from_export(key: &str) -> bool {
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `profile_field_values` is never used
    --> src/ui/manage_connections.rs:1318:4
     |
1318 | fn profile_field_values(profile: &ConnectionProfile) -> HashMap<String, String> {
     |    ^^^^^^^^^^^^^^^^^^^^

warning: function `update_schema_draft_profile` is never used
    --> src/ui/manage_connections.rs:1422:4
     |
1422 | fn update_schema_draft_profile(
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `reset_discovered_schema_draft` is never used
    --> src/ui/manage_connections.rs:1439:4
     |
1439 | fn reset_discovered_schema_draft(
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `update_schema_tab_visibility` is never used
    --> src/ui/manage_connections.rs:1456:4
     |
1456 | fn update_schema_tab_visibility(
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `driver_is_known_schema_capable` is never used
  --> src/ui/manage_connections/schemas.rs:80:15
   |
80 | pub(super) fn driver_is_known_schema_capable(driver_name: &str) -> bool {
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `build_manager_panel` is never used
   --> src/ui/manage_connections/schemas.rs:143:15
    |
143 | pub(super) fn build_manager_panel(
    |               ^^^^^^^^^^^^^^^^^^^

warning: function `is_sqlite_driver` is never used
  --> src/ui/manage_connections/sqlite.rs:56:15
   |
56 | pub(super) fn is_sqlite_driver(driver_name: &str) -> bool {
   |               ^^^^^^^^^^^^^^^^

warning: function `file_path_field_template` is never used
  --> src/ui/manage_connections/sqlite.rs:61:15
   |
61 | pub(super) fn file_path_field_template(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `attach_file_path_editor_row` is never used
  --> src/ui/manage_connections/sqlite.rs:78:15
   |
78 | pub(super) fn attach_file_path_editor_row(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: struct `ReportEditorQueryDiffV1` is never constructed
  --> src/ui/new_report_dialog.rs:88:19
   |
88 | pub(crate) struct ReportEditorQueryDiffV1 {
   |                   ^^^^^^^^^^^^^^^^^^^^^^^

warning: function `compute_report_editor_query_diff` is never used
   --> src/ui/new_report_dialog.rs:102:15
    |
102 | pub(crate) fn compute_report_editor_query_diff(
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `report_queries_match_for_legacy_diff` is never used
   --> src/ui/new_report_dialog.rs:150:4
    |
150 | fn report_queries_match_for_legacy_diff(original: &ReportQuery, current: &ReportQuery) -> bool {
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: variants `ManagePrompts` and `ManageConnections` are never constructed
   --> src/ui/workspace/mod.rs:145:5
    |
135 | pub(crate) enum WorkspaceInput {
    |                 -------------- variants in this enum
...
145 |     ManagePrompts,
    |     ^^^^^^^^^^^^^
146 |     /// Opens the connection manager from the inline error card.
147 |     ManageConnections,
    |     ^^^^^^^^^^^^^^^^^
    |
    = note: `WorkspaceInput` has a derived impl for the trait `Debug`, but this is intentionally ignored during dead code analysis

warning: function `active_overlay_shows_footer` is never used
    --> src/ui/workspace/mod.rs:1023:4
     |
1023 | fn active_overlay_shows_footer(state: &AppState) -> bool {
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `overlay_headline_visible` is never used
    --> src/ui/workspace/mod.rs:1035:4
     |
1035 | fn overlay_headline_visible(state: &AppState) -> bool {
     |    ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `active_overlay_shows_cancel` is never used
    --> src/ui/workspace/mod.rs:1040:4
     |
1040 | fn active_overlay_shows_cancel(state: &AppState) -> bool {
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `overlay_headline` is never used
    --> src/ui/workspace/mod.rs:1048:4
     |
1048 | fn overlay_headline(state: &AppState) -> String {
     |    ^^^^^^^^^^^^^^^^

warning: function `active_overlay_shows_action` is never used
    --> src/ui/workspace/mod.rs:1127:4
     |
1127 | fn active_overlay_shows_action(state: &AppState, action: ExecutionErrorAction) -> bool {
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `generated_page_layout_for_queries` is never used
   --> src/ui/workspace/page_layout/common/layout_adapter.rs:613:4
    |
613 | fn generated_page_layout_for_queries(query_names: &[String]) -> PageLayoutV1 {
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `query_table_column_text_candidates` is never used
  --> src/ui/workspace/page_layout/common/query_table.rs:56:15
   |
56 | pub(crate) fn query_table_column_text_candidates(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `query_table_column_widths` is never used
  --> src/ui/workspace/page_layout/common/query_table.rs:88:15
   |
88 | pub(crate) fn query_table_column_widths<F>(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `query_table_page_slice_width` is never used
   --> src/ui/workspace/page_layout/common/query_table.rs:236:15
    |
236 | pub(crate) fn query_table_page_slice_width(columns: &[&QueryTableColumnV1]) -> f64 {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `query_table_columns_for_page_slice` is never used
   --> src/ui/workspace/page_layout/common/query_table.rs:244:15
    |
244 | pub(crate) fn query_table_columns_for_page_slice<'a>(
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: struct `QueryTableSliceContextV1` is never constructed
   --> src/ui/workspace/page_layout/common/query_table.rs:307:12
    |
307 | pub struct QueryTableSliceContextV1<'a> {
    |            ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `query_table_slice_context_for_page_index` is never used
   --> src/ui/workspace/page_layout/common/query_table.rs:339:8
    |
339 | pub fn query_table_slice_context_for_page_index<'a>(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `default_query_table_row_height_points` is never used
  --> src/ui/workspace/page_layout/common/query_table_defaults.rs:33:15
   |
33 | pub(crate) fn default_query_table_row_height_points() -> f64 {
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: variants `QueryDelta` and `ThumbnailRetry` are never constructed
  --> src/ui/workspace/page_layout/common/runtime.rs:14:5
   |
12 | pub(crate) enum PageSetRefreshReasonV1 {
   |                 ---------------------- variants in this enum
13 |     /// The report query list changed after an editor apply action.
14 |     QueryDelta,
   |     ^^^^^^^^^^
...
18 |     ThumbnailRetry,
   |     ^^^^^^^^^^^^^^
   |
   = note: `PageSetRefreshReasonV1` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: function `install_report_refresh_invalidation_hooks` is never used
  --> src/ui/workspace/page_layout/common/runtime.rs:39:15
   |
39 | pub(crate) fn install_report_refresh_invalidation_hooks(
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `clear_report_refresh_invalidation_hooks` is never used
  --> src/ui/workspace/page_layout/common/runtime.rs:48:15
   |
48 | pub(crate) fn clear_report_refresh_invalidation_hooks() {
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: field `underline` is never read
  --> src/ui/workspace/page_layout/common/text_layout.rs:24:16
   |
10 | pub(crate) struct PangoTextLayoutSpec {
   |                   ------------------- field in this struct
...
24 |     pub(crate) underline: bool,
   |                ^^^^^^^^^
   |
   = note: `PangoTextLayoutSpec` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: constant `HANDLE_SIZE_PX` is never used
  --> src/ui/workspace/page_layout/editor/mod.rs:70:7
   |
70 | const HANDLE_SIZE_PX: f64 = 8.0;
   |       ^^^^^^^^^^^^^^

warning: constant `CONTINUATION_PAGE_GAP_PX` is never used
  --> src/ui/workspace/page_layout/editor/mod.rs:77:7
   |
77 | const CONTINUATION_PAGE_GAP_PX: f64 = 28.0;
   |       ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `set_current_date_snapshot` is never used
    --> src/ui/workspace/page_layout/editor/mod.rs:1301:4
     |
1301 | fn set_current_date_snapshot(
     |    ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `text_frame_layout_spec` is never used
   --> src/ui/workspace/page_layout/editor/canvas.rs:853:4
    |
853 | fn text_frame_layout_spec(
    |    ^^^^^^^^^^^^^^^^^^^^^^

warning: variants `Touchscreen` and `Trackpad` are never constructed
  --> src/ui/workspace/page_layout/editor/input.rs:35:5
   |
30 | pub(crate) enum EditorInputProfile {
   |                 ------------------ variants in this enum
...
35 |     Touchscreen,
   |     ^^^^^^^^^^^
36 |     /// A future multi-touch trackpad-oriented control path.
37 |     Trackpad,
   |     ^^^^^^^^
   |
   = note: `EditorInputProfile` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: function `build_warning_window` is never used
  --> src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs:99:4
   |
99 | fn build_warning_window(parent: &gtk::Window, title: &str) -> gtk::Window {
   |    ^^^^^^^^^^^^^^^^^^^^

warning: methods `anchor` and `scope` are never used
   --> src/ui/workspace/page_layout/editor/selection.rs:101:19
    |
 82 | impl SelectionStateV1 {
    | --------------------- methods in this implementation
...
101 |     pub(crate) fn anchor(&self) -> Option<&SelectionTargetV1> {
    |                   ^^^^^^
...
106 |     pub(crate) fn scope(&self) -> Option<&SelectionScopeV1> {
    |                   ^^^^^

warning: methods `is_mixed`, `exact_value`, and `placeholder_text` are never used
   --> src/ui/workspace/page_layout/editor/selection.rs:216:19
    |
214 | impl<T> SelectionPropertyStateV1<T> {
    | ----------------------------------- methods in this implementation
215 |     /// Returns whether the property state represents mixed values.
216 |     pub(crate) fn is_mixed(&self) -> bool {
    |                   ^^^^^^^^
...
221 |     pub(crate) fn exact_value(&self) -> Option<&T> {
    |                   ^^^^^^^^^^^
...
229 |     pub(crate) fn placeholder_text(&self) -> Option<&'static str> {
    |                   ^^^^^^^^^^^^^^^^

warning: function `apply_value_to_supported_items` is never used
   --> src/ui/workspace/page_layout/editor/selection.rs:259:15
    |
259 | pub(crate) fn apply_value_to_supported_items<T: Clone>(values: &mut [Option<T>], next: T) {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: variant `ExpandCollapse` is never constructed
  --> src/ui/workspace/page_layout/editor/widget_tree.rs:88:5
   |
80 | pub(crate) enum TreeRowKindV1 {
   |                 ------------- variant in this enum
...
88 |     ExpandCollapse,
   |     ^^^^^^^^^^^^^^
   |
   = note: `TreeRowKindV1` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: function `query_table_child_breadcrumb_label` is never used
   --> src/ui/workspace/page_layout/editor/widgets/query_table/child.rs:292:15
    |
292 | pub(crate) fn query_table_child_breadcrumb_label(kind: &QueryTableChildKindV1) -> gtk::Label {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: associated function `new` is never used
  --> src/ui/workspace/page_layout/renderer/pdf.rs:35:19
   |
33 | impl PdfExportError {
   | ------------------- associated function in this implementation
34 |     /// Creates a new export error with the supplied message.
35 |     pub(crate) fn new(message: impl Into<String>) -> Self {
   |                   ^^^

warning: function `render_page_result_to_preview_widget` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:267:15
    |
267 | pub(crate) fn render_page_result_to_preview_widget(result: &PageRenderResultV1) -> gtk::Widget {
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `render_page_result_to_preview_cairo` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:400:15
    |
400 | pub(crate) fn render_page_result_to_preview_cairo(
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `draw_page_result_background` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:415:4
    |
415 | fn draw_page_result_background(
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `draw_page_result_border` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:436:4
    |
436 | fn draw_page_result_border(context: &gtk::cairo::Context, page_width: f64, page_height: f64) {
    |    ^^^^^^^^^^^^^^^^^^^^^^^

warning: function `draw_page_result_label` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:443:4
    |
443 | fn draw_page_result_label(context: &gtk::cairo::Context, label: &str, page_height: f64) {
    |    ^^^^^^^^^^^^^^^^^^^^^^

warning: function `replay_page_render_operations` is never used
   --> src/ui/workspace/page_layout/renderer/preview.rs:456:4
    |
456 | fn replay_page_render_operations(
    |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `report_title`, `report_file_path`, `assets`, and `attachments` are never used
   --> src/ui/workspace/page_layout/renderer/render_context.rs:125:12
    |
 45 | impl PageRenderContextV1 {
    | ------------------------ methods in this implementation
...
125 |     pub fn report_title(&self) -> &str {
    |            ^^^^^^^^^^^^
...
130 |     pub fn report_file_path(&self) -> Option<&std::path::Path> {
    |            ^^^^^^^^^^^^^^^^
...
135 |     pub fn assets(&self) -> &ReportAssetsV1 {
    |            ^^^^^^
...
140 |     pub fn attachments(&self) -> &ReportAttachmentsV1 {
    |            ^^^^^^^^^^^

warning: function `page_render_page_for_target` is never used
   --> src/ui/workspace/page_layout/renderer/render_plan.rs:242:8
    |
242 | pub fn page_render_page_for_target<'a>(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `page_render_target_label` is never used
   --> src/ui/workspace/page_layout/renderer/render_plan.rs:278:8
    |
278 | pub fn page_render_target_label(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `render_plan_context_for_target` is never used
   --> src/ui/workspace/page_layout/renderer/render_plan.rs:308:8
    |
308 | pub fn render_plan_context_for_target(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `render_plan_contexts_in_render_order` is never used
   --> src/ui/workspace/page_layout/renderer/render_plan.rs:331:8
    |
331 | pub fn render_plan_contexts_in_render_order(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: fields `page_target`, `page_id`, `page_index`, `page_role`, `page_bounds`, and `widget_count` are never read
  --> src/ui/workspace/page_layout/renderer/render_result.rs:18:9
   |
16 | pub struct PageRenderResultV1 {
   |            ------------------ fields in this struct
17 |     /// The page target that was rendered.
18 |     pub page_target: PageRenderTargetV1,
   |         ^^^^^^^^^^^
19 |     /// The page ID that was rendered.
20 |     pub page_id: String,
   |         ^^^^^^^
21 |     /// The page index that was rendered.
22 |     pub page_index: usize,
   |         ^^^^^^^^^^
23 |     /// The page role within a horizontal continuation sequence.
24 |     pub page_role: PageRenderPageRoleV1,
   |         ^^^^^^^^^
...
30 |     pub page_bounds: RectV1,
   |         ^^^^^^^^^^^
31 |     /// The number of widgets rendered on this page.
32 |     pub widget_count: usize,
   |         ^^^^^^^^^^^^
   |
   = note: `PageRenderResultV1` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: methods `page_target`, `display_label`, `page_setup`, and `page_bounds` are never used
  --> src/ui/workspace/page_layout/renderer/render_result.rs:67:12
   |
37 | impl PageRenderResultV1 {
   | ----------------------- methods in this implementation
...
67 |     pub fn page_target(&self) -> &PageRenderTargetV1 {
   |            ^^^^^^^^^^^
...
72 |     pub fn display_label(&self) -> &str {
   |            ^^^^^^^^^^^^^
...
77 |     pub fn page_setup(&self) -> &PageSetupV1 {
   |            ^^^^^^^^^^
...
82 |     pub fn page_bounds(&self) -> &RectV1 {
   |            ^^^^^^^^^^^

warning: function `page_render_results_for_plan` is never used
   --> src/ui/workspace/page_layout/renderer/render_result.rs:101:8
    |
101 | pub fn page_render_results_for_plan(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: methods `is_primary` and `is_continuation` are never used
  --> src/ui/workspace/page_layout/renderer/render_target.rs:35:12
   |
24 | impl PageRenderTargetV1 {
   | ----------------------- methods in this implementation
...
35 |     pub fn is_primary(&self) -> bool {
   |            ^^^^^^^^^^
...
40 |     pub fn is_continuation(&self) -> bool {
   |            ^^^^^^^^^^^^^^^

warning: function `page_render_target_display_label` is never used
  --> src/ui/workspace/page_layout/renderer/render_target.rs:78:8
   |
78 | pub fn page_render_target_display_label(
   |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `continuation_index_to_label` is never used
  --> src/ui/workspace/page_layout/renderer/render_target.rs:95:4
   |
95 | fn continuation_index_to_label(index: usize) -> String {
   |    ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `page_render_page_for_target` is never used
   --> src/ui/workspace/page_layout/renderer/render_target.rs:158:8
    |
158 | pub fn page_render_page_for_target<'a>(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `page_render_continuation_count` is never used
   --> src/ui/workspace/page_layout/renderer/render_target.rs:284:8
    |
284 | pub fn page_render_continuation_count(plan: &PageRenderPlanV1, page_id: &str) -> usize {
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `page_render_target_exists` is never used
   --> src/ui/workspace/page_layout/renderer/render_target.rs:300:8
    |
300 | pub fn page_render_target_exists(plan: &PageRenderPlanV1, target: &PageRenderTargetV1) -> bool {
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `validate_page_render_target` is never used
   --> src/ui/workspace/page_layout/renderer/render_target.rs:337:8
    |
337 | pub fn validate_page_render_target(
    |        ^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: struct `DummyWidgetRendererV1` is never constructed
  --> src/ui/workspace/page_layout/renderer/tests.rs:24:19
   |
24 | pub(crate) struct DummyWidgetRendererV1;
   |                   ^^^^^^^^^^^^^^^^^^^^^

warning: function `apply_placeholder_page_tile_state` is never used
   --> src/ui/workspace/page_layout/renderer/viewer_card.rs:167:15
    |
167 | pub(crate) fn apply_placeholder_page_tile_state(
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: function `clear_selection_keep_focus` is never used
  --> src/ui/workspace/page_layout/renderer/viewer_selection.rs:82:15
   |
82 | pub(crate) fn clear_selection_keep_focus(state: &mut PreviewCanvasStateV1) {
   |               ^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: fields `scroll_x` and `scroll_y` are never read
  --> src/ui/workspace/page_layout/renderer/viewer_state.rs:59:16
   |
56 | pub(crate) struct PreviewViewportStateV1 {
   |                   ---------------------- fields in this struct
...
59 |     pub(crate) scroll_x: f64,
   |                ^^^^^^^^
60 |     pub(crate) scroll_y: f64,
   |                ^^^^^^^^
   |
   = note: `PreviewViewportStateV1` has derived impls for the traits `Debug` and `Clone`, but these are intentionally ignored during dead code analysis

warning: method `insert` is never used
  --> src/ui/workspace/page_layout/renderer/widget_dispatch.rs:83:12
   |
69 | impl PageRenderableWidgetRegistryV1 {
   | ----------------------------------- method in this implementation
...
83 |     pub fn insert(
   |            ^^^^^^

warning: methods `set_clip_rect` and `operation_count` are never used
  --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:43:8
   |
37 | pub trait PageRenderDrawSinkV1 {
   |           -------------------- methods in this trait
...
43 |     fn set_clip_rect(&mut self, rect: RectV1);
   |        ^^^^^^^^^^^^^
...
92 |     fn operation_count(&self) -> usize;
   |        ^^^^^^^^^^^^^^^

warning: variant `ClipRect` is never constructed
   --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:172:5
    |
170 | pub enum PageRenderDrawOperationV1 {
    |          ------------------------- variant in this enum
171 |     /// A clipping region was set.
172 |     ClipRect(RectV1),
    |     ^^^^^^^^
    |
    = note: `PageRenderDrawOperationV1` has derived impls for the traits `Clone` and `Debug`, but these are intentionally ignored during dead code analysis

warning: struct `DummyWidgetV1` is never constructed
   --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:210:12
    |
210 | pub struct DummyWidgetV1 {
    |            ^^^^^^^^^^^^^

warning: associated function `new` is never used
   --> src/ui/workspace/page_layout/renderer/widget_render_contract.rs:217:12
    |
215 | impl DummyWidgetV1 {
    | ------------------ associated function in this implementation
216 |     /// Creates a new dummy widget with the specified text.
217 |     pub fn new(text: impl Into<String>) -> Self {
    |            ^^^

warning: multiple methods are never used
   --> src/ui/workspace/page_layout/renderer/widget_slice_context.rs:78:12
    |
 26 | impl PageRenderWidgetSliceContextV1 {
    | ----------------------------------- methods in this implementation
...
 78 |     pub fn widget_object_id(&self) -> &str {
    |            ^^^^^^^^^^^^^^^^
...
 88 |     pub fn column_slice_count(&self) -> usize {
    |            ^^^^^^^^^^^^^^^^^^
...
 98 |     pub fn row_slice_count(&self) -> usize {
    |            ^^^^^^^^^^^^^^^
...
103 |     pub fn is_primary_column_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^^^^^^^^
...
108 |     pub fn is_primary_row_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^^^^^
...
113 |     pub fn is_primary_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^
...
118 |     pub fn is_continuation_column_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
...
123 |     pub fn is_continuation_row_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^^^^^^^^^^
...
128 |     pub fn is_continuation_slice(&self) -> bool {
    |            ^^^^^^^^^^^^^^^^^^^^^

warning: constant `QUERY_ROW_LABEL_CHARACTER_BUDGET` is never used
  --> src/ui/workspace/query_execution_card.rs:11:7
   |
11 | const QUERY_ROW_LABEL_CHARACTER_BUDGET: usize = 48;
   |       ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: `akhsia` (bin "akhsia") generated 351 warnings (run `cargo fix --bin "akhsia" -p akhsia` to apply 132 suggestions)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.18s

## cargo doc --no-deps Output

 Documenting akhsia v0.1.0 (/home/ciasaboark/Projects/Akhsia)
warning: Gtk.ComboBox is deprecated
at <stdin> line 23 column 9:
  23 |        ComboBox driver_selector {
     |        ^
hint: Use [class@Gtk.DropDown] instead

warning: Gtk.ComboBox is deprecated
at <stdin> line 35 column 17:
  35 |                ComboBox driver_selector {
     |                ^
hint: Use [class@Gtk.DropDown] instead

    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.42s
   Generated /home/ciasaboark/Projects/Akhsia/target/doc/akhsia/index.html and 3 other files

## cargo audit Output

    Fetching advisory database from `https://github.com/RustSec/advisory-db.git`
      Loaded 1145 security advisories (from /tmp/akhsia-cargo-home/advisory-db)
    Updating crates.io index
    Scanning Cargo.lock for vulnerabilities (419 crate dependencies)
Crate:     instant
Version:   0.1.13
Warning:   unmaintained
Title:     `instant` is unmaintained
Date:      2024-09-01
ID:        RUSTSEC-2024-0384
URL:       https://rustsec.org/advisories/RUSTSEC-2024-0384

Crate:     paste
Version:   1.0.15
Warning:   unmaintained
Title:     `paste` - no longer maintained
Date:      2024-10-07
ID:        RUSTSEC-2024-0436
URL:       https://rustsec.org/advisories/RUSTSEC-2024-0436

Crate:     ttf-parser
Version:   0.25.1
Warning:   unmaintained
Title:     `ttf-parser` is unmaintained
Date:      2026-06-28
ID:        RUSTSEC-2026-0192
URL:       https://rustsec.org/advisories/RUSTSEC-2026-0192

warning: 3 allowed warnings found
