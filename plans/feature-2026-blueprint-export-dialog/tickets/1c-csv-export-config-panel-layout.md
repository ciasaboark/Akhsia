# Ticket: Update the CSV export panel Blueprint layout

Depends on: `tickets/1a-csv-export-config-panel.md`

## Summary

Replace the CSV export config panel Blueprint with the updated dropdown-and-switch layout shown in the latest mockup. This ticket changes the Blueprint template structure and the widget plumbing needed to support it; it does not change the suffix contract introduced in ticket `1a`.

The updated layout must expose the delimiter selector, the hidden custom delimiter row, the headers switch, the quote-style dropdown, the encoding dropdown, and the include-BOM switch. The widget should still emit the same `suffix-changed` signal behavior from ticket `1a`, but the shell should now receive that signal from the new dropdown-based UI instead of the earlier control set.

## Current Behavior

The CSV export config panel Blueprint is still based on the earlier control layout. It does not yet match the updated mockup with a dropdown delimiter selector, a hidden custom delimiter row, switch controls, or the extra formatting rows.

## Desired Behavior

Update `AkhCsvExportConfigPanel` so its Blueprint template matches the updated layout and its widget code uses the new control IDs and visibility rules.

The updated panel must:

- keep the panel width near the mockup width request
- use a delimiter `DropDown` with the items `Comma`, `Tab`, `Pipe`, and `Custom`
- show the custom delimiter row only when `Custom` is selected
- keep the custom delimiter entry limited to a single character
- use a `Switch` for the headers control
- keep a short helper label under the headers row
- use a quote-style `DropDown`
- use an encoding `DropDown`
- use an include-BOM `Switch`
- emit the `suffix-changed` signal immediately after load
- emit the `suffix-changed` signal again whenever the delimiter selection changes
- keep the suffix mapping from ticket `1a`
- keep the custom delimiter suffix as `.csv`

The quote-style, encoding, and BOM controls are layout requirements for this ticket, but they do not need to alter the CSV export behavior yet unless the widget already needs them to preserve the existing controls contract.

## Blueprint Layout

Use this exact Blueprint layout as the starting point for the panel template:

```blueprint
using Gtk 4.0;
// / Blueprint template for the CSV export configuration panel.
// /
// / Mirrors the existing imperative CSV controls: delimiter selection,
// / headers toggle, and quote-style selector.
template $AkhCsvExportConfigPanelContent: Box {
  orientation: vertical;
  spacing: 10;
  margin-top: 6;
  margin-bottom: 6;
  margin-start: 6;
  margin-end: 6;
  width-request: 400;

  Box {
    orientation: horizontal;
    spacing: 16;

    Label {
      label: _("Delimeter");

      styles [
        "title-4",
      ]
    }

    Box {
      hexpand: true;
    }

    DropDown {
      hexpand: true;
      model: Gtk.StringList {
                   strings [
                    "Comma", "Tab", "Pipe", "Custom"
                   ]
                 };
    }
  }
  
  

  Box custom_delimeter {
    orientation: horizontal;
    spacing: 16;
    margin-bottom: 16;
    visible: false;

    Label {
      label: _("Custom Delimeter");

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
      label: _("Quite Style");

      styles [
        "title-4",
      ]
    }

    Box {
      hexpand: true;
    }

    DropDown {
      hexpand: true;
      model: Gtk.StringList {
                   strings [
                    "When Required", "Always", "Non-Numic", "Never"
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

    DropDown {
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

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/csv_export_config_panel/csv_export_config_panel.blp`
  1. Replace the old delimiter/headers/quote-style layout with the updated dropdown-and-switch layout.
  2. Add IDs for the delimiter dropdown, custom delimiter row, custom delimiter entry, headers switch, quote-style dropdown, encoding dropdown, and BOM switch.
  3. Keep the custom delimiter row hidden by default and show it only when the `Custom` option is selected.

- `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  1. Update the template child bindings to match the new Blueprint IDs.
  2. Replace the earlier radio/combobox plumbing with dropdown and switch handling.
  3. Keep the `suffix-changed` signal contract from ticket `1a` intact.

### Types, Classes, and Functions

#### Update

- `AkhCsvExportConfigPanelContent` in `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Kind: class
  - Current signature: created in ticket `1a`
  - New signature: unchanged
  - Required changes:
    1. Bind the new Blueprint template children for the dropdown and switch layout.
    2. Track whether the custom delimiter row is visible.
    3. Keep the delimiter-selection signal wiring aligned with the new dropdown.
  - Behavior to preserve:
    - The widget still owns the CSV export panel Blueprint template.

