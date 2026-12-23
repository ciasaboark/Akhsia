#!/usr/bin/env python3
"""Writes the sample database the screenshots of the features page are taken from: two years of orders for Larkspur
Supply Co., a made-up outdoor-gear wholesaler, across five regions and five product categories. The data is the same
every time, so the screenshots can be taken again. Usage: make_showcase_database.py OUT.sqlite
"""
import math
import random
import sqlite3
import sys
from datetime import date, timedelta
from pathlib import Path

REGIONS = ["Northeast", "Southeast", "Midwest", "Southwest", "West"]
REGION_WEIGHT = [1.25, 0.95, 1.0, 0.8, 1.35]
PRODUCTS = {
    "Camping": [("Ridgeline 2P Tent", 289.0), ("Summit Down Bag", 219.0), ("Trailhead Camp Stove", 74.0),
                ("Basecamp Lantern", 39.0), ("Canyon Folding Chair", 54.0)],
    "Climbing": [("Granite Harness", 89.0), ("Crux Rope 60 m", 199.0), ("Alpine Quickdraws", 129.0),
                 ("Boulder Chalk Bag", 24.0)],
    "Footwear": [("Switchback Boot", 179.0), ("Riverstone Runner", 139.0), ("Talus Approach Shoe", 149.0),
                 ("Meadow Camp Sandal", 59.0)],
    "Apparel": [("Stormfront Rain Shell", 169.0), ("Fireside Fleece", 79.0), ("Driftwood Pant", 69.0),
                ("Wayfarer Merino Tee", 49.0), ("Sierra Parka", 229.0)],
    "Accessories": [("Ascent 35 L Pack", 139.0), ("Trekking Poles", 89.0), ("Headlamp 400", 44.0),
                    ("Insulated Bottle", 29.0), ("Compass Navigator", 34.0)],
}
CATEGORY_SEASON = {  # peak month (1-12) and how strong the season is
    "Camping": (6, 0.45), "Climbing": (7, 0.3), "Footwear": (5, 0.2), "Apparel": (11, 0.4), "Accessories": (8, 0.15),
}
FIRST = ["Avery", "Jordan", "Morgan", "Riley", "Casey", "Quinn", "Harper", "Rowan", "Emerson", "Sawyer", "Reese",
         "Finley", "Dakota", "Hayden", "Parker", "Sage", "Elliot", "Marlow", "Kendall", "Lennox"]
STORES = ["Outfitters", "Trading Post", "Gear Co.", "Mountain Shop", "Adventure Supply", "Trail House", "Outdoors"]
TOWNS = {"Northeast": ["Burlington", "Portland", "Albany", "Concord"], "Southeast": ["Asheville", "Savannah", "Knoxville"],
         "Midwest": ["Madison", "Duluth", "Ann Arbor", "Boulder Creek"], "Southwest": ["Flagstaff", "Santa Fe", "Moab"],
         "West": ["Bend", "Bozeman", "Truckee", "Olympia", "Missoula"]}


