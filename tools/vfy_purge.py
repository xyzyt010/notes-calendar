#!/usr/bin/env python3
"""vfyK_purge.py — REMOVE the empty note my web capture accidentally created.

vfyK_webextra.py clicked #newNoteBtn to photograph the "new note" state, and
that button POSTs a real note to the deployed app.  The result was one extra
row with an empty title, created 2026-12-08T04:27:58Z, which moved the
deployed board from 3 notes to 4 and made every later web reference frame
carry a card the fixture does not.

This deletes exactly that id, nothing else, and verifies the count is back to
the three fixture rows before and after.  Log in (the POST the harness needs),
GET to confirm the state, DELETE the one id, GET again.
"""
import json
import os
import subprocess
import sys
import time
import urllib.request

PORT = 9644
TARGET = "24dc050e-7365-4420-a6c5-6a4d3bdff63b"


def main():
    import asyncio
    import websockets
    os.makedirs("/tmp/vfyK-purge", exist_ok=True)
    proc = subprocess.Popen(
        ["google-chrome", "--headless=new", "--no-sandbox", "--disable-gpu",
         f"--remote-debugging-port={PORT}",
         "--user-data-dir=/tmp/vfyK-purge/chrome", "about:blank"],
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

        async def run():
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
                    res = r.get("result", {})
                    if res.get("exceptionDetails"):
                        return ["EXC", res["exceptionDetails"].get("text")]
                    return (res.get("result") or {}).get("value")

                await cmd("Page.enable"); await cmd("Runtime.enable")
                await cmd("Emulation.setDeviceMetricsOverride",
                          {"width": 1229, "height": 692, "deviceScaleFactor": 1.25,
                           "mobile": False})
                await cmd("Page.navigate", {"url": "http://127.0.0.1:8760/notes.html"})
                await asyncio.sleep(4.0)

                st, _ = await fetch("/api/auth/login", "POST",
                                    {"username": "admin", "password": "admin"})
                print("login:", st)

                def notes():
                    st, txt = fetch_sync = None, None
                    return fetch_sync

                st, txt = await fetch("/api/notes?limit=600")
                before = json.loads(txt)
                print("BEFORE: %d notes" % len(before))
                for n in before:
                    print("   id=%s ... title=%r updated=%s"
                          % (n.get("id"), (n.get("title") or "")[:40],
                             n.get("updated_at")))

                hit = [n for n in before if n.get("id") == TARGET]
                if not hit:
                    print("target note already absent - nothing to do")
                else:
                    n = hit[0]
                    print("deleting exactly: id=%s title=%r body=%r pinned=%s"
                          % (n.get("id"), n.get("title"), (n.get("body") or "")[:40],
                             n.get("pinned")))
                    st, txt = await fetch("/api/notes/" + TARGET, "DELETE")
                    print("DELETE ->", st, txt[:200])
                    # try the app's own trash endpoint if DELETE is not routed
                    if st == 404 or st == 405:
                        st, txt = await fetch("/api/notes/" + TARGET, "PUT",
                                              {"trashed": True})
                        print("PUT trashed ->", st, txt[:200])

                st, txt = await fetch("/api/notes?limit=600")
                after = json.loads(txt)
                print("AFTER: %d notes" % len(after))
                for n in after:
                    print("   id=%s ... title=%r updated=%s"
                          % (n.get("id"), (n.get("title") or "")[:40],
                             n.get("updated_at")))
                print("count restored to 3:", len(after) == 3)

        asyncio.run(run())
    finally:
        proc.terminate()


main()
print("VFYK_PURGE_DONE")