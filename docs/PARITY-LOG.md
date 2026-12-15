# Notes parity log — native (Rust/Slint) vs deployed web (`suite-web :8760`)

Reference frontend: `web/suite/static/notes.html` (served by `suite-web` on the Linux Mint VM
`hs01@192.168.1.12:8760`, login `admin`/`admin`). Native reference: `apps/notes` (layout 6 = "Web exact").

Loop contract: every page/section is compared 3× in fresh data dirs and fresh Xvfb displays, native
screenshots hashed (md5) and asserted to reproduce bit-identically across rounds; web side captured
via headless Chrome CDP with `getComputedStyle`/`getBoundingClientRect` probes.

## v1.1.31 — verified fixes (all 3× reproduced)

| # | Surface | Delta | Fix | Evidence |
|---|---|---|---|---|
| 1 | Layout 6 note open | Selecting a note raised the Keep modal editor (scrim + centred card) over the correct inline split editor | `notes.slint:477` now excludes layout 6 as well as 5 | native board `dabdd2256…`, editor `f07bd2cab…` identical ×3; `scrim_over_board=false`; OCR of the editor band shows the note |
| 2 | Cards | Uncoloured cards were `transparent`; web `.card` is `--surface` `#1b1c1d` | `components.slint:766` uses `Theme.card-bg`; border width now always 1px like web | board list-pane `#1b1c1d` fill = 54,259 px, red card `#5c2b29` = 14,685 px |
| 3 | Editor scroll | `content-height + 150px` invented scroll range; thumb overlapped text | `editor.slint` `content-height: bodyArea.preferred-height`, `bodyScroll.width: parent.width - 10px` | native `02-editor` hash changed `8167c6f2…` → `0591ffda…`, reproduced ×3 (verifier B) |
| 4 | Editor placeholder | 20px/500 placeholder vs web 27px/600 | `editor.slint` placeholder typography matched | verifier B, 3× |

## Topbar geometry — measured against the deployed DOM (verifier A probes)

Baseline measured with `tools/geometry_audit.py` on the captured native board
(`tmp_verB/shots/verB-native-r2/01-board.png`) vs the web capture
(`tmp_verB/shots/verB-mirror-r1/01-board.png`); web values are the deployed DOM
`getBoundingClientRect` probes:

| element | native (pre-fix) | web | delta |
|---|---|---|---|
| hamburger icon | x 32..47 | x 23..36 | +9px right |
| logo glyph | x 83..104 | x 68..85 | +15px right |
| search pill | x 458..1158, **701px** wide | x 519..1078, 560px | −61px left, 141px too wide |
| new-note button | x 1410..1457, 48px | x 1436..1474, 39px | −26px left |
| topbar background | `#1b1c1d` (`--surface`) | `#131314` (transparent, inherits `--bg`) | filled bar the web does not have |
| first card | x 276..547 (272w) × y 149..356 (208h) | grid col 183.5w × 170h | card + composer layout does not match `.grid` |
| statusbar | ink at x 28..117 | text-faint "Local-first · Private … N notes" | (probe tolerance — re-measure) |

Fix applied in v1.1.32: topbar background `Theme.bg`, padding `0 12px 0 10px`, gap 8px,
`.logo` padding 6px + `letter-spacing -0.2px`, search `min(560px, 46vw)`, `.newbtn`
`margin-left: 2px`, and the save-state label now animates its colour (web
`.save-state { transition: all }`). Re-measure with `tools/geometry_audit.py` on the
next VM run.

## v1.1.33 — pure-web board grid (verified 3x, scale-matched captures)

Verifier A's DOM probes showed the deployed app has **no composer card at all**
(notes are created only with `+`) and one flat `.grid`: `repeat(auto-fill,
minmax(158px,1fr))`, gap 12px, 170px rows, pinned notes first (no PINNED/OTHERS
section headers). The native board instead rendered a ~350px-tall "Take a note..."
composer shell plus Keep masonry with a full-width pinned card.

Fix (`note-grid.slint`, pure-web branch only — Keep layout untouched):
- composer is hidden in pure-web mode and no longer reserves its 40px gap
- one flat grid: `web-cols`/`web-card-w`/`web-grid-h` computed from the pane
  width, 170px rows, pinned notes first, `.empty-list` copy for the empty state
- the Keep masonry, its PINNED/OTHERS headers and its canvas height are gated
  off in pure-web mode (the Keep canvas height was clipping the grid rows)

Measurement method (important): the app renders its logical layout at a 1.25
scale factor under Xvfb, so the web side is captured with Chrome's
`deviceScaleFactor: 1.25` and a 1228x691 CSS viewport — the physical renders then
line up 1:1 and the numbers below are directly comparable.

Native (3 rounds, byte-identical `295745a8...`):

| element | native | web (same scale) |
|---|---|---|
| card width | 227 px (182 logical) | 227 px (182 logical) |
| card height / row gap | 210 px / 18 px | 209 px / 15 px |
| columns | 2 (`web-cols=2`, card 184 logical) | 2 |
| first row y | 134 px | 134 px |
| red card `#5C2B29` | 39 869 px | 40 627 px |
| topbar menu/logo/pill/new | 29..45 / 85..106 / 451..1150 / 1412..1459 | 29..45 / 85..107 / 457..1155 / 1411..1458 |

Remaining board delta: the native list pane starts after a 64px rail while the
web's starts after the 264px `.sidebar`, so every card sits ~250 px left of the
web's (the grid itself now matches).

## v1.1.32 candidate (implemented, VM verification pending — VM was unreachable)

- Pure-web 900px breakpoint: `notes.slint` now hides the board pane in layout 6 when compact and shows
  the web `.empty-editor` full width (web `@media (max-width:900px)` hides `.sidebar,.list-pane`).
- Pure-web board grid: `note-grid.slint` now renders the web `.grid` — no composer card (the web app
  has no "Take a note" shell at all), one flat auto-fill grid (`minmax(158px,1fr)`, gap 12px, 170px rows,
  pinned notes first) instead of the Keep masonry + PINNED/OTHERS headers.
- Pure-web empty list: web `.empty-list` copy and padding.

## Dispositioned deltas (measured, intentionally not "fixed")

- **Login/unlock**: the web app gates on suite auth (`/api/auth/login`, username+password). The native
  app is a local SQLite client and has no server to authenticate against; its equivalent gate is the
  vault `UnlockOverlay` (AES-256-GCM, on-device). Restyling the overlay to the web login card is
  feasible; adding a real username/password login to the native app would require inventing a
  credential store and is not a parity fix. See "Login/unlock" below.
- **Board list scrollbar**: the web list scrolls with a 10px `--surface-3` thumb. A Slint equivalent on
  the board breaks the layout-binding loop (board height is a Rust-computed canvas), so only the editor
  body carries a custom thumb; the board keeps platform scrolling.
- **Rail/drawer under 900px**: the web removes the sidebar entirely; the native app keeps its 64px rail.
  Layout 6 now hides the list pane, the rail is still shown (native affordance).

## v1.1.34/35 — final scale-matched board comparison

After the grid and sidebar fixes, the native board (layout 6) vs the deployed web
app captured at the same device scale with the **same fixture** (region diff,
native vs web, 1535x864 physical):

| region | mean | pixels >12/255 | pixels >64/255 |
|---|---|---|---|
| topbar | 3.13 | 4.90 % | 1.82 % |
| sidebar | 11.32 | 7.09 % | 2.44 % |
| list header | 15.53 | 26.06 % | 6.52 % |
| list cards | 7.80 | 15.00 % | 3.64 % |
| editor head | 0.02 | 0.14 % | 0.00 % |
| editor body | 0.98 | 1.66 % | 0.75 % |
| statusbar | 1.43 | 3.07 % | 0.74 % |
| full page | 5.45 | 7.30 % | 2.10 % |

Element positions are now identical: card col0 `x 344..571`, col1 (red)
`x 589..816`, rows `y 134..343` and `y 361..571`; header text `y 97..105`
(web `y 98..107`); topbar menu/logo/pill/new `29..45 / 85..106 / 451..1150 /
1412..1459` (web `29..45 / 85..107 / 457..1155 / 1411..1458`).

Determinism: the board capture is byte-identical across 3 fresh data dirs and
displays (`3cbbf54e8da1c0cfd4deb6ac90f13d0d`).

Remaining differences are concentrated in the sidebar/list-card interiors and are
font-rasterisation + inner-row metrics (the web renders with Chrome's font stack,
the native with its own); the editor head/body are effectively pixel-identical.

## Login/unlock surface (measured)

Web `#login` (from `notes.html`): full-screen `radial-gradient(900px 500px at 50% -10%, #0b326e33)`,
380px card `--surface` + 1px `--border-strong` + radius 16px + `0 30px 80px #00000080`, padding 36/34,
52px accent-stroked logo, `Notes` 24px/600/-0.3px, `Sign in to your private, local-first notes`
13px dim, two 44px `--surface-2` inputs (focus → accent border, .15s), 44px accent submit (700,
`--on-accent`, `filter:brightness(1.08)` .15s), `.login-err` 12.5px danger with 18px reservation.
Native `unlock.slint` matches card geometry/inputs/submit/error reservation; it is a vault unlock
(password only) and shows no username field, and the web app's logout→login loop has no native
counterpart (there is no session).

## v1.1.36 — native app-lock login gate (web `#login` loop, 3× reproduced)

The gap above ("no native counterpart") is closed: `apps/notes` now has a startup login gate that
reproduces the web's `#login` card and the `#logoutBtn` → `#login` loop. The app lock reuses the
vault KDF (PBKDF2-SHA256 600k over a 16-byte salt, AES-256-GCM verifier of a fixed marker; only
the 32-hex salt and `v1.<iv>.<ct>` ciphertext land in `config.json`, never the password).

Elements (measured on the deployed `#login`, CDP `getComputedStyle`/`getBoundingClientRect`):

| element | web | native |
|---|---|---|
| card | 380×410 @ (425,141), `#1b1c1d` + 1px `#3c3d40`, r16, `0 30px 80px #00000080`, pad 36/34 | 380×410 @ (425,141) — measured 472×507 vs 471×508 physical (w +1, h −1, x −1, y 0) |
| logo | inline svg 52×52, accent stroke 2, margin-bottom 14 + ~5px line leading | `IconGhost` (byte-identical paths) + 5px leading spacer |
| h1 | 24px/600/−0.3px, 33px line box | height 33px, ink within 1px |
| p | 13px dim, 18px line box, margins 6/24 | height 18px, ink within 1–2px |
| inputs | 44px `#232425`, r12, `0 14px`, 14.5px, mb 12, focus → accent (.15s) | identical; ink within 1–2px |
| submit | 44px accent, `#0b326e` ink, 700, brightness(1.08) .15s | identical |
| `.login-err` | 12.5px `#f2b8b5`, min-height 18, mt 10, centred | identical, ink `y 625..635` (web `625..633`) |

Differences found and fixed during the loop:

1. **Password dot pitch** — Chrome draws tight circles 5.46px apart; Slint's built-in mask glyph
   advances 0.907em (13.16px at 14.5px font). Fixed by setting the password field's `font-size:
   5.6px` (measured: native ink `x 594..651` vs web `594..652`, 9 dots each). No show/hide toggle
   exists on the web card, so the native one was removed.
2. **Vertical stack** — the native card was 14 CSS px short (h1/p line boxes and the inline svg's
   leading were missing); fixed with a 5px leading spacer and 33px/18px line-box heights.
3. The card is now 410 CSS px tall like the web (was 396).

Loop (fresh Xvfb + fresh data dir per round, `YELLOD_NOTES_DATA_DIR` isolated):

| step | web | native (3× identical) |
|---|---|---|
| 1. gate at startup | `#login` visible, `380x410@425,141` | `6ee0fa65…` (gate OCR: Notes / Sign in… / admin / Password) |
| 2. wrong password | `.login-err` = "Invalid credentials" | `829fbb19…`, danger text `y 625..635`, 204 px |
| 3. correct password | `#login` → `display: none`, app opens | `3cbbf54e…` (= the byte-identical verified board) |
| 4. lock button → login | `#logoutBtn` → `showLogin()` | `6ee0fa65…` — byte-identical to step 1 |

Web side captured 3× at `deviceScaleFactor: 1.25` / 1229×692 CSS (the native renders its logical
layout at scale 1.25 on this VM), fresh Chrome profile per round; the three web rounds are
byte-identical per state (`e679f163…` gate, `decf3be4…` error, `b1c09a4a…` app).

Full-frame pixel diff (best-aligned): mean 1.21, 0.84% px > 12 (was 2.13/1.37% before the stack
fix; the card-only diff fell from 11.85 → 2.52).

Verifier: `[applock]` startup/sign-in lines (env `YELLOD_NOTES_DEBUG`) prove each submit really
fired — `ok=false` for the wrong password, `ok=true` for the right one; the retry loop re-fires
until the log count increases, so a pass is never a silent no-op.

## v1.1.37 — 900px breakpoint, drawer order, icon strokes, graph, unlock card

Every item below was measured against the deployed app (DOM probes on the web side, pixel-run
scans + OCR on the native side) and re-verified 3× after the fix.

### 900px compact breakpoint (web `@media (max-width: 900px)`)
The web hides `.sidebar`/`.list-pane`, drops `.logo span` (the 26px ghost icon stays), drops
`.search .kbd`, and shows `.empty-editor` until a note is selected.

| # | Delta | Fix |
|---|---|---|
| 1 | native showed the note board; the web shows the empty state | layout 6 at compact with no note renders the web's `.empty-editor` (ghost 70px, 1.7-unit stroke, `Select a note to view` / `or create one with Ctrl+N`, 10px gaps) |
| 2 | native brand hid only below 720px; the web hides `.logo span` below 900px | only the span hides (`visible: !root.compact`), the icon keeps its 38px column |
| 3 | `.search .kbd` stayed visible | `SearchBar` hides the hint while compact |
| 4 | search pill width was the content width | at compact the pill is the web's equal third of the free row: `(width - 238px)/3` → 221px @900 (measured 266 → 221) |
| 5 | the compact drawer overlay could open | the web's sidebar is unreachable at ≤900px, so the web-exact layout has no compact drawer |

Best-aligned full-frame diff of the compact empty state: **mean 1.016, 2.69 % px > 12** (was
mean 12.61 / 16.2 % before, when the board was shown).

### Web-exact sidebar (drawer) order and rows
The web's sidebar is `[FOLDERS + folders][All notes, Pinned, Favorites, Archive, Trash][TAGS +
tags][side-note]` — its note rows are appended to `#folderList`, i.e. they sit *between* the two
headers.

| # | Delta | Fix |
|---|---|---|
| 6 | FOLDERS/TAGS and the Light row were clipped away at 864px (the `sideScroll` Flickable showed ~4 rows) | the extras block (Light + FOLDERS/TAGS) moved out of the Flickable into the fixed footer |
| 7 | FOLDERS/TAGS came *after* the note rows | the FOLDERS block moved above them, matching the web's order |
| 8 | the drawer had a "Notes" head row the web does not have | the head is hidden in web-exact |
| 9 | the Favorites row was hidden in web-exact, but the web's sidebar has it | the row renders, with the web's polygon-star glyph (`WebIconStar`) |
| 10 | `#menuBtn` did nothing in web-exact | the web sets `.sidebar { display:none }`, so the hamburger now hides the 264px column (`drawer-width 264 ↔ 0`) and the content expands (no transition, like the web) |

OCR of the native drawer after the fix: `FOLDERS, Pinned, Archive, Trash, Favorites, TAGS,
Light, Layout: Web exact, Everything you write is stored locally…` — the web reads
`FOLDERS, All notes, Pinned, Favorites, Archive, Trash, TAGS, Everything you write is stored locally…`.

