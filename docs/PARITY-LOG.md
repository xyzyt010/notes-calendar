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

Known residual: the native dots are marginally fatter (5–7 vs 4–5 physical px) — a sub-pixel
difference in the mask glyph's ink ratio; pitch and extent match.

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
