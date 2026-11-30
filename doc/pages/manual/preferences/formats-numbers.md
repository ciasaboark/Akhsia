# Number formats

The **Numbers** group of the [Formats settings](formats.md) decides how numbers are written. Choose a **Format**:

| Format | What it does |
| --- | --- |
| **As is** | Keeps the number exactly as the database returned it. This is the default. |
| **Number** | Writes the number with a **Template**. |
| **Currency** | Writes the number with a template, and adds the symbol of a **Currency**. |
| **Percentage** | Multiplies the number by 100 and writes it with a template that ends in a percent sign. |
| **Epoch seconds** and **Epoch milliseconds** | Treat the number as a point in time, counted in seconds or milliseconds since 1 January 1970, and write it as a date and time. |

## Templates

A template is the shape of the number. The digits that you write decide how the result looks. When the **Format** is **Number**, **Currency**
or **Percentage**, a **Template** row appears, with the template and a **Sample** that shows its effect. Select the pencil to edit the template.
The question-mark button beside it opens the **Number Format Reference**.

![The Formats settings, with a currency template and a custom date pattern](images/prefs-formats-date-custom.png)

![The Number Format Reference window](images/formats-number-reference.png)

| Character | Meaning |
| --- | --- |
| `0` | A digit that is always shown. In the whole-number part, the number of `0`s is the least width, and shorter numbers are padded with zeros. In the decimal part, each `0` is a decimal place that is always shown. |
| `#` | A digit that is shown only if it is needed. In the whole-number part it marks where groups go. In the decimal part, it is dropped when it would be a zero at the end. |
| `.` `,` space `'` | Separators, written exactly as you want them to appear. |
| `\` | Makes the next character literal, such as `\#`. |
| `;` | Separates the form for positive numbers from an optional form for negative ones. |
| Anything else | Text that is printed before or after the number, such as `$`, `%` or ` kg`. |

Larger numbers are never cut short: with `00.00`, the number `3.01` is written `03.01`, and `1231231234124.30` is written in full.

| Template | Value | Result |
| --- | --- | --- |
| `00.00` | `3.01` | `03.01` |
| `0.0#` | `2` | `2.0` |
| `#,##0.00` | `-1234.5` | `-1,234.50` |
| `0.00;(0.00)` | `-4.5` | `(4.50)` |
| `0.0 kg` | `3` | `3.0 kg` |

A template needs at least one `0` or `#`. It can have at most two sections, and it cannot have text between the digit characters.

### Which separator is the decimal point?

The separators that you write are the ones used, and Akhsia decides which does which like this:

- If the template has both `.` and `,`, the one that comes **last** is the decimal separator. `#,##0.00` gives `1,234.50`, and `#.##0,00` gives `1.234,50`.
- A single `.` is the decimal separator.
- A single `,` is a grouping separator if exactly three digit characters follow it (`#,##0`), and the decimal separator otherwise (`0,00`).
- A space or an apostrophe between digit characters is always a grouping separator, as in `# ##0,00` and `#'##0.00`.

The size of a group is the number of digit characters after the last grouping separator.

### Negative numbers and rounding

With one section, a minus sign goes in front of the whole result. With two, the second section writes the size of the number, and is used just as
you wrote it, so `0.00;(0.00)` shows `-4.5` as `(4.50)`.

Numbers are rounded half away from zero, and a negative number that rounds to zero is shown as `0.00`, never `-0.00`.

## Currency

Choose a **Currency** and Akhsia fills in that currency's usual template, which you can then change. The symbol goes on the correct side of the number, with the
usual spacing.

| Currency | Value | Result |
| --- | --- | --- |
| USD | `-1234.5` | `-$1,234.50` |
| EUR | `1234.5` | `1.234,50 €` |
| CHF | `1234.5` | `CHF 1'234.50` |
| JPY | `1234.5` | `¥1,235` |

The currencies offered are USD, EUR, GBP, JPY, CHF, CAD, AUD, NZD, CNY, INR, BRL, MXN, KRW, PLN, CZK, HUF, DKK, NOK, SEK, ZAR, SGD, HKD, TRY, ILS, RUB, AED, SAR.

## Percentage

The number is multiplied by 100 before it is written, so `0.25` with the template `0%` is `25%`. The template carries its own percent sign: `0.00%` is the default.

## Epoch values

Some databases keep a date and time as a count of seconds or milliseconds since 1 January 1970. Choose **Epoch seconds** or **Epoch milliseconds** to
show such a number as a date and time. The **Epoch timezone** says which zone to show it in, and is your own time zone to begin with. The **Pattern** says how the date and
time is written, as in [Date and time formats](formats-dates-and-times.md#patterns).
