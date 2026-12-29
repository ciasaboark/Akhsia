#!/usr/bin/env python3
"""Turns the features page's raw captures into the images the page shows.

Usage: prepare_images.py SHOTS_FOLDER OUT_FOLDER

SHOTS_FOLDER holds the PNG captures named below (see README.md for how they are taken). Each image is written to
OUT_FOLDER as WebP. Window captures keep their transparent corners and shadow; the close-ups of the exported page are
cut from export-pdf-page.png, the PDF rendered at 160 dpi.
"""
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

# Captures used as they are: name in SHOTS_FOLDER -> name on the site.
AS_IS = {
    "dashboard.png": "report-window",
    "connections.png": "connections",
    "sql-editor.png": "sql-editor",
    "prompt-editor.png": "prompt-editor",
    "page-editor.png": "page-editor",
    "chart-types.png": "chart-types",
    "chart-series-data.png": "chart-series",
    "templates.png": "templates",
    "schedules.png": "schedules",
    "schedule-editor.png": "schedule-editor",
    "assistant.png": "assistant",
    "ai-tools.png": "assistant-tools",
}

# Export dialog captures, whose last text field (the folder they would save to) is taken out.
EXPORT_DIALOGS = {
    "export-pdf-raw.png": "export-pdf",
    "export-xlsx-raw.png": "export-xlsx",
    "export-csv-raw.png": "export-csv",
}

# Regions of other captures: name -> (source, (left, top, right, bottom)).
CROPS = {
    # The report's prompt, asked before the page fills in.
    "prompt-run": ("prompt-dialog.png", (290, 262, 1040, 850)),
    # The exported page: the whole of it, then its charts close up.
    "export-page": ("export-pdf-page.png", None),
    "chart-trend": ("export-pdf-page.png", (70, 215, 1690, 690)),
    "chart-breakdown": ("export-pdf-page.png", (70, 755, 1690, 1250)),
    # The assistant's request to read data, from the side panel.
    "assistant-approval": ("assistant-approval.png", (962, 128, 1440, 540)),
}


def drop_last_field(image: Image.Image) -> Image.Image:
    """Removes the last grey text field of a dialog, with the space above it, so the rest closes up."""
    width, height = image.size
    x = 420  # inside both text fields at the bottom of the export dialog
    runs, start = [], None
    for y in range(height):
        r, g, b, a = image.getpixel((x, y))
        grey = a > 200 and 222 <= r <= 236 and abs(r - g) < 4 and abs(g - b) < 4
        if grey and start is None:
            start = y
        elif not grey and start is not None:
            if y - start > 20:
                runs.append((start, y))
            start = None
    if len(runs) < 2:
        raise SystemExit("could not find the two text fields at the bottom of the export dialog")
    cut_from, cut_to = runs[-2][1], runs[-1][1]
    out = Image.new("RGBA", (width, height - (cut_to - cut_from)))
    out.paste(image.crop((0, 0, width, cut_from)), (0, 0))
    out.paste(image.crop((0, cut_to, width, height)), (0, cut_from))
    return out


def save_webp(image: Image.Image, path: Path) -> None:
    """Writes lossy WebP with a lossless alpha channel, which keeps window shadows clean."""
    with tempfile.TemporaryDirectory() as work:
        png = Path(work) / "in.png"
        image.save(png)
        subprocess.run(["cwebp", "-quiet", "-q", "88", "-alpha_q", "100", "-m", "6", str(png), "-o", str(path)], check=True)
    print(f"{path.name}: {image.size[0]}x{image.size[1]}, {path.stat().st_size // 1024} KB")


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    shots, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    for source, name in AS_IS.items():
        save_webp(Image.open(shots / source).convert("RGBA"), out / f"{name}.webp")
    for source, name in EXPORT_DIALOGS.items():
        save_webp(drop_last_field(Image.open(shots / source).convert("RGBA")), out / f"{name}.webp")
    for name, (source, box) in CROPS.items():
        image = Image.open(shots / source).convert("RGBA")
        save_webp(image.crop(box) if box else image, out / f"{name}.webp")


if __name__ == "__main__":
    main()
