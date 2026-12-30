# Data formats and templates

Akhsia shows query values through one formatting path. Formatting changes how a value is
**shown**; the value itself is never changed, so sorting, selection and calculations keep using
the original data.

The same rules are used by Table Layout, Page Layout (editor, preview, print and PDF), copying
and exporting.

## Where formats come from

Every column is formatted from these layers, first valid one wins:

1. The column's own format (Page Layout tables only).
2. The application's default format for the type (**Preferences → Formats**).
3. The built-in default.

A layer whose template is not valid is skipped, and the editor shows a warning saying so. The
built-in defaults are always valid, so a value always has something to show. Because the
application defaults live on each machine, a report that uses *Default* shows with each machine's
own settings. That is intended.

If a single value does not fit its column's type (the text `abc` in a Number column), that value
is shown exactly as it came. The rest of the column is still formatted.

## Data types

| Type | Application default | Page Layout column |
|---|---|---|
| Number | As is | Data Type: Number |
| Date | System | Data Type: Date |
| Time | System | Data Type: Time |
| Date-Time | System | Data Type: Date-Time |
| Duration | As is | Data Type: Duration |
| Boolean | As is | Data Type: Boolean |
| String | As is | Data Type: String |

In Page Layout, a table column's **Data Type** is **Autodetect** unless set. Choosing a type shows
a **Format** list. Its first entry, **Default**, uses the application's format for that type.
Any other entry is a local override saved with the report.

### Autodetect

1. If the database reports a type for the column, that type is used.
2. Otherwise the type is inferred from the column's values (the first 200 non-null values). Every
   sampled value must agree, so a column is formatted one way throughout.

| Inferred as | When every sampled value is |
|---|---|
| Boolean | `true`, `false`, `t`, `f`, `yes`, `no`, `y`, `n` (any case). A column of `1` and `0` is a number. |
| Number | plain decimal text (`12`, `-3.50`). Text with a leading zero such as `00123` is **not** a number, so identifiers keep their form. Exponent text (`1e5`) is not inferred. |
| Date | `YYYY-MM-DD` |
| Date-Time | a date followed by a time, optionally with a zone |
| Time | `HH:mm[:ss[.fff]]`, optionally with a zone |
| Duration | clock or ISO text, where at least one value is 24 hours or more, negative, or written with days or ISO form. Otherwise clock text is a Time. |
| String | anything else, or no values |

A database type of text always means String, so text columns are never reinterpreted.

## Numbers

Modes: **As is**, **Number**, **Currency**, **Percentage**.

As is keeps the original text. The other modes format with a **template**.

### Number templates

A template is the shape of the number. The digits you give decide the output:

| Character | Meaning |
|---|---|
| `0` | A required digit. In the integer part, the number of `0`s is the minimum width (zero padded). In the fraction part, each `0` is an exact decimal place. |
| `#` | An optional digit. In the integer part it only marks where grouping goes. In the fraction part it is a decimal that is dropped when it would be a trailing zero. |
| `.` `,` space `'` | Separators, written exactly as you want them output. See below. |
| `\` | Makes the next character literal (`\#`, `\;`). |
| `;` | Separates the positive form from an optional negative form. |
| anything else | Literal text printed before or after the number (`$`, `%`, ` kg`). |

Larger values are never truncated: with `00.00`, `1231231234124.30` is shown in full and `3.01`
is shown as `03.01`.

**Which separator is the decimal?** The one you write is the one used, decided like this:

* If the template has both `.` and `,`, the one that comes **last** is the decimal separator and
  the other is the grouping separator. `#,##0.00` gives `1,234.50`; `#.##0,00` gives `1.234,50`.
* A single `.` is the decimal separator (several `.` are grouping separators).
* A single `,` is a grouping separator when exactly three digit placeholders follow it
  (`#,##0`), otherwise it is the decimal separator (`0,00`). Several `,` are grouping separators.
* A space, no-break space or apostrophe between placeholders is always a grouping separator
  (`# ##0,00`, `#'##0.00`).

The group size is the number of placeholders after the last grouping separator.

**Negative numbers.** Without a second section, a minus sign goes in front of the whole result
(`-$12.00`). With one, the second section formats the absolute value and is used as written:
`0.00;(0.00)` shows `-4.5` as `(4.50)`.

