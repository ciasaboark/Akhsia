# Ticket 11a: Keep CSV panel snapshots raw

## Goal

Make the CSV export configuration panel expose the raw keyed settings that are currently selected in the UI, even when the user has entered an invalid combination such as `Custom` with an empty delimiter.

The panel's validity state should remain a separate signal. The dialog shell uses that signal to disable export when the CSV options are not ready.

## Scope

- Update `AkhCsvExportConfigPanel::options()` so it returns the raw keyed snapshot from the controls instead of normalizing or falling back.
- Preserve the current validation behavior:
  - `is_valid()` remains `false` when custom delimiter text is empty or invalid.
  - the inline custom-delimiter error stays visible while the panel is invalid.
- Keep `options_from_settings(...)` available for export-side conversion and settings restoration.
- Update the CSV panel tests so they assert raw snapshot behavior instead of assuming invalid input is normalized.

## Verification

- `cargo test csv_export_config_panel --quiet`
- `cargo test export_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [x] `AkhCsvExportConfigPanel::options()` returns the raw keyed snapshot without normalizing invalid custom delimiter state.
- [x] CSV panel tests cover the raw snapshot behavior for empty custom delimiters.
- [x] CSV panel validity behavior remains unchanged.
