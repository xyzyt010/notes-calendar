#!/usr/bin/env python3
"""verK_compactcap.py <round> — the deployed app's own 900px breakpoint frame.

The native captures its compact state by resizing its window to the web's
900x508 CSS box (1125x635 device px at 1.25), so the web side has to be
captured at that exact CSS viewport for the two to line up.  Read-only: the
only interactions are the login the page needs and nothing else.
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

ROUND = sys.argv[1] if len(sys.argv) > 1 else "274"
W, H, SCALE = 900, 508, 1.25
OUT = f"/tmp/keep-shot/verK-web-r{ROUND}"
PORT = 9780 + int(ROUND) % 40
os.makedirs(OUT, exist_ok=True)


def png_size(path):
    with open(path, "rb") as f:
        d = f.read(33)
    return struct.unpack(">II", d[16:24])


async def main():
    import websockets
    proc = subprocess.Popen(
        ["google-chrome", "--headless=new", "--no-sandbox", "--disable-gpu",
         f"--remote-debugging-port={PORT}",
         f"--user-data-dir={OUT}/chrome-compact", "about:blank"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        ver = None
        for _ in range(80):
            try:
                with urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json/version",
                                            timeout=2) as r:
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
                              {"expression": e, "returnByValue": True,
                               "awaitPromise": True})
                return r.get("result", {}).get("result", {}).get("value")

            await cmd("Page.enable"); await cmd("Runtime.enable")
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
            print("viewport:", await ev(
                "(()=>[window.innerWidth,window.innerHeight,"
                "getComputedStyle(document.querySelector('#sidebar')).display,"
                "getComputedStyle(document.querySelector('.topbar')).height])()"))
            await asyncio.sleep(1.0)
            r = await cmd("Page.captureScreenshot", {"format": "png"})
            p = f"{OUT}/web-compact.png"
            with open(p, "wb") as f:
                f.write(base64.b64decode(r["result"]["data"]))
            print("shot:", p, png_size(p))
            print("VERK_COMPACTCAP_DONE")
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except Exception:
            proc.kill()


asyncio.run(main())