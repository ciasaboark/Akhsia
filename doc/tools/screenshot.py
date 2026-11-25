#!/usr/bin/env python3
"""Takes a documentation screenshot of what is on the screen of the private X session, on the dark teal backdrop.

The session is the one that tools/screenshot-session.sh starts: a compositor draws the windows with their rounded
corners and drop shadows, and the screen is read from Xvfb's own framebuffer file. The same still screen is captured
twice, over a white and over a black background, which tells how see-through each pixel is. The windows are then put on
the dark teal backdrop, with their shadows, and the result is cropped to the windows plus a margin.

Usage: screenshot.py SESSION_DIR OUT.png [--pad 56] [--crop X,Y,W,H]
  --crop limits the picture to a part of the screen, as the corners of a box in screen pixels, before the margin is added.
"""

import argparse
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image

BACKDROP = (11, 74, 82)  # the dark teal behind the windows in the documentation (the color of the site header)
SETTLE = 1.6  # seconds the compositor is given to repaint after the background changes


def background(session: Path, colour: str) -> None:
    subprocess.run(["feh", "--no-fehbg", "--bg-fill", str(session / f"{colour}.png")], check=True, env={"DISPLAY": ":95", "PATH": "/usr/bin:/bin"})
    time.sleep(SETTLE)


def read_screen(session: Path) -> np.ndarray:
    converted = session / "screen.png"
    subprocess.run(["convert", f"xwd:{session / 'fb' / 'Xvfb_screen0'}", str(converted)], check=True)
    return np.asarray(Image.open(converted).convert("RGB"), dtype=np.float64)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("session", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--pad", type=int, default=56)
    parser.add_argument("--crop", type=str, default=None)
    args = parser.parse_args()

    background(args.session, "white")
    white = read_screen(args.session)
    background(args.session, "black")
    black = read_screen(args.session)
    background(args.session, "white")

    alpha = np.clip(1.0 - (white - black).mean(axis=2) / 255.0, 0, 1)
    with np.errstate(divide="ignore", invalid="ignore"):
        colour = np.where(alpha[..., None] > 1e-3, black / alpha[..., None], 0)
    rgba = np.dstack([np.clip(colour, 0, 255), alpha * 255]).astype(np.uint8)
    picture = Image.fromarray(rgba, "RGBA")
    if args.crop:
        x, y, w, h = (int(v) for v in args.crop.split(","))
        picture = picture.crop((x, y, x + w, y + h))
        alpha = alpha[y : y + h, x : x + w]
    solid = np.where(alpha > 0.9)
    if solid[0].size == 0:
        sys.exit("nothing solid on the screen")
    left, right, top, bottom = solid[1].min(), solid[1].max() + 1, solid[0].min(), solid[0].max() + 1
    box = (max(left - args.pad, 0), max(top - args.pad, 0), min(right + args.pad, picture.width), min(bottom + args.pad, picture.height))
    backdrop = Image.new("RGBA", picture.size, BACKDROP + (255,))
    Image.alpha_composite(backdrop, picture).crop(box).convert("RGB").save(args.out, optimize=True)
    print(f"{args.out}: {box[2] - box[0]}x{box[3] - box[1]}")


if __name__ == "__main__":
    main()
