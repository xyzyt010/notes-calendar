#!/usr/bin/env python3
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

"""vfyC_data.py — what does the deployed CALENDAR hold? READ ONLY.

Logs in (the POST the harness needs) and GETs /api/calendars and /api/events,
so the calendar's own ground truth is a measured list rather than a guess.
"""
import asyncio
import json
import os
import subprocess
import time
import urllib.request

PORT = 9677


async def main():
    import websockets
    os.makedirs("/tmp/vfyC-data", exist_ok=True)
    proc = subprocess.Popen(
        ["google-chrome", "--headless=new", "--no-sandbox", "--disable-gpu",
         f"--remote-debugging-port={PORT}",
         "--user-data-dir=/tmp/vfyC-data/chrome", "about:blank"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        ver = None
        for _ in range(80):
            try:
                with urllib.request.urlopen(
                        f"http://127.0.0.1:{PORT}/json/version", timeout=2) as r:
                    ver = json.loads(r.read()); break
            except Exception:
                time.sleep(0.4)
        if ver is None:
            print("NO CHROME"); return
        with urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json/list", timeout=5) as r:
            ts = json.loads(r.read())
        page = next(t for t in ts if t["type"] == "page")
        async with websockets.connect(page["webSocketDebuggerUrl"],
                                      max_size=64 * 1024 * 1024) as ws:
            seq = 0

            async def cmd(m, p=None):
                nonlocal seq
                seq += 1
                await ws.send(json.dumps({"id": seq, "method": m, "params": p or {}}))
                while True:
                    r = json.loads(await ws.recv())
                    if r.get("id") == seq:
                        return r

            async def fetch(url, method="GET", body=None):
                js = ("(async () => { const r = await fetch('%s', {method:'%s'%s,"
                      " headers:{'Content-Type':'application/json'}});"
                      " const t = await r.text(); return [r.status, t]; })()"
                      % (url, method,
                         (", body: JSON.stringify(%s)" % json.dumps(body)) if body else ""))
                r = await cmd("Runtime.evaluate",
                              {"expression": js, "returnByValue": True,
                               "awaitPromise": True})
                return (r.get("result", {}).get("result") or {}).get("value")

            await cmd("Page.enable"); await cmd("Runtime.enable")
            await cmd("Page.navigate", {"url": "http://127.0.0.1:8760/calendar.html"})
            await asyncio.sleep(3.5)

            st, _ = await fetch("/api/auth/login", "POST",
                                {"username": "admin", "password": "admin"})
            print("login:", st)
            for path in ("/api/calendars",
                         "/api/events?from=2026-11-01T00:00:00.000Z&to=2027-03-01T00:00:00.000Z"):
                st, txt = await fetch(path)
                try:
                    d = json.loads(txt)
                except Exception:
                    print(f"{path} -> {st} (not json)"); continue
                print(f"{path} -> {st}: {len(d)} rows")
                for row in d[:12]:
                    print("   ", json.dumps(row)[:300])
    finally:
        proc.terminate()


asyncio.run(main())
print("VFYC_DATA_DONE")
