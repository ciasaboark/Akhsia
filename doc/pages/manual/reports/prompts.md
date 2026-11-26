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
| **Edit prompt**, the pencil | Changes the selected prompt. |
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

The calendar button beside the box opens a calendar to choose from. The **Date Format** decides how a date is written: by
default `YYYY-MM-DD`, as in `2025-03-01`.

![The New Prompt window for a date](images/prompt-type-date.png)

### Time

Asks for a time of day. You can give it a **Default Value**, and set the **Time Format**, which is `HH:mm:ss` by default.

![The New Prompt window for a time](images/prompt-type-time.png)

### Date-Time

Asks for a date and a time together. It has the **Default Date Type** and **Default Date** of a date prompt, a **Default
Time**, and a **Date-Time Format**, which is `YYYY-MM-DD HH:mm:ss` by default.

![The New Prompt window for a date and time](images/prompt-type-datetime.png)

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
  date type. A prompt whose **Default Date Type** is **Yesterday**, for instance, is answered with the day before each run.
