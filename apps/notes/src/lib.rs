//! yellod Notes — application logic.
//! UI lives in ui/notes.slint; state transitions are wired here.

#![windows_subsystem = "windows"]

use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use chrono::{Datelike, DateTime, Local, Utc};
use slint::Model;
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use uuid::Uuid;

use ycore::crypto::{self, VaultConfig, VaultKey};
use ycore::model::{NoteImage, NoteImageMeta, NoteSummary, NotesSort};
use ycore::storage::{notes as notes_store, open_notes_db};

/// Marker encrypted into the app-lock verifier (never stored verbatim).
const APP_LOCK_MARKER: &str = "yellod-app-lock";

/// Canonical note-card background colors (Keep-style dark palette, matches web).
/// Index in this array == (note color index - 1). Stored on the Note.color field.
// Order matches the web NOTE_COLORS (notes.html:229) and Theme.note-color:
// index 6 = #1E3A5F (darkblue), index 7 = #2D555E (lightblue).  The previous
// Rust order had 6/7 transposed, so stored darkblue notes rendered lightblue
// and vice versa (diff re-audit H1).
const NOTE_COLOR_HEX: [&str; 11] = [
    "#5C2B29", "#614A19", "#635D18", "#345920", "#16504B", "#1E3A5F", "#2D555E", "#42275E", "#5B2245", "#442F19", "#2C2D2F",
];
const NOTE_COLOR_NAMES: [&str; 11] = [
    "red", "orange", "yellow", "green", "cyan", "darkblue", "lightblue", "purple", "pink", "brown", "grey",
];

fn color_index(color: &Option<String>) -> i32 {
    match color {
        Some(c) => NOTE_COLOR_HEX
            .iter()
            .position(|h| h.eq_ignore_ascii_case(c))
            .or_else(|| NOTE_COLOR_NAMES.iter().position(|name| name.eq_ignore_ascii_case(c)))
            .map(|i| i as i32 + 1)
            // Off-palette stored colour: NO swatch is `.on` in the web
            // (renderSwatches rings only on exact palette match) - -1, not
            // the default swatch's 0.  note-color(-1) falls back safely.
            .unwrap_or(-1),
        None => 0,
    }
}

/// Parse a stored CSS colour the way the web paints it raw on cards
/// (notes.html:413 `el.style.background = n.color`): #rgb/#rgba/#rrggbb/
/// #rrggbbaa (alpha = low byte) plus the basic named keywords.  Returns
/// None for invalid strings (the web drops the declaration -> card-bg).
fn parse_css_color(s: &str) -> Option<slint::Color> {
    ycore::model::parse_css_color(s).map(|(r, g, b, a)| slint::Color::from_argb_u8(a, r, g, b))
}

/// (custom?, colour) for a stored note colour: custom only when the colour
/// is off-palette (index -1) AND parses as CSS.  Palette/default indices
/// keep the Theme.note-color path in Slint untouched.
fn card_custom_color(color: &Option<String>) -> (bool, slint::Color) {
    if color_index(color) == -1 {
        if let Some(c) = color.as_ref() {
            if let Some(parsed) = parse_css_color(c) {
                return (true, parsed);
            }
        }
    }
    (false, slint::Color::from_argb_u8(255, 0, 0, 0))
}

fn color_hex(idx: i32) -> Option<String> {
    if idx <= 0 {
        None
    } else {
        NOTE_COLOR_HEX.get((idx - 1) as usize).map(|s| s.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Prefs {
    // App lock (web login parity): PBKDF2 salt + AES-GCM verifier, stored in
    // config.json next to the vault config. Empty salt = no app lock.
    app_lock_salt: String,
    app_lock_verifier: String,
    layout: String,          // keep | notion | obsidian | neo | graph
    density: String,         // compact | cozy | roomy
    mobile_two: bool,
    sort: NotesSort,
    pinned_first: bool,
    md_cards: bool,
    show_dates: bool,
    clamp: i32,              // 0 = unlimited; otherwise max preview lines
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            app_lock_salt: String::new(),
            app_lock_verifier: String::new(),
            // Web parity is the shipped default: the deployed app's layout is what
            // this app is measured against, and every parity number on record was
            // produced in it.  A fresh install with no config.json now comes up in
            // it rather than in "keep", which demoted the five native layouts to
            // opt-in (they are all still reachable from the layout switcher).
            layout: "webexact".into(),
            density: "cozy".into(),
            mobile_two: true,
            sort: NotesSort::Updated,
            pinned_first: true,
            md_cards: false,
            show_dates: true,
            clamp: 0,
        }
    }
}

impl Prefs {
    fn layout_index(&self) -> i32 {
        match self.layout.as_str() {
            "notion" => 1,
            "obsidian" => 2,
            "neo" => 3,
            "graph" => 4,
            "web" => 5,
            "webexact" => 6,
            _ => 0,
        }
    }
    fn density_index(&self) -> i32 {
        match self.density.as_str() {
            "compact" => 0,
            "roomy" => 2,
            _ => 1,
        }
    }
    fn sort_index(&self) -> i32 {
        match self.sort {
            NotesSort::Updated => 0,
            NotesSort::Created => 1,
            NotesSort::Title => 2,
            NotesSort::Manual => 3,
        }
    }
}

#[derive(Debug, Clone)]
struct GraphPosition {
    x: f32,
    y: f32,
    z: f32,
}

slint::include_modules!();

struct AppState {
    db: rusqlite::Connection,
    config_path: PathBuf,
    dark: bool,
    seeded: bool,
    current_id: Option<Uuid>,
    /// Which note the editor currently holds — flush_note only writes back when these match.
    editor_note_id: Option<Uuid>,
    view: i32,
    search: String,
    active_folder: Option<Uuid>,
    active_tag: Option<String>,
    dirty_generation: u64,
    vault_cfg: VaultConfig,
    vault_key: Option<VaultKey>,
    vault_mismatch: bool,
    prefs: Prefs,
    graph_positions: std::collections::HashMap<Uuid, GraphPosition>,
    graph_yaw: f32,
    graph_pitch: f32,
    graph_zoom: f32,
    graph_selected: Option<Uuid>,
    graph_drag: Option<(Uuid, f32, f32)>,
    graph_rotate: Option<(f32, f32)>,
    graph_press: Option<(Option<Uuid>, f32, f32)>,
    graph_last_click: Option<(Uuid, std::time::Instant)>,
    graph_screen_positions: Vec<(Uuid, f32, f32, f32)>,
    doodle_context: u8, // 0 editor · 1 composer
    doodle_strokes: Vec<DoodleInternalStroke>,
    pending_note_images: Vec<NoteImage>,
    current_images: Vec<NoteImageMeta>,
    // Board layout (Rust-computed balanced masonry) — lefts/tops per flattened card
    board_layout: std::cell::RefCell<BoardLayoutInfo>,
    board_width: Option<f32>,
}

#[derive(Default, Clone)]
struct BoardLayoutInfo {
    lefts: Vec<f32>,
    tops: Vec<f32>,
    heights: Vec<f32>,
    col_of: Vec<usize>,
    cols: usize,
    pin_count: usize,
    item_w: f32,
    pin_item_w: f32,
    oth_item_w: f32,
    pin_cols: usize,
    oth_cols: usize,
    pin_block_h: f32,
    gap: f32,
}

#[derive(Debug, Clone)]
struct DoodleInternalStroke {
    id: i32,
    color: String,
    size: f32,
    points: Vec<(f32, f32)>,
}

impl AppState {
    fn list_filter(&self) -> notes_store::ListFilter<'_> {
        notes_store::ListFilter {
            folder_id: self.active_folder,
            tag: self.active_tag.as_deref(),
            archived: self.view == 3,
            trashed: self.view == 4,
            // Web view filters (notes.html:301-305): pinned = n.pinned,
            // favorites = n.favorite, trash = n.trashed - NO archived/trashed
            // constraint on pinned/favorites/trash.  Only All constrains both
            // and Archive constrains trashed (archived && !trashed).
            archived_any: self.prefs.layout == "webexact" && (self.view == 1 || self.view == 2 || self.view == 4),
            trashed_any: self.prefs.layout == "webexact" && (self.view == 1 || self.view == 2),
            favorites_only: self.view == 2,
            // The web passes the query untrimmed (notes.html:309-311: any
            // non-empty string filters, spaces included); native layouts trim.
            query: if self.prefs.layout == "webexact" {
                if self.search.is_empty() { None } else { Some(self.search.as_str()) }
            } else if self.search.trim().is_empty() {
                None
            } else {
                Some(self.search.trim())
            },
            // Layout 6 is the web app: its sort is always pinned-first then
            // updated_at desc (notes.html:314) and its search is ONE
            // case-insensitive substring (notes.html:311) - prefs the web
            // does not have must not leak into the parity layout.
            plain_substring: self.prefs.layout == "webexact",
            sort: if self.prefs.layout == "webexact" { NotesSort::Updated } else { self.prefs.sort },
            limit: 600,
        }
    }
}

// ---------- helpers ----------

fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("YELLOD_NOTES_DATA_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("yellod").join("Notes")
}

fn rel_time(dt: DateTime<chrono::Utc>) -> String {
    let local = dt.with_timezone(&Local);
    let now = Local::now();
    // The web labels dates with `toLocaleTimeString([], {hour:"numeric"})` and
    // its locale is en-GB, so it renders a 24-hour clock ("Today, 13:09").
    // Web hour:'numeric' -> no leading zero ("9:05", not "09:05").
    let time = local.format("%-H:%M").to_string();
    if local.date_naive() == now.date_naive() {
        format!("Today, {time}")
    } else if local.date_naive() == now.date_naive() - chrono::Duration::days(1) {
        // Web relTime(): `if (sameDay(d, y)) return 'Yesterday';` - yesterday
        // carries NO time, unlike today. This used to append it, which made
        // the label 16 CSS px wider than the web's the moment a note aged past
        // midnight.
        "Yesterday".to_string()
    } else {
        // Web: toLocaleDateString([], {month:'short', day:'numeric',
        // year:'numeric'}) in en-GB -> "3 Dec 2026" (day before month, no
        // leading zero, no comma).
        format!("{} {} {}", local.date_naive().day(), local.format("%b"), local.year())
    }
}

fn edited_label(dt: DateTime<chrono::Utc>) -> String {
    let local = dt.with_timezone(&Local);
    format!("Edited {}", local.format("%I:%M %p").to_string().trim_start_matches('0'))
}

fn word_count(text: &str) -> i32 {
    text.split_whitespace().count() as i32
}

/// Keep's shortest-column packing (matches the webapp's layoutMasonry()):
/// each note in order goes to the currently-shortest column. Columns stay
/// balanced and visual parity with the deployed site is exact.
fn shortest_column_assign(heights: &[f32], cols: usize) -> Vec<usize> {
    let n = heights.len();
    if n == 0 {
        return Vec::new();
    }
    let k = cols.max(1).min(n);
    let mut col_h = vec![0.0f32; k];
    heights
        .iter()
        .map(|&h| {
            let mut best = 0;
            for (i, &ch) in col_h.iter().enumerate() {
                if ch < col_h[best] {
                    best = i;
                }
            }
            col_h[best] += h;
            best
        })
        .collect()
}

/// Column ladder identical to the webapp's masonryColCount():
/// COL_TARGET { compact:160, cozy:186, roomy:240 }, small {142,166,198},
/// desktop clamp 2..7, phone clamp (2 if mobileTwo else 1)..4.
fn web_masonry_cols(board_w: f32, density: &str, mobile_two: bool, compact: bool) -> usize {
    let (target, small, gap) = match density {
        "compact" => (160.0f32, 142.0f32, 14.0f32),
        "roomy" => (240.0f32, 198.0f32, 26.0f32),
        _ => (186.0f32, 166.0f32, 22.0f32),
    };
    if compact {
        let mobile_gap = 12.0f32;
        let by_width = ((board_w + mobile_gap) / (small + mobile_gap)).floor() as i32;
        by_width.clamp(if mobile_two { 2 } else { 1 }, 4).max(1) as usize
    } else {
        let by_width = ((board_w + gap) / (target + gap)).floor() as i32;
        by_width.clamp(2, 7) as usize
    }
}

fn web_masonry_gap(density: &str, compact: bool) -> f32 {
    if compact {
        return 12.0;
    }
    match density {
        "compact" => 14.0,
        "roomy" => 26.0,
        _ => 22.0,
    }
}

/// Compute board card positions (absolute canvas coords) for the flattened
/// `pinned ++ others` list. Each section packs independently like the webapp's
/// `layoutMasonry()`: `ncol = min(masonryColCount(), cards.length)` and
/// `colW = (sectionWidth - gap*(ncol-1)) / ncol`, so a 2-card pinned section
/// stretches to two wide columns instead of sharing the others' narrow width.
/// `cols` is the global masonryColCount(); per-section widths are derived here.
/// Returns (lefts, tops, col_of, total_height, cols, pin_block_h, pin_cols, oth_cols, pin_w, oth_w).
#[allow(clippy::type_complexity)]
fn compute_board_layout(
    pin_heights: &[f32],
    others_heights: &[f32],
    cols: usize,
    item_w: f32,
    gap: f32,
    sectioned: bool,
) -> (
    Vec<f32>,
    Vec<f32>,
    Vec<usize>,
    f32,
    usize,
    f32,
    usize,
    usize,
    f32,
    f32,
) {
    let pin_n = pin_heights.len();
    let oth_n = others_heights.len();
    let n = pin_n + oth_n;
    if n == 0 {
        return (
            Vec::new(),
            Vec::new(),
            Vec::new(),
            0.0,
            cols,
            0.0,
            cols,
            cols,
            item_w,
            item_w,
        );
    }
    // Per-section column counts: web layoutMasonry() clamps to the section's own
    // card count, so few-card sections use wide columns.
    let gcols = cols.max(1);
    let pin_ncol = if pin_n == 0 { gcols } else { gcols.min(pin_n) };
    let oth_ncol = if oth_n == 0 { gcols } else { gcols.min(oth_n) };
    // Widths: caller passes `item_w` derived from `gcols`; derive per-section
    // widths from the same board width. Board width = item_w*gcols + gap*(gcols-1) + 20.
    let board_w = item_w * gcols as f32 + gap * (gcols as f32 - 1.0).max(0.0) + 20.0;
    let pin_w = if pin_n == 0 {
        item_w
    } else {
        (board_w - 20.0 - (pin_ncol as f32 - 1.0).max(0.0) * gap) / pin_ncol as f32
    };
    let oth_w = if oth_n == 0 {
        item_w
    } else {
        (board_w - 20.0 - (oth_ncol as f32 - 1.0).max(0.0) * gap) / oth_ncol as f32
    };
    let pin_x_of = |c: usize| 10.0 + c as f32 * (pin_w + gap);
    let oth_x_of = |c: usize| 10.0 + c as f32 * (oth_w + gap);

    let mut lefts = vec![0.0; n];
    let mut tops = vec![0.0; n];
    let mut col_of = vec![0usize; n];

    let pin_header = if sectioned && pin_n > 0 { 40.0 } else { 0.0 };
    // shortest-column packing, per section (matches the webapp's two grids)
    let pin_cols = if pin_n == 0 { Vec::new() } else { shortest_column_assign(pin_heights, pin_ncol) };
    let mut col_bottoms = vec![8.0f32 + pin_header; pin_ncol.max(1)];
    for i in 0..pin_n {
        let c = pin_cols[i];
        lefts[i] = pin_x_of(c);
        tops[i] = col_bottoms[c];
        col_of[i] = c;
        col_bottoms[c] += pin_heights[i] + gap;
    }
    // end of the pinned block (including its header); used to place the OTHERS label
    let pin_block_h = col_bottoms.iter().cloned().fold(8.0f32 + pin_header, f32::max);

    let oth_header = if sectioned && oth_n > 0 { 40.0 } else { 0.0 };
    // shortest-column packing for the others block
    let oth_cols = if oth_n == 0 { Vec::new() } else { shortest_column_assign(others_heights, oth_ncol) };
    let others_base = if pin_n > 0 { pin_block_h + 8.0 } else { 8.0 } + oth_header;
    let mut col_tops = vec![others_base; oth_ncol.max(1)];
    for i in 0..oth_n {
        let c = oth_cols[i];
        let fi = pin_n + i;
        lefts[fi] = oth_x_of(c);
        tops[fi] = col_tops[c];
        col_of[fi] = c;
        col_tops[c] += others_heights[i] + gap;
    }
    let oth_block_h = col_tops.iter().cloned().fold(others_base as f32, f32::max);
    let total = if oth_n > 0 { oth_block_h } else { pin_block_h } + if pin_n > 0 { 8.0 } else { 0.0 };
    (
        lefts,
        tops,
        col_of,
        total + 8.0,
        gcols,
        pin_block_h,
        pin_ncol,
        oth_ncol,
        pin_w,
        oth_w,
    )
}

// Compute the insertion slot for an armed drag from (rel_x, rel_y) in canvas
// coordinates, and push the highlight geometry into the UI. The target is a
// flat display index (pinned first, then others), matching move_note_to_index.
fn board_drag_target(state: &Rc<RefCell<AppState>>, ui: &MainWindow, rel_x: f32, rel_y: f32) {
    let layout = state.borrow().board_layout.borrow().clone();
    let n = layout.lefts.len();
    let debug = std::env::var_os("YELLOD_NOTES_DEBUG").is_some();
    if debug {
        eprintln!(
            "[board] drag rel=({:.1},{:.1}) n={} pin_ct={} cols={} item_w={:.1} pin_block_h={:.1} gap={:.1}",
            rel_x, rel_y, n, layout.pin_count, layout.cols, layout.item_w, layout.pin_block_h, layout.gap
        );
    }
    if n == 0 {
        ui.set_drag_target(-1);
        return;
    }
    let gap = layout.gap;
    let in_pinned = layout.pin_count > 0 && rel_y < layout.pin_block_h;
    // Per-section geometry (web layoutMasonry() packs each grid on its own cols).
    let (colw, ncol) = if in_pinned {
        (layout.pin_item_w + gap, layout.pin_cols.max(1))
    } else {
        (layout.oth_item_w + gap, layout.oth_cols.max(1))
    };
    let col = (((rel_x - 10.0) / colw).floor() as i32).clamp(0, ncol.saturating_sub(1) as i32) as usize;
    let offset = if in_pinned { 0 } else { layout.pin_count };
    let end = if in_pinned { layout.pin_count } else { n };
    let col_indices: Vec<usize> = (offset..end).filter(|&i| layout.col_of[i] == col).collect();
    let col_start = col_indices.first().copied().unwrap_or(end);
    let mut count = 0usize;
    for &i in &col_indices {
        let center = layout.tops[i] + layout.heights[i] * 0.5;
        if center <= rel_y {
            count += 1;
        } else {
            break;
        }
    }
    let target = (col_start + count).min(end);
    let hl_idx = target.min(n - 1);
    if debug {
        eprintln!("[board]   col={} col_start={} count={} target={}", col, col_start, count, target);
    }
    ui.set_drag_target(target as i32);
    let hl_y = if target < n {
        layout.tops[target]
    } else {
        layout.tops[hl_idx] + layout.heights[hl_idx] + gap
    };
    ui.set_drag_target_x(layout.lefts[hl_idx]);
    ui.set_drag_target_y(hl_y);
    ui.set_drag_target_h(layout.heights[hl_idx]);
}

fn estimate_card_height_px_d(title: &str, preview: &str, clamp_lines: i32, card_w: f32, density: &str, compact: bool) -> f32 {
    let title_cpl = ((card_w - 36.0) / 8.6).floor().max(16.0);
    let title_chars = title.chars().count();
    let title_lines = if title_chars == 0 {
        0
    } else {
        ((title_chars as f32) / title_cpl).ceil() as usize
    }
    .clamp(0, 3);
    // Count explicit lines plus soft-wrapped continuation lines from the real card width.
    let cpl = ((card_w - 36.0) / 7.0).floor().max(18.0);
    let mut body_lines: usize = 0;
    for line in preview.lines() {
        let chars = line.chars().count().max(1);
        body_lines += (chars as f32 / cpl).ceil() as usize;
    }
    let mut body_lines = body_lines.max(1);
    if clamp_lines > 0 {
        body_lines = body_lines.clamp(2, clamp_lines as usize);
    }
    // clamp_lines == 0 is "fit content" (web default): height grows with the
    // body, capped only by the absolute card ceiling below.
    if body_lines < 2 {
        body_lines = 2;
    }
    // Web content height: pad 24 + title margin 4 + body margin 10 + actions 32 = 70
    // plus title lines (23.1) and body lines (23; Slint line pitch at 12px/1.5
    // measures 21.6, +margin so the stretched Text never clips).
    // Verified: Meeting 162, Sprint 234.
    // Density scales: compact/roomy/phone use the web tokens (pad, titles,
    // body, actions all shrink/grow together).
    let (base, pitch) = if compact {
        (52.0f32, 17.0f32)
    } else {
        match density {
            "compact" => (58.0, 19.0),
            "roomy" => (86.0, 26.5),
            _ => (70.0, 23.0),
        }
    };
    (base + title_lines as f32 * pitch + body_lines as f32 * pitch).clamp(120.0, 1000.0)
}

// Web cards show no image strip; image height no longer budgeted.
/// Inner text width of the editor pane (CSS px): window minus drawer,
/// list pane, body padding (52) and the scrollbar reserve (10) - or the
/// 560px modal card.  Shared by the tag-wrap budget and the body-height
/// estimator so both measure the same column the text actually wraps in.
fn editor_text_width(ui: &MainWindow) -> f32 {
    let win_w = ui.window().size().width as f32 / ui.window().scale_factor().max(0.1);
    if ui.get_modal_showing() {
        498.0
    } else if ui.get_compact() {
        win_w - 62.0
    } else {
        let drawer = if ui.get_sidebar_open() { 264.0 } else { 0.0 };
        (win_w - drawer - 400.0 - 62.0).max(200.0)
    }
}

