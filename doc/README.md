# Akhsia documentation

The tutorial and user manual, written in Markdown and built into a static site with
[MkDocs](https://www.mkdocs.org/) and the [Material](https://squidfunk.github.io/mkdocs-material/) theme.

## Build

```
pip install -r doc/requirements.txt
mkdocs serve -f doc/mkdocs.yml            # live preview at http://127.0.0.1:8000
mkdocs build -f doc/mkdocs.yml            # writes the site to doc/site
```

The build is strict: a broken link, a missing page or an unknown keyboard shortcut stops it.

## Layout

| Path | Contents |
| --- | --- |
| `mkdocs.yml` | Site settings and the navigation |
| `pages/` | The pages, as Markdown, and `pages/assets/` (the stylesheet and script of the system switch) |
| `data/shortcuts.yml` | Every keyboard shortcut, once, in the application's own notation |
| `hooks/shortcuts.py` | Turns `{{ key:save }}` into the shortcut for each system |
| `tools/` | `check_shortcuts.py`, the tests, and `extract_os_icons.py`, which cuts the icons of the switch out of `os-icons-source.png` |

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
python3 doc/tools/check_shortcuts.py                                 # compares with src/app.rs
python3 -m unittest discover -s doc/tools -p "test_*.py"             # runs the tests
```
