#!/usr/bin/env python3
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

"""vfyC_webcap.py <round> — capture the DEPLOYED calendar web app.

The suite serves two apps; notes.html has been the only one verified.  This
captures calendar.html's frames: the login gate, the four views (Day/Week/
Month/Year - the default is Month, state.view = 2), the create-event modal, and
the sidebar collapsed.

Only local UI state is touched.  The only POST is the login the harness needs.
The deployed calendar holds 0 calendars and 0 events (measured with
/tmp/vfyC_data.py), so these frames are the calendar's chrome and layout.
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
W, H, SCALE = 1229, 692, 1.25
OUT = f"/tmp/keep-shot/vfyC-web-r{ROUND}"
PORT = 9688
os.makedirs(OUT, exist_ok=True)

RECTS = """(()=>{
  const g=(s,n)=>{const e=document.querySelectorAll(s)[n||0];if(!e)return null;
    const r=e.getBoundingClientRect();return [r.x,r.y,r.width,r.height];};
  return {
    menuBtn:g('#menuBtn'), todayBtn:g('#todayBtn'), prevBtn:g('#prevBtn'),
    nextBtn:g('#nextBtn'), dateTitle:g('#dateTitle'), createBtn:g('#createBtn'),
    sw0:g('.sw-btn',0), sw1:g('.sw-btn',1), sw2:g('.sw-btn',2), sw3:g('.sw-btn',3),
    switcher:g('#switcher'), sidebar:g('#sidebar'), mini:g('.mini'),
    miniGrid:g('.mini-grid'), upcoming:g('.upcoming'), sideNote:g('.side-note'),
    monthView:g('#monthView'), dayView:g('#dayView'), weekView:g('#weekView'),
    yearView:g('#yearView'), weekdayRow:g('#weekdayRow'), statusbar:g('.statusbar'),
    app:g('#app'), login:g('#login'), logo:g('.logo'),
    calRows:document.querySelectorAll('.cal-row').length,
    upItems:document.querySelectorAll('.up-item').length,
    dayCells:document.querySelectorAll('.day-cell').length,
    chips:document.querySelectorAll('.chip').length,
    dateTitleText:document.querySelector('#dateTitle').textContent,
    view:state.view,
  };
})()"""


def png_size(path):
    with open(path, "rb") as f:
        d = f.read(33)
    return struct.unpack(">II", d[16:24])


async def main():
    import websockets
    # The profile is NOT reused between runs.  The session cookie is httpOnly and
    # lives in it, so a second capture of the SAME round number loads the app
    # already signed in, `#login` computes to display:none, and 00-login-gate.png
    # comes out as a picture of the signed-in calendar - which scored 9.297 mean
    # / 10.857% with dx=-11 dy=-12 against the native's real gate and looked
    # exactly like an app regression.  It is a harness defect: re-running a round
    # must be idempotent.
    subprocess.run(["rm", "-rf", f"{OUT}/chrome"])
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

            await cmd("Page.enable"); await cmd("Runtime.enable")
            await cmd("Emulation.setFocusEmulationEnabled", {"enabled": True})
            await cmd("Emulation.setDeviceMetricsOverride",
                      {"width": W, "height": H, "deviceScaleFactor": SCALE,
                       "mobile": False})
            await cmd("Page.navigate", {"url": "http://127.0.0.1:8760/calendar.html"})
            await asyncio.sleep(4.0)

            # ---- the login gate (before signing in) ----
            print("gate visible:", await ev(
                "(()=>{const l=document.querySelector('#login');"
                "return l?getComputedStyle(l).display:'gone'})()"))
            await shot("00-login-gate")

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

            rects = await ev(RECTS)
            print("rects:", json.dumps(rects, indent=1))

            # ---- the four views (default is 2 = Month) ----
            await shot("10-month")
            await ev("(()=>{document.querySelectorAll('.sw-btn')[0].click();"
                     "return state.view})()")
            await asyncio.sleep(1.2)
            await shot("11-day")
            await ev("(()=>{document.querySelectorAll('.sw-btn')[1].click();"
                     "return state.view})()")
            await asyncio.sleep(1.2)
            await shot("12-week")
            await ev("(()=>{document.querySelectorAll('.sw-btn')[3].click();"
                     "return state.view})()")
            await asyncio.sleep(1.2)
            await shot("13-year")
            # back to month
            await ev("(()=>{document.querySelectorAll('.sw-btn')[2].click();"
                     "return state.view})()")
            await asyncio.sleep(1.2)

            # ---- sidebar collapsed ----
            await ev("(()=>{const b=document.querySelector('#menuBtn');"
                     "if(b)b.click();return true})()")
            await asyncio.sleep(1.2)
            await shot("30-sidebar-toggled")
            await ev("(()=>{const b=document.querySelector('#menuBtn');"
                     "if(b)b.click();return true})()")
            await asyncio.sleep(1.2)

            # ---- Today button ----
            await ev("(()=>{const b=document.querySelector('#todayBtn');"
                     "if(b)b.click();return true})()")
            await asyncio.sleep(1.0)
            await shot("40-today")

            # ---- the create-event modal (#eventModal, .modal.open), LAST ----
            # Captured last because its overlay is position:fixed inset:0 at
            # #00000099: if it is still up when a later frame is taken, that
            # frame is washed out by 60% black and scores ~16 mean against the
            # native - which is what happened in round 267, where the close
            # button was looked up as #modalClose (it is .modal-close, no id).
            await ev("(()=>{const b=document.querySelector('#createBtn');"
                     "if(b)b.click();return true})()")
            await asyncio.sleep(1.4)
            print("modal display:", await ev(
                "(()=>{const m=document.querySelector('#eventModal');"
                "return m?getComputedStyle(m).display:'gone'})()"))
            print("modal card rect:", await ev(
                "(()=>{const c=document.querySelector('.modal-card');"
                "if(!c)return null;const r=c.getBoundingClientRect();"
                "return [r.x,r.y,r.width,r.height]})()"))
            await shot("20-modal")
            print("close button:", await ev(
                "(()=>{const b=document.querySelector('.modal-close');"
                "return b?'found':'MISSING'})()"))
            await ev("(()=>{const b=document.querySelector('.modal-close');"
                     "if(b)b.click();return true})()")
            await asyncio.sleep(0.8)
            print("modal closed:", await ev(
                "(()=>{const m=document.querySelector('#eventModal');"
                "return m?getComputedStyle(m).display:'gone'})()"))
    finally:
        proc.terminate()


asyncio.run(main())
print("VFYC_WEBCAP_DONE")