def main(out: Path) -> None:
    rng = random.Random(20261222)
    out.unlink(missing_ok=True)
    db = sqlite3.connect(out)
    db.executescript("""
        CREATE TABLE regions (id INTEGER PRIMARY KEY, name TEXT NOT NULL, manager TEXT NOT NULL);
        CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
        CREATE TABLE products (id INTEGER PRIMARY KEY, category_id INTEGER NOT NULL REFERENCES categories(id),
                               sku TEXT NOT NULL, name TEXT NOT NULL, unit_price REAL NOT NULL);
        CREATE TABLE customers (id INTEGER PRIMARY KEY, name TEXT NOT NULL, city TEXT NOT NULL,
                                region_id INTEGER NOT NULL REFERENCES regions(id), since DATE NOT NULL);
        CREATE TABLE orders (id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL REFERENCES customers(id),
                             ordered_on DATE NOT NULL, status TEXT NOT NULL);
        CREATE TABLE order_items (id INTEGER PRIMARY KEY, order_id INTEGER NOT NULL REFERENCES orders(id),
                                  product_id INTEGER NOT NULL REFERENCES products(id), quantity INTEGER NOT NULL,
                                  unit_price REAL NOT NULL, discount REAL NOT NULL DEFAULT 0);
        CREATE TABLE sales_targets (year INTEGER NOT NULL, region_id INTEGER NOT NULL REFERENCES regions(id),
                                    target REAL NOT NULL, PRIMARY KEY (year, region_id));
    """)
    managers = ["Dana Whitfield", "Marcus Bell", "Priya Raman", "Luis Ortega", "Hannah Cole"]
    db.executemany("INSERT INTO regions VALUES (?, ?, ?)", [(i + 1, r, managers[i]) for i, r in enumerate(REGIONS)])
    products = []
    for c, (category, items) in enumerate(PRODUCTS.items(), start=1):
        db.execute("INSERT INTO categories VALUES (?, ?)", (c, category))
        for name, price in items:
            products.append((len(products) + 1, c, category, name, price))
            db.execute("INSERT INTO products VALUES (?, ?, ?, ?, ?)",
                       (len(products), c, f"LS-{c}{len(products):03d}", name, price))
    customers = []
    for region_id, region in enumerate(REGIONS, start=1):
        for _ in range(int(18 * REGION_WEIGHT[region_id - 1])):
            name = f"{rng.choice(FIRST)}'s {rng.choice(STORES)}" if rng.random() < 0.4 else f"{rng.choice(TOWNS[region])} {rng.choice(STORES)}"
            customers.append((len(customers) + 1, name, rng.choice(TOWNS[region]), region_id))
    for cid, name, city, region_id in customers:
        since = date(2019, 1, 1) + timedelta(days=rng.randrange(0, 2000))
        db.execute("INSERT INTO customers VALUES (?, ?, ?, ?, ?)", (cid, name, city, region_id, since.isoformat()))

    day, last, order_id, item_id = date(2025, 1, 1), date(2026, 12, 31), 0, 0
    while day <= last:
        growth = 1.0 + 0.14 * ((day - date(2025, 1, 1)).days / 365.0)
        for _ in range(max(0, int(rng.gauss(9 * growth, 2.5)))):
            cid, _, _, region_id = rng.choice(customers)
            if rng.random() > REGION_WEIGHT[region_id - 1] / 1.35:
                continue
            order_id += 1
            status = "cancelled" if rng.random() < 0.03 else ("open" if (last - day).days < 6 else "shipped")
            db.execute("INSERT INTO orders VALUES (?, ?, ?, ?)", (order_id, cid, day.isoformat(), status))
            for _ in range(rng.choice([1, 1, 2, 2, 3, 4])):
                pid, _, category, _, price = rng.choice(products)
                peak, strength = CATEGORY_SEASON[category]
                season = 1.0 + strength * math.cos((day.month - peak) / 12.0 * 2 * math.pi)
                quantity = max(1, int(rng.gauss(6 * season, 2.5)))
                item_id += 1
                db.execute("INSERT INTO order_items VALUES (?, ?, ?, ?, ?, ?)",
                           (item_id, order_id, pid, quantity, price, rng.choice([0, 0, 0, 0.05, 0.1])))
        day += timedelta(days=1)
    db.commit()
    # Targets a little above what each region sold, so most regions are close to theirs.
    for year in (2025, 2026):
        for region_id in range(1, 6):
            (sold,) = db.execute("""SELECT SUM(i.quantity * i.unit_price * (1 - i.discount)) FROM order_items i
                JOIN orders o ON o.id = i.order_id JOIN customers c ON c.id = o.customer_id
                WHERE c.region_id = ? AND strftime('%Y', o.ordered_on) = ? AND o.status <> 'cancelled'""",
                (region_id, str(year))).fetchone()
            db.execute("INSERT INTO sales_targets VALUES (?, ?, ?)",
                       (year, region_id, round(sold * rng.uniform(0.93, 1.06), -3)))
    db.commit()
    db.execute("VACUUM")
    db.close()


if __name__ == "__main__":
    main(Path(sys.argv[1]))
