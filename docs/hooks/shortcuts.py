"""Shows keyboard shortcuts for whichever system the reader picks.

Pages write `{{ key:save }}`, or `{{ shortcuts-table }}` for the whole table. This hook looks the shortcut up in
data/shortcuts.yml and writes every system's version into the page, each marked with the systems it is for. The
stylesheet and script in assets/ then show only the version for the reader's system, and change it as soon as the reader
uses the switch in the header.
"""

import html
import re
from pathlib import Path

import yaml
from mkdocs.exceptions import PluginError

DATA = Path(__file__).resolve().parent.parent / "data" / "shortcuts.yml"
SYSTEMS = ("win", "mac", "linux")

# How the modifiers of the application's accelerators are written on each system.
MODIFIERS = {
    "win": {"Primary": "Ctrl", "Control": "Ctrl", "Shift": "Shift", "Alt": "Alt", "Super": "Win", "Meta": "Win"},
    "linux": {"Primary": "Ctrl", "Control": "Ctrl", "Shift": "Shift", "Alt": "Alt", "Super": "Super", "Meta": "Meta"},
    "mac": {"Primary": "⌘", "Control": "⌃", "Shift": "⇧", "Alt": "⌥", "Super": "⌘", "Meta": "⌘"},
}
# The names that GTK gives to keys that are not letters or digits.
# The Mac writes the modifiers in this order whatever order the application lists them in: Control, Option, Shift, Command.
MAC_ORDER = {"Control": 0, "Alt": 1, "Shift": 2, "Primary": 3, "Super": 3, "Meta": 3}
KEY_NAMES = {"comma": ",", "period": ".", "slash": "/", "minus": "-", "plus": "+", "space": "Space", "Return": "Enter"}

TOKEN = re.compile(r"\{\{\s*key:([a-z0-9-]+)\s*\}\}")
TABLE_TOKEN = re.compile(r"\{\{\s*shortcuts-table\s*\}\}")

_shortcuts: dict[str, dict] = {}


def on_config(config):
    """Reads the shortcuts when the build starts, so that a mistake in the file stops the build."""
    _shortcuts.clear()
    for entry in yaml.safe_load(DATA.read_text(encoding="utf-8")):
        if entry["id"] in _shortcuts:
            raise PluginError(f"shortcuts.yml: the id {entry['id']!r} is used twice")
        _shortcuts[entry["id"]] = entry
    return config


def parse(accelerator: str) -> tuple[list[str], str]:
    """Splits `<Primary><Shift>s` into its modifiers and its key."""
    modifiers = re.findall(r"<([A-Za-z]+)>", accelerator)
    key = re.sub(r"<[A-Za-z]+>", "", accelerator)
    if not key:
        raise PluginError(f"shortcuts.yml: {accelerator!r} has no key")
    return modifiers, key


def parts_for(accelerator: str, system: str) -> list[str]:
    """The keys to press on one system, in order."""
    modifiers, key = parse(accelerator)
    names = MODIFIERS[system]
    unknown = [modifier for modifier in modifiers if modifier not in names]
    if unknown:
        raise PluginError(f"shortcuts.yml: unknown modifier {unknown[0]!r} in {accelerator!r}")
    shown = KEY_NAMES.get(key, key.upper() if len(key) == 1 else key)
    if system == "mac":
        modifiers = sorted(modifiers, key=lambda modifier: MAC_ORDER[modifier])
    return [names[modifier] for modifier in modifiers] + [shown]


def render_keys(parts: list[str], system: str) -> str:
    """One shortcut as the markup that the theme styles as keys. The Mac writes its symbols together."""
    separator = "" if system == "mac" else "<span>+</span>"
    # The theme styles some keys by their class, such as key-shift. A symbol has no name to use there.
    keys = separator.join(
        f'<kbd class="key-{re.sub("[^a-z0-9]", "", part.lower()) or "symbol"}">{html.escape(part)}</kbd>' for part in parts
    )
    return f'<span class="keys">{keys}</span>'


def accelerator_for(entry: dict, system: str) -> str:
    return (entry.get("os") or {}).get(system, entry["accelerator"])


def render(entry: dict) -> str:
    """All the versions of a shortcut, with the systems that share a version written once."""
    versions: dict[str, list[str]] = {}
    for system in SYSTEMS:
        versions.setdefault(render_keys(parts_for(accelerator_for(entry, system), system), system), []).append(system)
    return "".join(
        f'<span class="os-key" data-os-for="{" ".join(systems)}">{markup}</span>' for markup, systems in versions.items()
    )


def table() -> str:
    rows = ["| Action | Shortcut |", "| --- | --- |"]
    for entry in _shortcuts.values():
        rows.append(f"| **{entry['menu']}** > {entry['label']} | {render(entry)} |")
    return "\n".join(rows)


def on_page_markdown(markdown, page, config, files):
    def replace(match):
        shortcut = _shortcuts.get(match.group(1))
        if shortcut is None:
            raise PluginError(f"{page.file.src_path}: there is no shortcut called {match.group(1)!r} in shortcuts.yml")
        return render(shortcut)

    return TABLE_TOKEN.sub(lambda _: table(), TOKEN.sub(replace, markdown))
