#!/usr/bin/env python3
"""vfyK_count.py — READ ONLY: log in (the POST the harness needs), then GET
/api/notes and report how many notes the deployed app currently holds, so an
accidental write can be detected and reported.  No PUT, no POST of note data.
"""
import json
import time
import urllib.request

PORT = 9633


def main():
    import subprocess
    proc = subprocess.Popen(
        ["google-chrome", "--headless=new", "--no-sandbox", "--disable-gpu",
         f"--remote-debugging-port={PORT}",
         "--user-data-dir=/tmp/vfyK-count/chrome", "about:blank"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    import os
    os.makedirs("/tmp/vfyK-count", exist_ok=True)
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
        import asyncio
        import websockets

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
                        print("EXC", res["exceptionDetails"].get("text"))
                        return None
                    return (res.get("result") or {}).get("value")

                await cmd("Page.enable"); await cmd("Runtime.enable")
                await cmd("Emulation.setDeviceMetricsOverride",
                          {"width": 1229, "height": 692, "deviceScaleFactor": 1.25,
                           "mobile": False})
                await cmd("Page.navigate", {"url": "http://127.0.0.1:8760/notes.html"})
                await asyncio.sleep(4.0)
                print("login:", await fetch("/api/auth/login", "POST",
                                            {"username": "admin", "password": "admin"}))
                st, txt = await fetch("/api/notes?limit=600")
                notes = json.loads(txt)
                print("note count:", len(notes))
                for n in notes:
                    print("  id=%s pinned=%s fav=%s arch=%s trash=%s title=%r"
                          " updated=%s" % (n.get("id"), n.get("pinned"), n.get("favorite"),
                                           n.get("archived"), n.get("trashed"),
                                           (n.get("title") or "")[:40], n.get("updated_at")))

        asyncio.run(run())
    finally:
        proc.terminate()


main()
print("VFYK_COUNT_DONE")