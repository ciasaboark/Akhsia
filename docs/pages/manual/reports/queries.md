# Queries

A **query** is a request for data, written in SQL. It is the heart of a report: the answer to the query is what the report
shows. This page describes the **Query** tab of the New Report and Edit Report windows.

## The list of queries

On the left of the tab is the list of the report's queries. They are named **Query 1**, **Query 2** and so on.

| Control | What it does |
| --- | --- |
| **+** | Adds a query to the report. |
| The up and down arrows | Move the selected query up or down the list. |
| **Query actions**, the three dots beside a query | **Rename** the query, or **Delete** it. A report must always have at least one query, so the last one cannot be deleted. |

Query names must be different from each other.

### More than one query

A report can have as many queries as it needs. Each table or [chart](../page-set-editor/widgets/charts/index.md) in a report's pages chooses the query that it shows, so
one report can bring together data from different tables, or even from different databases. In the [Table Layout](../table-layout/index.md), each
query has its own tab at the bottom of the window.

## The query editor

Select a query to edit its SQL on the right.

At the top of the editor are three controls:

- **Connection** is the [connection](../connections/index.md) that this query uses. Each query chooses its own, so queries in one report can read
  from different databases. To use a connection that someone else chose, change it here.
- **SQL Variant** is the dialect of SQL that the query is written in, such as **SQLite**. Akhsia uses it to check your SQL
  and to suggest names as you type.
- **Insert Prompt** puts one of the report's prompts into the query. See below.

### Writing SQL

The editor helps you write SQL in three ways.

**Syntax highlighting.** Keywords, names, numbers and text are shown in different colors, and the lines are numbered, which makes a
query easier to read.

![A query with syntax highlighting](images/sql-highlighting.png)

**Suggestions.** As you type, the editor suggests the names of tables and columns that the connection has, and SQL keywords.
Choose a suggestion with the arrow keys and Return, or with the mouse. The list shows 12 at a time. Scroll it, or press Page Down,
to see the others. The suggestions depend on the **SQL Variant**.

You do not have to know how a name starts. `foob`, `bar` and `fb` all find `foo_bar`, and the names that fit best come first. When no
name starts with what you typed, none is selected, so Return starts a new line as usual. Press the down arrow key to select one.

For the names in an ODBC database, Akhsia has to be connected to it. When it is not, a line under the editor says so. Choose
**Connect now** in that line to connect. Typing never connects by itself, so you are not asked to sign in unless you choose this
or run the report. If tables or columns were changed since you connected, right-click in the editor and choose **Refresh Table
and Field Names**.

![The editor suggesting a table name](images/sql-autocomplete.png)

**Error checking.** Akhsia checks the SQL as you write it. A line under the editor says whether it is valid. When it is not, the
message says what is wrong and where, and the place is underlined in red.

![A mistake in a query, underlined, with the message under the editor](images/sql-error.png)

To find text in the query, press {{ key:find }} to open the find bar. It can also replace text, but only plain text: it does not
understand regular expressions.

### Prompts in a query

A [prompt](prompts.md) asks for a value each time the report runs. A query uses the answer by name, written between double
question marks, as in `??start_date??`:

```sql
WHERE o.ordered_on >= ??start_date??
```

**Insert Prompt** lists the report's prompts, and puts the one that you choose into the query at the cursor.

### The schema variable

`??schema??` is a second marker that is built in. It stands for the [schema](../connections/schemas.md) that the report uses, so
that one query can read the same tables from different schemas:

```sql
SELECT order_id, customer_name, ordered_on, total
FROM ??schema??.orders
ORDER BY order_id
```

![A valid PostgreSQL query using the schema marker to qualify the orders table](images/schema-query.png)

Three things to know:

- **`schema` is reserved.** It is the name of this marker, so you cannot create a prompt with it as its variable name.
- **It requires an ODBC connection with schemas enabled.** The query's connection needs **This database supports schemas** and
  at least one enabled schema. For SQLite connections, write table names directly in the SQL.
- **You choose the schema outside the query.** A schema selector appears in the status bar of a report that uses the marker. See
  [Schemas](../connections/schemas.md#what-you-see-in-a-report-that-uses-a-schema).

## Safe Mode

**Safe Mode** is a check box at the top of the window, and it is on for every new report. It keeps a report to reading data, by
refusing any query that would add, change or delete it.

Akhsia is not designed to run queries that change data, and switching Safe Mode off is dangerous: such a query runs again every
time the report refreshes. Read [Safe Mode](safe-mode.md) before you consider it.
