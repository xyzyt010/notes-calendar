#!/usr/bin/env python3
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

"""vfyC_clean_db.py <db-path> — report and then empty the calendar's tables.

The deployed web calendar holds 0 calendars and 0 events; the native seeds 2
calendars and 4 events on a fresh DB.  This reports what is in the native's
calendar.db and then deletes both tables' rows, so the relaunched app holds
exactly what the web holds.  The config's "seeded" flag is left TRUE so the app
does not re-create the sample data.
"""
import sqlite3
import sys

p = sys.argv[1]
do_clean = "--clean" in sys.argv


def q(c, sql):
    try:
        return c.execute(sql).fetchall()
    except Exception as e:
        return [("ERR", str(e))]


con = sqlite3.connect(p)
print("before:")
for t in ("calendars", "events"):
    print(f"   {t}: {q(con, f'SELECT COUNT(*) FROM {t}')}")
for row in q(con, "SELECT id, name FROM calendars LIMIT 5"):
    print("   calendar:", row)
for row in q(con, "SELECT id, title FROM events LIMIT 5"):
    print("   event:   ", row)

if do_clean:
    con.execute("DELETE FROM events")
    con.execute("DELETE FROM calendars")
    con.commit()
    print("after:")
    for t in ("calendars", "events"):
        print(f"   {t}: {q(con, f'SELECT COUNT(*) FROM {t}')}")
con.close()
print("VFYC_CLEAN_DB_DONE")
