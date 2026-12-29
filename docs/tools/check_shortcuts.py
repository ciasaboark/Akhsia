#!/usr/bin/env python3
"""Checks that docs/data/shortcuts.yml lists the same keyboard shortcuts as the application.

Reads the `set_accels_for_action("app.accel-...", &["..."])` calls in src/app.rs. Exits with 1, and says what differs,
when a shortcut is missing from the file, is only in the file, or is written differently.

Usage: python3 docs/tools/check_shortcuts.py
"""

import re
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "src" / "app.rs"
DATA = ROOT / "docs" / "data" / "shortcuts.yml"

CALL = re.compile(r'set_accels_for_action\(\s*"app\.([a-z0-9-]+)"\s*,\s*&\[\s*"([^"]+)"\s*\]\s*\)')


def in_application() -> dict[str, str]:
    return {action: accelerator for action, accelerator in CALL.findall(APP.read_text(encoding="utf-8"))}


def in_documentation() -> dict[str, str]:
    return {entry["action"]: entry["accelerator"] for entry in yaml.safe_load(DATA.read_text(encoding="utf-8"))}


def problems() -> list[str]:
    app, docs = in_application(), in_documentation()
    found = []
    for action in sorted(app.keys() - docs.keys()):
        found.append(f"{action} ({app[action]}) is in the application but not in shortcuts.yml")
    for action in sorted(docs.keys() - app.keys()):
        found.append(f"{action} is in shortcuts.yml but not in the application")
    for action in sorted(app.keys() & docs.keys()):
        if app[action] != docs[action]:
            found.append(f"{action}: the application has {app[action]}, shortcuts.yml has {docs[action]}")
    return found


if __name__ == "__main__":
    found = problems()
    for line in found:
        print(line)
    print("shortcuts.yml matches the application." if not found else f"{len(found)} difference(s).")
    sys.exit(1 if found else 0)
