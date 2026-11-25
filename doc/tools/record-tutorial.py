#!/usr/bin/env python3
"""Records the screenshots of the tutorial by driving the real application in the private screenshot session.

Needs the session from tools/screenshot-session.sh, with the application started by the run-app.sh it leaves behind.
The positions of the buttons are those of the application at the session's screen size, so this has to be updated when
the layout of the windows changes. Usage: record-tutorial.py SESSION_DIR OUTPUT_DIR
"""

import os
import subprocess
import sys
import time
from pathlib import Path

SESSION = Path(sys.argv[1])
OUT = Path(sys.argv[2])
HERE = Path(__file__).resolve().parent
ENV = {**os.environ, "DISPLAY": ":95"}

QUERY = [
    "SELECT strftime('%Y-%m', o.ordered_on) AS month,",
    "COUNT(DISTINCT o.id) AS orders,",
    "ROUND(SUM(i.quantity * p.unit_price), 2) AS sales",
    "FROM orders o",
    "JOIN order_items i ON i.order_id = o.id",
    "JOIN products p ON p.id = i.product_id",
    "WHERE o.status <> 'cancelled'",
    "GROUP BY month",
    "ORDER BY month",
]


def x(*args):
    subprocess.run(["xdotool", *map(str, args)], env=ENV, check=True)


def click(px, py, wait=1.5):
    x("mousemove", px, py, "click", 1)
    time.sleep(wait)


def park():
    x("mousemove", 1595, 995)


def type_text(text):
    x("type", "--delay", 14, text)


def main_window():
    """The id and the position of the main window of the application: the largest visible window with its name."""
    out = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "Ak.?sia"], env=ENV, capture_output=True, text=True).stdout.split()
    best = None
    for window in out:
        geometry = subprocess.run(["xdotool", "getwindowgeometry", window], env=ENV, capture_output=True, text=True).stdout
        position = geometry.split("Position:")[1].split("(")[0].strip()
        width, height = (int(v) for v in geometry.split("Geometry:")[1].strip().split("x"))
        if best is None or width * height > best[3]:
            best = (window, *(int(v) for v in position.split(",")), width * height)
    return best


def shot(name, crop=None, pad=56, alone=False):
    """Takes the screenshot. With `alone`, the main window is hidden for a moment, so that a dialog or a second window
    is shown by itself on the backdrop, with its shadow."""
    park()
    time.sleep(0.6)
    hidden = main_window() if alone else None
    if hidden:
        x("windowunmap", hidden[0])
        time.sleep(1.2)
    command = [sys.executable, str(HERE / "screenshot.py"), str(SESSION), str(OUT / f"{name}.png"), "--pad", str(pad)]
    if crop:
        command += ["--crop", crop]
    subprocess.run(command, check=True, env=ENV)
    if hidden:
        x("windowmap", hidden[0])
        time.sleep(1.5)
        # The window manager may put the window somewhere else when it comes back, and the buttons would move with it.
        x("windowmove", hidden[0], hidden[1], hidden[2])
        time.sleep(1.0)
        again = main_window()
        if again and again[1:3] != hidden[1:3]:
            print(f"warning: the main window is at {again[1:3]}, not {hidden[1:3]}", file=sys.stderr)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    time.sleep(2)
    shot("01-start-page")

    # 1. Connect to the sample database.
    click(521, 672, 3)                      # Add Connection
    click(275, 98, 3)                       # + in the list of connections
    click(626, 237); type_text("Sample Shop")
    click(626, 292); type_text("Orders for the tutorial")
    click(846, 387, 3)                      # Browse
    x("key", "ctrl+l"); time.sleep(0.5); type_text("/tmp/Documents/sample-shop.sqlite"); time.sleep(0.5)
    x("key", "Return"); time.sleep(3)
    shot("02-add-connection", alone=True)
    click(849, 73, 3)                       # Create Connection
    shot("03-connection-created", alone=True)
    click(906, 715, 3)                      # Test Connection
    shot("04-connection-valid", alone=True)
    click(764, 217)                         # Close the result
    click(43, 42, 2)                        # Close Manage Connections

    # 2. Create the report.
    click(798, 672, 3)                      # Create Report
    x("key", "ctrl+a"); type_text("Monthly Sales")
    click(798, 311); type_text("Harbor Street Goods")
    click(798, 560); type_text("Sales for each month, without the cancelled orders.")
    shot("05-report-info", alone=True)
    click(459, 179, 2)                      # Query tab
    click(752, 223, 1.5); x("key", "Down"); time.sleep(0.4); x("key", "Return"); time.sleep(1.5)
    click(900, 330, 1)
    # The query is pasted: typing its line breaks would let the editor's suggestions swallow some of them.
    subprocess.run(["xclip", "-selection", "clipboard"], input="\n".join(QUERY).encode(), env=ENV, check=True)
    time.sleep(0.5)
    x("key", "ctrl+v")
    time.sleep(2)
    shot("06-report-query", alone=True)
    click(1179, 129, 7)                     # Create Report

    # 3. The table layout.
    shot("07-table-layout")

    # 4. The page layout.
    x("key", "alt+2"); time.sleep(4)
    shot("08-page-layout-start")
    click(581, 500, 1.5)                    # US Letter, portrait
    click(1058, 711, 5)                     # Add Page Set
    shot("09-page-set")
    click(1299, 782, 5)                     # Edit Page Set
    shot("10-page-editor")
    click(131, 173, 3)                      # Leave the editor

    # 5. Export.
    x("key", "ctrl+e"); time.sleep(3)
    click(1054, 109, 1)                     # not to reveal the file in a file manager
    shot("11-export", alone=True)
    click(1158, 109, 6)                     # Export


if __name__ == "__main__":
    main()