**Rounding** is half away from zero, on the decimal digits, so wide values keep their precision.
A negative value that rounds to zero is shown as `0.00`, never `-0.00`.

Examples:

| Template | Value | Result |
|---|---|---|
| `00.00` | `3.01` | `03.01` |
| `00.00` | `1231231234124.30` | `1231231234124.30` |
| `0.0#` | `2` | `2.0` |
| `#,##0.00` | `-1234.5` | `-1,234.50` |
| `0.00;(0.00)` | `-4.5` | `(4.50)` |
| `0.0 kg` | `3` | `3.0 kg` |

A template needs at least one `0` or `#`, may have at most two sections, and may not put text
between digit placeholders.

### Currency

Currency mode formats with the template and attaches the chosen currency's symbol on the correct
side, with the correct spacing (a no-break space where the currency uses one). Choosing a
currency fills in that currency's usual template, which you can then edit. Offered currencies:
USD, EUR, GBP, JPY, CHF, CAD, AUD, NZD, CNY, INR, BRL, MXN, KRW, PLN, CZK, HUF, DKK, NOK, SEK,
ZAR, SGD, HKD, TRY, ILS, RUB, AED, SAR.

| Currency | Value | Result |
|---|---|---|
| USD | `-1234.5` | `-$1,234.50` |
| EUR | `1234.5` | `1.234,50 €` |
| CHF | `1234.5` | `CHF 1'234.50` |
| JPY | `1234.5` | `¥1,235` |

### Percentage

The value is multiplied by 100 before formatting, so `0.25` with `0%` shows `25%`. The template
carries its own percent sign (`0.00%`, `00.0%`).

## Dates, times and date-times

Each type has **System**, a list of common formats, and **Custom**.

**System** follows the user's locale: `L` for dates, `LTS` for times and `L LTS` for
date-times (see the tokens below).

### Pattern tokens

