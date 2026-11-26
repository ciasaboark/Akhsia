# Schemas

A **schema** is a named group of tables inside a database. Large databases use schemas to keep their tables organized and apart:
the tables of the sales department can be in a schema called `sales`, and those of the warehouse in one called `warehouse`, even if
both have a table called `orders`.

## What databases call them

The idea is the same everywhere, but the name is not. Depending on the database, a schema may be called:

| Database | What it calls a schema |
| --- | --- |
| PostgreSQL, SQL Server, Oracle, DB2, Snowflake, Redshift | A **schema**. In Oracle a schema is also the account that owns the tables, so it is often called a **user**. |
| MySQL | A **database**. MySQL does not have a separate level between a database and its tables. |
| SQLite | A **database**: `main` is the file that you opened, and others can be attached to it under their own names. |

A table in a schema is written with the schema in front of it, separated by a dot: `sales.orders` is the `orders` table of the
`sales` schema. A table written without a schema is looked for in the database's default one.

## Why Akhsia has a setting for them

The same report is often needed on several copies of a database that differ only in their schema, such as one schema for each
region, customer or year. Instead of copying the report once for each, you write the query once with a placeholder for the schema,
and choose the schema that the report uses. See [Queries](../reports/queries.md#the-schema-variable).

## Turning schemas on for a connection

Schemas are a setting of a [connection](index.md). For an [ODBC connection](managing-connections.md#odbc-connections), tick **This database
supports schemas**. A **Schema** tab appears next to **Connection**. SQLite connections do not have it.

![The Schema tab of the Add Connection window](images/schema-add-tab.png)

The tab lists the schemas that the connection offers, in two groups:

- **Found Schemas** are the ones that Akhsia discovers by asking the database. Select **Refresh** to ask again.
- **User Schemas** are ones that you add yourself with **Add**, by entering a **Schema Name** and, if you like, an alias. Use this
  for a schema that the database does not list, or that you want to give a friendlier name.

Tick the schemas that reports may use, or select **Select All** or **Select None**. Only ticked schemas can be chosen in a report.
Delete a schema that you added with the trash button beside it.

Once the connection is saved, its details list the schemas that are enabled.

![The details of a connection, with its schema](images/schema-connection-details.png)

## What you see in a report that uses a schema

A report **uses a schema** when one of its queries contains the `??schema??` marker, and its connection has at least one enabled
schema. Then:

- The **status bar** shows a **schema selector**, a drop-down beside the connection's name, listing the enabled schemas, with a
  check mark beside the one in use. Choose another to run the report against that schema. The report counts as changed, and is refreshed at once.
- If a connection has no schemas, or no query uses the marker, the selector is not shown.
- The [Table Layout](../table-layout/index.md), the page layouts and the exports show the data of the selected schema.
- Where Akhsia shows the database of a query, such as in the [Database Name](../page-set-editor/widgets/database-name.md) [widget](../page-set-editor/widgets/index.md),
  the connection is followed by the schema in brackets, such as `Warehouse [main]`.
- The schema that is selected is saved with the report, so the report opens on it again.

![The schema selector in the status bar](images/schema-selector-open.png)

!!! note "The query stays the same"

    Switching schemas is a way to look at the same report on different data. The query is not changed: only what `??schema??`
    stands for.
