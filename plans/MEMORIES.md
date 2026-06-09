# Planning Memories

Use these notes when writing future implementation plans for this repo.

## Make the integration boundary explicit

- If a feature is meant to change app behavior, the plan must include the
  actual boundary where the app reads/writes data, not just helper modules.
- A plan is incomplete if it only scaffolds a new library or module but leaves
  the real application path unchanged.
- For file-format work, require the plan to cover the load/save boundary in
  `report_storage.rs` or the equivalent top-level entry points.

## Do not allow placeholder implementations to masquerade as progress

- Tickets that are supposed to deliver behavior must not end with hardcoded
  defaults, empty parity data, or stubbed reconstruction logic.
- If a ticket is allowed to be non-compilable, that must be explicit, and the
  ticket should still require the real behavior before it is marked complete.
- Tests should fail if the implementation returns a stub value instead of doing
  the real work.

## Require at least one end-to-end validation per ticket chain

- Each ticket chain should include a test that exercises the actual user-facing
  path, not only unit tests for isolated helpers.
- For format work, that means at least one ticket must prove open/save behavior
  through the real application boundary.

## Be strict about legacy-vs-new detection

- If a format supports a legacy fallback, the sniffing rule must be exact.
- Do not let a weak JSON shape check accept unrelated files.
- The plan must spell out the expected legacy schema shape or the exact
  validation rule the smaller agent should use.

## Force recovery math and metadata to be real

- If the format promises parity or hash validation, the plan must require the
  real algorithm and the real metadata to be written and checked.
- Do not let a ticket defer the parity/hash work indefinitely while still
  claiming the format is implemented.
- If a plan uses a recovery library, the plan should name the exact data flow
  and the exact validation points where recovered bytes are verified.

## Keep ticket structure tied to completion gates

- Ticket breakdowns should not only separate files; they should separate real
  milestones.
- If one ticket only builds scaffolding for a later ticket, the README or ticket
  file must say that clearly and require the later ticket before the feature is
  considered done.
- Future plans should explicitly mark which ticket is the first one that makes
  the feature usable end to end.
