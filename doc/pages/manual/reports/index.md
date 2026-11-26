# Reports

A **report** is the unit that you create, save and share in Akhsia. It holds everything needed to produce a finished
document: the queries that fetch the data, the prompts that ask for values, and the page designs that lay the results out.

A report is made of these parts:

- **Information** about the report: its title, its author and a description.
- One or more **queries**, each written in SQL and each using a connection.
- Zero or more **prompts**, which ask for a value, such as a date, each time the report runs.
- The **page sets** that design its printable pages.

## In this section

- [Creating a report](creating-a-report.md): the New Report window, and editing a report afterwards.
- [Queries](queries.md): writing SQL, using more than one query, and the `??schema??` marker.
- [Prompts](prompts.md): asking for a value each time a report runs.
- [Safe Mode](safe-mode.md): how Akhsia keeps a report to reading data, and why it should stay on.
- [Saving, opening and sharing reports](saving-opening-and-sharing.md): the `.akh` file, and what a colleague needs in order
  to open yours.
- [Importing Cognos reports](importing-cognos.md): turning Cognos Impromptu files into Akhsia reports.