Patterns use [Moment.js](https://momentjs.com/docs/#/displaying/) format tokens. Characters that
are not tokens are printed as they are; put literal text in `[brackets]`.

| Group | Tokens |
|---|---|
| Year, quarter | `YYYY` `YY` `Q` |
| Month | `M` `MM` `MMM` `MMMM` |
| Day of month, of year | `D` `DD` `Do` `DDD` `DDDD` |
| Weekday | `d` (0–6, Sunday 0) `dd` `ddd` `dddd` `E` (1–7, Monday 1) |
| ISO week | `W` `WW` `GGGG` |
| Local week | `w` `ww` `wo` `gg` `gggg` `e` (0–6, 0 is the first day of the week) |
| Hour | `H` `HH` (0–23) `h` `hh` (1–12) `k` `kk` (1–24) |
| Minute, second | `m` `mm` `s` `ss` |
| Fraction of a second | `S` `SS` `SSS` |
| AM/PM | `A` (AM) `a` (am) |
| Time zone | `Z` (`+05:30`) `ZZ` (`+0530`) `z` (`UTC`, `EST`) |
| Unix time | `X` (seconds) `x` (milliseconds) |
| Locale | `L` `LT` `LTS` (from the system locale), `LL` (`March 5, 2024`), `LLL`, `LLLL`, and `l` `ll` `lll` `llll` (shorter) |

Month and weekday names come from the system locale. `Do` writes English ordinals (`1st`).
`Qo`, `Mo`, `DDDo`, `do` and `Wo` add an English ordinal, `GG` is the short form of `GGGG`, and
`SSSS` to `SSSSSSSSS` write more digits of a second. Date, time and date-time prompts use the same
tokens, with names, ordinals, week rules and `L` formats from the language data in
`src/formatting/languages`. That comes from Moment.js; `tools/languages/generate.js` makes it.

Not supported: eras (`N`, `y`), `Y` and `YYYYYY`.

The tokens, what each writes, and a live example are listed in the **Date and Time Format
Reference** window. Press the **?** button beside any custom date, time or date-time pattern (in
Preferences, the page editor's column inspector, the Current Date widgets, and date and time prompts) to open it. There is
one reference window; pressing the button again brings it to the front.

### Time zones

Time zone tokens only **show** what the value carries; no value is converted between zones.
`2024-03-05 08:09:10+05:30` with `HH:mm Z` gives `08:09 +05:30`. A value without zone information
shows nothing for `Z`, `ZZ` and `z` (and `z` shows `UTC` for an offset of zero). A value without a
zone is read as UTC by `X` and `x`.

### Accepted input

* Date: `YYYY-MM-DD`.
* Time: `H:mm`, `H:mm:ss` or `H:mm:ss.fff`.
* Date-time: a date, then a space or `T`, then a time.
* A zone may follow: `Z`, `+05:30`, `-0800`, `+05`, or a name such as `UTC` or `EST`.

A date-only value used with a date-time format shows midnight. A date-time value used with a date
or time format shows that part. A time-only value cannot be shown with date tokens, so it keeps its
original text.

## Durations

Input forms:

* clock text that may pass 24 hours: `36:05:00`, `-1:30`, `00:00:01.5`
* days: `1 day 02:03:04`, `2 days 00:00:00`
* ISO 8601: `PT36H5M`, `P1DT2H`, `PT1.5S`
* a plain number, counted in the format's **A plain number counts** unit (default seconds)

Template tokens: `d`, `h` `hh`, `m` `mm`, `s` `ss`, `SSS` (milliseconds), with `[literal]` text.
The **largest unit used absorbs everything above it**, so hours never wrap at 24: `hh:mm:ss` shows
`36:05:00`, `d[d] hh:mm` shows `1d 12:05`. Each unit may appear once. The result is rounded
(half away from zero) to the smallest unit used. Negative durations get a leading `-`.

Presets: `h:mm:ss`, `hh:mm:ss`, `d[d] h[h] m[m]`.

## Booleans

Recognized values (any case): `true`/`false`, `t`/`f`, `yes`/`no`, `y`/`n`, `1`/`0`.
Formats: **As is**, **True / False**, **Yes / No**, **Custom** (a label for each state; both
labels must be filled in). Anything else keeps its original text.

## Strings

**Case**: As is, Upper case, Lower case, Title case. **Trim** removes leading and trailing
whitespace and works with any case choice. Title case capitalizes the first letter of each word
and lowercases the rest.

## Null values

**Show NULL** or **Leave blank**. Only SQL null is affected: an empty string and `0` are never
treated as null. Null is applied before any other format.

## Copy and export

* **Copy** (Ctrl+C) copies values as shown.
* **Copy As → With Formatting** (Ctrl+Shift+C) copies values as shown and keeps the table's shape:
  a column skipped over leaves an empty field, so cells keep their columns.
* **Copy As → Raw Values** copies the original values with the same shape.
* **CSV and Excel export** write values as shown, using the application's formats. Turn on
  **Export Raw Values** to write the data exactly as returned. Formatted Excel cells are written
  as text.

## Report file storage

A Page Layout table column stores its data type and format in its `format` field. A column left at
Autodetect has no `format` field. `format` is absent for **Default**, so inheriting the
application format and choosing a local format stay distinct:

```json
{ "data_type": "number" }
{ "data_type": "number", "format": { "mode": "currency", "template": "#,##0.00", "currency": "USD" } }
{ "data_type": "date_time", "format": { "mode": "custom", "pattern": "YYYY-MM-DD HH:mm Z" } }
{ "data_type": "boolean", "format": { "mode": "custom", "true_label": "On", "false_label": "Off" } }
```

A report or preferences file may ask for something this build does not know, for example one
written by a newer version. That is never an error:

* an unknown **data type** is read as **Autodetect**;
* a **format** that is not supported (an unknown format type or value, or something that is not a
  format at all) is read as **Default** on the data type it was saved with;
* in the application's preferences, an unsupported format returns to the built-in default for
  that type, and the rest of the file is kept.

## Column types and caching

Each time a query runs, the database is asked once for every column's type (ODBC reports it, and
SQLite gives the declared type). It is kept with the result. When the result is complete, columns
the database gave no type for get the type their values show (the first 200 non-null values),
decided once and kept with the result, so nothing re-reads the values each time a table is drawn,
copied or exported. Types are not saved in the report file; they are read again on every run.

## Application settings

Preferences are saved in `preferences.json` under `formats`: `numbers`, `dates`, `times`,
`date_times`, `durations`, `booleans`, `strings` and `null_display`. An older file that has the
Null Values choice under `view.table_layout.null_display` is read as `formats.null_display`.

## Current Date widgets

The Current Date widget and generated date text use the same pattern tokens as dates above,
with the current local time. The default pattern is `YYYY-MM-DD HH:mm`.
