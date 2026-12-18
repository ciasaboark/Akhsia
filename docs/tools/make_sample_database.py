#!/usr/bin/env python3
"""Writes the sample database that the tutorial uses: docs/pages/tutorial/files/sample-shop.sqlite.

The data describes a small, made-up shop, "Harbor Street Goods". It is generated from a fixed seed, so running this
again writes the same file. Usage (from the project root): python3 docs/tools/make_sample_database.py
"""

import random
import sqlite3
from datetime import date, timedelta
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "pages" / "tutorial" / "files" / "sample-shop.sqlite"

CUSTOMERS = [
    ("Birchwood Cafe", "Portland", "West"), ("Larkspur Books", "Seattle", "West"), ("Northgate Hardware", "Boise", "West"),
    ("Maple & Main Gifts", "Denver", "Mountain"), ("Red Barn Supply", "Billings", "Mountain"),
    ("Silverline Outfitters", "Salt Lake City", "Mountain"), ("Prairie Pantry", "Omaha", "Central"),
    ("Lakeshore Market", "Chicago", "Central"), ("Copper Kettle Kitchens", "Minneapolis", "Central"),
    ("Harvest Table", "Kansas City", "Central"), ("Old Town Mercantile", "Savannah", "South"),
    ("Magnolia Home", "Atlanta", "South"), ("Bayou Trading Co.", "New Orleans", "South"),
    ("Granite State Goods", "Concord", "East"), ("Tidewater Traders", "Boston", "East"),
    ("Hudson Valley Pantry", "Albany", "East"),
]

PRODUCTS = [
    ("Ceramic Mug", "Kitchen", 8.50), ("Cast Iron Skillet", "Kitchen", 34.00), ("Wooden Spoon Set", "Kitchen", 12.75),
    ("Linen Tea Towel", "Kitchen", 6.25), ("Wool Blanket", "Home", 64.00), ("Beeswax Candle", "Home", 11.00),
    ("Woven Basket", "Home", 22.50), ("Brass Door Hook", "Home", 9.75), ("Canvas Tote", "Outdoors", 18.00),
    ("Enamel Camp Mug", "Outdoors", 10.50), ("Trail Notebook", "Outdoors", 7.25), ("Pocket Knife", "Outdoors", 27.00),
]

STATUSES = ["shipped"] * 8 + ["processing", "cancelled"]

CARRIERS = ["UPS", "FedEx", "USPS", "DHL"]
SERVICES = ["Ground", "Express", "Priority"]
WAREHOUSES = ["Portland", "Chicago"]
SHIPMENTS = 50


def main() -> None:
    rng = random.Random(20260101)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.unlink(missing_ok=True)
    db = sqlite3.connect(OUT)
    db.executescript(
        """
        CREATE TABLE customers (id INTEGER PRIMARY KEY, name TEXT NOT NULL, city TEXT NOT NULL, region TEXT NOT NULL);
        CREATE TABLE products (id INTEGER PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL, unit_price REAL NOT NULL);
        CREATE TABLE orders (
            id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL REFERENCES customers(id),
            ordered_on TEXT NOT NULL, status TEXT NOT NULL);
        CREATE TABLE order_items (
            id INTEGER PRIMARY KEY, order_id INTEGER NOT NULL REFERENCES orders(id),
            product_id INTEGER NOT NULL REFERENCES products(id), quantity INTEGER NOT NULL);
        CREATE TABLE shipments (
            id INTEGER PRIMARY KEY, order_id INTEGER NOT NULL REFERENCES orders(id),
            shipped_on TEXT NOT NULL, delivered_on TEXT NOT NULL, carrier TEXT NOT NULL, service TEXT NOT NULL,
            origin TEXT NOT NULL, destination TEXT NOT NULL, region TEXT NOT NULL, packages INTEGER NOT NULL,
            weight_kg REAL NOT NULL, length_cm INTEGER NOT NULL, width_cm INTEGER NOT NULL,
            height_cm INTEGER NOT NULL, cost REAL NOT NULL);
        """
    )
    db.executemany("INSERT INTO customers (name, city, region) VALUES (?, ?, ?)", CUSTOMERS)
    db.executemany("INSERT INTO products (name, category, unit_price) VALUES (?, ?, ?)", PRODUCTS)
    day = date(2025, 1, 1)
    order_id = 0
    for _ in range(365):
        for _ in range(rng.choice([0, 0, 1, 1, 2])):
            order_id += 1
            customer = rng.randint(1, len(CUSTOMERS))
            db.execute("INSERT INTO orders VALUES (?, ?, ?, ?)", (order_id, customer, day.isoformat(), rng.choice(STATUSES)))
            for product in rng.sample(range(1, len(PRODUCTS) + 1), rng.randint(1, 4)):
                db.execute(
                    "INSERT INTO order_items (order_id, product_id, quantity) VALUES (?, ?, ?)",
                    (order_id, product, rng.randint(1, 12)),
                )
        day += timedelta(days=1)
    # The shipments have a generator of their own, so that adding them did not change the other tables.
    ship_rng = random.Random(20260102)
    rows = db.execute(
        "SELECT o.id, o.ordered_on, c.city, c.region FROM orders o JOIN customers c ON c.id = o.customer_id "
        "WHERE o.status = 'shipped' ORDER BY o.id LIMIT ?",
        (SHIPMENTS,),
    ).fetchall()
    for order, ordered_on, city, region in rows:
        shipped = date.fromisoformat(ordered_on) + timedelta(days=ship_rng.randint(1, 3))
        delivered = shipped + timedelta(days=ship_rng.randint(2, 6))
        packages = ship_rng.randint(1, 4)
        weight = round(packages * ship_rng.uniform(0.8, 6.5), 1)
        db.execute(
            "INSERT INTO shipments (order_id, shipped_on, delivered_on, carrier, service, origin, destination, region,"
            " packages, weight_kg, length_cm, width_cm, height_cm, cost) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (order, shipped.isoformat(), delivered.isoformat(), ship_rng.choice(CARRIERS), ship_rng.choice(SERVICES),
             ship_rng.choice(WAREHOUSES), city, region, packages, weight, ship_rng.randint(20, 60),
             ship_rng.randint(15, 40), ship_rng.randint(8, 30), round(6 + weight * ship_rng.uniform(1.1, 2.4), 2)),
        )
    db.commit()
    for table in ("customers", "products", "orders", "order_items", "shipments"):
        print(table, db.execute(f"SELECT count(*) FROM {table}").fetchone()[0])
    db.execute("VACUUM")
    db.close()
    print("wrote", OUT, OUT.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