fn editor_body_height_px(body: &str, width_px: f32, webexact: bool) -> f32 {
    // The web's textarea is a min-height:280px box that scrolls INTERNALLY
    // (notes.html:97); Slint's TextInput does not scroll internally under
    // the software renderer, so a fixed box clips every line past it
    // (probe r866: a 200-line note showed ~13 lines, wheel did nothing).
    // Grow the box to the full estimated text height and let the editor
    // Flickable scroll instead - same visible result.  The estimate runs
    // one line + slack tall so estimation error cannot clip the last line.
    if !webexact && is_strict_checklist(body) {
        let items = parse_checklist_items(body).len().max(1);
        return (items as f32 * 44.0 + 46.0).max(140.0);
    }
    let cpl = (width_px / 7.3).floor().max(24.0);
    let mut lines = 0usize;
    for line in body.lines() {
        lines += ((line.chars().count().max(1) as f32) / cpl).ceil() as usize;
    }
    let lines = lines.max(1);
    // Pitch: webexact 14.5px x 1.362 (Noto natural) x 1.18 = 23.3;
    // native layouts use line-height-factor 1.4 -> 27.6 (editor.slint).
    let pitch = if webexact { 23.2 } else { 27.6 };
    let min_h = if webexact { 280.0 } else { 90.0 };
    // Slack scales with line count: the 7.3px/char estimate drifts on
    // wide-glyph runs, and a shortfall clips the tail unreachable.
    let slack = ((lines / 12).max(1)) as f32;
    (12.0 + (lines as f32 + slack) * pitch).max(min_h)
}

fn styled_markdown(text: &str) -> slint::StyledText {
    slint::StyledText::from_markdown(text).unwrap_or_else(|_| slint::StyledText::from_plain_text(text))
}

/// Web card previews are RAW body text, but URLs still render as links
/// (deployed webapp linkifies them). Raw `Text` cannot span-color, so the
/// preview is rebuilt as markdown: every markdown special is escaped and
/// each http(s) URL becomes a link. Returns None when there is no URL.
fn linkified_preview(preview: &str) -> Option<slint::StyledText> {
    if !(preview.contains("http://") || preview.contains("https://")) {
        return None;
    }
    const SPECIALS: &[char] = &['\\', '`', '*', '_', '{', '}', '[', ']', '(', ')', '#', '+', '-', '.', '!', '|', '<', '>'];
    let chars: Vec<char> = preview.chars().collect();
    let mut out = String::with_capacity(preview.len() + 32);
    let mut i = 0usize;
    let mut linked = false;
    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();
        let scheme = if rest.starts_with("https://") {
            Some("https://")
        } else if rest.starts_with("http://") {
            Some("http://")
        } else {
            None
        };
        if let Some(scheme) = scheme {
            let mut j = i + scheme.chars().count();
            while j < chars.len() && !chars[j].is_whitespace() && chars[j] != '<' && chars[j] != '>' && chars[j] != '"' {
                j += 1;
            }
            let mut url: String = chars[i..j].iter().collect();
            while url.ends_with(['.', ',', ';', ':', '!', '?', ')', ']', '}']) {
                url.pop();
            }
            if url.len() > scheme.len() {
                out.push('[');
                out.push_str(&url);
                out.push_str("](");
                out.push_str(&url);
                out.push(')');
                i += url.chars().count();
                linked = true;
                continue;
            }
        }
        let c = chars[i];
        if SPECIALS.contains(&c) {
            out.push('\\');
        }
        out.push(c);
        i += 1;
    }
    if linked {
        Some(styled_markdown(&out))
    } else {
        None
    }
}

/// Case-insensitive byte ranges of `query` inside `text` (char-safe).
fn query_ranges(text: &str, query: &str) -> Vec<(usize, usize)> {
    let q: Vec<char> = query.chars().flat_map(|c| c.to_lowercase()).collect();
    if q.is_empty() {
        return Vec::new();
    }
    let t: Vec<(usize, char)> = text
        .char_indices()
        .flat_map(|(i, c)| c.to_lowercase().map(move |l| (i, l)))
        .collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + q.len() <= t.len() {
        if t[i..i + q.len()].iter().map(|&(_, c)| c).eq(q.iter().copied()) {
            let start = t[i].0;
            let end = if i + q.len() < t.len() { t[i + q.len()].0 } else { text.len() };
            out.push((start, end));
            i += q.len();
        } else {
            i += 1;
        }
    }
    out
}

fn search_marks(text: &str, query: &str) -> Vec<SearchMarkData> {
    query_ranges(text, query)
        .into_iter()
        .map(|(start, end)| SearchMarkData { start: start as i32, end: end as i32 })
        .collect()
}

fn parse_checklist_items(body: &str) -> Vec<ChecklistItemData> {
    let mut items = Vec::new();
    for (line_index, line) in body.lines().enumerate() {
        let t = line.trim_start();
        let (checked, rest) = if let Some(rest) = t.strip_prefix("- [ ]").or_else(|| t.strip_prefix("* [ ]")).or_else(|| t.strip_prefix("+ [ ]")) {
            (false, rest)
        } else if let Some(rest) = t.strip_prefix("- [x]").or_else(|| t.strip_prefix("- [X]")).or_else(|| t.strip_prefix("* [x]")).or_else(|| t.strip_prefix("* [X]")).or_else(|| t.strip_prefix("+ [x]")).or_else(|| t.strip_prefix("+ [X]")) {
            (true, rest)
        } else {
            continue;
        };
        items.push(ChecklistItemData {
            line: line_index as i32,
            text: rest.trim_start().to_string().into(),
            checked,
        });
    }
    items
}

fn replace_line(body: &str, line: usize, replacement: String) -> String {
    body.lines()
        .enumerate()
        .map(|(i, l)| if i == line { replacement.as_str() } else { l })
        .collect::<Vec<_>>()
        .join("\n")
}

fn toggle_checklist_body(body: &str, line: usize) -> String {
    let mut out = String::with_capacity(body.len() + 2);
    for (i, l) in body.lines().enumerate() {
        if i > 0 { out.push('\n'); }
        if i != line {
            out.push_str(l);
            continue;
        }
        if l.contains("[ ]") { out.push_str(&l.replacen("[ ]", "[x]", 1)); }
        else if l.contains("[x]") { out.push_str(&l.replacen("[x]", "[ ]", 1)); }
        else if l.contains("[X]") { out.push_str(&l.replacen("[X]", "[ ]", 1)); }
        else { out.push_str(l); }
    }
    if body.ends_with('\n') { out.push('\n'); }
    out
}

fn delete_line_body(body: &str, line: usize) -> String {
    body.lines()
        .enumerate()
        .filter(|(i, _)| *i != line)
        .map(|(_, l)| l)
        .collect::<Vec<_>>()
        .join("\n")
}

fn safe_filename(name: &str, fallback: &str) -> String {
    let cleaned = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') { c } else { '_' })
        .collect::<String>()
        .trim()
        .to_string();
    if cleaned.is_empty() { fallback.to_string() } else { cleaned }
}

fn format_bytes(size: i64) -> String {
    if size < 1024 { format!("{size} B") }
    else if size < 1024 * 1024 { format!("{:.1} KB", size as f64 / 1024.0) }
    else { format!("{:.1} MB", size as f64 / (1024.0 * 1024.0)) }
}

fn decode_image_bytes(bytes: &[u8], max_dim: Option<u32>) -> Option<Image> {
    let decoded = image::load_from_memory(bytes).ok()?;
    let rgba = match max_dim {
        Some(dim) => decoded.resize(dim, dim, image::imageops::FilterType::Triangle).to_rgba8(),
        None => decoded.to_rgba8(),
    };
    let (w, h) = rgba.dimensions();
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    buffer.make_mut_bytes().copy_from_slice(rgba.as_raw());
    Some(Image::from_rgba8(buffer))
}

fn mime_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("ico") => "image/x-icon",
        Some("jpg" | "jpeg") => "image/jpeg",
        _ => "application/octet-stream",
    }
}

fn doodle_png(strokes: &[DoodleInternalStroke]) -> anyhow::Result<Vec<u8>> {
    const W: u32 = 1200;
    const H: u32 = 800;
    let mut img = image::RgbaImage::from_pixel(W, H, image::Rgba([0, 0, 0, 0]));
    for stroke in strokes {
        let rgba = parse_hex_rgba(&stroke.color).unwrap_or([93, 216, 255, 255]);
        let radius = (stroke.size / 2.0).max(2.0) as i32;
        for window in stroke.points.windows(2) {
            let (x0, y0) = window[0];
            let (x1, y1) = window[1];
            let dx = x1 - x0;
            let dy = y1 - y0;
            let steps = (dx.abs().max(dy.abs()) / 2.0).ceil().max(1.0) as i32;
            for step in 0..=steps {
                let t = step as f32 / steps as f32;
                let x = (x0 + dx * t).round() as i32;
                let y = (y0 + dy * t).round() as i32;
                draw_disc(&mut img, x, y, radius, rgba);
            }
        }
    }
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)?;
    Ok(bytes)
}

fn parse_hex_rgba(s: &str) -> Option<[u8; 4]> {
    let h = s.trim_start_matches('#');
    let v = match h.len() {
        6 => u32::from_str_radix(h, 16).ok()? << 8 | 0xff,
        8 => u32::from_str_radix(h, 16).ok()?,
        _ => return None,
    };
    Some([((v >> 24) & 0xff) as u8, ((v >> 16) & 0xff) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8])
}

fn draw_disc(img: &mut image::RgbaImage, cx: i32, cy: i32, radius: i32, color: [u8; 4]) {
    let (w, h) = img.dimensions();
    for y in (cy - radius)..=(cy + radius) {
        for x in (cx - radius)..=(cx + radius) {
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { continue; }
            let dx = x - cx;
            let dy = y - cy;
            if dx * dx + dy * dy <= radius * radius {
                img.put_pixel(x as u32, y as u32, image::Rgba(color));
            }
        }
    }
}

// ---------- drag & drop reorder ----------


// Reorder the visible list to an absolute position. Mirrors the exact flattened
// order refresh_list renders (pinned first, then others), so drag & drop targets
// map 1:1 to what the user sees.
fn move_note_to_index(state: &Rc<RefCell<AppState>>, ui: &MainWindow, id: Uuid, target: usize) {
    let s = state.borrow();
    let unfiltered = if s.prefs.layout == "webexact" { s.search.is_empty() } else { s.search.trim().is_empty() }
        && s.active_folder.is_none()
        && s.active_tag.is_none()
        && (s.view == 0 || s.view == 1);

    let key = s.vault_key.clone();
    let filter = s.list_filter();
    let summaries = notes_store::list_notes_with_key(&s.db, &filter, key.as_ref()).unwrap_or_default();
    let prefs = s.prefs.clone();

    let mut pinned_e: Vec<usize> = Vec::new();
    let mut others_e: Vec<usize> = Vec::new();
    if s.view == 1 {
        others_e = summaries.iter().enumerate().filter(|(_, n)| n.pinned).map(|(i, _)| i).collect();
    } else if unfiltered && s.view == 0 {
        for (i, n) in summaries.iter().enumerate() {
            if n.pinned && prefs.pinned_first {
                pinned_e.push(i);
            } else {
                others_e.push(i);
            }
        }
    } else {
        others_e = (0..summaries.len()).collect();
    }
    let mut order = pinned_e;
    order.extend(others_e);

    let Some(pos) = order.iter().position(|&i| summaries[i].id == id) else { return };
    let target = target.min(order.len().saturating_sub(1));
    if std::env::var_os("YELLOD_NOTES_DEBUG").is_some() {
        eprintln!("[board] move_note_to_index id={} pos={} target={} sort_is_manual={}", id, pos, target, matches!(prefs.sort, NotesSort::Manual));
    }
    if pos == target {
        return;
    }
    let item = order.remove(pos);
    order.insert(target, item);
    let ids: Vec<Uuid> = order.into_iter().map(|i| summaries[i].id).collect();

    // Switch to manual ordering so the arrangement sticks
    let need_manual = !matches!(prefs.sort, NotesSort::Manual);
    let order_write = notes_store::set_note_order(&s.db, &ids);
    drop(s);
    if need_manual {
        let mut sm = state.borrow_mut();
        if !matches!(sm.prefs.sort, NotesSort::Manual) {
            sm.prefs.sort = NotesSort::Manual;
            ui.set_sort_setting(3);
            save_config(&sm);
        }
    }
    let _ = order_write;
    refresh_list(state, ui);
    refresh_graph(state, ui);
}

/// Web parseChecklistBody: a note is a checklist only when every non-empty
/// line is a task line. Returns items capped so the card stays within the
/// 1000px height ceiling (same budget estimate_card_height_px clamps to).
fn checklist_preview_items(preview: &str, title: &str, card_w: f32) -> Vec<ChecklistItemData> {
    let items = parse_checklist_items(preview);
    let non_empty = preview.lines().filter(|l| !l.trim().is_empty()).count();
    if items.is_empty() || items.len() != non_empty {
        return Vec::new();
    }
    let cpl = ((card_w - 36.0) / 7.0).floor().max(18.0);
    let title_lines = if title.is_empty() { 0.0 } else { ((title.chars().count() as f32) / ((card_w - 36.0) / 8.6).floor().max(16.0)).ceil().min(2.0) };
    let mut budget = 1000.0 - 70.0 - title_lines * 23.0;
    let mut out = Vec::new();
    for item in items {
        let lines = ((item.text.chars().count().max(1) as f32) / cpl).ceil().max(1.0);
        let cost = lines * 18.0 + 5.0;
        if budget - cost < 0.0 && !out.is_empty() { break; }
        budget -= cost;
        out.push(item);
    }
    out
}

fn card_thumbnails(db: &rusqlite::Connection, note_id: Uuid, key: Option<&ycore::crypto::VaultKey>) -> Vec<NoteImageData> {
    let mut metas = notes_store::list_images(db, note_id, key).unwrap_or_default();
    metas.sort_by_key(|m| m.created_at);
    metas.iter().take(2).map(|meta| NoteImageData {
        id: meta.id.to_string().into(),
        name: meta.name.clone().into(),
        size_label: format_bytes(meta.size).into(),
        thumbnail: notes_store::get_image(db, meta.id, key).ok().flatten()
            .and_then(|img| decode_image_bytes(&img.bytes, Some(480))).unwrap_or_default(),
    }).collect()
}

/// Web plainLinesToItems + serialize: turning checklist mode ON rewrites
/// every non-empty line as a task (bullets stripped, [x]/[ ] state kept);
/// turning it OFF writes the item texts back as plain lines.
fn to_task_lines(body: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in body.lines() {
        let t = line.trim();
        if t.is_empty() { continue; }
        let mut checked: Option<bool> = None;
        let mut rest = t;
        for (pat, val) in [("- [x]", true), ("- [X]", true), ("* [x]", true), ("* [X]", true), ("+ [x]", true), ("+ [X]", true),
                           ("- [ ]", false), ("* [ ]", false), ("+ [ ]", false)] {
            if let Some(r) = t.strip_prefix(pat) { checked = Some(val); rest = r; break; }
        }
        let text = match checked {
            Some(_) => rest.trim().to_string(),
            None => {
                let stripped = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")).or_else(|| t.strip_prefix("\u{2022} ")).unwrap_or(t);
                stripped.trim().to_string()
            }
        };
        if !text.is_empty() {
            out.push(format!("- [{}] {}", if checked.unwrap_or(false) { "x" } else { " " }, text));
        }
    }
    out.join("\n")
}

fn from_task_lines(body: &str) -> String {
    let items = parse_checklist_items(body);
    if items.is_empty() { return body.to_string(); }
    items.iter().map(|i| i.text.to_string()).collect::<Vec<_>>().join("\n")
}

/// Web parseChecklistBody strictness: every non-empty line is a task.
fn is_strict_checklist(body: &str) -> bool {
    let items = parse_checklist_items(body);
    let non_empty = body.lines().filter(|l| !l.trim().is_empty()).count();
    !items.is_empty() && items.len() == non_empty
}

fn note_to_data(s: &NoteSummary, prefs: &Prefs, card_w: f32, images: Vec<NoteImageData>, query: &str) -> NoteData {
    let title = s.title.as_str();
    let preview = s.preview.as_str();
    let checklist_items = checklist_preview_items(preview, title, card_w);
    let is_checklist = !checklist_items.is_empty();
    let checklist_extra = if is_checklist { (checklist_items.len().saturating_sub(1) as f32) * 5.0 } else { 0.0 };
    // Web wraps each match in a <mark>. Transparent TextInput selection
    // layers in the UI paint those boxes at Slint's exact wrapped positions;
    // the byte ranges are UTF-8 offsets as set-selection-offsets expects.
    let marks = if is_checklist { Vec::new() } else { search_marks(preview, query) };
    let preview_highlighted = !marks.is_empty();
    let title_marks = if title.is_empty() { Vec::new() } else { search_marks(title, query) };
    let title_highlighted = !title_marks.is_empty();
    NoteData {
        images: ModelRc::new(VecModel::from(images)),
        checklist_items: ModelRc::new(VecModel::from(checklist_items)),
        is_checklist,
        id: s.id.to_string().into(),
        title: title.into(),
        title_highlighted,
        title_styled: styled_markdown(""),
        title_marks: ModelRc::new(VecModel::from(title_marks)),
        // Web parity: card previews are the raw body text (markdown shown
        // literally, e.g. "# Welcome", "**Ctrl+N**"; app.js keeps newlines).
        preview: preview.into(),
        preview_web: ycore::strip_md_web(preview).into(),
        preview_linked: linkified_preview(preview).unwrap_or_else(|| styled_markdown("")),
        preview_has_link: preview.contains("http://") || preview.contains("https://"),
        date_label: rel_time(s.updated_at).into(),
        pinned: s.pinned,
        favorite: s.favorite,
        word_count: 0,
        color_index: color_index(&s.color),
        color_custom: card_custom_color(&s.color).0,
        color_value: card_custom_color(&s.color).1,
        image_count: s.image_count as i32,
        card_height: estimate_card_height_px_d(title, preview, prefs.clamp, card_w, &prefs.density, false) + checklist_extra,
        render_md: prefs.md_cards,
        preview_styled: styled_markdown(preview),
        preview_highlighted,
        preview_marks: ModelRc::new(VecModel::from(marks)),
    }
}

fn shared(s: String) -> SharedString {
    s.into()
}

#[derive(Clone)]
struct LoadedConfig {
    value: serde_json::Value,
    dark: bool,
    seeded: bool,
    vault: VaultConfig,
    prefs: Prefs,
}

fn load_config(path: &PathBuf) -> LoadedConfig {
    let value = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::json!({"dark": true, "seeded": false}));
    let dark = value.get("dark").and_then(|v| v.as_bool()).unwrap_or(true);
    let seeded = value.get("seeded").and_then(|v| v.as_bool()).unwrap_or(false);
    let vault = value.get("vault")
        .cloned()
        .and_then(|v| serde_json::from_value::<VaultConfig>(v).ok())
        .unwrap_or_default();
    let prefs = value.get("prefs")
        .cloned()
        .and_then(|v| serde_json::from_value::<Prefs>(v).ok())
        .unwrap_or_default();
    LoadedConfig { value, dark, seeded, vault, prefs }
}

fn save_config(state: &AppState) {
    let cfg = serde_json::json!({
        "dark": state.dark,
        "seeded": state.seeded,
        "vault": state.vault_cfg,
        "prefs": state.prefs,
    });
    let _ = std::fs::write(&state.config_path, serde_json::to_string_pretty(&cfg).unwrap_or_default());
}

fn get_from_state(s: &AppState, id: Uuid) -> Option<ycore::model::Note> {
    notes_store::get_note_with_key(&s.db, id, s.vault_key.as_ref()).ok().flatten()
}

fn update_from_state(s: &AppState, note: &ycore::model::Note) -> rusqlite::Result<()> {
    let old = get_from_state(s, note.id);
    let mut note = note.clone();
    // Webexact: the web's handlers mutate their cached note's own field and
    // the grid order does not change while you work (notes.html:431-437,
    // :492-497) - its sort key is the cached updated_at.  Bumping updated_at
    // on every keystroke-debounce/metadata write made the edited note leap
    // to the top of its group ~350ms after typing stopped.  Preserve it.
    let webexact = s.prefs.layout == "webexact";
    if webexact {
        if let Some(o) = &old {
            note.updated_at = o.updated_at;
        }
    }
    note.encrypted = s.vault_cfg.enabled;
    if webexact {
        notes_store::update_note_with_key_keep_ts(&s.db, &note, s.vault_key.as_ref())?;
    } else {
        notes_store::update_note_with_key(&s.db, &note, s.vault_key.as_ref())?;
    }
    if old.as_ref().map(|o| (o.title.as_str(), o.body.as_str()) != (note.title.as_str(), note.body.as_str())).unwrap_or(false) {
        let _ = notes_store::log_activity(&s.db, note.id, "Edited");
    }
    Ok(())
}

fn record_activity(s: &AppState, id: Uuid, kind: &str) {
    let _ = notes_store::log_activity(&s.db, id, kind);
}

fn activity_strings(s: &AppState, id: Uuid) -> Vec<String> {
    notes_store::list_activity(&s.db, id, 8)
        .unwrap_or_default()
        .into_iter()
        .map(|row| format!("{} — {}", row.kind, row.created_at.with_timezone(&Local).format("%b %d, %Y, %I:%M %p")))
        .collect()
}

fn graph_dimensions(ui: &MainWindow) -> (f32, f32) {
    // The GraphView fills the content region (window minus the drawer) and the app
    // column clips it to (window - topbar 64 - statusbar 26), so the node layout
    // space is exactly the visible canvas.
    let physical = ui.window().size();
    let scale = ui.window().scale_factor().max(0.5);
    let w = physical.width as f32 / scale;
    let h = physical.height as f32 / scale;
    let sidebar = if ui.get_compact() {
        0.0
    } else if ui.get_sidebar_open() || ui.get_rail_hover() {
        ui.get_drawer_width()
    } else {
        rail_width()
    };
    ((w - sidebar).max(320.0), (h - 64.0 - 26.0).max(240.0))
}

fn rail_width() -> f32 { 64.0 }

fn hash_uuid(id: Uuid) -> u64 {
    let bytes = id.as_bytes();
    u64::from_be_bytes(bytes[..8].try_into().unwrap_or([0; 8]))
}

