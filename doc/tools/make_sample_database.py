#!/usr/bin/env python3
"""Writes the sample database that the tutorial uses: doc/pages/tutorial/files/sample-shop.sqlite.

The data describes a small, made-up shop, "Harbor Street Goods". It is generated from a fixed seed, so running this
again writes the same file. Usage (from the project root): python3 doc/tools/make_sample_database.py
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
    db.commit()
    for table in ("customers", "products", "orders", "order_items"):
        print(table, db.execute(f"SELECT count(*) FROM {table}").fetchone()[0])
    db.execute("VACUUM")
    db.close()
    print("wrote", OUT, OUT.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
