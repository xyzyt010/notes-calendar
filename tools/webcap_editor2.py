#!/usr/bin/env python3
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

"""webcap_editor2.py <round> — the deployed app with the first note open.

Clicks .card[0] exactly like the native's vfy_editorshot.sh clicks its first
card, so both frames show the same note in the editor.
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
OUT = f"/tmp/keep-shot/webeditor-r{ROUND}"
PORT = 9870
os.makedirs(OUT, exist_ok=True)

JS = ('(()=>{const c=document.querySelectorAll(".card");'
      ' if(c.length){c[0].click();} return c.length})()')


def png_size(path):
    with open(path, "rb") as f:
        d = f.read(33)
    return struct.unpack(">II", d[16:24])


async def main():
    import websockets
    proc = subprocess.Popen(
        ["google-chrome", "--headless=new", "--no-sandbox", "--disable-gpu",
         f"--remote-debugging-port={PORT}", f"--user-data-dir={OUT}-chrome",
         "--hide-scrollbars", "about:blank"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(80):
            try:
                with urllib.request.urlopen(
                        f"http://127.0.0.1:{PORT}/json/version", timeout=2) as r:
                    json.loads(r.read()); break
            except Exception:
                time.sleep(0.4)
        with urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json/list", timeout=5) as r:
            ts = json.loads(r.read())
        page = next(t for t in ts if t["type"] == "page")
        async with websockets.connect(page["webSocketDebuggerUrl"],
                                      max_size=100 * 1024 * 1024) as ws:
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

            await cmd("Page.enable"); await cmd("Runtime.enable")
            await cmd("Emulation.setFocusEmulationEnabled", {"enabled": True})
            await cmd("Emulation.setDeviceMetricsOverride",
                      {"width": 1229, "height": 692, "deviceScaleFactor": 1.25,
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
            print("cards:", await ev(JS))
            await asyncio.sleep(2.0)
            print("selected:", await ev(
                "(()=>{const c=document.querySelector('.card.selected');"
                "return c?c.querySelector('.card-title').textContent:null})()"))
            r = await cmd("Page.captureScreenshot", {"format": "png"})
            p = f"{OUT}/10-editor.png"
            with open(p, "wb") as f:
                f.write(base64.b64decode(r["result"]["data"]))
            print("shot:", p, png_size(p))
    finally:
        proc.terminate()


asyncio.run(main())
print("WEBEDITOR_DONE")
