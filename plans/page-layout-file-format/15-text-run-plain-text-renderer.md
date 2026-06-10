# 15 Text Run Plain Text Renderer

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Directly after `TextRunV1`, add struct `TextRenderContextV1`.
- [x] `TextRenderContextV1` fields:
  - `pub(crate) report_title: String`
  - `pub(crate) generated_date: String`
  - `pub(crate) page_number: usize`
- [x] Add a header comment explaining this contains runtime values used to render generated text runs.
- [x] Add `impl TextRunV1`.
- [x] In that `impl`, add:
  - signature: `pub(crate) fn render_plain_text(&self, context: &TextRenderContextV1) -> String`
- [x] Behavior:
  - `Literal { value }` returns `value.clone()`.
  - `ReportTitle` returns `context.report_title.clone()`.
  - `GeneratedDate { .. }` returns `context.generated_date.clone()`. Ignore the format value in this task.
  - `PageNumber` returns `context.page_number.to_string()`.
- [x] Add `impl TextFrameObjectV1`.
- [x] In that `impl`, add:
  - signature: `pub(crate) fn render_plain_text(&self, context: &TextRenderContextV1) -> String`
- [x] Behavior: render each run with `TextRunV1::render_plain_text`, concatenate in order, and return one `String`.

## Tests To Add

In `src/state/report_layout.rs` tests, add:

- test name: `text_run_render_plain_text_uses_context_values`

Assertions:

- [x] Literal `"Static"` renders `"Static"`.
- [x] `ReportTitle` renders the context report title `"Quarterly Report"`.
- [x] `GeneratedDate { format: None }` renders the context date `"2026-05-30"`.
- [x] `PageNumber` renders `"7"` when `page_number` is `7`.

Add test:

- test name: `text_frame_render_plain_text_concatenates_runs_in_order`

Assertions:

- [x] Create runs: literal `"Page "`, page number, literal `" of report "`, report title.
- [x] With title `"Sales"` and page number `3`, rendered text equals `"Page 3 of report Sales"`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `TextRenderContextV1`.
- Added plain-text rendering for individual text runs and complete text frames.
- Added tests for generated context values and run concatenation.
- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
