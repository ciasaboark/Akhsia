# Akhsia Report File Format

## Overview

Akhsia report files use the `.akh` extension.

Modern `.akh` files are stored as a binary wrapper that contains the JSON
report payload. The wrapper format is documented in
[akh-wrapper-file-format.md](akh-wrapper-file-format.md).

The logical report payload is still JSON and remains versioned. Newer releases
of Akhsia may add fields or change internal structure, but they must continue
to support importing older report payloads through explicit version-specific
import functions.

Legacy unwrapped JSON `.akh` files are still accepted on import for
compatibility.

## Goals

- Keep report payloads self-contained and easy to inspect.
- Store enough metadata to reopen and understand a report later.
- Avoid leaking credentials or environment-specific connection details.
- Support forward development through explicit format version upgrades.
- Always save using the newest known file format version.

## Core Rules

- Every `.akh` file must contain a `format_version`.
- The save path must always write the newest supported format version.
- Older versions must be imported through dedicated version-specific import
  functions such as `import_report_v1()`.
- Each importer is responsible for producing the newest in-memory report model.
- Importers may apply one or more upgrade steps internally.
- An import function may fail only if the older file cannot be converted safely.
- The application must keep an explicit list of supported import versions and
  fail early if a file references an unsupported `format_version`.

## File Structure

Version 1 report files use the following top-level structure:

```json
{
  "format_version": 1,
  "created_with": {
    "app_name": "Akhsia",
    "app_version": "0.1.0"
  },
  "report": {
    "title": "Sales by Region",
    "description": null,
    "sql_variant": "snowflake",
    "query_text": "select region, sum(amount) from sales group by region"
  },
  "last_run": {
    "connection_target": {
      "provider": "snowflake",
      "logical_name": "Production Reporting",
      "database": "ANALYTICS"
    },
    "ran_at_utc": "2026-05-12T20:12:00Z",
    "row_count": 2451,
    "duration_ms": 1834
  },
  "preview": {
    "image_format": "jpeg",
    "image_base64": "/9j/4AAQSkZJRgABAQAAAQABAAD...",
    "captured_at_utc": "2026-05-12T20:12:04Z",
    "width": 640,
    "height": 360
  }
}
```

## Field Definitions

### `format_version`

- Type: integer
- Required: yes
- Purpose: identifies the on-disk `.akh` structure version

### `created_with`

- Type: object
- Required: yes
- Purpose: records which Akhsia release created or last rewrote the file

#### `created_with.app_name`

- Type: string
- Required: yes
- Expected value for v1: `Akhsia`

#### `created_with.app_version`

- Type: string
- Required: yes
- Purpose: records the application version that wrote the file

### `report`

- Type: object
- Required: yes
- Purpose: stores the logical report definition

#### `report.title`

- Type: string or `null`
- Required: no for v1 import, but recommended for newly written files
- Purpose: human-readable report title

#### `report.description`

- Type: string or `null`
- Required: no
- Purpose: optional user-facing report description

#### `report.sql_variant`

- Type: string
- Required: yes
- Allowed v1 values:
  - `snowflake`
  - `postgresql`
  - `mysql`
  - `sqlite`

#### `report.query_text`

- Type: string
- Required: yes
- Purpose: stores the SQL text for the report

### `last_run`

- Type: object or `null`
- Required: no
- Purpose: stores non-sensitive metadata about the most recent execution

If present, `last_run` may contain:

#### `last_run.connection_target`

- Type: object or `null`
- Required: no
- Purpose: stores descriptive, non-secret connection metadata

Allowed v1 fields:

##### `last_run.connection_target.provider`

- Type: string
- Required: no
- Expected example: `snowflake`

##### `last_run.connection_target.logical_name`

- Type: string or `null`
- Required: no
- Purpose: optional user-facing connection label

##### `last_run.connection_target.database`

