# Ticket: Gate export on panel validity and show CSV custom-delimiter errors

Depends on: `tickets/6e-store-export-panel-key-values.md`

## Summary

Add a panel-validity signal contract so each export config panel can tell the export dialog shell whether its current options are usable. The shell must disable `Export` whenever the active config panel is invalid, or when the folder/filename validation is failing. The CSV config panel must also show an inline error label beneath the custom-delimiter row when the user selects `Custom` and leaves the delimiter empty or invalid.

## Current Behavior

The export dialog already tracks the selected format and the current panel settings, but it does not have a panel-owned validity signal. The export button is still controlled only by the target path validation and the busy state. The CSV panel does not yet render an inline custom-delimiter error row that is hidden by default.

## Desired Behavior

When a config panel is created:

1. It must parse the supplied saved settings and emit its current validity state immediately after initialization.
2. It must emit a new validity state every time the user changes one of its controls.
3. The validity signal must be emitted even when the panel is restored from saved settings rather than edited manually.

For the CSV config panel:

1. The panel must include a hidden-by-default error label directly beneath the custom-delimiter row.
2. When the delimiter choice is `Custom` and the entry is empty, the label must become visible with an `error` style and a message that tells the user to enter a custom delimiter.
3. When the custom delimiter text is invalid, the same error label must stay visible and show the validation error message.
4. When the panel becomes valid again, the label must be hidden and cleared.

## Blueprint Layout

The CSV export config panel must use this Blueprint layout, with the custom-delimiter error label hidden by default:

```blueprint
using Gtk 4.0;

template $AkhCsvExportConfigPanelContent: Box {
    orientation: vertical;
    spacing: 10;
    margin-top: 16;
    margin-bottom: 16;
    margin-start: 16;
    margin-end: 16;
    width-request: 400;

    Box {
        orientation: horizontal;
        spacing: 16;

        Label {
            label: _("Delimiter");
            styles [
                "title-4",
            ]
        }

        Box {
            hexpand: true;
        }

        DropDown delimiter_dropdown {
            hexpand: true;
            model: Gtk.StringList {
                strings [
                    "Comma",
                    "Tab",
                    "Pipe",
                    "Custom",
                ]
            };
        }
    }

    Box custom_delimiter_box {
        orientation: horizontal;
        spacing: 16;
        margin-bottom: 16;
        visible: false;

        Label {
            label: _("Custom Delimiter");
            styles [
                "title-5",
            ]
        }

        Box {
            hexpand: true;
        }

        Entry custom_delimiter_entry {
            width-chars: 4;
            valign: center;
        }
    }

    Box custom_delimiter_error_box {
        orientation: horizontal;
        margin-bottom: 16;
        visible: false;

        Label custom_delimiter_error_label {
            label: _("Enter a custom delimiter.");
            styles [
                "error",
            ]
        }
    }

    Box {
        orientation: horizontal;
        spacing: 16;

        Label {
            label: _("Include Headers");
            styles [
                "title-4",
            ]
        }

        Box {
            hexpand: true;
        }

        Switch header_switch {}
    }

    Box {
        orientation: horizontal;
        spacing: 16;
        margin-bottom: 16;

        Label {
            label: _("Include column names as the first row");
            styles [
                "title-5",
            ]
        }

        Box {
            hexpand: true;
        }
    }

    Box {
        orientation: horizontal;
        spacing: 16;
        margin-bottom: 16;

        Label {
            label: _("Quote Style");
            styles [
                "title-4",
            ]
        }

        Box {
            hexpand: true;
        }

        DropDown quote_style_dropdown {
            hexpand: true;
            model: Gtk.StringList {
                strings [
                    "When Required",
                    "Always",
                    "Non-Numeric",
                    "Never",
                ]
            };
        }
    }

    Box {
        orientation: horizontal;
        spacing: 16;

        Label {
            label: _("Encoding");
            styles [
                "title-4",
            ]
        }

        Box {
            hexpand: true;
        }

        DropDown encoding_dropdown {
            hexpand: true;
            model: Gtk.StringList {
                strings [
                    "UTF-8",
                    "UTF-16",
                    "ASCII",
                ]
            };
        }
    }

    Box {
        orientation: horizontal;
        spacing: 16;

        Label {
            label: _("Include Byte Order Marker");
            styles [
                "title-5",
            ]
        }

        Box {
            hexpand: true;
        }

        Switch bom_switch {}
    }
}
```

For the export dialog shell:

1. Listen for the active panel’s validity signal.
2. Track whether the CSV panel and XLSX panel are currently valid.
3. Disable `Export` whenever the active panel is invalid.
4. Also disable `Export` whenever the folder or filename validation is failing.
5. Keep the existing warning behavior for an existing target file, since that still uses the overwrite prompt.
6. Leave the busy spinner behavior unchanged except that it must still keep `Export` disabled while export work is in flight.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/csv_export_config_panel/csv_export_config_panel.blp`
  1. Add a hidden error label beneath the custom-delimiter row.
  2. Style that label with the existing `error` style class.

- `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  1. Emit a `config-valid-changed` signal when the panel initializes.
  2. Emit the same validity change whenever the delimiter choice, custom delimiter text, headers switch, quote-style dropdown, encoding dropdown, or BOM switch changes.
  3. Show and hide the custom-delimiter error label based on the current delimiter selection and entry text.
  4. Keep the existing suffix and keyed-settings behavior intact.

- `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  1. Emit a `config-valid-changed` signal when the panel initializes.
  2. Emit the same validity signal whenever one of the XLSX toggles changes.
  3. Keep the XLSX panel’s validity state true when its current settings are usable.
  4. Keep the existing suffix and keyed-settings behavior intact.

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Track the active panel’s validity state and the inactive panel’s last emitted validity state.
  2. Recompute whether the `Export` button should be sensitive whenever panel validity or target validation changes.
  3. Keep the dialog’s busy spinner state working as it does now.

### Types, Classes, and Functions

#### Update

- `AkhCsvExportConfigPanel` in `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Kind: component
  - Required changes:
    1. Add a validity notification path for the export dialog shell.
    2. Show or hide the inline custom-delimiter error label based on current control state.
    3. Emit invalid when `Custom` is selected and the delimiter is empty or invalid.

- `AkhXlsxExportConfigPanel` in `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Kind: component
  - Required changes:
    1. Add a validity notification path for the export dialog shell.
    2. Emit valid whenever the XLSX settings are usable.

- `AkhExportDialogContent` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: Blueprint-backed widget
  - Required changes:
    1. Add a helper for setting whether the export button is enabled.
    2. Keep the existing busy spinner behavior intact.

- `AkhExportDialog` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: shell owner
  - Required changes:
    1. Remember each panel’s last emitted validity state.
    2. Disable the export button whenever the active panel is invalid or the folder/filename validation fails.
    3. Re-enable the export button only when the current panel and target path are both valid and the dialog is not busy.

### Tests

#### Update

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Required changes:
    1. Add coverage that the panel emits invalid when `Custom` is selected and the delimiter entry is empty.
    2. Add coverage that the error label becomes visible in that state.
    3. Add coverage that the panel emits valid again after the custom delimiter is filled in or the user switches back to a non-custom delimiter.

- Test file: `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Required changes:
    1. Add coverage that the panel emits a validity value when it initializes.
    2. Add coverage that the panel emits validity updates when its switches change.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Required changes:
    1. Add coverage that the export button is disabled while the active panel reports invalid.
    2. Add coverage that the export button becomes enabled again when the active panel reports valid and the path validation is also valid.

## Implementation Instructions

1. Add the CSV custom-delimiter error row to the panel Blueprint and keep it hidden until the panel is invalid.
2. Add validity notifications to the CSV and XLSX config panels.
3. Track the latest validity for each panel inside the export dialog shell.
4. Disable the export action whenever the active panel or the folder/filename validation is invalid.
5. Keep the existing warning/overwrite path unchanged.

## Acceptance Criteria

- [x] The CSV panel shows an inline error under the custom delimiter row when the delimiter is empty or invalid.
- [x] The CSV panel hides that inline error when it becomes valid again.
- [x] The CSV and XLSX panels emit a validity state immediately after initialization.
- [x] The export dialog disables `Export` when the active panel reports invalid.
- [x] The export dialog disables `Export` when folder or filename validation is failing.
- [x] The export dialog keeps `Export` enabled only when the active panel and target path are valid and the dialog is not busy.

## Out of Scope

- Do not change the export settings persistence model.
- Do not change overwrite confirmation behavior.
- Do not change reveal behavior.
- Do not change the busy spinner behavior except for keeping `Export` disabled while busy.
- Do not redesign the panel layouts beyond the CSV custom-delimiter error row.

# Verification

Run these checks after implementing this ticket:

1. Run the export dialog test slice:
   `cargo test export_dialog`
   - Expect the CSV panel validity tests and the export-dialog enablement tests to pass and the command to exit successfully.

2. Run the full project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
