# Date and time formats

The **Dates**, **Times** and **Date-Times** groups of the [Formats settings](formats.md) decide how dates, times of day, and values
with both are written. Each has the same choices:

| Format | What it does |
| --- | --- |
| **System** | Follows your computer's language and region. This is the default. |
| A list of common formats | A ready-made pattern. |
| **Custom** | A pattern that you write yourself. |

The common formats are:

| Group | Choices |
| --- | --- |
| **Dates** | `MM/DD/YYYY`, `DD/MM/YYYY`, `YYYY-MM-DD`, `MMM D, YYYY`, `MMMM D, YYYY` |
| **Times** | `HH:mm`, `HH:mm:ss`, `h:mm A`, `h:mm:ss A` |
| **Date-Times** | `YYYY-MM-DD HH:mm:ss`, `MM/DD/YYYY h:mm A`, `YYYY-MM-DD[T]HH:mm:ssZ`, `MMM D, YYYY h:mm A` |

## Patterns

A pattern is written with **tokens**: letters that stand for a part of a date or time. Anything that is not a token is printed as it is.
To print text that contains letters, put it in square brackets: `YYYY-MM-DD[T]HH:mm` writes the `T`.

| Part | Tokens |
| --- | --- |
| Year and quarter | `YYYY` `YY` `Q` `Qo` (1st) |
| Month | `M` `MM` (number), `Mo` (3rd), `MMM` (short name), `MMMM` (full name) |
| Day of the month, and of the year | `D` `DD` `Do` (1st, 2nd) `DDD` `DDDD` `DDDo` (65th) |
| Day of the week | `d` (0 to 6, Sunday is 0) `do` (0th) `dd` `ddd` `dddd` (name) `E` (1 to 7, Monday is 1) |
| Week of the year | `W` `WW` `Wo` (10th), `GGGG` `GG` (the year that the week belongs to) |
| Week in your region | `w` `ww` `wo` (10th), `gggg` `gg` (the year that the week belongs to), `e` (day of the week, 0 is the first day) |
| Hour | `H` `HH` (0 to 23) `h` `hh` (1 to 12) `k` `kk` (1 to 24) |
| Minute and second | `m` `mm` `s` `ss` |
| Fraction of a second | `S` `SS` `SSS`, up to `SSSSSSSSS` |
| AM or PM | `A` (AM) `a` (am) |
| Time zone | `Z` (`+05:30`) `ZZ` (`+0530`) `z` (`UTC`, `EST`) |
| Unix time | `X` (seconds) `x` (milliseconds) |
| Your language and region | `L` `LT` `LTS` (as your system writes them), `LL` (`March 5, 2024`) `LLL` `LLLL`, and shorter: `l` `ll` (`Mar 5, 2024`) `lll` `llll` |

Names of months and days come from your system's language. `Do` and the other
ordinals are always English. The tokens follow [Moment.js](https://momentjs.com/docs/#/displaying/). These tokens of Moment.js are not supported:
eras (`N` `y`) and years of other lengths (`Y` `YYYYYY`). The [formats of prompts](../reports/prompts.md#date) use the same tokens, but
have [their own choice of language](../reports/prompts.md#language).

### The reference window

Beside every custom pattern is a pencil, to edit it, and a question-mark button. The button opens the **Date and Time Format Reference**, a window that lists every token,
what it writes, and a live example.

![The Date and Time Format Reference window](images/formats-date-reference.png)

 There is one reference window, and pressing the button again brings it to the front. The same button is
beside the patterns of a table column, of a Current Date widget and of date and time prompts.

## Time zones

A zone token only **shows** the zone that a value carries. No value is moved from one zone to another. `2024-03-05 08:09:10+05:30` with
`HH:mm Z` gives `08:09 +05:30`. A value with no zone shows nothing for `Z`, `ZZ` and `z`, and is taken to be UTC by `X` and `x`.

## What values can be formatted

Akhsia reads a value in these forms:

- A date: `YYYY-MM-DD`.
- A time: `H:mm`, `H:mm:ss` or `H:mm:ss.fff`.
- A date and time: a date, then a space or `T`, then a time.
- A zone can follow: `Z`, `+05:30`, `-0800`, `+05`, or a name such as `UTC` or `EST`.

A value that is only a date, shown with a date-and-time format, shows midnight. A date and time shown with a date format or a time format
shows that part. A time on its own cannot be shown with date tokens, so it keeps its original text.