- Type: string or `null`
- Required: no
- Purpose: optional database name if considered acceptable to persist

Explicitly forbidden in v1:

- usernames
- passwords
- tokens
- DSNs
- raw connection strings
- account identifiers
- schema names
- warehouse names

#### `last_run.ran_at_utc`

- Type: string or `null`
- Required: no
- Format: ISO-8601 UTC timestamp

#### `last_run.row_count`

- Type: integer or `null`
- Required: no

#### `last_run.duration_ms`

- Type: integer or `null`
- Required: no

### `preview`

- Type: object or `null`
- Required: no
- Purpose: stores a low-quality embedded screenshot preview of the report output

If present, `preview` may contain:

#### `preview.image_format`

- Type: string
- Required: yes when a preview is stored
- Allowed v1 values:
  - `jpeg`
  - `png`

`jpeg` is the recommended default for v1 because the preview is expected to be
lower quality and smaller on disk.

#### `preview.image_base64`

- Type: string
- Required: yes when a preview is stored
- Purpose: base64-encoded image payload

#### `preview.captured_at_utc`

- Type: string or `null`
- Required: no
- Format: ISO-8601 UTC timestamp

#### `preview.width`

- Type: integer
- Required: yes when a preview is stored

#### `preview.height`

- Type: integer
- Required: yes when a preview is stored

## Save Rules

- The save path must always write the newest supported format version.
- The save path must normalize the in-memory report model into that newest
  version before serialization.
- The save path must never write older format versions for compatibility.

Example:

- If the newest known format is v20, saving any report writes `format_version: 20`.

## Import Rules

Import is version-specific.

The application must dispatch based on `format_version` and call a dedicated
import function for that version.

Example function names:

```rust
fn import_report_v1(raw_json: &str) -> Result<ReportDefinition, ImportError>;
fn import_report_v2(raw_json: &str) -> Result<ReportDefinition, ImportError>;
fn import_report_v3(raw_json: &str) -> Result<ReportDefinition, ImportError>;
```

Each function must return the newest in-memory report model, not the original
older model.

Example:

- if the newest in-memory/report-save model is v20
- `import_report_v1()` must either:
  - read the v1 file and upgrade it to the v20 model, or
  - fail with a conversion error if safe upgrade is impossible

The failure path should only be used when conversion cannot be completed
correctly.

## Supported Import Version Registry

The application must maintain an explicit list of supported import versions.

Example:

```rust
const SUPPORTED_IMPORT_VERSIONS: &[u32] = &[1, 2, 3, 4];
```

Import flow:

1. Read the raw JSON.
2. Parse only enough to discover `format_version`.
3. Check whether `format_version` exists in `SUPPORTED_IMPORT_VERSIONS`.
4. Fail early with a clear error if it is unsupported.
5. Dispatch to the matching `import_report_vN()` function.

This allows the application to reject unsupported file versions before doing
partial or ambiguous work.

## Upgrade Strategy

There are two acceptable upgrade patterns:

1. Direct-to-latest importer
   - `import_report_v1()` loads v1 and directly constructs the newest model.

2. Stepwise upgrader
   - `import_report_v1()` loads v1
   - upgrades to v2
   - then v3
   - and so on until the newest model is reached

Either approach is acceptable as long as:

- the importer boundary is still version-specific
- the final returned value is the newest model
- conversion errors are explicit

## Validation Expectations

When loading a file, the importer should validate:

- required fields are present
- field types match the version contract
- enum-like values are known
- forbidden connection fields are absent
- preview metadata is internally consistent if a preview exists

Importers should reject files that are structurally invalid for their declared
version.

## V5 Report Layout Data

Version 5 stores `report.layout` as a tagged object. Table reports use
`{ "kind": "table", ... }`; page reports use `{ "kind": "page", ... }`.

### Page layout defaults

Newly saved page reports use deterministic page layout defaults until the page
editor stores full object edits in the in-memory report model:

- default paper size is US Letter
- default orientation is portrait
- default margins are `0.25in` on every side
- default page definition dimensions are `612 x 792` PDF points
- default generated page layout contains one title frame, one generated date
  frame, one divider line, and one query table

### Page object references

Page objects can reference other report data by stable IDs or names:

- image frame objects reference `assets.images` by `asset_id`
- query table objects reference `queries` by `query_name`
- object IDs must be unique within a page layout

### Page object geometry

Page objects store their geometry in a `frame` object:

- `origin` identifies which frame point `x` and `y` describe
- `x` and `y` store the selected origin point coordinate
- `width` and `height` store the object size

Supported frame origins are:

- `top_left`
- `top_center`
- `top_right`
- `center_left`
- `center`
- `center_right`
- `bottom_left`
- `bottom_center`
- `bottom_right`

All frame lengths are stored as `{ "value": number, "unit": string }`.
Supported length units are:

- `in` for inches
- `mm` for millimeters
- `pt` for typographic points

Fresh v5 saves write `frame`. Imports may still accept the earlier draft
`bounds` object as a compatibility fallback and convert it to a `top_left`
frame.

### Page widgets (format 8)

A page object is saved as the fields every widget has and a `config` object that the widget owns:

```json
{
  "id": "widget-4",
  "page_id": "page-1",
  "frame": { "origin": "top_left", "x": {...}, "y": {...}, "width": {...}, "height": {...} },
  "z_index": 3,
  "type": "watermark",
  "config": { "version": 1, "preset": "confidential", "repeat": true }
}
```

- The host reads and writes only `id`, `page_id`, `frame`, `z_index`, `visible`, `locked`, `type`
  and `config`. Any other key on the object is ignored when reading and never written back.
- `type` names the widget: `text_frame`, `current_date`, `image_frame`, `line`, `query_table`,
  `watermark`.
- `config` is handed to the widget as raw JSON. It may carry a `version`; a missing one means 1.
  Each widget decides when its own format changes in a way that needs a new version. Adding an
  optional setting with a default does not.

Reading a widget's config:

- At a version this build knows, older configs go through the widget's one-step upgraders, which
  record notes for changes the user would see. The rest of the application only sees the newest
  model.
- At a newer version, the config is read leniently: unknown settings are dropped, missing ones get
  defaults and invalid ones are replaced with defaults. The widget is flagged, and saving the report
  asks the user first, because saving writes the widget at the version this build understands.
- A widget of a type this build does not know is kept as raw JSON, is not drawn, and is written
  back unchanged. Embedded files are not cleaned up while one exists.
- A widget with no `type` is kept the same way, so one damaged widget cannot stop a page set from
  loading.

Format 7 saved a widget's settings among the fields every widget has, with `kind` as the type name.
Reading a format 7 widget uses `kind` as its type and starts it from its default settings, with a
note that the settings were reset; the old settings are not read and not written back. The file
format version still decides whether a file can be read at all: a file with a `format_version`
above what the build supports is refused.

## Recommended Rust Model Layout

Suggested separation:

- `StoredReportV1`
  - exact serde model for v1 JSON
- `StoredReportV2`
  - exact serde model for v2 JSON
- `ReportDefinition`
  - newest canonical in-memory report model

Suggested functions:

```rust
fn import_report(raw_json: &str) -> Result<ReportDefinition, ImportError>;
fn import_report_v1(raw_json: &str) -> Result<ReportDefinition, ImportError>;
fn import_report_v2(raw_json: &str) -> Result<ReportDefinition, ImportError>;

fn save_report(report: &ReportDefinition) -> Result<String, SaveError>;
```

## Future Extension Areas

Likely future sections include:

- prompts
- formatting
- layout
- linked reports
- multi-query report definitions
- print/page setup
- export preferences

Newer format versions may add these sections while continuing to import older
files through the version-specific upgrade path.
