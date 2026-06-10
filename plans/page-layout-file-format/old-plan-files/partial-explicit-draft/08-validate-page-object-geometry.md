# 08-validate-page-object-geometry

Expected result: `cargo build` should pass after this task.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [ ] Extend `validate_page_layout` from task 07.
- [ ] For each `layout.objects` item with blank trimmed ID, push error containing `page object id must not be blank`.
- [ ] For each object with `bounds.width.value <= 0.0`, push error containing the object ID and `width must be greater than zero`.
- [ ] For each object with `bounds.height.value <= 0.0`, push error containing the object ID and `height must be greater than zero`.
- [ ] If `layout.page_setup.paper_size` is `PaperSizeV1::Custom { width, height }`, validate both values are greater than zero.
- [ ] Custom width error must contain `custom paper width`.
- [ ] Custom height error must contain `custom paper height`.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- `validate_page_layout_reports_zero_object_bounds`

Create one valid page definition and one object with:

- `id: "bad-object"`
- `bounds.width.value == 0.0`
- `bounds.height.value == 1.0`

Assertions:

- [ ] result is `Err`
- [ ] at least one error contains `bad-object`
- [ ] at least one error contains `width must be greater than zero`

This test is expected to pass.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

