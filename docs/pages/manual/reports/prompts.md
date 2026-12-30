# Prompts

A **prompt** lets a report ask for a value each time it runs. Instead of writing a date, a region or a limit into a [query](queries.md),
you let the query use a prompt, and whoever runs the report supplies the value.

A report that shows the sales since a date is a good example. The query refers to the prompt, and Akhsia shows a small
window before it runs the report:

![The Report Prompts window, asking for a date](images/prompt-run.png)

## Create a prompt

Prompts belong to a report. Open the report's prompts in either of these ways:

- Choose **Report** > **Manage Prompts**.
- Choose **Report** > **Edit Report**, and select the **Prompts** tab. When you create a new report, the **Prompts** tab of
  the New Report window is the same list.

![The Prompts tab, with one prompt selected and its details on the right](images/prompts-manage.png)

On the left is the list of the report's prompts. On the right are the details of the one that you select. The buttons work as
follows:

| Control | What it does |
| --- | --- |
| **+**, above the list | Adds a prompt. |
| The up and down arrows | Move the selected prompt up or down the list, which is the order in which they are asked. |
| **Clone prompt**, under the details | Makes a copy of the selected prompt, which you then give a new name. |
| **Edit prompt**, the pencil | Changes the selected prompt. You can also double-click a prompt in the list. |
| **Delete prompt**, the trash can | Removes the selected prompt. |

Select **+** to open the **New Prompt** window. Every prompt has these fields:

| Field | What to enter |
| --- | --- |
| **Variable Name** | The name that queries use to refer to the prompt, such as `start_date`. It must be different from the names of the report's other prompts. |
| **Data Type** | The kind of value that the prompt asks for. See below. |
| **Display Message** | The text that people see above the box where they enter the value, such as *Show sales from this date*. It is required. |
| **Help Text/Hint** | A line of extra guidance. Optional. |

The rest of the window depends on the data type.

## Data types

### String

Asks for text. You can give it a **Default Value**, and limit its length: switch on **Enforce Min Length** or **Enforce Max
Length**, and set the limit.

![The New Prompt window for a string](images/prompt-type-string.png)

### Number

Asks for a number. You can give it a **Default Value**, and switch on **Enforce Min Value** or **Enforce Max Value** to keep
the answer within a range.

![The New Prompt window for a number](images/prompt-type-number.png)

### Date

Asks for a date. The **Default Date Type** decides what the box starts with:

| Default Date Type | The box starts with |
| --- | --- |
| **Type In** | The **Default Value** that you enter, or nothing. |
| **Today** | The current date. |
| **Tomorrow** | The next day. |
| **Yesterday** | The previous day. |
| **Beginning of Week** | The most recent Sunday. |
| **End of Week** | The next Saturday, or today if today is Saturday. |

The calendar button beside the box opens a calendar to choose from. The **Date Format** decides how a date is written and read:
by default `YYYY-MM-DD`, as in `2025-03-01`.

#### Writing a format

