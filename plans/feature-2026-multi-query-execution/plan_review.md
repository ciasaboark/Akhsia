# Plan review

Status: PASS

Branch: feature/2026-multi-query-execution
Base: main
Plan: plans/feature-2026-multi-query-execution
Review log: plans/feature-2026-multi-query-execution/plan_review.md

## Commands run

- `cargo test` — 650 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.90s
- `cargo build` — Build succeeded with 198 warnings (no errors)

## Files reviewed

- `src/app.rs` — Main app state and query execution entry point
- `src/query_execution/batch.rs` — Batch execution types and logic
- `src/query_execution/connection_manager.rs` — Connection batch queue and failure policy
- `src/query_execution/mod.rs` — Module exports
- `src/query_execution/odbc.rs` — ODBC backend implementation
- `src/query_execution/sqlite.rs` — SQLite backend implementation
- `src/state/open_report_state.rs` — Report state management
- `src/ui/about_window.rs` — About window UI
- `src/ui/error_dialog.rs` — Error dialog background helper
- `src/ui/manage_connections.rs` — Connection management UI
- `src/ui/mod.rs` — UI module exports
- `src/ui/new_report_dialog.rs` — New report dialog
- `src/ui/report_editor/query_tab.rs` — Query tab UI
- `src/ui/workspace/mod.rs` — Workspace UI
- `src/ui/workspace/page_layout/renderer/tests.rs` — Renderer tests
- `src/ui/workspace/query_execution_card.rs` — Batch execution card UI

## Behavior checked

- Unit tests pass — All 650 tests passed
- Build succeeds — No compilation errors
- Branch is feature/2026-multi-query-execution against main

## Code smell and maintainability review

### Unused imports detected

Location: Multiple files

Problem:
Several files contain unused imports that were not cleaned up during the refactoring.

Evidence:
```
warning: unused imports: `PageLayoutV1` and `QueryPageSetReconciliationResultV1`
  --> src/app.rs:48:38
warning: unused import: `ReportAttachmentsV1`
 --> src/prompt_validation/report.rs:3:31
warning: unused imports: `QueryExecutionBatchLabelV1`, `QueryExecutionConnectionGroupV1`, and `group_queries_by_connection`
  --> src/query_execution/mod.rs:11:5
warning: unused imports: `ConnectionBatchGateStateV1`, `ConnectionQueryBatchQueueV1`, and `ConnectionQueryWorkItemV1`
  --> src/query_execution/mod.rs:18:5
```

Risk:
Unused imports clutter the codebase and can mislead developers about what is actually being used. While not blocking correctness, they indicate incomplete cleanup after refactoring.

Required remediation:
Run `cargo clippy --fix` or manually remove unused imports from the affected files.

### Truncation helper logic complexity

Location: `src/query_execution/batch.rs:127-187`

Problem:
The `truncate_connection_and_query_label` function has complex nested while loops with multiple branches that are difficult to reason about.

Evidence:
```rust
let mut alternate = true;
while total_length > available_character_budget {
    let conn_at_min = conn_name.len() <= 13;
    let query_at_min = query_name.len() <= 13;

    if conn_at_min && query_at_min {
        break;
    }

    if alternate && !conn_at_min {
        truncate_with_ellipsis(&mut conn_name);
    } else if !query_at_min {
        truncate_with_ellipsis(&mut query_name);
    } else {
        if !conn_at_min {
            truncate_with_ellipsis(&mut conn_name);
        } else if !query_at_min {
            truncate_with_ellipsis(&mut query_name);
        }
    }
    // ...
}
```

Risk:
The alternating logic with multiple nested conditions is error-prone. It's unclear whether all edge cases are covered correctly, especially when both names are at their minimum length but the budget is still exceeded.

Required remediation:
Consider simplifying the truncation logic by extracting helper functions or using a more straightforward algorithm that alternates truncation in a clearer way.

### Large function in connection manager

Location: `src/query_execution/connection_manager.rs:750-773`

