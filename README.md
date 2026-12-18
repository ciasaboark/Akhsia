<div align="center">

<img src="docs/pages/assets/akhsia-icon.png" alt="Akhsia" width="128">

# Akhsia

**Reports from your database, ready to print.**

[Website](https://apps.phobotic.io/akhsia/) · [Documentation](https://apps.phobotic.io/akhsia/docs/) · [Install](INSTALL.md) · [Build from source](BUILDING.md)

</div>

Akhsia is a desktop reporting tool for SQL-backed data. A report keeps its queries, its prompts, its page layout and its schedule together, so it can be run again later without being rebuilt.

<p align="center">
  <a href="docs/readme/table-view-full.png"><img src="docs/readme/table-view.png" alt="A report's query results in a table" width="378"></a>&emsp;&emsp;&emsp;<a href="docs/readme/charts-full.png"><img src="docs/readme/charts.png" alt="A bar chart being laid out on a printed page" width="378"></a>
</p>

<p align="center"><sub>Click a screenshot to see it at full size.</sub></p>

## Features

- **Connect** to SQLite and ODBC databases, and ask for values with prompts.
- **Design** pages for print: tables, charts, titles, page numbers and images, with page sets you can save as templates.
- **Share** a report as PDF, CSV or Excel, print it, or run it on a schedule.
- **Optional AI assistant** that works with your reports. It is off until you turn it on.

## Getting started

Akhsia is available for **Linux** and for **Windows 10 and 11**.

Download the latest release from the [website](https://apps.phobotic.io/akhsia/), then follow [INSTALL.md](INSTALL.md). To build Akhsia yourself, see [BUILDING.md](BUILDING.md).

## Documentation

The tutorial and user manual are on the [documentation site](https://apps.phobotic.io/akhsia/docs/). The sources are in [`docs/pages/`](docs/pages/), written for MkDocs. To build the whole website, including the home page, run `docs/build.sh`. It writes everything to `docs/site/`, which is what gets uploaded to the web root. The tools the build needs are listed in [`docs/requirements.txt`](docs/requirements.txt).

## Licence

Akhsia is released under the BSD 3-Clause licence. See [LICENSE.md](LICENSE.md).
