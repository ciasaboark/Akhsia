# 32 Defaults Documentation

Expected end state: `cargo build` should pass. No new test is required for this documentation-only task.

## Files To Modify

- `docs/report-file-format.md`

## Exact Changes

- [x] Open `docs/report-file-format.md`.
- [x] Find the section that documents v5 report layout data.
- [x] Add or update a subsection titled `Page layout defaults`.
- [x] Document these defaults exactly:
  - default paper size is US Letter
  - default orientation is portrait
  - default margins are `0.25in` on every side
  - default page definition dimensions are `612 x 792` PDF points
  - default generated page layout contains one title frame, one generated date frame, one divider line, and one query table
- [x] Add or update a subsection titled `Page object references`.
- [x] Document:
  - image frame objects reference `assets.images` by `asset_id`
  - query table objects reference `queries` by `query_name`
  - object IDs must be unique within a page layout
- [x] Do not document features that are not implemented yet.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with existing warnings.
- `cargo test` passed with existing warnings.
