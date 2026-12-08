#!/usr/bin/env python3
"""Seed an isolated native DB with the canonical parity fixture. Usage: seed_native <db>"""
import sqlite3
import sys
sys.path.insert(0, "/tmp")
from parity_fixture import NOTES, NOW, ids

db = sys.argv[1]
con = sqlite3.connect(db)
con.execute("DELETE FROM notes")
for (title, body, pinned, color), nid, ts in zip(NOTES, ids(), NOW):
    con.execute(
        "INSERT INTO notes (id,title,body,folder_id,tags,pinned,favorite,color,archived,trashed,created_at,updated_at,encrypted,sort_order)"
        " VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        (nid, title, body, None, "[]", pinned, 0, color, 0, 0, ts, ts, 0, 0),
    )
con.commit()
print("native seeded:", con.execute("select count(*) from notes").fetchone()[0])
con.close()