#!/usr/bin/env python3
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

"""webhover.py <round> <name> [control]

Capture the deployed app with the pointer really hovering a control, so the
web side of the hover comparison actually has the hover in it. Element boxes
come from the live DOM (getBoundingClientRect), so nothing is guessed.
"""
import asyncio
import base64
import json
import os
import struct
import subprocess
import sys
import time
import urllib.request

ROUND = sys.argv[1]
NAME = sys.argv[2]
CTRL = sys.argv[3] if len(sys.argv) > 3 else "menuBtn"
W, H, SCALE = 1229, 692, 1.25
OUT = f"/tmp/keep-shot/webhover-r{ROUND}"
PORT = 9611
os.makedirs(OUT, exist_ok=True)

RECTS = """(()=>{
  const g=(s)=>{const e=document.querySelector(s);if(!e)return null;
    const r=e.getBoundingClientRect();return [r.x,r.y,r.width,r.height];};
  const nth=(n)=>{const e=document.querySelectorAll('.side-row')[n];if(!e)return null;
    const r=e.getBoundingClientRect();return [r.x,r.y,r.width,r.height];};
  return {menuBtn:g('#menuBtn'), newBtn:g('.newbtn'), logoutBtn:g('#logoutBtn'),
          search:g('#searchInput'), sideRow:g('.side-row'), card:g('.card'),
          cardPin:g('.card .card-pin'), kbd:g('.search .kbd'),
          sideRow0:nth(0), sideRow1:nth(1), sideRow2:nth(2), sideRow3:nth(3),
          sideRow4:nth(4)};
})()"""


def png_size(path):
    with open(path, "rb") as f:
        d = f.read(33)
    return struct.unpack(">II", d[16:24])


async def main():
    import websockets
    proc = subprocess.Popen(
        ["google-chrome", "--headless=new", "--no-sandbox", "--disable-gpu",
         f"--remote-debugging-port={PORT}",
         f"--user-data-dir={OUT}/chrome", "about:blank"],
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
                                      max_size=200 * 1024 * 1024) as ws:
            seq = 0

            async def cmd(m, p=None):
                nonlocal seq
                seq += 1
                await ws.send(json.dumps({"id": seq, "method": m, "params": p or {}}))
                while True:
                    r = json.loads(await ws.recv())
                    if r.get("id") == seq:
                        return r

            async def ev(e):
                r = await cmd("Runtime.evaluate",
                              {"expression": e, "returnByValue": True})
                return r.get("result", {}).get("result", {}).get("value")

            async def shot(name):
                r = await cmd("Page.captureScreenshot", {"format": "png"})
                with open(f"{OUT}/{name}.png", "wb") as f:
                    f.write(base64.b64decode(r["result"]["data"]))
                return png_size(f"{OUT}/{name}.png")

            await cmd("Page.enable"); await cmd("Runtime.enable")
            # headless Chrome leaves the page unfocused, so :focus never
            # matches and every :focus rule (the search pill's accent border)
            # is invisible in screenshots until this is on.
            await cmd("Emulation.setFocusEmulationEnabled", {"enabled": True})
            await cmd("Emulation.setDeviceMetricsOverride",
                      {"width": W, "height": H, "deviceScaleFactor": SCALE,
                       "mobile": False})
            await cmd("Page.navigate", {"url": "http://127.0.0.1:8760/notes.html"})
            await asyncio.sleep(4.0)
            login = await ev("(()=>{const l=document.querySelector('#login');"
                             "return l?getComputedStyle(l).display:'gone'})()")
            if login != "none":
                await ev("""(()=>{const u=document.querySelector('#username'),
                          p=document.querySelector('#password');
                          if(u&&p){u.value='admin';p.value='admin';
                          const f=document.querySelector('#loginForm');
                          if(f)f.requestSubmit();}return true})()""")
                await asyncio.sleep(4.0)
            await asyncio.sleep(1.0)
            rects = await ev(RECTS)
            print("rects:", json.dumps(rects))
            key = {"menuBtn": "menuBtn", "newBtn": "newBtn",
                   "logoutBtn": "logoutBtn", "search": "search",
                   "sideRow": "sideRow", "sideRow1": "sideRow1",
                   "sideRow2": "sideRow2", "sideRow3": "sideRow3",
                   "sideRow4": "sideRow4", "card": "card",
                   "searchFocus": "search"}[CTRL]
            r = rects[key]
            if CTRL == "searchFocus":
                # .search input:focus { border-color:var(--accent) }
                print("focus() ->", await ev(
                    "(()=>{const e=document.querySelector('#searchInput');"
                    "e.focus();return document.activeElement===e})()"))
                await asyncio.sleep(0.9)
                print("border:", await ev(
                    "(()=>{const e=document.querySelector('#searchInput');"
                    "const c=getComputedStyle(e);"
                    "return [c.borderTopColor, c.borderTopWidth, c.outlineStyle]})()"))
                print("shot:", await shot(NAME))
                return
            # Input.dispatchMouseEvent's x/y are CSS px, NOT device px: the
            # earlier protocol multiplied by the 1.25 scale and every hover
            # point landed 25% off (the + and lock buttons fell outside the
            # 1229px viewport entirely, so those two captures had no hover).
            cx = r[0] + r[2] / 2
            cy = r[1] + r[3] / 2
            print(f"hovering {key} at CSS ({cx:.1f},{cy:.1f})")
            # a real pointer move, twice so the :hover transition (.13s) lands
            for _ in range(2):
                await cmd("Input.dispatchMouseEvent",
                          {"type": "mouseMoved", "x": cx, "y": cy})
                await asyncio.sleep(0.45)
            await asyncio.sleep(0.5)
            print("shot:", await shot(NAME))
    finally:
        proc.terminate()


asyncio.run(main())
print("WEBHOVER_DONE")
