#!/usr/bin/env python3
"""verK_webcap.py <round> — fresh read-only web references for verifier K.

Captures every surface the native loop compares, plus the 12 states nobody
used to capture, from the DEPLOYED app on :8760.

READ-ONLY contract: the only DOM interactions are
  * setView(v)            - a client-side filter, no request
  * #menuBtn click        - toggles the sidebar's display, no request
  * #searchInput typing   - a client-side filter, no request
  * .card click           - selectNote() does a GET of the note
  * #colorBtn click       - only opens the colour popover; selectColor() (which
                            PUTs) is never called
  * #copyBtn click        - writes the clipboard, makes no request
  * Input.dispatchMouseEvent - pure hover
The + / pin / fav / archive / trash buttons are never touched.

Chrome runs with its own user-data-dir at 1229x692 CSS / deviceScaleFactor 1.25
(= 1536x865 physical, the native's own scale), with
Emulation.setFocusEmulationEnabled on, because headless Chrome otherwise leaves
the page unfocused and no :focus rule ever paints.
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
W = int(sys.argv[2]) if len(sys.argv) > 2 else 1229
H = int(sys.argv[3]) if len(sys.argv) > 3 else 692
SCALE = 1.25
OUT = f"/tmp/keep-shot/verK-web-r{ROUND}"
PORT = 9780 + int(ROUND) % 40
os.makedirs(OUT, exist_ok=True)

LOGIN = """(async () => {
  const l = document.querySelector('#login');
  if (!l || getComputedStyle(l).display === 'none') return 'already-in';
  const u = document.querySelector('#username'), p = document.querySelector('#password');
  u.value = 'admin'; p.value = 'admin';
  const f = document.querySelector('#loginForm'); f.requestSubmit();
  return 'submitted';
})()"""

RESET = """(() => {
  const sb = document.querySelector('#sidebar'); sb.style.display = '';
  const cp = document.querySelector('#colorPop'); cp.style.display = 'none';
  const si = document.querySelector('#searchInput');
  si.value = '';
  if (state) state.query = '';
  if (typeof setView === 'function') setView('all');
  const ed = document.querySelector('#editorPane'), ee = document.querySelector('#emptyEditor');
  if (state) state.selectedId = null;
  if (typeof renderEditor === 'function') renderEditor();
  return [state.view, state.query, state.notes.length,
          document.querySelectorAll('.card').length];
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
         f"--user-data-dir={OUT}-chrome", "about:blank"],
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

            async def shot(name):
                r = await cmd("Page.captureScreenshot", {"format": "png"})
                with open(f"{OUT}/{name}.png", "wb") as f:
                    f.write(base64.b64decode(r["result"]["data"]))
                return png_size(f"{OUT}/{name}.png")

            await cmd("Page.enable"); await cmd("Runtime.enable")
            await cmd("Emulation.setFocusEmulationEnabled", {"enabled": True})
            await cmd("Emulation.setDeviceMetricsOverride",
                     {"width": W, "height": H, "deviceScaleFactor": SCALE,
                      "mobile": False})
            await cmd("Page.navigate", {"url": "http://127.0.0.1:8760/notes.html"})
            await asyncio.sleep(4.0)
            print("login:", await ev(LOGIN))
            await asyncio.sleep(4.0)
            print("app display:", await ev(
                "(()=>{const a=document.querySelector('#app');"
                "return a?getComputedStyle(a).display:'gone'})()"))
            print("note count:", await ev("(()=>state.allNotes.length)()"))
            print("labels:", await ev(
                "(()=>state.allNotes.map(n=>n.title+' | '+relTime(n.updated_at)))()"))

            # ---- the five views (setView is a pure client-side filter) ----
            for v in ("all", "pinned", "favorites", "archive", "trash"):
                print(f"view {v}:", await ev(f"(()=>{{setView('{v}');"
                                             f"return state.notes.length}})()"))
                await asyncio.sleep(0.8)
                print("  shot:", await shot(f"web-view-{v}"))

            # ---- sidebar toggled ----
            # Go back to the All notes view first: the view loop above leaves the
            # page on the LAST view it visited (trash), and the native's
            # states2.sh captures its toggled frame from the all-notes board, so
            # a pair captured here was one side's board against the other side's
            # empty trash - a whole different frame, scored 3.382 while the same
            # app measured 1.063 when the two sides happened to agree.
            print("reset-view:", await ev("(()=>{setView('all');return 'all'})()"))
            await asyncio.sleep(0.8)
            print("menuBtn:", await ev(
                "(()=>{const b=document.querySelector('#menuBtn');b.click();"
                "return getComputedStyle(document.querySelector('#sidebar')).display})()"))
            await asyncio.sleep(0.8)
            print("  shot:", await shot("web-toggled"))
            print("RESET:", await ev(RESET))
            await asyncio.sleep(0.5)

            # ---- search: one hit, none ----
            print("search-hit:", await ev(
                "(()=>{const s=document.querySelector('#searchInput');"
                "s.value='Welcome';s.dispatchEvent(new Event('input'));"
                "return state.notes.length})()"))
            await asyncio.sleep(0.8)
            print("  shot:", await shot("web-search-hit"))
            print("search-none:", await ev(
                "(()=>{const s=document.querySelector('#searchInput');"
                "s.value='zzzzqqq';s.dispatchEvent(new Event('input'));"
                "return state.notes.length})()"))
            await asyncio.sleep(0.8)
            print("  empty-list:", await ev(
                "(()=>{const e=document.querySelector('.empty-list');"
                "return e?[getComputedStyle(e).display,e.innerText]:null})()"))
            print("  shot:", await shot("web-search-none"))
            print("RESET:", await ev(RESET))
            await asyncio.sleep(0.5)

            # ---- hover states (real DOM rects, CSS px) ----
            rects = await ev("""(()=>{
              const g=(s)=>{const e=document.querySelector(s);if(!e)return null;
                const r=e.getBoundingClientRect();
                return [r.x,r.y,r.width,r.height];};
              const nth=(n)=>{const e=document.querySelectorAll('.side-row')[n];
                if(!e)return null;const r=e.getBoundingClientRect();
                return [r.x,r.y,r.width,r.height];};
              return {menuBtn:g('#menuBtn'), newBtn:g('.newbtn'),
                      logoutBtn:g('#logoutBtn'), search:g('#searchInput'),
                      card:g('.card'), cardPin:g('.card .card-pin'),
                      sideRow0:nth(0),sideRow1:nth(1),sideRow2:nth(2),
                      sideRow3:nth(3),sideRow4:nth(4)};
            })()""")
            print("rects:", json.dumps(rects))

            async def hover(key, name, dy=0.0):
                r = rects[key]
                if r is None:
                    print(f"  NO RECT for {key}")
                    return
                cx, cy = r[0] + r[2] / 2, r[1] + r[3] / 2 + dy
                for _ in range(2):
                    await cmd("Input.dispatchMouseEvent",
                             {"type": "mouseMoved", "x": cx, "y": cy})
                    await asyncio.sleep(0.45)
                await asyncio.sleep(0.5)
                print(f"  hover {key} at CSS ({cx:.1f},{cy:.1f}) shot:",
                      await shot(name))

            await hover("card", "web-hover-card")
            print("  pin opacity:", await ev(
                "(()=>{const p=document.querySelector('.card .card-pin');"
                "return p?getComputedStyle(p).opacity:null})()"))
            await hover("menuBtn", "web-hover-menu")
            await hover("sideRow3", "web-hover-side3")
            await hover("newBtn", "web-hover-new")
            await hover("logoutBtn", "web-hover-lock")

            # search focus (real focus(), not a hover)
            print("focus:", await ev(
                "(()=>{const e=document.querySelector('#searchInput');e.focus();"
                "const c=getComputedStyle(e);"
                "return [c.borderTopColor,c.borderTopWidth,c.outlineStyle,"
                "document.activeElement===e]})()"))
            await asyncio.sleep(0.9)
            print("  shot:", await shot("web-focus-search"))
            await ev("(()=>{const e=document.querySelector('#searchInput');"
                     "e.blur();e.value='';state.query='';applyFilter()})()")
            await cmd("Input.dispatchMouseEvent",
                      {"type": "mouseMoved", "x": 5, "y": 5})
            await asyncio.sleep(0.4)

            # ---- the editor: click the first card (selectNote does a GET) ----
            print("open note:", await ev(
                "(()=>{const c=document.querySelector('.card');c.click();"
                "return state.selectedId})()"))
            await asyncio.sleep(2.0)
            print("  editor pane:", await ev(
                "(()=>{const e=document.querySelector('#editorPane');"
                "return e?getComputedStyle(e).display:'gone'})()"))
            print("  shot:", await shot("web-editor"))

            # ---- the six editor-head hover circles ----
            heads = await ev("""(()=>{
              const ids=['pinBtn','favBtn','copyBtn','colorBtn','archiveBtn','trashBtn'];
              const o={};
              ids.forEach(i=>{const e=document.querySelector('#'+i);
                if(e){const r=e.getBoundingClientRect();
                  o[i]=[r.x,r.y,r.width,r.height];}});
              return o;
            })()""")
            print("head rects:", json.dumps(heads))
            for i in heads:
                r = heads[i]
                cx, cy = r[0] + r[2] / 2, r[1] + r[3] / 2
                for _ in range(2):
                    await cmd("Input.dispatchMouseEvent",
                             {"type": "mouseMoved", "x": cx, "y": cy})
                    await asyncio.sleep(0.45)
                await asyncio.sleep(0.5)
                await shot(f"web-head-{i}-hover")
            await cmd("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": 5, "y": 5})
            await asyncio.sleep(0.4)

            # ---- the colour popover: colourBtn only opens it ----
            print("colorpop:", await ev(
                "(()=>{const b=document.querySelector('#colorBtn');b.click();"
                "const p=document.querySelector('#colorPop');const cs=getComputedStyle(p);"
                 "const r=p.getBoundingClientRect();"
                 "return [cs.display,cs.backgroundColor,cs.flexDirection,"
                         "r.x,r.y,r.width,r.height,p.children.length]})()"))
            await asyncio.sleep(0.6)
            print("  shot:", await shot("web-colorpop"))
            # the first swatch really hovered (scale(1.15))
            print("swatch0:", await ev(
                "(()=>{const s=document.querySelectorAll('.color-pop .sw');"
                 "if(!s.length)return null;const r=s[0].getBoundingClientRect();"
                 "return [r.x,r.y,r.width,r.height,s.length,"
                 "getComputedStyle(s[0]).backgroundColor]})()"))
            sw = await ev("(()=>{const s=document.querySelectorAll('.color-pop .sw');"
                          "const r=s[0].getBoundingClientRect();"
                          "return [r.x+r.width/2, r.y+r.height/2]})()")
            for _ in range(2):
                await cmd("Input.dispatchMouseEvent",
                          {"type": "mouseMoved", "x": sw[0], "y": sw[1]})
                await asyncio.sleep(0.45)
            print("  swatch transform:", await ev(
                "(()=>{const s=document.querySelectorAll('.color-pop .sw')[0];"
                 "return getComputedStyle(s).transform})()"))
            await asyncio.sleep(0.5)
            print("  shot:", await shot("web-swatch-hover"))
            await ev("(()=>{document.querySelector('#colorPop').style.display='none'})()")
            await cmd("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": 5, "y": 5})
            await asyncio.sleep(0.4)

            # ---- the copy button inside its 900ms accent window ----
            print("copy:", await ev(
                "(()=>{const b=document.querySelector('#copyBtn');b.click();"
                 "return getComputedStyle(b).color})()"))
            print("  shot:", await shot("web-copy-flash"))
            await asyncio.sleep(1.2)

            # ---- note count at the end: must still be 3 ----
            print("note count after:", await ev("(()=>state.allNotes.length)()"))
            print("VERK_WEBCAP_DONE")
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except Exception:
            proc.kill()


asyncio.run(main())