fn random_graph_position(seed: Option<u64>) -> GraphPosition {
    use rand::{Rng, SeedableRng};
    let mut rng = match seed {
        Some(seed) => rand::rngs::StdRng::seed_from_u64(seed.max(1)),
        None => rand::rngs::StdRng::from_entropy(),
    };
    loop {
        let x: f32 = rng.gen_range(-1.0..=1.0);
        let y: f32 = rng.gen_range(-1.0..=1.0);
        let z: f32 = rng.gen_range(-1.0..=1.0);
        let len = (x * x + y * y + z * z).sqrt();
        if len > 0.25 && len <= 1.0 {
            return GraphPosition { x: x / len * 0.92, y: y / len * 0.92, z: z / len * 0.92 };
        }
    }
}

fn graph_project(p: &GraphPosition, yaw: f32, pitch: f32, zoom: f32, width: f32, height: f32) -> (f32, f32, f32) {
    let sy = yaw.sin();
    let cy = yaw.cos();
    let sp = pitch.sin();
    let cp = pitch.cos();
    let x1 = p.x * cy - p.z * sy;
    let z1 = p.x * sy + p.z * cy;
    let y2 = p.y * cp - z1 * sp;
    let z2 = p.y * sp + z1 * cp;
    let perspective = 3.6 / (3.6 + z2);
    let radius = width.min(height) * 0.34 * zoom;
    ((width / 2.0) + x1 * radius * perspective, (height / 2.0) + y2 * radius * perspective, perspective)
}

fn all_graph_notes(state: &AppState) -> Vec<ycore::model::Note> {
    let mut out = Vec::new();
    for id in list_all_ids(state) {
        let Some(note) = get_from_state(state, id) else { continue };
        if note.trashed || note.archived { continue; }
        out.push(note);
    }
    out.sort_by_key(|n| std::cmp::Reverse(n.updated_at));
    out
}

fn refresh_graph(state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    let notes = {
        let s = state.borrow();
        all_graph_notes(&s)
    };
    let (width, height) = graph_dimensions(ui);
    let (yaw, pitch, zoom, selected) = {
        let s = state.borrow();
        (s.graph_yaw, s.graph_pitch, s.graph_zoom, s.graph_selected)
    };

    {
        let mut s = state.borrow_mut();
        let keep: std::collections::HashSet<Uuid> = notes.iter().map(|n| n.id).collect();
        s.graph_positions.retain(|id, _| keep.contains(id));
        for note in &notes {
            s.graph_positions.entry(note.id).or_insert_with(|| random_graph_position(Some(hash_uuid(note.id))));
        }
    }

    let mut by_title: std::collections::HashMap<String, Uuid> = std::collections::HashMap::new();
    let mut degree: std::collections::HashMap<Uuid, i32> = std::collections::HashMap::new();
    let mut edges: Vec<(Uuid, Uuid)> = Vec::new();
    for note in &notes {
        let title = note.title.trim().to_lowercase();
        if !title.is_empty() { by_title.insert(title, note.id); }
    }
    for note in &notes {
        for link in parse_wiki_links(&note.body) {
            let Some(target) = by_title.get(&link.to_lowercase()).copied() else { continue };
            if target == note.id { continue; }
            let mut pair = (note.id, target);
            if pair.0.as_bytes() > pair.1.as_bytes() { pair = (target, note.id); }
            if !edges.contains(&pair) { edges.push(pair); }
            *degree.entry(note.id).or_default() += 1;
            *degree.entry(target).or_default() += 1;
        }
    }

    let s = state.borrow();
    let mut screen: Vec<(Uuid, f32, f32, f32, f32)> = Vec::with_capacity(notes.len());
    for note in &notes {
        let Some(pos) = s.graph_positions.get(&note.id) else { continue };
        let (x, y, perspective) = graph_project(pos, yaw, pitch, zoom, width, height);
        let deg = *degree.get(&note.id).unwrap_or(&0);
        let radius = (9.0 + deg as f32 * 2.4).clamp(10.0, 19.0) * perspective.clamp(0.72, 1.25);
        screen.push((note.id, x, y, radius, perspective));
    }
    // Paint far nodes first so near nodes sit on top (3D depth)
    screen.sort_by(|a, b| a.4.partial_cmp(&b.4).unwrap_or(std::cmp::Ordering::Equal));
    if let Some(active) = selected {
        if let Some(idx) = screen.iter().position(|p| p.0 == active) {
            let item = screen.remove(idx);
            screen.push(item);
        }
    }
    let mut ui_nodes: Vec<GraphNodeData> = Vec::with_capacity(screen.len());
    for (id, x, y, radius, perspective) in &screen {
        let Some(note) = notes.iter().find(|n| &n.id == id) else { continue };
        let deg = *degree.get(id).unwrap_or(&0);
        let depth = ((perspective - 0.72) / (1.40 - 0.72)).clamp(0.0, 1.0);
        ui_nodes.push(GraphNodeData {
            id: note.id.to_string().into(),
            title: note.title.clone().into(),
            x: *x,
            y: *y,
            radius: *radius,
            linked: deg,
            active: selected == Some(note.id),
            depth,
        });
    }
    let node_by_id: std::collections::HashMap<Uuid, &(Uuid, f32, f32, f32, f32)> = screen.iter().map(|p| (p.0, p)).collect();
    let mut link_data: Vec<(f32, GraphLinkData)> = Vec::with_capacity(edges.len());
    for (a, b) in edges {
        let Some(a) = node_by_id.get(&a).copied() else { continue };
        let Some(b) = node_by_id.get(&b).copied() else { continue };
        let active = selected == Some(a.0) || selected == Some(b.0);
        let depth = ((((a.4 - 0.72) / 0.68) + ((b.4 - 0.72) / 0.68)) * 0.5).clamp(0.0, 1.0);
        link_data.push((depth, GraphLinkData {
            id: format!("{}:{}", a.0, b.0).into(),
            commands: format!("M {:.1} {:.1} L {:.1} {:.1}", a.1, a.2, b.1, b.2).into(),
            active,
            depth,
        }));
    }
    link_data.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let ui_links: Vec<GraphLinkData> = link_data.into_iter().map(|(_, l)| l).collect();
    let screen_simple: Vec<(Uuid, f32, f32, f32)> = screen.iter().map(|(id, x, y, r, _)| (*id, *x, *y, *r)).collect();
    drop(s);
    state.borrow_mut().graph_screen_positions = screen_simple;
    ui.set_graph_nodes(ModelRc::new(VecModel::from(ui_nodes)));
    ui.set_graph_links(ModelRc::new(VecModel::from(ui_links)));
    update_graph_panel(state, ui, selected);
}

fn update_graph_panel(state: &Rc<RefCell<AppState>>, ui: &MainWindow, selected: Option<Uuid>) {
    let Some(id) = selected else {
        ui.set_graph_has_selection(false);
        ui.set_graph_selected_id(SharedString::new());
        return;
    };
    let s = state.borrow();
    let Some(note) = get_from_state(&s, id) else {
        drop(s);
        state.borrow_mut().graph_selected = None;
        ui.set_graph_has_selection(false);
        ui.set_graph_selected_id(SharedString::new());
        return;
    };
    ui.set_graph_has_selection(true);
    ui.set_graph_selected_id(id.to_string().into());
    ui.set_graph_selected_title(note.title.clone().into());
    ui.set_graph_selected_meta(shared(format!("Created {} · Edited {}", note.created_at.with_timezone(&Local).format("%b %d, %Y"), note.updated_at.with_timezone(&Local).format("%b %d, %Y %I:%M %p"))));
    ui.set_graph_selected_markdown(styled_markdown(&note.body));
    let links: Vec<SharedString> = parse_wiki_links(&note.body).into_iter().map(shared).collect();
    ui.set_graph_selected_links(ModelRc::new(VecModel::from(links)));
}

fn graph_hit(state: &Rc<RefCell<AppState>>, x: f32, y: f32) -> Option<Uuid> {
    state.borrow()
        .graph_screen_positions
        .iter()
        .find(|(_, nx, ny, radius)| (x - *nx).hypot(y - *ny) <= radius + 5.0)
        .map(|p| p.0)
}

fn append_wiki_link(body: &str, title: &str) -> String {
    let link = format!("[[{title}]]");
    if body.to_lowercase().contains(&link.to_lowercase()) {
        body.to_string()
    } else if body.trim().is_empty() {
        link
    } else {
        format!("{body}\n\n{link}")
    }
}

fn remove_wiki_links(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(start) = rest.find("[[") {
        out.push_str(&rest[..start]);
        rest = &rest[start + 2..];
        let Some(end) = rest.find("]]") else {
            out.push_str("[[");
            break;
        };
        rest = &rest[end + 2..];
    }
    out.push_str(rest);
    out.trim_end().to_string()
}

fn lowercase_with_map(body: &str) -> (String, Vec<usize>) {
    let mut lowered = String::with_capacity(body.len());
    let mut map = Vec::with_capacity(body.len() + 1);
    for (original_offset, ch) in body.char_indices() {
        for lower_ch in ch.to_lowercase() {
            let start = lowered.len();
            let mut buf = [0; 4];
            lowered.push_str(lower_ch.encode_utf8(&mut buf));
            map.extend(std::iter::repeat_n(original_offset, lowered.len() - start));
        }
    }
    map.push(body.len());
    (lowered, map)
}

fn find_matches(body: &str, query: &str) -> Vec<usize> {
    if query.trim().is_empty() { return Vec::new(); }
    let (hay, map) = lowercase_with_map(body);
    let needle = query.to_lowercase();
    hay.match_indices(&needle)
        .map(|(lower_idx, _)| map.get(lower_idx).copied().unwrap_or(lower_idx))
        .collect()
}

fn set_find_selection(ui: &MainWindow, offset: usize, length: usize) {
    ui.set_find_selection_offset(offset as i32);
    ui.set_find_selection_length(length as i32);
    ui.set_find_selection_token(ui.get_find_selection_token() + 1);
}

/// Checklist find (web findInNote checklist branch): matches across task
/// texts as (row index, byte offset) pairs.
fn find_checklist_matches(ui: &MainWindow, query: &str) -> Vec<(i32, usize)> {
    let items = ui.get_checklist_items();
    let mut out = Vec::new();
    for (i, it) in items.iter().enumerate() {
        for start in find_matches(&it.text, query) {
            out.push((i as i32, start));
        }
    }
    out
}

fn refresh_vault(state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    let selected_id = {
        let s = state.borrow();
        let key = s.vault_key.clone();
        // Web vaultPool: every non-trashed, non-archived note, A–Z by title,
        // independent of the board view/sort/search.
        let pool_filter = notes_store::ListFilter {
            folder_id: None,
            tag: None,
            archived: false,
            trashed: false,
            archived_any: false,
            trashed_any: false,
            favorites_only: false,
            query: None,
            plain_substring: false,
            sort: s.prefs.sort,
            limit: 600,
        };
        let mut list = notes_store::list_notes_with_key(&s.db, &pool_filter, key.as_ref()).unwrap_or_default();
        list.sort_by_key(|a| a.title.to_lowercase());
        let prefs = s.prefs.clone();
        let vault_filter = ui.get_vault_filter().to_string().trim().to_lowercase();
        let data: Vec<NoteData> = list
            .iter()
            .filter(|n| vault_filter.is_empty() || n.title.to_lowercase().contains(&vault_filter) || n.preview.to_lowercase().contains(&vault_filter))
            .map(|n| note_to_data(n, &prefs, 400.0, Vec::new(), ""))
            .collect();
        ui.set_vault_notes(ModelRc::new(VecModel::from(data)));
        Uuid::parse_str(&ui.get_vault_selected_id()).ok()
    };

    // Web starts with no selection ("Select a note…"); never auto-select.
    if selected_id.is_none() {
        ui.set_vault_has_note(false);
        ui.set_vault_selected_id(SharedString::new());
    }
}

fn apply_vault_selection(state: &Rc<RefCell<AppState>>, ui: &MainWindow, id: Uuid) {
    flush_note(state, ui);
    let note = {
        let s = state.borrow();
        get_from_state(&s, id)
    };
    let Some(note) = note else { return };
    {
        let mut s = state.borrow_mut();
        s.current_id = Some(id);
        s.graph_selected = Some(id);
    }
    ui.set_vault_selected_id(id.to_string().into());
    ui.set_vault_has_note(true);
    ui.set_vault_title(note.title.clone().into());
    ui.set_vault_meta(shared(format!(
        "{} · {} characters · {}",
        note.updated_at.with_timezone(&Local).format("%b %d, %Y · %I:%M %p"),
        note.body.chars().count(),
        if note.archived { "Archived" } else { "Notes" }
    )));
    ui.set_vault_source(note.body.clone().into());
    ui.set_vault_markdown(styled_markdown(&note.body));
    ui.set_vault_pinned(note.pinned);
    let links: Vec<SharedString> = parse_wiki_links(&note.body).into_iter().map(shared).collect();
    ui.set_vault_links_out(ModelRc::new(VecModel::from(links)));
    let mut backlinks: Vec<SharedString> = Vec::new();
    let title_lc = note.title.trim().to_lowercase();
    {
        let s = state.borrow();
        for other_id in list_all_ids(&s) {
            if other_id == id { continue; }
            let Some(other) = get_from_state(&s, other_id) else { continue };
            if parse_wiki_links(&other.body).iter().any(|l| l.trim().eq_ignore_ascii_case(&title_lc)) {
                backlinks.push(other.title.clone().into());
            }
        }
    }
    ui.set_vault_backlinks(ModelRc::new(VecModel::from(backlinks)));
    load_note_images(state, ui, id);
}

fn create_from_state(s: &AppState, note: &ycore::model::Note) -> rusqlite::Result<()> {
    let mut note = note.clone();
    note.encrypted = s.vault_cfg.enabled;
    notes_store::create_note_with_key(&s.db, &note, s.vault_key.as_ref())?;
    record_activity(s, note.id, "Created");
    Ok(())
}

fn list_all_ids(s: &AppState) -> Vec<Uuid> {
    s.db.prepare("SELECT id FROM notes").and_then(|mut stmt| {
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).filter_map(|v| Uuid::parse_str(&v).ok()).collect())
    }).unwrap_or_default()
}

fn reencrypt_all(state: &AppState, old_key: Option<&VaultKey>, new_key: &VaultKey) -> anyhow::Result<()> {
    for id in list_all_ids(state) {
        let note = notes_store::get_note_with_key(&state.db, id, old_key)
            .map_err(|e| anyhow::anyhow!("load note {id}: {e}"))?
            .ok_or_else(|| anyhow::anyhow!("note {id} is not readable with the current vault key"))?;
        let mut note = note;
        note.encrypted = true;
        notes_store::update_note_with_key(&state.db, &note, Some(new_key))
            .map_err(|e| anyhow::anyhow!("re-encrypt note {id}: {e}"))?;
        for meta in notes_store::list_images(&state.db, id, old_key).unwrap_or_default() {
            if let Some(image) = notes_store::get_image(&state.db, meta.id, old_key)? {
                notes_store::update_image(&state.db, &image, Some(new_key))
                    .map_err(|e| anyhow::anyhow!("re-encrypt image {}: {e}", image.meta.id))?;
            }
        }
    }
    Ok(())
}

fn enable_vault(state: &mut AppState, password: &str) -> anyhow::Result<()> {
    if password.len() < 8 {
        anyhow::bail!("Password must be at least 8 characters");
    }
    let (key, cfg) = crypto::new_vault(password);
    reencrypt_all(state, None, &key)?;
    state.vault_cfg = cfg;
    state.vault_key = Some(key);
    state.vault_mismatch = false;
    Ok(())
}

fn change_vault_password(state: &mut AppState, current: &str, new_password: &str, require_current: bool) -> anyhow::Result<()> {
    if new_password.len() < 8 {
        anyhow::bail!("New password must be at least 8 characters");
    }
    let old_key = if require_current {
        Some(crypto::unlock(current, &state.vault_cfg)?)
    } else {
        state.vault_key.clone().ok_or_else(|| anyhow::anyhow!("vault is locked"))?;
        None
    };
    let source_key = old_key.as_ref().or(state.vault_key.as_ref()).unwrap();
    let (new_key, new_cfg) = crypto::new_vault(new_password);
    reencrypt_all(state, Some(source_key), &new_key)?;
    state.vault_cfg = new_cfg;
    state.vault_key = Some(new_key);
    state.vault_mismatch = false;
    Ok(())
}

fn export_note_markdown(state: &AppState) -> anyhow::Result<()> {
    let Some(id) = state.current_id else { return Ok(()) };
    export_note_markdown_by_id(state, id)
}

fn export_note_markdown_by_id(state: &AppState, id: Uuid) -> anyhow::Result<()> {
    let Some(note) = get_from_state(state, id) else { anyhow::bail!("note not found") };
    let filename = safe_filename(&note.title, "note") + ".md";
    let Some(path) = rfd::FileDialog::new().add_filter("Markdown", &["md"]).set_file_name(&filename).save_file() else { return Ok(()) };
    std::fs::write(path, format!("# {}\n\n{}\n", note.title, note.body))?;
    Ok(())
}

fn apply_format_tool(body: &str, cursor: usize, tool: &str) -> String {
    let cursor = cursor.min(body.len());
    let line_idx = body[..cursor].matches('\n').count();
    let mut lines: Vec<String> = body.lines().map(|l| l.to_string()).collect();
    if lines.is_empty() {
        lines.push(String::new());
    }
    let idx = line_idx.min(lines.len() - 1);
    let line = lines[idx].clone();
    if tool == "table" || tool == "div" {
        let block = if tool == "table" {
            "\n| Column | Value |\n| :--- | :--- |\n|  |  |\n".to_string()
        } else {
            "\n---\n".to_string()
        };
        lines.insert(idx + 1, block.trim().to_string());
        // table block needs its pipe rows as separate lines for sane rendering
        if tool == "table" {
            lines.remove(idx + 1);
            lines.insert(idx + 1, "|  |  |".to_string());
            lines.insert(idx + 1, "| :--- | :--- |".to_string());
            lines.insert(idx + 1, "| Column | Value |".to_string());
        }
        return lines.join("\n");
    }
    let trimmed = line.trim();
    let strip = |p: &str| -> String { trimmed.strip_prefix(p).map(str::to_string).unwrap_or_else(|| trimmed.to_string()) };
    let has = |p: &str| trimmed.starts_with(p);
    let new_line = match tool {
        "bold" => format!("**{}**", if trimmed.is_empty() { "bold text" } else { trimmed }),
        "italic" => format!("*{}*", if trimmed.is_empty() { "italic text" } else { trimmed }),
        "underline" => format!("<u>{}</u>", if trimmed.is_empty() { "underlined text" } else { trimmed }),
        "strike" => format!("~~{}~~", if trimmed.is_empty() { "struck text" } else { trimmed }),
        "code" => format!("`{}`", if trimmed.is_empty() { "code" } else { trimmed }),
        "link" => format!("[{}](https://)", if trimmed.is_empty() { "label" } else { trimmed }),
        "wiki" => format!("[[{}]]", if trimmed.is_empty() { "note title" } else { trimmed }),
        "h1" => {
            if has("# ") { strip("# ") } else { format!("# {line}") }
        }
        "h2" => {
            if has("## ") { strip("## ") } else { format!("## {line}") }
        }
        "h3" => {
            if has("### ") { strip("### ") } else { format!("### {line}") }
        }
        "quote" => {
            if has("> ") { strip("> ") } else { format!("> {line}") }
        }
        "ul" => {
            if has("- ") { strip("- ") } else { format!("- {line}") }
        }
        "ol" => {
            if has("1. ") { strip("1. ") } else { format!("1. {line}") }
        }
        "task" => {
            let stripped = ["- [ ] ", "- [x] ", "- [X] "]
                .iter()
                .find_map(|p| trimmed.strip_prefix(p).map(|rest| rest.to_string()));
            match stripped {
                Some(rest) => rest,
                None => format!("- [ ] {line}"),
            }
        }
        _ => line,
    };
    lines[idx] = new_line;
    lines.join("\n")
}

fn export_note_text(state: &AppState) -> anyhow::Result<()> {
    let Some(id) = state.current_id else { return Ok(()) };
    let Some(note) = get_from_state(state, id) else { anyhow::bail!("note not found") };
    let filename = safe_filename(&note.title, "note") + ".txt";
    let Some(path) = rfd::FileDialog::new().add_filter("Text", &["txt"]).set_file_name(&filename).save_file() else { return Ok(()) };
    let mut out = String::new();
    if !note.title.trim().is_empty() {
        out.push_str(&note.title);
        out.push_str("\n\n");
    }
    let items = parse_checklist_items(&note.body);
    if items.is_empty() {
        out.push_str(note.body.trim());
        out.push('\n');
    } else {
        for item in &items {
            out.push_str(if item.checked { "☑ " } else { "☐ " });
            out.push_str(&item.text);
            out.push('\n');
        }
        out.push('\n');
    }
    let key = state.vault_key.clone();
    let mut metas = notes_store::list_images(&state.db, id, key.as_ref()).unwrap_or_default();
    metas.sort_by_key(|m| m.created_at);
    if !metas.is_empty() {
        out.push_str("Attachments\n");
        for meta in &metas {
            out.push_str(&format!("- {}\n", meta.name));
        }
    }
    std::fs::write(path, out)?;
    Ok(())
}

fn export_all_markdown(state: &AppState) -> anyhow::Result<()> {
    let ids = list_all_ids(state);
    let mut parts = Vec::new();
    for id in ids {
        let Some(note) = get_from_state(state, id) else { continue };
        if note.trashed { continue; }
        parts.push(format!("# {}\n\n{}\n", if note.title.trim().is_empty() { "Untitled" } else { &note.title }, note.body));
    }
    if parts.is_empty() {
        anyhow::bail!("there are no notes to export");
    }
    let content = format!("<!-- Exported from Notes · {} notes -->\n\n{}", parts.len(), parts.join("\n---\n\n"));
    let Some(path) = rfd::FileDialog::new().add_filter("Markdown", &["md"]).set_file_name("notes-vault.md").save_file() else { return Ok(()) };
    std::fs::write(path, content)?;
    Ok(())
}

