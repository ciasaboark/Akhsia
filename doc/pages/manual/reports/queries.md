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

A report can have as many queries as it needs. Each table or chart in a report's pages chooses the query that it shows, so
one report can bring together data from different tables, or even from different databases. In the Table Layout, each
query has its own tab at the bottom of the window.

## The query editor

Select a query to edit its SQL on the right.

At the top of the editor are three controls:

- **Connection** is the connection that this query uses. Each query chooses its own, so queries in one report can read
  from different databases. To use a connection that someone else chose, change it here.
- **SQL Variant** is the dialect of SQL that the query is written in, such as **SQLite**. Akhsia uses it to check your SQL
  and to suggest names as you type.
- **Insert Prompt** puts one of the report's prompts into the query. See below.

### Writing SQL

The editor colors the SQL as you write it, numbers the lines, and suggests the names of tables and columns. A line under the
editor tells you whether the SQL is valid, or what is wrong with it.

To find text in the query, press {{ key:find }} to open the find bar. It can also replace text, but only plain text: it
does not understand regular expressions.

### Prompts in a query

A prompt asks for a value each time the report runs. A query uses the answer by name, written between double question marks,
as in `??start_date??`:

```sql
WHERE o.ordered_on >= ??start_date??
```

**Insert Prompt** lists the report's prompts, and puts the one that you choose into the query at the cursor.

## Safe Mode

**Safe Mode** is switched on by default. In Safe Mode, Akhsia rejects any query that would change what is stored in the
database. A report that only reads data is also much safer to run on a schedule, when nobody is there to watch it.

!!! note "Reports that run on a schedule"

    Queries that run on a schedule are always checked to make sure that they only read data. A query that fails the check is
    not run, and the schedule says why.
