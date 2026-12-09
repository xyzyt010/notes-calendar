"""tmp_mkcomposites.py - side-by-side native|web composites, one per page/section.

Every verified frame in this session's loops, laid out as native on the left and
the deployed app on the right, with the frame's measured mean/%px>12 and dx/dy
above it.  Each composite covers one page or one section, so the visual
comparison the objective asks for is available for each of them.

Frames whose web counterpart is a different size (the notes' compact breakpoint)
are shown at their own size; the caption carries the size.
"""
import os

from PIL import Image, ImageDraw, ImageFont

BASE = os.environ.get("SXS_DIR", r"C:\Users\hemsh_sfya5gq\AppData\Local\Temp")
ROOT = os.path.join(BASE, "frames", "frames")   # from pullsxs.sh
OUT = os.path.join(BASE, "sxs-all")
os.makedirs(OUT, exist_ok=True)

# label -> (native, web, score text, note)
G = {}


def add(group, label, native, web, score, note=""):
    G.setdefault(group, []).append((label, native, web, score, note))


# ---------------- NOTES: the login loop ----------------
add("notes-01-login-loop", "login gate", "login-gate.png", "login-gate.png",
    "mean 0.997  %px>12 0.868  dx0 dy0")
add("notes-01-login-loop", "wrong password", "wrong-password.png", "wrong-password.png",
    "mean 1.034  %px>12 0.902  dx0 dy0")
add("notes-01-login-loop", "board after unlock", "unlock-board.png", "unlock-board.png",
    "mean 1.390  %px>12 2.594  dx0 dy0")
add("notes-01-login-loop", "lock re-gate", "lock-re-gate.png", "lock-re-gate.png",
    "mean 1.000  %px>12 0.869  dx0 dy0")

# ---------------- NOTES: the five views ----------------
add("notes-02-views", "all notes", "view-all.png", "view-all.png",
    "mean 1.390  %px>12 2.594  dx0 dy0")
add("notes-02-views", "pinned", "view-pinned.png", "view-pinned.png",
    "mean 1.021  %px>12 1.910  dx0 dy0")
add("notes-02-views", "favorites", "view-favorites.png", "view-favorites.png",
    "mean 0.824  %px>12 1.645  dx0 dy0")
add("notes-02-views", "archive", "view-archive.png", "view-archive.png",
    "mean 0.819  %px>12 1.643  dx0 dy0")
add("notes-02-views", "trash", "view-trash.png", "view-trash.png",
    "mean 0.821  %px>12 1.632  dx0 dy0")

# ---------------- NOTES: the board states ----------------
add("notes-03-states", "card hover", "card-hover.png", "card-hover.png",
    "mean 1.399  %px>12 2.645  dx0 dy0")
add("notes-03-states", "sidebar toggled", "sidebar-toggled.png", "sidebar-toggled.png",
    "mean 1.063  %px>12 2.375  dx0 dy1")
add("notes-03-states", "compact 900px breakpoint", "compact-900.png", "compact-900.png",
    "mean 0.509  %px>12 0.844  dx0 dy0",
    "both 1125x635 - first ever comparison of this frame")

# ---------------- NOTES: the editor and its head ----------------
add("notes-04-editor", "editor open", "editor-open.png", "editor-open.png",
    "mean 1.853  %px>12 3.376  dx0 dy0")
add("notes-04-editor", "head pin hover", "head-pin.png", "head-pin.png",
    "mean 2.059  %px>12 3.507  dx0 dy0")
add("notes-04-editor", "head favorite hover", "head-fav.png", "head-fav.png",
    "mean 2.051  %px>12 3.504  dx0 dy0")
add("notes-04-editor", "head archive hover", "head-archive.png", "head-archive.png",
    "mean 2.057  %px>12 3.507  dx0 dy0")
add("notes-04-editor", "head colour hover", "head-color.png", "head-color.png",
    "mean 2.051  %px>12 3.503  dx0 dy0")
add("notes-04-editor", "head copy hover", "head-copy.png", "head-copy.png",
    "mean 2.057  %px>12 3.507  dx0 dy0")
add("notes-04-editor", "head trash hover", "head-trash.png", "head-trash.png",
    "mean 2.050  %px>12 3.503  dx0 dy0")

# ---------------- NOTES: search ----------------
add("notes-05-search", "search focus", "search-focus.png", "search-focus.png",
    "mean 2.958  %px>12 3.960  dx0 dy0")
add("notes-05-search", "search hit", "search-hit.png", "search-hit.png",
    "mean 2.911  %px>12 3.533  dx0 dy0")
add("notes-05-search", "search none", "search-none.png", "search-none.png",
    "mean 2.392  %px>12 2.775  dx0 dy0")

# ---------------- NOTES: the popover ----------------
add("notes-06-popover", "colour popover", "colorpop.png", "colorpop.png",
    "mean 2.283  %px>12 3.784  dx0 dy0")
