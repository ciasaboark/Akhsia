# Ticket: Correct the export dialog shell layout

Depends on: `tickets/2a-akh-export-dialog-shell.md`

## Summary

Replace the current export dialog shell chrome with the reference Blueprint layout provided in this plan. The shell should look like the requested mockup: a plain content box inside the window, ToggleButtons across the top for format selection, a left info card, a right config placeholder, filename and folder rows beneath that, and the footer button row at the bottom.

This ticket is a layout correction for the reusable export shell only. It must preserve the existing shell behavior from ticket 2a while making the visual structure match the supplied Blueprint reference.

## Current Behavior

The current export shell still renders a `HeaderBar` inside the content area and uses the older selector and config-host structure. The result looks close to the target design, but it does not match the requested mockup closely enough for the export workflow.

## Desired Behavior

The export shell must use the exact layout structure supplied in the reference Blueprint below.

Required layout behavior:

- remove the extra in-content `HeaderBar`
- use a row of `ToggleButton` controls for the export format selector
- keep the CSV button selected by default
- use a left-side info card with the `card, recessed` styling shown in the reference
- use a `config_content` placeholder box on the right for the active config widget
- keep the filename and folder rows below the main body
- keep the footer button row at the bottom
- keep the shell behavior from ticket 2a intact:
  - CSV remains the default format
  - selecting XLSX still swaps the active config panel
  - the info card still updates with the active format
  - the shell still requests a resize after format changes

The dialog should still host the CSV and XLSX config widgets from milestone 1. The only change in this ticket is the shell layout and the container used to hold the active config panel.

## Blueprint Layout

Use this layout as the exact reference for the shell content:

```blueprint
using Gtk 4.0;
using Adw 1;

Box {
  orientation: vertical;
  spacing: 18;
  margin-top: 24;
  margin-bottom: 24;
  margin-start: 24;
  margin-end: 24;



  Label {
    label: _("Select a format and configure the PDF export.");
    wrap: true;
    xalign: 0.5;
    halign: center;
  }

  /* Format selector row */
  Box {
    orientation: horizontal;
    spacing: 0;
    halign: center;
    margin-start: 30;

    margin-end: 30;
    styles [
      "linked",
    ]

    ToggleButton {
      active: true;
      hexpand: true;

      child: Box {
        orientation: horizontal;
        spacing: 8;
        margin-top: 8;
        margin-bottom: 8;
        margin-start: 30;
        margin-end: 30;

        Image {
          icon-name: "document-pdf-symbolic";
          pixel-size: 34;
          halign: center;
          margin-end: 16;
        }

        Label {
          label: _("PDF");
          xalign: 0.5;
          halign: center;
        }
      }
    }

    ToggleButton {
      hexpand: true;

      child: Box {
        orientation: horizontal;
        spacing: 8;
        margin-top: 8;
        margin-bottom: 8;
        margin-start: 30;
        margin-end: 30;

        Image {
          icon-name: "document-pdf-symbolic";
          pixel-size: 34;
          halign: center;
          margin-end: 16
        }

        Label {
          label: _("CSV");
          xalign: 0.5;
          halign: center;
        }
      }
    }

    ToggleButton {
      hexpand: true;

      child: Box {
        orientation: horizontal;
        spacing: 8;
        margin-top: 8;
        margin-bottom: 8;
        margin-start: 30;
        margin-end: 30;

        Image {
          icon-name: "document-pdf-symbolic";
          pixel-size: 34;
          halign: center;
          margin-end: 16
        }

        Label {
          label: _("XLSX");
          xalign: 0.5;
          halign: center;
        }
      }
    }
  }

  /* Main body: format info card on the left, PDF settings on the right */
  Box main_body {
    orientation: horizontal;
    spacing: 18;
    hexpand: true;
    vexpand: false;

    Frame info_pane {
      width-request: 220;
      hexpand: false;
      halign: start;
      vexpand: false;


      styles [
        "card", "recessed"
      ]

      Box format_info_box {
        width-request: 220;
        hexpand: false;
        halign: start;
        orientation: vertical;
        spacing: 14;
        margin-top: 18;
        margin-bottom: 18;
        margin-start: 18;
        margin-end: 18;

        
        Label {
          label: _("About PDF Export");
          xalign: 0.5;
          halign: start;
          styles ["title-4"]
        }

        Image {
          icon-name: "document-pdf-symbolic";
          pixel-size: 96;
          margin-bottom: 16;
          margin-top: 16;
          halign: center;
        }

        

        Label {
          label: _("PDF is best for sharing or printing.  It preserves layout, formatting, and includes charts and images.");
          wrap: true;
          xalign: 0.5;
          halign: start;
          width-chars: 28;
          max-width-chars: 28;
        }
      }
    }

    Box config_content {
      orientation: vertical;
      spacing: 18;
      hexpand: true;
      vexpand: true;
      styles ["card"]
      

      }
  }

  Box {
    orientation: vertical;
    spacing: 12;
    margin-top: 18;
    margin-bottom: 18;
    margin-start: 18;
    margin-end: 18;

    Box {
      orientation: horizontal;
      hexpand: true;
      spacing: 16;

      margin-bottom: 16 Label {
        label: _("File name");
        halign: start;
        xalign: 0.0;

        styles [
          "title-4",
        ]
      }

      Entry {
        text: _("sales-report-2025-05-20.pdf");
        hexpand: true;
        placeholder-text: _("Enter a file name");
      }
    }

    Box {
      orientation: horizontal;
      hexpand: true;
      spacing: 16;

      Label {
        label: _("Save to");
        halign: start;
        xalign: 0.0;

        styles [
          "title-4",
        ]
      }

      Entry {
        text: _("Documents/Exports");
        hexpand: true;
        placeholder-text: _("Choose an export folder");
        
      }
    

      Button {
        label: _("Browse…");
      }
    }
  }

  Separator {}

  /* Dialog footer buttons */
  Box {
    orientation: horizontal;
    spacing: 12;
    halign: end;

    Button {
      label: _("Cancel");
    }

    Button {
      label: _("Export");

      styles [
        "suggested-action",
      ]
    }
  }
}
```

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/export_dialog.blp`
  1. Remove the in-content `HeaderBar`.
  2. Replace the current format selector and config-host structure with the supplied toggle-button row and `config_content` placeholder.
  3. Update the info card styling to match the reference layout.

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Replace the stack-based config host wiring with a direct child swap into `config_content`.
  2. Update the template child list to match the new layout IDs.
  3. Keep the existing format selection, suffix forwarding, and resize behavior intact.
  4. Update the shell tests so they assert the new toggle-button layout and config placeholder behavior.
  5. Preserve the existing coverage for default CSV selection and format swapping.

### Types, Classes, and Functions

#### Update

- `AkhExportDialogContent` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: class
  - Current signature: created in ticket 2a
  - New signature: unchanged
  - Required changes:
    1. Rename the template children to match the new layout.
    2. Stop referencing the removed in-content `HeaderBar`.
    3. Keep the info card and footer controls wired to the shell.
  - Behavior to preserve:
    - The content widget still backs the export shell window.

- `AkhExportDialog` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: class
  - Current signature: created in ticket 2a
  - New signature: unchanged
  - Required changes:
    1. Append the active config panel into the `config_content` placeholder instead of using the visible-child stack pattern.
    2. Swap the active config panel by removing the current child and appending the new one when the selected format changes.
    3. Keep the info pane updates, suffix handling, and resize requests unchanged.
  - Behavior to preserve:
    - The shell still owns the export window and the two reusable config panels.

### Tests

#### Update

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Existing test name: `akh_export_dialog_defaults_to_csv_format`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that the CSV toggle button is active by default.
    2. Assert that the config placeholder contains the CSV panel rather than checking a stack child.
  - Expect:
    - The shell still opens in CSV mode.
  - Existing behavior to preserve:
    - CSV remains the default format.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Existing test name: `akh_export_dialog_swaps_info_and_config_panels_when_format_changes`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Switch the active toggle button instead of checking stack visibility.
    2. Assert that the config placeholder now contains the XLSX panel.
  - Expect:
    - The info card and active config panel both follow the format change.
  - Existing behavior to preserve:
    - The shell still swaps the active format correctly.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Existing test name: `akh_export_dialog_requests_a_resize_after_format_swap`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Keep the resize assertion in place after the layout update.
  - Expect:
    - The format swap still triggers a resize request.
  - Existing behavior to preserve:
    - The shell still remains a single window.

## Implementation Instructions

1. Replace the in-content `HeaderBar` with the provided ToggleButton format selector.
2. Use a `config_content` placeholder box to host the active config panel.
3. Keep the info pane and footer rows in the same positions as the reference layout.
4. Preserve the shell behavior from ticket 2a while changing only the layout and config-host mechanics.
5. Do not add validation, browse behavior, or export execution in this ticket.

## Acceptance Criteria

- [ ] The export dialog no longer renders an in-content `HeaderBar`.
- [ ] The top format selector uses ToggleButtons.
- [ ] The config widget is hosted in a `config_content` placeholder.
- [ ] The shell still swaps the active config panel when the format changes.

## Out of Scope

- Do not add filename validation yet.
- Do not add browse-button behavior yet.
- Do not add overwrite confirmation yet.
- Do not add export execution or error handling yet.
- Do not add PDF support.

# Verification

Run these checks after implementing this ticket:

1. Run the focused export-dialog shell tests:
   `cargo test akh_export_dialog`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
