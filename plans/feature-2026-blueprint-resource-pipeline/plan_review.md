# Plan review

Status: FAIL

Branch: feature/2026-blueprint-resource-pipeline
Base: main
Plan: plans/feature-2026-blueprint-resource-pipeline

## Commands run

- `cargo test` — All 667 tests passed
- `cargo build` — Build succeeded with 235 warnings (no errors)

## Files reviewed

- `src/ui/blueprint/error_dialog/mod.rs` — Error dialog widget implementation
- `src/ui/blueprint/rename_item_dialog/mod.rs` — Rename dialog widget implementation
- `src/ui/blueprint/discard_dialog/mod.rs` — Discard dialog widget implementation
- `src/app.rs` — Application integration
- `src/ui/about_window.rs` — About window changes
- `src/ui/manage_connections.rs` — Manage connections error dialog integration
- `src/ui/new_report_dialog.rs` — New report dialog changes
- `src/ui/report_editor/query_tab.rs` — Query tab changes

## Behavior checked

- Error dialog integration in `show_error_dialog` — Uses AkhErrorDialog
- Dirty report dialog integration in `show_dirty_report_dialog` — Uses AkhDiscardDialog
- Exit dirty reports dialog integration in `show_dirty_reports_exit_dialog` — Uses AkhDiscardDialog
- Query rename dialog integration in `show_rename_query_dialog` — Uses AkhRenameItemDialog
- Query error dialog integration in `show_query_error_dialog` — Uses AkhErrorDialog

## Blocking findings

### Missing report title in dirty report dialog

Location: `src/app.rs:5045`

Problem:
The `show_dirty_report_dialog` function now passes an empty string `""` as the message to `AkhDiscardDialog::new("")`, but the original implementation displayed a formatted message with the report title indicating whether the user wants to save before closing the report or exiting the application.

Evidence:
```rust
// Old implementation (lines 5083-5103):
let prompt = match &final_action {
    PostCloseAction::CloseReport(_) => {
        format!(
            "The report \"{report_title}\" has unsaved changes. Do you want to save the report before closing it?"
        )
    }
    PostCloseAction::ExitApplication => {
        format!(
            "The report \"{report_title}\" has unsaved changes. Do you want to save the report before closing the application?"
        )
    }
};
let message = gtk::Label::new(Some(&prompt));
```

The new implementation:
```rust
AkhDiscardDialog::new("")
    .with_title("Unsaved Changes")
    ...
```

The `AkhDiscardDialogContent` has a `message_label` field that should contain this information, but it's being set to an empty string.

Risk:
Users will see a dialog with no meaningful message explaining what unsaved changes they have or what will happen if they continue. This is a critical usability and correctness issue.

Required remediation:
Pass the formatted message string to `AkhDiscardDialog::new()` instead of an empty string. The message should include the report title and the appropriate prompt based on `final_action`.

### Incomplete escape handler in AkhDiscardDialogContent

Location: `src/ui/blueprint/discard_dialog/mod.rs:72-88`

Problem:
The `AkhDiscardDialogContent::new()` function installs a key controller to handle the Escape key, but this controller is added to the content widget itself, not the dialog window. The dialog window may not receive key events when it has the modal transient parent relationship.

Evidence:
```rust
impl AkhDiscardDialogContent {
    pub(crate) fn new() -> Self {
        let obj: AkhDiscardDialogContent = glib::Object::new();
        // Add key controller to handle Escape key
        let cancel_button = obj.cancel_button().clone();
        let key_controller = gtk::EventControllerKey::new();
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                cancel_button.emit_clicked();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        obj.add_controller(key_controller);
        obj
    }
}
```

The escape handler is attached to the content widget, but for modal dialogs, the window typically receives key events first. The escape controller in `AkhErrorDialog` is attached to the window (lines 321-334).

Risk:
The Escape key may not close the discard dialog as expected, leading to inconsistent behavior compared to other dialogs in the application.

Required remediation:
Move the escape key controller to the dialog window level in `AkhDiscardDialog`, similar to how `AkhErrorDialog` handles it. Alternatively, ensure the content widget properly receives key events in modal contexts.

## Non-blocking findings

### Dead code warnings in implementation

Location: Multiple files

Note:
The build produces 235 warnings about unused code. While not blocking, this indicates areas that could be cleaned up:

- Unused methods in dialog implementations (e.g., `subtitle_text`, `is_subtitle_visible` in `AkhErrorDialogContent`)
- Unused fields in state structures
- Unused functions in various modules

These warnings don't affect functionality but should be addressed in a follow-up cleanup.

### Inconsistent error handling in query rename dialog

Location: `src/ui/report_editor/query_tab.rs:643-658`

Note:
The new `show_rename_query_dialog` function validates that the new name is not blank in the callback, but the original implementation had inline validation in the entry's `connect_changed` handler that showed an error label. The Blueprint dialog's `update_rename_button_sensitivity` already handles this by disabling the rename button when text matches the original, but it doesn't show an error message for blank names.

The callback now validates:
```rust
if !new_name.trim().is_empty() {
    on_accept(new_name);
}
```

This is functionally correct but may be less user-friendly than showing an explicit error message when the entry is blank.

## Remaining review areas

- [x] Run unit tests (`cargo test`)
- [x] Run build (`cargo build`)
- [x] Review error dialog implementation
- [x] Review rename dialog implementation
- [x] Review discard dialog implementation
- [x] Review integration in app.rs and other files
- [x] Verify plan completeness