add("notes-06-popover", "swatch hover", "swatch-hover.png", "swatch-hover.png",
    "mean 2.300  %px>12 3.794  dx0 dy0")
add("notes-06-popover", "copy flash", "copy-flash.png", "copy-flash.png",
    "mean 3.035  %px>12 3.888  dx0 dy0")

# ---------------- CALENDAR ----------------
add("cal-01-gate-and-views", "login gate", "cal-00-login-gate.png", "cal-00-login-gate.png",
    "mean 1.212  %px>12 1.007  dx0 dy-1")
add("cal-01-gate-and-views", "month", "cal-10-month.png", "cal-10-month.png",
    "mean 2.298  %px>12 3.181  dx0 dy0")
add("cal-01-gate-and-views", "day", "cal-11-day.png", "cal-11-day.png",
    "mean 2.117  %px>12 3.897  dx-1 dy0")
add("cal-02-views", "week", "cal-12-week.png", "cal-12-week.png",
    "mean 2.503  %px>12 4.604  dx-1 dy0")
add("cal-02-views", "year", "cal-13-year.png", "cal-13-year.png",
    "mean 3.713  %px>12 5.263  dx1 dy0")
add("cal-02-views", "create-event dialog", "cal-20-modal.png", "cal-20-modal.png",
    "mean 1.803  %px>12 2.818  dx-1 dy-1")
add("cal-03-chrome", "sidebar collapsed", "cal-30-sidebar-toggled.png",
    "cal-30-sidebar-toggled.png", "mean 1.655  %px>12 2.297  dx0 dy0")
add("cal-03-chrome", "today", "cal-40-today.png", "cal-40-today.png",
    "mean 2.137  %px>12 3.083  dx0 dy0")
add("cal-04-hovers", "today-btn hover", "hov-today-btn.png", "hov-today-btn.png",
    "mean 2.120  %px>12 3.180  dx0 dy0")
add("cal-04-hovers", "create-btn hover", "hov-create-btn.png", "hov-create-btn.png",
    "mean 2.123  %px>12 3.174  dx0 dy0")
add("cal-04-hovers", "week-day-col hover", "hov-week-day-col.png", "hov-week-day-col.png",
    "mean 2.765  %px>12 5.899  dx-1 dy0")


def font(sz):
    for cand in ("segoeuib.ttf", "DejaVuSans-Bold.ttf", "arialbd.ttf", "arial.ttf"):
        p = os.path.join("C:\\Windows\\Fonts", cand)
        if os.path.exists(p):
            return ImageFont.truetype(p, sz)
    return ImageFont.load_default()


def build(group, items):
    rows = []
    for label, nat, web, score, note in items:
        a = Image.open(os.path.join(ROOT, "n", nat)).convert("RGB")
        b = Image.open(os.path.join(ROOT, "w", web)).convert("RGB")
        h = min(a.height, b.height)
        a = a.crop((0, 0, a.width, h))
        b = b.crop((0, 0, b.width, h))
        rows.append((label, a, b, score, note))

    F1, F2 = font(26), font(19)
    CAP = 46          # caption bar above each pair
    COLW = 30         # each column's header strip
    W = max(r[1].width for r in rows) + max(r[2].width for r in rows) + 24
    H = sum(CAP + r[1].height + 12 for r in rows) + 58
    im = Image.new("RGB", (W, H), (24, 24, 26))
    d = ImageDraw.Draw(im)
    y = 0
    d.text((14, 14), "NATIVE  (left)   vs   DEPLOYED WEBAPP  (right)      -  " + group,
           font=F1, fill=(235, 235, 235))
    y = 52
    for label, a, b, score, note in rows:
        d.rectangle([0, y, W, y + CAP], fill=(40, 42, 45))
        d.text((12, y + 10), label, font=F1, fill=(180, 220, 255))
        tw = d.textlength(score, font=F2)
        d.text((W - tw - 14, y + 13), score, font=F2, fill=(200, 200, 200))
        y += CAP
        d.rectangle([0, y, 0 + a.width, y + a.height], outline=(70, 70, 72))
        im.paste(a, (0, y))
        x2 = a.width + 24
        d.rectangle([x2, y, x2 + b.width, y + b.height], outline=(70, 70, 72))
        im.paste(b, (x2, y))
        # column headers
        d.text((4, y + 4), "NATIVE", font=F2, fill=(150, 200, 150))
        d.text((x2 + 4, y + 4), "WEB", font=F2, fill=(200, 180, 150))
        y += a.height + 12
        if note:
            d.text((12, y - 4), note, font=F2, fill=(255, 220, 140))
            y += 24
    p = os.path.join(OUT, group + ".png")
    im.save(p)
    print(f"{group:26s} {im.width}x{im.height}  {len(items)} frame(s)")


for g, items in G.items():
    build(g, items)
print("\nALL COMPOSITES ->", OUT)