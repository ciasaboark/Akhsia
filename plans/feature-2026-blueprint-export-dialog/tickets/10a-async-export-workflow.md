# Ticket 10a: Export asynchronously

## Goal

Move the actual export write off the GTK main thread so the export dialog can stay responsive and keep its spinner visible while large files are written.

## Scope

- Add an async export wrapper that runs the existing synchronous export core on a background thread.
- Keep the synchronous export helper available so existing unit tests can continue to use it directly.
- Add a short startup delay in the async wrapper before the worker begins the export work so spinner behavior is easy to verify in manual testing.
- Keep existing success/failure handling intact:
  - success closes the export dialog
  - failure keeps the dialog open and shows the error dialog
- Preserve the current export result channel flow back to the dialog.

## Checklist

- [x] Add an async export helper that spawns a worker thread and returns the result back to the GTK main loop.
- [x] Keep the synchronous export helper in place for existing tests and direct callers.
- [x] Add a short delay in the async wrapper before the worker starts writing the file.
- [x] Update the app export input handling to use the async helper.
- [x] Keep export error handling and overwrite behavior unchanged.
- [x] Add or update tests covering the async export handoff and the preserved synchronous core.

## Verification

- `cargo test export_dialog`
- `cargo test export_active_report`
- `cargo build`
