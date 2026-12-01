# Other value formats

The **Durations**, **Booleans**, **Strings** and **Null Values** groups of the [Formats settings](formats.md).

![The Booleans, Strings and Null Values groups of the Formats settings](images/prefs-formats-lower.png)

## Durations

A duration is a length of time, such as `36:05:00`. The **Format** is **As is**, a common format, or **Custom**, with a **Template**.

Akhsia reads a duration written as:

- Clock text, which can go past 24 hours: `36:05:00`, `-1:30`, `00:00:01.5`
- Days: `1 day 02:03:04`, `2 days 00:00:00`
- ISO 8601: `PT36H5M`, `P1DT2H`, `PT1.5S`
- A plain number. **A plain number counts** says what unit the number is in, which is seconds to begin with.

A duration template uses `d` (days), `h` or `hh` (hours), `m` or `mm` (minutes), `s` or `ss` (seconds) and `SSS` (milliseconds). Literal text goes in
square brackets. Each unit can be used once. The largest unit in the template takes everything above it, so hours never wrap around at
24: `hh:mm:ss` shows `36:05:00`, and `d[d] hh:mm` shows `1d 12:05`. The result is rounded to the smallest unit used, and a
negative duration starts with `-`.

The common formats are `h:mm:ss`, `hh:mm:ss` and `d[d] h[h] m[m]`. The question-mark button beside a custom template opens a reference window for durations.

## Booleans

Akhsia recognizes `true` and `false`, `t` and `f`, `yes` and `no`, `y` and `n`, and `1` and `0`, in any case. Anything else keeps its
original text.

| Format | What it does |
| --- | --- |
| **As is** | Keeps the original text. |
| **True / False** | Writes `True` or `False`. |
| **Yes / No** | Writes `Yes` or `No`. |
| **Custom** | Writes your own **Label for true** and **Label for false**. Both must be filled in. |

## Strings

| Setting | What it does |
| --- | --- |
| **Trim whitespace** | Removes spaces at the start and end of the text. It works together with **Case**. |
| **Case** | **As is**, **Upper case**, **Lower case**, or **Title case**, which capitalizes the first letter of each word and lowercases the rest. |

## Null values

**Show null as** decides how a SQL null is written: as the word **NULL**, which is the default, or as **Blank**. Only a null is affected.
An empty string and the number `0` are never treated as null. A null is dealt with before any other format.
