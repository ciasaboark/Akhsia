#!/usr/bin/env python3
"""Cuts the three system icons (Windows, Apple, Linux) out of tools/os-icons-source.png.

Each icon is written to pages/assets/ as a square PNG that is black where the icon is solid and transparent elsewhere.
The stylesheet uses it as a mask, so that the icon takes the colour of the text around it, in the light and the dark
theme alike. The white of the penguin's belly becomes transparent.

Usage (from the project root): python3 docs/tools/extract_os_icons.py
"""

from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "os-icons-source.png"
OUT = HERE.parent / "pages" / "assets"
NAMES = ["os-windows.png", "os-macos.png", "os-linux.png"]  # left to right in the source
SIZE = 128  # pixels on a side, plenty for an icon that is shown at about 16
PADDING = 0.06  # the empty border around the icon, as a share of its size


MERGE_GAP = 100  # columns: panes closer than this belong to one icon (the Windows logo is four panes)


def column_runs(solid: np.ndarray) -> list[tuple[int, int]]:
    """The ranges of columns that hold part of an icon."""
    runs, start = [], None
    for x, has in enumerate(solid.any(axis=0)):
        if has and start is None:
            start = x
        if not has and start is not None:
            runs.append((start, x))
            start = None
    if start is not None:
        runs.append((start, solid.shape[1]))
    merged: list[tuple[int, int]] = []
    for left, right in runs:
        if merged and left - merged[-1][1] < MERGE_GAP:
            merged[-1] = (merged[-1][0], right)
        else:
            merged.append((left, right))
    return merged


def main() -> None:
    source = Image.open(SOURCE).convert("RGBA")
    rgba = np.asarray(source, dtype=np.float64)
    opacity = rgba[..., 3] / 255.0
    darkness = 1.0 - rgba[..., :3].mean(axis=2) / 255.0
    mask = opacity * darkness  # 1 where the icon is black, 0 where it is white or empty
    runs = column_runs(opacity > 0.5)
    if len(runs) != len(NAMES):
        raise SystemExit(f"expected {len(NAMES)} icons, found {len(runs)}: {runs}")
    OUT.mkdir(parents=True, exist_ok=True)
    for (left, right), name in zip(runs, NAMES):
        part = mask[:, left:right]
        rows = np.where((opacity[:, left:right] > 0.5).any(axis=1))[0]
        part = part[rows.min() : rows.max() + 1]
        side = int(max(part.shape) * (1 + 2 * PADDING))
        canvas = np.zeros((side, side))
        top, start = (side - part.shape[0]) // 2, (side - part.shape[1]) // 2
        canvas[top : top + part.shape[0], start : start + part.shape[1]] = part
        alpha = Image.fromarray((canvas * 255).astype(np.uint8), "L").resize((SIZE, SIZE), Image.LANCZOS)
        icon = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
        icon.putalpha(alpha)
        icon.save(OUT / name, optimize=True)
        print(f"{name}: columns {left}-{right}, {SIZE}x{SIZE}")


if __name__ == "__main__":
    main()
