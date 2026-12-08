#!/usr/bin/env python3
# NOTE: this file is SOURCE in the repo (tools/). Before running it, push it
#       with `powershell tools/sync-harness.ps1`, or you may be measuring a
#       stale copy - a pre-v1.1.44 /tmp/hovertest2.sh once made a verifier
#       report two faults in this file that do not exist (see sync-harness.ps1).

"""weblogincap.py <name> <mode> — the deployed app's login gate and its
wrong-password state, captured FAITHFULLY.

`#username` carries autofocus, so the real gate shows the accent ring on the
username field from the first frame; and after a failed submit the focused
field is the password (that is where the user typed). Headless Chrome leaves
the page unfocused, so neither ring appears until focus emulation is on - which
is why the stored references show neither and the login comparisons pinned the
difference on the native.
"""
import asyncio
import base64
import json
import os
import subprocess
import sys
import time
import urllib.request

NAME = sys.argv[1]
MODE = sys.argv[2]           # gate | wrong
OUT = "/tmp/keep-shot/webloginfocus"
PORT = 9642
os.makedirs(OUT, exist_ok=True)


async def main():
    import websockets
    proc = subprocess.Popen(
        ["google-chrome", "--headless=new", "--no-sandbox", "--disable-gpu",
         f"--remote-debugging-port={PORT}",
         "--user-data-dir=/tmp/webloginfocus/chrome", "about:blank"],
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
                              {"returnByValue": True, "expression": e,
                               "awaitPromise": True})
                return r.get("result", {}).get("result", {}).get("value")

            await cmd("Page.enable"); await cmd("Runtime.enable")
            # without this, :focus never matches and neither input's accent
            # border is painted in any screenshot
            await cmd("Emulation.setFocusEmulationEnabled", {"enabled": True})
            await cmd("Emulation.setDeviceMetricsOverride",
                      {"width": 1229, "height": 692, "deviceScaleFactor": 1.25,
                       "mobile": False})
            await cmd("Page.navigate", {"url": "http://127.0.0.1:8760/notes.html"})
            await asyncio.sleep(4.0)
            print("login display:", await ev(
                "(()=>{const l=document.querySelector('#login');"
                "return l?getComputedStyle(l).display:'gone'})()"))
            if MODE == "gate":
                print("activeElement:", await ev(
                    "(()=>{const e=document.activeElement;"
                    "return e?(e.id||e.tagName):'none'})()"))
                print("username border:", await ev(
                    "(()=>{const e=document.querySelector('#username');"
                    "const c=getComputedStyle(e);"
                    "return [c.borderTopColor, c.borderTopWidth]})()"))
            else:
                # focus the password field the way a real typist would, type a
                # wrong password, and submit
                await ev("(()=>{const p=document.querySelector('#password');"
                         "p.focus();p.value='wrong-one';"
                         "const f=document.querySelector('#loginForm');"
                         "if(f)f.requestSubmit();return true})()")
                await asyncio.sleep(2.0)
                print("activeElement:", await ev(
                    "(()=>{const e=document.activeElement;"
                    "return e?(e.id||e.tagName):'none'})()"))
                print("password border:", await ev(
                    "(()=>{const e=document.querySelector('#password');"
                    "const c=getComputedStyle(e);"
                    "return [c.borderTopColor, c.borderTopWidth]})()"))
                print("error text:", await ev(
                    "(()=>{const e=document.querySelector('#loginErr');"
                    "return e?e.textContent:''})()"))
            r = await cmd("Page.captureScreenshot", {"format": "png"})
            p = f"{OUT}/{NAME}.png"
            with open(p, "wb") as f:
                f.write(base64.b64decode(r["result"]["data"]))
            print("shot:", p, os.path.getsize(p), "bytes")
    finally:
        proc.terminate()


asyncio.run(main())
print("WEBLOGINCAP_DONE")