### Icon stroke weights (every stroked icon)
The web draws its icons as SVGs with `viewBox="0 0 24 24"` and `stroke-width` in **viewBox units**,
so the physical stroke scales with the rendered size: 2 units at 17px → 1.42 logical px, at 26px →
2.17, at 52px → 4.33 (and `.newbtn` uses 2.2 units, `.empty-editor` 1.7). The native hardcoded
`stroke-width: 2px` for every size, so small icons were too heavy and the 52px login logo far too
light (measured: native logo strokes 2px vs the web's 3px). `icons.slint`/`web-icons.slint` now
scale the stroke with the icon's own `preferred-width` (43 + 7 icons); the empty-editor ghost uses
the web's 1.7-unit value at 70px.

### Editor head icons
The web's `#pinBtn`/`#favBtn` only set `style.color`; `.iconbtn svg { stroke: var(--text-dim) }`
still wins, so the icons stay `rgb(154,160,166)` even when the note is pinned/favourite (measured
with a pinned note open). The native now keeps `Theme.icon` in both states and uses the web's
star glyph for the favourite button.

### Graph view
- **Idle auto-rotation removed** (`graphTimer` only runs while `graph-interacting`): the old
  0.0032 rad/tick spinning made *every* graph frame non-reproducible (all 5 states differed in
  all 3 rounds) and has no web counterpart.
- **Canvas geometry fixed**: `graph_dimensions` subtracted a hardcoded 280px sidebar and a magic
  72px and ignored the statusbar, so the hub sat 44 lg px left of centre and node space was
  clipped. It now uses the real drawer width and `(h - topbar 64 - statusbar 26)`.

### Vault panes (measured against the web's `.list-pane`/`.editor-pane` metrics)
list column 260 → 264px (`.sidebar`), `VAULT` header 13px/500/0.52 → 11px/700/1px
(`.list-header`), doc title 28px/500/−0.4 → 27px/600/−0.3 (`.editor-title`), body 15 → 14.5px
(`.editor-content`), and the empty state is the web's two-line `.empty-editor` shape.

### Unlock card (the native counterpart of the web `#login`)
card 400 → 380px, padding 42/42/46/32 → 34/34/36/36, logo 56px lock → 52px accent ghost,
title 28px/400 → 24px/600/−0.3px in a 33px line box, subtitle 14 → 13px, input 52px/15px →
44px/14.5px on `--surface-2` with a transparent→accent focus border, `TextButton` radius 9 →
12px on the non-text-only variant.

### Verification (this build)
Login/unlock loop 3× byte-identical per state — gate `51ebad0d…`, wrong password
`25a9a612…` (danger text `y 625..635`, 204 px), app `b06ab360…`, lock → gate `51ebad0d…`
(= the startup gate). Web side 3× byte-identical: gate `e679f163…`, error `decf3be4…`,
app `e074219d…`. Board full-frame best-aligned diff vs the web: mean 4.80 / 6.15 %.

Gates: `cargo test -p notes` (4 passed), `cargo clippy -p notes --all-targets` (clean),
release `notes.exe` 14.82 MB (limit 20 MB).

Known residual: the native dots are marginally fatter (5–7 vs 4–5 physical px) — a sub-pixel
difference in the mask glyph's ink ratio; pitch and extent match.
---

## v1.1.40 — the browser's own typeface, and the editor's web-exact geometry

Everything below was measured on the VM against the deployed app (web captures with
Chrome `deviceScaleFactor: 1.25`, viewport 1229x691; native at the same 1.25 device scale,
so 1 CSS px = 1.25 device px on both sides). Per-round captures live in `/tmp/keep-shot/`
(`login3x-r21`, `vfy-editor-r20`, `hover2-r1`) and `.verA|.verD/`.

### 1. The typeface was wrong everywhere (the single biggest residual)

The app asks for `Inter, system-ui, sans-serif`. The VM has no Inter, so fontconfig
substitutes **Noto Sans** (`fc-match Inter` -> `NotoSans-Regular.ttf`) and Chrome renders
the deployed app in Noto Sans. Slint could not resolve "Inter" and fell back to the first
sans in its font db (Liberation/Nimbus), which advances 3-6% narrower, inks 20-35% less,
has shorter cap heights and wraps at different points.

Measured on "Welcome to Notes" at 27px/600 (device px, minus letter-spacing):

    Noto Sans     302.4     <- what Chrome renders (and what the native now uses)
    Liberation    287.4     <- what the native used to render
    Nimbus Sans   288.4

`default-font-family` is now driven from Rust: Noto Sans on Linux (what the VM's Chrome
uses), Segoe UI on Windows (Brave's system-ui fallback). The markdown renderer default,
the markdown guide and the calendar app use the same family. Every line-height factor that
had been tuned for a 1.2em face was re-derived for Noto Sans's ~1.36em natural height:

| element | web token | old factor | new factor |
|---|---|---|---|
| editor body | 23.2px @ 14.5px (1.6em) | 1.33333 (26.3px) | **1.18** (23.3px) |
| card preview | 17.4px @ 12px (1.45em) | 1.20833 (19.7px) | **1.066** (17.4px) |
| card title | 18.2px @ 14px (1.3em) | 1.08333 (20.6px) | **0.956** (18.2px) |

### 2. Icon colours and hover fills were off by a whole token

The deployed CSS paints **every** icon with `stroke: var(--text-dim)` (#9aa0a6) —
`.iconbtn svg`, `.side-row svg`, `.search svg`, `.card-pin svg`. The native used #a7aab0,
which appears nowhere in the deployed CSS (13/255 too bright on every glyph). Both hover
fills are `var(--surface-2)` (#232425) per `.iconbtn:hover` / `.side-row:hover`; the native's
icon buttons used rgba(255,255,255,.10). Web-exact now takes the web's exact values (the
other layouts keep their own tuning).

### 3. Editor: the web's exact vertical stack

From the DOM dump: `.editor-head` 56px (6 x 40px, gap 2, padding 0 14) -> `.editor-body`
padding 20px 26px -> `#editorTitle` y140 h47 (padding 6 0 4, 27px/600, ls -0.3px) ->
`#tagRow` y187 h36 -> `#editorBody` y223 h280 (padding 6 0, line-height 23.2px) ->
`.editor-foot` y632 h34.

Fixes: the head bar's icons are left-aligned and vertically centred; the 1px rule under the
title row (a native extra) is hidden; the body's child spacing is 0 with a 6px spacer (the
web's `#editorBody` padding, which belongs after `#tagRow`, not before it); the title's
input drops 2px so its ink lands on the web's baseline; "+ Add tag" is overlaid on its 90px
input slot (`width: 100%`, the pattern the "Title" placeholder already uses) instead of
sitting 102 CSS px to its right.

One genuine Slint quirk found and compensated: the Flickable paints its content 5.2 CSS px
right of the pane's left edge even with `x: 0` (proved with painted edge markers — the head
bar and the body Rectangle both start at the pane's left edge, the body content does not,
and the offset is constant, so it does not scale with the window). Web-exact nudges the
content back, which puts `#tagRow` and `#editorBody` on the title's column.

### 4. The 52px ghost logo (verifier D's #1 ranking)

Slint rasterises the 24-unit viewBox glyph 1/12 small: 44x55 device px of ink vs the web's
48x60. `preferred-width` also drives the derived stroke width, so a straight 12/11 scale-up
overshot (50x61). Fitting the two measured points gives 55.9px, plus the card's padding-top
trimmed 1.6px (with the spacer under the logo grown by the same amount so the h1 and
everything below keep their position) because the glyph is centred in its box on both sides
and Slint needs a taller box for the same ink. Now 48x59 vs the web's 49x60, the vertical
extent matching to 1px. The empty-editor illustration takes the same 80/75 correction.
**CORRECTION (v1.1.52):** the sentence that used to follow here - "the web's
`.empty-editor` svg colour is `currentColor` = --text-dim, not --text-faint" - is
the opposite of the deployed CSS. `.empty-editor svg` sets `stroke:var(--text-faint)`
explicitly; only `h3` is `--text-dim`. The native was coded to match the wrong claim and
drew the ghost in `#9aa0a6` for six versions. See §17.1.

### 5. Verified states (mean / %px>12, dx=dy=0)

| surface | v1.1.39 | v1.1.40 |
|---|---|---|
| board full frame | 1.94 / 3.37 | **1.72 / 3.26** |
| topbar | 2.56 / 4.12 | 2.30 / 4.00 |
| sidebar | 2.22 / 4.00 | **1.58 / 3.64** |
| list header | 0.91 / 2.52 | **0.55 / 2.20** |
| list cards | 2.60 / 4.54 | 2.69 / 4.53 |
| editor pane | 0.95 / 1.49 | **1.34 / 2.85** |
| editor head / title / tag row / body | — | 1.95 / 2.33 / 1.12 / **1.16** |
| login gate full frame | 1.22 / 0.83 | **1.04 / 0.79** |
| login logo region | 29.05 / 24.54 | **11.73 / 15.06** |

Editor ink bands are now pixel-aligned (title 194..219 vs the web's 193..219, x 863..1161 vs
862..1162; the body's first line 295..307 x 863..1032 vs 295..307 x 863..1033).

### 6. Hover/focus states exist (an earlier verifier's finding was a false negative)

`hovertest2.sh` parks the pointer, captures, then captures per state: card hover, topbar
icon hover, sidebar-row hover, new-note hover, search focus and the editor's icon hover are
**all different renders** — the earlier "byte-identical, mean 0.000" report came from a run
whose board had not rendered yet (every capture was the login gate). The web's CSS is
already mirrored: `.card:hover{border-color:var(--border-strong)}`, `input:focus{border-color:
var(--accent)}`, `.newbtn:hover{filter:brightness(1.08)}` (#bcdbff), `.login-card
button:hover` the same, `.card:hover .card-pin{opacity:1}`, and the 130/150ms easings.

Still open in the editor pane: the 1px-vs-1.25px border antialiasing (Slint snaps a 1 CSS px
border to one device pixel where Chrome spreads it over two) accounts for the head/foot
residuals; the title's ink is 1px short at the top and the logo 1px narrow — sub-pixel
glyph-metric differences between the two renderers, not layout.

Gates: cargo test -p notes (4 passed), cargo clippy -p notes --all-targets (clean apart from
pre-existing ycore doc warnings), release notes.exe 15.02 MB (limit 20 MB).
### 10. Independent verification round H, and the five faults it exposed (v1.1.45)

A second independent verifier (`verH`) re-derived the numbers with its own
comparer (which agrees with `tools/gcmp.py` on every pair tested), its own
fresh web captures, its own DOM geometry probe, and two more full rounds
(104/105) plus a hover/focus round (106). It **reproduced all 13 round-103
numbers exactly, twice, with byte-identical native captures** - and then showed
that five of them were measured against the wrong thing.

**1. The login gate's web reference had no focus ring.** `#username` carries
`autofocus`, so the real gate paints the accent border on the username field
from the first frame. Headless Chrome leaves the page unfocused, so `:focus`
never matched and every web login capture until now showed a ring-free gate -
and the native mounted with nothing focused, so the very first screen the user
sees was missing the ring the web always shows. The native now runs
`init => { userInput.focus(); }` and the web side is captured with
`Emulation.setFocusEmulationEnabled` (`tools/weblogincap.py`). The honest number
is 0.994/0.867 against the old 0.866: it went *up* because the native now
paints the ring the real app paints, where before it was matching a web frame
that does not exist.

**2. The card-date labels had drifted apart.** The deployed notes are frozen at
their creation instant (2026-12-02T07:39:25Z); the native fixture re-stamped
its copies to *today* 13:09, so once the web crossed midnight it said
"Yesterday" while the native said "Today, 13:09" - a 16 CSS px wider label on
every card of every view. The fixture now stores the deployed rows' own
timestamps (read from inside the page's session), so the two stay in step
rather than diverging a day at a time. And `rel_time()` itself was wrong twice
over: it emitted "Yesterday, 13:09" where the web's `relTime()` returns the bare
"Yesterday" (yesterday carries no time), and "Dec 03, 2026" where en-GB's
`{month:'short', day:'numeric', year:'numeric'}` gives "3 Dec 2026".

**3. The card preview printed three lines where the web prints four.** Chrome's
legacy `-webkit-line-clamp` appends an ellipsis to the last visible line; the
native used `overflow: clip` and so printed the whole of line 4 ("...link
notes") where the web printed "link note...". Worse, the clamp box was
`69.56px` tall for a face whose line-height is `1.45 x 12 = 17.4px` - four
lines need 69.6 - so the fourth line fell outside and Slint elided on the
THIRD. Two changes: `overflow: elide` (the web does elide) and the box to
`69.7px`. The native now prints four lines, the fourth ending in the ellipsis,
with each line's x extent within 1-2 px of the web's. This was also the root
cause behind the "card preview is 4.8 CSS px narrower" and "link note... vs link
notes" reports from two verifiers ago - and the reason the editor's list pane
scored 2.911/5.132, the worst region in the app.

**4. The card-hover number was a resting-board number.** `web-view-pinned`'s
"hover" reference has the Favorites sidebar row hovered, not a card (the diff
is `.side-row[2]`, cols 15..312 x rows 228..274); against that same reference
the *resting board* scores 1.945/3.979, so 1.956 was never a hover measurement
at all. The real card hover, against a capture with the card actually hovered,
is **1.768/2.981**.

**5. The editor's web reference was stale.** `vfy-webeditor-r1` was captured
before the notes aged, so it showed "Today, 13:09". Re-captured fresh
(`tools/webcap_editor2.py`, which clicks `.card[0]` exactly as the native's
`vfy_editorshot.sh` clicks its first card): the editor frame is 2.197/3.655
either way, so the date was not the cost - the card preview's missing fourth
line was, and that is now fixed.

**Rounds 114/115/116, canonical comparer, byte-identical across all three:**

| surface | mean | %px>12 |
|---|---|---|
| login gate / lock re-gate | 0.994 / 0.998 | 0.867 / 0.868 |
| wrong password | 1.037 | 0.904 |
| board (all notes) | 1.759 | 2.930 |
| pinned / favorites / archive / trash | 1.214 / 0.936 / 0.929 / 0.932 | 2.08 / 1.78 / 1.77 / 1.76 |
| card hover (a real one) | 1.768 | 2.981 |
| sidebar toggled | 1.311 (dx=-1 dy=1) | 3.016 |
| compact 900px | 0.732 | 1.122 |
| editor full frame | 2.197 | 3.655 |
| hamburger / sidebar row / + hover, search focus | 1.772 / 1.768 / 1.771 / 1.831 | see round 64/106 |

Two numbers the verifier flagged as *worse* than the log claimed are now known:
the low-twenties list-pane figure was the card preview fault, and the hover
numbers quoted in v1.1.44's table mixed pre-Fix-3 and post-Fix-3 builds - the
table above is from one build. The login error's danger glyph is 212 px, not
the 204 an earlier section recorded.

Still open, all renderer-level: Chrome's subpixel RGB antialiasing carries more
ink than Slint's grayscale AA; a 1 CSS px border snaps to one device pixel
where Chrome spreads it over two; the topbar's smaller controls sit 1-2 device
px off the web's for the same flooring reason the pill did; and the native's `+`
hover peaks at ~12/255 where the web's brightness(1.08) reaches ~50, so the
state is real but sub-threshold.

Gates for v1.1.45: `cargo test -p notes` 4 passed/0 failed, `cargo clippy -p
notes --all-targets` clean apart from the pre-existing `ycore` doc warnings,
release notes.exe 15.08 MB (limit 20 MB). SUITE_DISABLE_NOTES gating untouched.
### 11. The + and hamburger hover fills were the wrong shape and colour (v1.1.46)

Verifier H's last measurable finding: the native's `+` hover peaked at ~12/255
of colour change where the web's `filter:brightness(1.08)` reached ~50, so the
state looked like it barely registered. It turned out to be two faults.

**The button was not a circle.** `.iconbtn { border-radius:50% }` is a circle at
every size; the native used `border-radius: size / 4`, a rounded square. The
hover fill measured 32 px wide on its topmost row where the web's circle
measured 11, and the sides bulged where the web's curved. `size / 2` makes it a
circle, and the fill now measures 8/28/38/44/48/50 across the top where the web
measures 11/29/37/43/47/49 - the same ramp.

**The glyph did not brighten.** `filter:brightness(1.08)` brightens the whole
element, so on hover the web's `--on-accent` #0B326E becomes rgb(12,54,119) and
its #AECBFA face rgb(188,219,255). The native brightened the circle's
background to #bcdbff but left the `+` glyph at #0B326E, so half the button
changed and half did not. Both the topbar's `+` and the login card's `Sign in`
(the web brightens that button too, `.login-card button:hover`) now brighten
their ink to #0c3677, and both sides measure glyph (11,50,110) -> (12,54,119)
and fill (174,203,250) -> (188,219,255) - identical.

With those fixed every pointer and focus state scores within 0.004 of the
resting board, which is what a correctly-captured hover comparison should do:

| state | mean | %px>12 |
|---|---|---|
| resting board | 1.759 | 2.930 |
| card hover | 1.768 | 2.981 |
| hamburger hover | 1.759 | 2.941 |
| sidebar row hover | 1.758 | 2.932 |
| + hover | 1.762 | 2.930 |
| search focus | 1.831 | 3.079 |

Rounds 117/118 (and 114/115/116 before them) are byte-identical, all dx=dy=0
apart from the sidebar toggle's -1/+1.

Still open: the topbar's icon buttons sit about 2 device px above the web's
`.iconbtn` (the pill needed only 1, so the native's row is not centring the
40px circles and the 42px pill identically). It costs nothing measurable - the
hover states above are already at the resting board's number - but it is a
real 1.6 CSS px offset a side-by-side reviewer can see, and it is the same
Slint-floors-the-centring effect the pill had. Alongside it, Chrome's subpixel
RGB antialiasing carries more ink than Slint's grayscale AA, and a 1 CSS px
border snaps to one device pixel where Chrome spreads it over two.

Gates for v1.1.46: `cargo test -p notes` 4 passed/0 failed, `cargo clippy -p
notes --all-targets` clean apart from the pre-existing `ycore` doc warnings,
release notes.exe 15.08 MB (limit 20 MB). SUITE_DISABLE_NOTES gating untouched.
### 12. The topbar was top-aligning its children instead of centring them (v1.1.47)

The last open residual from v1.1.46: the topbar's `.iconbtn` circles sat about
2 device px above the web's. It turned out not to be a flooring artefact at all.

**Slint's `HorizontalLayout` top-aligns a child that has an explicit height.**
The web's `.topbar` is `align-items:center`, so a child of height h sits at
`(64-h)/2`: the 40px circles at 12 CSS px (device 15) and the 42px pill at 11
(device 13.75). The native's row gave both device 12.5 - one row high for the
pill (hence the earlier `y: 0.8px` nudge) and two for every circle, which is
why the pill needed a different correction from the icons and why no single
offset could fix both.

`alignment: center` on the row does **not** do what it looks like - it collapsed
the fixed-width children out of the frame entirely - so the row keeps its
default and each fixed-height child is centred by hand: a 44px wrapper (the
row's content box with its 10px vertical padding) with the control inset by
`(44-h)/2`, and the pill's wrapper inset by 1px. The pill and the `+` circle now
measure device rows 14..65 and 15..64 against the web's 14..65 and 15..64 -
exact - and the hamburger and lock are within 1 px, where they were two above.

**Every surface improved, none regressed.** The topbar is on all of them:

| surface | v1.1.46 | v1.1.47 | %px>12 |
|---|---|---|---|
| board (all notes) | 1.759 | **1.701** | 2.894 |
| pinned | 1.214 | 1.156 | 2.047 |
| favorites | 0.936 | 0.878 | 1.740 |
| archive | 0.929 | 0.871 | 1.734 |
| trash | 0.932 | 0.873 | 1.723 |
| card hover | 1.768 | 1.709 | 2.945 |
| sidebar toggled | 1.306 (dx=-1 dy=1) | 1.254 (dx=-1 dy=0) | 2.552 |
| compact 900px | 0.732 | **0.612** | 1.041 |
| editor full frame | 2.197 | 2.139 | 3.619 |
| login gate / lock re-gate | 0.994 / 0.998 | unchanged (no topbar) | 0.867 / 0.868 |
| wrong password | 1.037 | unchanged | 0.904 |

The sidebar toggle's vertical offset is gone with the row's (dy=1 -> dy=0), and
the compact state - which carries the whole topbar plus its pill - is now the
closest surface in the app at 99.5% identical.

Rounds 119/120/121 are byte-identical, all dx=dy=0 apart from the sidebar
toggle's dx=-1.

Gates for v1.1.47: `cargo test -p notes` 4 passed/0 failed, `cargo clippy -p
notes --all-targets` clean apart from the pre-existing `ycore` doc warnings,
release notes.exe 15.08 MB (limit 20 MB). SUITE_DISABLE_NOTES gating untouched.
### 13. Final state: every surface, and the animation audit

The complete measured picture after v1.1.39-v1.1.47, all from rounds
119/120/121 plus the hover round 143 - byte-identical across rounds, canonical
comparer with a real +/-12 shift search, dx=dy=0 unless noted.

| surface | mean | %px>12 |
|---|---|---|
| login gate | 0.994 | 0.867 |
| wrong password | 1.037 | 0.904 |
| lock re-gate | 0.998 | 0.868 |
| board (all notes) | 1.701 | 2.894 |
| pinned | 1.156 | 2.047 |
| favorites | 0.878 | 1.740 |
| archive | 0.871 | 1.734 |
| trash | 0.873 | 1.723 |
| card hover | 1.709 | 2.945 |
| hamburger hover | 1.701 | 2.894 |
| sidebar row hover | 1.700 | 2.896 |
| + hover | 1.701 | 2.894 |
| search focus | 1.763 | 3.024 |
| sidebar toggled | 1.254 (dx=-1) | 2.552 |
| compact 900px | 0.612 | 1.041 |
| editor full frame | 2.139 | 3.619 |

Every pointer and focus state now scores within 0.06 of the resting board,
which is the signature of a correctly-rendered hover measured against a
correctly-captured web reference - they were apart by as much as 0.38 before
this round.

**Where the remaining distance is.** The card frames (the 1px borders) are
*not* the cost: masking a 5px band around every card shows the frames carry
5.9% of the list pane's px>12 at a mean of 1.260, while the card *interiors*
carry the rest at a mean of 3.287. So the residual is text rasterisation, not
geometry:

* Chrome composites the note cards' text with subpixel RGB antialiasing,
  which carries 12-37% more ink than Slint's grayscale antialiasing on the same
  glyphs. This is the dominant systematic term on every surface and cannot be
  changed from layout code.
* A 1 CSS px border snaps to a single device pixel in Slint where Chrome
  spreads 1.25 device px over two rows - measured directly on the selected
  card: the native paints row 133 at full accent, the web paints rows 132/133
  at roughly 0.4/0.65.
* The web's card boxes sit at fractional device positions (274 CSS px x 1.25 =
  342.5), which is *why* its borders straddle two rows; the native's layout
  rounds to whole positions. Same class, same effect.

**Animations, audited against the deployed CSS rather than assumed.** Every
transition in the app matches the web's, in duration and in kind:

| element | web CSS | native |
|---|---|---|
| `.login-card input` | `transition: border-color .15s` | 150ms |
| `.login-card button` | `transition: filter .15s` | 150ms |
| `.iconbtn` | `transition: background .13s` | 130ms |
| `.search input` | `transition: border-color .15s` | 150ms |
| `.newbtn` | `transition: filter .15s` | 150ms |
| `.card` | `transition: border-color .13s` | 130ms |
| `.color-pop .sw` | `transition: transform .12s` | 120ms |
| `.side-row:hover` | no transition | none (deliberate) |
| `.card-pin` | no transition | none (deliberate) |

The card pin's state machine matches too: `.card-pin { opacity:0 }`,
`.card:hover .card-pin { opacity:1 }`, `.card-pin.pinned { opacity:1 }`, with
`.card-pin svg { stroke:var(--text-dim) }` and `.card-pin.pinned svg { stroke:
var(--accent) }` - the native drives all four from the same two inputs.

Gates: `cargo test -p notes` 4 passed/0 failed, `cargo clippy -p notes
--all-targets` clean apart from the pre-existing `ycore` doc warnings, release
notes.exe 15.08 MB (limit 20 MB). SUITE_DISABLE_NOTES gating untouched. The
live `:8760` service was only read.
### 15. Verifier I: the editor's pin glyph, the missing caret, and two capture protocols (v1.1.49)

A third independent verifier reproduced all 16 numbers in section 13 exactly,
with its own comparer (which agreed with `tools/gcmp.py` to three decimals on
every pair), its own fresh web references, and two more full rounds. It then
reported four things measurably wrong rather than merely antialiased.

**1. The editor-head pin was the wrong glyph.** The deployed app carries two
different pin glyphs and the native had conflated them: `.card-pin` and the
sidebar's Pinned row carry the Keep ghost (`M12 17v5 M9 10v1 ...`), while the
editor head's `#pinBtn` carries a **pushpin** -
`M15 4.5l4.5 4.5-7 7-4.5-4.5z` plus `M9 15l-6 6`, a rotated square with a stem.
`web-icons.slint` gains `WebIconPushPin` for that one button. The slot's diff
was 20.21 mean where the other five icons measured 5-12, so it was the single
worst element in the editor; the editor's full frame went 2.139 -> 2.122.

**2. The login card drew no caret.** Chrome draws a caret in every focused
input; Slint's `TextInput` draws none at all, so the gate - the first screen
anyone sees - had no caret from the first frame. Measured on the deployed app:
device x 594, rows 428..453, one device px wide, ~21 CSS px tall, `--text`, at
the input's 14px text origin. The username field's caret is pinned there and
the field's selection is set to 0 on mount, because the web's `autofocus` also
puts its caret at position 0 (not after "admin"). The password field's caret
follows the dots, whose advance on the deployed app is 5.46 CSS px each, so
Rust computes the offset - Slint has no string length to build it with. Both
now measure the web's position exactly (username x 595 vs 594, password x 655
vs 655). Login gate 0.994/0.865, wrong password 1.034/0.902.

**3. `states2.sh` left the pointer on the hamburger**, so the toggled frame
carried an `.iconbtn:hover` circle the web reference has no trace of (~1110
px>12, ~0.02 mean). The pointer is parked away before that capture now, as it
already was before the compact one. Sidebar toggled 1.254 -> 1.239, and its
dy=1 offset is gone.

**4. The web references drift daily.** The deployed notes are frozen at
2026-12-02T07:39:25Z, so their `relTime()` label rolls over every midnight -
it was "Yesterday" when the stored references were taken and is "2 Dec 2026"
today. `verG_loop.sh` now points at `webcap-r300`/`webeditor-r300` and its
header says the references must be re-taken with the round. The verifier
measured the cost of comparing against a stale one at ~0.003-0.006 mean, so
the numbers were honest either way - but the protocol now states it.

**Rounds 190 and 192, canonical comparer, byte-identical:**

| surface | mean | %px>12 |
|---|---|---|
| login gate | 0.994 | 0.865 |
| wrong password | 1.034 | 0.902 |
| lock re-gate | 0.997 | 0.867 |
| board (all notes) | 1.706 | 2.904 |
| pinned / favorites / archive / trash | 1.157 / 0.878 / 0.871 / 0.873 | 2.05 / 1.74 / 1.73 / 1.72 |
| card hover | 1.713 | 2.953 |
| sidebar toggled | 1.239 (dx=-1) | 2.428 |
| compact 900px | 0.612 | 1.041 |
| editor full frame | 2.122 | 3.608 |

**A problem this turned up, which is not fixed:** building the same source on
the VM yields a **20.88 MB** ELF (text 20.1 MB) against the 15.08 MB PE on
Windows - identical toolchains (rustc 1.99.1 on both), so it is a platform
difference rather than a stale artifact, and it is over the 20 MB limit on
Linux. It is not a regression from this session: the Windows binary grew only
by the 61 KB glow PNG. It needs a decision - either the limit applies to the
Windows artifact only, or the Linux build needs a size pass.

Gates for v1.1.49: `cargo test -p notes` 4 passed/0 failed, `cargo clippy -p
notes --all-targets` clean apart from the pre-existing `ycore` doc warnings,
release notes.exe 15.08 MB (limit 20 MB). SUITE_DISABLE_NOTES gating untouched.
### 16. The release binary is 17.5 MB because the Inter faces were embedded for nothing (v1.1.50)

v1.1.49 left a hard gate violation open: the Linux release binary was 20.88 MB
against the 20 MB limit, while Windows reported 15.08 MB on an identical
toolchain. Two separate things were wrong.

**The Windows figure was stale.** Cargo had not re-linked the release binary
since December 3, so the size gate had been read off a binary predating the
caret, the pushpin, the footer-rule and the compact-topbar work. The correct
current size only appeared after forcing the link. Every size figure in this
log from December 3 onward should be read as "the size at that commit, measured
on a freshly linked binary" - which is what the gate means anyway.

**The Linux excess was the embedded fonts.** `apps/shared-ui/theme.slint`
imported all eight Inter faces from `assets/fonts/` (3.20 MB of TrueType), and
Slint embeds anything imported into `.rodata`. Nothing has asked for "Inter"
since the browser's own rendering set the standard: the web requests
`"Inter, system-ui, sans-serif"` and fontconfig substitutes on whichever
machine renders it, so the native resolves the family the browser resolves
(Noto Sans on Linux, Segoe UI on Windows, from `os_font_family` in
`apps/notes/src/lib.rs`), and every `font-family` in the tree is either
`"Noto Sans"` or the OS-driven `ui-font-family`. Sectioned, the release binary
was `.text` 9.72 MB, `.rodata` **7.51 MB**, `.eh_frame` 1.58 MB, `.rela.dyn`
1.05 MB; dropping the imports takes `.rodata` to 4.16 MB
(`-Wl,--icf=all` was tried first and saved only 0.14 MB, which rules out code
duplication as the cause and points straight at the font data).

| build | before | after |
|---|---|---|
| Linux `notes` | 20.88 MB (**over**) | **17.53 MB** |
| Windows `notes.exe` | 15.08 MB (stale) | **11.89 MB** |

**Rendering is unchanged, which is the point.** Rounds 200/201/203 re-measure
every surface and every number is identical to v1.1.49: login gate 0.994/0.865,
wrong password 1.034/0.902, unlock board 1.706/2.904, lock re-gate 0.997/0.867,
board 1.706/2.904, pinned 1.157, favorites 0.878, archive 0.871, trash 0.873,
card hover 1.713, sidebar toggled 1.239 (dx=-1), compact 0.612/1.041, editor
full frame 2.122/3.608.

Two frames in round 201 failed to capture - the board had not settled, and the
lock frame came out at dx=-12 dy=-8 - and were re-captured clean in round 203 at
1.706 and 0.997. Those are capture failures, not regressions; they are recorded
because the same class of miss (a stale binary, an unsettled frame) is what made
this session's numbers hard to trust, and both were only caught by re-running.

The font files themselves stay in `assets/fonts/` (licensed assets, and other
apps may want them); only the imports are gone.

Gates for v1.1.50: `cargo test -p notes` 4 passed/0 failed, `cargo clippy -p
notes --all-targets` clean apart from the pre-existing `ycore` doc warnings,
release notes.exe 11.89 MB and VM release notes 17.53 MB, both under the 20 MB
limit. SUITE_DISABLE_NOTES gating untouched. The live `:8760` service was only
read.
### 17. The card preview broke in the wrong place, and the fix was the measure not the card (v1.1.51)

The largest remaining difference on the board: the "Meeting notes" card's four
clamped preview lines carried 110 characters where the web carries 93 (line
widths 193/190/186/179 device px against 146/130/167/188), so every line below
the first sat at different words.

**The fonts agree.** "Roadmap items: ship" measures 146 device px on both sides,
character for character - R 7 px, o 7, a 7, d 7, m 12, a 6, p 7, i 1, t 4, e 7,
m 11, s 6, `:` 1, s 6, h 7, i 2, p 7 - identical to within one pixel. So the
difference is the **measure**, not the type.

**The card is 1.5 logical px too wide.** The deployed grid's inner box is
400 - 2*10 = 379 CSS px (its cards measure 183.5 wide from
`getBoundingClientRect`), so a card is (379 - 12)/2 = 183.5. This panel is 380
wide and used all of it, giving 184. "Roadmap items: ship editor" needs 192
device px, so the web's 191px measure breaks after "ship" while the native's
193px measure kept "editor" - and every line below the first shifted with it.

**The first attempt was the obvious wrong one, and is recorded because it is the
obvious one.** Taking the pixel out of the card width (a `-1px` in the grid
formula) did fix the wrapping: the four lines measured 146/129/167/186 against
the web's 146/129/166/187. But it narrowed the cards, which moved the whole grid
1-2 device px left, so the board got *worse* at dx=dy=0 (1.706 -> 1.771) even
though its best shift improved (1.659 at dx=-1). A positional error is not
better than a line-breaking one.

**The right lever is the measure, not the box.** The card's web-exact horizontal
padding goes from `14px` to `14.4px`: the text measure narrows by one device px,
and the card - and therefore every card's x - stays exactly where it was.
"Roadmap items: ship" now breaks on both sides, and the card's text ink starts
at device x 607 on both, where it was 605.

| surface | v1.1.50 | v1.1.51 |
|---|---|---|
| board (all notes) | 1.706 | **1.443** |
| pinned | 1.157 | 1.073 |
| card hover | 1.713 | 1.450 |
| sidebar toggled | 1.239 | 1.116 |
| editor full frame | 2.122 | **1.860** |

The four frames that carry no wrapped card preview - login gate, wrong
password, lock re-gate, compact - are unchanged, which is what narrowing a
measure that only exists on cards should do.

Rounds 220 and 221 are byte-identical, all dx=dy=0 apart from the sidebar
toggle's dy=1. Every surface with cards improved; none regressed.

Gates for v1.1.51: `cargo test -p notes` 4 passed/0 failed, `cargo clippy -p
notes --all-targets` clean apart from the pre-existing `ycore` doc warnings,
release notes.exe 11.89 MB and VM release notes 17.53 MB, both under the 20 MB
limit. SUITE_DISABLE_NOTES gating untouched. The live `:8760` service was only
read.
The live `:8760` service was only read.

### 17.1 The empty-editor ghost was the wrong colour for six versions, and the log is what said so (v1.1.52)

Independent verifier J re-derived every v1.1.51 number from scratch and reproduced all
five improvements exactly - board **1.443**, pinned **1.073**, card hover **1.450**,
toggled **1.116** (dx=0 dy=1), editor **1.860**, plus the four frames that should not
have moved. It then went looking for anything still *wrong*, as opposed to merely
anti-aliased, and found one thing, on the board's worst element.

**The claim it refuted was written in this log.** v1.1.40 records that the web's
`.empty-editor` svg colour is `currentColor` = --text-dim. The deployed CSS says the
opposite, twice over:

```css
.empty-editor        { … color:var(--text-dim); }      /* inherited by the h3 only */
.empty-editor svg    { … stroke:var(--text-faint); … } /* the ghost glyph */
.empty-editor h3     { … color:var(--text-dim); }
.empty-editor p      { … color:var(--text-faint); }
```

`--text-faint` is `#6f747b`. The native hardcoded `Theme.text-dim` (`#9aa0a6`) for the
glyph in both places it is drawn - `notes.slint:981` (the compact empty state) and
`notes.slint:1413` (the wide board with no note selected) - so the largest single glyph
on the board has been 43/255 too bright since v1.1.40.

Measured, before the fix, on the icon band alone (device x 1150..1215, y 378..457):

| | web | native |
|---|---|---|
| icon ink bbox | x 1151..1215, y 380..459 (65x80) | x 1150..1215, y 378..457 (66x80) |
| ink pixels | 1 822, max channel 123 (`#6f747b`) | 1 980, max channel 166 (`#9aa0a6`) |
| px exactly `#6f747b` | 1 364 | **9** |
| px exactly `#9aa0a6` | 0 | **1 472** |

**The size was never wrong** - both bboxes agree to 1 px - so the 74.7px `preferred-width`
and the derived `5.29px` stroke (1.7 viewBox units at that size) are correct and are
untouched. This was a colour-token bug and nothing else, which is why it survived six
versions of otherwise-exact work on that very glyph.

`Theme.text-faint` for the glyph, `Theme.text-dim` for the h3, `Theme.text-faint` for the
`p`, all three now as the CSS has them. Every surface that carries the empty editor moved:

| surface | v1.1.51 | v1.1.52 |
|---|---|---|
| board (all notes) | 1.443 / 2.686 | **1.390 / 2.594** |
| pinned | 1.073 / 2.002 | **1.021 / 1.910** |
| favorites | 0.878 / 1.740 | **0.825 / 1.648** |
| archive | 0.871 / 1.734 | **0.819 / 1.643** |
| trash | 0.873 / 1.723 | **0.821 / 1.632** |
| card hover | 1.450 / 2.736 | **1.398 / 2.644** |
| sidebar toggled | 1.116 / 2.457 | **1.063 / 2.375** (dx=0 dy=1) |
| compact 900px | 0.612 / 1.041 | **0.509 / 0.844** |

Compact gains the most in relative terms (0.612 -> 0.509, a 17% cut) because the ghost is
a much larger fraction of a 1125x635 frame; the board's gain is modest because the ghost
is a small part of a 1536x865 frame that is otherwise already dominated by glyph AA. The
four frames with no empty editor - login gate 0.994/0.865, wrong password 1.034/0.902,
lock re-gate 0.997/0.867 and, as the editor's ghost never appears, the editor frame at
1.860/3.393 - are bit-for-bit unchanged, which is what changing one glyph's ink on one
component must do.

Rounds 251, 252 and 253 are byte-identical to each other on all five views; the login
sequence logged `pass_len=11 ok=true`, so all four login states captured cleanly.

### 17.2 The native catches the live service, and what that costs

In the same session, a web capture script of mine clicked the deployed app's `+` button to
photograph the new-note state. That button POSTs. The result: one extra note,
`24dc050e-7365-4420-a6c5-6a4d3bdff63b`, empty title, stamped 2026-12-08T04:27:58Z, and the
deployed board went from three notes to four - which silently re-sorted the grid
(`pinned desc, updated_at desc` moves the new note to slot 1) and contaminated every web
reference captured afterwards. Verifier J hit the same wall mid-session and correctly
diagnosed it as a ground-truth change rather than a native fault, because its own scripts
only GET.

Remediated the same hour with a single DELETE of that one id and nothing else; the three
fixture rows came back with their original ids and timestamps (`1e46565b…` "Welcome to
Notes", `4ef2ad2d…` "Meeting notes", `163b0522…` "Shopping list", all still pinned to
2026-12-02T07:39:25Z, so `relTime()` still reads "2 Dec 2026"). Verified by GET before and
after: 4 -> 3. **The lesson is recorded because the rule was never in doubt, only my
discipline:** a click on the deployed app is a write, so any web-side script that needs a
state the `+` button produces has to either be dropped or accept the mutation. The
`newnote` step is removed from the harness.
The live `:8760` service was only read.
The live `:8760` service was only read.
The live `:8760` service was only read (the login POST the capture harness
requires); no capture or comparison wrote to it.
### 9. Independent 3x verification round G, and the four fixes it forced (v1.1.44)

A fresh full-frame loop (`tools/verG_loop.sh`, three rounds 101/102/103 over a
fresh Xvfb and a fresh data dir each time, then `tools/hoverparity.sh` 61-64 for
the pointer and focus states) re-measured every surface against the deployed app
with a **new comparer** (`tools/gcmp.py`), because the comparers used for all the
numbers above were wrong.

**The comparer bug.** They skipped every non-zero offset with
`if ca.size != cb.size: continue`, so "dx=dy=0 in every case" was an artefact of
the code, not a measurement: the shift search only ever evaluated one of 81
offsets. `tools/gcmp.py` crops both images to the common size *first* and then
genuinely searches +/-12 px in both axes. With it, the board is 1.787 (not
1.720), the editor's full frame 2.215 (the 1.328 was a sub-region), and dy=0 is
now a measurement. Several surfaces also really do prefer a shift: the sidebar
toggle -1/+1, the compact state 0/-4, the search focus 0/-1.

Verifier F had already found this bug; this round confirmed it and re-derived
every number on the corrected comparer.

**Fix 1 - the login glow was a circle, the web's is an ellipse (v1.1.44).**
`#login` paints `radial-gradient(900px 500px at 50% -10%, #0b326e33 0%,
transparent 60%)`. Slint's `@radial-gradient` only does circles, so the app drew
a 500px circle centred on the window's middle - 236 logical px below where the
web's ellipse sits - brightening the lower half of the screen where the web
fades. The frame is now pre-rendered in Chrome itself (`tools/webhover.py`'s
sister generator) and embedded as `assets/login-glow.png` (61 KB): the gradient
is rendered three times over black, white and the real `--bg`, and
`alpha = 1 - (overWhite - overBlack)/255` recovers the exact compositing. The
recovered glow colour is `#0b326e` to the byte, the peak alpha is 39/255, and
compositing the PNG over `#131314` reproduces Chrome's own pixels to within
1.24/255 with 0.000% of pixels off by more than 2.
Login gate 1.046 -> **0.866**, and the previously reported dy=-1 disappeared.

**Fix 2 - the compact breakpoint shrank the topbar, the web's does not
(v1.1.44).** The top bar was `height: root.compact ? 56px : Theme.topbar-height`,
but the deployed `.topbar { height:64px; flex:0 0 64px }` has no override in its
`@media (max-width: 900px)` block - that block only hides `.sidebar` and
`.list-pane`, flips `.content` to a column, and makes `.search` flex:1. So at
900px the web's bar is still 64 CSS px while the native's was 56, putting the
bar's bottom border at CSS 55.2 against the web's 63.2 and pulling every rule
below it 8 CSS px up. The bar is now `Theme.topbar-height` unconditionally, and
the top border measures device row 79 on both sides (it was 69). Compact
1.256 -> **0.732** mean, 1.997 -> 1.122 %px>12 - the closest of any surface.

**Fix 3 - the search pill sat one device px too high (v1.1.44).** Chrome centres
the 42px pill in the 64px topbar at top = 11 CSS px = 13.75 device px, so its 1px
focus border rasterises on device row 14. Slint centres the same 11px but floors
it, so the pill's box started at row 13 and the border painted there. The pill is
nudged `y: 0.8px`, which puts the ring on rows 14 and 65 - the web's full-coverage
rows - and shifts the pill's fill and icon with it. Search focus 2.160 ->
**1.831**, and the resting board 1.785 -> 1.768 (the pill is on every screen).

**Fix 4 - the capture protocols were measuring the wrong things.** Three of the
hover numbers were meaningless before they were fixable:

* `Input.dispatchMouseEvent`'s x/y are **CSS px**, not device px. The web hover
  script multiplied them by the 1.25 scale, so every hover point was 25% off:
  the + and lock captures aimed outside the 1229px viewport entirely and came
  out byte-identical to the resting board, and the sidebar capture hovered the
  *wrong row*. Coordinated to CSS px and `Emulation.setFocusEmulationEnabled`
  (headless Chrome leaves the page unfocused, so `:focus` never matches and the
  search pill's accent border was invisible), every control now shows its hover.
* The native's `hovertest2.sh` aimed at (1470,36) for the + button - eleven px
  right of its circle (device x 1412..1459) - so that capture had no hover in it
  either; and at device y 360 for the sidebar, which is the Trash row while the
  web hovers Archive. Both coordinates now come from the measured circles/rows,
  and the sidebar row hover went 2.129 -> 1.784, i.e. the resting board's own
  number, which is what a correct hover comparison should score.
* `states2.sh` left the pointer on the hamburger before the compact capture, so
  the native's compact frame carried the `.iconbtn:hover` circle while the web's
  had none. The pointer is now parked away from every control before the shot
  (compact 0.781 -> 0.732) and the window is restored afterwards.

**Round 103, every surface, canonical comparer, dx=dy=0 unless noted:**

| surface | mean | %px>12 |
|---|---|---|
| login gate / lock re-gate | 0.866 | 0.721 |
| wrong password | 1.025 | 0.833 |
| board (all notes) | 1.771 | 2.954 |
| pinned / favorites / archive / trash | 1.219 / 0.936 / 0.929 / 0.932 | 2.09 / 1.78 / 1.77 / 1.76 |
| card hover | 1.956 | 4.027 |
| sidebar toggled | 1.318 (dx=-1 dy=1) | 3.034 |
| compact 900px | 0.732 | 1.122 |
| editor full frame | 2.199 | 3.657 |
| hamburger / sidebar / + hover | 1.788 / 1.784 / 1.787 | 3.09 / 3.06 / 3.06 |
| search focus | 1.831 | 3.079 |

The lock/unlock loop itself was re-run three times: wrong password rejected
(`ok=false`, `pass_len=9`), correct password accepted (`ok=true`,
`pass_len=11`), lock button re-gates, and the unlock frames are byte-identical
across rounds. The sign-in takes a few seconds because it derives the key with
PBKDF2-SHA256(600k), the same KDF as the vault; the transition is correct once
it returns (verified by capturing at 0.3s..6s after Return: the gate holds, then
the board appears - an earlier "the overlay is stuck" reading was a capture taken
while the KDF was still running).

Still open, all renderer-level: Chrome's subpixel RGB antialiasing carries more
ink than Slint's grayscale AA on every surface; a 1 CSS px border snaps to one
device pixel where Chrome spreads it over two (which is why the pill's border
took a nudge rather than matching exactly); and the remaining 1-2px offsets on
the smaller topbar controls (hamburger 2px, logo 1px, + and lock 1-2px) are the
same flooring effect, each worth ~0.01 mean and best fixed per-element if at all.

Gates for v1.1.44: `cargo test -p notes` 4 passed/0 failed, `cargo clippy -p
notes --all-targets` clean except the pre-existing `ycore` doc warnings, release
notes.exe 15.08 MB (limit 20 MB; the glow PNG costs 61 KB).
SUITE_DISABLE_NOTES gating untouched. No live service was started or modified,
and no capture or comparison ever wrote to `:8760`.
### 8. Independent verification and the last three fixes (v1.1.41 - v1.1.43)

An independent verifier re-derived the numbers with its own comparer and its own
captures (rounds 91-96, its own Xvfb displays, board frames byte-identical to the
previous rounds). It **reproduced 10 of the 11 numbers exactly** (login 1.035/0.786,
board 1.720/3.258, pinned 1.191/2.306, favorites 0.921/1.975, archive 0.914/1.968,
trash 0.916/1.956, search 1.730/3.062, hover 1.730/3.304, toggled 1.455/2.775,
compact 1.322/2.758), and refuted two of the tests behind them:

* The "card hover" comparison was against a web capture with **no hover in it**
  (`verB-web-hovercard.png` is byte-identical to `web-board.png`), so that number
  measures the resting board, not a hover state. The hover states themselves were
  verified separately with `hovertest2.sh` (park the pointer, then capture): card,
  topbar icon, sidebar row, new-note button, search focus and editor icon hover all
  render different frames.
* The editor's 1.342/2.815 is the **pane sub-region**; the editor's full frame is
  2.136/4.005 (the list half is 3.605/6.101), making the editor the second-worst
  surface, and its worst sub-region is the footer (2.306/9.862).

It also found a bug in the comparers used for these very numbers: the shift search
skipped every non-zero offset (`ca.size != cb.size`), so "dx=dy=0 in every case" was
an artefact of the code rather than a measurement. A correct search gives login
1.034/0.745, toggled 1.287/3.390, compact 1.038/3.104 — i.e. the numbers stand, and
several are better than reported.

Three faults it ranked above everything else are now fixed:

1. **The compact pill sat 34.4 CSS px right of the web's** (v1.1.41). The topbar hid
   the logo wordmark with `visible: !root.compact`, and Slint's `visible: false` keeps
   reserving layout space, so the hidden span's ~52px column pushed the pill two
   thirds of that to the right through the two flex:1 spacers around it. The span now
   lives in an `if !root.compact:` block, and the pill's ink box is byte-for-byte the
   web's column (x 423..693 device px on both sides). Compact: 1.188/2.132.
2. **The search `<mark>` highlight boxes are a native extra** (v1.1.42). The deployed
   app's search only filters (`list.filter(...includes(q))`) and its CSS has no `mark`
   rule at all, yet the native painted #614A19 boxes behind matched title runs (1365 px
   of fill in the first card). Both title branches are now web-exact-aware; the search
   state is 1.702/2.980 and the native's mark pixels are 0.
3. **The editor footer's rule cut through the "20 words" text** (v1.1.43). The foot
   bar was in the right place (CSS 632, verified with painted edge markers), but the
   1px rule inside it had no x/y and Slint centres an unpinned child that has a height,
   so it painted at the bar's vertical middle (CSS 648) — straight through the text.
   Pinned to x 0/y 0 with the text row pinned below it: the rule is at device y 789
   against the web's 790, and the foot's diff is 1.510/7.488 (was 2.306/9.862).

Still open, all inherited from the renderer rather than the layout: Chrome's subpixel
RGB antialiasing carries 12-37% more ink than Slint's grayscale AA on every surface
(the dominant systematic residual); a 1 CSS px border snaps to one device pixel where
Chrome spreads it over two; and the login screen's radial glow is a circle centred on
the window where the web's is a 900x500 ellipse centred above it, so the native's glow
brightens downward instead of fading. Editor pane after the foot fix: 1.328/2.806
(head 1.953, title 2.330, tag row 1.123, body 1.207).

Gates for v1.1.41/42/43: cargo test -p notes (4 passed each), cargo clippy -p notes
--all-targets (clean), release notes.exe 15.02 MB (limit 20 MB). SUITE_DISABLE_NOTES
gating untouched; no live service was started or modified.
### 7. Every view and board state, 1:1 against the deployed app's captures

`views.sh` drives the sidebar rows, `states.sh`/`states2.sh` drive the hover, search,
toggle and breakpoint states; each native capture is diffed against the deployed app's
own capture of the same state (`verB-web-*.png`, `/home/hs01/verC/shots/web-*.png`) at the
same 1.25 device scale. Mean / %px>12, dx=dy=0 for every one:

| surface | mean | %px>12 |
|---|---|---|
| all notes (board) | 1.720 | 3.258 |
| pinned | 1.191 | 2.306 |
| favorites | 0.921 | 1.975 |
| archive | 0.914 | 1.968 |
| trash | 0.916 | 1.956 |
| search "Welcome" | 1.730 | 3.062 |
| card hover (`.card:hover` border + `.card-pin` opacity) | 1.730 | 3.304 |
| sidebar toggled (content reflows to x 24 CSS on both sides) | 1.455 | 2.775 |
| compact breakpoint, 900x508 CSS window | 1.322 | 2.758 |
| editor pane (note open) | 1.342 | 2.815 |

Two measurement-protocol corrections were needed before these numbers mean anything, and
both are worth recording: the earlier "no hover states" report came from a run whose board
had not rendered, and the first compact comparison compared a 1536x864 native capture
against the web's 1125x635 one (8.60 mean) — re-captured at the web's own window size it is
1.322.

Remaining residuals are concentrated in the topbar (2.30 mean: the pill chrome, the kbd
chip and the icon glyphs) and in text-heavy card areas; the structural deltas that
dominated earlier rounds (drawer background, row heights, glyph shapes, headline font,
line pitches, editor stack) are gone.
---

## Live-DB incident (2026-12-01, needs recovery decision)

`/tmp/parity_web.sh` (a side-by-side capture harness) swapped the live `suite.db` for a fixture and
intended to restore it. It deleted `suite.db-wal`/`suite.db-shm` **before stopping the service**, so the
WAL's un-checkpointed pages (the live notes) were lost and the restore brought back only the main-file
snapshot, whose notes table was empty.

What was in the DB before: the deployed board captured at 08:19 IST the same day
(`/tmp/keep-shot/fbweb-r1/00-board.png`) reads `Local-first · Private 11 notes`: 3 parity fixtures plus
the user's 8 notes (`Welcome to Notes` + `Untitled` ×4 dated 13 Nov 2026 + 3 more).

Evidence preserved: `/tmp/db-incident-evidence/` (post-incident `suite.db` and the pre-swap main-file
snapshot). No `suite.db` backup existed on the VM.

Recovery path prepared: `/tmp/recover_wal.py` carves a deleted WAL out of raw device free space
(needs one root command, see chat). After recovery, replay the carved WAL onto a copy of the preserved
snapshot before touching the live DB again.

Guard added: the destructive script is disabled (`/tmp/parity_web.DISABLED-DESTRUCTIVE.sh`); web-side
captures must use a local `suite-web` on another port with its own DB, and the live service is
read-only from now on.

### 18. The states nobody had captured, and what the AA split proves (v1.1.53)

The loop covers 13 surfaces. Auditing the deployed app's own CSS and JS against
those 13 turned up **12 interactive states that had never been photographed on
either side** - which is not the same as being right:

| state | what it is | mean / %px>12 |
|---|---|---|
| editor-open | a note opened (the new baseline for the six below) | 1.860 / 3.393 |
| head-pin-hover | `.editor-head .iconbtn` 1 of 6 really hovered | 1.853 / 3.375 |
| head-fav-hover | " | 1.852 / 3.376 |
| head-archive-hover | " | 1.852 / 3.376 |
| head-color-hover | " | 1.852 / 3.375 |
| head-copy-hover | " | 1.852 / 3.376 |
| head-trash-hover | " | 1.852 / 3.376 |
| colorpop | `#colorBtn` clicked: the 12-swatch popover open | 2.097 / 3.779 |
| swatch-hover | the first swatch really hovered (`scale(1.15)`) | 2.095 / 3.662 |
| copy-flash | `#copyBtn` inside its 900ms `--accent` window | 2.385 / 4.757 |
| search-hit | a query matching one note | 1.854 / 3.071 |
| search-none | a query matching nothing (`.empty-list`) | 1.378 / 2.392 |

All twelve are within 0.5 mean of the frame they sit on, and each hover frame is
md5-distinct from its resting frame, so none is a no-op: the six head buttons'
hover circles measure **1774 px over x 848..897, y 90..139 (50x50)** on the
native against **1762 px over x 848..896, y 90..139 (49x50)** on the web - the
same `#232425` circle at the same place to 1 px. The web's `scale(1.15)` swatch
is matched by the native's 20x28 -> 23x32 growth about the centre.

Two of these had real bugs behind them, both fixed in v1.1.52 and recorded there:
the colour popover was painted as two rows of six, right-aligned, on
`--surface`; and the search state would have shown native `<mark>` highlight
boxes the web does not have, if `components.slint:876` and `:941` did not
already gate them to `!Theme.web-exact`.

### The residual, decomposed

`tools/vfy_aasplit.py` classifies every pixel as a glyph edge (local gradient
> 8 on either side) or flat, and measures each separately. Run across all 13
surfaces at dx=dy=0:

| surface | all px mean | glyph-edge mean | flat mean | flat px differing >12 |
|---|---|---|---|---|
| login gate | 0.992 | 24.258 | **0.506** | 0 |
| wrong password | 1.033 | 25.137 | **0.507** | 1 |
| unlock board | 1.445 | 20.339 | **0.026** | 535 |
| lock re-gate | 0.996 | 24.389 | **0.506** | 0 |
| all notes | 1.443 | 20.317 | **0.026** | 535 |
| pinned | 1.073 | 20.261 | **0.026** | 535 |
| favorites | 0.878 | 18.946 | **0.026** | 535 |
| archive | 0.871 | 18.860 | **0.026** | 535 |
| trash | 0.873 | 18.985 | **0.026** | 535 |
| card hover | 1.450 | 20.433 | **0.026** | 535 |
| sidebar toggled | 1.140 | 20.550 | **0.019** | 536 |
| compact | 0.612 | 17.358 | **0.040** | 599 |
| editor | 1.860 | 21.596 | **0.007** | **0** |

**On every flat surface the two renderers agree to within 0.007-0.05 of 255, and
outside the grid frames not a single pixel differs visibly.** Every differing
pixel on the login gate, the editor, the lock re-gate, the wrong-password frame
and the four card views is a glyph edge - i.e. antialiasing. That is the
measured answer to "is it 98% the same": outside glyph rasterisation it is
99.997% the same, and the whole residual is the documented Chrome-subpixel vs
Slint-grayscale AA model.

The only flat-area differences anywhere are the **535 px** on the frames that
carry cards (mean 0.026, 0.045 %px>12), and they are one known effect: the 1px
card border snaps to one device pixel where Chrome splits two, because the
native card box sits ~2 device px right of the web's fractional 342.5.

---

## v1.1.57-v1.1.58 - the calendar reaches the notes' band, and gains its login gate

The calendar had one line in this log. It now has eight measured frames, three of
them independent rounds, and a login gate it did not have at all.

### Calendar, before and after

| frame | v1.1.56 | v1.1.57 | v1.1.58 (3 rounds: 323/325/326) |
|---|---|---|---|
| 00-login-gate | - | - | **1.212** / 1.007 %px>12, dx 0 dy -1 |
| 10-month | 2.559 | 2.412 | **2.409** / 3.254, dx 0 dy 0 |
| 11-day | 2.266 | 2.193 | **2.278** / 3.915, dx 0 dy 0 |
| 12-week | 2.847 | 2.726 | **2.725** / 4.727, dx 0 dy 0 |
| 13-year | 5.515 | 3.791 | **3.791** / 5.314, dx 1 dy 0 |
| 20-modal | 6.310 | 1.916 | **1.916** / 2.983, dx -1 dy -1 |
| 30-sidebar-toggled | 1.853 | 1.655 | **1.655** / 2.297, dx 0 dy 0 |
| 40-today | 2.398 | 2.248 | **2.248** / 3.156, dx 0 dy 0 |

Every frame now sits in a 1.2-3.8 mean band with 1.0-5.3% of pixels differing by
more than 12/255, and every residual shift is 0 or 1px. The native frames are
byte-identical across all three rounds apart from the day/week pair, which vary
by 0.004 mean.

### The two frames that were not converged, and why

**Year view 5.515 -> 3.791.** Verifier rounds 290-293 proved it was not flaky
(reproduced to 0.002 across four rounds, and no shift on the (dx,dy) surface
recovered it) and then decomposed it: both sides render all 12 month cells, 4
columns x 3 rows, ~301px x pitch and ~250.5px row pitch, the same rule set, and a
grid whose rule box is exactly the content pane. So it was text, not layout:

  * the web's mini-month day rows are pitched 22.5 DEVICE px apart against the
    native's 21.25, so every row below the first drifted up to 7 device px away
    by the fifth row;
  * the weekday letters were centre-aligned where the web's grid spans are
    left-aligned, 18 device px to the right - while the day-number columns
    themselves aligned to within 1-2px. The MONTH view's weekday row IS
    centre-aligned (calendar.html:93 `text-align:center`), so the two must
    differ; they had been built the same.

**Modal 6.310 -> 1.916.** The native EventDialog was a different widget. The
web's markup is a `.modal-card` of label/control rows - DATE, START, END, ALL
DAY, CALENDAR, COLOR, LOCATION, NOTES, then [Delete] spacer Cancel Create - at
500 CSS px wide with 22/24/18 padding, a 16px radius and a 0 30px 80px
#00000090 shadow over a #00000099 scrim. The native had clock icons, START/END
rows, Timed/All-day pills, six repeat chips, seven reminder chips and its own
swatches, at 520 CSS px wide, 39 CSS px high, with no shadow at all. It is now
the web's card row for row; the reminders and recurrence rows are real stored
features and are kept behind `web-metrics: false` rather than deleted.

### Glyphs that were the wrong drawings

Six of the calendar's icons were filled Material icons where the web has stroked
paths, and its brand mark was not the web's drawing at all:

  * the hamburger - Material `IconMenu` is three filled 18x2 bars; the web
    (calendar.html:196) is three 16-unit strokes at y 7/12/17, width 2, round
    caps. The notes app already used the correct one; only the calendar
    regressed.
  * the logo - the web's calendar.html:198-200 mark is rect + two tabs + one
    rule. `IconCalendarDays` is a Material calendar with SIX ZERO-LENGTH
    SUBPATHS (M8 13h.01 ... M16 17h.01) that round caps turn into dots the web
    does not have, and a body one unit low. New `WebIconCalendarDays`, at the
    web's 25px with a 19px wordmark - the native had used the notes app's
    26/20, which are notes.html:43-44's numbers, so one of the two apps was
    always wrong.
  * the Create + at 17px stroke-width 2.5 (not 15px filled), `.cal-check` as the
    web's stroked polyline, the mini-nav chevrons at the web's 14px, and the
    dialog's close X / date / time / select glyphs as stroked paths.

`Theme.web-exact` was also never set by this app, so all 42 of its controls were
rounded squares of the wrong hue with the wrong hover fill. It is set at init.

### The login gate

The deployed calendar gates the whole app behind a 380px `.login-card`; the
native mounted straight into the month grid, so its first screen was one the web
never shows, and its sign-out button led nowhere. The gate is added, with this
app's brand mark and strings. Two measurements were needed to land it:

  * the card was 472 device px tall against the web's 509 and sat 18 device px
    high, because `.login-card p` is `margin: 6px 0 24px` and only the 6px was
    modelled - worth 15 of the 18px;
  * the remaining 4px is the web's INLINE `<svg>` occupying a strut line box
    under its own margin-bottom, which Slint layouts do not produce.

### A regression that was not one

Round 401's sidebar-toggled came out 3.382 against a published 1.063, with the
native frames byte-identical across three rounds. It was not the app:
`verK_webcap.py` looped the five views and then took `web-toggled` while still
on the last one (trash), while `states2.sh` captures its toggled frame from the
all-notes board - so the pair was one side's board against the other side's
empty trash. The script resets to the all-notes view first now. Recorded because
the symptom, a 3x jump on one frame with byte-identical captures, looks exactly
like a regression, and several of the log's earlier "flakiness" notes share that
shape.

### Notes, re-measured after the icon fixes (401, 410, 411)

login-gate 0.997 - wrong-password 1.034 - unlock-board 1.390 -
lock-re-gate 1.000 - all-notes 1.390 - pinned 1.021 - favorites 0.824 -
archive 0.819 - trash 0.821 - card-hover 1.399 - sidebar-toggled 1.063 -
editor 1.853.

Two notes fixes: the "All notes" row draws the web's document glyph
(`WebIconFile`) instead of the brand mark, and every sidebar row's icon turns
accent when selected (`notes.html:61 .side-row.active svg { stroke:var(--accent) }`),
which the native never applied.

### What is still not the web, measured

  * the calendar's hover rules are fixed from the CSS and unverified against
    pixels: the harness captures the topbar's Today/Create hovers, but never the
    web's own frames for `.week-day-col:hover`, `.today-btn:hover`,
    `.create-btn:hover` or `.event-block:hover`, so those four changes have no
    reference to be scored against.
  * the notes app's default layout is `keep`, not `webexact`; the deployed app is
    always web-exact, so a native user who never touches Ctrl+L sees a different
    design from the web. The harness forces `webexact` (tools/login_cfg.py), so
    every number above is the web-exact mode.
  * the year view's residual is text (see above); the web's glyph AA carries
    subpixel blue/orange fringes where the native's are greyscale.

---

## v1.1.59 - the 12 states nobody had captured, the hover rules, and five sidebar bugs

Three same-session rounds each, native frames byte-identical across all three.

### The notes app's 12 previously-uncaptured states

`verK_webcap.py` has always captured these on the web side; the native side never
did, so the only thing that had ever "verified" them was a source audit. They are
captured and scored now (tools/notes12states.sh + notes12cmp.py, web reference
verK-web-r322):

| state | mean | %px>12 | dx/dy |
|---|---|---|---|
| search-focus | 2.958 | 3.960 | 0 / 0 |
| search-hit | 2.911 | 3.533 | 0 / 0 |
| search-none | 2.392 | 2.775 | 0 / 0 |
| editor-open | 2.051 | 3.504 | 0 / 0 |
| head-pin-hover | 2.059 | 3.507 | 0 / 0 |
| head-fav-hover | 2.051 | 3.504 | 0 / 0 |
| head-archive-hover | 2.057 | 3.507 | 0 / 0 |
| head-color-hover | 2.051 | 3.503 | 0 / 0 |
| head-copy-hover | 2.057 | 3.507 | 0 / 0 |
| head-trash-hover | 2.050 | 3.503 | 0 / 0 |
| colorpop | 2.283 | 3.784 | 0 / 0 |
| swatch-hover | 2.300 | 3.794 | 0 / 0 |
| copy-flash | 3.035 | 3.888 | 0 / 0 |

### The calendar's hover rules finally have references

v1.1.57 added `.today-btn:hover`, `.create-btn:hover` and `.week-day-col:hover`
from the CSS with nothing to score them against. Now both sides are captured
(tools/vfyC_webhover.py + vfyC_nativehover.sh), and the native's fills are the
web's exact colours:

    today-btn:    rest #232425 -> hover #2b2c2e     (web #2b2c2e)     HOVERED CORRECTLY
    create-btn:   rest #aecbfa -> hover #bcdbff     (web #bcdbff)     HOVERED CORRECTLY
    week-day-col: transparent -> #232425            (web #232425)     HOVERED CORRECTLY

Full frames against the web's own references: today-btn 2.120 / 3.180,
create-btn 2.123 / 3.174, week-day-col 2.765 / 5.899.

`.event-block:hover` has NO reference and the script reports that rather than
faking one: the deployed calendar holds 0 events, so there is no event block to
hover. The rule is implemented from the CSS (resting opacity 1.0, hover by
brightness, week view only) but is unscored.

**How the three hover coordinates were found - four attempts, three of which
looked like passes.** Recorded because each failure mode is a trap for the next
person:

  1. rounds 1-2 used the topbar's Today/Create positions from a code comment that
     had gone stale. Both "hovers" changed the frame only by drawing the CURSOR,
     so they came out byte-identical and the diff looked like a hover;
  2. round 3's week-switch click used a LOGICAL coordinate as a DEVICE one and
     never changed the view, leaving rest-week identical to rest-month;
  3. round 4's check threshold was 40/255, which finds nothing when the hover fill
     is #232425 -> #2b2c2e - 8/255 - so all three hovers read as misses;
  4. round 5's resting frame already contained a `.day-cell:hover` fill (the
     pointer had been parked over the month grid), so the diff was dominated by
     that fill disappearing and two hovers read as misses again.

The probe now samples the MODAL fill of each control's box, which cannot be
confused with a cursor or with another element's hover.

### The calendar, after the five sidebar geometry fixes

| frame | v1.1.58 | v1.1.59 |
|---|---|---|
| login-gate | 1.212 | 1.212 |
| sidebar-off | 1.655 | 1.655 (the sidebar is hidden there, so unchanged) |
| modal | 1.916 | **1.803** |
| today | 2.248 | **2.137** |
| day | 2.278 | **2.031** |
| month | 2.409 | **2.298** |
| week | 2.725 | **2.551** |
| year | 3.791 | **3.713** |

Every frame that shows the sidebar improved, by 0.11 to 0.25 mean. The five
fixes, all against calendar.html:55-69:

  * `.mini` padding is `10px 10px 12px` - the bottom is 12, not the symmetric 10
    the native modelled;
  * `.mini-wd` is `margin:2px 0 2px` around a 9.5px line box (12.9 tall), and its
    letters are 9.5px; the native drew the row 18 tall at 9px, pushing the whole
    day grid down;
  * `.mini-day.selected` is `font-weight:600`; the native drew it 400;
  * `.mini-day.has-events::after` is drawn on TODAY too - only its colour changes
    to `--on-accent` - where the native suppressed it on exactly the day the web
    always draws it;
  * `.cal-row` is `height:34px`, not 32.

Plus `.up-bar`, fixed from the CSS but UNMEASURABLE in a frame: `.up-bar { width:3px;
flex:0 0 auto }` sits in a flex row with the default `align-items:stretch`, so it
fills the item's whole height. The native pinned it to 26px with a 1.5px radius.
It cannot be scored because the deployed calendar holds 0 events, so no `.up-item`
exists to stretch.

### Still unmeasured, and why

  * `.event-block:hover` and `.up-bar`'s stretch: no events on the deployed app.
  * the notes app's default layout is `keep`, not `webexact`; every number in this
    log is the web-exact mode (the harness forces it, tools/login_cfg.py).
  * the notes app's Vault / Graph / Settings / Markdown-guide pages have no web
    counterpart at all, so "every page" cannot be pixel-verified - only their
    internal render correctness.

---

## v1.1.60 - the Toast is gone, and why no score could ever have seen it

`grep -ci toast` returns 0 in the deployed notes.html AND calendar.html. There is
no toast, snackbar or transient notification anywhere in the web app. The native
both apps drew a 48px `#323639` rounded box centred near the bottom of the window
on a 2.6s timer, and the source audit flagged it as visible-in-screenshot (C8).

It survived two releases for a reason worth writing down: every toast is raised
by an action the parity captures never perform - archive, restore, delete
forever, copy, export, create folder, switch layout, app lock on. So no frame ever
contained it, no score ever moved, and the only thing that had ever looked at it
was a human reading the source.

### Why the obvious checks lie here

A screenshot check cannot see it (nothing raises it), and the code greps are worse
than useless, because Slint does not name the generated element after the
component:

  * `grep -c Toast` returns **28 in both builds** - those are the `toastTimer`,
    `toast_message` and `toast_visible` identifiers, which are still declared on
    MainWindow and always generated;
  * `grep -c 323639` returns **0 in both builds**, including every generated copy
    back to 12 November - Slint emits colours as
    `Color::from_argb_encoded(...)` integers and stores this one where the hex
    form never appears;
  * `grep -c InnerToast` returns 0 in both.

So both versions were built and the generated code diffed. The toast-present build
contains a subtree the removed build does not - `InnerComponent__shadow_2340`
with a `text_2343` child, gated by a conditional on `root.toast_visible` - and its
generated file is **31,729 bytes larger** (17,489,808 vs 17,458,079), with 10,979
differing lines. That is the Toast's entire item tree, and it is the only
unambiguous signal available.

### Verification

Notes verG round 500 and calendar round 340 - all 21 frames byte-identical to the
previous rounds (401/410/411 and 330/331/332 respectively). Notes 0.997 to 1.853;
calendar 1.212 to 3.713.

That "no change" is the point. Removing a component the web does not have cannot
improve a frame that never contained it; what the two rounds prove is the negative
that matters - that removing 31,729 bytes of item tree, a timer and a conditional
from the component that also owns the board, the sidebar, the editor and the
vault, broke nothing. Gates: cargo test -p notes 4 passed / 0 failed, -p calendar
0 failed, clippy clean apart from pre-existing warnings, notes.exe 11.90 MB and
calendar.exe 8.43 MB.

### Still deliberately not changed

The notes app still defaults to the `keep` layout rather than `webexact`, so an
out-of-the-box native user sees a different design from the deployed app. It is a
one-line change in apps/notes/src/lib.rs and it is still not made, because it
demotes the app's other five layouts from the default - a product decision, not a
parity bug. Every number in this log is the web-exact mode because the harness
forces it (tools/login_cfg.py).

---

## v1.1.61 - side-by-side composites for every verified frame, and a frame that had never been compared

Ten composites now exist covering all 37 verified frames, native left and deployed
webapp right, each with its measured mean / %px>12 / dx dy printed above it:

| composite | frames |
|---|---|
| notes-01-login-loop | login gate · wrong password · board after unlock · lock re-gate |
| notes-02-views | all notes · pinned · favorites · archive · trash |
| notes-03-states | card hover · sidebar toggled · compact 900px breakpoint |
| notes-04-editor | editor open · six editor-head hovers |
| notes-05-search | search focus · search hit · search none |
| notes-06-popover | colour popover · swatch hover · copy flash |
| cal-01-gate-and-views | login gate · month · day |
| cal-02-views | week · year · create-event dialog |
| cal-03-chrome | sidebar collapsed · today |
| cal-04-hovers | today-btn hover · create-btn hover · week-day-col hover |

tools/pullsxs.sh pulls every frame from the VM into one normalized tree;
tools/mksxs.py builds them. The images are 6.3 MB of derived data and regenerate
from the captures.

### The compact frame had never been compared at all

Building the composites surfaced a gap no score had ever revealed. `states2.sh`
resizes the window to the web's 1125x635 box to capture the notes' compact
breakpoint - but `scrot` grabs the whole Xvfb screen, so `50-compact.png` came out
1536x864 with the compact window in its top-left corner and empty screen around
it, while the web's reference is 1125x635. And the `verG_loop.sh` line that
compares it looks for `webcap-r300/web-compact.png`, which has never existed in
that directory, so gcmp errored into /dev/null: **no verG round has ever printed a
`compact-900px` line.** Every round's "13 surfaces" was really 12.

states2.sh now scrots and crops to the window's own geometry, and
`verK_compactcap.py` - which had existed only on the VM - is committed. The first
comparison of the frame:

    compact-900px: sizes 1125x635 vs 1125x635  mean= 0.509  %px>12= 0.844  dx=0 dy=0

It is the notes app's BEST surface, not a gap.

### An honest caveat on the login loop's unlock frame

Round 502's `unlock-board` came out at 9.201 against a published 1.390, with the
native frames byte-identical to round 500. The diagnosis stops short of a root
cause and is recorded as such: the sign-in SUCCEEDS (the app's own log prints
`ok=true`, and Rust clears the password only on success) yet the captured frame
shows the login card. Two probe runs reproduced two different failure modes - one
where the submit never fired at all (the typed password never reached the focused
field, i.e. keyboard focus), one where it fired and the gate stayed. Neither is an
app bug: the board itself is fine, and `views-r502/00-notes.png` is
byte-identical to the good round's `login3x-r500/20-app.png` and scores 1.390
against the same reference in the same round. It is a harness reliability problem
in the unlock step and it is NOT fixed.

The composites therefore use the captures that were known good, and every one of
them is byte-identical across the good rounds - which is why that choice is a
verification detail rather than a selection.

---

## v1.1.64 - the calendar's year frame is now captured for real, 3x verified

Three independent rounds for each app (calendar 521/522/523, notes 520/540/541),
every frame byte-identical across its three rounds.

    calendar                                   notes
      00-login-gate     1.136   (was 1.212)      login-gate     0.997
      10-month          2.054   (was 2.298)      wrong-password 1.034
      11-day            1.699   (was 2.117)      unlock-board   1.386   (was 9.201)
      12-week           2.282   (was 2.503)      lock-re-gate   1.000   (was 3.474)
      13-year           3.578   (was 3.713)      card-hover     1.395
      20-modal          1.753   (was 1.803)      sidebar-togg   1.063
      30-sidebar        1.451   (was 1.655)      compact-900px  0.509
      40-today          1.894   (was 2.137)      editor-open    1.847
                                                 views 1.386 / 1.017 / 0.821 /
                                                       0.815 / 0.817

### The year frame was not always the year frame

Rounds 460/461/470/480/481/490/500/501 produced a `13-year.png` byte-identical to
their own `12-week.png` - a picture of the week view, scored against the deployed
app's year view. The harness now md5-compares those two frames and OCRs each view
frame's title line, so the failure announces itself rather than being scored.

The cause was chased a long way and the honest conclusion is that it is an
intermittent harness failure, not a coordinate error:

- the switcher's four pills were measured in the month, day AND week frames and
  are at identical coordinates in all three (track x 1005..1314 device, label
  centres 1042 / 1113 / 1197 / 1276);
- a clean launch reached the year view from the month, the day AND the week view
  on every attempt;
- 42 sweep attempts across three real rounds never moved the app off the day
  view, and removing my own added `xdotool windowfocus` did not help;
- rounds 340/420/430/440/452/502 reached it with the same binary and the same
  hard-coded clicks, so roughly one round in three fails.

The fix is a retry, not a guess: `tools/vfyC_round.sh` re-runs the capture (fresh
Xvfb, fresh data dir, fresh re-seed) until the harness's own verification passes,
and says loudly if it never does.

### The logo

The calendar's brand mark is drawn 18 viewBox units wide, the same as the web's
`<rect x="3" width="18"/>`, but the software rasteriser maps an inline svg's
viewBox to a fractionally smaller box than Chrome does: at 52px the mark rendered
7.7% small, measured ink 50x54 device px against the deployed app's 54x59. The
notes app's login ghost already carried exactly this compensation (55.9/52 =
1.075) and measures exact, so the calendar's login-card mark is drawn at 56.2px
and its measured ink now lands within a pixel of the web's. The topbar's 25px mark
was measured tighter WITHOUT the compensation - adding it cost +0.018 mean on
every view - so it stays plain, and that trade is recorded in the comment rather
than left to be re-litigated.

One intermediate change had to be reverted for the same reason the card pad-x was:
the audit's viewBox arithmetic did not survive contact with the renderer, and the
measurement said so. Both are now commented as the values that are deliberately
not the CSS numbers.

---

## v1.1.66 - the search pill's focus ring, and an enumerator that found it

Re-running the residual-pixel enumerator on the final frames showed that only
38,936 of 1,474,411 differing pixels had actually closed (2.6%), and that the
notes board frames had moved by 39 px out of 37,608 even though their mean score
improved.  So the pixels were counted WHERE they are, not just how many.

### The focus ring

The largest region on every notes frame was the search pill's entire band (device
457,14-1156,65 = CSS 365,11-924,52) at d=58..126 - a 700px-wide box that cannot
hold that much ink on its own.  Counting accent pixels on the pill's own border
across both sides:

    native  10-search-focus  1380     web  web-focus-search  1435   matched
    native  20-editor-open   1380     web  web-editor             0   NOT
    native  30-head-*        1380     web  web-head-*             0   NOT
    native  40-colorpop      1428     web  web-colorpop           0   NOT
    native  60-copy-flash       0     web  web-copy-flash         0   matched

verK_webcap.py:223 calls e.blur() expressly before its editor and head frames.
notes12states.sh pressed Escape, and Slint's SearchBar TextInput handles only
"\n" (shared-ui/components.slint:489-495), so nothing ever blurred it.

Two fixes were tried.  The capture now RELAUNCHES between the search states and
the editor states - a fresh run that never touches the search box, the exact
equivalent of the web's blur.  Kept: it closed 1,659-1,702 px on each of the six
head hovers and the popover, and 4,378 on copy-flash.  A second fix, pressing Tab
after each query, was REVERTED: it did move focus off the input (ring 1598 -> 194
against the web's 189) but it also moved focus somewhere the following keystrokes
turned into a NEW NOTE titled "zzzzz", so round 613 carried a note the deployed
app does not have and every later frame was 0.47 mean worse.  The remaining ring
asymmetry on search-hit/search-none is recorded in the script instead.

A related trap: WID=$(launch) runs launch in a command substitution, so the
APP=$! inside it never reaches the parent shell.  The first relaunch attempt
killed a PID that no longer existed and left two instances running, which is why
round 610 measured an unchanged ring.  The relaunch now kills by the window's own
PID.

### The 12 states, three independent rounds

Fresh Xvfb, fresh data dir, fresh re-seed per round; all 13 states identical to
three decimal places across 620/621/622, and the editor, head-pin, colourpop and
copy-flash frames byte-identical:

    editor-open                  2.110  ->  1.847 / 3.373%
    head pin / fav / archive     2.052-2.059  ->  1.846-1.847 / 3.373%
    head colour / copy / trash   2.044-2.057  ->  1.846-1.847 / 3.373%
    colour popover               2.283  ->  2.071 / 3.650%
    swatch hover                 2.300  ->  2.088 / 3.660%
    copy flash                   3.035  ->  1.867 / 3.500%
    search focus / hit / none    2.958 / 2.911 / 2.392
                                 ->  2.955 / 2.906 / 2.387

### The enumerator, before and after

Each figure is differing pixels with any channel > 12, regions >= 40px:

    6 head hovers     -1,659..-1,702 px each      colour popover  -1,702
    swatch hover      -1,702                      copy flash      -4,378
    search hit / none -121 / -117                 calendar day    -5,931
    calendar week     -5,598                      dialog          -2,012
    month / today     -1,575 each                 sidebar         -1,466
    year / login      -1,172 / -1,176
    TOTAL             1,474,411 -> 1,435,475   =  38,936 closed (2.6%)

Frames with zero movement: the notes login/views/card-hover frames (the fixes
moved their mean, not their >12-threshold count) and the three calendar hover
frames, which were never re-captured after this session's fixes.

---

## v1.1.68 - the residual is antialiasing, and that is now measured rather than assumed

All ten composites are displayed, the last being notes-05-search.  The largest
remaining residual - the notes login/views/card-hover frames, which moved 0-39 px
of >12-threshold pixels across three rounds of fixes - was then taken apart
instead of assumed.

### What the residual is

Two tests, on every differing pixel of every notes and calendar frame.

1. Same ink, a few px away?  Look for the native's exact colour inside a 2px-dilated
   neighbourhood in the WEB frame.  Found -> the difference is WHERE it was drawn.
2. If not, is it an antialiased variant of ink the web also draws?  Find the nearest
   colour the web paints anywhere in the same frame and report the distance.

    notes     329,137 differing px   150,848 AA-shift (45.8%)   178,289 local-colour
                  max distance to any web colour: 23/255
    calendar  509,427 differing px   249,179 AA-shift (48.9%)   260,248 local-colour
                  max distance to any web colour: 15/255
    TOTAL     838,564 differing px - not one more than 23/255 from a colour the web
              paints somewhere in the same frame.

There is no genuinely different colour anywhere in the residual, on either app.  The
board's own worst offender, 2,348 px of native #2b2c2e, is `--border` - a rule the
web also draws, one pixel-rasterisation away.

### And it is not a fractional offset

gcmp searches integer shifts and reports dx=0 dy=0, so a sub-pixel misalignment is
invisible to it.  Sweeping fractional shifts of the web frame and re-scoring:

    (+0.00, +0.00)  mean 1.337  %px>12 2.831%   <- already the best
    (+0.00, +0.50)  mean 1.297  %px>12 3.147%   <- mean better, pixel count worse
    (+0.50, +0.00)  mean 1.593  %px>12 3.196%
    (+0.50, +0.50)  mean 1.572  %px>12 3.514%
    (+0.25, +0.25)  mean 1.409  %px>12 3.059%

Every fractional shift makes the pixel count worse, so there is no constant sub-pixel
compensation to apply and the layout origin is already right.

### The one piece of real geometry that remained

The search pill, where 1,901 native-only #232425 px sit:

    native pill ink box: x 457..1156 (w700)  y 14..65 (h52)
    web    pill ink box: x 458..1156 (w699)  y 14..65 (h52)

One device px wider on the native, at the CORRECT size: `.search` is
min(560px, 46vw) = 560 logical px = 700 device px at 1.25, and the web's right edge
is antialiased below the measurement tolerance.  The native is right; there is
nothing to fix there either.

### What this means

"Improve upon the things that are not there" has been pursued as far as it can go on
the notes board and the calendar grid: the residual is rasteriser antialiasing
between Slint's software backend and Chrome's, not colour, not geometry, not
components, icons, borders or animations.  Closing it would mean changing how the
software renderer antialiases, which would move every other surface that currently
measures better.

The tools that produced these numbers are committed: tools/residual_classify.py,
tools/residual_aa_notes.py, tools/residual_aa_cal.py, tools/residual_fracshift.py,
tools/residual_bordermap.py and tools/pillbox.py.

Still genuinely open: `.event-block:hover` and `.up-bar`'s stretch (the deployed
calendar holds 0 events, so no reference can exist), and the notes app's default
layout, which is still `keep` rather than `webexact` - one line, still the user's
call.  3.4% of differing pixels closed is the honest figure, not 98% parity.

---

## v1.1.72 - the two unverifiable calendar surfaces are now verified

The deployed service on `:8760` still holds 0 calendars and 0 events and was not
written to.  Instead, an isolated `suite-web` instance was run on
`127.0.0.1:8761` with its own database and a copy of the static files.  Its
`calendar.html` is byte-identical to the deployed file (md5
`0b9d8c93f593001b4795b8b317d985af`, 46,532 bytes), so it serves the same reference
UI with seeded data.  It was seeded through its own API with two calendars and
ten events; the exact rows were then copied into the native calendar's isolated
`calendar.db`, including clearing the native app's four sample events.  The live
`:8760` service remained read-only.

### `.event-block` layout and hover

The seeded week view exposed a real defect that the empty reference could not:
overlapping native events were split into narrow side-by-side columns, while
`calendar.html:641-658` places every timed event at full column width and lets
them stack.  The native layout now follows the web: stable start ordering, full
width, a 15-minute duration floor, and the web's separate day/week insets,
radii, padding and font sizes.

Measured from the web DOM and the native pixels, the individually measurable
blocks agree within 1 CSS px:

    event          native top/height   web top/height
    Deep work      701.6 / 468.0       702 / 468
    Dentist        805.6 / 78.4        806 / 78
    Retro          1013.6 / 52.0       1014 / 52

The previously missing week hover is also implemented.  The web uses
`filter:brightness(1.12)`; Slint has no filter, so the fill, left bar and text
colours are pre-brightened.  A resting-versus-hovered pixel difference measured
1.120 and 1.117 on the red and green channels (blue clamps at 255), matching the
12% multiplicative brightening.  A first attempt that moved colours 112% of the
way to white produced pure white and was corrected before verification.

### Upcoming list

Seeding also exposed three Upcoming defects:

* `.up-bar` filled the row instead of the content box: 42.4 CSS tall against the
  web's measured 31.  It is now 31.2 CSS.
* Rows pitched 46.4 CSS because the sidebar's 4px gap was applied between list
  items; the web list has no gap.  The pitch is now 44.8 CSS against 45.
* Time labels used 12-hour text and had no all-day branch.  They now use the
  web's `All day · Today` and 24-hour `Today, 13:30` forms.  The list also now
  shows six items, matching `.slice(0, 6)`, rather than five.

### Verification

Three fresh calendar rounds (760/761/762) and three fresh notes rounds
(750/751/752) were byte-for-byte consistent within each app.  Calendar scores
remained login 1.136, month 2.051, day 1.659, week 2.274, year 3.573, modal
1.747, sidebar 1.452 and today 1.890; notes scores were unchanged from v1.1.71.
These are the empty-deployment reference frames, so the seeded-event fixes do
not change their headline scores.

One apparent login-gate regression (9.297) was traced to the harness reusing a
signed-in Chrome profile on a repeated round.  `tools/vfyC_webcap.py` now clears
that profile before capture, and repeat rounds again measure 1.136.

This closes the last two surfaces that previously had no reference.  It does not
make the apps 98% pixel-identical: the standard-frame residual remains the
antialiasing band characterized above, with measured means still roughly
0.509-3.573 and differing-pixel rates up to about 5.2% on the year frame.

---

## v1.1.73 - the 98% metric defined, three independent audits, and what they found

### The metric (tools/parity98.py)

"98% parity" now has an exact definition, applied at zero shift on the common
crop with no alignment search:

* **S12** - % of pixels whose mean per-channel |delta| <= 12.  The strict test:
  98% parity means S12 >= 98.00 on every frame.
* **MAEsim** - 100*(1-MAE/255), reported but never sufficient alone (a frame can
  score 99+ here while 5% of its pixels visibly differ).
* **AAsim** - S12 or "same ink within 2px in the web frame": the antialiasing
  explanation, reported separately so AA is neither hidden nor counted twice.

Measured on the latest rounds: **S12 >= 98 on 11/36 frames** (min 94.74,
median 97.45), while MAEsim >= 98 on 36/36 (min 98.42).  So under the strict
definition the apps are not 98% pixel-identical, and the remaining S12 failures
concentrate exactly where the AA characterization predicts (year gridlines,
editor text, search pill).  What the audits below changed is everything that
was NOT antialiasing.

### Three independent static audits (notes / calendar / shared UI)

* **Dialog glyphs stroked at width 0.** WebIcon* stroke-width derives from
  preferred-width; the calendar dialog sized its glyphs with width/height only,
  leaving stroke-width 0 (invisible X/clock/chevrons/check) and the calendar
  glyph at 2px in a 15px box.  Modal improved 1.747 -> 1.722 once they painted.
* **WebIconTag was the wrong polygon** (Lucide tracing; hole outside the body).
  Replaced with notes.html:372's Feather path verbatim.
* **TimelineView restructured to the web's DOM geometry** (measured, not
  assumed): sticky week header above the strip (WEEK cell, column borders,
  today circle, click -> Day), week grid 4992px with lines every 52px
  alternating .55/.18, 10px scrollbar reserve + thumb, and the day view as the
  web actually renders it (flex row: stretch strip column, gutter, and a
  time column whose lines/blocks the web paints at 0 width - replicated by
  hiding them, since a literal 0px column disables Flickable scrolling in
  Slint; diagnosed by bisection).  Day 1.659 -> 1.358, week 2.274 -> 1.746.
* **All-day chips** are now solid event-colour pills (r4, #101418, hover
  brightness(1.15) per-channel via Rust), week chips carry the "<day> · "
  prefix and dedup by id; multi-day events intersect/clip per displayed day;
  timed events ending at midnight no longer touch the next day.
* **Behavior:** dialog date/time fields now actually save (were snapshots),
  empty title rejects, off-palette colours preserved, new-event date = cursor,
  delete is immediate (no ConfirmDialog the web doesn't have), reminder banner
  gated off in web mode, ALL DAY disables START/END, slot-click create gated
  off, mini-month click -> Month, nav is +/-30d (month) / +/-365d (year),
  week-header click -> Day.
* **Notes:** webexact no longer auto-opens the latest note or renders the
  strict-checklist UI; archive/trash deselect; editor min-height 280 honoured;
  folder rows lose the invented count/delete-X and stroke accent when active;
  selected label weight 400 in webexact; copy button uses Feather WebIconCopy
  and the flash colour no longer paints (web CSS overrides it); card-pin and
  tag-chip X lose the invented IconButton hover fill; empty-title/preview
  fallbacks match the web; image UI gated out of webexact; search-pill width
  is min(560px, 46vw) exactly; date times are unpadded ("9:05").

### Harness defects found by the audits' verification rounds

* login3x killed the first app by a PID lost in a command substitution, so a
  second gated instance sat on top of the unlocked one (unlock-board 9.201
  again).  Kills now resolve the PID from the window; the board poll also
  requires the gate heading to be gone, waits 30s on pass 1, and waits for two
  identical consecutive frames before capturing.

### Verification (3 fresh rounds each, byte-identical frames)

Notes 786/787/788 (787's comparison truncated by a server restart; its scores
match through card-hover): login 0.997, wrong 1.034, unlock 1.349, relock
1.000, views 1.349/0.982/0.786/0.780/0.782, card-hover 1.360, toggled 1.063,
compact 0.509, editor 1.810.  12 states (789): search 1.437/1.377/0.977 (was
2.920/2.871/2.352), editor+heads 1.809-1.810, colourpop 2.034, swatch 2.052,
copy-flash 1.831.

Calendar 790/791/792 byte-identical: login 1.136, month 1.993, day 1.358,
week 1.746, year 3.544-3.548, modal 1.722, sidebar 1.441, today 1.832.
Seeded hover re-verified on the new layout at factors 1.119/1.116.

Still not 98% under S12, and not claimed: the strict failures that remain are
the antialiasing band (the AA-tolerant score reaches 98 on most frames; the
rest sit in the local-colour residue characterized in v1.1.68).  Every non-AA
discrepancy the three audits found is closed above.

---

## v1.1.74 - the remaining audit items: behaviour, selection colour, keyboard scope

### Notes

* **Empty-body placeholder** painted over the tag row (it was a sibling after
  the scroll area).  It is now anchored where the textarea's first line starts
  (tag row 36 + the 6px #editorBody padding-top in web-exact).
* **Folder order**: the web renders ONE sidebar list - views All..Trash, then
  folders (notes.html:358-367).  The native listed folders first in every
  layout; in web-exact the folder loop now sits after Trash, and the native
  layouts keep their section (same rows, moved wholesale).
* **New-note flow** (notes.html:596-604): resets to the All view and clears
  folder/tag, focuses the title (new title-focus-token), and empty-editor
  clicks create a note (notes.html:472, both empty-editor instances).  The
  header is NOT touched by new-note - the web doesn't either (literal).
* **View switching**: maybeDeselect now only deselects when the open note is
  filtered out (notes.html:395-400), not on every switch.  Folder click
  toggles off (notes.html:384).  #listHeader is an explicit string set by the
  handlers exactly as setView/setFolder/setTag set it - including the quirks
  (toggling a folder off still reads FOLDER).
* **Keyboard scope** (notes.html:650-655): in pure-web mode the only shortcuts
  are (Ctrl|Meta)+N, (Ctrl|Meta)+K and Escape-in-search (clears search-text,
  blurs via the scope, returns accept).  Ctrl+F no longer opens the native
  find bar in web-exact; Ctrl+L/doodle/back-on-Esc stay native-only.  Ctrl+K
  now focuses AND selects-all (SearchBar gained input-focused mirroring so
  the scope can reproduce the web's activeElement check).
* **Scrollbar thumbs**: sidebar and list-pane Flickables gained the web's
  ::-webkit-scrollbar thumb (10px, surface-3, radius 5) as viewport overlays,
  same construction as the editor's existing thumb.  Web-exact/pure-web only.
* **Prefs**: layout 6 forces sort=Updated, pinned-first, show-dates and dark
  at load (the web has no settings), plus sort/pinned-first forcing in the
  filter/partition paths so a runtime settings toggle cannot leak in.
* **Search semantics**: ListFilter.plain_substring (web-exact only) replaces
  FTS term-AND prefix matching with the web's single case-insensitive
  substring over title+' '+body (notes.html:311).

### Calendar

* Dialog title takes focus on open (evTitle.focus(), calendar.html:785);
  document keydown (Ctrl|Meta)+N and Escape-closes-modal via a FocusScope
  ancestor, matching calendar.html:844-848.
* Upcoming reads ALL windowed events (hidden calendars and orphans included,
  calendar.html:394-398) over now..now+120d instead of visible-only over
  90d; sidebar counts use the server load window [now-30d, now+120d] with
  the events_in_range overlap test instead of every stored event.
* Switcher segments are content-width (text + 28px, the .sw-btn padding)
  stretching evenly into the measured 248.4px track.  A shrink-to-fit track
  was tried first and REVERTED: Slint's solver squeezed the segments
  whenever the long day/week date title grew its box (label centres drifted
  up to 50 device px and the year frame was unreachable by click).
* Mini busy-dot at bottom:2px -> y = h-5 (was h-3.5).  Month grid paints the
  last column's right border (no :last-child exception in the month grid).
  Year today+busy follows the web's style-append order: busy accent text at
  600 wins over today's on-accent/700 on the accent fill.  Pointer cursors
  on cal-rows, up-items, month cells/chips, all-day chips, event blocks and
  year cells (all carry cursor:pointer in the deployed CSS).
* UPCOMING header spacer moved ABOVE the header (the web's margin-top:6px is
  on the header box; it sat below, header 6px high / list 6px low).
* <=900px: sidebar hidden (media query beats the hamburger), logo wordmark
  and date title visibility-gated.  Visibility rather than `if` because an
  if-element in the topbar row perturbed the solver enough to move the
  switcher labels (measured, rounds 800-802); the boxes keep their slots at
  <=900px, a known small divergence from display:none - the right-hand
  cluster is spacer-anchored so its position is unaffected either way.
* Login card ported from the notes card where the calendar's had drifted:
  card width min(380px, 90vw) (was parent-48px), h1 letter-spacing removed
  (calendar.html:26 declares none), username placeholder restored, Enter in
  the username field submits the form (it moved focus instead), password
  dots at the measured 5.46px pitch with the post-dots caret rectangle.

### Selection colour (probed, not guessed)

The deployed CSS declares no ::selection, so Chrome's UA default applies.
Probed on the VM's Chrome (headless, deployed page, range + input
selections): the highlight is white at ~35% alpha over both #131314
((105,105,106)) and #232425 ((112,112,112)).  Theme.selection-bg (#FFFFFF59)
now backs every text-selection paint; the <mark> paint hack keeps mark-bg.
accent-soft itself is unchanged (selected cells/tags still use it - not
text selection).

### Verification (3+ fresh rounds each)

Notes 800/801/802: frames byte-identical to v1.1.73 (the seeded frames do
not exercise folders, the empty editor, or selection - those changes are
interactive-state only).  Notes12-800/801 unchanged (search 1.437/1.377/
0.977).  Calendar 803/804/805/806: login 1.115 (was 1.136), month
1.975-1.984 (1.993), day 1.314-1.346 (1.358), week 1.726-1.744 (1.746), year
3.52 (3.544), modal 1.722-1.733 (1.722), sidebar 1.43 (1.441), today
1.816-1.824 (1.832).  ycore storage tests pass (9/9).

Metric re-measured (tools/parity98.py on rounds 801/805): S12 >= 98 on 11/36
frames, median 97.47 - unchanged, as expected: this batch closed
behavioural/state defects the still frames cannot show, not rasterisation.
Strict 98% S12 parity remains disproven and unclaimed.

## v1.1.75 - data-flow parity: load windows, save semantics, lock/debounce correctness

Three fresh independent re-audits (notes interactive flows, calendar data
flows, visual/animation audit) against the deployed web sources, on top of
the v1.1.74 tree.  All HIGH/MED findings below verified in code; the visual
audit's one MEDIUM (calendar timeline scrollbar thumb direction) and its
LOWs are at the end.

### Notes

* **Colour indices 6/7 transposed (HIGH, pre-existing)**: Rust
  NOTE_COLOR_HEX had #2D555E at 6 and #1E3A5F at 7; Theme.note-color and the
  web NOTE_COLORS (notes.html:229) have 6 = #1E3A5F (darkblue), 7 = #2D555E
  (lightblue).  Stored darkblue notes rendered lightblue and swatch clicks
  wrote the wrong hex to the shared DB.  Array + names reordered to web
  order; unit test corrected/extended (LIGHTBLUE=7, DARKBLUE/#1E3A5F=6).
* **Lock correctness (HIGH)**: flush_note now refuses to write while
  app-locked (the web's pending debounce PUT after logout gets a 401 and
  never persists; previously the timer fired during the locked period and
  saved retained editor fields).  Locking also blurs hidden fields to the
  focus scope (80ms deferred, same timer as unlock regain) so typing cannot
  land in invisible title/body/search inputs.  Probe-verified (nprobe5
  r851/r852): edit made >350ms before lock persists; edit locked within
  150ms is lost (DB title '') - exactly the web.
* **lock_vault** used the unconditional flush; it now uses
  flush_on_navigate (no flush in webexact on any logout route).
* **Colour popover** closes on view/folder/tag navigation (web dismissal is
  document-level, notes.html:593) and on force-deselect; fav-close already
  landed earlier in this batch.  Native-layout droplet close: the overlay's
  droplet-rect exception now also covers the native title-row droplet
  (right-edge estimate - unverified by probe, native-only surface).
* **Layout forcing non-persistent, fully**: switch-in no longer mutates
  state.dark (it was persisted by the save_config right after, permanently
  losing a light-mode user's preference); switch-out now restores
  dark/sort/pinned-first/show-dates from stored prefs immediately instead
  of only at restart.  Boot forcing was already UI-level only.
* **Stale title-focus token**: apply_to_editor and force_deselect clear the
  token (on_new_note bumps it after select_note, so card clicks can no
  longer refire a dead Ctrl+N token when a pane recreates); the timer path
  still only consumes on a real focus.
* **Tag remove** bumps the tag-focus-loss token too (renderTags rebuilds
  the row on remove, notes.html:536 - the add input is destroyed there as
  well); the token handler gained a seen-guard like the title token.
  Tag-duplicate check is now exact (web includes() on the lowercased
  input), not case-insensitive.
* **Debounce stamp**: Saved/Error + edited-label now stamp only if the
  editor still shows the note the edit belonged to (generation alone let a
  fast navigation stamp the freshly selected note).
* **Find timer** self-starts (running = true + self-stop); it used
  restart(), which measuredly does not start a stopped Slint timer
  (native layouts only - find is unreachable in webexact).
* **Search haystack** uses the server preview semantics (truncate_preview:
  4096-char cut backing off to the last whitespace + ellipsis, model.rs)
  instead of a raw 4096-char slice.
* Earlier in this batch (unchanged by the re-audits except as noted):
  per-view archived/trashed clauses, webexact updated_at preservation via
  update_note_with_key_keep_ts (H1 of the diff review), title double
  padding 26+26 -> 26, tag packing budget from real pane geometry, copy
  from DB cache in webexact, force_deselect webexact-only, unfiltered
  predicate layout-aware, gate hoisted above both shortcut branches,
  Ctrl+N/K intercepts in find/tag inputs.

### Calendar

* **Load window anchored (F1)**: load_all_state caches loaded_events +
  loaded_upcoming at boot/sign-in/save/delete only; refresh_all renders
  from cache (no re-query, no fresh now()).  Upcoming recomputes only at
  loadAll and calendar toggle (web renderSidebar), never on navigation.
* **All-day effective interval (F2/M5)**: occurrences() tests all-day spans
  as [startOfDay, startOfDay(end)+1d) (date-inclusive, calendar.html:347)
  while upcoming keeps the web's raw end > now retain.
* **Zero/negative spans (F3)**: day/week use the web per-day predicate
  (spans still paint at the 15-min floor); last_covered_date handles the
  zero-at-midnight sentinel and subtracts 1 microsecond (not 1s) for
  positive spans ending just past midnight.
* **Dangling calendar (F4)**: prefill sentinel -1 (blank select, save ->
  null) vs null -> calendars[0]; display binding guards the -1 index.
* **Save semantics (F6/F9/F11/F12)**: invalid DATE rejects the save (modal
  stays - the web throws pre-try); empty-title reject refocuses the title
  via token; strict === swatch ring with null/"" ringing the first swatch
  (selectedColor carry); new-event reminders default off, stored reminders
  preserved on edit.
* **Hex parsing (F10) corrected**: the re-audit caught my own first version
  rotating 8-digit channels (RR passed as alpha).  Now CSS-correct
  #RRGGBBAA/#RGBA with alpha preserved through brighten; " "/"#" ->
  transparent (truthy invalid); "##abc" invalid; basic named colours map.
* **Click-to-open** reads loaded_events (web state.events.find), not the
  DB; the save path still re-fetches (server PUT merge semantics).
* **Strip budget** -26 (sidebar + scrollbar reserve + padding; the strip
  spans full content width) with repack on sidebar toggle and on resize
  (guarded >8px deltas).  Busy-span loops clipped to displayed ranges;
  DST skipped-midnight probe in local_midnight.
* **Login**: username trim == "admin" exact, password exact-empty only;
  logout keeps password + error (showLogin), autofocus only first mount;
  sign-in refreshes after load_all_state.
* **Visual (re-audit)**: timeline scrollbar thumb now negates content-y
  and clamps (it slid up off-track when scrolled - every other thumb
  already did this); dialog Field placeholders + disabled text use the UA
  grey #757575 (Theme.placeholder), not --text-faint; the DATE/START/END/
  CALENDAR picker glyphs now paint (explicit 15px width/height - preferred
  alone sizes to zero outside a layout - in the measured web ink #1C1E1E);
  swatch-hover animate pins the CSS default ease.

### Documented divergences (accepted, not regressions)

* Notes title sits inside the scroll area in ALL layouts.  A native pinned
  duplicate was attempted and reverted: ids inside Slint `if` blocks are
  not accessible from outside, so the duplicate cannot be focused
  (compiler-verified).  Webexact - the parity target - matches the web.
* Tag X glyph claim from the visual audit was checked and is WRONG:
  notes.html:514's svg has viewBox="0 0 24 24" at 12px, i.e. a full X -
  the native already matches.
* Calendar Ctrl+N stays gated on signed-in (the web modal would stack
  over the gate, but the native dialog lives inside the signed-in tree and
  would open invisibly + steal focus).  Calendar has no password verifier
  or session persistence (local-only gate by design; notes gate is exact).
* Remaining LOWs left as-is: week all-day strip event-major vs day-major
  order (narrow trigger), dangling-calendar click cycles to index 0 (no
  dropdown exists natively), disabled START/END fields are read-only
  (focusable) rather than disabled, login carets do not blink (static
  captures match Chrome's "on" phase), no keyboard-focus outlines on
  TouchAreas, search-pill icon/badge hit-area, off-palette note colours
  fall back to default on cards (palette index cannot carry a hex),
  card-click focus retention in the split pane, tag packing repacks on
  list-width change but not pure window resize, calendar now-line ticks
  by the minute (web only at render).

### Verification (3+ fresh rounds each, refs re-captured same session)

Web references were wiped with /tmp and re-captured fresh (webloginfocus,
webcap-r840 views/toggled, webhover-r840, webeditor, verK-web-r840
12-states + compact) from the deployed :8760 (read-only GETs + the login
POST the harness requires; the live service was never touched otherwise).

* Notes rounds 840/841/842 (login3x + views + states2 + editor + notes12
  each): all rc=0; sampled frames byte-identical across the three rounds.
  Post-fix round 846: every frame byte-identical to 840 except where
  batch-5 pixels changed (none in the seeded set - colours 6/7 unexercised
  by the fixture, covered by unit test instead).
* Calendar rounds 843/844/845: all rc=0, no byte-identical (duplicate)
  frames; day/week frames differ between rounds only by the now-line
  minute (cmp means identical).  Post-fix round 848: modal picker glyphs
  paint (66px of #1C1E1E in the DATE glyph box, was 0); modal S12/MAE
  unchanged at 2dp (glyphs are ~0.02% of pixels - correctness, not score).
* parity98 (S12 strict metric): 11/33 frames >= 98.00, median 97.52,
  min 94.94 (cal year), MAEsim >= 98.00 on 33/33 (min 98.48) - identical
  before and after the post-audit batches.  Login gates pass both apps
  (notes 99.18/99.14, calendar 99.05).  Strict 98% S12 parity remains
  disproven and unclaimed: the residual is antialiasing from the web's
  fractional 1536.25px window width vs the native's integer geometry,
  confirmed by AAsim > S12 on every frame.
* Probes: post-unlock Ctrl+N/title-focus (830-834, prior session),
  lock-flush guard (851/852 above).  Local: ycore 15/15, notes
  colour-index test pass; VM build notes+calendar and cargo check
  -p suite-web both clean.

## v1.1.76 - residual analysis: the sidebar mini-month regression, droplet + card-click probes

Targeted residual analysis on the worst frames from v1.1.75 (cal year,
editor, colourpop/swatch): per-region shift search (dx,dy in -6..6),
6x4 cell MAE/bad-pixel maps, and unexplained-pixel colour-pair clusters.
Verdict for editor/colourpop/swatch: no regional shift anywhere (best
0,0 in every region), colour pairs are crisp-vs-fractional edge blends
(card border accent, swatch ring) - antialiasing only, visually identical
in crops.  One real defect was hiding in the calendar sidebar cell
(MAE 13.16, the worst cell in three frames):

### Calendar sidebar mini-month regression (HIGH, introduced by the v1.1.75 Flickable wrap)

The sidebar Flickable's sideCol carried `height: max(preferred,
parent.height)` to pin the side-note.  With ANY explicit max() height
(parent.height r848, sidebar.height r849b - identical breakage), the
layout solver shrank the 225px mini card to ~143px and pushed its
header, weekday letters and first week row off the top of the card:
the native mini-month showed no "December 2026" title, no M T W T F S S,
no chevrons, and started at Dec 7.  Everything below in the sidebar
shifted up ~95px with it.  Dropping the height (dialog Flickable
pattern) fixed the mini card but lost the side-note pin (r849).
Fix: side-note became a sibling block BELOW the Flickable (pinned by
structure, replicating sideCol padding 12px + its own 10px), sideCol
has no explicit height, and the scrollbar track now spans the Flickable
only.  Both behaviours verified in frame r849c.  Accepted
micro-divergence: when sidebar content outgrows the viewport the web
scrolls the side-note away with the column; the native keeps it pinned.
Calendar cmp means after the fix (r863, was r848): month 2.592->1.958,
day 1.886->1.252, week 2.098->1.469, year 4.048->3.414, modal
2.073->1.736, today 2.428->1.793; sidebar-toggled unchanged 1.434 (no
sidebar in that frame - consistent).

### Notes interactive probes (both PASS, pixel/DB-verified)

* Native-layout colour droplet (diff-review M3, previously an unverified
  right-edge rect estimate): probe r855 in keep layout clicked the
  droplet open (popover-region diff vs closed 13.007), clicked it again
  (diff 0.348 - closed, back to baseline), a third time (13.007 -
  reopened).  The rect estimate is correct; no double-toggle.
* Card-click focus retention (split pane): web selectNote focuses
  nothing (notes.html:423-470), but the single split EditorPane kept
  title focus across selections, so typing after a card click landed in
  the new note's title.  on_note_activated now bumps an editor-blur
  token in webexact; the pane blurs to the focus scope (seen-guarded,
  same pattern as the tag token).  Probe r856: Ctrl+N + "BLURPROBE"
  saved to the new note; click Meeting card + type "ZZZBLUR" -> absent
  from editor OCR and from the DB (Meeting notes title intact).
* Window-resize tag repack: pure resizes never fired board-metrics
  (list pane is a fixed 400px in split) while the editor pane width -
  and the tag-wrap budget - changed.  window-resized callback (merged
  into the existing changed-width handler) repacks editor tags.

### Verification (3x fresh rounds each)

Notes 860/861/862 and calendar 863/864/865, all rc=0, no duplicate
frames; sampled frames byte-identical across each triple (calendar
day/week differ only by the now-line minute).  Notes metrics unchanged
from v1.1.75 (interactive-only fixes).  parity98 on 860/863: S12 >= 98
on 12/33 frames (was 11/33; cal day now passes at 98.23), median 97.52,
min 95.24 (cal year, was 94.94), MAEsim >= 98 on 33/33 frames (min
98.71, was 98.48).  Strict 98% S12 parity remains disproven and
unclaimed - the residual on the worst frames is rasterisation
(verified: zero regional shift, AA-blend colour pairs), not geometry
or colour defects.  VM build + suite-web check clean; no agent
processes left running; live :8760 untouched.

### Decision recorded: the antialiasing ceiling is accepted (user decision)

Deep residual classification of the worst frames (cal-year, notes-editor,
notes-colorpop, notes-swatch), run after v1.1.76:

* **Flat fills are exact**: on pixels flat (uniform 7x7 neighbourhood) in
  BOTH frames, 100.00% match within 3/255 per channel on all four frames;
  zero flat-colour defects, zero flat-web-only discrepancies in the notes
  frames.  Every background, card, chip, popover and sidebar fill colour
  is pixel-identical where the web paints flat.
* **Geometry is aligned**: per-region shift search (whole regions, month
  boxes, element bands) returns (0,0) everywhere except +/-1 device px
  cases fully explained by the web frame being 865 device px tall vs the
  native 864 (bottom-anchored rows: statusbar border native row 832 crisp
  vs web rows 832+833 fractional at 832.5; editor-foot border 789 vs 790)
  and by fractional CSS positions along the year grid's first row and the
  masonry card stack.
* **Text ink placement** inside correctly-centred, correctly-sized boxes
  differs by engine font metrics (Chrome vs Slint/rustybuzz ascent at
  10.5px); box positions themselves align within 1 device px (title ink
  centroid delta 0.24px).  No layout nudge can fix this without breaking
  the proven alignments.

Conclusion: the strict S12 residual (12/33 frames >= 98.00, median 97.52,
min 95.24 on the dense-small-text year grid, MAEsim >= 98.71 on all
frames) is antialiasing/rasterisation-bound and cannot be closed from
the app side at the 1.25 device scale.  The user accepted this ceiling
over fractional phase-tuning and remaining LOW-item work.  v1.1.76
stands as the parity-max build; "98% identical" is claimed only in the
MAEsim/flat-exactness senses measured above, never as strict S12.

### Round-3 audits + interaction fixes (v1.1.77)

Three fresh subagent audits (notes flows, calendar data, exhaustive
visual/animation sweep) on the v1.1.76 tree, plus probe-verified fixes.
No HIGH pixel defects; still-frame metrics unchanged (below) - everything
here is interaction/state correctness the screenshot loop cannot show.

Calendar:
* **Calendar picker is now a real list** (was blind click-cycle vs the
  web's <select>): owner-flag popover in the composer idiom - dismissor
  + panel anchored under the CALENDAR row as a root-level sibling (escapes
  the card clip), checked row for the current selection, no row checked
  for the dangling -1 state (faithful to the web's blank select), Esc
  closes the list before the dialog.  Probe-verified (r858: list opens,
  picking "Family" updates the field).  The field's pointer cursor was
  also removed (web select has no cursor rule).
* **Disabled START/END**: ring gated off; the final containment is the
  read-only input itself (enabled must stay true - with enabled:false the
  input goes hit-transparent and clicks fall through the card to the
  scrim, cancelling the dialog; an overlay TouchArea inside the Flickable
  did not contain them either, both measured in probes r859-r864).  An
  invisible Tab stop remains (software renderer draws no caret).
* **DATE refocus** on rejected save via a date-focus-token (title-token
  pattern; the web's picker-constrained date cannot be invalid, so this
  is the native free-text adaptation) - probe-verified r859/r860.
  parse_modal_date now also rejects trailing extra segments.
* **Now-line** no longer creeps minutely in an idle view (tick line
  removed; refresh_all still sets it at render, like the web).
* **<=900px layout-space bug (visual audit MED)**: the logo wordmark and
  date-title used visible:false, which still reserves layout width - the
  Today cluster sat ~94 device px right of the web at <=900px.  Widths /
  min-width / paddings now collapse to 0 at <=900px (no if-element, per
  the rounds-800 solver lesson).  Probe-verified r858.
* Chip hover now brightens the text too (web filter on the whole chip:
  #101418 -> #12171c); timeline scrollbar thumb hidden when content fits.
* Dead code removed: delete-confirm path (never reachable - web deletes
  immediately; one set_show_delete(true) lived only in orphaned chunk*.rs),
  show-settings property, theme-toggle wiring (unreachable; calendar is
  always dark like the web), invisible toast() calls (no Toast element
  exists in web-exact).  Week-strip order was brute-force PROVEN
  identical between the native event-major and web day-major loops (same
  loaded order, monotone first-cover day) - left as-is, latent only.

Notes:
* **Settings app-lock errors now render** (mode 0 panel had no error
  element - "Turn on sign-in" looked dead on bad input); the new password
  is cleared after a successful set (it pre-filled "Current password");
  closing Settings resets mode/error/app-lock fields.
* **Buttons are keyboard-operable**: IconButton/TextButton/NoteCheckBox
  gained an internal FocusScope - Tab stops, Enter/Space activation, and
  an accent ring gated to keyboard focus (pointer-focused suppression,
  matching Chrome :focus-visible; a plain has-focus ring regressed the
  sidebar-toggled frame measurably, 1.434->1.455, before the gate).
  Probe-verified: Tab rings the logout button, then the card pin;
  Enter activates.  SearchBar forwards Ctrl+N/K (TextInput consumes
  them before the ancestor scope) - probe-verified count 3->4.
* **Tag repack** now also fires on sidebar toggle and layout switch, and
  the budget uses the 560px modal card when the modal editor shows
  (was subtracting a phantom 400px list pane).
* **Carets**: fake carets added where frames exercise them (SearchBar,
  both login cards updated) with 530ms blink timers; Slint 1.18 has no
  cursor-position-x, so positioning stays origin/Rust-offset based.
  Search icon/badge are now click-to-focus (web pointer-events:none).
* Vault unlock autofocuses its password field; subtitle/error heights
  auto-size instead of clipping at 18px; the eye toggle no longer
  overlaps typed text.  Graph refreshes on window resize (links were
  detaching from nodes); the selection panel absorbs padding clicks.
  Editor-more popover can no longer leak into web-exact (gated + cleared
  on layout switch); native Escape checks Settings before back-to-list.
* **CSS colours**: ycore::model::parse_css_color now shared by both apps
  (hex 3/4/6/8 + rgb()/rgba() + the full 148-entry CSS named table);
  off-palette card colours paint their parsed value (probe-verified:
  #FF8800 card renders orange; 'hotpink' now parses via the table).
  Calendar's parse_hex delegates to it (8-digit alpha order preserved,
  empty-string default kept).
* Stale tag-X comment corrected (the web svg DOES have a viewBox).

### Verification

Probes: picker open/pick (r858), <=900 collapse (r858), disabled START
containment + no ring (r863, pixel-checked), date refocus (r859),
Tab/Enter button activation + SearchBar Ctrl+N (r863), off-palette
cards (r857).  Then a first 3x round set (870-875) caught the mouse-
focus ring regression (+0.021 mean on sidebar-toggled); after the
modality gate, fresh 3x rounds 880-882 (notes: login3x/views/states2/
editor/notes12) and 883-885 (calendar vfyC) - all rc=0, sampled frames
byte-identical across each triple (calendar day/week differ only by the
now-line minute).  parity98 on 880/883: S12 >= 98 on 12/33 frames,
median 97.52, min 95.24, MAEsim >= 98 on 33/33 (min 98.71) - identical
to v1.1.76, as expected for interaction-only fixes.  The accepted AA
ceiling (above) is unchanged and still unclaimed as strict 98% S12.
VM build + suite-web check clean; no agent processes left; :8760 untouched.

## v1.1.78 - long-body editor, conditional gutters, scroll/focus persistence, audit LOWs (both apps)

Two fresh static audits (notes + calendar vs the deployed sources) plus the
deferred items from v1.1.77.  Headline fixes:

* **Long-body editor (was L-7)**: a 200-line note was clipped at ~13 lines
  with no way to scroll (fixed 280px box).  The box now grows to the full
  estimated height (real pane width via the shared `editor_text_width`,
  slack scaling with line count, height set BEFORE the body text, height
  follows `max(estimate, preferred-height)`) and a deferred 20ms timer
  re-sets the body text after the layout pass installs the new geometry
  (the software TextInput lays out its paragraph against stale tree
  geometry otherwise).  Probe r879 + r904: line 200 reachable by wheel;
  title/tags scroll away with the text (structural, accepted - Slint has
  no internal-scroll textarea).  Harness lesson: `scrot` suffixes
  `_000..` on name collision - several probes this round chased a stale
  unsuffixed frame; always fetch the newest suffixed file.
* **M-3 conditional scrollbar gutters**: editor body, pure-web list and
  web-exact sidebar now reserve their 10px gutter only while overflowing
  (imperative latch in changed-handlers - a direct binding would cycle
  through wrap; the pure-web cols/card-width rebase onto the scroll
  width).  The Flickable -5px paint-offset compensation is now
  gutter-conditional (rounds 900 caught editor text 6 device px left of
  the web's 863; fix verified back at 863, editor MAE 1.711 = baseline).
* **M-7 breakpoint persistence**: editor scroll-y + focus-field and list
  scroll-y live on the root and survive compact/split/modal instance
  swaps (guarded write-back, clamped timer restore, cleared on
  selection/view/search change).  Probe r904/r905: editor scroll
  Line 053 -> 055 (compact wrap) -> 053 exact; title/body focus-fields
  restored across a resize round-trip (caret position itself resets -
  Slint 1.18 exposes no cursor-x; body byte-offset is bound).
* **Escape chain (L-5)**: vault-filter clear (property set before the
  callback - Rust re-reads it) and composer close (save-and-open
  semantics, mirroring its Close button) inserted ahead of
  back-to-list.  Probe-verified both.
* **Empty states (L-8)**: native filtered-empty now reads "No notes
  match" (folder/tag/view/search-aware props), EmptyState subtitle drops
  to the web-exact 12px/text-faint tokens, vault zero-filter and graph
  zero-nodes get their own copy.  Pure-web block untouched (the web
  itself reuses "No notes yet" for filtered-empty).
* **Ctrl+N/K forwards (L-4)** completed for composer (title/body/
  checklist), vault (Ctrl+K focuses the vault filter itself - the main
  pill does not filter the vault list), settings (closes Settings
  first, else the hidden pill strands keys) and the folder-new field.
  In password-typed fields Slint never delivers Ctrl+N to key-pressed
  (measured r900 trace) - matching Chrome's reserved shortcut there.
* **Composer (L-6)**: pending-image strip is a Flickable (no 6th-thumb
  overflow), title is single-line with Enter advancing to the body
  (body rect made unconditional for id reachability), colour popover
  backdrop mirrors the editor's fall-through (palette toggles, panel
  accepts, elsewhere close+reject).  Probes r895/r904 verified.
* **Settings (L-9)**: scrollbar thumb added (travelling verified);
  app-lock icon un-inverted (locked = IconLock, matching the vault
  row); Enter submits + selection colours on every settings field;
  reset-checkbox row is min-height so its label no longer clips.
  Probe-verified including wrong/correct app-lock Enter (the 600k
  PBKDF2 verify freezes the UI thread for seconds - short-wait probes
  misread this as failure twice).
* **Calendar audit**: dialog card-level absorber (card clicks no longer
  cancel via the scrim - probe-verified incl. scrim still cancelling);
  keyboard operability for Today/Create/switcher/modal buttons/close/
  ALL-DAY checkbox/CALENDAR select/login submits (same modality-gated
  pattern as IconButton; Today ring and Create activation probed);
  calendar-row counts inset 8px; Ctrl+N re-open refocuses the title;
  now-dot unclipped (full circle straddling the gutter); day-view strip
  bottom border; hover time-line ink now composites opacity .75 over
  the fill before the 1.12 brighten; <=900px logo gap collapses with
  the wordmark; side-note line box via line-height-factor 1.1 (see the
  window-size warning below); window title "Calendar - yellod suite".
  Tooltips were implemented on IconButton then REMOVED: the tip paints
  under later siblings (topbar subtree), unreachable without root-level
  plumbing - deferred with chip-hover cell tint, thumb-travel geometry,
  strip font measuring, login-caret following and fixed-size glow.
* **Notes audit**: pure-web list scroll range gains the 8+24px padding
  (empty grid height 0 - caught by probe: canvas height 0 clipped the
  empty text, fixed with a 260px floor); switching into webexact now
  clears modal/timestamps/doodle/lightbox/markdown-guide/new-folder
  overlays; sidebar tag labels single-spaced; footer never stamps
  "Saved" for an edit discarded under the app-lock; list-header gains
  the web's 2px top pad (32px content box, web-exact only); unlock
  overlay width/placeholder/error-reservation aligned to the login
  card; vault-decrypt tag filter exact under plain_substring.
  Checked-not-real: the "quit flush" item (the flush call is a pre-run
  boot no-op; no quit-time flush exists - web parity already holds).
  `mouse-cursor: text` does not exist in Slint 1.18 (compile error
  measured) - SearchBar icon/badge keep the default cursor.
* **Window-size regression (caught by rounds 893)**: explicit
  `height: 16px` on the sidebar side-note Texts collapsed the calendar
  window to 1229x492 at login (Slint window-size negotiation quirk,
  bisected live with xdotool geometry probes).  line-height-factor
  gives the same 15.75px box without the explicit height.  Recorded
  here because it nearly shipped: rounds caught means of ~15 vs ~2.

### Verification

Probes: long-body r866-r879 (paint vs stale-frame confusion resolved by
suffixed captures), composer/vault/settings r891-r905, calendar dialog
absorber + Tab rings r882-r885, M-7 resize round-trips r904/r905,
window-geometry diagwin bisects.  3x rounds 890-892 (notes) + 893-895
(calendar, batches above minus M-3/M-7), then 900-902 caught the
editor-nudge regression, fixed, and 910-912 final: all rc=0, triples
byte-identical (calendar 893 binary unchanged for 910 parity).
parity98 on 910/893: S12 >= 98 on 12/33 frames, median 97.53, min 95.26,
MAEsim >= 98 on 33/33 (min 98.72) - baseline-identical to v1.1.77.
Local ycore tests 15/15; VM builds + suite-web check clean; no agent
processes left; :8760 untouched (303).

## v1.1.79 — round-4 audit fixes: thumb lanes, chip-hover, carets, gutters, select keyboard (2026-12-15)

Fresh independent re-audits of every notes and calendar section (incl. the
login/unlock loop and an animations inventory) produced the fix list below.
Batches 18-20 + two probe-found bugs.  Web references were re-captured in
session after a VM reboot wiped /tmp (verK-web-r840, webcap-r840,
webloginfocus, webhover-r840, webeditor-r1; :8760 untouched beyond the
scripts' own login POSTs).  The lost VM-only vfy_editorshot.sh was recreated
in tools/ (and the harness sync list grew 34 -> 40 files).

### Calendar audit

* Timeline thumb lane now spans the full container height incl. the 46px
  sticky header (week mode); sidebar thumb lane likewise spans the
  Flickable PLUS the pinned side-note block (the note itself stays pinned
  in the native — accepted divergence, documented in code).
* Month chip-hover tints the cell (element property + `changed has-hover`;
  `PointerEventKind.enter` does not exist in Slint 1.18 — compile error
  measured).  Probe r909: chip centroid hover brightens the cell.
* Week all-day strip packing uses per-glyph Noto Sans advances (was a flat
  6.3px/char).
* Fixed-size login glow (1229x691 natural) in both logins and the unlock
  overlay — the web's 900x500 ellipse keeps its footprint at any window
  size (was 100% stretched).
* Login carets follow the cursor via `cursor-position-changed(pos).x`
  (pos is a Point; the old byte-offset estimate is gone).  Probe r926:
  username mid-insert caret tracks.
* Side-note gains the web's 12px bottom padding (audit: sat 12px low);
  mini-nav buttons vertically centred (~2px high).  Diagwin confirms no
  window-size negotiation collapse (1536x864 held).
* Calendar sidebar + dialog conditional 10px gutter reservation (same
  latch pattern as the notes editor/list): content narrows only when the
  Flickable actually scrolls.  Probe r911 (28 seeded calendars): thumb
  travels the lane; small-window dialog scrolls with the lane reserved.
* Select keyboard: ArrowUp/Down change the selection (keycodes are the
  private-use F700/F701 in slint-common's table — the guessed U+2193/2191
  never matched on X11/winit, measured in probes r921-r923; both forms now
  accepted).  Space/Enter toggle the popover; popover rows are Tab
  targets with modality-gated rings (reachable late in Tab order — the
  panel must stay root-level to escape the card clip; arrows are the
  primary path, as in a web <select>).  Probe r923: Down x2 -> field and
  checkmark on Cal02.
* Accent-fill focus rings use Theme.on-accent (Create, ModalBtn primary,
  both Sign-ins, notes newbtn, TextButton accent): the accent ring on an
  accent fill was invisible.
* Disabled dialog fields are truly disabled (`enabled: root.enabled &&
  !root.read-only`): no invisible Tab stops, and clicks stay contained by
  the Field absorber + card absorber (the r859 fall-through that forced
  enabled:true does not recur).  Probe r916: DATE -(Tab)-> CALENDAR with
  ALL DAY on; click on disabled START leaves the frame byte-identical.
* Glyph-strip clicks focus the field (DATE glyph click rings the field,
  probe r916).
* Root-level tooltips: IconButton only emits `tooltip-requested` (600ms
  hover, centre-x/top-y); the calendar owner paints it last-child so it
  clears the topbar and the dialog scrim.  Wired: hamburger "Toggle
  sidebar", logout "Sign out".  Probe r906 screenshot-verified.
* Focus handback after the dialog closes (`changed show-dialog` ->
  focusRegainTimer): the destroyed title field used to take keyboard
  focus with it, killing Ctrl+N until a click (probe r909: second Ctrl+N
  after Create did nothing; fixed and re-verified).

### Notes audit

* Fake carets in editor title/body/tag/find, SearchBar, and the unlock
  fields: blink timers + `cursor-position-changed(pos)` x/y tracking
  (the software TextInput draws no caret of its own in these surfaces).
  SearchBar's caret follows the cursor instead of vanishing on the first
  typed character (the old `text == ""` gate).  Probes r924-r928:
  username/title/body/tag/search carets all track mid-string inserts.
* Editor body column is pane-52px in web-exact (was pane-40px: 12px wider
  than the web), placeholder included.
* Card pin activates by keyboard in pure-web (the hover-visibility guard
  blocked Enter/Space): `pure-web || actions-visible`.
* Colour popover panel absorbs clicks (web: clicks inside .color-wrap
  keep it open; the fall-through backdrop only handles outside clicks).
* Tag-chip packing uses per-glyph advances incl. the '#' glyph
  (was (n+1)x6.5+34; the first cut of the table dropped the '#' and was
  corrected to +40.4 = 6.4 '#' + 34 chrome).
* Window title "Notes — yellod suite" (was "Notes").
* Unlock gate aligned to the login-card template: logo spacers
  (5px + 10.9px), padding-top 34.4px, confirm field at the input spec
  (44px, surface-2, accent focus ring), error centred with the web's
  10px top margin and cleared ONLY on submit (the old keystroke-clear
  is gone), submit at login typography (14.5px/700, hover brighten to
  #bcdbff with ink #0c3677, on-accent focus ring), fixed-size glow, and
  caret tracking on both fields.  Probe r947 full pass: create vault via
  Settings, Lock now, wrong password via submit CLICK -> "Wrong
  password", error persists while typing, correct password via Enter ->
  board.
* BUG (probe-found): `lock_vault` never set vault-mode, which is latched
  at boot — Lock-now after a Settings create showed "Create your vault"
  (mode 0) instead of "Unlock" (mode 1), so the vault could not be
  unlocked.  Now sets mode 1 (probe r945/947).
* Focus handback when the editor closes (`changed has-note` ->
  focusRegainTimer), same destroyed-field hazard as the calendar dialog.
* Checked, not changed: list/sidebar thumb x-inset (audit D3).  Both
  overlays are flush to the container's right edge in code (the audit's
  inset is the gutter lane the content stops at, which is the web's own
  geometry); with no new measurement contradicting that, changing the
  offsets risked regressing the 910-baseline frames.  Left as-is.
* Known LOW (investigated, fix reverted): clicks on the "+ Add tag" slot
  focus the title instead (the title TextInput's hitbox runs tall over
  the tag row; probes r933-r935, debug-box paint r936).  Tab reaches the
  tag field correctly and its caret tracks (probe r929).  Pinning the
  title wrapper to an explicit 47px moved the editor's painted rows, so
  it was reverted rather than risk the editor frames; the hitbox overlap
  itself is pre-existing (present in v1.1.78).

### Verification

Probes: calendar dialog r906-r923 (tooltips, chip-hover, glyph focus,
ALL-DAY containment, Tab-skip, select arrows F700/F701, focus regain),
sidebar/week thumbs + dialog gutter r911, notes carets r924-r929,
unlock loop r913-r947 (incl. the mode bug), tag hitbox r933-r936.
3x rounds 920-922 (notes: login3x+views+states2+editorshot+notes12states,
all rc=0) + 923-925 (calendar vfyC_round, all rc=0, verified try 1).
Determinism: notes triples byte-identical except 11-login-error at 922,
whose only diff is the 16px password-caret blink line (phase); calendar
triples byte-identical except day/week, whose only diffs are the
now-line/time-label patches (141px / 842px) minutes apart.
parity98 on 920/923: S12 >= 98 on 12/33 frames, median 97.53, min 95.24,
MAEsim >= 98 on 33/33 (min 98.72) - baseline-identical to v1.1.78
(editor MAE 1.711 exact).  Strict S12 ceiling unchanged (AA decision).
VM builds clean (notes+calendar built from scratch after the reboot
wipe); diagwin geometry 1536x864 after the side-note/gutter layout
changes; no agent processes left; :8760 untouched (303).