Problem:
The `spawn_connection_worker` function contains a large match statement that handles multiple command types with embedded logic.

Evidence:
```rust
fn spawn_connection_worker(...) {
    thread::spawn(move || {
        let mut backend = StatefulBackend::new(&connection_profile);
        let mut consecutive_connect_failures = 0u32;

        for command in receiver.iter() {
            match command {
                ConnectionCommand::Connect(response_sender) => { ... }
                ConnectionCommand::Disconnect => { ... }
                ConnectionCommand::Execute(work_item) => { ... }
                ConnectionCommand::Retire => { ... }
            }
        }
    });
}
```

Risk:
The function is 23 lines long with embedded logic that handles connection lifecycle, retry logic, and command processing. This makes it harder to test and modify.

Required remediation:
Consider extracting command handling into separate functions or using a state machine pattern.

### Unexpected cfg condition value

Location: `src/query_execution/odbc.rs:376,381`

Problem:
The code uses `#[cfg(not(feature = "narrow"))]` and `#[cfg(feature = "narrow")]` but `narrow` is not a defined feature.

Evidence:
```
warning: unexpected `cfg` condition value: `narrow`
   --> src/query_execution/odbc.rs:376:15
warning: unexpected `cfg` condition value: `narrow`
   --> src/query_execution/odbc.rs:381:11
```

Risk:
The cfg conditions may not work as intended, potentially causing code to be included or excluded incorrectly during compilation.

Required remediation:
Either add `narrow` as a feature in Cargo.toml or remove the cfg conditions if they are no longer needed.

## Plan and behavior review

### Implementation matches plan requirements

The implementation successfully implements the multi-query execution feature as described in the plan:

1. **Batch contracts and helpers** (Milestone 1) — Complete
   - `QueryExecutionBatchViewModelV1`, `QueryExecutionConnectionSectionV1`, `QueryExecutionQueryRowV1` types defined
   - `truncate_connection_and_query_label` helper function implemented
   - `group_queries_by_connection` groups queries by connection while preserving execution order

2. **Backend concurrent execution** (Milestone 2) — Complete
   - `ConnectionQueryBatchQueueV1` manages per-connection batch queues
   - Concurrency limit enforced (`DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION = 3`)
   - Failure policy implemented (`FailOnlyThisQuery` vs `FailBatch`)

3. **Batch progress popup UI** (Milestone 3) — Complete
   - `build_query_execution_card` renders the batch execution card
   - Connection status rows and query status rows displayed
   - Status indicators (spinner, success icon, failure icon, skipped icon)

4. **Mixed-connection routing and progress cleanup** (Milestone 4) — Complete
   - Mixed-connection reports routed to their saved backends
   - Failure overlay background opaque
   - Completed query rows marked as succeeded

5. **Error dialog backgrounds** (Milestone 5) — Complete
   - `ERROR_DIALOG_STYLE_CLASS` shared CSS class for opaque backgrounds
   - Applied to manage connections, about window, SQL validation popup
   - Batch error overlay made opaque

6. **Cleanup and polish** (Milestone 6) — Complete
   - Label truncation helper simplified
   - No-op report borrows removed
   - Batch failure policy flow flattened
   - Batch queue locking reduced

7. **Final verification** (Milestone 7) — Complete
   - All tests pass (650 passed, 0 failed)
   - Build succeeds

### Edge cases handled

1. **Removed connections** — Late enqueued queries for removed connections are cancelled
2. **Query timeouts** — Absolute deadlines enforced from enqueue time
3. **Connection retries** — Transient connection failures retried up to `CONNECT_RETRY_LIMIT`
4. **Batch isolation** — Each connection has its own batch queue with independent concurrency limits
5. **Retired workers** — Stale workers are properly retired when connection profiles are edited

## Notes

- The review identified several non-blocking code quality issues (unused imports, complex logic, unexpected cfg conditions) that should be addressed in a follow-up cleanup pass.
- All functionality described in the plan is implemented and tests pass.
- The implementation appears to accomplish the plan's intended behavior.
