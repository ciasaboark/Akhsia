# Importing Cognos reports

Akhsia can read reports made with Cognos Impromptu, and turn them into Akhsia reports. The import recovers the [queries](queries.md) and
the [prompts](prompts.md). It does not recreate the page design, so you design the pages in Akhsia.

## What can be imported

| Extension | What it is |
| --- | --- |
| `.iqd` | A Cognos query definition, written as text |
| `.imr` | A Cognos Impromptu report |

## Import a file

1. Choose **File** > **Import**, or select **Import Report** on the start page.
2. Choose an `.iqd` or `.imr` file.

Akhsia creates a new report from it. The report's description says which file it was imported from. Check the queries, give
the report a [connection](../connections/index.md), and save it as an `.akh` file.

## What to expect

The SQL is taken from the Cognos file as it is, and the prompts that Akhsia can understand become prompts of the report.
Akhsia tells you about anything that it could not bring across:

| Message | What it means |
| --- | --- |
| No executable SQL could be found | The file holds no query that Akhsia can use. |
| Catalog entries were found | The file refers to Cognos catalog items. They are added to the query as comments, so that you can see what the original query meant. |
| Prompts were found | The prompts of the original report are added to the query as comments. |
| Some prompts could not be converted | A prompt of a kind that Akhsia does not have was not recreated. Add a prompt of your own where you need one. |

An imported query may refer to tables, or use SQL, that are specific to the database it was written for. Choose the right
connection and SQL variant for the report, and read the SQL before relying on the results.
