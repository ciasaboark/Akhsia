# Akhsia

Akhsia is a desktop reporting tool for reports built on SQL-backed data. Connect a database, write the queries, and lay the results out as pages you can export, print or run on a schedule.

- **Website:** <https://apps.phobotic.io/akhsia/>
- **Documentation:** <https://apps.phobotic.io/akhsia/docs/>
- **Install:** see [INSTALL.md](INSTALL.md)
- **Build from source:** see [BUILDING.md](BUILDING.md)

## The website and documentation

The website is built into `docs/site/` by running `docs/build.sh`. The home page is `docs/landing/index.html`, and the documentation is written in `docs/pages/` with MkDocs. Upload the contents of `docs/site/` to the web root. See `docs/requirements.txt` for the tools the build needs.

## Licence

Akhsia is released under the BSD 3-Clause licence. See [LICENSE.md](LICENSE.md).
