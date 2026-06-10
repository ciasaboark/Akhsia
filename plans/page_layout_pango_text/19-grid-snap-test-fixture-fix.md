# 19 - Grid Snap Test Fixture Fix

## Goal
Fix the failing grid-snap unit test so the metric page-setup fixture actually requests metric units before asserting metric snap increments.

## Files to Modify

- Update `src/ui/workspace/page_layout/editor/mod.rs`

## Implementation

Adjust the failing test fixture so it matches the behavior under test:

- set the metric page setup's `unit_system` to `Metric`
- keep the custom metric page size values used by the test
- keep the existing US-customary assertions unchanged

Do not change the production snap-step implementation unless the test still fails after the fixture is corrected.

## Tests to Add

No new tests are required for this ticket.

## Verification

Run:

- `cargo test ui::workspace::page_layout::editor -- --nocapture`
- `cargo test`

## Completion Criteria

- The grid-snap metric test passes with a correctly configured metric fixture.
- The full test suite no longer fails on this setup mismatch.
