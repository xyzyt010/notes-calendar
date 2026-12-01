#!/usr/bin/env python3
"""Measure a captured native board against the web's DOM coordinates.

The web reference values are the `getBoundingClientRect`/`getComputedStyle`
probes taken from the deployed app (see docs/PARITY-LOG.md and the verifier
measurements). Run it on a 1536x864 native capture:

    python tools/geometry_audit.py <native_board.png> [--web <web_board.png>]

Output: a per-element table with the native x-range and the web reference, plus
card fill / geometry measurements.
"""
import sys

from PIL import Image

WEB = {
    "menu_icon": (22, 37),        # hamburger stroke (element 10..50, 40px circle)
    "logo_svg": (67, 86),         # accent glyph (element 64..90, 26px)
    "logo_text": (101, 158),      # "Notes" 20px/600/-0.2px
    "search_pill": (519, 1078),   # min(560px,46vw), 42px, radius 21, --surface-2
    "new_btn": (1436, 1475),      # 40px accent circle, margin-left 2px
    "topbar_bg": (19, 19, 20),    # --bg: the web topbar is transparent
    "card_bg": (27, 28, 29),      # --surface
    "red_card_bg": (92, 43, 41),  # #5C2B29
    "grid_col_w": 183.5,          # (400 - 12) / 2 columns
    "card_h": 170,
}


def close(px, t, tol=8):
    return all(abs(a - b) <= tol for a, b in zip(px[:3], t))


def runs_of(im, target, tol, y0, y1, minw=3, step=1):
    w = im.size[0]
    vals = [any(close(im.getpixel((x, y)), target, tol) for y in range(y0, y1)) for x in range(0, w, step)]
    out, cur = [], None
    for i, v in enumerate(vals):
        if v and cur is None:
            cur = i * step
        elif not v and cur is not None:
            if (i * step) - cur >= minw:
                out.append((cur, i * step - 1))
            cur = None
    if cur is not None:
        out.append((cur, w - 1))
    return out


def measure(path):
    im = Image.open(path).convert("RGB")
    w, h = im.size
    m = {"size": [w, h]}
    m["menu_icon"] = runs_of(im, (154, 160, 166), 14, 8, 58, minw=6)[:1]
    accents = runs_of(im, (174, 203, 250), 10, 8, 58, minw=6)
    m["logo_svg"] = accents[:1]
    m["new_btn"] = accents[1:2]
    txt = runs_of(im, (232, 234, 237), 12, 8, 58, minw=8)
    m["logo_text"] = [r for r in txt if r[0] < 300][:1]
    m["search_pill"] = runs_of(im, (35, 36, 37), 3, 8, 58, minw=40)[:1]
    m["topbar_bg"] = im.getpixel((700, 3))
    m["card_bg_pixels"] = sum(1 for px in im.crop((274, 100, 664, 420)).getdata() if px == (27, 28, 29))
    m["red_card_pixels"] = sum(1 for px in im.crop((274, 100, 664, 860)).getdata() if px == (92, 43, 41))
    boxes, cur = [], None
    for y in range(100, 860):
        row = im.crop((276, y, 652, y + 1)).getdata()
        hit = sum(1 for px in row if px == (27, 28, 29)) >= 12
        if hit and cur is None:
            cur = y
        elif not hit and cur is not None:
            boxes.append((cur, y - 1))
            cur = None
    if boxes:
        y0, y1 = boxes[0]
        xs = [x for x in range(276, 652) for y in (y0, (y0 + y1) // 2, y1) if im.getpixel((x, y)) == (27, 28, 29)]
        m["first_card"] = {"y": [y0, y1], "x": [min(xs), max(xs)] if xs else None,
                           "w": (max(xs) - min(xs) + 1) if xs else None, "h": y1 - y0 + 1}
    m["statusbar_ink"] = runs_of(im, (111, 116, 123), 20, h - 25, h - 2, minw=6)[:2]
    return m


def show(tag, m):
    def rng(key):
        v = m.get(key)
        if not v:
            return "-"
        return f"{v[0][0]}..{v[0][1]} ({v[0][1] - v[0][0] + 1}px)"

    print(f"--- {tag} {m['size'][0]}x{m['size'][1]}")
    print(f"  menu_icon    {rng('menu_icon'):<20} web {WEB['menu_icon'][0]}..{WEB['menu_icon'][1]}")
    print(f"  logo_svg     {rng('logo_svg'):<20} web {WEB['logo_svg'][0]}..{WEB['logo_svg'][1]}")
    print(f"  logo_text    {rng('logo_text'):<20} web {WEB['logo_text'][0]}..{WEB['logo_text'][1]}")
    print(f"  search_pill  {rng('search_pill'):<20} web {WEB['search_pill'][0]}..{WEB['search_pill'][1]}")
    print(f"  new_btn      {rng('new_btn'):<20} web {WEB['new_btn'][0]}..{WEB['new_btn'][1]}")
    print(f"  topbar_bg    {m['topbar_bg']}  web {WEB['topbar_bg']}")
    print(f"  card_bg_px   {m['card_bg_pixels']}  red_card_px {m['red_card_pixels']}")
    fc = m.get("first_card")
    if fc:
        print(f"  first_card   x {fc['x'][0]}..{fc['x'][1]} w={fc['w']} y {fc['y'][0]}..{fc['y'][1]} h={fc['h']}"
              f"   web w={WEB['grid_col_w']} h={WEB['card_h']}")
    print(f"  statusbar    {m['statusbar_ink']}")


if __name__ == "__main__":
    show("NATIVE", measure(sys.argv[1]))
    if len(sys.argv) > 3 and sys.argv[2] == "--web":
        show("WEB", measure(sys.argv[3]))