- `AkhCsvExportConfigPanel` in `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Kind: class
  - Current signature: created in ticket `1a`
  - New signature: unchanged
  - Required changes:
    1. Read the delimiter choice from the new `DropDown`.
    2. Show or hide the custom delimiter box when the delimiter choice changes.
    3. Keep the existing suffix signaling and CSV option round-tripping behavior intact.
  - Behavior to preserve:
    - The panel still reports `.csv`, `.tsv`, `.psv`, or `.csv` for custom delimiters.

### Tests

#### Update

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Existing test name: `csv_export_config_panel_defaults_to_comma_headers_and_necessary_quote_style`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the test setup to use the new dropdown and switch widgets.
    2. Keep the expected default CSV options unchanged.
    3. Keep the suffix default behavior unchanged.
  - Expect:
    - Comma remains the default delimiter.
    - Headers remain enabled by default.
    - The quote-style default remains unchanged.
  - Existing behavior to preserve:
    - The CSV defaults still round-trip through `CsvExportOptions`.

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Existing test name: `csv_export_config_panel_returns_tsv_and_psv_suffixes_for_tab_and_pipe_delimiters`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the test setup to select values through the new delimiter dropdown.
    2. Keep the `.tsv` and `.psv` suffix expectations unchanged.
    3. Keep the `suffix-changed` behavior unchanged.
  - Expect:
    - Tab reports `.tsv`.
    - Pipe reports `.psv`.
  - Existing behavior to preserve:
    - The default suffix for comma-delimited output remains `.csv`.

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Existing test name: `csv_export_config_panel_returns_csv_suffix_for_comma_and_custom_delimiters`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the test setup to use the new dropdown and custom delimiter row.
    2. Keep the `.csv` suffix expectation for comma and custom delimiters unchanged.
    3. Keep the custom delimiter validation behavior unchanged.
  - Expect:
    - Comma reports `.csv`.
    - Custom delimiters still report `.csv`.
  - Existing behavior to preserve:
    - The panel still validates custom single-byte delimiters before returning options.

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Existing test name: `csv_export_config_panel_emits_suffix_changed_on_load_and_delimiter_changes`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the test setup to observe the signal from the new dropdown-based widget.
    2. Keep the `.csv`, `.tsv`, and `.psv` emissions unchanged.
    3. Keep the load-time emission unchanged.
  - Expect:
    - The widget still emits `.csv` on load.
    - The widget still emits `.tsv` after tab is selected.
    - The widget still emits `.psv` after pipe is selected.
  - Existing behavior to preserve:
    - The suffix signal still reports `.csv` for comma and custom delimiters.

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Existing test name: `csv_export_config_panel_rejects_empty_custom_delimiters`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the test setup to use the hidden custom delimiter row.
    2. Keep the empty-delimiter validation unchanged.
    3. Keep the custom-delimiter success path unchanged.
  - Expect:
    - Empty custom delimiters still return a validation error.
  - Existing behavior to preserve:
    - Valid single-byte custom delimiters still round-trip successfully.

## Implementation Instructions

1. Replace the old CSV panel template with the new dropdown/switch layout.
2. Add stable template child IDs for every control the widget needs to access.
3. Show and hide the custom delimiter row based on the selected delimiter dropdown item.
4. Keep the suffix signal contract from ticket `1a` unchanged.
5. Do not add new export behavior for encoding or BOM in this ticket unless the existing code needs a minimal pass-through to keep the panel coherent.

## Acceptance Criteria

- [ ] The CSV export panel Blueprint matches the updated dropdown-and-switch layout.
- [ ] The custom delimiter row is hidden by default and appears only for the `Custom` delimiter choice.
- [ ] The panel still emits the same `.csv` / `.tsv` / `.psv` suffix signals as before.
- [ ] The existing CSV option tests still pass after the layout change.

## Out of Scope

- Do not build the XLSX panel yet.
- Do not build the export dialog shell yet.
- Do not change the export pipeline.
- Do not add PDF support.
- Do not wire encoding or BOM into the export pipeline unless needed only to preserve the widget contract.

# Verification

Run these checks after implementing this ticket:

1. Run the focused CSV panel tests:
   `cargo test csv_export_config_panel`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
