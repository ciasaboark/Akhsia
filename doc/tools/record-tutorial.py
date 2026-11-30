#!/usr/bin/env python3
"""Records the screenshots of the tutorial by driving the real application in the private screenshot session.

Needs the session from tools/screenshot-session.sh, with the application started by the run-app.sh it leaves behind.
The positions of the buttons are those of the application at the session's screen size, so this has to be updated when
the layout of the windows changes. Usage: record-tutorial.py SESSION_DIR OUTPUT_DIR [STAGE ...]
The stages run in order, and each continues from where the one before it stopped. With none named, all of them run.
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


def drag(x1, y1, x2, y2):
    x("mousemove", x1, y1); x("mousedown", 1); time.sleep(0.3)
    for step in range(1, 6):
        x("mousemove", x1 + (x2 - x1) * step // 5, y1 + (y2 - y1) * step // 5); time.sleep(0.2)
    x("mouseup", 1); time.sleep(3)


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


def connect():
    """Step 1: connect to the sample database."""
    time.sleep(2)
    # The buttons are at fixed places, so the window has to be where they were found.
    window = main_window()
    x("windowmove", window[0], 74, 16)   # the window manager adds 25 pixels of frame
    time.sleep(1.5)
    shot("01-start-page")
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


def create_report():
    """Steps 2 and 3: create the report, and look at its results."""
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
    shot("07-table-layout")


def pick(px, py, downs):
    """Opens a dropdown and chooses an entry with the keyboard: the lists swallow clicks in the private session."""
    click(px, py, 1.5)
    for _ in range(downs):
        x("key", "Down"); time.sleep(0.3)
    x("key", "Return"); time.sleep(1.5)


def add_prompt():
    """Step 4: add a date prompt and use it in the query."""
    x("key", "ctrl+shift+e"); time.sleep(3)
    click(537, 179, 2)                      # Prompts tab
    click(784, 222, 2.5)                    # +
    type_text("start_date")
    click(800, 312); type_text("Show sales from this date")
    pick(948, 243, 2)                       # Data Type: Date
    click(770, 535); type_text("2025-03-01")
    shot("09-new-prompt", alone=True)
    click(1037, 166, 2.5)                   # Create Prompt
    shot("08-prompts-tab", alone=True)
    click(459, 179, 2)                      # Query tab
    click(1000, 366); x("key", "End"); type_text(" AND o.ordered_on >= ")
    click(1102, 223, 2); click(1103, 277, 2)  # Insert Prompt > start_date
    shot("10-prompt-in-query", alone=True)  # the bottom of this one is cropped by hand: the editor's check does not know ??prompts??
    click(1176, 129, 6)                     # Apply Changes
    shot("11-report-prompts", alone=True)
    click(987, 310, 6)                      # Run Report
    shot("12-filtered-table")


def page_layout():
    """Step 5: the first page set, from a template."""
    x("key", "alt+2"); time.sleep(4)
    shot("13-page-layout-start")
    click(581, 500, 1.5)                    # US Letter, portrait
    click(1058, 711, 5)                     # Add Page Set
    shot("14-page-set")
    click(1299, 782, 5)                     # Edit Page Set
    shot("15-page-editor")
    click(131, 173, 3)                      # Leave the editor
    click(164, 172, 3)                      # Page sets


def chart():
    """Step 6: a second page set with a chart, moved to the front."""
    click(272, 172, 3)                      # Add Page Set
    click(1017, 302, 2.5)                   # Start with a blank page
    pick(636, 350, 2)                       # Letter
    shot("21-new-page-set", alone=True)
    click(1072, 207, 4)                     # Add Page Set
    click(466, 370, 2)                      # select Page Set 2
    click(1299, 782, 4)                     # Edit Page Set
    click(340, 229, 1.5); click(320, 632, 3)  # + > Chart
    click(1372, 284, 2)
    shot("22-chart-type")
    for _ in range(3):
        x("key", "Down"); time.sleep(0.3)
    x("key", "Return"); time.sleep(3)       # Bar Chart
    click(1450, 344, 3)                     # Series: Add
    click(790, 314, 0.5); type_text("Sales")
    click(990, 468, 1.5); x("key", "Down"); time.sleep(0.3); x("key", "Return"); time.sleep(2)  # Query 1
    click(800, 197, 3)                      # Data tab
    click(1054, 471, 1.5); click(1040, 596, 2)  # Y axis: sales (the X axis starts as month)
    shot("23-add-series", alone=True)
    click(1080, 149, 5)                     # Add Series
    drag(826, 494, 976, 640)                # make the chart bigger
    click(340, 229, 1.5); click(338, 328, 3)  # + > Report Title
    click(340, 229, 1.5); click(316, 290, 3)  # + > Text
    click(1456, 327, 2); type_text("Sales for each month since the start of the fiscal year."); x("key", "Return"); time.sleep(2)
    drag(600, 309, 600, 680)
    shot("24-chart-page")
    add_image()
    for py, value in ((445, "4.0"), (500, "0.52"), (278, "2.25"), (333, "0.55")):
        field(py, value)                    # width, height, X, Y
    click(420, 650, 2)
    shot("25-chart-page-logo")
    click(131, 173, 3); click(164, 172, 3)  # leave the editor, back to the page sets
    drag(466, 370, 150, 370)                # Page Set 2 to the front
    shot("26-page-set-order")


def paste(text):
    """The file chooser completes a typed path in a way that garbles it, so the path is pasted."""
    subprocess.run(["xclip", "-selection", "clipboard"], input=text.encode(), env=ENV, check=True)
    x("key", "ctrl+a"); x("key", "ctrl+v"); time.sleep(1)


def field(py, value):
    """Types a number into one of the boxes of the settings on the right."""
    x("mousemove", 1375, py, "click", "--repeat", 3, 1); x("key", "ctrl+a"); type_text(value); x("key", "Tab"); time.sleep(1)


def add_image(first=False):
    """Adds the logo to the page that is open in the editor. The first time, the two windows of the image are recorded."""
    click(345, 229, 1.5); click(323, 518, 3)            # + > Image
    click(1431, 366, 3); x("key", "ctrl+l"); time.sleep(0.5); paste("/tmp/Documents/harbor-street-goods-logo.png")
    x("key", "Return"); time.sleep(4)
    if first:
        shot("16-image-source", alone=True)
    click(1239, 193, 4)                                 # Next
    if first:
        shot("17-image-size", alone=True)
    click(1219, 193, 4)                                 # Add Image
    x("mousemove", 1318, 600)
    for _ in range(6):
        x("click", 5); time.sleep(0.12)                 # scroll the settings to Alignment and Size


def logo_and_style():
    """Step 5, second half: the logo, the position of the date, the style of the table. Needs the logo in /tmp/Documents."""
    click(1299, 782, 4)                                 # Edit Page Set (the table page)
    add_image(first=True)
    for py, value in ((445, "2.4"), (500, "0.32"), (278, "5.1"), (333, "0.95")):
        field(py, value)                                # width, height, X, Y
    click(215, 559, 2.5); field(771, "1.35")            # Current Date: Y
    click(225, 352, 2.5)                                # Header: month
    x("mousemove", 1318, 500)
    for _ in range(6):
        x("click", 5); time.sleep(0.12)
    for button, value in ((601, (7, 28, 53)), (543, (255, 255, 255))):
        click(1439, button, 2.5)                        # Background color, then Font color
        for py, v in zip((387, 427, 467), value):
            x("mousemove", 815, py, "click", 1); x("key", "ctrl+a"); type_text(str(v)); x("key", "Tab"); time.sleep(0.5)
        click(1092, 244, 2)                             # Select
    shot("18-table-header")
    click(1318, 784, 2)                                 # Apply Style to Whole Header
    click(200, 323, 2.5)                                # Query Table
    x("mousemove", 1318, 500)
    for _ in range(12):
        x("click", 5); time.sleep(0.12)
    click(1425, 515, 1.5); click(1425, 570, 1.5)        # Outer, Between columns
    shot("19-table-borders")
    click(420, 650, 2)
    shot("20-first-page-logo")
    click(131, 173, 3); click(164, 172, 3)


def save_template():
    """Step 10: Save As Template on the page set with the table, and the list of templates."""
    click(466, 370, 2); click(1299, 824, 3)             # select the table page, Save As Template
    click(1045, 227); x("key", "ctrl+a"); type_text("Harbor Street Goods table")
    click(1045, 335); type_text("A table of query results under the company logo.")
    click(1167, 143, 1)                                 # not to reveal the file
    shot("38-save-template", alone=True)
    click(1270, 143, 4)                                 # Save
    click(272, 172, 3)                                  # Add Page Set
    shot("39-template-chooser", alone=True)
    click(504, 152, 2)                                  # Cancel


def shipments():
    """Step 7: a second query, and a page set whose table spans two pages down and two sheets across."""
    click(406, 90, 1); click(277, 158, 3.5)             # Report > Edit Report
    click(459, 179, 2); click(569, 223, 2.5)            # Query tab, +
    click(900, 330); type_text("SELECT * FROM shipments ORDER BY id "); time.sleep(1.5)
    # The trailing space closes the editor's suggestions, which would otherwise be in the picture.
    shot("27-new-query", alone=True)
    click(1176, 129, 6); click(987, 310, 6)             # Apply Changes, Run Report
    click(272, 172, 3); click(1017, 247, 2.5)           # Add Page Set, Start with a blank page
    pick(636, 295, 2); click(1072, 152, 4)              # Letter, Add Page Set
    click(715, 370, 2); click(1299, 782, 4)             # select Page Set 3, Edit Page Set
    click(340, 229, 1.5); click(340, 594, 3)            # + > Query Table
    pick(1395, 327, 2)                                  # Query 2
    for py, value in ((568, "0.5"), (735, "9.5")):
        field(py, value)                                # Y, height (the table starts 0.5 from the top, 5 inches tall)
    click(340, 229, 1.5); click(345, 404, 3)            # + > Page Number
    click(420, 650, 2)
    shot("28-shipments-editor")
    click(131, 173, 4); click(546, 173, 2.5)            # leave the editor, fit the page
    shot("29-shipments-pages")
    click(164, 172, 3)                                  # Page sets
    shot("30-three-page-sets")


def export():
    """Step 7: the PDF. The picture of the result is made from the PDF with pdftoppm."""
    x("key", "ctrl+e"); time.sleep(3)
    click(1054, 109, 1)                     # not to reveal the file in a file manager
    shot("31-export", alone=True)
    click(1158, 109, 7)                     # Export


def save():
    """Step 8: save the report."""
    x("key", "ctrl+s"); time.sleep(4)
    x("key", "ctrl+a"); type_text("/tmp/Documents/Monthly Sales.akh"); x("key", "Return"); time.sleep(4)


def schedule():
    """Step 9: a schedule. The windows are not where they were when the buttons were found, so look at the first picture.

    The main window is hidden for the whole step, so that it does not come back on top of the schedule windows."""
    window = main_window()
    click(406, 90, 1); click(436, 126, 3)   # Schedule > Scheduled Jobs
    click(1027, 199, 3)                     # New Schedule
    click(545, 201, 0.5); type_text("Monthly sales PDF")
    click(755, 268, 3)                      # Choose Report
    x("key", "ctrl+l"); time.sleep(0.5); type_text("/tmp/Documents/Monthly Sales.akh"); time.sleep(0.5); x("key", "Return"); time.sleep(4)
    shot("33-schedule-report", alone=True)
    click(812, 339, 3)                      # Set prompt parameters
    shot("34-schedule-prompt", alone=True)
    click(774, 253, 2)                      # Done
    x("windowunmap", window[0]); time.sleep(1.5)
    click(545, 128, 2.5)                    # Schedule tab
    click(816, 322); click(341, 364)        # None, then Monday
    click(520, 446, 0.5); x("key", "ctrl+a"); type_text("08:00"); x("key", "Tab"); time.sleep(2)
    shot("35-schedule-when")
    click(668, 128, 2)                      # Output tab
    pick(763, 298, 2)                       # PDF
    click(770, 450, 1); x("key", "ctrl+a"); type_text("/tmp/Documents"); x("key", "Return"); time.sleep(1.5)
    shot("36-schedule-output")
    click(854, 80, 3)                       # Save Schedule
    click(922, 520, 14)                     # Run Now
    shot("37-scheduled-jobs")
    x("windowmap", window[0])


STAGES = {"connect": connect, "create-report": create_report, "add-prompt": add_prompt, "page-layout": page_layout,
          "logo-and-style": logo_and_style, "chart": chart, "shipments": shipments, "export": export, "save": save,
          "schedule": schedule, "save-template": save_template}


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[3:] or STAGES:
        STAGES[name]()


if __name__ == "__main__":
    main()
