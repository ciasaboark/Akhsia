# Schemas

A **schema** is a named group of tables inside a database. Large databases use schemas to keep their tables organized and apart:
the tables of the sales department can be in a schema called `sales`, and those of the warehouse in one called `warehouse`, even if
both have a table called `orders`.

## Which connections can use schemas

Schema support depends on the database and how you connect to it. Akhsia's schema selector and `??schema??` marker are available
for [ODBC connections](managing-connections.md#odbc-connections) configured to use schemas.

- PostgreSQL, SQL Server, Oracle, Db2, Snowflake and Redshift are examples of databases with schemas.
- MySQL uses **schema** as another name for a database. Akhsia leaves schema support off by default for MySQL ODBC drivers.
- SQLite uses database names such as `main` to qualify tables. Akhsia's SQLite connections have no schema setting or selector.

A table in a schema is written with the schema in front of it, separated by a dot: `sales.orders` is the `orders` table of the
`sales` schema. The database's own name resolution rules apply when you write a table name without a schema.

## Why Akhsia has a setting for them

If several schemas contain the same tables, you can use one report to read data for different regions, customers or years.
Write the query with a placeholder for the schema and choose which schema the report uses.
See [Queries](../reports/queries.md#the-schema-variable).

## Turning schemas on for a connection

When you add an ODBC connection, Akhsia preselects **This database supports schemas** for driver names it recognizes as
schema-capable. For other drivers the box starts unchecked. Leave it unchecked if your database does not support schemas.
If your database supports them and the box is unchecked, you can select it yourself.

In **Add Connection**, selecting the box shows the **Schema** tab next to **Connection**.

### Detect schemas

After filling in the ODBC connection details, open the **Schema** tab and select **Refresh**. Any schemas returned by the
driver appear under **Found Schemas**.

Some databases have no schema support. Even when the database supports schemas, the ODBC driver may return an empty list.
If you know the name of a schema you can access and it is missing from the list, add it manually.

![The Schema tab in Add Connection showing Refresh and an empty Found Schemas list](images/schema-add-tab.png)

### Add a schema manually

Select **Add**, enter the schema's name as it appears in the database, then select **Add Schema**. The new entry appears under
**User Schemas**. Repeat for each schema you want to use.

![The Add Schema dialog with east entered as the schema name](images/schema-manual-add.png)

### Give a schema an alias

Enter a label beside the schema name in the **Alias (optional)** field. The report's selector displays the alias, and Akhsia
still substitutes the database's schema name in SQL. For example, the label **East Region** selects the `east` schema.

![The east and west schemas with the aliases East Region and West Region](images/schema-aliases.png)

Tick the schemas that reports may use, or select **Select All** or **Select None**. Only ticked schemas can be chosen in a report.
Delete a schema that you added with the trash button beside it.

Once the connection is saved, its details list the schemas that are enabled.

![The details of a connection, with its schema](images/schema-connection-details.png)

## What you see in a report that uses a schema

A report **uses a schema** when one of its queries contains the `??schema??` marker, and its connection has at least one enabled
schema. Then:

- The **status bar** shows a **schema selector**, a drop-down beside the connection's name, listing the enabled schemas, with a
  check mark beside the one in use. Choose another to run the report against that schema. The report counts as changed, and
  the queries that use the marker run again at once.
- If a connection has no schemas, or no query uses the marker, the selector is not shown.
- The [Table Layout](../table-layout/index.md), the page layouts and the exports show the data of the selected schema.
- Where Akhsia shows the database of a query, such as in the [Database Name](../page-set-editor/widgets/database-name.md) [widget](../page-set-editor/widgets/index.md),
  the connection is followed by the schema in brackets, such as `Sample Shop [east]`.
- The schema that is selected is saved with the report, so the report opens on it again.

![The footer menu with East Region selected and West Region available](images/schema-selector-open.png)

![The report refreshed with West Region selected and west orders in the table](images/schema-selector-changed.png)

!!! note "The query stays the same"

    Switching schemas is a way to look at the same report on different data. The query is not changed: only what `??schema??`
    stands for.
