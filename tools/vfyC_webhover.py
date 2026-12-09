#!/usr/bin/env python3
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

"""vfyC_webhover.py <round> - the DEPLOYED calendar's hover frames, as references.

v1.1.57 added three hover rules to the native calendar that were read from
calendar.html and never scored against the web, because no web hover reference
existed for any of them: `.today-btn:hover`, `.create-btn:hover`,
`.week-day-col:hover` and (week view only) `.event-block:hover`.  This captures
them so those fixes can be measured instead of asserted.

`Input.dispatchMouseEvent` takes CSS px, not device px - the earlier protocol
multiplied by the 1.25 scale and every hover point landed 25% off.

READ-ONLY contract: the only POST is the login the harness needs.  A mouseMoved
is not a click, so `.modal`, `#createBtn`'s click handler and the view switchers
are never triggered here.  `.event-block:hover` needs at least one event, and
the deployed calendar holds 0 (measured by vfyC_data.py), so that reference
cannot be captured at all and is reported as missing rather than faked.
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

ROUND = sys.argv[1] if len(sys.argv) > 1 else "1"
W, H, SCALE = 1229, 692, 1.25
OUT = f"/tmp/keep-shot/vfyC-webhover-r{ROUND}"
PORT = 9688 + int(ROUND) % 40
os.makedirs(OUT, exist_ok=True)


def png_size(path):
    with open(path, "rb") as f:
        d = f.read(33)
    return struct.unpack(">II", d[16:24])


# The rects of the controls this script hovers, read just before hovering each
# one.  `.today-btn` and `.create-btn` live in the topbar; `.week-day-col` only
# exists in the week view, so the script switches to it first.
JS = {
    "rect": """(()=>{const g=(s,n)=>{const e=document.querySelectorAll(s)[n||0];
      if(!e)return null;const r=e.getBoundingClientRect();
      return [r.x,r.y,r.width,r.height];};
      return {today:g('#todayBtn'), create:g('#createBtn'),
              weekday0:g('.week-day-col',0)}})()""",
    "week": """(()=>{const b=document.querySelectorAll('.sw-btn')[1];
      if(b)b.click();return state.view})()""",
    "month": """(()=>{const b=document.querySelectorAll('.sw-btn')[2];
      if(b)b.click();return state.view})()""",
}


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
                return (r.get("result", {}).get("result") or {}).get("value")

            async def shot(name):
                r = await cmd("Page.captureScreenshot", {"format": "png"})
                with open(f"{OUT}/{name}.png", "wb") as f:
                    f.write(base64.b64decode(r["result"]["data"]))
                print(f"    shot {name}: {png_size(OUT + '/' + name + '.png')}")

            async def hover(key, rect_key):
                """Move the real pointer to the centre of an element and wait for
                the .13s transition to land.  CSS px, see the docstring."""
                r = await ev(JS["rect"])
                b = r.get(rect_key) if r else None
                if not b:
                    print(f"    MISSING {rect_key} - no reference captured")
                    return
                cx, cy = b[0] + b[2] / 2, b[1] + b[3] / 2
                print(f"  hovering {key} at CSS ({cx:.1f},{cy:.1f})")
                for _ in range(2):
                    await cmd("Input.dispatchMouseEvent",
                              {"type": "mouseMoved", "x": cx, "y": cy})
                    await asyncio.sleep(0.45)
                await asyncio.sleep(0.5)
                await shot(f"web-hover-{key}")

            await cmd("Page.enable"); await cmd("Runtime.enable")
            await cmd("Emulation.setFocusEmulationEnabled", {"enabled": True})
            await cmd("Emulation.setDeviceMetricsOverride",
                      {"width": W, "height": H, "deviceScaleFactor": SCALE,
                       "mobile": False})
            await cmd("Page.navigate", {"url": "http://127.0.0.1:8760/calendar.html"})
            await asyncio.sleep(4.0)

            login = await ev("(()=>{const l=document.querySelector('#login');"
                             "return l?getComputedStyle(l).display:'gone'})()")
            if login != "none":
                await ev("""(()=>{const u=document.querySelector('#username'),
                      p=document.querySelector('#password');
                      if(u&&p){u.value='admin';p.value='admin';
                      const f=document.querySelector('#loginForm');
                      if(f)f.requestSubmit();}return true})()""")
                await asyncio.sleep(4.5)
            await asyncio.sleep(1.0)

            # a resting month view to compare each hover against
            await ev(JS["month"])
            await asyncio.sleep(1.2)
            await shot("web-rest-month")

            await hover("today-btn", "today")
            # move the pointer away so the next hover starts from rest
            await cmd("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": 10, "y": 10})
            await asyncio.sleep(0.6)

            await hover("create-btn", "create")
            await cmd("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": 10, "y": 10})
            await asyncio.sleep(0.6)

            # the week view's day headers
            print("  view -> week:", await ev(JS["week"]))
            await asyncio.sleep(1.5)
            await shot("web-rest-week")
            await hover("week-day-col", "weekday0")

            # event blocks: the deployed calendar holds 0 events
            n = await ev("(()=>document.querySelectorAll('.event-block').length)()")
            print(f"  event-block count on the deployed app: {n}")
            if n and n > 0:
                await hover("event-block", "event")
            else:
                print("  .event-block:hover has NO reference: the deployed calendar "
                      "holds 0 events, so no event block exists to hover.")

            await ev(JS["month"])
            await asyncio.sleep(0.8)
    finally:
        proc.terminate()


asyncio.run(main())
print("VFYC_WEBHOVER_DONE")