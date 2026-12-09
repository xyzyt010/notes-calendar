"""mksxs_v2.py - side-by-side composite for every verified frame, with the CURRENT
scores.

Same layout as mksxs.py, reading the rounds the v1.1.63 verification actually
used: notes verG 541 and calendar vfyC 440, both byte-identical across their
three rounds.  The scores in the captions are the ones this build measures, not
the ones an earlier build measured.
"""
import os

from PIL import Image, ImageDraw, ImageFont

BASE = os.environ.get("SXS_DIR", r"C:\Users\hemsh_sfya5gq\AppData\Local\Temp")
ROOT = os.path.join(BASE, os.environ.get("SXS_FRAMES", "frames2"))
OUT = os.path.join(BASE, os.environ.get("SXS_OUT", "sxs-v2"))
os.makedirs(OUT, exist_ok=True)

G = {}


def add(group, label, native, web, score, note=""):
    G.setdefault(group, []).append((label, native, web, score, note))


# ---------------- NOTES: the login loop ----------------
add("notes-01-login-loop", "login gate", "login-gate.png", "login-gate.png",
    "mean 0.997  %px>12 0.868  dx0 dy0")
add("notes-01-login-loop", "wrong password", "wrong-password.png", "wrong-password.png",
    "mean 1.034  %px>12 0.902  dx0 dy0")
add("notes-01-login-loop", "board after unlock", "unlock-board.png", "unlock-board.png",
    "mean 1.386  %px>12 2.591  dx0 dy0", "was 9.201 before the unlock race was fixed")
add("notes-01-login-loop", "lock re-gate", "lock-re-gate.png", "lock-re-gate.png",
    "mean 1.000  %px>12 0.869  dx0 dy0", "was 3.474")

# ---------------- NOTES: the five views ----------------
add("notes-02-views", "all notes", "view-all.png", "view-all.png",
    "mean 1.386  %px>12 2.591  dx0 dy0")
add("notes-02-views", "pinned", "view-pinned.png", "view-pinned.png",
    "mean 1.017  %px>12 1.907  dx0 dy0")
add("notes-02-views", "favorites", "view-favorites.png", "view-favorites.png",
    "mean 0.821  %px>12 1.642  dx0 dy0")
add("notes-02-views", "archive", "view-archive.png", "view-archive.png",
    "mean 0.815  %px>12 1.640  dx0 dy0")
add("notes-02-views", "trash", "view-trash.png", "view-trash.png",
    "mean 0.817  %px>12 1.629  dx0 dy0")

# ---------------- NOTES: the board states ----------------
add("notes-03-states", "card hover", "card-hover.png", "card-hover.png",
    "mean 1.395  %px>12 2.642  dx0 dy0")
add("notes-03-states", "sidebar toggled", "sidebar-toggled.png", "sidebar-toggled.png",
    "mean 1.063  %px>12 2.375  dx0 dy1")
add("notes-03-states", "compact 900px breakpoint", "compact-900.png", "compact-900.png",
    "mean 0.509  %px>12 0.844  dx0 dy0", "best notes surface")

# ---------------- NOTES: the editor and its head ----------------
add("notes-04-editor", "editor open", "editor-open.png", "editor-open.png",
    "mean 1.847  %px>12 3.373  dx0 dy0")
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
    "mean 2.958  %px>12 3.960  dx0 dy0", "the kbd badge is now always drawn")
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
    "mean 1.187  %px>12 0.992  dx0 dy-1", "logo 18 units wide; hover state removed")
add("cal-01-gate-and-views", "month", "cal-10-month.png", "cal-10-month.png",
    "mean 2.054  %px>12 3.055  dx0 dy0", "was 2.298")
add("cal-01-gate-and-views", "day", "cal-11-day.png", "cal-11-day.png",
    "mean 1.699  %px>12 3.379  dx0 dy0", "was 2.117")
add("cal-02-views", "week", "cal-12-week.png", "cal-12-week.png",
    "mean 2.282  %px>12 4.214  dx0 dy0", "was 2.503")
add("cal-02-views", "year", "cal-13-year.png", "cal-13-year.png",
    "mean 3.578  %px>12 5.178  dx1 dy0", "was 3.713")
add("cal-02-views", "create-event dialog", "cal-20-modal.png", "cal-20-modal.png",
    "mean 1.753  %px>12 2.724  dx-1 dy-1", "was 1.803")
add("cal-03-chrome", "sidebar collapsed", "cal-30-sidebar-toggled.png",
    "cal-30-sidebar-toggled.png", "mean 1.451  %px>12 2.180  dx0 dy0", "was 1.655")
add("cal-03-chrome", "today", "cal-40-today.png", "cal-40-today.png",
    "mean 1.894  %px>12 2.957  dx0 dy0", "was 2.137")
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
        rows.append((label, a.crop((0, 0, a.width, h)), b.crop((0, 0, b.width, h)),
                     score, note))

    F1, F2 = font(26), font(19)
    CAP = 46
    W = max(r[1].width for r in rows) + max(r[2].width for r in rows) + 24
    H = sum(CAP + r[1].height + 12 for r in rows) + 58
    im = Image.new("RGB", (W, H), (24, 24, 26))
    d = ImageDraw.Draw(im)
    y = 0
    d.text((14, 14),
           "NATIVE  (left)   vs   DEPLOYED WEBAPP  (right)      -  " + group,
           font=F1, fill=(235, 235, 235))
    y = 52
    for label, a, b, score, note in rows:
        d.rectangle([0, y, W, y + CAP], fill=(40, 42, 45))
        d.text((12, y + 10), label, font=F1, fill=(180, 220, 255))
        tw = d.textlength(score, font=F2)
        d.text((W - tw - 14, y + 13), score, font=F2, fill=(200, 200, 200))
        y += CAP
        d.rectangle([0, y, a.width, y + a.height], outline=(70, 70, 72))
        im.paste(a, (0, y))
        x2 = a.width + 24
        d.rectangle([x2, y, x2 + b.width, y + b.height], outline=(70, 70, 72))
        im.paste(b, (x2, y))
        d.text((4, y + 4), "NATIVE", font=F2, fill=(150, 200, 150))
        d.text((x2 + 4, y + 4), "WEB", font=F2, fill=(200, 180, 150))
        y += a.height + 12
        if note:
            d.text((12, y - 4), note, font=F2, fill=(255, 220, 140))
            y += 24
    im.save(os.path.join(OUT, group + ".png"))
    print(f"{group:26s} {im.width}x{im.height}  {len(items)} frame(s)")


for g, items in G.items():
    build(g, items)
print("\nALL COMPOSITES ->", OUT)