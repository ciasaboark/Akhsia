# Akhsia documentation

The tutorial and user manual, written in Markdown and built into a static site with
[MkDocs](https://www.mkdocs.org/) and the [Material](https://squidfunk.github.io/mkdocs-material/) theme.

## Build

```
pip install -r docs/requirements.txt
mkdocs serve -f docs/mkdocs.yml            # live preview at http://127.0.0.1:8000
mkdocs build -f docs/mkdocs.yml            # writes the site to docs/site
```

Icons are written as `:material-download:`; Material's icon search lists the names.

`docs/build.sh` builds the whole website, with the home page and the features page. `ci/website/build.sh` does the same in
a container with fixed versions of the tools, checks the keyboard shortcuts, and packs the result into `website/`; every
release build runs it. After changing `requirements.txt`, make `ci/website/requirements.txt` again (its first lines say how).

The build is strict: a broken link, a missing page or an unknown keyboard shortcut stops it.

## Layout

| Path | Contents |
| --- | --- |
| `mkdocs.yml` | Site settings and the navigation |
| `pages/` | The pages, as Markdown, and `pages/assets/` (the stylesheet and script of the system switch) |
| `data/shortcuts.yml` | Every keyboard shortcut, once, in the application's own notation |
| `hooks/shortcuts.py` | Turns `{{ key:save }}` into the shortcut for each system |
| `tools/` | The scripts below, and the tests |
| `landing/` | The website's home page and `landing/features/`, the features page with its screenshots. These are plain HTML, not MkDocs; `build.sh` builds the documentation and copies them beside it. |

## Keyboard shortcuts for each system

A header switch, made of the Windows, Apple and Linux icons, shows Windows, macOS or Linux shortcuts. Each button has a
tooltip and a screen reader label. It starts with the reader's own system, remembers the choice,
and also selects the matching tab in a group of tabs (`=== "Windows"`, `=== "macOS"`, `=== "Linux"`). A page address with
`?os=mac` (or `win`, or `linux`) shows a particular system.

In a page, write `{{ key:save }}` for one shortcut, or `{{ shortcuts-table }}` for all of them. Shortcuts are defined in
`data/shortcuts.yml` using the accelerator the application registers, where `<Primary>` is Ctrl on Windows and Linux and
Cmd on macOS. Add an `os:` entry only where a system really differs.

Keep the file in step with the application:

```
python3 docs/tools/check_shortcuts.py                                 # compares with src/app.rs
python3 -m unittest discover -s docs/tools -p "test_*.py"             # runs the tests
```

## Screenshots and the sample database

Every screenshot is taken from the real application, in a private X session, so that it looks the same each time: the
theme of the maintainer's desktop, no mouse pointer, and each window with its rounded corners and drop shadow on a dark teal
backdrop.

| Script | Purpose |
| --- | --- |
| `tools/screenshot-session.sh` | Starts the private session (Xvfb, Metacity, picom). `tools/screenshot-session-notes.txt` explains why each part is needed. |
| `tools/screenshot.py` | Takes one screenshot of the session on the dark teal backdrop |
| `tools/record-tutorial.py` | Drives the application through the tutorial and takes its screenshots into `pages/tutorial/images/` |
| `tools/make_sample_database.py` | Writes the tutorial's sample database, `pages/tutorial/files/sample-shop.sqlite`, the same every time |
| `tools/extract_os_icons.py` | Cuts the icons of the system switch out of `tools/os-icons-source.png` |

`record-tutorial.py` clicks at fixed positions, so it has to be updated when the layout of the application's windows
changes.

## The features page

The screenshots of `landing/features/` show a made-up company, Larkspur Supply Co., so that no real names, data or folders
appear. They were taken by hand in the private session, from a profile that these tools set up:

| Script | Purpose |
| --- | --- |
| `tools/features/make_showcase_database.py` | Writes the company's SQLite database, the same every time |
| `src/showcase_data.rs` | An ignored test, `write_feature_showcase`, that writes the connections, the Regional Sales Review report, three templates and four schedules into the profile given by `SHOWCASE_WORK` and the XDG folders |
| `tools/features/prepare_images.py` | Turns the captures into the WebP images in `landing/features/images/`, crops the close-ups and takes the folder field out of the export dialogs |

The page's text describes what the application does; check it against the manual when a feature changes.