Prompts use the same **tokens** as the rest of Akhsia: letters that stand for a part of a date or time, as in
[Moment.js](https://momentjs.com/docs/#/displaying/). [Date and time formats](../preferences/formats-dates-and-times.md#patterns) lists
them all. Some examples for May 2, 2026:

| Date Format | Value |
| --- | --- |
| `MM/DD/YYYY` | `05/02/2026` |
| `D.M.YY` | `2.5.26` |
| `YYYYMMDD` | `20260502` |
| `D MMM YYYY` | `2 May 2026` |
| `MMMM` | `May` |
| `[Week] W` | `Week 18` |

The value goes into the query exactly as the format writes it. Use a format of only `MMM` or `MMMM` when the query needs `Jan` or `January`. Put
plain text that contains letters in square brackets.

Below the format is an example: the current date and time as the format writes them. The question-mark button opens the
[reference of all tokens](../preferences/formats-dates-and-times.md#the-reference-window).

A date format needs at least one token for a part of the date. The time tokens can be used too, and write midnight.

The same format is used to read a value that you type, so the **Default Value** must match it. Names and AM/PM can be typed in upper or
lower case, and numbers with a zero in front: `01/05/2026` is used as `1/5/2026` when the format is `M/D/YYYY`. A value that does not match, or a date that does not exist, such as `13/45/2026`, is refused. When a format leaves out the
year, Akhsia takes a date that you type to be in the current year.

#### Language

The button beside the format, with the code of a language such as `en-US` or `de`, chooses the language of everything in the format that depends on
one: names of months and days, AM and PM, ordinals such as `Do`, the first day of the week, and the `L` tokens.

| Language | What it does |
| --- | --- |
| A language, such as **German** | Everyone who uses the report gets names in this language. Use this when the query compares with names in the database. New prompts start with your own language. |
| **System** | Everyone gets names in the language of their own computer. Prompts from before this choice existed are set to this. |

Akhsia has the names of all these languages itself, so a language does not have to be installed on any computer. The button cannot be used
while the format writes only numbers, as `YYYY-MM-DD` does, because that is the same in every language.

When you answer a prompt, you can type a name in the prompt's language, in the language of your computer or in English, and you can leave out accents. The query
always gets the name in the prompt's language. A line below the box shows it when it is not what you typed.

![The New Prompt window for a date](images/prompt-type-date.png)

### Time

Asks for a time of day. The **Default Time Type** decides what the box starts with:

| Default Time Type | The box starts with |
| --- | --- |
| **Type In** | The **Default Value** that you enter, or nothing. |
| **Start of Day** | `00:00:00` |
| **Noon** | `12:00:00` |
| **End of Day** | `23:59:59` |
| **Current Time** | The time at which the prompt is shown. |
| **Start of Current Hour** | The current time without its minutes and seconds. |

The **Time Format** is `HH:mm:ss` by default.

It is written with the same tokens as a date format:

| Token | Meaning |
| --- | --- |
| `HH` or `H` | The hour on a 24-hour clock |
| `hh` or `h` | The hour on a 12-hour clock |
| `mm` or `m` | The minute |
| `ss` or `s` | The second |
| `A` | AM or PM |
| `a` | am or pm |

With a 12-hour clock, add `A` or `a`, as in `h:mm A`. Without it, a time that you type is taken to be before noon. Tokens that need a date, such as `YYYY` or
`dddd`, cannot be used in a time format.

![The New Prompt window for a time](images/prompt-type-time.png)

### Date-Time

Asks for a date and a time together. The **Date Portion** has the defaults of a date prompt, and the **Time Portion** those of a time
prompt. The box starts empty unless both have a default. The **Date-Time Format** below them is `YYYY-MM-DD HH:mm:ss` by default.

The format needs at least one token for the date and one for the time, in any order, as in `MM/DD/YYYY hh:mm A` or
`h:mm A [on] MMMM D`. The **Default Date** and the **Default Time** are each written in their own part of it. When the two parts are mixed, write them as
`YYYY-MM-DD` and `HH:mm:ss`.

![The New Prompt window for a date and time](images/prompt-type-datetime.png)

#### Reports from version 1.1.0 and before

Prompts used to have tokens of their own. When you open an older report, Akhsia converts its formats, and they keep writing the same values. The one
difference that you may notice is that `aa`, for AM or PM, is now `A`.

### Predefined Values

Offers a list of choices to pick from. Enter the choices in **Values**, one on each line. Blank lines are ignored, and the
first value is the one that is chosen to begin with. At least one value is required.

![The New Prompt window for predefined values](images/prompt-type-predefined.png)

## Use a prompt in a query

A query uses a prompt by writing its variable name between double question marks:

```sql
WHERE o.ordered_on >= ??start_date??
```

You can type the marker yourself, or put the cursor where it belongs and select **Insert Prompt** above the query editor,
which lists the report's prompts. The same prompt can be used as often as you like, in as many queries as you like.

You do not put quotes around a marker. Akhsia hands the value to the database as a separate parameter, so a value is always
treated as a value, never as part of the SQL.

## Answering the prompts

Akhsia shows the **Report Prompts** window, with one box for each prompt, when a report is opened, and when you apply changes
to a report. To show it again, choose **Report** > **Show Prompt**, or press {{ key:show-prompt }}, or select the prompt
button on the toolbar. Enter the values and select **Run Report**, and the report runs with them. Select **Cancel** to leave
the report as it was.

## Prompts in scheduled reports

A report that is run by a [schedule](../scheduling/index.md) has nobody there to answer its prompts. When you
[schedule a report](../../tutorial/10-run-on-a-schedule.md), you decide in advance what each prompt is answered with:

- **A fixed value**, which is used on every run.
- **Automatic**, for date, time and date-time prompts, which works the value out again for each run from the prompt's default
  date type and default time type. A prompt whose **Default Date Type** is **Yesterday**, for instance, is answered with the day before each run.
