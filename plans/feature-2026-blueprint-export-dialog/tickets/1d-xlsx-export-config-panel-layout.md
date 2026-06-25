# Ticket: Update the XLSX export panel Blueprint layout

Depends on: `tickets/1b-xlsx-export-config-panel.md`

## Summary

Replace the empty XLSX export config panel with the detailed Blueprint layout shown in the latest mockup. This ticket gives the XLSX panel its actual controls and layout; it does not change the broader export shell or the CSV panel behavior.

The updated XLSX panel must expose switches for autofit, formatting, and data types, with the exact helper text shown in the provided Blueprint. Add stable widget IDs so the panel code can read and write each switch state.

## Current Behavior

The XLSX export config panel is currently empty or informational only. It does not yet expose the controls needed to configure XLSX-specific export behavior.

## Desired Behavior

Update `AkhXlsxExportConfigPanel` so its Blueprint template matches the supplied layout and the widget code binds the new controls.

The updated panel must:

- use the supplied compact vertical layout
- expose an `Auto-Fit Columns` switch
- expose an `Apply Basic Formatting` switch
- expose an `Include Data Types` switch
- set the three switches to enabled by default
- show the explanatory helper labels under the first two switches and the data-types switch
- use stable IDs so the code can read and write each switch state
- keep the panel self-contained so the export shell can continue to swap it in and out without knowing the internal control names

## Blueprint Layout

Use this exact Blueprint layout as the starting point for the panel template:

```blueprint
using Gtk 4.0;

template $AkhExcelExportConfigPanelContent: Box {
  orientation: vertical;
  spacing: 10;
  margin-top: 6;
  margin-bottom: 6;
  margin-start: 6;
  margin-end: 6;
  width-request: 400;
  // 2. Auto-fit Widths Switch
  Box {
    orientation: horizontal;
    spacing: 16;

    Label {
      label: _("Auto-Fit Columns");

      styles [
        "title-4",
      ]
    }

    Box {
      hexpand: true;
    }

    Switch autofit_switch {
      active: true; // Recommended default
    }
  }

  // Sub-label for Auto-fit
  Box {
    orientation: horizontal;

    margin-bottom: 16 Label {
      label: _("Automatically adjust column sizes to fit the longest text string");

      styles [
        "title-5",
      ]
    }
  }

  // 3. Auto-fit Widths Switch
  Box {
    orientation: horizontal;
    spacing: 16;

    Label {
      label: _("Apply Basic Formatting");

      styles [
        "title-4",
      ]
    }

    Box {
      hexpand: true;
    }

    Switch formatting_switch {
      active: true; // Recommended default
    }
  }

  // Sub-label for formatting
  Box {
    orientation: horizontal;
    margin-bottom: 16;

    Label {
      label: _("Apply number formats and cell styles where appropriate");

      styles [
        "title-5",
      ]
    }
  }

  
  Box {
    orientation: horizontal;
    spacing: 16;

    Label {
      label: _("Include Data Types");

      styles [
        "title-4",
      ]
    }

    Box {
      hexpand: true;
    }

    Switch data_types_switch {
      active: true; // Recommended default
    }
  }

  // Sub-label for data types
  Box {
    orientation: horizontal;

    margin-bottom: 16 Label {
      label: _("Preserve data types where possible");

      styles [
        "title-5",
      ]
    }
  }
}
```

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/xlsx_export_config_panel/xlsx_export_config_panel.blp`
  1. Replace the empty informational layout with the supplied switch-based layout.
  2. Add stable IDs for `autofit_switch`, `formatting_switch`, and `data_types_switch`.
  3. Keep the helper labels visible beneath the related switches.

- `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  1. Bind the new Blueprint template children for the XLSX switches.
  2. Add getters and setters for the switch states so the shell and tests can inspect them.
  3. Keep the existing `suffix-changed` signal contract from ticket `1b` intact.

### Types, Classes, and Functions

#### Update

- `AkhXlsxExportConfigPanelContent` in `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Kind: class
  - Current signature: created in ticket `1b`
  - New signature: unchanged
  - Required changes:
    1. Bind the new switch children from the Blueprint template.
    2. Keep the helper text rows visible in the layout.
    3. Preserve the panel’s ability to emit `suffix-changed` on load.
  - Behavior to preserve:
    - The widget still owns the XLSX export panel Blueprint template.

- `AkhXlsxExportConfigPanel` in `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Kind: class
  - Current signature: created in ticket `1b`
  - New signature: unchanged
  - Required changes:
    1. Read and write the new switch states.
    2. Keep the panel’s explanatory content compact.
    3. Keep the `suffix-changed` signal behavior unchanged.
  - Behavior to preserve:
    - The panel still emits `.xlsx` as its suffix on load.

### Tests

#### Update

- Test file: `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Existing test name: `xlsx_export_config_panel_builds_with_expected_explanatory_text`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the test to account for the new controls and helper labels.
    2. Keep the explanatory text expectation intact.
    3. Verify the default switch states are enabled.
  - Expect:
    - The explanatory text still describes XLSX as the spreadsheet-oriented export format.
    - The autofit, formatting, and data-types switches default to enabled.
  - Existing behavior to preserve:
    - The panel remains informational and compact.

- Test file: `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Existing test name: `xlsx_export_config_panel_does_not_expose_editable_controls`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the test to inspect the new switch controls instead of expecting an empty panel.
    2. Verify the panel now exposes the three switches required by the layout.
    3. Keep the panel self-contained.
  - Expect:
    - The panel exposes the new XLSX configuration switches.
  - Existing behavior to preserve:
    - The panel still works as a small standalone config widget.

- Test file: `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Existing test name: `xlsx_export_config_panel_emits_suffix_changed_on_load`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Keep the load-time suffix emission check unchanged.
    2. Ensure the new layout does not suppress the suffix emission.
    3. Keep the `.xlsx` payload unchanged.
  - Expect:
    - The widget still emits `.xlsx` on load.
  - Existing behavior to preserve:
    - The panel remains informational only with respect to suffix signaling.

## Implementation Instructions

1. Replace the empty XLSX panel template with the supplied switch-based layout.
2. Add stable IDs for each switch so the widget code can control them and the tests can inspect them.
3. Keep the `suffix-changed` signal behavior from ticket `1b` unchanged.
4. Do not add any PDF support or export-shell changes in this ticket.
5. Do not change the CSV panel in this ticket.

## Acceptance Criteria

- [ ] The XLSX export panel Blueprint matches the supplied switch-based layout.
- [ ] The autofit, formatting, and data-types switches default to enabled.
- [ ] The panel still emits `.xlsx` on load.
- [ ] The existing XLSX panel tests pass after the layout change.

## Out of Scope

- Do not build the export dialog shell yet.
- Do not change the CSV panel.
- Do not change the export pipeline.
- Do not add PDF support.
- Do not add additional XLSX options beyond the supplied layout.

# Verification

Run these checks after implementing this ticket:

1. Run the focused XLSX panel tests:
   `cargo test xlsx_export_config_panel`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