fn import_markdown_files(state: &mut AppState) -> anyhow::Result<usize> {
    let Some(paths) = rfd::FileDialog::new()
        .add_filter("Markdown", &["md", "markdown", "txt"])
        .set_title("Import markdown notes")
        .pick_files() else { return Ok(0) };
    let mut imported = 0usize;
    for path in paths {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let mut note_lines = text.lines();
        let raw_first = note_lines.by_ref().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
        let heading = raw_first.strip_prefix('#').map(str::trim).filter(|h| !h.is_empty());
        let fallback = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Imported note").to_string();
        let (title, body) = if let Some(h) = heading {
            let mut body_lines = note_lines.collect::<Vec<_>>();
            while body_lines.first().map(|l| l.trim().is_empty()).unwrap_or(false) { body_lines.remove(0); }
            (h.to_string(), body_lines.join("\n"))
        } else {
            (fallback, text)
        };
        let mut note = ycore::model::Note::new(title, body);
        note.encrypted = state.vault_cfg.enabled;
        notes_store::create_note_with_key(&state.db, &note, state.vault_key.as_ref())?;
        imported += 1;
    }
    Ok(imported)
}

fn recent_note_titles(state: &AppState, prefix: &str) -> Vec<String> {
    let key = state.vault_key.clone();
    let p = prefix.to_lowercase();
    // Web md-suggest searches the whole library (not the board view).
    let filter = notes_store::ListFilter {
        folder_id: None,
        tag: None,
        archived: false,
        trashed: false,
        archived_any: false,
        trashed_any: false,
        favorites_only: false,
        query: None,
        plain_substring: false,
        sort: NotesSort::Title,
        limit: 600,
    };
    let mut pool = notes_store::list_notes_with_key(&state.db, &filter, key.as_ref()).unwrap_or_default();
    pool.sort_by_key(|n| n.title.to_lowercase());
    pool
        .into_iter()
        .filter(|n| p.is_empty() || n.title.to_lowercase().starts_with(&p) || n.title.to_lowercase().contains(&p))
        .take(8)
        .map(|n| n.title)
        .collect()
}

fn trailing_wiki_prefix(body: &str) -> Option<String> {
    let start = body.rfind("[[")?;
    let rest = &body[start + 2..];
    if rest.contains(']') || rest.contains('\n') { return None; }
    Some(rest.to_string())
}

fn replace_trailing_wiki(body: &str, title: &str) -> String {
    if let Some(start) = body.rfind("[[") {
        let mut out = body[..start].to_string();
        out.push_str("[[");
        out.push_str(title);
        out.push_str("]]");
        out
    } else {
        format!("{body}[[{title}]]")
    }
}

fn suggestions_for_body(state: &AppState, body: &str) -> Vec<String> {
    let Some(prefix) = trailing_wiki_prefix(body) else { return Vec::new() };
    recent_note_titles(state, &prefix)
}

fn editor_body_changed(state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    let body: String = ui.get_editor_body().into();
    ui.set_word_count(word_count(&body));
    ui.set_editor_body_height(editor_body_height_px(&body, editor_text_width(ui), state.borrow().prefs.layout == "webexact"));
    ui.set_editor_markdown(styled_markdown(&body));
    ui.set_checklist_items(ModelRc::new(VecModel::from(parse_checklist_items(&body))));
    let links: Vec<SharedString> = parse_wiki_links(&body).into_iter().map(shared).collect();
    ui.set_editor_links(ModelRc::new(VecModel::from(links)));
    let suggestions = suggestions_for_body(&state.borrow(), &body);
    ui.set_editor_suggestions(ModelRc::new(VecModel::from(suggestions.iter().cloned().map(SharedString::from).collect::<Vec<_>>())));
    // The web editor is a plain textarea - there is no [[ suggestion popup
    // anywhere in notes.html.  Gate the native popup out of webexact.
    ui.set_editor_suggestions_visible(!suggestions.is_empty() && state.borrow().prefs.layout != "webexact");
    ui.set_save_state(1);
    let generation = {
        let mut s = state.borrow_mut();
        s.dirty_generation += 1;
        s.dirty_generation
    };
    let ui3 = ui.clone_strong();
    let st3 = state.clone();
    let target_id = state.borrow().editor_note_id;
    slint::Timer::single_shot(Duration::from_millis(350), move || {
        if st3.borrow().dirty_generation == generation {
            let ok = flush_note(&st3, &ui3);
            // Stamp Saved/Error only if the editor still shows the note this
            // edit belonged to - after fast navigation the generation is
            // unchanged and an unconditional stamp overwrote the freshly
            // selected note's save_state=0.
            let still = st3.borrow().editor_note_id == target_id && st3.borrow().current_id == target_id;
            if still && !ui3.get_app_locked() {
                // save-state 2 = Saved (green), 3 = Error (faint) - notes.html:502-505.
                ui3.set_save_state(if ok { 2 } else { 3 });
                ui3.set_edited_label(shared(edited_label(chrono::Utc::now())));
            }
            refresh_list(&st3, &ui3);
            refresh_graph(&st3, &ui3);
        }
    });
}

fn refresh_editor_after_body_edit(state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    editor_body_changed(state, ui);
    if ui.get_layout_style() == 2 {
        refresh_vault(state, ui);
    }
}

fn composer_body_changed(_state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    let body: String = ui.get_composer_body().into();
    ui.set_composer_preview_styled(styled_markdown(&body));
    ui.set_composer_checklist_items(ModelRc::new(VecModel::from(parse_checklist_items(&body))));
}

fn set_pending_images_ui(state: &AppState, ui: &MainWindow) {
    let mut rows: Vec<NoteImageData> = Vec::with_capacity(state.pending_note_images.len());
    for image in &state.pending_note_images {
        let thumb = decode_image_bytes(&image.bytes, Some(240)).unwrap_or_default();
        rows.push(NoteImageData {
            id: image.meta.id.to_string().into(),
            name: image.meta.name.clone().into(),
            size_label: format_bytes(image.meta.size).into(),
            thumbnail: thumb,
        });
    }
    ui.set_composer_pending_images(ModelRc::new(VecModel::from(rows)));
}

fn reset_composer(ui: &MainWindow) {
    ui.set_composer_open(false);
    ui.set_composer_title(SharedString::new());
    ui.set_composer_body(SharedString::new());
    ui.set_composer_pinned(false);
    ui.set_composer_color_index(0);
    ui.set_composer_checklist_mode(false);
    ui.set_composer_preview_mode(false);
    ui.set_composer_checklist_items(ModelRc::new(VecModel::from(Vec::<ChecklistItemData>::new())));
    ui.set_composer_preview_styled(slint::StyledText::default());
    ui.set_composer_pending_images(ModelRc::new(VecModel::from(Vec::<NoteImageData>::new())));
    ui.set_composer_color_popover_open(false);
}

fn create_note_from_composer(state: &mut AppState, ui: &MainWindow) -> Option<Uuid> {
    let title: String = ui.get_composer_title().into();
    let body: String = ui.get_composer_body().into();
    let pending = state.pending_note_images.len();
    if title.trim().is_empty() && body.trim().is_empty() && pending == 0 {
        return None;
    }
    let mut note = ycore::model::Note::new(title, body);
    note.pinned = ui.get_composer_pinned();
    note.color = color_hex(ui.get_composer_color_index());
    note.encrypted = state.vault_cfg.enabled;
    let id = note.id;
    if create_from_state(state, &note).is_err() { return None; }
    finish_pending_images(state, id);
    Some(id)
}

// ---------- app lock (web login gate) ----------
// Same KDF as the vault: PBKDF2-SHA256(600k) over a random salt, and the
// verifier is an AES-GCM ciphertext of a fixed marker. Only the salt and the
// ciphertext land in config.json, never the password.
fn new_app_lock(password: &str) -> (String, String) {
    let salt = uuid::Uuid::new_v4();
    let salt_bytes = *salt.as_bytes();
    let key = crypto::derive_key(password, &salt_bytes);
    let verifier = crypto::encrypt_text(&key, APP_LOCK_MARKER).unwrap_or_default();
    (salt.to_string().replace('-', ""), verifier)
}

fn app_lock_ok(password: &str, salt_hex: &str, verifier: &str) -> bool {
    if salt_hex.is_empty() || verifier.is_empty() || salt_hex.len() != 32 {
        return false;
    }
    let mut salt = [0u8; 16];
    for (i, chunk) in salt_hex.as_bytes().chunks(2).enumerate() {
        let hex = |b: u8| -> Option<u8> {
            match b {
                b'0'..=b'9' => Some(b - b'0'),
                b'a'..=b'f' => Some(b - b'a' + 10),
                b'A'..=b'F' => Some(b - b'A' + 10),
                _ => None,
            }
        };
        let (hi, lo) = (hex(chunk[0]), hex(chunk[1]));
        match (hi, lo) {
            (Some(h), Some(l)) => salt[i] = h * 16 + l,
            _ => return false,
        }
    }
    let key = crypto::derive_key(password, &salt);
    matches!(crypto::decrypt_text(&key, verifier), Ok(p) if p == APP_LOCK_MARKER)
}

fn lock_vault(state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    // No vault configured => nothing to lock: the app is local-only and
    // already "signed in" (refresh_list derives vault_locked from
    // vault_cfg, so forcing the lock screen here would be undone anyway).
    if !state.borrow().vault_cfg.enabled { return; }
    // Same rule as app-lock logout: the web never flushes on logout, so in
    // webexact edits <350ms old are lost (diff re-audit M1).
    flush_on_navigate(state, ui);
    {
        let mut s = state.borrow_mut();
        s.vault_key = None;
        s.current_id = None;
        s.editor_note_id = None;
        s.graph_selected = None;
    }
    ui.set_vault_unlocked(false);
    // The mode was latched at boot (0 when no vault existed then); without
    // this, Lock-now after a Settings create shows "Create your vault"
    // instead of "Unlock" (probe29).
    ui.set_vault_mode(1);
    ui.set_vault_password(SharedString::new());
    ui.set_vault_confirm(SharedString::new());
    ui.set_vault_error(SharedString::new());
    ui.set_has_note(false);
    ui.set_selected_id(SharedString::new());
    ui.set_editor_title(SharedString::new());
    ui.set_editor_body(SharedString::new());
    set_editor_tags_packed(ui, &[]);
    ui.set_editor_links(ModelRc::new(VecModel::from(Vec::<SharedString>::new())));
    ui.set_checklist_items(ModelRc::new(VecModel::from(Vec::<ChecklistItemData>::new())));
    ui.set_current_images(ModelRc::new(VecModel::from(Vec::<NoteImageData>::new())));
    ui.set_current_image_count(0);
    refresh_list(state, ui);
    toast(ui, "Vault locked");
}

fn vault_stats(state: &AppState) -> String {
    let notes: i64 = state.db.query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0)).unwrap_or(0);
    let archived: i64 = state.db.query_row("SELECT COUNT(*) FROM notes WHERE archived=1 AND trashed=0", [], |r| r.get(0)).unwrap_or(0);
    let trashed: i64 = state.db.query_row("SELECT COUNT(*) FROM notes WHERE trashed=1", [], |r| r.get(0)).unwrap_or(0);
    let encrypted: i64 = state.db.query_row("SELECT COUNT(*) FROM notes WHERE encrypted=1", [], |r| r.get(0)).unwrap_or(0);
    let images: i64 = state.db.query_row("SELECT COUNT(*) FROM note_images", [], |r| r.get(0)).unwrap_or(0);
    let bytes: i64 = state.db.query_row("SELECT COALESCE(SUM(size), 0) FROM note_images", [], |r| r.get(0)).unwrap_or(0);
    format!("{notes} notes · {archived} archived · {trashed} in trash\n{encrypted} encrypted · {images} attachments · {}", format_bytes(bytes))
}

fn set_settings_stats(state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    let s = state.borrow();
    ui.set_settings_stats(shared(vault_stats(&s)));
}

// Older builds seeded a blue, pinned "Graph ideas" note. Remove it, but only
// if it is byte-identical to that seed — if the user touched it, keep it.
fn purge_legacy_blue_seed(state: &mut AppState) {
    const TITLE: &str = "Graph ideas";
    const BODY: &str = "Link this note to another with [[Welcome to Notes]] and open **Graph** from the rail.";
    for id in list_all_ids(state) {
        let Some(note) = get_from_state(state, id) else { continue };
        if note.title == TITLE && note.body == BODY && note.color.as_deref() == Some("#1E3A5F") && note.pinned {
            let _ = notes_store::delete_note_hard(&state.db, id);
        }
    }
}

fn unlock_and_seed(state: &mut AppState) -> anyhow::Result<()> {
    purge_legacy_blue_seed(state);
    if state.seeded {
        return Ok(());
    }
    let count: i64 = state.db.query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0)).unwrap_or(0);
    if count == 0 {
        let welcome = ycore::model::Note::new(
            "Welcome to Notes",
            "# Welcome to Notes\n\nEverything stays on this device, encrypted when your vault is enabled.\n\n- **Ctrl+N** — new note\n- **Ctrl+F** — search / find\n- **[[Note title]]** — link notes into the graph\n- Tap the pen to draw, the image icon to attach a picture\n\nHappy writing.",
        );
        if state.vault_cfg.enabled {
            let mut welcome = welcome;
            welcome.encrypted = true;
            create_from_state(state, &welcome)?;
        } else {
            create_from_state(state, &welcome)?;
        }
    }
    state.seeded = true;
    save_config(state);
    Ok(())
}

fn doodle_dimensions(ui: &MainWindow) -> (f32, f32) {
    let physical = ui.window().size();
    let scale = ui.window().scale_factor().max(0.5);
    let w = physical.width as f32 / scale;
    let h = physical.height as f32 / scale;
    ((w - 32.0).min(980.0) - 24.0, (h - 32.0).min(640.0) - 74.0)
}

fn refresh_doodle_ui(state: &AppState, ui: &MainWindow) {
    let (w, h) = doodle_dimensions(ui);
    let strokes: Vec<DoodleStrokeData> = state.doodle_strokes.iter().map(|stroke| {
        let mut commands = String::new();
        for (i, (x, y)) in stroke.points.iter().enumerate() {
            if i == 0 { commands.push_str(&format!("M {:.1} {:.1}", x * w, y * h)); }
            else { commands.push_str(&format!(" L {:.1} {:.1}", x * w, y * h)); }
        }
        let color_rgb = parse_hex_rgba(&stroke.color).unwrap_or([93, 216, 255, 255]);
        DoodleStrokeData {
            id: stroke.id,
            color: slint::Color::from_rgb_u8(color_rgb[0], color_rgb[1], color_rgb[2]),
            size: stroke.size,
            commands: commands.into(),
        }
    }).collect();
    ui.set_doodle_strokes(ModelRc::new(VecModel::from(strokes)));
}

fn read_image_file(path: &Path, note_id: Uuid) -> anyhow::Result<NoteImage> {
    if path.metadata()?.len() > 25 * 1024 * 1024 {
        anyhow::bail!("{} is larger than 25 MB", path.display());
    }
    let bytes = std::fs::read(path)?;
    let img = image::load_from_memory(&bytes).map_err(|_| anyhow::anyhow!("{} is not a readable image", path.display()))?;
    if img.width() > 12000 || img.height() > 12000 {
        anyhow::bail!("{} is too large to decode safely", path.display());
    }
    Ok(NoteImage {
        meta: NoteImageMeta {
            id: Uuid::new_v4(),
            note_id,
            name: path.file_name().and_then(|s| s.to_str()).unwrap_or("image").to_string(),
            mime: mime_for_path(path).to_string(),
            size: bytes.len() as i64,
            created_at: Utc::now(),
        },
        bytes,
    })
}

fn pick_image_files() -> Option<Vec<PathBuf>> {
    rfd::FileDialog::new()
        .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp", "bmp", "ico"])
        .set_title("Attach images")
        .pick_files()
}

fn finish_pending_images(state: &mut AppState, note_id: Uuid) -> usize {
    let pending = std::mem::take(&mut state.pending_note_images);
    let mut saved = 0;
    let key = state.vault_key.clone();
    for mut image in pending {
        image.meta.note_id = note_id;
        if notes_store::create_image(&state.db, &image, key.as_ref()).is_ok() {
            saved += 1;
        }
    }
    saved
}

fn toast(ui: &MainWindow, msg: &str) {
    ui.set_toast_message(shared(msg.to_string()));
    ui.set_toast_visible(true);
}

fn note_entry_d(s: &NoteSummary, prefs: &Prefs, card_w: f32, db: &rusqlite::Connection, key: Option<&ycore::crypto::VaultKey>, query: &str, compact: bool) -> (NoteData, f32) {
    let height = estimate_card_height_px_d(&s.title, &s.preview, prefs.clamp, card_w, &prefs.density, compact);
    (note_to_data(s, prefs, card_w, card_thumbnails(db, s.id, key), query), height)
}

// ---------- list refresh ----------

