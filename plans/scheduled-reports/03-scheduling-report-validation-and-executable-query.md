# Ticket 03: Report Validation and Scheduled Query Construction

Expected end state: scheduled runs can load a live `.akh` report from disk,
validate the current prompt definitions against the saved prompt values, and
render executable SQL through the existing query renderer. This ticket should
end with a clean `cargo build` and `cargo test`.

Target files:

- `src/scheduling/report_validation.rs`
- `src/scheduling/mod.rs`

Checklist:

- [ ] Add the report-loading helper.
- [ ] Add the runtime schema-context validator.
- [ ] Add the scheduled executable-query builder.
- [ ] Reuse the existing prompt validation and query rendering helpers instead
      of inventing a second rendering path.
- [ ] Add unit tests for missing prompts, stale prompt values, and live-file
      loading.
- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

Exact function requirements:

- `load_report_definition(path: &Path) -> Result<ReportDefinition, String>`
  - Must read the current live `.akh` file from `path`.
  - Must fail when the file is missing or unreadable.
  - Must not fall back to cached schedule data.
- `validate_runtime_schema_context(report: &ReportDefinition, connection_profiles: &[ConnectionProfile], selected_schema: Option<&str>) -> Result<(), String>`
  - Must reject a schedule when the report no longer uses `??schema??`.
  - Must reject a schedule when the chosen connection no longer supports schemas.
  - Must reject a schedule when the selected schema name no longer exists on the connection.
- `build_scheduled_executable_query(report: &ReportDefinition, selected_query: Option<&ReportQuery>, prompt_values: &HashMap<String, String>) -> Result<ExecutableQuery, String>`
  - Must validate the current prompt definitions before building SQL.
  - Must validate that every prompt referenced by the report has a saved value.
  - Must validate that every saved value still matches the current prompt definition.
  - Must return a descriptive error when the report has a missing prompt, an invalid prompt, or a stale saved value.
  - Must call `build_executable_query_for_query` internally after validation succeeds.
  - Must accept `None` for legacy single-query reports and `Some(query)` for named queries.

Behavior rules:

- Runtime validation is semantic, not fingerprint-based.
- A changed prompt description does not matter if the saved value still fits.
- A changed min/max rule matters only if the saved value is now invalid.
- If validation fails, the function returns an error before any driver call is made.
- The selected schema, if valid, is rendered through the existing
  `QueryPart::SelectedSchema` path.

Implementation guidance:

- Reuse `validate_report_prompts` and `validate_prompt_references` from
  `src/prompt_validation/report.rs`.
- Keep the helper deterministic and side-effect free except for loading the
  current report file.

Tests to add:

- `load_report_definition_reads_the_live_file`
  - Write a minimal `.akh` file to a temp path.
  - Assert the loader reads that exact file.
- `build_scheduled_executable_query_rejects_missing_prompt_values`
  - Assert a referenced prompt with no saved value fails before SQL is built.
- `build_scheduled_executable_query_rejects_stale_prompt_values`
  - Assert a saved value that no longer passes the current prompt validation
    rules fails before SQL is built.
- `build_scheduled_executable_query_accepts_valid_prompt_values`
  - Assert a report with unchanged prompt definitions builds executable SQL.
- `validate_runtime_schema_context_rejects_missing_selected_schema`
  - Assert the helper rejects a schema that is no longer available.

Verification:

- Run `cargo build`.
- Run `cargo test`.
