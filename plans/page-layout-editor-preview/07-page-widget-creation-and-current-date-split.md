# 07 Page Widget Creation and Current Date Split

Expected end state: `cargo build` should pass. The new tests in this file
should pass.

This ticket gives the page-set editor a way to add new page widgets and splits
the current date widget out of the text-frame widget family. The report title
remains a normal text frame preset whose initial text is the query name.

## Files To Modify

- `src/state/report_layout.rs`
- `src/state/default_page_report.rs`
- `src/ui/workspace/page/mod.rs`
- `src/ui/workspace/page/editor.rs`
- `src/ui/workspace/page/preview_renderer.rs`
- `src/ui/workspace/page/render_plan.rs`
- `src/ui/workspace/page/widget_tree.rs`
- `src/export/pdf.rs`
- `docs/page-layout-editor-preview.md` only if a short behavior note is needed
  after the code changes land

## Exact Changes

- [x] Add a new serializable current-date page object type in
  `src/state/report_layout.rs`.
  - Use a dedicated struct for the object payload instead of encoding current
    date as a text-frame preset.
  - Add a `PageObjectKindV1::CurrentDate(...)` variant.
  - Give the new object its own default style and format fields so it can be
    edited independently from text frames.
- [x] Update the page-object validation code so current-date objects are
  accepted, validated, and rejected for the same basic frame errors as the
  other page widgets.
- [x] Update the page render plan, preview renderer, and page editor renderer
  so current-date objects render the same visible date text the app already
  knows how to produce, but through the new object type.
- [x] Update the PDF export renderer so current-date objects also appear in
  exported documents.
- [x] Update `build_default_page_layout_for_query(...)` so the report title is
  created as a normal `TextFrameObjectV1::literal(query_name)` object instead
  of a generated-date or report-title preset.
  - Keep the existing heading-style formatting for the title frame.
  - The title frame must remain editable like any other text frame.
- [x] Remove any widget-label logic that treats report title as a special page
  widget type.
  - Report title should remain a preset for the default layout only.
  - The widget tree should label it as a normal text frame.
- [x] Add a `+` button to the page-set editor component tree header in
  `widget_tree.rs`.
  - The button opens a popup for inserting a new page widget.
  - The popup lives with the tree header, not the right inspector.
- [x] Make the popup list exactly these page widget choices:
  - `Text`
  - `Current Date`
  - `Line`
  - `Image`
  - `Query Table`
- [x] When the user chooses `Text`, create a blank literal text frame with the
  existing default text style and default bounds used by the page editor.
- [x] When the user chooses `Current Date`, create the new current-date page
  object with the same default date format the app already uses for date
  display.
- [x] When the user chooses `Line`, `Image`, or `Query Table`, create the
  corresponding page object using the same default page assignment and object
  placement rules the editor already uses for newly inserted widgets.
- [x] Keep the popup logic local to the page-set editor flow.
  - It should return a newly created page object to the editor.
  - It should not mutate global app state directly.
- [x] Update the widget tree labels so the current-date object is shown as its
  own selectable row and text frames are shown as text frames, not as date
  widgets.
- [x] Do not add snapping, margin guides, or layout-grid controls in this
  ticket.

## Tests To Add

In `src/state/report_layout.rs`, `src/state/default_page_report.rs`, or
`src/ui/workspace/page/widget_tree.rs`, add `#[cfg(test)] mod tests` if needed.

Add test `current_date_page_object_serializes_with_distinct_kind_tag`:

- [x] Build one current-date page object.
- [x] Serialize it through the report layout model.
- [x] Assert the serialized kind tag is distinct from `TextFrame`.
- [x] Assert the current-date payload round-trips with its format and style
  intact.

Add test `default_page_layout_uses_plain_text_frame_for_report_title`:

- [x] Build the default page layout for one query.
- [x] Find the report title object in the returned layout.
- [x] Assert the title object is a `TextFrame` and not a generated-date object.
- [x] Assert the title text is the query name as literal text, not a special
  generated token.

Add test `widget_tree_add_popup_lists_known_page_widget_types`:

- [x] Build the page-set editor tree header.
- [x] Open the add-widget popup model.
- [x] Assert the popup lists exactly the five page widget types named above.
- [x] Assert `Report Title` does not appear as a separate popup choice.

Add test `widget_tree_add_popup_creates_current_date_widget_with_default_format`:

- [x] Choose `Current Date` from the add-widget popup.
- [x] Assert the created page object is the current-date page object kind.
- [x] Assert the object receives the app's default date format.
- [x] Assert the object can be inserted into the page layout without extra
  follow-up edits.

Add test `current_date_page_object_renders_through_pdf_export`:

- [x] Build a page layout with one current-date object.
- [x] Pass the derived render plan into the PDF export entry point.
- [x] Assert the exported page stream includes the rendered current-date text.
- [x] Assert the PDF export path does not require the current-date widget to be
  converted back into a text frame first.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