fn refresh_list(state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    let s = state.borrow();
    let vault_locked = s.vault_cfg.enabled && s.vault_key.is_none();
    ui.set_vault_unlocked(!vault_locked);
    ui.set_vault_mismatch(s.vault_mismatch);
    if vault_locked {
        ui.set_pinned_section(false);
        ui.set_pinned_notes(ModelRc::new(VecModel::from(Vec::<NoteData>::new())));
        ui.set_notes(ModelRc::new(VecModel::from(Vec::<NoteData>::new())));
        ui.set_note_count(0);
        *s.board_layout.borrow_mut() = BoardLayoutInfo::default();
        ui.set_board_lefts(ModelRc::new(VecModel::from(Vec::<f32>::new())));
        ui.set_board_tops(ModelRc::new(VecModel::from(Vec::<f32>::new())));
        ui.set_board_cols(1);
        ui.set_board_pin_w(240.0);
        ui.set_board_notes_w(240.0);
        ui.set_canvas_height(0.0);
        ui.set_board_pin_block_h(0.0);
        ui.set_folders(ModelRc::new(VecModel::from(Vec::<FolderData>::new())));
        ui.set_tags(ModelRc::new(VecModel::from(Vec::<TagData>::new())));
        return;
    }

    // pinned-only partition applies to the unfiltered All view
    let unfiltered = if s.prefs.layout == "webexact" { s.search.is_empty() } else { s.search.trim().is_empty() }
        && s.active_folder.is_none()
        && s.active_tag.is_none()
        && (s.view == 0 || s.view == 1);

    // Notion list rows are uniform 92px rows; Keep/Neomorph use estimated masonry heights.
    let uniform_rows = ui.get_list_view() || ui.get_layout_style() == 1;

    let key = s.vault_key.clone();
    let filter = s.list_filter();
    let summaries = notes_store::list_notes_with_key(&s.db, &filter, key.as_ref()).unwrap_or_default();
    let prefs = s.prefs.clone();

    // Partition first so per-section widths can size the height estimates:
    // the webapp packs each grid on its own column count (layoutMasonry()),
    // so a 2-card pinned section gets two wide columns, not the board width.
    let mut pin_summaries: Vec<&NoteSummary> = Vec::new();
    let mut oth_summaries: Vec<&NoteSummary> = Vec::new();
    if s.view == 1 {
        oth_summaries = summaries.iter().filter(|n| n.pinned).collect();
    } else if unfiltered && s.view == 0 {
        for n in &summaries {
            if n.pinned && (prefs.pinned_first || prefs.layout == "webexact") {
                pin_summaries.push(n);
            } else {
                oth_summaries.push(n);
            }
        }
    } else {
        oth_summaries = summaries.iter().collect();
    }

    // Columns/gap follow the webapp's masonryColCount() exactly.
    let _ntot = summaries.len();
    let board_w = s.board_width.unwrap_or(1100.0).max(240.0);
    let compact = ui.get_compact();
    let gap = if uniform_rows { 8.0f32 } else { web_masonry_gap(&prefs.density, compact) };
    let cols = if uniform_rows { 1 } else { web_masonry_cols(board_w, &prefs.density, prefs.mobile_two, compact) };
    let gcols = cols.max(1);
    let pin_ncol = if pin_summaries.is_empty() { gcols } else { gcols.min(pin_summaries.len()) };
    let oth_ncol = if oth_summaries.is_empty() { gcols } else { gcols.min(oth_summaries.len()) };
    let item_w = (board_w - 20.0 - (gcols.saturating_sub(1) as f32) * gap) / gcols as f32;
    let pin_item_w = (board_w - 20.0 - (pin_ncol.saturating_sub(1) as f32) * gap) / pin_ncol as f32;
    let oth_item_w = (board_w - 20.0 - (oth_ncol.saturating_sub(1) as f32) * gap) / oth_ncol as f32;
    if std::env::var_os("YELLOD_NOTES_DEBUG").is_some() {
        eprintln!(
            "[board] grid_cols={} board_w={} pin_cols={} oth_cols={} pin_w={:.1} oth_w={:.1}",
            gcols, board_w, pin_ncol, oth_ncol, pin_item_w, oth_item_w
        );
    }

    let pinned_e: Vec<(NoteData, f32)> = pin_summaries
        .iter()
        .map(|n| note_entry_d(n, &prefs, pin_item_w, &s.db, key.as_ref(), &s.search, compact))
        .collect();
    let others_e: Vec<(NoteData, f32)> = oth_summaries
        .iter()
        .map(|n| note_entry_d(n, &prefs, oth_item_w, &s.db, key.as_ref(), &s.search, compact))
        .collect();

    // Uniform grid: pinned first, then others, in the order they should render.
    let pinned_heights: Vec<f32> = if uniform_rows { vec![68.0; pinned_e.len()] } else { pinned_e.iter().map(|(_, h)| *h).collect() };
    let others_heights: Vec<f32> = if uniform_rows { vec![68.0; others_e.len()] } else { others_e.iter().map(|(_, h)| *h).collect() };
    let pinned_v: Vec<NoteData> = pinned_e.into_iter().map(|(n, _)| n).collect();
    let others_v: Vec<NoteData> = others_e.into_iter().map(|(n, _)| n).collect();

    let total = (pinned_v.len() + others_v.len()) as i32;
    if std::env::var_os("YELLOD_NOTES_DEBUG").is_some() {
        eprintln!(
            "[board] refresh pin={} oth={} total={} oth_len={}",
            pinned_v.len(),
            others_v.len(),
            total,
            others_heights.len()
        );
    }
    let show_sections = s.view == 0 && !pinned_v.is_empty() && (prefs.pinned_first || prefs.layout == "webexact");

    let sectioned = show_sections;
    let (lefts, tops, col_of, total_h, eff_cols, pin_block_h, pin_cols, oth_cols, layout_pin_w, layout_oth_w) =
        compute_board_layout(&pinned_heights, &others_heights, gcols, item_w, gap, sectioned);
    let all_heights: Vec<f32> = pinned_heights.iter().chain(others_heights.iter()).copied().collect();

    {
        *s.board_layout.borrow_mut() = BoardLayoutInfo {
            lefts: lefts.clone(),
            tops: tops.clone(),
            heights: all_heights,
            col_of,
            cols: eff_cols,
            pin_count: pinned_v.len(),
            item_w,
            pin_item_w: layout_pin_w,
            oth_item_w: layout_oth_w,
            pin_cols,
            oth_cols,
            pin_block_h,
            gap,
        };
    }

    ui.set_pinned_section(show_sections);
    ui.set_pinned_notes(ModelRc::new(VecModel::from(pinned_v)));
    ui.set_notes(ModelRc::new(VecModel::from(others_v)));
    ui.set_note_count(total);
    // Drawer counts are live totals per category (web updateDrawerCounts),
    // independent of the current filter/search/view.
    let drawer_live: i64 = s.db.query_row("SELECT COUNT(*) FROM notes WHERE trashed = 0 AND archived = 0", [], |r| r.get(0)).unwrap_or(0);
    let drawer_pinned: i64 = s.db.query_row("SELECT COUNT(*) FROM notes WHERE trashed = 0 AND archived = 0 AND pinned = 1", [], |r| r.get(0)).unwrap_or(0);
    let drawer_arch: i64 = s.db.query_row("SELECT COUNT(*) FROM notes WHERE trashed = 0 AND archived = 1", [], |r| r.get(0)).unwrap_or(0);
    let drawer_trash: i64 = s.db.query_row("SELECT COUNT(*) FROM notes WHERE trashed = 1", [], |r| r.get(0)).unwrap_or(0);
    ui.set_drawer_live_count(drawer_live as i32);
    ui.set_drawer_pinned_count(drawer_pinned as i32);
    ui.set_drawer_archive_count(drawer_arch as i32);
    ui.set_drawer_trash_count(drawer_trash as i32);
    ui.set_board_lefts(ModelRc::new(VecModel::from(lefts)));
    ui.set_board_tops(ModelRc::new(VecModel::from(tops)));
    ui.set_board_cols(eff_cols as i32);
    ui.set_board_pin_w(layout_pin_w);
    ui.set_board_notes_w(layout_oth_w);
    ui.set_canvas_height(if total == 0 { 360.0 } else { total_h });
    ui.set_board_pin_block_h(pin_block_h);

    // Folders with counts
    let mut folder_rows: Vec<FolderData> = Vec::new();
    if let Ok(folders) = notes_store::list_folders(&s.db) {
        for f in folders {
            let count: i64 = s
                .db
                .query_row(
                    "SELECT COUNT(*) FROM notes WHERE folder_id = ?1 AND trashed = 0 AND archived = 0",
                    rusqlite::params![f.id.to_string()],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            folder_rows.push(FolderData {
                id: f.id.to_string().into(),
                name: f.name.into(),
                meta: if count == 0 { "".into() } else { count.to_string().into() },
            });
        }
    }
    ui.set_folders(ModelRc::new(VecModel::from(folder_rows)));

    // Tags with counts
    let mut tag_rows: Vec<TagData> = Vec::new();
    if let Ok(tags) = notes_store::all_tags_with_key(&s.db, key.as_ref()) {
        for (name, count) in tags {
            tag_rows.push(TagData {
                name: name.into(),
                meta: count.to_string().into(),
            });
        }
    }
    ui.set_tags(ModelRc::new(VecModel::from(tag_rows)));
}

fn parse_wiki_links(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find("[[") {
        rest = &rest[start + 2..];
        let Some(end) = rest.find("]]") else { break };
        let title = rest[..end].trim().to_string();
        if !title.is_empty() && !out.iter().any(|t| t.eq_ignore_ascii_case(title.as_str())) {
            out.push(title);
        }
        rest = &rest[end + 2..];
    }
    out
}

fn load_note_images(state: &Rc<RefCell<AppState>>, ui: &MainWindow, note_id: Uuid) {
    let s = state.borrow();
    let key = s.vault_key.clone();
    let mut rows = notes_store::list_images(&s.db, note_id, key.as_ref()).unwrap_or_default();
    rows.sort_by_key(|m| m.created_at);
    let mut ui_rows: Vec<NoteImageData> = Vec::with_capacity(rows.len());
    for meta in &rows {
        let thumbnail = notes_store::get_image(&s.db, meta.id, key.as_ref())
            .ok()
            .flatten()
            .and_then(|img| decode_image_bytes(&img.bytes, Some(320)))
            .unwrap_or_default();
        ui_rows.push(NoteImageData {
            id: meta.id.to_string().into(),
            name: meta.name.clone().into(),
            size_label: format_bytes(meta.size).into(),
            thumbnail,
        });
    }
    ui.set_current_images(ModelRc::new(VecModel::from(ui_rows)));
    ui.set_current_image_count(rows.len() as i32);
    drop(s);
    state.borrow_mut().current_images = rows;
}

/// Packs editor tag chips into rows (the web's .tag-row is flex-wrap:wrap,
/// notes.html:92 - Slint layouts cannot wrap).  Widths are estimated
/// (11.5px/600 Noto Sans averages ~6.5px/char; chip = 8 pad + text + 6 gap +
/// 12 X + 8 pad) against the same 560px-wide assumption the body-height
/// estimate uses, so wrap points can drift a few px from the web's at
/// boundary widths - chips clipped off the pane edge (the old behaviour)
/// are strictly worse.  Row pitch 30 (24px chip + 6px gap); first row chips
/// sit at y=7 (centred in the 26px content box of the 36px row).
fn set_editor_tags_packed(ui: &MainWindow, tags: &[String]) {
    // Budget from the real pane: window width minus the drawer (264 when the
    // sidebar is open), the 400px list pane (desktop split), the editor's
    // 10px scrollbar reserve and its 52px side padding.  The old fixed
    // 508px assumed the 560px modal card and packed chips off-edge in the
    // ~374px split pane at the preferred window size.
    let budget = editor_text_width(ui);
    let mut xs: Vec<f32> = Vec::new();
    let mut ys: Vec<f32> = Vec::new();
    let mut x = 0.0f32;
    let mut row = 0i32;
    for tag in tags {
        let w: f32 = tag.chars().map(|c| match c {
            ' ' => 3.2,
            'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' => 3.45,
            'I' => 3.7,
            'f' | 't' | 'r' => 3.9,
            'm' | 'M' => 10.1,
            'w' => 9.0,
            'W' => 11.0,
            '0'..='9' | '#' => 6.4,
            'A'..='Z' => 7.9,
            _ => 6.2,
        }).sum::<f32>() + 40.4;     // + '#' glyph (6.4) + chip chrome (34)
        if x + w > budget && x > 0.0 {
            x = 0.0;
            row += 1;
        }
        xs.push(x);
        ys.push(7.0 + row as f32 * 30.0);
        x += w + 6.0;
    }
    // + Add tag slot (90px) after the last chip, wrapping if it doesn't fit.
    let slot_w = 90.0f32;
    if x + slot_w > budget && x > 0.0 {
        x = 0.0;
        row += 1;
    }
    let add_x = x;
    let add_y = 7.0 + row as f32 * 30.0;
    let rows = row + 1;
    let area_h = (30.0 * rows as f32 + 5.0).max(36.0);
    ui.set_tag_pos_x(ModelRc::new(VecModel::from(xs.into_iter().map(|v| v.into()).collect::<Vec<_>>())));
    ui.set_tag_pos_y(ModelRc::new(VecModel::from(ys.into_iter().map(|v| v.into()).collect::<Vec<_>>())));
    ui.set_tag_add_x(add_x.into());
    ui.set_tag_add_y(add_y.into());
    ui.set_tag_area_height(area_h.into());
    ui.set_editor_tags(ModelRc::new(VecModel::from(tags.iter().cloned().map(shared).collect::<Vec<_>>())));
}

fn apply_to_editor(state: &Rc<RefCell<AppState>>, ui: &MainWindow, note: &ycore::model::Note) {
    ui.set_editor_title(note.title.clone().into());
    // Height BEFORE body: the software renderer's TextInput lays out text
    // at set-time within its then-current height and does not repaint
    // lines beyond it when the box later grows (probe r866-r869: a
    // 4768px box still painted only the old 280px worth of lines).
    ui.set_editor_body_height(editor_body_height_px(&note.body, editor_text_width(ui), state.borrow().prefs.layout == "webexact"));
    ui.set_editor_body(note.body.clone().into());
    set_editor_tags_packed(ui, &note.tags);
    ui.set_editor_pinned(note.pinned);
    ui.set_editor_favorite(note.favorite);
    ui.set_word_count(word_count(&note.body));
    ui.set_save_state(0);
    // Consume any stale title-focus token: loading a note via card click /
    // sign-in / vault unlock must not refire a previous Ctrl+N token when
    // the pane recreates (web selectNote focuses nothing).  on_new_note
    // bumps the token AFTER select_note, so clearing here is safe.
    ui.set_title_focus_token(0);
    ui.set_edited_label(shared(edited_label(note.updated_at)));
    ui.set_selected_folder_of_editor(note.folder_id.map(|f| f.to_string()).unwrap_or_default().into());
    ui.set_has_note(true);
    ui.set_selected_id(note.id.to_string().into());
    ui.set_current_note_color_index(color_index(&note.color));
    ui.set_color_popover_open(false);
    ui.set_editor_markdown(styled_markdown(&note.body));
    ui.set_checklist_items(ModelRc::new(VecModel::from(parse_checklist_items(&note.body))));
    // Web-exact always edits raw markdown in a textarea (notes.html:203).
    ui.set_editor_checklist_mode(state.borrow().prefs.layout != "webexact" && is_strict_checklist(&note.body));
    let links: Vec<SharedString> = parse_wiki_links(&note.body).into_iter().map(shared).collect();
    ui.set_editor_links(ModelRc::new(VecModel::from(links)));
    ui.set_timestamp_created(shared(note.created_at.with_timezone(&Local).format("%b %d, %Y · %I:%M %p").to_string()));
    ui.set_timestamp_edited(shared(note.updated_at.with_timezone(&Local).format("%b %d, %Y · %I:%M %p").to_string()));
    let activity: Vec<SharedString> = activity_strings(&state.borrow(), note.id).into_iter().map(shared).collect();
    ui.set_timestamp_activity(ModelRc::new(VecModel::from(activity)));
    load_note_images(state, ui, note.id);
}

fn select_note(state: &Rc<RefCell<AppState>>, ui: &MainWindow, id: Uuid) {
    flush_on_navigate(state, ui);
    prune_empty_editor_note(state);
    let note = {
        let s = state.borrow();
        get_from_state(&s, id)
    };
    if let Some(note) = note {
        state.borrow_mut().current_id = Some(id);
        state.borrow_mut().editor_note_id = Some(id);
        apply_to_editor(state, ui, &note);
    }
}

/// Writes the editor buffer back; false when the DB write failed (the web's
/// save-state shows "Error" then, notes.html:502-505).
fn flush_note(state: &Rc<RefCell<AppState>>, ui: &MainWindow) -> bool {
    // Behind the app-lock gate nothing may write: the web's pending debounce
    // PUTs after logout and gets a 401 (never persisted).  Without this guard
    // the 350ms timer fired during the locked period and saved retained
    // editor fields to the DB (diff re-audit H2).
    if ui.get_app_locked() {
        return true;
    }
    let maybe_id = state.borrow().current_id;
    let Some(id) = maybe_id else { return true };
    // Don't write the editor back unless the editor actually holds this note —
    // otherwise we can blank a note whose view (vault/graph) never loaded the editor.
    if state.borrow().editor_note_id != Some(id) { return true; }
    let title: String = ui.get_editor_title().into();
    let body: String = ui.get_editor_body().into();
    let s = state.borrow();
    if let Some(mut note) = get_from_state(&s, id) {
        if note.title != title || note.body != body {
            note.title = title;
            note.body = body;
            return update_from_state(&s, &note).is_ok();
        }
    }
    true
}

/// Unconditional deselect (archive/trash editor actions): the web clears
/// selectedId and re-renders the empty editor even when the note remains in
/// the current filtered list (notes.html:620-621, :636-637).
fn force_deselect(state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    let mut s = state.borrow_mut();
    s.current_id = None;
    s.editor_note_id = None;
    drop(s);
    ui.set_has_note(false);
    ui.set_title_focus_token(0);
    ui.set_color_popover_open(false);
    ui.set_selected_id(SharedString::new());
}

/// Navigation flush: in webexact the web NEVER flushes on navigate - its
/// 350ms debounce later saves the then-current fields (or no-ops), so edits
/// made <350ms before switching are lost there (notes.html:485-506).  The
/// native layouts flush on navigate (their own convention, kept).
fn flush_on_navigate(state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    if state.borrow().prefs.layout != "webexact" {
        flush_note(state, ui);
    }
}

fn show_toast_and_refresh(state: &Rc<RefCell<AppState>>, ui: &MainWindow, msg: &str) {
    flush_on_navigate(state, ui);
    refresh_list(state, ui);
    toast(ui, msg);
}

fn deselect_after_leaving_view(state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    // Web maybeDeselect() (notes.html:395-400): the editor only closes when
    // the open note is FILTERED OUT of the new view - switching to a view
    // that still contains it keeps it open.  This used to deselect on every
    // view/folder/tag switch.
    let current = state.borrow().current_id;
    let Some(id) = current else { return };
    let present = {
        let s = state.borrow();
        let filter = s.list_filter();
        notes_store::list_notes_with_key(&s.db, &filter, s.vault_key.as_ref())
            .map(|list| list.iter().any(|n| n.id == id))
            .unwrap_or(false)
    };
    if present {
        return;
    }
    let mut s = state.borrow_mut();
    s.current_id = None;
    s.editor_note_id = None;
    drop(s);
    ui.set_has_note(false);
    ui.set_selected_id(SharedString::new());
}

// Google Keep deletes a note that is empty when you navigate away. If the
// editor holds a note with no title, no body and no attachments, remove it
// instead of persisting a dead row. Returns the deleted id, if any.
fn prune_empty_editor_note(state: &Rc<RefCell<AppState>>) -> Option<Uuid> {
    // The web never deletes an empty note (notes.html:596-604 creates a real
    // row and nothing removes it); pruning is a native-layout behaviour.
    if state.borrow().prefs.layout == "webexact" {
        return None;
    }
    let id = state.borrow().editor_note_id?;
    if state.borrow().current_id != Some(id) {
        return None;
    }
    let s = state.borrow();
    // Undecryptable (locked vault) or already gone -> keep as-is.
    let note = get_from_state(&s, id)?;
    if !note.title.trim().is_empty() || !note.body.trim().is_empty() {
        return None;
    }
    let image_count: i64 = s
        .db
        .query_row(
            "SELECT COUNT(*) FROM note_images WHERE note_id = ?",
            rusqlite::params![id.to_string()],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if image_count > 0 {
        return None;
    }
    let _ = notes_store::delete_note_hard(&s.db, id);
    drop(s);
    let mut s = state.borrow_mut();
    if s.current_id == Some(id) {
        s.current_id = None;
    }
    if s.editor_note_id == Some(id) {
        s.editor_note_id = None;
    }
    Some(id)
}

// ---------- entry point ----------

pub fn run() -> anyhow::Result<()> {
    run_ui()
}

pub fn run_ui() -> anyhow::Result<()> {
    let ui = MainWindow::new()?;
    ui.set_app_version(env!("CARGO_PKG_VERSION").into());
    // The web app asks for Inter, system-ui, sans-serif. Chrome on Linux has no
    // Inter and substitutes Noto Sans via fontconfig, while the native resolves
    // an unknown family to the first sans in its font db (Liberation/Nimbus),
    // advancing ~5% narrower. Use the face the browser ends up with.
    #[cfg(target_os = "windows")]
    let ui_font = "Segoe UI";
    #[cfg(not(target_os = "windows"))]
    let ui_font = "Noto Sans";
    ui.set_ui_font_family(ui_font.into());
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let config_path = dir.join("config.json");
    let mut loaded = load_config(&config_path);
    // Layout 6 IS the web app, and the web has no settings: its sort is
    // pinned-first/updated (notes.html:314), dates always show, and the
    // theme is always dark.  Force those prefs at load so a config written
    // by another layout cannot silently change the parity layout.
    let webexact_load = loaded.prefs.layout == "webexact";
    let state = AppState {
        db: open_notes_db(&dir.join("notes.db"))?,
        config_path,
        dark: loaded.dark,
        seeded: loaded.seeded,
        current_id: None,
        editor_note_id: None,
        view: 0,
        search: String::new(),
        active_folder: None,
        active_tag: None,
        dirty_generation: 0,
        vault_cfg: loaded.vault.clone(),
        vault_key: None,
        vault_mismatch: false,
        prefs: loaded.prefs.clone(),
        graph_positions: std::collections::HashMap::new(),
        graph_yaw: 0.7,
        graph_pitch: -0.35,
        graph_zoom: 1.0,
        graph_selected: None,
        graph_drag: None,
        graph_rotate: None,
        graph_press: None,
        graph_last_click: None,
        graph_screen_positions: Vec::new(),
        doodle_context: 0,
        doodle_strokes: Vec::new(),
        pending_note_images: Vec::new(),
        current_images: Vec::new(),
        board_layout: std::cell::RefCell::new(BoardLayoutInfo::default()),
        board_width: None,
    };
    let _ = loaded.value; // retained for forward-compatible config fields

    // Theme - webexact forces dark/sort/pinned-first/show-dates at the UI
    // level only (stored prefs untouched; see on_layout_selected).
    ui.set_dark(webexact_load || state.dark);
    ui.set_neo(state.prefs.layout == "neo");
    ui.set_layout_style(state.prefs.layout_index());
    ui.set_density_setting(state.prefs.density_index());
    ui.set_mobile_two(state.prefs.mobile_two);
    ui.set_sort_setting(if webexact_load { 0 } else { state.prefs.sort_index() });
    ui.set_pinned_first(webexact_load || state.prefs.pinned_first);
    ui.set_md_cards(state.prefs.md_cards);
    ui.set_show_dates(webexact_load || state.prefs.show_dates);
    ui.set_card_clamp(state.prefs.clamp);
    if std::env::var_os("YELLOD_NOTES_DEBUG").is_some() {
        eprintln!("[applock] startup salt_len={} verifier_len={}", state.prefs.app_lock_salt.len(), state.prefs.app_lock_verifier.len());
    }
    ui.set_app_lock_enabled(!state.prefs.app_lock_salt.is_empty());
    ui.set_app_locked(!state.prefs.app_lock_salt.is_empty());
    ui.set_vault_enabled(state.vault_cfg.enabled);
    ui.set_vault_unlocked(!state.vault_cfg.enabled);
    ui.set_vault_mode(if state.vault_cfg.enabled { 1 } else { 0 });

    // Seed happens after vault state is known (before unlock for plaintext vaults).
    let state = Rc::new(RefCell::new(state));
    let gated = !state.borrow().prefs.app_lock_salt.is_empty();
    if !gated && !state.borrow().vault_cfg.enabled {
        let _ = unlock_and_seed(&mut state.borrow_mut());
    }

    // Initial refresh + preselect latest note (desktop, unlocked only)
    refresh_list(&state, &ui);
    if state.borrow().prefs.layout == "obsidian" {
        refresh_vault(&state, &ui);
    }
    if state.borrow().prefs.layout == "graph" {
        refresh_graph(&state, &ui);
    }
    let preselect_last = std::env::var("YELLOD_NOTES_OPEN_LAST").map(|v| v != "0").unwrap_or(true);
    // Web boots to the empty editor with nothing selected (notes.html:658-665);
    // auto-opening the latest note is a native-layout behaviour only.
    if !state.borrow().vault_cfg.enabled && preselect_last && state.borrow().prefs.layout != "webexact" {
        let s = state.borrow();
        let first = notes_store::list_notes_with_key(&s.db, &notes_store::ListFilter::default(), s.vault_key.as_ref());
        if let Ok(first) = first {
            if let Some(first) = first.first() {
                let id = first.id;
                drop(s);
                select_note(&state, &ui, id);
            }
        }
    }

    // ---------- callback wiring ----------
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_new_note(move || {
            if st.borrow().vault_cfg.enabled && st.borrow().vault_key.is_none() {
                return;
            }
            // Behind the app-lock gate the web's Ctrl+N is inert (its targets
            // sit in display:none #app) - never create behind the overlay.
            if ui2.get_app_locked() {
                return;
            }
            flush_on_navigate(&st, &ui2);
            let mut note = ycore::model::Note::new("", "");
            note.encrypted = st.borrow().vault_cfg.enabled;
            let id = note.id;
            {
                let s = st.borrow();
                let _ = create_from_state(&s, &note);
            }
            // Web #newNoteBtn resets to the All view (notes.html:600) and
            // focuses the title (notes.html:603).  It does NOT touch
            // #listHeader - replicated literally.
            {
                let mut s = st.borrow_mut();
                s.view = 0;
                s.active_folder = None;
                s.active_tag = None;
            }
            ui2.set_active_view(0);
            ui2.set_active_folder(SharedString::new());
            ui2.set_active_tag(SharedString::new());
            refresh_list(&st, &ui2);
            select_note(&st, &ui2, id);
            ui2.set_save_state(0);
            let tok = ui2.get_title_focus_token() + 1;
            ui2.set_title_focus_token(tok);
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_search_changed(move |text| {
            st.borrow_mut().search = text.to_string();
            refresh_list(&st, &ui2);
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_board_metrics(move |width| {
            if std::env::var_os("YELLOD_NOTES_DEBUG").is_some() {
                eprintln!("[board] metrics width={}", width);
            }
            {
                let mut s = st.borrow_mut();
                s.board_width = Some(width);
            }
            refresh_list(&st, &ui2);
            // Tag packing follows the live pane width (flex-wrap in the web).
            let cur_tags: Vec<String> = ui2.get_editor_tags().iter().map(|s| s.to_string()).collect();
            if !cur_tags.is_empty() || ui2.get_has_note() {
                set_editor_tags_packed(&ui2, &cur_tags);
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st_w = state.clone();
        let st = st_w;
        ui.on_window_resized(move || {
            if ui2.get_layout_style() == 4 {
                refresh_graph(&st, &ui2);
            }
            // Pure window resizes never change the 400px list pane, so
            // board-metrics does not fire - but the editor pane width (and
            // with it the tag-wrap budget and body wrap) does.
            let cur_tags: Vec<String> = ui2.get_editor_tags().iter().map(|s| s.to_string()).collect();
            if !cur_tags.is_empty() || ui2.get_has_note() {
                set_editor_tags_packed(&ui2, &cur_tags);
            }
            if ui2.get_has_note() {
                let body_now: String = ui2.get_editor_body().into();
                let webexact_now = st.borrow().prefs.layout == "webexact";
                ui2.set_editor_body_height(editor_body_height_px(&body_now, editor_text_width(&ui2), webexact_now));
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_drag_move_rust(move |rel_x, rel_y| {
            board_drag_target(&st, &ui2, rel_x, rel_y);
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_view_selected(move |view| {
            // Web dismissal is document-level (notes.html:593): any click
            // outside .color-wrap closes the popover, nav clicks included.
            ui2.set_color_popover_open(false);
            flush_on_navigate(&st, &ui2);
            {
                let mut s = st.borrow_mut();
                s.view = view;
                s.active_folder = None;
                s.active_tag = None;
            }
            deselect_after_leaving_view(&st, &ui2);
            ui2.set_active_view(view);
            ui2.set_active_folder(SharedString::new());
            ui2.set_active_tag(SharedString::new());
            // Web setView sets the header explicitly (notes.html:380).
            ui2.set_list_header(shared(match view {
                1 => "PINNED".to_string(),
                2 => "FAVORITES".to_string(),
                3 => "ARCHIVE".to_string(),
                4 => "TRASH".to_string(),
                _ => "ALL NOTES".to_string(),
            }));
            refresh_list(&st, &ui2);
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_folder_selected(move |id| {
            // Web dismissal is document-level (notes.html:593): any click
            // outside .color-wrap closes the popover, nav clicks included.
            ui2.set_color_popover_open(false);
            flush_on_navigate(&st, &ui2);
            let fid = Uuid::parse_str(&id).ok();
            let active = {
                let mut s = st.borrow_mut();
                s.view = 0;
                // Web setFolder toggles: clicking the active folder clears it
                // (notes.html:384) - but the header still reads FOLDER.
                s.active_folder = if s.active_folder.is_some() && s.active_folder == fid { None } else { fid };
                s.active_tag = None;
                s.active_folder
            };
            deselect_after_leaving_view(&st, &ui2);
            ui2.set_active_view(0);
            ui2.set_active_folder(shared(active.map(|u| u.to_string()).unwrap_or_default()));
            ui2.set_active_tag(SharedString::new());
            ui2.set_list_header(shared("FOLDER".to_string()));
            refresh_list(&st, &ui2);
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_tag_selected(move |name| {
            // Web dismissal is document-level (notes.html:593): any click
            // outside .color-wrap closes the popover, nav clicks included.
            ui2.set_color_popover_open(false);
            flush_on_navigate(&st, &ui2);
            let n = name.to_string();
            {
                let mut s = st.borrow_mut();
                s.view = 0;
                s.active_tag = Some(if s.active_tag.as_deref() == Some(n.as_str()) { String::new() } else { n.clone() });
                if s.active_tag.as_deref() == Some("") {
                    s.active_tag = None;
                }
                s.active_folder = None;
            }
            deselect_after_leaving_view(&st, &ui2);
            ui2.set_active_tag(st.borrow().active_tag.clone().map(shared).unwrap_or_default());
            ui2.set_active_folder(SharedString::new());
            ui2.set_active_view(0);
            // Web setTag sets the header explicitly (notes.html:392).
            ui2.set_list_header(shared(format!("# {}", n.to_uppercase())));
            refresh_list(&st, &ui2);
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_note_activated(move |id| {
            if std::env::var_os("YELLOD_NOTES_DEBUG").is_some() {
                eprintln!("[board] note_activated id={}", id);
            }
            if let Ok(fid) = Uuid::parse_str(&id) {
                select_note(&st, &ui2, fid);
                // Web card click (notes.html:423-426 -> selectNote): nothing
                // is focused - the click lands on a div, focus drops to
                // body.  The split EditorPane instance persists across
                // selections, so without this blur the retained title input
                // keeps focus and typing after a card click lands in the
                // newly selected note's title.  Blur to the scope instead
                // (webexact only; native layouts keep their conventions).
                if st.borrow().prefs.layout == "webexact" {
                    let tok = ui2.get_editor_blur_token() + 1;
                    ui2.set_editor_blur_token(tok);
                }
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_note_double_clicked(move |id| {
            if let Ok(fid) = Uuid::parse_str(&id) {
                select_note(&st, &ui2, fid);
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_pin_toggled(move |id| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, nid) {
                    note.pinned = !note.pinned;
                    let kind = if note.pinned { "Pinned" } else { "Unpinned" };
                    let _ = update_from_state(&s, &note);
                    record_activity(&s, nid, kind);
                }
                drop(s);
                if st.borrow().current_id == Some(nid) {
                    ui2.set_editor_pinned({
                        let s = st.borrow();
                        get_from_state(&s, nid).map(|n| n.pinned).unwrap_or(false)
                    });
                }
                refresh_list(&st, &ui2);
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_card_archive(move |id| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                let was = {
                    let s = st.borrow();
                    get_from_state(&s, nid).map(|n| n.archived).unwrap_or(false)
                };
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, nid) {
                    note.archived = !note.archived;
                    let _ = update_from_state(&s, &note);
                    record_activity(&s, nid, if note.archived { "Archived" } else { "Unarchived" });
                }
                drop(s);
                show_toast_and_refresh(&st, &ui2, if was { "Unarchived" } else { "Archived" });
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_card_color_picked(move |id, idx| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                {
                    let s = st.borrow();
                    if let Some(mut note) = get_from_state(&s, nid) {
                        note.color = color_hex(idx);
                        let _ = update_from_state(&s, &note);
                    }
                }
                if st.borrow().current_id == Some(nid) {
                    ui2.set_current_note_color_index(idx);
                }
                refresh_list(&st, &ui2);
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_card_checklist_toggle(move |id, line| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                {
                    let s = st.borrow();
                    if let Some(mut note) = get_from_state(&s, nid) {
                        note.body = toggle_checklist_body(&note.body, line as usize);
                        let _ = update_from_state(&s, &note);
                    }
                }
                refresh_list(&st, &ui2);
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_card_export(move |id| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                let result = export_note_markdown_by_id(&st.borrow(), nid);
                match result {
                    Ok(()) => toast(&ui2, "Markdown exported"),
                    Err(e) => toast(&ui2, &e.to_string()),
                }
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_card_timestamps(move |id| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                let s = st.borrow();
                if let Some(note) = get_from_state(&s, nid) {
                    ui2.set_timestamps_title(shared(note.title.clone()));
                    ui2.set_timestamp_created(shared(note.created_at.with_timezone(&Local).format("%b %d, %Y · %I:%M %p").to_string()));
                    ui2.set_timestamp_edited(shared(note.updated_at.with_timezone(&Local).format("%b %d, %Y · %I:%M %p").to_string()));
                    let rows: Vec<SharedString> = activity_strings(&s, nid).into_iter().map(shared).collect();
                    ui2.set_timestamp_activity(ModelRc::new(VecModel::from(rows)));
                    ui2.set_timestamps_open(true);
                }
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_card_trash(move |id| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, nid) {
                    note.trashed = true;
                    let _ = update_from_state(&s, &note);
                    record_activity(&s, nid, "Moved to trash");
                }
                drop(s);
                show_toast_and_refresh(&st, &ui2, "Moved to Trash");
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_card_restore(move |id| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, nid) {
                    note.trashed = false;
                    let _ = update_from_state(&s, &note);
                    record_activity(&s, nid, "Restored");
                }
                drop(s);
                show_toast_and_refresh(&st, &ui2, "Restored");
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_card_delete_forever(move |id| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                let s = st.borrow();
                let _ = notes_store::delete_note_hard(&s.db, nid);
                drop(s);
                refresh_list(&st, &ui2);
                toast(&ui2, "Note deleted forever");
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_drag_reorder(move |id, target| {
            if std::env::var_os("YELLOD_NOTES_DEBUG").is_some() {
                eprintln!("[board] reorder id={} target={}", id, target);
            }
            if let Ok(nid) = Uuid::parse_str(&id) {
                if target >= 0 {
                    move_note_to_index(&st, &ui2, nid, target as usize);
                }
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_drag_finish(move || {
            let _ = &ui2;
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_toggle_pin_editor(move || {
            let id = st.borrow().current_id;
            if let Some(id) = id {
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, id) {
                    note.pinned = !note.pinned;
                    let new_state = note.pinned;
                    let _ = update_from_state(&s, &note);
                    record_activity(&s, id, if new_state { "Pinned" } else { "Unpinned" });
                    drop(s);
                    ui2.set_editor_pinned(new_state);
                    refresh_list(&st, &ui2);
                }
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_toggle_favorite_editor(move || {
            ui2.set_color_popover_open(false);
            let id = st.borrow().current_id;
            if let Some(id) = id {
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, id) {
                    note.favorite = !note.favorite;
                    let new_state = note.favorite;
                    let _ = update_from_state(&s, &note);
                    record_activity(&s, id, if new_state { "Favorited" } else { "Unfavorited" });
                    drop(s);
                    ui2.set_editor_favorite(new_state);
                    refresh_list(&st, &ui2);
                }
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_color_picked(move |idx: i32| {
            let id = st.borrow().current_id;
            if let Some(id) = id {
                {
                    let s = st.borrow();
                    if let Some(mut note) = get_from_state(&s, id) {
                        note.color = color_hex(idx);
                        let _ = update_from_state(&s, &note);
                    }
                }
                ui2.set_current_note_color_index(idx);
                ui2.set_color_popover_open(false);
                refresh_list(&st, &ui2);
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_archive_editor(move || {
            let id = st.borrow().current_id;
            if let Some(id) = id {
                let was_archived = {
                    let s = st.borrow();
                    get_from_state(&s, id).map(|n| n.archived).unwrap_or(false)
                };
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, id) {
                    note.archived = !note.archived;
                    let _ = update_from_state(&s, &note);
                    record_activity(&s, id, if note.archived { "Archived" } else { "Unarchived" });
                }
                drop(s);
                show_toast_and_refresh(&st, &ui2, if was_archived { "Unarchived" } else { "Archived" });
                // Web archive toggle clears the selection unconditionally
                // (notes.html:616-623) - not maybeDeselect's filtered-out test.
                // Native layouts keep maybeDeselect semantics.
                if st.borrow().prefs.layout == "webexact" {
                    force_deselect(&st, &ui2);
                } else {
                    deselect_after_leaving_view(&st, &ui2);
                }
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_trash_editor(move || {
            let id = st.borrow().current_id;
            if let Some(id) = id {
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, id) {
                    note.trashed = true;
                    let _ = update_from_state(&s, &note);
                    record_activity(&s, id, "Moved to trash");
                }
                drop(s);
                show_toast_and_refresh(&st, &ui2, "Moved to Trash");
                // Web trash toggle clears the selection unconditionally
                // (notes.html:632-639); native layouts keep maybeDeselect.
                if st.borrow().prefs.layout == "webexact" {
                    force_deselect(&st, &ui2);
                } else {
                    deselect_after_leaving_view(&st, &ui2);
                }
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_restore_editor(move || {
            let id = st.borrow().current_id;
            if let Some(id) = id {
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, id) {
                    note.trashed = false;
                    let _ = update_from_state(&s, &note);
                    record_activity(&s, id, "Restored");
                }
                drop(s);
                show_toast_and_refresh(&st, &ui2, "Restored");
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_delete_forever_confirmed(move || {
            let id = st.borrow().current_id;
            if let Some(id) = id {
                let s = st.borrow();
                let _ = notes_store::delete_note_hard(&s.db, id);
                drop(s);
                deselect_after_leaving_view(&st, &ui2);
                ui2.set_show_delete_forever(false);
                refresh_list(&st, &ui2);
                toast(&ui2, "Note deleted forever");
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_empty_trash_confirmed(move || {
            let s = st.borrow();
            if let Ok(notes) = notes_store::list_notes_with_key(&s.db, &notes_store::ListFilter {
                trashed: true,
                archived_any: true,
                ..Default::default()
            }, s.vault_key.as_ref()) {
                for n in notes {
                    let _ = notes_store::delete_note_hard(&s.db, n.id);
                }
            }
            drop(s);
            deselect_after_leaving_view(&st, &ui2);
            ui2.set_show_empty_trash(false);
            refresh_list(&st, &ui2);
            toast(&ui2, "Trash emptied");
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_copy_editor(move || {
            let id = st.borrow().current_id;
            if let Some(id) = id {
                let _ = id;
                {
                    // Webexact copies the save-synced CACHE (notes.html:627,
                    // synced only by saveCurrent at :496): edits <350ms old
                    // are NOT copied.  Native layouts copy the live fields.
                    // `(n.title ? n.title + '\n\n' : '') + n.body` - a
                    // whitespace-only title is truthy there and INCLUDED.
                    let (title, body) = if st.borrow().prefs.layout == "webexact" {
                        match get_from_state(&st.borrow(), id) {
                            Some(n) => (n.title, n.body),
                            None => (String::new(), String::new()),
                        }
                    } else {
                        (ui2.get_editor_title().to_string(), ui2.get_editor_body().to_string())
                    };
                    let text = if title.is_empty() {
                        body
                    } else {
                        format!("{}\n\n{}", title, body)
                    };
                    #[cfg(not(target_os = "android"))]
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        let _ = cb.set_text(text);
                    }
                    #[cfg(target_os = "android")]
                    let _ = text;
                    toast(&ui2, "Copied to clipboard");
                }
            }
        });
    }

    // ---------- editor content / debounce ----------
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_editor_content_changed(move || {
            editor_body_changed(&st, &ui2);
        });
    }

    // ---------- tags ----------
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_tag_added(move |raw| {
            let tag = raw.trim().trim_start_matches('#').to_string();
            if tag.is_empty() {
                return;
            }
            let tag_l = tag.to_lowercase();
            let id = st.borrow().current_id;
            if let Some(id) = id {
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, id) {
                    if !note.tags.iter().any(|t| t == &tag_l) {
                        note.tags.push(tag_l);
                        let _ = update_from_state(&s, &note);
                        let tok = ui2.get_tag_added_token() + 1;
                        ui2.set_tag_added_token(tok);
                        drop(s);
                        // refresh editor tag chips
                        let s = st.borrow();
                        if let Some(note) = get_from_state(&s, id) {
                            set_editor_tags_packed(&ui2, &note.tags);
                        }
                        drop(s);
                        refresh_list(&st, &ui2);
                    }
                }
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_tag_removed(move |tag| {
            let tag = tag.to_string();
            let id = st.borrow().current_id;
            if let Some(id) = id {
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, id) {
                    note.tags.retain(|t| t != &tag);
                    let _ = update_from_state(&s, &note);
                    // renderTags rebuilds the row on remove too (notes.html:536):
                    // the add input is destroyed and its focus drops to body.
                    let tok = ui2.get_tag_added_token() + 1;
                    ui2.set_tag_added_token(tok);
                    drop(s);
                    let s = st.borrow();
                    if let Some(note) = get_from_state(&s, id) {
                        set_editor_tags_packed(&ui2, &note.tags);
                    }
                    drop(s);
                    refresh_list(&st, &ui2);
                }
            }
        });
    }

    // ---------- folders ----------
    {
        let ui2 = ui.clone_strong();
        ui.on_new_folder(move || {
            ui2.set_new_folder_open(true);
            ui2.set_new_folder_name(SharedString::new());
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_create_folder(move |name| {
            let name = name.trim().to_string();
            if name.is_empty() {
                ui2.set_new_folder_open(false);
                return;
            }
            let folder = ycore::model::Folder::new(name);
            {
                let s = st.borrow();
                let _ = notes_store::create_folder(&s.db, &folder);
            }
            ui2.set_new_folder_open(false);
            ui2.set_new_folder_name(SharedString::new());
            refresh_list(&st, &ui2);
            toast(&ui2, "Folder created");
        });
    }

    {
        let ui2 = ui.clone_strong();
        ui.on_cancel_new_folder(move || {
            ui2.set_new_folder_open(false);
            ui2.set_new_folder_name(SharedString::new());
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_delete_folder(move |id| {
            if let Ok(fid) = Uuid::parse_str(&id) {
                let s = st.borrow();
                let _ = notes_store::delete_folder(&s.db, fid);
                drop(s);
                if st.borrow().active_folder == Some(fid) {
                    st.borrow_mut().active_folder = None;
                    ui2.set_active_folder(SharedString::new());
                }
                refresh_list(&st, &ui2);
                toast(&ui2, "Folder deleted (notes kept)");
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_assign_folder(move |id| {
            let id = id.to_string();
            let fid = if id.trim().is_empty() { None } else { Uuid::parse_str(&id).ok() };
            let nid = st.borrow().current_id;
            if let Some(nid) = nid {
                let s = st.borrow();
                if let Some(mut note) = get_from_state(&s, nid) {
                    note.folder_id = fid;
                    let _ = update_from_state(&s, &note);
                }
                drop(s);
                ui2.set_selected_folder_of_editor(id.into());
                ui2.set_folder_menu_open(false);
                refresh_list(&st, &ui2);
                toast(&ui2, if fid.is_some() { "Moved to folder" } else { "Removed from folder" });
            }
        });
    }

    // ---------- chrome ----------
    {
        let ui2 = ui.clone_strong();
        ui.on_toggle_sidebar(move || {
            ui2.set_sidebar_open(!ui2.get_sidebar_open());
            // The editor pane width just changed by the drawer (264px);
            // board-metrics never fires (list pane is fixed 400px), so
            // repack tags here or they keep the wrong budget (audit M-2).
            let cur_tags: Vec<String> = ui2.get_editor_tags().iter().map(|s| s.to_string()).collect();
            if !cur_tags.is_empty() || ui2.get_has_note() {
                // deferred one frame: sidebar_open binding must settle
                set_editor_tags_packed(&ui2, &cur_tags);
            }
        });
    }



    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_toggle_view_mode(move || {
            ui2.set_list_view(!ui2.get_list_view());
            refresh_list(&st, &ui2);
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_toggle_theme(move || {
            let now_dark = !ui2.get_dark();
            ui2.set_dark(now_dark);
            {
                let mut s = st.borrow_mut();
                s.dark = now_dark;
            }
            save_config(&st.borrow());
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_back_to_list(move || {
            flush_on_navigate(&st, &ui2);
            prune_empty_editor_note(&st);
            deselect_after_leaving_view(&st, &ui2);
            refresh_list(&st, &ui2);
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_refresh_masonry(move || {
            refresh_list(&st, &ui2);
        });
    }

    // ---------- layout / vault / settings ----------
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_layout_selected(move |idx: i32| {
            let layout = match idx { 1 => "notion", 2 => "obsidian", 3 => "neo", 4 => "graph", 5 => "web", 6 => "webexact", _ => "keep" };
            {
                let mut s = st.borrow_mut();
                s.prefs.layout = layout.to_string();
                // Switching INTO webexact forces the web's prefs at RUNTIME
                // (below, UI properties only): neither prefs nor state.dark
                // are mutated, so switching back out restores the user's
                // native settings instead of losing them to the save below.
                // The filter/partition paths already force sort/pinned-first
                // when layout==webexact regardless of stored prefs.
            }
            if idx == 6 {
                ui2.set_dark(true);
                ui2.set_sort_setting(0);
                ui2.set_pinned_first(true);
                ui2.set_show_dates(true);
                // Native editor modes do not exist in the web textarea:
                // find bar / checklist UI / read mode all reset (a find bar
                // opened in a native layout must not survive into webexact).
                ui2.set_editor_find_open(false);
                ui2.set_editor_checklist_mode(false);
                ui2.set_editor_mode(0);
                ui2.set_editor_more_popover_open(false);
                ui2.set_modal_showing(false);
                ui2.set_timestamps_open(false);
                ui2.set_doodle_open(false);
                ui2.set_image_preview_open(false);
                ui2.set_show_markdown_guide(false);
                ui2.set_new_folder_open(false);
            } else {
                // Switching OUT restores the stored native UI prefs now, not
                // only at restart (they were overridden while in webexact).
                let (dark_now, sort_now, pinned_now, dates_now) = {
                    let s = st.borrow();
                    (s.dark, s.prefs.sort_index(), s.prefs.pinned_first, s.prefs.show_dates)
                };
                ui2.set_dark(dark_now);
                ui2.set_sort_setting(sort_now);
                ui2.set_pinned_first(pinned_now);
                ui2.set_show_dates(dates_now);
            }
            ui2.set_layout_style(idx);
            ui2.set_neo(idx == 3);
            // Layout switches resize the editor pane (modal/split/compact):
            // repack tags for the new budget.
            {
                let cur_tags: Vec<String> = ui2.get_editor_tags().iter().map(|s| s.to_string()).collect();
                if !cur_tags.is_empty() || ui2.get_has_note() {
                    set_editor_tags_packed(&ui2, &cur_tags);
                }
            }
            if idx == 6 {
                if let Some(cur) = st.borrow().current_id {
                    if let Some(note) = get_from_state(&st.borrow(), cur) {
                        ui2.set_editor_body_height(editor_body_height_px(&note.body, editor_text_width(&ui2), true));
                    }
                }
            }
            save_config(&st.borrow());
            refresh_list(&st, &ui2);
            if idx == 2 { refresh_vault(&st, &ui2); }
            if idx == 4 { refresh_graph(&st, &ui2); }
            toast(&ui2, match idx { 1 => "Notion layout", 2 => "Obsidian layout", 3 => "Neomorph layout", 4 => "3D graph layout", 5 => "Web split layout", 6 => "Web exact layout", _ => "Keep layout" });
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        // ---------- app lock (web login gate) ----------
        {
            let ui2 = ui.clone_strong();
            let st = state.clone();
            ui.on_app_sign_in(move || {
                let user = ui2.get_app_login_user().trim().to_string();
                let pass = ui2.get_app_login_pass().to_string();
                if ui2.get_app_login_error() != "" {
                    ui2.set_app_login_error(SharedString::new());
                }
                let s = st.borrow();
                let ok = user == "admin"
                    && app_lock_ok(&pass, &s.prefs.app_lock_salt, &s.prefs.app_lock_verifier);
                if std::env::var_os("YELLOD_NOTES_DEBUG").is_some() {
                    eprintln!("[applock] sign-in user={} pass_len={} salt_len={} verifier_len={} ok={}",
                        user, pass.len(), s.prefs.app_lock_salt.len(), s.prefs.app_lock_verifier.len(), ok);
                }
                drop(s);
                if ok {
                    ui2.set_app_login_error(SharedString::new());
                    // Password NOT cleared: the web never assigns password.value
                    // (notes.html:264-278), so it survives into the next logout.
                    ui2.set_app_locked(false);
                    ui2.set_login_first_mount(false);
                    // Web boot() after sign-in hides the editor pane and shows
                    // the empty editor even though selectedId persists
                    // (notes.html:658-665).  Mirror it in webexact only:
                    // selected-id (card ring) stays, has-note goes false.
                    if st.borrow().prefs.layout == "webexact" {
                        ui2.set_has_note(false);
                    }
                    let mut s = st.borrow_mut();
                    if !s.vault_cfg.enabled {
                        let _ = unlock_and_seed(&mut s);
                    }
                    drop(s);
                    refresh_list(&st, &ui2);
                    if st.borrow().prefs.layout == "obsidian" {
                        refresh_vault(&st, &ui2);
                    }
                    if st.borrow().prefs.layout == "graph" {
                        refresh_graph(&st, &ui2);
                    }
                    if std::env::var("YELLOD_NOTES_OPEN_LAST").map(|v| v != "0").unwrap_or(true) && st.borrow().prefs.layout != "webexact" {
                        let s2 = st.borrow();
                        if !s2.vault_cfg.enabled {
                            if let Ok(first) = notes_store::list_notes_with_key(
                                &s2.db,
                                &notes_store::ListFilter::default(),
                                s2.vault_key.as_ref(),
                            ) {
                                if let Some(first) = first.first() {
                                    let id = first.id;
                                    drop(s2);
                                    select_note(&st, &ui2, id);
                                }
                            }
                        }
                    }
                } else {
                    ui2.set_app_login_error(shared("Invalid credentials".to_string()));
                }
            });
        }
        {
            let ui2 = ui.clone_strong();
            ui.on_app_forgot_password(move || {
                ui2.set_app_login_error(shared(
                    "There is no recovery for the app lock. Reset it from an unlocked settings session, or start with a fresh data directory.".to_string(),
                ));
            });
        }
        {
            // The login card's password caret sits after the dots, and the dots
            // advance 5.46 CSS px each on the deployed app. Slint has no string
            // length, so Rust builds both the mask and the caret's offset.
            let ui2 = ui.clone_strong();
            ui.on_app_login_pass_changed(move || {
                let pw = ui2.get_app_login_pass();
                let n = pw.chars().count();
                let off = n as f32 * 5.46;
                ui2.set_app_login_pass_caret_off((off * 1000.0).round() / 1000.0);
            });
        }
        {
            let ui2 = ui.clone_strong();
            let st = state.clone();
            ui.on_app_lock_set(move |password: SharedString, confirm: SharedString| {
                let pw = password.to_string();
                if pw.len() < 4 {
                    ui2.set_settings_security_error(shared("Use at least 4 characters".to_string()));
                    return;
                }
                if confirm.as_str() != pw {
                    ui2.set_settings_security_error(shared("Passwords do not match".to_string()));
                    return;
                }
                let (salt, verifier) = new_app_lock(&pw);
                st.borrow_mut().prefs.app_lock_salt = salt;
                st.borrow_mut().prefs.app_lock_verifier = verifier;
                save_config(&st.borrow());
                ui2.set_app_lock_enabled(true);
                ui2.set_settings_app_lock_password(SharedString::new());
                ui2.set_settings_app_lock_confirm(SharedString::new());
                ui2.set_settings_security_error(SharedString::new());
                toast(&ui2, "App lock on - sign-in required at startup");
            });
        }
        {
            let ui2 = ui.clone_strong();
            let st = state.clone();
            ui.on_app_lock_clear(move |current: SharedString| {
                let s = st.borrow();
                let ok = app_lock_ok(
                    current.as_ref(),
                    &s.prefs.app_lock_salt,
                    &s.prefs.app_lock_verifier,
                );
                drop(s);
                if !ok {
                    ui2.set_settings_security_error(shared("Current password is incorrect".to_string()));
                    return;
                }
                st.borrow_mut().prefs.app_lock_salt = String::new();
                st.borrow_mut().prefs.app_lock_verifier = String::new();
                save_config(&st.borrow());
                ui2.set_app_lock_enabled(false);
                ui2.set_settings_security_error(SharedString::new());
                toast(&ui2, "App lock off");
            });
        }
        {
            let ui2 = ui.clone_strong();
            let st = state.clone();
            ui.on_app_lock_now(move || {
                // web logoutBtn: POST /api/auth/logout then showLogin().
                // showLogin() does NOT clear the typed password or a previous
                // error (notes.html:261) - neither does this.  Pending edits
                // are not flushed on logout in the web either.
                flush_on_navigate(&st, &ui2);
                if !ui2.get_app_lock_enabled() {
                    toast(&ui2, "Set an app lock in Settings to require sign-in");
                    return;
                }
                ui2.set_app_locked(true);
            });
        }

        ui.on_vault_unlock(move || {
            let password: String = ui2.get_vault_password().into();
            let result = {
                let s = st.borrow();
                crypto::unlock(&password, &s.vault_cfg)
            };
            match result {
                Ok(key) => {
                    {
                        let mut s = st.borrow_mut();
                        s.vault_key = Some(key);
                        s.vault_mismatch = false;
                    }
                    ui2.set_vault_unlocked(true);
                    ui2.set_vault_password(SharedString::new());
                    ui2.set_vault_error(SharedString::new());
                    {
                        let mut s = st.borrow_mut();
                        let _ = unlock_and_seed(&mut s);
                    }
                    refresh_list(&st, &ui2);
                    set_settings_stats(&st, &ui2);
                    let first = {
                        let s = st.borrow();
                        notes_store::list_notes_with_key(&s.db, &s.list_filter(), s.vault_key.as_ref()).ok().and_then(|v| v.first().map(|n| n.id))
                    };
                    if st.borrow().prefs.layout != "webexact" {
                        if let Some(id) = first { select_note(&st, &ui2, id); }
                    }
                    if ui2.get_layout_style() == 2 { refresh_vault(&st, &ui2); }
                    if ui2.get_layout_style() == 4 { refresh_graph(&st, &ui2); }
                    toast(&ui2, "Vault unlocked");
                }
                Err(_) => {
                    ui2.set_vault_error(shared("Wrong password".to_string()));
                }
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        ui.on_vault_create_from_unlock(move || {
            ui2.set_vault_error(shared("Create the vault from Settings → Security.".to_string()));
        });
    }

    {
        let ui2 = ui.clone_strong();
        ui.on_vault_forgot(move || {
            ui2.set_vault_error(shared("There is no server-side recovery. Reset the password from an unlocked settings session, or the encrypted data cannot be opened.".to_string()));
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_lock_now(move || lock_vault(&st, &ui2));
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_create_vault(move |password, confirm| {
            if password != confirm {
                ui2.set_settings_security_error(shared("Passwords do not match.".to_string()));
                return;
            }
            let result = {
                let mut s = st.borrow_mut();
                enable_vault(&mut s, &password)
            };
            match result {
                Ok(()) => {
                    ui2.set_vault_enabled(true);
                    ui2.set_settings_security_error(SharedString::new());
                    ui2.set_settings_security_mode(0);
                    ui2.set_settings_new_password(SharedString::new());
                    ui2.set_settings_confirm_password(SharedString::new());
                    ui2.set_settings_current_password(SharedString::new());
                    ui2.set_settings_reset_acknowledged(false);
                    save_config(&st.borrow());
                    {
                        let mut s = st.borrow_mut();
                        let _ = unlock_and_seed(&mut s);
                    }
                    set_settings_stats(&st, &ui2);
                    refresh_list(&st, &ui2);
                    if ui2.get_layout_style() == 4 { refresh_graph(&st, &ui2); }
                    toast(&ui2, "Vault created and notes encrypted");
                }
                Err(e) => ui2.set_settings_security_error(shared(e.to_string())),
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        ui.on_password_edited(move || {
            let pw: String = ui2.get_settings_new_password().into();
            let n = pw.chars().count();
            let has_letter = pw.chars().any(|c| c.is_alphabetic());
            let has_digit = pw.chars().any(|c| c.is_ascii_digit());
            let strength = match n {
                0 => 0,
                1..=7 => 1,
                8..=11 => if has_digit || has_letter { 2 } else { 1 },
                12..=15 => if has_digit && has_letter { 3 } else { 2 },
                _ => if has_digit && has_letter { 4 } else { 3 },
            };
            ui2.set_settings_password_strength(strength);
            ui2.set_settings_security_error(SharedString::new());
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_change_password(move |current, new_password| {
            let confirm: String = ui2.get_settings_confirm_password().into();
            if new_password != confirm {
                ui2.set_settings_security_error(shared("Passwords do not match.".to_string()));
                return;
            }
            let result = {
                let mut s = st.borrow_mut();
                change_vault_password(&mut s, &current, &new_password, true)
            };
            match result {
                Ok(()) => {
                    ui2.set_settings_security_error(SharedString::new());
                    ui2.set_settings_security_mode(0);
                    ui2.set_settings_new_password(SharedString::new());
                    ui2.set_settings_confirm_password(SharedString::new());
                    ui2.set_settings_current_password(SharedString::new());
                    ui2.set_settings_reset_acknowledged(false);
                    save_config(&st.borrow());
                    set_settings_stats(&st, &ui2);
                    refresh_list(&st, &ui2);
                    toast(&ui2, "Vault password changed");
                }
                Err(e) => ui2.set_settings_security_error(shared(e.to_string())),
            }
        });
    }

    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_reset_password(move |new_password, confirm, acknowledged| {
            if !acknowledged {
                ui2.set_settings_security_error(shared("Confirm that other devices will lose access.".to_string()));
                return;
            }
            if new_password != confirm {
                ui2.set_settings_security_error(shared("Passwords do not match.".to_string()));
                return;
            }
            let result = {
                let mut s = st.borrow_mut();
                change_vault_password(&mut s, "", &new_password, false)
            };
            match result {
                Ok(()) => {
                    ui2.set_settings_security_error(SharedString::new());
                    ui2.set_settings_security_mode(0);
                    ui2.set_settings_new_password(SharedString::new());
                    ui2.set_settings_confirm_password(SharedString::new());
                    ui2.set_settings_current_password(SharedString::new());
                    ui2.set_settings_reset_acknowledged(false);
                    save_config(&st.borrow());
                    set_settings_stats(&st, &ui2);
                    refresh_list(&st, &ui2);
                    toast(&ui2, "Vault password reset");
                }
                Err(e) => ui2.set_settings_security_error(shared(e.to_string())),
            }
        });
    }

    // ---------- composer ----------
    {
        let ui2 = ui.clone_strong();
        ui.on_composer_open_requested(move || ui2.set_composer_open(true));
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_composer_close_requested(move || {
            let id = {
                let mut s = st.borrow_mut();
                create_note_from_composer(&mut s, &ui2)
            };
            st.borrow_mut().pending_note_images.clear();
            reset_composer(&ui2);
            refresh_list(&st, &ui2);
            if st.borrow().prefs.layout == "graph" { refresh_graph(&st, &ui2); }
            if let Some(id) = id { select_note(&st, &ui2, id); }
            set_settings_stats(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_composer_content_changed(move || composer_body_changed(&st, &ui2));
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_composer_toggle_pin(move || ui2.set_composer_pinned(!ui2.get_composer_pinned()));
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_composer_color_picked(move |idx| {
            ui2.set_composer_color_index(idx);
            ui2.set_composer_color_popover_open(false);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_composer_image_requested(move || {
            let Some(paths) = pick_image_files() else { return };
            let mut added = 0;
            let mut failed = 0;
            for path in paths {
                match read_image_file(&path, Uuid::nil()) {
                    Ok(image) => { st.borrow_mut().pending_note_images.push(image); added += 1; }
                    Err(_) => failed += 1,
                }
            }
            set_pending_images_ui(&st.borrow(), &ui2);
            ui2.set_composer_open(true);
            toast(&ui2, &format!("Attached {added} image{}{}", if added == 1 { "" } else { "s" }, if failed > 0 { " (some skipped)" } else { "" }));
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_composer_draw_requested(move || {
            {
                let mut s = st.borrow_mut();
                s.doodle_context = 1;
                s.doodle_strokes.clear();
            }
            refresh_doodle_ui(&st.borrow(), &ui2);
            ui2.set_doodle_open(true);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_composer_checklist_toggle(move || {
            let next = !ui2.get_composer_checklist_mode();
            let cbody: String = ui2.get_composer_body().into();
            let converted = if next { to_task_lines(&cbody) } else { from_task_lines(&cbody) };
            if converted != cbody {
                ui2.set_composer_body(converted.into());
            }
            ui2.set_composer_checklist_mode(next);
            composer_body_changed(&st, &ui2);
            ui2.set_composer_preview_mode(false);
            if next { composer_body_changed(&st, &ui2); }
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_composer_preview_toggle(move || {
            let next = !ui2.get_composer_preview_mode();
            ui2.set_composer_preview_mode(next);
            ui2.set_composer_checklist_mode(false);
            if next {
                let body: String = ui2.get_composer_body().into();
                ui2.set_composer_preview_styled(styled_markdown(&body));
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_composer_checklist_add(move |text| {
            let text = text.trim().to_string();
            if text.is_empty() { return; }
            let mut body: String = ui2.get_composer_body().into();
            if !body.is_empty() && !body.ends_with('\n') { body.push('\n'); }
            body.push_str("- [ ] ");
            body.push_str(&text);
            ui2.set_composer_body(body.into());
            composer_body_changed(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_composer_checklist_toggle_item(move |line| {
            let body: String = ui2.get_composer_body().into();
            ui2.set_composer_body(toggle_checklist_body(&body, line as usize).into());
            composer_body_changed(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_composer_checklist_edit_item(move |line, text| {
            let body: String = ui2.get_composer_body().into();
            let line_idx = line as usize;
            let original = body.lines().nth(line_idx).unwrap_or("");
            let prefix = if original.contains("[x]") || original.contains("[X]") { "- [x] " } else { "- [ ] " };
            let updated = format!("{prefix}{}", text.trim());
            ui2.set_composer_body(replace_line(&body, line_idx, updated).into());
            composer_body_changed(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_composer_checklist_remove_item(move |line| {
            let body: String = ui2.get_composer_body().into();
            ui2.set_composer_body(delete_line_body(&body, line as usize).into());
            composer_body_changed(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_composer_remove_pending_image(move |id| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                st.borrow_mut().pending_note_images.retain(|i| i.meta.id != nid);
                set_pending_images_ui(&st.borrow(), &ui2);
            }
        });
    }

    // ---------- images / checklist ----------
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_attach_images(move || {
            if st.borrow().vault_cfg.enabled && st.borrow().vault_key.is_none() { return; }
            // Open the picker first; create the note only if the user actually picks files.
            let Some(paths) = pick_image_files() else { return };
            if paths.is_empty() { return; }
            let id = st.borrow().current_id.unwrap_or_else(|| {
                let mut note = ycore::model::Note::new("", "");
                note.encrypted = st.borrow().vault_cfg.enabled;
                let id = note.id;
                let s = st.borrow();
                let _ = create_from_state(&s, &note);
                id
            });
            let mut added = 0;
            let mut failed = 0;
            for path in paths {
                match read_image_file(&path, id) {
                    Ok(image) => {
                        let key = st.borrow().vault_key.clone();
                        if notes_store::create_image(&st.borrow().db, &image, key.as_ref()).is_ok() { added += 1; } else { failed += 1; }
                    }
                    Err(_) => failed += 1,
                }
            }
            load_note_images(&st, &ui2, id);
            refresh_list(&st, &ui2);
            toast(&ui2, &format!("Attached {added} image{}{}", if added == 1 { "" } else { "s" }, if failed > 0 { " (some skipped)" } else { "" }));
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_draw_editor(move || {
            {
                let mut s = st.borrow_mut();
                s.doodle_context = 0;
                s.doodle_strokes.clear();
            }
            refresh_doodle_ui(&st.borrow(), &ui2);
            ui2.set_doodle_open(true);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_image_preview(move |id| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                let s = st.borrow();
                if let Ok(Some(image)) = notes_store::get_image(&s.db, nid, s.vault_key.as_ref()) {
                    if let Some(img) = decode_image_bytes(&image.bytes, None) {
                        ui2.set_image_preview_image(img);
                        ui2.set_image_preview_id(id);
                        ui2.set_image_preview_name(image.meta.name.into());
                        ui2.set_image_preview_size(format_bytes(image.meta.size).into());
                        ui2.set_image_preview_open(true);
                    }
                }
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_image_delete(move |id| {
            if let Ok(nid) = Uuid::parse_str(&id) {
                let s = st.borrow();
                let _ = notes_store::delete_image(&s.db, nid);
                if let Some(note_id) = s.current_id {
                    drop(s);
                    load_note_images(&st, &ui2, note_id);
                }
                refresh_list(&st, &ui2);
                toast(&ui2, "Image deleted");
            }
        });
    }
    {
        let st = state.clone();
        ui.on_image_download(move |id| {
            let Ok(nid) = Uuid::parse_str(&id) else { return };
            let s = st.borrow();
            let Some(image) = notes_store::get_image(&s.db, nid, s.vault_key.as_ref()).ok().flatten() else { return };
            let Some(path) = rfd::FileDialog::new().set_file_name(&image.meta.name).save_file() else { return };
            let _ = std::fs::write(path, image.bytes);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_image_download_preview(move || {
            let id = ui2.get_image_preview_id().to_string();
            let Ok(nid) = Uuid::parse_str(&id) else { return };
            let s = st.borrow();
            let Some(image) = notes_store::get_image(&s.db, nid, s.vault_key.as_ref()).ok().flatten() else { return };
            let Some(path) = rfd::FileDialog::new().set_file_name(&image.meta.name).save_file() else { return };
            let _ = std::fs::write(path, image.bytes);
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_close_image_preview(move || {
            ui2.set_image_preview_open(false);
            ui2.set_image_preview_id(SharedString::new());
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_checklist_toggle(move || {
            let on = !ui2.get_editor_checklist_mode();
            let body: String = ui2.get_editor_body().into();
            let converted = if on { to_task_lines(&body) } else { from_task_lines(&body) };
            if converted != body {
                ui2.set_editor_body(converted.into());
            }
            ui2.set_editor_checklist_mode(on);
            refresh_editor_after_body_edit(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_checklist_add(move |text| {
            let text = text.trim().to_string();
            if text.is_empty() { return; }
            let mut body: String = ui2.get_editor_body().into();
            if !body.is_empty() && !body.ends_with('\n') { body.push('\n'); }
            body.push_str("- [ ] ");
            body.push_str(&text);
            ui2.set_editor_body(body.into());
            refresh_editor_after_body_edit(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_checklist_toggle_item(move |line| {
            let body: String = ui2.get_editor_body().into();
            ui2.set_editor_body(toggle_checklist_body(&body, line as usize).into());
            refresh_editor_after_body_edit(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_checklist_edit_item(move |line, text| {
            let body: String = ui2.get_editor_body().into();
            let line_idx = line as usize;
            let original = body.lines().nth(line_idx).unwrap_or("");
            let prefix = if original.contains("[x]") || original.contains("[X]") { "- [x] " } else { "- [ ] " };
            ui2.set_editor_body(replace_line(&body, line_idx, format!("{prefix}{}", text.trim())).into());
            refresh_editor_after_body_edit(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_checklist_remove_item(move |line| {
            let body: String = ui2.get_editor_body().into();
            ui2.set_editor_body(delete_line_body(&body, line as usize).into());
            refresh_editor_after_body_edit(&st, &ui2);
        });
    }

    // ---------- links / find ----------
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_link_clicked(move |title| {
            let s = st.borrow();
            let key = s.vault_key.clone();
            let title_lc = title.trim().to_lowercase();
            let found = notes_store::list_notes_with_key(&s.db, &s.list_filter(), key.as_ref())
                .unwrap_or_default()
                .into_iter()
                .find(|n| n.title.trim().eq_ignore_ascii_case(&title_lc))
                .map(|n| n.id);
            drop(s);
            if let Some(id) = found { select_note(&st, &ui2, id); } else { toast(&ui2, "Linked note not found"); }
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_find_changed(move || {
            let query: String = ui2.get_editor_find_query().into();
            if ui2.get_editor_checklist_mode() {
                let matches = find_checklist_matches(&ui2, &query);
                ui2.set_editor_find_count(matches.len() as i32);
                ui2.set_editor_find_index(0);
                ui2.set_editor_find_item(matches.first().map(|(i, _)| *i).unwrap_or(-1));
            } else {
                let body: String = ui2.get_editor_body().into();
                let matches = find_matches(&body, &query);
                let count = matches.len() as i32;
                ui2.set_editor_find_count(count);
                ui2.set_editor_find_index(0);
                ui2.set_editor_find_item(-1);
                if let Some(offset) = matches.first().copied() {
                    set_find_selection(&ui2, offset, query.len());
                }
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_find_next(move || {
            let query: String = ui2.get_editor_find_query().into();
            if ui2.get_editor_checklist_mode() {
                let matches = find_checklist_matches(&ui2, &query);
                let count = matches.len() as i32;
                if count > 0 {
                    let idx = (ui2.get_editor_find_index() + 1).rem_euclid(count);
                    ui2.set_editor_find_index(idx);
                    if let Some((item, _)) = matches.get(idx as usize) {
                        ui2.set_editor_find_item(*item);
                    }
                }
            } else {
                let body: String = ui2.get_editor_body().into();
                let matches = find_matches(&body, &query);
                let count = matches.len() as i32;
                if count > 0 {
                    let idx = (ui2.get_editor_find_index() + 1).rem_euclid(count);
                    ui2.set_editor_find_index(idx);
                    if let Some(offset) = matches.get(idx as usize).copied() {
                        set_find_selection(&ui2, offset, query.len());
                    }
                }
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_find_previous(move || {
            let query: String = ui2.get_editor_find_query().into();
            if ui2.get_editor_checklist_mode() {
                let matches = find_checklist_matches(&ui2, &query);
                let count = matches.len() as i32;
                if count > 0 {
                    let idx = (ui2.get_editor_find_index() - 1).rem_euclid(count);
                    ui2.set_editor_find_index(idx);
                    if let Some((item, _)) = matches.get(idx as usize) {
                        ui2.set_editor_find_item(*item);
                    }
                }
            } else {
                let body: String = ui2.get_editor_body().into();
                let matches = find_matches(&body, &query);
                let count = matches.len() as i32;
                if count > 0 {
                    let idx = (ui2.get_editor_find_index() - 1).rem_euclid(count);
                    ui2.set_editor_find_index(idx);
                    if let Some(offset) = matches.get(idx as usize).copied() {
                        set_find_selection(&ui2, offset, query.len());
                    }
                }
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_close_find(move || {
            ui2.set_editor_find_open(false);
            ui2.set_editor_find_query(SharedString::new());
            ui2.set_editor_find_count(0);
            ui2.set_editor_find_index(0);
            ui2.set_editor_find_item(-1);
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_open_link(move || {
            let body: String = ui2.get_editor_body().into();
            let cursor = (ui2.get_editor_body_cursor_position() as usize).min(body.len());
            // Expand to the whitespace-delimited token under the caret.
            let mut start = cursor;
            while start > 0 && !body[..start].ends_with(char::is_whitespace) {
                start -= body[..start].chars().next_back().map(|c| c.len_utf8()).unwrap_or(1);
                if body[..start].ends_with(char::is_whitespace) { break; }
            }
            let mut end = cursor;
            while end < body.len()
                && !body[end..].starts_with(char::is_whitespace)
            {
                end += body[end..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            }
            let token = &body[start..end];
            let url = if token.starts_with("http://") || token.starts_with("https://") {
                Some(token.to_string())
            } else if token.starts_with("www.") {
                Some(format!("https://{token}"))
            } else {
                None
            };
            if let Some(u) = url {
                let _ = std::process::Command::new("xdg-open").arg(&u).spawn();
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_suggestion_picked(move |title| {
            let body: String = ui2.get_editor_body().into();
            ui2.set_editor_body(replace_trailing_wiki(&body, &title).into());
            ui2.set_editor_suggestions_visible(false);
            refresh_editor_after_body_edit(&st, &ui2);
        });
    }

    // ---------- vault view ----------
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_vault_filter_changed(move |_| refresh_vault(&st, &ui2));
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_vault_note_selected(move |id| {
            if let Ok(nid) = Uuid::parse_str(&id) { apply_vault_selection(&st, &ui2, nid); }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_vault_new_note(move || {
            let mut note = ycore::model::Note::new("", "");
            note.encrypted = st.borrow().vault_cfg.enabled;
            let id = note.id;
            let s = st.borrow();
            let _ = create_from_state(&s, &note);
            drop(s);
            apply_vault_selection(&st, &ui2, id);
            refresh_list(&st, &ui2);
            refresh_graph(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_vault_pin_toggled(move || {
            let id = st.borrow().current_id;
            let Some(id) = id else { return };
            let s = st.borrow();
            if let Some(mut note) = get_from_state(&s, id) {
                note.pinned = !note.pinned;
                let new_state = note.pinned;
                let _ = update_from_state(&s, &note);
                drop(s);
                ui2.set_vault_pinned(new_state);
                ui2.set_editor_pinned(new_state);
                refresh_list(&st, &ui2);
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_vault_edit_source(move || {
            let next = !ui2.get_vault_source_mode();
            ui2.set_vault_source_mode(next);
            if next {
                let current = st.borrow().current_id;
                if let Some(id) = current {
                    let s = st.borrow();
                    if let Some(note) = get_from_state(&s, id) { ui2.set_vault_source(note.body.clone().into()); }
                }
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_vault_source_edited(move || {
            let body: String = ui2.get_vault_source().into();
            let Some(id) = st.borrow().current_id else { return };
            let s = st.borrow();
            if let Some(mut note) = get_from_state(&s, id) {
                note.body = body;
                let _ = update_from_state(&s, &note);
            }
            drop(s);
            ui2.set_vault_markdown(styled_markdown(ui2.get_vault_source().as_str()));
            refresh_list(&st, &ui2);
            refresh_graph(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_vault_open(move || {
            let current = st.borrow().current_id;
            if std::env::var_os("YELLOD_NOTES_DEBUG").is_some() {
                eprintln!("[vault] open-note current_id={:?}", current);
            }
            if let Some(id) = current {
                select_note(&st, &ui2, id);
            } else if std::env::var_os("YELLOD_NOTES_DEBUG").is_some() {
                eprintln!("[vault] open-note: no current_id");
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_vault_title_edited(move |title| {
            let Some(id) = st.borrow().current_id else { return };
            let s = st.borrow();
            if let Some(mut note) = get_from_state(&s, id) {
                note.title = title.to_string();
                let _ = update_from_state(&s, &note);
            }
            drop(s);
            refresh_list(&st, &ui2);
            refresh_graph(&st, &ui2);
        });
    }

    // ---------- graph ----------
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_graph_tick(move || {
            // The timer only runs while graph-interacting is set, so a tick is
            // always a redraw of an in-flight drag/rotate (no idle spinning).
            refresh_graph(&st, &ui2);
        });
    }
    {
        let st = state.clone();
        let ui2x = ui.clone_strong();
        ui.on_graph_pointer_down(move |x, y, _alt| {
            ui2x.set_graph_interacting(true);
            let hit = graph_hit(&st, x, y);
            let mut s = st.borrow_mut();
            match hit {
                Some(id) => {
                    s.graph_drag = Some((id, x, y));
                    s.graph_press = Some((Some(id), x, y));
                }
                None => {
                    s.graph_rotate = Some((x, y));
                    s.graph_press = Some((None, x, y));
                }
            }
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_graph_pointer_move(move |x, y, _alt| {
            let mut needs_refresh = false;
            let drag = st.borrow().graph_drag;
            if let Some((id, _last_x, _last_y)) = drag {
                let screen = {
                    let s = st.borrow();
                    s.graph_screen_positions.iter().find(|p| p.0 == id).copied()
                };
                {
                    let mut s = st.borrow_mut();
                    s.graph_drag = Some((id, x, y));
                    let zoom = s.graph_zoom.max(0.35);
                    if let (Some(pos), Some((_, screen_x, screen_y, _))) = (s.graph_positions.get_mut(&id), screen) {
                        pos.x += (x - screen_x) * 0.0038 / zoom;
                        pos.y += (y - screen_y) * 0.0038 / zoom;
                    }
                }
                needs_refresh = true;
            } else if let Some(rotate) = st.borrow().graph_rotate {
                let (last_x, last_y) = rotate;
                {
                    let mut s = st.borrow_mut();
                    let dx = x - last_x;
                    let dy = y - last_y;
                    s.graph_yaw += dx * 0.0085;
                    s.graph_pitch = (s.graph_pitch + dy * 0.0085).clamp(-1.2, 1.2);
                    s.graph_rotate = Some((x, y));
                    needs_refresh = true;
                }
            }
            if needs_refresh { refresh_graph(&st, &ui2); }
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_graph_pointer_up(move |x, y, alt| {
            ui2.set_graph_interacting(false);
            let press = st.borrow_mut().graph_press.take();
            let dragged = st.borrow_mut().graph_drag.take().map(|d| d.0);
            st.borrow_mut().graph_rotate = None;
            let moved = press.map(|(_, sx, sy)| (x - sx).hypot(y - sy)).unwrap_or(999.0);
            match dragged {
                Some(id) => {
                    let target = if moved > 5.0 {
                        graph_hit(&st, x, y).filter(|hit| *hit != id)
                    } else { None };
                    if moved <= 5.0 {
                        let now = std::time::Instant::now();
                        let double = st.borrow().graph_last_click.map(|(last_id, last_time)| last_id == id && now.duration_since(last_time).as_millis() < 350).unwrap_or(false);
                        if double {
                            st.borrow_mut().graph_selected = Some(id);
                            select_note(&st, &ui2, id);
                        } else {
                            st.borrow_mut().graph_selected = Some(id);
                            st.borrow_mut().graph_last_click = Some((id, now));
                        }
                    } else if let Some(target_id) = target {
                        let target_title = {
                            let s = st.borrow();
                            get_from_state(&s, target_id).map(|n| n.title).unwrap_or_default()
                        };
                        if !target_title.trim().is_empty() {
                            let s = st.borrow();
                            if let Some(mut note) = get_from_state(&s, id) {
                                note.body = append_wiki_link(&note.body, target_title.trim());
                                let _ = update_from_state(&s, &note);
                            }
                            drop(s);
                            toast(&ui2, &format!("Linked to {target_title}"));
                            refresh_list(&st, &ui2);
                        }
                    } else if alt {
                        let s = st.borrow();
                        if let Some(mut note) = get_from_state(&s, id) {
                            note.body = remove_wiki_links(&note.body);
                            let _ = update_from_state(&s, &note);
                        }
                        drop(s);
                        toast(&ui2, "All links removed");
                        refresh_list(&st, &ui2);
                    }
                    st.borrow_mut().graph_selected = Some(id);
                }
                None => {
                    if alt && moved > 5.0 {
                        if let Some(id) = st.borrow().graph_selected {
                            let s = st.borrow();
                            if let Some(mut note) = get_from_state(&s, id) {
                                note.body = remove_wiki_links(&note.body);
                                let _ = update_from_state(&s, &note);
                            }
                            drop(s);
                            toast(&ui2, "All links removed");
                            refresh_list(&st, &ui2);
                        }
                    }
                }
            }
            refresh_graph(&st, &ui2);
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_graph_wheel(move |delta, _alt| {
            {
                let mut s = st.borrow_mut();
                s.graph_zoom = (s.graph_zoom * if delta < 0.0 { 1.10 } else { 0.90 }).clamp(0.35, 3.0);
            }
            refresh_graph(&st, &ui2);
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_graph_relabel(move || {
            {
                let mut s = st.borrow_mut();
                s.graph_positions.clear();
            }
            refresh_graph(&st, &ui2);
            toast(&ui2, "Graph re-laid out");
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_graph_close_selection(move || {
            st.borrow_mut().graph_selected = None;
            refresh_graph(&st, &ui2);
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_graph_open_note(move || {
            let id = st.borrow().graph_selected;
            if let Some(id) = id { select_note(&st, &ui2, id); }
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_graph_unlink_all(move || {
            let id = st.borrow().graph_selected;
            let Some(id) = id else { return };
            let s = st.borrow();
            if let Some(mut note) = get_from_state(&s, id) {
                note.body = remove_wiki_links(&note.body);
                let _ = update_from_state(&s, &note);
            }
            drop(s);
            refresh_list(&st, &ui2);
            refresh_graph(&st, &ui2);
            toast(&ui2, "All links removed");
        });
    }

    // ---------- doodle ----------
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_doodle_draw_down(move |x, y, _shift| {
            let color: String = {
                let c = ui2.get_doodle_pen_color();
                let rgba = c.to_argb_u8();
                format!("#{:02X}{:02X}{:02X}", rgba.red, rgba.green, rgba.blue)
            };
            let (width, height) = doodle_dimensions(&ui2);
            let mut s = st.borrow_mut();
            let id = s.doodle_strokes.last().map(|s| s.id + 1).unwrap_or(1);
            s.doodle_strokes.push(DoodleInternalStroke { id, color, size: ui2.get_doodle_pen_size(), points: vec![(x / width, y / height)] });
            drop(s);
            refresh_doodle_ui(&st.borrow(), &ui2);
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_doodle_draw_move(move |x, y, shift| {
            let (width, height) = doodle_dimensions(&ui2);
            let mut s = st.borrow_mut();
            if let Some(stroke) = s.doodle_strokes.last_mut() {
                let nx = x / width;
                let ny = if shift { stroke.points.first().map(|p| p.1).unwrap_or(y / height) } else { y / height };
                let last = stroke.points.last().copied().unwrap_or((nx, ny));
                if (nx - last.0).hypot(ny - last.1) > 0.004 {
                    stroke.points.push((nx, ny));
                }
            }
            drop(s);
            refresh_doodle_ui(&st.borrow(), &ui2);
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_doodle_draw_up(move |_x, _y| refresh_doodle_ui(&st.borrow(), &ui2));
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_doodle_undo(move || {
            st.borrow_mut().doodle_strokes.pop();
            refresh_doodle_ui(&st.borrow(), &ui2);
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_doodle_clear(move || {
            st.borrow_mut().doodle_strokes.clear();
            refresh_doodle_ui(&st.borrow(), &ui2);
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_doodle_cancel(move || {
            st.borrow_mut().doodle_strokes.clear();
            ui2.set_doodle_open(false);
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_doodle_save(move || {
            let strokes = st.borrow().doodle_strokes.clone();
            if strokes.is_empty() {
                ui2.set_doodle_open(false);
                return;
            }
            let (width, height) = doodle_dimensions(&ui2);
            let mut png_ready = strokes.clone();
            let scale_x = 1200.0 / width;
            let scale_y = 800.0 / height;
            for stroke in &mut png_ready {
                for (x, y) in &mut stroke.points {
                    *x *= scale_x;
                    *y *= scale_y;
                }
            }
            let bytes = match doodle_png(&png_ready) {
                Ok(bytes) => bytes,
                Err(e) => { toast(&ui2, &format!("Could not save doodle: {e}")); return; }
            };
            let context = st.borrow().doodle_context;
            if context == 1 {
                let image = NoteImage {
                    meta: NoteImageMeta {
                        id: Uuid::new_v4(),
                        note_id: Uuid::nil(),
                        name: "doodle.png".into(),
                        mime: "image/png".into(),
                        size: bytes.len() as i64,
                        created_at: Utc::now(),
                    },
                    bytes,
                };
                st.borrow_mut().pending_note_images.push(image);
                set_pending_images_ui(&st.borrow(), &ui2);
                ui2.set_composer_open(true);
            } else if let Some(note_id) = st.borrow().current_id {
                let image = NoteImage {
                    meta: NoteImageMeta {
                        id: Uuid::new_v4(),
                        note_id,
                        name: "doodle.png".into(),
                        mime: "image/png".into(),
                        size: bytes.len() as i64,
                        created_at: Utc::now(),
                    },
                    bytes,
                };
                let key = st.borrow().vault_key.clone();
                let _ = notes_store::create_image(&st.borrow().db, &image, key.as_ref());
                load_note_images(&st, &ui2, note_id);
                refresh_list(&st, &ui2);
            }
            st.borrow_mut().doodle_strokes.clear();
            ui2.set_doodle_open(false);
        });
    }

    // ---------- misc settings actions ----------
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_export_editor(move || {
            let result = export_note_markdown(&st.borrow());
            match result { Ok(()) => toast(&ui2, "Markdown exported"), Err(e) => toast(&ui2, &e.to_string()) }
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_export_note_txt(move || {
            let result = export_note_text(&st.borrow());
            match result { Ok(()) => toast(&ui2, "Text exported"), Err(e) => toast(&ui2, &e.to_string()) }
        });
    }
    {
        let st = state.clone();
        let ui2 = ui.clone_strong();
        ui.on_format_tool(move |tool| {
            let body: String = ui2.get_editor_body().into();
            let cursor = ui2.get_editor_body_cursor_position().max(0) as usize;
            let out = apply_format_tool(&body, cursor, &tool);
            if out != body {
                ui2.set_editor_body(out.into());
                editor_body_changed(&st, &ui2);
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_show_timestamps(move || {
            let Some(id) = st.borrow().current_id else { return };
            let s = st.borrow();
            if let Some(note) = get_from_state(&s, id) {
                ui2.set_timestamps_title(shared(note.title.clone()));
                ui2.set_timestamp_created(shared(note.created_at.with_timezone(&Local).format("%b %d, %Y · %I:%M %p").to_string()));
                ui2.set_timestamp_edited(shared(note.updated_at.with_timezone(&Local).format("%b %d, %Y · %I:%M %p").to_string()));
                let rows: Vec<SharedString> = activity_strings(&s, id).into_iter().map(shared).collect();
                ui2.set_timestamp_activity(ModelRc::new(VecModel::from(rows)));
                ui2.set_timestamps_open(true);
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_markdown_guide(move || ui2.set_show_markdown_guide(true));
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_import_md(move || {
            match import_markdown_files(&mut st.borrow_mut()) {
                Ok(count) => {
                    toast(&ui2, &format!("Imported {count} note{}", if count == 1 { "" } else { "s" }));
                    refresh_list(&st, &ui2);
                    refresh_graph(&st, &ui2);
                    if ui2.get_layout_style() == 2 { refresh_vault(&st, &ui2); }
                    set_settings_stats(&st, &ui2);
                }
                Err(e) => toast(&ui2, &e.to_string()),
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_export_all_md(move || {
            match export_all_markdown(&st.borrow()) {
                Ok(()) => toast(&ui2, "notes-vault.md exported"),
                Err(e) => toast(&ui2, &e.to_string()),
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_settings_density_selected(move |idx| {
            let density = match idx { 0 => "compact", 2 => "roomy", _ => "cozy" };
            {
                let mut s = st.borrow_mut();
                s.prefs.density = density.to_string();
            }
            ui2.set_density_setting(idx);
            save_config(&st.borrow());
            refresh_list(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_settings_sort_selected(move |idx| {
            let sort = match idx { 1 => NotesSort::Created, 2 => NotesSort::Title, 3 => NotesSort::Manual, _ => NotesSort::Updated };
            {
                let mut s = st.borrow_mut();
                s.prefs.sort = sort;
            }
            ui2.set_sort_setting(idx);
            save_config(&st.borrow());
            refresh_list(&st, &ui2);
            toast(&ui2, if idx == 3 { "Manual order is available from list rows" } else { "Sort updated" });
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_settings_toggle_mobile_two(move || {
            {
                let mut s = st.borrow_mut();
                s.prefs.mobile_two = !s.prefs.mobile_two;
            }
            ui2.set_mobile_two(st.borrow().prefs.mobile_two);
            save_config(&st.borrow());
            refresh_list(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_settings_toggle_pinned_first(move || {
            {
                let mut s = st.borrow_mut();
                s.prefs.pinned_first = !s.prefs.pinned_first;
            }
            ui2.set_pinned_first(st.borrow().prefs.pinned_first);
            save_config(&st.borrow());
            refresh_list(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_settings_toggle_md_cards(move || {
            {
                let mut s = st.borrow_mut();
                s.prefs.md_cards = !s.prefs.md_cards;
            }
            ui2.set_md_cards(st.borrow().prefs.md_cards);
            save_config(&st.borrow());
            refresh_list(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_settings_toggle_show_dates(move || {
            {
                let mut s = st.borrow_mut();
                s.prefs.show_dates = !s.prefs.show_dates;
            }
            ui2.set_show_dates(st.borrow().prefs.show_dates);
            save_config(&st.borrow());
            refresh_list(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_settings_clamp_selected(move |idx| {
            {
                let mut s = st.borrow_mut();
                s.prefs.clamp = idx;
            }
            ui2.set_card_clamp(idx);
            save_config(&st.borrow());
            refresh_list(&st, &ui2);
        });
    }



    flush_note(&state, &ui);
    prune_empty_editor_note(&state);
    ui.run()?;
    Ok(())
}

// ---------- Android entry point ----------
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app).unwrap();
    if let Err(e) = run_ui() {
        eprintln!("[notes] run_ui failed: {e:?}");
    }
}

#[cfg(test)]
mod highlight_tests {
    use super::*;

    #[test]
    fn query_ranges_matches_web_case_insensitive_semantics() {
        assert_eq!(query_ranges("Roadmap and roadmap", "roadmap"), vec![(0, 7), (12, 19)]);
        assert_eq!(query_ranges("aaa", "a"), vec![(0, 1), (1, 2), (2, 3)]);
        assert_eq!(query_ranges("Über alles", "über"), vec![(0, 5)]);
        assert!(query_ranges("abc", "z").is_empty());
        assert!(query_ranges("abc", "").is_empty());
    }

    #[test]
    fn linkified_previews_only_when_urls_present() {
        assert!(linkified_preview("Visit https://example.com/spec for details.").is_some());
        assert!(linkified_preview("see http://a.io/x)").is_some());
        assert!(linkified_preview("no links here").is_none());
        assert!(linkified_preview("").is_none());
    }

    #[test]
    fn named_note_colors_map_to_keep_palette_indices() {
        assert_eq!(color_index(&Some("red".into())), 1);
        assert_eq!(color_index(&Some("LIGHTBLUE".into())), 7);
        assert_eq!(color_index(&Some("darkblue".into())), 6);
        assert_eq!(color_index(&Some("#1E3A5F".into())), 6);
        assert_eq!(color_index(&Some("#2D555E".into())), 7);
        assert_eq!(color_index(&Some("#5C2B29".into())), 1);
        assert_eq!(color_index(&None), 0);
    }

    #[test]
    fn search_marks_cover_every_match_with_utf8_offsets() {
        assert!(search_marks("plain text", "roadmap").is_empty());
        assert!(search_marks("roadmap", " ").is_empty());
        let marks = search_marks("**roadmap**\nroadmap", "roadmap");
        assert_eq!(marks.len(), 2);
        assert_eq!((marks[0].start, marks[0].end), (2, 9));
        assert_eq!((marks[1].start, marks[1].end), (12, 19));
        let marks = search_marks("Über alles", "über");
        assert_eq!((marks[0].start, marks[0].end), (0, 5));
    }
}
