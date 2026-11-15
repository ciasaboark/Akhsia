# `.akt` page set template format

A template is a single page set saved without anything that belongs to the report it came from.
It has the same wrapper as a report (see `akh-wrapper-file-format.md`) with **header flag bit 0 set**.
The flag is the authority: a reader must not open a template as a report, or a report as a template,
whatever the file is called.

## Payload

The payload is JSON, version 2 (`format_version`), with `"kind": "template"` as a second check.
Version 2 saves widgets as a `type` plus a versioned `config`, as reports do from format 8 (see
`report-file-format.md`); a version 1 template still loads, with its widgets reset to their defaults.

| Field | Meaning |
|---|---|
| `format_version` | Template payload version. A reader refuses a newer one. |
| `kind` | Always `"template"`. |
| `created_with` | The application name and version that wrote the file. |
| `template.title` | 1 to 100 characters. The title decides which file an export overwrites. |
| `template.description` | Up to 500 characters; line breaks are kept. |
| `template.author` | Present only when the author chose to include it. |
| `template.created_ms`, `template.updated_ms` | Milliseconds since the Unix epoch. |
| `page_layout` | A page layout holding exactly one page set and its widgets. |
| `attachments` | The embedded images that the page set's widgets use, and no others. |
| `thumbnail` | A WebP picture (`mime_type`, `width`, `height`, `data_base64`) drawn with placeholder content. |

## What a template never holds

- The report's title, description, author (unless included), queries, prompts, connection, schema,
  SQL dialect, safe mode, saved zoom, or last viewed page set.
- A page set bound to a query. A query table keeps its look (borders, row and header height,
  background) but has no query and no columns. A database name has no query.
- The name of an image's file on disk (`original_filename` is cleared), and embedded images that no
  remaining widget uses.

Literal text stays. Linked images are kept as the author chose when saving: a link relative to the
report's folder is made absolute, or removed.

## Checks on load

A template may come from somewhere else, so it is checked rather than trusted. A reader refuses a
template that:

- has no template flag, or the wrong `kind`, or a newer `format_version`;
- does not hold exactly one page set, or has a widget on another page set;
- binds the page set, a query table or a database name to a query, or gives a query table columns;
- uses an embedded image it does not hold, or holds an image no widget uses;
- has a title or description over its limit, too many widgets, or too much image data.

## Where templates are kept

The user's templates are in a `templates/` folder beside the application settings. Saving a template
always writes there. The file name is made from the title:

```
<slug>-<hash>.akt
```

- `slug` is the title in lower-case ASCII letters and digits, each run of other characters made into
  one underscore, cut at 40 characters, or `template` if nothing is left.
- `hash` is the first 8 hex digits of the BLAKE3 hash of `akt-title-v1`, a zero byte, and the
  normalised title. The normalisation (Unicode NFC, runs of white space made one space, trimmed,
  lower-cased) is frozen together with the `akt-title-v1` name: changing either needs a new name, and
  existing templates would then no longer be found by their title.

Saving with a title that is already there overwrites that template and keeps its creation time. The
write is atomic: a temporary file beside the target is renamed over it.
