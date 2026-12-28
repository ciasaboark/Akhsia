# SQL dialects

Each file here describes the SQL of one database: how names are written, its keywords and its functions. The SQL editor
uses them for its suggestions, for the hint about arguments and to check queries. `FILES` in `mod.rs` lists them. `cargo test sql_dialects` reads all files and reports mistakes.

Many names of functions were checked against the lists of [sql-formatter](https://github.com/sql-formatter-org/sql-formatter)
(MIT), and some were taken from them. The About window credits it.

## A file

| Entry | Meaning |
| --- | --- |
| `name` | The name in the **SQL Variant** menu. Reports save it, so it must not change. |
| `extends` | The dialect to build on. Its rules, keywords and functions count here too. It must come earlier in `FILES`. Without this, only the keywords and combinations of Generic SQL are shared. |
| `documentation` | The pages, with their version, that the file was written from. |
| `drivers` | Parts of the names of its ODBC drivers, in lower case. |
| `servers` | Parts of the names of its servers, for a dialect that shares its driver with another. |
| `checker` | The rules with which queries are checked; see `checker/`. |
| `rules.quotes` | What can enclose names: `"\""`, `` "`" `` or `"[]"`. The first is used for names that are inserted. Where `"\""` is missing, double quotes enclose texts. |
| `rules.unquoted_names` | `to_upper` or `to_lower` if the database changes the case of names without quotes. |
| `rules.dummy_table` | The table to read from in a query that needs none, such as `DUAL`. |
| `rules.hash_comments` | Whether `#` starts a comment. |
| `keywords` | Single words, in capitals. |
| `combinations` | Keywords that belong together, and `where` they can be written: `query`, `join`, `group`, `union`, `order`, `limit`, `test`, `condition` or `window`. `Spot` in `mod.rs` explains these. Those that change data are left out. |
| `without` | Keywords, combinations and functions of the shared dialects that this one does not have. |
| `functions` | In alphabetical order. |

## A function

```json
{"name": "SUBSTRING", "args": [
  {"name": "text", "type": "text"},
  {"name": "start", "type": "integer", "before": "FROM"},
  {"name": "length", "type": "integer", "before": "FOR", "optional": true}
], "returns": "text"}
```

- `type`, `returns` and `optional` can be left out. Types have the names that the database uses.
- `before` is a word that stands before an argument in place of a comma.
- `"repeats": true` is for an argument that can be given several times.
- `"brackets": false` is for functions such as `CURRENT_DATE`.
- `"args": []` means that there are none. Without `args` they were not written down yet, and only the name is suggested.
- A function with several forms has one entry for each. The first is the one shown in the list.

## Checklist

"Compared" says what the names and arguments were compared with, other than the documentation.

| Dialect | Documentation | Compared | Not checked correctly |
| --- | --- | --- | --- |
| MariaDB | 11.8 | MariaDB's source code (`item_create.cc`, `lex.h`); sql-formatter | `FOR SYSTEM_TIME` after a table |
| Snowflake | docs.snowflake.com, 2026-12-27 | sql-formatter | — |
| Generic SQL | ISO/IEC 9075, as far as databases share it | sql-formatter's list of standard functions | — |
| SQLite | 3.50, sqlite.org, 2026-12-27 | SQLite 3.46.1: names and numbers of arguments; sql-formatter | — |
| PostgreSQL | 18 | PostgreSQL 18: names and numbers of arguments; sql-formatter | — |
| MySQL | 8.4 | MySQL's source code (`item_create.cc`, `lex.h`); sql-formatter | — |
| Microsoft SQL Server | SQL Server 2025 | sql-formatter | — |
| Azure SQL Database | learn.microsoft.com, 2026-12-27 | — | as SQL Server |
| Microsoft Fabric | learn.microsoft.com, 2026-12-27 | — | as SQL Server |
| Oracle Database | 23 (26ai) | sql-formatter | Safe Mode asks about a `q'[…]'` text with a single quote in it |
| Apache Spark SQL | spark.apache.org, latest, 2026-12-27 | sql-formatter | — |
| Databricks | docs.databricks.com, 2026-12-27 | — | — |
| Apache Hive | hive.apache.org, 2026-12-27 | Hive's source code (`FunctionRegistry.java`); sql-formatter | — |
| Google BigQuery | cloud.google.com, 2026-12-27 | sql-formatter | Safe Mode asks about `SELECT * REPLACE (…)` |
| IBM Db2 | 12.1 | sql-formatter | `XMLQUERY(… PASSING …)` |
| IBM Informix | HCL Informix 14.10, as IBM's pages refer to it | — | `FROM a, OUTER b`; `name[1, 3]` |
| Teradata | 17.10 | — | `SEL`, `LOCKING … FOR ACCESS` |
| SAP HANA | 2.0 SPS 08 | — | `REPLACE_REGEXPR(… IN … WITH …)`; `WITH HINT (…)` |
| SAP Adaptive Server | 15.7 ESD #2 | — | `AT ISOLATION`; `COMPUTE` |
| Firebird | 5.0 | Firebird's source code (`SysFunction.cpp`) | `PLAN (…)` |
| Microsoft Access | learn.microsoft.com, 2026-12-27 | — | `TRANSFORM … PIVOT`; `PARAMETERS` |
| Claris FileMaker | Claris FileMaker 2026 (26) | — | — |
