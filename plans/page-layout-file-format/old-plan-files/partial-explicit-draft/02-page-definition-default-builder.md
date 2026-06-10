# 02-page-definition-default-builder

Expected result: `cargo build` should pass after this task.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [ ] Find `impl Default for PageDefinitionV1`.
- [ ] Directly below that `impl`, add:
  - `impl PageDefinitionV1`
  - method `pub(crate) fn new_default(id: String, name: String) -> Self`
- [ ] The method body must return:
  - `id` from the argument
  - `name` from the argument
  - `width: 612.0`
  - `height: 792.0`
- [ ] Do not generate IDs.
- [ ] Do not change `PageSetupV1` in this task.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- `page_definition_new_default_uses_passed_id_name_and_letter_size`

Assertions:

- [ ] `page.id == "page-1"`
- [ ] `page.name == "Page 1"`
- [ ] `page.width == 612.0`
- [ ] `page.height == 792.0`

This test is expected to pass.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

