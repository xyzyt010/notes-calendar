//! yellod Calendar — application logic.
//! UI lives in ui/calendar.slint; this file computes layout models and wires callbacks.

#![windows_subsystem = "windows"]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, TimeZone, Timelike, Utc};
use slint::{Model, ModelRc, SharedString, VecModel};
use uuid::Uuid;

use ycore::model::{Calendar, Event, Recurrence, ReminderKind};
use ycore::storage::{calendar as cal_store, open_calendar_db};

slint::include_modules!();

const EVENT_COLORS: [&str; 7] = [
    "#aecbfa", "#f28b82", "#81c995", "#fdd663", "#d7aefb", "#78d9ec", "#fcad70",
];

const REMINDER_OPTIONS: [(&str, ReminderKind); 7] = [
    ("At time", ReminderKind::AtTime),
    ("5 min", ReminderKind::FiveMinutes),
    ("15 min", ReminderKind::FifteenMinutes),
    ("30 min", ReminderKind::ThirtyMinutes),
    ("1 hour", ReminderKind::OneHour),
    ("1 day", ReminderKind::OneDay),
    ("1 week", ReminderKind::OneWeek),
];

struct AppState {
    db: rusqlite::Connection,
    config_path: PathBuf,
    dark: bool,
    view: i32,
    cursor: NaiveDate,
    seeded: bool,
    calendars: Vec<Calendar>,
    /// Event currently open in the dialog (None = creating a new one).
    editing_id: Option<Uuid>,
    editing_start: Option<DateTime<Utc>>,
    editing_end: Option<DateTime<Utc>>,
    fired_reminders: std::collections::HashSet<(Uuid, i64, usize)>,
    /// state.events equivalent: fetched ONCE at loadAll points (boot/sign-in/
    /// save/delete), never re-anchored by navigation (calendar.html:354-364).
    loaded_events: Vec<Event>,
    /// renderUpcoming cache: recomputed ONLY at loadAll points and calendar
    /// toggle (web renderSidebar), never by render()/navigation.
    loaded_upcoming: Vec<UpcomingEvent>,
    last_repack_w: f32,
}

// ---------- generic helpers ----------

fn data_dir() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("yellod").join("Calendar")
}

fn parse_hex(s: &str) -> slint::Color {
    // The web paints the raw stored string as a CSS colour: #abc/#abcd expand
    // per-digit, #rrggbbaa carries alpha, and an invalid non-empty string
    // paints NOTHING (transparent - the #101418 text then sits on the dark
    // page).  Empty string is the callers' `e.color || '#aecbfa'` case.
    if s.is_empty() {
        return slint::Color::from_argb_u8(255, 0xae, 0xcb, 0xfa);
    }
    let t = s.trim();
    // CSS named colours paint in the web; map the basic keywords (the full
    // CSS named-colour table is out of scope - invalid strings stay transparent).
    match t.to_ascii_lowercase().as_str() {
        "transparent" => return slint::Color::from_argb_u8(0, 0, 0, 0),
        "black" => return slint::Color::from_argb_u8(255, 0, 0, 0),
        "white" => return slint::Color::from_argb_u8(255, 255, 255, 255),
        "red" => return slint::Color::from_argb_u8(255, 255, 0, 0),
        "green" => return slint::Color::from_argb_u8(255, 0, 128, 0),
        "lime" => return slint::Color::from_argb_u8(255, 0, 255, 0),
        "blue" => return slint::Color::from_argb_u8(255, 0, 0, 255),
        "yellow" => return slint::Color::from_argb_u8(255, 255, 255, 0),
        "cyan" | "aqua" => return slint::Color::from_argb_u8(255, 0, 255, 255),
        "magenta" | "fuchsia" => return slint::Color::from_argb_u8(255, 255, 0, 255),
        "orange" => return slint::Color::from_argb_u8(255, 255, 165, 0),
        "purple" => return slint::Color::from_argb_u8(255, 128, 0, 128),
        "pink" => return slint::Color::from_argb_u8(255, 255, 192, 203),
        "brown" => return slint::Color::from_argb_u8(255, 165, 42, 42),
        "gray" | "grey" => return slint::Color::from_argb_u8(255, 128, 128, 128),
        "silver" => return slint::Color::from_argb_u8(255, 192, 192, 192),
        "maroon" => return slint::Color::from_argb_u8(255, 128, 0, 0),
        "navy" => return slint::Color::from_argb_u8(255, 0, 0, 128),
        "teal" => return slint::Color::from_argb_u8(255, 0, 128, 128),
        "olive" => return slint::Color::from_argb_u8(255, 128, 128, 0),
        _ => {}
    }
    // Strip ONE leading '#': "##abc" stays invalid -> transparent below.
    let h = t.strip_prefix('#').unwrap_or(t);
    if h.is_empty() {
        // "#" or whitespace-only: truthy invalid CSS in the web -> transparent.
        return slint::Color::from_argb_u8(0, 0, 0, 0);
    }
    let full: Option<String> = match h.len() {
        3 | 4 => Some(h.chars().flat_map(|c| [c, c]).collect()),
        6 | 8 => Some(h.to_string()),
        _ => None,
    };
    let Some(full) = full else {
        return slint::Color::from_argb_u8(0, 0, 0, 0);
    };
    let Ok(v) = u32::from_str_radix(&full, 16) else {
        return slint::Color::from_argb_u8(0, 0, 0, 0);
    };
    if full.len() == 8 {
        // #RRGGBBAA: alpha is the LOW byte - from_argb_u8 takes (a, r, g, b).
        // (The first version passed RR as alpha and rotated the channels.)
        slint::Color::from_argb_u8(
            (v & 0xff) as u8,
            ((v >> 24) & 0xff) as u8,
            ((v >> 16) & 0xff) as u8,
            ((v >> 8) & 0xff) as u8,
        )
    } else {
        slint::Color::from_argb_u8(255, ((v >> 16) & 0xff) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8)
    }
}

/// CSS `filter: brightness(f)` over an opaque colour: each channel is MULTIPLIED
/// by f and clamped.  (Not "moves f of the way to white" - that is a different
/// transform, and it turns #aecbfa into pure white at f=1.12, which is what the
/// first attempt did.)
fn brighten(c: slint::Color, f: f32) -> slint::Color {
    let ch = |v: u8| ((v as f32) * f).round().min(255.0) as u8;
    slint::Color::from_argb_u8(c.alpha(), ch(c.red()), ch(c.green()), ch(c.blue()))
}

/// rgba(0,0,0,.25) composited over `base` - the web's
/// `border-left:3px solid rgba(0,0,0,0.25)` (calendar.html:126,139).
fn shade25(base: slint::Color) -> slint::Color {
    let ch = |v: u8| ((v as f32) * 0.75).round() as u8;
    slint::Color::from_rgb_u8(ch(base.red()), ch(base.green()), ch(base.blue()))
}

/// The three colours an event block shows on hover.  A CSS filter acts on the
/// COMPOSITED element, so the left bar is shaded first and then lightened, the
/// fill is lightened directly, and the #101418 text lightens too.
fn hover_colors(fill: slint::Color) -> (slint::Color, slint::Color, slint::Color) {
    (
        brighten(fill, 1.12),
        brighten(shade25(fill), 1.12),
        brighten(slint::Color::from_rgb_u8(0x10, 0x14, 0x18), 1.12),
    )
}

fn to_shared(s: &str) -> SharedString {
    SharedString::from(s)
}

fn load_config(path: &PathBuf) -> serde_json::Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::json!({ "dark": true, "seeded": false }))
}

fn save_config(state: &AppState) {
    let cfg = serde_json::json!({ "dark": state.dark, "seeded": state.seeded });
    let _ = std::fs::write(&state.config_path, serde_json::to_string_pretty(&cfg).unwrap_or_default());
}

fn toast(ui: &MainWindow, msg: &str) {
    ui.set_toast_message(SharedString::from(msg));
    ui.set_toast_visible(true);
}

fn week_start_of(d: NaiveDate) -> NaiveDate {
    let wd = d.weekday().num_days_from_monday() as i64;
    d - Duration::days(wd)
}

fn local_midnight(d: NaiveDate) -> DateTime<Utc> {
    // earliest() (not single()): on DST-transition days local midnight may be
    // ambiguous (fall-back) or skipped (spring-forward at 00:00).  The web's
    // `new Date(y,m,d)` normalises to the first valid instant; falling back
    // to Utc::now (the old code) made every day boundary "now" on those days.
    let naive = d.and_hms_opt(0, 0, 0).unwrap();
    if let Some(t) = Local.from_local_datetime(&naive).earliest() {
        return t.with_timezone(&Utc);
    }
    // Midnight doesn't exist (spring-forward at 00:00 in some zones): the
    // web's `new Date(y,m,d)` normalises forward to the first valid instant.
    // Advance in 15-minute steps until a local mapping exists.
    let mut probe = naive;
    for _ in 0..96 {
        probe += Duration::minutes(15);
        if let Some(t) = Local.from_local_datetime(&probe).earliest() {
            return t.with_timezone(&Utc);
        }
    }
    Local.from_utc_datetime(&naive).with_timezone(&Utc)
}

fn local_date(dt: DateTime<Utc>) -> NaiveDate {
    dt.with_timezone(&Local).date_naive()
}

/// The Upcoming row's second line.
///
/// calendar.html:409 is
///     const time = e.all_day ? 'All day · ' + relDay(s)
///                            : relDay(s) + ', ' + fmtTimeShort(s);
/// with relDay (calendar.html:333-341) Today / Tomorrow / Yesterday /
/// "%b %-d", and fmtTimeShort hour:numeric minute:2-digit, which the captured
/// reference renders 24-hour ("13:30", "14:30").  The native had no all-day
/// branch at all and printed the 12-hour "1:30 PM", so every Upcoming row read
/// differently from the deployed app's - which the empty reference calendar
/// could never reveal, because its list only ever said "Nothing upcoming yet."
fn rel_day(d: NaiveDate) -> String {
    let today = Local::now().date_naive();
    let diff = (d - today).num_days();
    match diff {
        0 => "Today".to_string(),
        1 => "Tomorrow".to_string(),
        -1 => "Yesterday".to_string(),
        _ => d.format("%b %-d").to_string(),
    }
}

fn upcoming_time_label(dt: DateTime<Utc>, all_day: bool) -> String {
    let l = dt.with_timezone(&Local);
    let rel = rel_day(l.date_naive());
    if all_day {
        format!("All day · {rel}")
    } else {
        format!("{rel}, {}", l.format("%H:%M"))
    }
}

fn minutes_since_midnight(dt: DateTime<Utc>) -> i64 {
    let l = dt.with_timezone(&Local);
    (l.hour() * 60 + l.minute()) as i64
}

// ---------- recurrence expansion ----------

/// Occurrences of an event in [from, to) (UTC instants).
///
/// The web has NO recurrence: calendar.html never mentions it, the API does
/// not accept it, and every render tests the single base span
/// (eventsIntersect, calendar.html:345-351).  A stored recurring event
/// therefore renders ONCE at its base start in the web app, while the native
/// used to expand it forever.  Parity: always the base span (the stored
/// recurrence value is preserved untouched on edit, but never rendered).
fn occurrences(ev: &Event, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<DateTime<Utc>> {
    // All-day intersect is DATE-inclusive in the web (calendar.html:347-348:
    // startOfDay(s) <= day && startOfDay(en) >= day), so an all-day event
    // ending exactly at `from` (the common end=next-midnight idiom) still
    // covers that day.  Test all-day spans as [startOfDay, startOfDay(end)+1d);
    // timed spans keep the raw [start, end) test (calendar.html:350).
    let (s, e) = if ev.all_day {
        let s = local_midnight(local_date(ev.start));
        let e = local_midnight(local_date(ev.end)) + Duration::days(1);
        (s, e)
    } else {
        (ev.start, ev.end)
    };
    if s < to && e > from {
        vec![ev.start]
    } else {
        Vec::new()
    }
}

fn days_in_month(y: i32, m: u32) -> u32 {
    NaiveDate::from_ymd_opt(if m == 12 { y + 1 } else { y }, if m == 12 { 1 } else { m + 1 }, 1)
        .unwrap()
        .pred_opt()
        .unwrap()
        .day()
}

/// The last local date an occurrence covers.  All-day coverage is
/// date-inclusive of the end date (calendar.html:348); a timed event ending
/// exactly at midnight does NOT touch the next day (eventsIntersect uses
/// end > dayStart, calendar.html:350), so its last date is end-1s.
fn last_covered_date(ev: &Event, occ: DateTime<Utc>) -> NaiveDate {
    let occ_end = occ + (ev.end - ev.start);
    if ev.all_day {
        return local_date(occ_end);
    }
    if occ_end <= occ {
        // Zero/negative timed span: the web's per-day predicate
        // (s < dayEnd && en > dayStart, calendar.html:350) covers the days
        // from occ's date through occ_end's date - EXCEPT when occ_end lands
        // exactly on a local midnight (en > dayStart fails for that day and
        // s < dayEnd fails for the previous), which covers nothing.
        let occ_day = local_date(occ);
        if occ_end <= local_midnight(occ_day) {
            return occ_day - Duration::days(1);
        }
        return local_date(occ_end);
    }
    local_date(occ_end - Duration::microseconds(1))
}

/// All occurrences of all visible events overlapping [from, to), as (event, occurrence_start).
/// `hidden_known` = ids of calendars that exist AND are toggled off.  Events
/// whose calendar_id is null OR dangling (calendar deleted) are SHOWN, exactly
/// like the web's visibleEvents (`!cal || cal.visible`, calendar.html:369) -
/// the old visible-set test hid dangling orphans from every view.
fn occurrences_in_range(
    events: &[Event],
    hidden_known: &std::collections::HashSet<Uuid>,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Vec<(Event, DateTime<Utc>)> {
    let mut out = Vec::new();
    for ev in events {
        if let Some(cid) = ev.calendar_id {
            if hidden_known.contains(&cid) {
                continue;
            }
        }
        for occ in occurrences(ev, from, to) {
            out.push((ev.clone(), occ));
        }
    }
    out
}

fn hidden_calendar_ids(state: &AppState) -> std::collections::HashSet<Uuid> {
    state.calendars.iter().filter(|c| !c.visible).map(|c| c.id).collect()
}

// ---------- timeline overlap layout ----------

fn layout_day(events: Vec<(Uuid, DateTime<Utc>, DateTime<Utc>)>) -> Vec<(Uuid, f32, f32, f32, f32)> {
    // Returns: id, top_min, height_min, col, cols.
    //
    // calendar.html:641-658 puts EVERY timed event of a day into the same
    // .week-col with only top/height set, and .event-block is `left:2px;
    // right:2px` (week) / `left:4px; right:4px` (day), so overlapping events do
    // NOT share the column's width - they simply stack, each full width, painted
    // in the API's start-ascending order so a later event covers an earlier one.
    // The native used to split them into first-fit columns (col/cols), which put
    // Thursday's five events into four 46px-wide slivers against the web's five
    // full-width blocks and elided every title to "De...", "St...", "Pa...".
    //
    // The sort is start-only and stable, so events with an equal start keep the
    // storage order (list_events is `ORDER BY start ASC`) exactly as the web's
    // unsorted visibleEvents() does.  The old duration tiebreak reordered them.
    let mut sorted = events;
    sorted.sort_by(|a, b| a.1.cmp(&b.1));

    let mut result = Vec::new();
    let mut cluster: Vec<usize> = Vec::new();
    let mut cluster_end = Utc::now();

    for (i, ev) in sorted.iter().enumerate() {
        if cluster.is_empty() || ev.1 < cluster_end {
            cluster.push(i);
            cluster_end = cluster_end.max(ev.2);
        } else {
            emit_cluster(&sorted, &cluster, &mut result);
            cluster.clear();
            cluster.push(i);
            cluster_end = ev.2;
        }
    }
    if !cluster.is_empty() {
        emit_cluster(&sorted, &cluster, &mut result);
    }
    result
}

fn emit_cluster(
    sorted: &[(Uuid, DateTime<Utc>, DateTime<Utc>)],
    cluster: &[usize],
    out: &mut Vec<(Uuid, f32, f32, f32, f32)>,
) {
    // calendar.html:641-658 - one full-width block per event, no column split.
    // col 0 / cols 1 is kept in the model so the shape is unchanged; the Slint
    // side's (col/cols) arithmetic now evaluates to the full column width.
    //
    // The duration is taken from the instants, not from the two clock readings:
    // minutes_since_midnight(end) - minutes_since_midnight(start) goes NEGATIVE
    // for an event spanning midnight, where the web's (en - s)/60000 gives the
    // true clipped length.  Both then apply the 15-minute floor
    // (calendar.html:648, `Math.max(15, ...)`).
    for &i in cluster {
        let ev = &sorted[i];
        let start_min = minutes_since_midnight(ev.1) as f32;
        let dur = ((ev.2 - ev.1).num_minutes() as f32).max(15.0);
        out.push((ev.0, start_min, dur, 0.0, 1.0));
    }
}

// ---------- view data builders ----------

fn visible_calendar_ids(state: &AppState) -> std::collections::HashSet<Uuid> {
    state.calendars.iter().filter(|c| c.visible).map(|c| c.id).collect()
}

fn weekday_label(d: NaiveDate) -> &'static str {
    match d.weekday().num_days_from_monday() {
        0 => "Mon", 1 => "Tue", 2 => "Wed", 3 => "Thu", 4 => "Fri", 5 => "Sat", _ => "Sun",
    }
}

fn date_title(state: &AppState) -> String {
    let c = state.cursor;
    match state.view {
        // calendar.html:719-720: day title uses day:'numeric' (no zero pad);
        // the week title uses SHORT month names and the end year only, even
        // across a year boundary ("Dec 28 – Jan 3, 2027").
        0 => c.format("%A, %B %-d, %Y").to_string(),
        1 => {
            let s = week_start_of(c);
            let e = s + Duration::days(6);
            if s.month() == e.month() && s.year() == e.year() {
                format!("{} {} – {}, {}", s.format("%b"), s.day(), e.day(), e.year())
            } else if s.year() == e.year() {
                format!("{} {} – {} {}, {}", s.format("%b"), s.day(), e.format("%b"), e.day(), e.year())
            } else {
                format!("{} {} – {} {}, {}", s.format("%b"), s.day(), e.format("%b"), e.day(), e.year())
            }
        }
        2 => c.format("%B %Y").to_string(),
        _ => c.format("%Y").to_string(),
    }
}

struct DayContent {
    blocks_per_day: Vec<Vec<HourEventRect>>,
    all_day: Vec<MonthChip>,
    allday_height: f32,
}

/// Day → timeline-event columns map, used by the day/week views.
type TimedEventMap = BTreeMap<usize, Vec<(Uuid, DateTime<Utc>, DateTime<Utc>, Event)>>;

fn build_day_columns(
    events: &[Event],
    hidden: &std::collections::HashSet<Uuid>,
    days: &[NaiveDate],
    strip_budget: f32,
) -> DayContent {
    let range_start = local_midnight(days[0]);
    let range_end = local_midnight(*days.last().unwrap()) + Duration::days(1);
    let occs = occurrences_in_range(events, hidden, range_start, range_end);

    let mut timed: TimedEventMap = BTreeMap::new();
    let mut all_day: Vec<MonthChip> = Vec::new();
    for (ev, occ) in occs {
        let occ_date = local_date(occ);
        let dur = ev.end - ev.start;
        let end = occ + dur;
        let fill = parse_hex(ev.color.as_deref().unwrap_or("#aecbfa"));
        let hover = brighten(fill, 1.15);
        if ev.all_day {
            // Web all-day intersect is date-inclusive (calendar.html:348): an
            // occurrence covers occ_date ..= local_date(end).  The week strip
            // shows it once, on the first displayed day it covers, prefixed
            // with that day number (calendar.html:603-621).
            let last = local_date(end);
            for d in days {
                if occ_date <= *d && last >= *d {
                    let title = if days.len() > 1 {
                        format!("{} · {}", d.day(), ev.title)
                    } else {
                        ev.title.clone()
                    };
                    all_day.push(MonthChip {
                        id: ev.id.to_string().into(),
                        title: title.into(),
                        color: fill,
                        hover_color: hover,
                        strip_x: 0.0.into(),
                        strip_y: 0.0.into(),
                    });
                    break;
                }
            }
        } else {
            // Timed occurrences intersect every displayed day and are clipped
            // to it (calendar.html:547-553,641-650).  Previously only the
            // start day got a block, unclipped, and later days were empty.
            for (i, d) in days.iter().enumerate() {
                let day_start = local_midnight(*d);
                let day_end = day_start + Duration::days(1);
                // Web predicate on the ORIGINAL span (calendar.html:350);
                // zero/negative spans still paint (duration floored at 15min
                // by the layout), the old clip test dropped them all.
                if occ < day_end && end > day_start {
                    let clip_start = occ.max(day_start);
                    let clip_end = end.min(day_end);
                    timed.entry(i).or_default().push((ev.id, clip_start, clip_end, ev.clone()));
                }
            }
        }
    }

    let mut blocks_out: Vec<Vec<HourEventRect>> = Vec::new();
    for i in 0..days.len() {
        let list = timed.remove(&i).unwrap_or_default();
        let input: Vec<(Uuid, DateTime<Utc>, DateTime<Utc>)> = list.iter().map(|(id, s, e, _)| (*id, *s, *e)).collect();
        let laid = layout_day(input);
        let mut blocks = Vec::new();
        for (id, top, height, col, cols) in laid {
            let ev = list.iter().find(|(eid, _, _, _)| *eid == id).unwrap();
            let start_l = ev.1.with_timezone(&Local);
            // calendar.html:559 (day) and :656 (week) print ONE time, the
            // block's own start: `<div ...>${fmtTimeShort(s)}</div>` where
            // fmtTimeShort is hour:numeric/minute:2-digit.  The captured
            // reference renders it 24-hour ("13:30", "14:30", "19:30"), so the
            // native's "1:30 PM - 5:00 PM" range was both a different value and
            // a different length, and it overflowed the now-full-width block.
            let label = start_l.format("%H:%M").to_string();
            let fill = parse_hex(ev.3.color.as_deref().unwrap_or("#aecbfa"));
            let (hover_color, hover_bar, hover_text) = hover_colors(fill);
            blocks.push(HourEventRect {
                id: id.to_string().into(),
                title: ev.3.title.clone().into(),
                color: fill,
                top_min: top,
                height_min: height,
                col,
                cols,
                time_label: label.into(),
                hover_color,
                hover_bar,
                hover_text,
            });
        }
        blocks_out.push(blocks);
    }
    // Week strip flex-wrap packing (calendar.html:130): Slint layouts cannot
    // wrap, so rows are precomputed here with estimated chip widths
    // (10px/600 Noto Sans averages ~6.3px/char + 12px chip padding; the
    // ALL DAY label + gap reserve 58px on the first row, further rows start
    // at the strip's left padding edge).  Estimates can drift a few px from
    // the web at wrap boundaries - the alternative (one row, chips clipped
    // off the right edge) is strictly worse.
    let mut allday_height = 36.0f32;
    if days.len() > 1 && !all_day.is_empty() {
        let budget = strip_budget.max(120.0);
        let mut x = 58.0f32;
        let mut y = 0.0f32;
        let mut row_start = 58.0f32;
        let mut rows = 1i32;
        for chip in all_day.iter_mut() {
            let w = chip.title.chars().count() as f32 * 6.3 + 12.0;
            if x + w > budget && x > row_start {
                x = 0.0;
                row_start = 0.0;
                y += 32.0;
                rows += 1;
            }
            chip.strip_x = x.into();
            chip.strip_y = y.into();
            x += w + 6.0;
        }
        allday_height = 10.0 + rows as f32 * 26.0 + (rows - 1) as f32 * 6.0;
    }
    DayContent { blocks_per_day: blocks_out, all_day, allday_height }
}

// ---------- month / year / mini-month builders ----------

struct MonthGrid {
    cells: Vec<MonthCell>,   // 42
}

fn month_grid(
    events: &[Event],
    hidden: &std::collections::HashSet<Uuid>,
    grid_start: NaiveDate,
    cursor: NaiveDate,
    today: NaiveDate,
) -> MonthGrid {
    let days: Vec<NaiveDate> = (0..42).map(|i| grid_start + Duration::days(i)).collect();
    let occs = occurrences_in_range(events, hidden, local_midnight(grid_start), local_midnight(grid_start + Duration::days(42)) + Duration::days(1));

    // Count events per day
    let mut per_day: Vec<Vec<MonthChip>> = vec![Vec::new(); 42];
    for (ev, occ) in occs {
        let last = last_covered_date(&ev, occ);
        let fill = parse_hex(ev.color.as_deref().unwrap_or("#aecbfa"));
        let hover = brighten(fill, 1.15);
        for (i, d) in days.iter().enumerate() {
            if local_date(occ) <= *d && last >= *d {
                per_day[i].push(MonthChip {
                    id: ev.id.to_string().into(),
                    title: ev.title.clone().into(),
                    color: fill,
                    hover_color: hover,
                    strip_x: 0.0.into(),
                    strip_y: 0.0.into(),
                });
            }
        }
    }

    let mut cells = Vec::with_capacity(42);
    let cursor_month = cursor.month();
    let cursor_year = cursor.year();
    for (i, d) in days.iter().enumerate() {
        let outside = d.month() != cursor_month || d.year() != cursor_year;
        let chip_count = per_day[i].len();
        let chips: Vec<MonthChip> = per_day[i].iter().take(3).cloned().collect();
        cells.push(MonthCell {
            day_num: d.day().to_string().into(),
            today: *d == today,
            outside,
            selected: *d == cursor,
            chips: ModelRc::new(VecModel::from(chips)),
            more: (chip_count.saturating_sub(3)) as i32,
        });
    }
    MonthGrid { cells }
}

struct YearGrid {
    months: Vec<YearMonth>,
}

fn year_grid(
    events: &[Event],
    hidden: &std::collections::HashSet<Uuid>,
    year: i32,
    today: NaiveDate,
) -> YearGrid {
    let year_start = local_midnight(NaiveDate::from_ymd_opt(year, 1, 1).unwrap());
    let year_end = local_midnight(NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap());
    let occs = occurrences_in_range(events, hidden, year_start, year_end);

    let year_first = NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
    let year_last = NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap() - Duration::days(1);
    let mut busy: std::collections::HashSet<NaiveDate> = std::collections::HashSet::new();
    for (ev, occ) in occs {
        let mut d = local_date(occ).max(year_first);
        let end_d = last_covered_date(&ev, occ).min(year_last);
        while d <= end_d {
            busy.insert(d);
            d += Duration::days(1);
        }
    }

    let mut months = Vec::with_capacity(12);
    for m in 1..=12u32 {
        let dim = days_in_month(year, m);
        let first = NaiveDate::from_ymd_opt(year, m, 1).unwrap();
        let lead = first.weekday().num_days_from_monday() as i32;
        let days: Vec<YearDay> = (1..=dim)
            .map(|d| {
                let date = NaiveDate::from_ymd_opt(year, m, d).unwrap();
                YearDay {
                    day: d as i32,
                    busy: busy.contains(&date),
                    today: date == today,
                }
            })
            .collect();
        let name = NaiveDate::from_ymd_opt(year, m, 1).unwrap().format("%B").to_string();
        months.push(YearMonth {
            name: name.into(),
            lead,
            days: ModelRc::new(VecModel::from(days)),
        });
    }
    YearGrid { months }
}

fn mini_month(
    events: &[Event],
    hidden: &std::collections::HashSet<Uuid>,
    month_start: NaiveDate,
    cursor: NaiveDate,
    today: NaiveDate,
) -> (Vec<MiniDay>, i32) {
    let grid_start = week_start_of(month_start);
    let days: Vec<NaiveDate> = (0..42).map(|i| grid_start + Duration::days(i)).collect();
    let occs = occurrences_in_range(events, hidden, local_midnight(grid_start), local_midnight(grid_start + Duration::days(42)) + Duration::days(1));
    let grid_last = *days.last().unwrap();
    let mut busy: std::collections::HashSet<NaiveDate> = std::collections::HashSet::new();
    for (ev, occ) in occs {
        let mut d = local_date(occ).max(grid_start);
        let end_d = last_covered_date(&ev, occ).min(grid_last);
        while d <= end_d {
            busy.insert(d);
            d += Duration::days(1);
        }
    }
    let cells = days
        .iter()
        .filter(|d| d.month() == month_start.month() && d.year() == month_start.year())
        .map(|d| MiniDay {
            day: d.day() as i32,
            today: *d == today,
            selected: *d == cursor,
            busy: busy.contains(d),
        })
        .collect();
    // The lead is the weekday of the 1st of the month, NOT of the grid's
    // start: week_start_of() always returns a Monday, so deriving it from
    // grid_start gives 0 for every month and shifts the whole month one
    // column left (December 2026's 1st is a Tuesday, so it needs lead 1).
    let lead = month_start.weekday().num_days_from_monday() as i32;
    (cells, lead)
}

fn upcoming_events(events: &[Event]) -> Vec<UpcomingEvent> {
    // Web renderUpcoming() (calendar.html:394-398) reads state.events - the
    // load window now-30d..now+120d - with NO visibility filter: events on
    // hidden calendars and orphans (calendar deleted) all appear.  The
    // native filtered to visible calendars over a 90-day window.
    let now = Utc::now();
    let window_end = now + Duration::days(120);
    let none_hidden = std::collections::HashSet::new();
    let mut list = occurrences_in_range(events, &none_hidden, now, window_end);
    // Web predicate verbatim (calendar.html:396): raw end > now.  The
    // all-day effective-interval test in occurrences() would otherwise keep
    // all-day events that ended today at midnight (their transformed end is
    // tomorrow midnight) - the web excludes them.
    list.retain(|(ev, _)| ev.end > now);
    list.sort_by_key(|(_, occ)| *occ);
    list.dedup_by(|a, b| a.0.id == b.0.id && a.1 == b.1);
    list.into_iter()
        // calendar.html:398 - `.slice(0, 6)`, not 5.
        .take(6)
        .map(|(ev, occ)| UpcomingEvent {
            id: ev.id.to_string().into(),
            title: ev.title.into(),
            time_label: upcoming_time_label(occ, ev.all_day).into(),
            color: parse_hex(ev.color.as_deref().unwrap_or("#aecbfa")),
        })
        .collect()
}

fn sidebar_calendars(state: &AppState, events: &[Event]) -> Vec<SidebarCalendar> {
    // Web counts come straight from state.events (calendar.html:378) - the
    // loaded window vec, re-filtered by nothing.  (Re-filtering with a fresh
    // now() here drifted counts away from the grids after time at the gate.)
    state
        .calendars
        .iter()
        .map(|c| {
            let count = events
                .iter()
                .filter(|e| e.calendar_id == Some(c.id))
                .count();
            SidebarCalendar {
                id: c.id.to_string().into(),
                name: c.name.clone().into(),
                color: parse_hex(&c.color),
                visible: c.visible,
                count: count.to_string().into(),
            }
        })
        .collect()
}


// ---------- master refresh ----------

/// The web's loadAll() (calendar.html:354-364): fetches calendars + the
/// [now-30d, now+120d] event window (events_in_range: start < to && end >
/// from, ordered all_day DESC, start ASC - that order also decides
/// month-chip overflow) into state.events.  Called ONLY at boot, sign-in
/// success, and after save/delete - render() never refetches, so the window
/// is anchored to those moments, not re-anchored by every navigation click.
fn load_all_state(state: &Rc<RefCell<AppState>>) {
    let now = Utc::now();
    let (events, calendars) = {
        let s = state.borrow();
        (
            cal_store::events_in_range(&s.db, now - Duration::days(30), now + Duration::days(120)).unwrap_or_default(),
            cal_store::list_calendars(&s.db).unwrap_or_default(),
        )
    };
    let upcoming = upcoming_events(&events);
    let mut s = state.borrow_mut();
    s.loaded_events = events;
    s.calendars = calendars;
    s.loaded_upcoming = upcoming;
}

fn refresh_all(state: &Rc<RefCell<AppState>>, ui: &MainWindow) {
    let events: Vec<Event> = state.borrow().loaded_events.clone();
    let hidden = hidden_calendar_ids(&state.borrow());
    let visible = visible_calendar_ids(&state.borrow());
    let today = Local::now().date_naive();
    // Statusbar count = visibleEvents().length over the window (every view
    // sets it, calendar.html:505/513/673/708): hidden-calendar events are
    // excluded, orphans (null or dangling calendar_id) are included.
    let known: std::collections::HashSet<Uuid> = state.borrow().calendars.iter().map(|c| c.id).collect();
    let visible_count = events
        .iter()
        .filter(|e| e.calendar_id.map_or(true, |cid| !known.contains(&cid) || visible.contains(&cid)))
        .count();
    ui.set_event_count(visible_count as i32);

    ui.set_date_title(to_shared(&date_title(&state.borrow())));
    ui.set_view(state.borrow().view);

    // Sidebar: mini month for cursor month
    let month_start = state.borrow().cursor.with_day(1).unwrap();
    let (mini_days, mini_lead) = mini_month(&events, &hidden, month_start, state.borrow().cursor, today);
    ui.set_mini_month_title(to_shared(&month_start.format("%B %Y").to_string()));
    ui.set_mini_days(ModelRc::new(VecModel::from(mini_days)));
    ui.set_mini_lead(mini_lead);

    // Sidebar: calendars with counts + upcoming
    {
        let s = state.borrow();
        ui.set_calendars(ModelRc::new(VecModel::from(sidebar_calendars(&s, &events))));
        ui.set_upcoming(ModelRc::new(VecModel::from(s.loaded_upcoming.clone())));
    }

    let view = state.borrow().view;
    // Logical window width for the week strip's wrap budget (content width
    // minus the sidebar when shown, the 56px gutter, the 10px scrollbar
    // reserve and the strip's own 8+8 padding).
    let win_w = ui.window().size().width as f32 / ui.window().scale_factor().max(0.1);
    // The strip spans the full content width (ABOVE the gutter+grid,
    // calendar.html:608-622): budget = pane - sidebar - 10px scrollbar
    // reserve - 16px strip padding.  (Subtracting the gutter wrapped chips
    // ~64px early against the web.)
    let strip_budget = win_w - if ui.get_sidebar_open() && win_w > 900.0 { 264.0 } else { 0.0 } - 26.0;
    match view {
        0 => {
            let cursor = state.borrow().cursor;
            let days = vec![cursor];
            let content = build_day_columns(&events, &hidden, &days, strip_budget);
            let now_min = minutes_since_midnight(Utc::now()) as i32;
            ui.set_now_min(now_min);
            let columns: Vec<TimelineColumn> = days
                .iter()
                .zip(content.blocks_per_day)
                .map(|(d, blocks)| TimelineColumn {
                    day: WeekDay {
                        label: weekday_label(*d).into(),
                        day_num: d.day().to_string().into(),
                        full: d.format("%A, %B %d").to_string().into(),
                        today: *d == today,
                    },
                    blocks: ModelRc::new(VecModel::from(blocks)),
                })
                .collect();
            ui.set_day_columns(ModelRc::new(VecModel::from(columns)));
            ui.set_allday_strip_height(content.allday_height.into());
            ui.set_all_day(ModelRc::new(VecModel::from(content.all_day)));
        }
        1 => {
            let cursor = state.borrow().cursor;
            let start = week_start_of(cursor);
            let days: Vec<NaiveDate> = (0..7).map(|i| start + Duration::days(i)).collect();
            let content = build_day_columns(&events, &hidden, &days, strip_budget);
            let now_min = minutes_since_midnight(Utc::now()) as i32;
            ui.set_now_min(now_min);
            let columns: Vec<TimelineColumn> = days
                .iter()
                .zip(content.blocks_per_day)
                .map(|(d, blocks)| TimelineColumn {
                    day: WeekDay {
                        label: weekday_label(*d).into(),
                        day_num: d.day().to_string().into(),
                        full: d.format("%A, %B %d").to_string().into(),
                        today: *d == today,
                    },
                    blocks: ModelRc::new(VecModel::from(blocks)),
                })
                .collect();
            ui.set_week_columns(ModelRc::new(VecModel::from(columns)));
            ui.set_allday_strip_height(content.allday_height.into());
            ui.set_all_day(ModelRc::new(VecModel::from(content.all_day)));
        }
        2 => {
            let cursor = state.borrow().cursor;
            let first = cursor.with_day(1).unwrap();
            let grid_start = week_start_of(first);
            let grid = month_grid(&events, &hidden, grid_start, cursor, today);
            ui.set_month_cells(ModelRc::new(VecModel::from(grid.cells)));
        }
        _ => {
            let cursor = state.borrow().cursor;
            let year = cursor.year();
            let grid = year_grid(&events, &hidden, year, today);
            ui.set_year_months(ModelRc::new(VecModel::from(grid.months)));
            ui.set_current_month(if today.year() == year { today.month() as i32 - 1 } else { -1 });
        }
    }
}

// ---------- seed data ----------

#[allow(dead_code)]
fn seed_if_empty(state: &Rc<RefCell<AppState>>) {
    let needs_seed = {
        let s = state.borrow();
        !s.seeded
    };
    if !needs_seed {
        return;
    }

    {
        let s = state.borrow();
        let db = &s.db;
        let count: i64 = db.query_row("SELECT COUNT(*) FROM events", [], |r| r.get(0)).unwrap_or(0);
        if count == 0 {
            let personal = Calendar::new("Personal", "#aecbfa");
            let work = Calendar::new("Work", "#d7aefb");
            let _ = cal_store::create_calendar(db, &personal);
            let _ = cal_store::create_calendar(db, &work);

            let today = Local::now().date_naive();
            let mk = |title: &str, date: NaiveDate, h: u32, m: u32, dur_min: i64, rec: Option<Recurrence>, color: &str, cal: &Calendar, reminder: ReminderKind, all_day: bool| {
                let start = local_midnight(date) + Duration::minutes((h as i64) * 60 + m as i64);
                let mut ev = Event::new(title, start, start + Duration::minutes(dur_min));
                ev.recurrence = rec;
                ev.color = Some(color.to_string());
                ev.calendar_id = Some(cal.id);
                ev.reminders = vec![reminder];
                ev.all_day = all_day;
                ev
            };
            let tomorrow = today + Duration::days(1);
            let days_until_friday = (4 - today.weekday().num_days_from_monday() as i64 + 7) % 7;
            let friday = today + Duration::days(if days_until_friday == 0 { 7 } else { days_until_friday });
            let days_until_saturday = (5 - today.weekday().num_days_from_monday() as i64 + 7) % 7;
            let saturday = today + Duration::days(if days_until_saturday == 0 { 7 } else { days_until_saturday });
            let sunday = saturday + Duration::days(1);

            let samples = vec![
                mk("Team standup", tomorrow, 9, 30, 15, Some(Recurrence::Weekdays), "#d7aefb", &work, ReminderKind::FifteenMinutes, false),
                mk("Design review", friday, 14, 0, 60, None, "#aecbfa", &personal, ReminderKind::ThirtyMinutes, false),
                mk("Weekend hike at Rattler Ridge", saturday, 8, 0, 240, None, "#81c995", &personal, ReminderKind::OneHour, false),
                mk("Farmers market", sunday, 10, 0, 120, None, "#fdd663", &personal, ReminderKind::AtTime, false),
            ];
            for ev in samples {
                let _ = cal_store::create_event(db, &ev);
            }
        }
    }

    // Mark seeded + load calendars
    {
        let mut s = state.borrow_mut();
        s.seeded = true;
        s.calendars = cal_store::list_calendars(&s.db).unwrap_or_default();
        save_config(&s);
    }
}

// ---------- reminder firing ----------

fn due_reminders(state: &Rc<RefCell<AppState>>) -> Vec<(Uuid, DateTime<Utc>, ReminderKind, String)> {
    let s = state.borrow();
    let events = cal_store::list_events(&s.db).unwrap_or_default();
    let hidden = hidden_calendar_ids(&s);
    let now = Utc::now();
    let window_start = now - Duration::seconds(75);
    let window_end = now + Duration::seconds(5);
    let occs = occurrences_in_range(&events, &hidden, window_start, window_end + Duration::days(1));
    let mut out = Vec::new();
    for (ev, occ) in occs {
        if ev.reminders.is_empty() {
            continue;
        }
        for kind in &ev.reminders {
            let fire_at = occ - Duration::minutes(kind.minutes_before());
            if fire_at >= window_start && fire_at <= window_end {
                out.push((ev.id, occ, *kind, ev.title.clone()));
            }
        }
    }
    out
}

// ---------- open/close the event dialog ----------

/// <input type="time">: Chrome renders exactly "HH:MM".
fn format_hm(dt: DateTime<Utc>) -> String {
    dt.with_timezone(&Local).format("%H:%M").to_string()
}

/// <input type="date">: the deployed app's Chrome renders "DD/MM/YYYY"
/// (measured: 09/12/2026 for 9 December 2026).
fn format_modal_date(dt: DateTime<Utc>) -> String {
    let l = dt.with_timezone(&Local);
    format!("{:02}/{:02}/{}", l.day(), l.month(), l.year())
}

fn parse_modal_date(s: &str) -> Option<NaiveDate> {
    let mut it = s.split('/');
    let d: u32 = it.next()?.trim().parse().ok()?;
    let m: u32 = it.next()?.trim().parse().ok()?;
    let y: i32 = it.next()?.trim().parse().ok()?;
    NaiveDate::from_ymd_opt(y, m, d)
}

fn parse_hm(s: &str) -> Option<i64> {
    // The web's <input type=time> constrains the range; the native field is
    // free text, so validate here (25:70 used to roll into the next day).
    let mut it = s.split(':');
    let h: i64 = it.next()?.trim().parse().ok()?;
    let m: i64 = it.next()?.trim().parse().ok()?;
    if (0..=23).contains(&h) && (0..=59).contains(&m) {
        Some(h * 60 + m)
    } else {
        None
    }
}

fn open_event_dialog(
    state: &Rc<RefCell<AppState>>,
    ui: &MainWindow,
    event: Option<Event>,
    slot: Option<(NaiveDate, i64)>,
) {
    let (start, end) = match event.as_ref() {
        Some(ev) => (ev.start, ev.end),
        None => {
            let (date, minutes) = slot.unwrap_or_else(|| {
                // The web's openEditor sets evDate = cursor and 09:00-10:00
                // unconditionally for a new event (calendar.html:777-778).
                (state.borrow().cursor, 9 * 60)
            });
            let start = local_midnight(date) + Duration::minutes(minutes);
            (start, start + Duration::hours(1))
        }
    };

    // Snapshot state
    let calendars = state.borrow().calendars.clone();

    {
        let mut s = state.borrow_mut();
        s.editing_id = event.as_ref().map(|e| e.id);
        s.editing_start = Some(start);
        s.editing_end = Some(end);
    }

    ui.set_dialog_editing(event.is_some());
    match event.as_ref() {
        Some(ev) => {
            ui.set_dialog_title(ev.title.clone().into());
            ui.set_dialog_location(ev.location.clone().unwrap_or_default().into());
            ui.set_dialog_notes(ev.notes.clone().into());
            ui.set_dialog_all_day(ev.all_day);
            ui.set_dialog_recurrence(match ev.recurrence {
                None => 0,
                Some(Recurrence::Daily) => 1,
                Some(Recurrence::Weekly) | Some(Recurrence::EveryNWeeks(_)) => 2,
                Some(Recurrence::Monthly) => 3,
                Some(Recurrence::Yearly) => 4,
                Some(Recurrence::Weekdays) => 5,
                Some(Recurrence::Custom) => 0,
            });
            let reminders: Vec<ReminderOption> = REMINDER_OPTIONS
                .iter()
                .map(|(label, kind)| ReminderOption {
                    label: to_shared(label),
                    minutes: kind.minutes_before() as i32,
                    on: ev.reminders.contains(kind),
                })
                .collect();
            ui.set_dialog_reminders(ModelRc::new(VecModel::from(reminders)));
            let colors: Vec<EventColor> = EVENT_COLORS
                .iter()
                .map(|hex| EventColor {
                    color: parse_hex(hex),
                    // Web .on is strict === (calendar.html:747-748): an
                    // uppercase "#AECBFA" matches no swatch, preserved.  A
                    // null/"" colour falls through `e.color || CHOICES[0]`
                    // (calendar.html:774), so the first swatch rings.
                    on: match ev.color.as_deref() {
                        None | Some("") => *hex == EVENT_COLORS[0],
                        Some(c) => c == *hex,
                    },
                })
                .collect();
            ui.set_dialog_colors(ModelRc::new(VecModel::from(colors)));
            // Web: evCalendar.value = e.calendar_id || calendars[0].id
            // (calendar.html:771) - a DANGLING id sets the select to "" and
            // saving sends "" which the server stores as null, while a null
            // id falls through to calendars[0].  Sentinel -1 = dangling.
            let cal_idx = match ev.calendar_id {
                None => 0,
                Some(cid) => calendars.iter().position(|c| c.id == cid).map(|p| p as i32).unwrap_or(-1),
            };
            ui.set_dialog_calendar(cal_idx);
        }
        None => {
            ui.set_dialog_title(SharedString::new());
            ui.set_dialog_location(SharedString::new());
            ui.set_dialog_notes(SharedString::new());
            ui.set_dialog_all_day(false);
            ui.set_dialog_recurrence(0);
            let reminders: Vec<ReminderOption> = REMINDER_OPTIONS
                .iter()
                .map(|(label, kind)| ReminderOption {
                    label: to_shared(label),
                    minutes: kind.minutes_before() as i32,
                    on: false,
                })
                .collect();
            ui.set_dialog_reminders(ModelRc::new(VecModel::from(reminders)));
            let colors: Vec<EventColor> = EVENT_COLORS
                .iter()
                .enumerate()
                .map(|(i, hex)| EventColor {
                    color: parse_hex(hex),
                    on: i == 0,
                })
                .collect();
            ui.set_dialog_colors(ModelRc::new(VecModel::from(colors)));
            ui.set_dialog_calendar(0);
        }
    }
    let cal_chips: Vec<CalendarChip> = calendars
        .iter()
        .map(|c| CalendarChip {
            name: c.name.clone().into(),
            color: parse_hex(&c.color),
        })
        .collect();
    ui.set_dialog_calendars(ModelRc::new(VecModel::from(cal_chips)));
    // The web's .modal-row START/END are <input type="time">, which Chrome
    // renders as plain "HH:MM" - not the native's "Wed, Dec 9 · 3:30 AM" - and
    // DATE is <input type="date">, rendered "DD/MM/YYYY" (measured: the
    // deployed app shows 09/12/2026 for 9 December 2026).  These strings are
    // display only: save uses editing_start/editing_end, never these.
    ui.set_dialog_date(to_shared(&format_modal_date(start)));
    ui.set_dialog_start(to_shared(&format_hm(start)));
    ui.set_dialog_end(to_shared(&format_hm(end)));
    ui.set_show_dialog(true);
}

fn current_grid_start(state: &Rc<RefCell<AppState>>) -> NaiveDate {
    let c = state.borrow().cursor;
    week_start_of(c.with_day(1).unwrap())
}

fn shift_months(d: NaiveDate, delta: i32) -> NaiveDate {
    let total = d.year() * 12 + d.month() as i32 - 1 + delta;
    let y = total.div_euclid(12);
    let m = (total.rem_euclid(12) + 1) as u32;
    let dim = days_in_month(y, m);
    NaiveDate::from_ymd_opt(y, m, d.day().min(dim)).unwrap()
}

fn current_days(state: &Rc<RefCell<AppState>>) -> Vec<NaiveDate> {
    let s = state.borrow();
    if s.view == 0 {
        vec![s.cursor]
    } else {
        let start = week_start_of(s.cursor);
        (0..7).map(|i| start + Duration::days(i)).collect()
    }
}
// ---------- entry point ----------

pub fn run() -> anyhow::Result<()> {
    run_ui()
}

pub fn run_ui() -> anyhow::Result<()> {
    let ui = MainWindow::new()?;
    #[cfg(target_os = "windows")]
    let ui_font = "Segoe UI";
    #[cfg(not(target_os = "windows"))]
    let ui_font = "Noto Sans";
    ui.set_ui_font_family(ui_font.into());

    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let config_path = dir.join("config.json");
    let cfg = load_config(&config_path);
    let mut state = AppState {
        db: open_calendar_db(&dir.join("calendar.db"))?,
        config_path,
        dark: cfg.get("dark").and_then(|v| v.as_bool()).unwrap_or(true),
        view: 2,
        cursor: Local::now().date_naive(),
        seeded: cfg.get("seeded").and_then(|v| v.as_bool()).unwrap_or(false),
        calendars: Vec::new(),
        editing_id: None,
        editing_start: None,
        editing_end: None,
        fired_reminders: std::collections::HashSet::new(),
        loaded_events: Vec::new(),
        loaded_upcoming: Vec::new(),
        last_repack_w: 0.0,
    };
    ui.set_dark(state.dark);
    state.calendars = cal_store::list_calendars(&state.db).unwrap_or_default();
    let state = Rc::new(RefCell::new(state));
    load_all_state(&state);
    // No seed data: a fresh boot on the web is an empty calendar
    // (loadAll over an empty DB, calendar.html:354-364).  The native used
    // to create Personal/Work + four sample events on first launch - a
    // first screen the web never paints.  (seed_if_empty retained below
    // only as documentation of what was removed; it is no longer called.)
    refresh_all(&state, &ui);

    // ---------- chrome callbacks ----------
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_nav_previous(move || {
            {
                let mut s = st.borrow_mut();
                // Web nav (calendar.html:838-839): Month +/-30 DAYS, Year
                // +/-365 DAYS - not calendar months/years.
                s.cursor = match s.view {
                    0 => s.cursor - Duration::days(1),
                    1 => s.cursor - Duration::weeks(1),
                    2 => s.cursor - Duration::days(30),
                    _ => s.cursor - Duration::days(365),
                };
            }
            refresh_all(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_nav_next(move || {
            {
                let mut s = st.borrow_mut();
                s.cursor = match s.view {
                    0 => s.cursor + Duration::days(1),
                    1 => s.cursor + Duration::weeks(1),
                    2 => s.cursor + Duration::days(30),
                    _ => s.cursor + Duration::days(365),
                };
            }
            refresh_all(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_today(move || {
            st.borrow_mut().cursor = Local::now().date_naive();
            refresh_all(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_view_changed(move |view| {
            st.borrow_mut().view = view;
            ui2.set_view(view);
            refresh_all(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_toggle_sidebar(move || {
            ui2.set_sidebar_open(!ui2.get_sidebar_open());
            // Repack the week all-day strip for the new content width
            // (flex-wrap follows the live pane width in the web).
            refresh_all(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_window_resized(move || {
            // Repack only on meaningful width changes - Slint's changed-width
            // fires per pixel during a drag-resize, and a full refresh per
            // pixel is jank (the web repacks in the same frame via flex).
            let win_w = ui2.window().size().width as f32 / ui2.window().scale_factor().max(0.1);
            let mut s = st.borrow_mut();
            if (win_w - s.last_repack_w).abs() > 8.0 {
                s.last_repack_w = win_w;
                drop(s);
                refresh_all(&st, &ui2);
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_toggle_theme(move || {
            let now_dark = !ui2.get_dark();
            ui2.set_dark(now_dark);
            st.borrow_mut().dark = now_dark;
            save_config(&st.borrow());
        });
    }
    // Web calendar.html:314-321: the login form does `if (r.ok) boot(); else
    // err.textContent = 'Invalid credentials'`, and `#logoutBtn` calls
    // `showLogin()`.  So the deployed calendar has exactly two transitions -
    // boot on success, return to the gate on sign-out - and the native now has
    // both.  There is no server here to authenticate against, so the gate
    // reproduces the deployed app's SCREEN and records what it did rather than
    // faking a round trip; the only failure the web can express locally (an
    // empty password, which it refuses to submit at all) is the one the native
    // can too.
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_sign_in(move || {
            let user = ui2.get_login_username().to_string();
            let pass = ui2.get_login_password().to_string();
            // Expressible half of the server check (auth.rs:25): username
            // must be exactly "admin" post-trim.  Password correctness has
            // no local verifier (accepted local-only gate design); the web
            // sends it untrimmed, so only exact-empty fails here.
            if user.trim() != "admin" || pass.is_empty() {
                ui2.set_login_error("Invalid credentials".into());
                return;
            }
            ui2.set_login_error(SharedString::new());
            ui2.set_signed_in(true);
            load_all_state(&st);
            refresh_all(&st, &ui2);
            eprintln!("[calendar] sign-in user={} pass_len={} (local-only: no session to end)",
                      user, pass.len());
        });
    }
    {
        // The login password caret sits after the dots (5.46 CSS px each on
        // the web); Slint has no string length, so Rust computes the offset.
        let ui2 = ui.clone_strong();
        ui.on_login_pass_changed(move || {
            let pw = ui2.get_login_password();
            let off = pw.chars().count() as f32 * 5.46;
            ui2.set_login_pass_caret_off((off * 1000.0).round() / 1000.0);
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_logout(move || {
            // Web showLogin() only toggles display (calendar.html:310-311):
            // typed password, error text and field state all persist.
            ui2.set_signed_in(false);
            ui2.set_login_first_mount(false);
            eprintln!("[calendar] sign-out: back to the login gate (#logoutBtn)");
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_mini_month_nav(move |delta| {
            // Web mini-nav lands on day 1 of the target month (calendar.html:841-842).
            let c = st.borrow().cursor;
            st.borrow_mut().cursor = shift_months(c.with_day(1).unwrap_or(c), delta);
            refresh_all(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_day_selected(move |day| {
            {
                let mut s = st.borrow_mut();
                let dim = days_in_month(s.cursor.year(), s.cursor.month());
                s.cursor = NaiveDate::from_ymd_opt(s.cursor.year(), s.cursor.month(), (day as u32).min(dim)).unwrap_or(s.cursor);
                // Web mini-month click: cursor=day, view=Month (calendar.html:438).
                s.view = 2;
            }
            ui2.set_view(2);
            refresh_all(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_calendar_toggled(move |id| {
            if let Ok(cid) = Uuid::parse_str(&id) {
                {
                    let s = st.borrow();
                    if let Some(cal) = s.calendars.iter().find(|c| c.id == cid) {
                        let _ = cal_store::set_calendar_visible(&s.db, cid, !cal.visible);
                    }
                }
        
        let new_cals = cal_store::list_calendars(&st.borrow().db).unwrap_or_default();
        st.borrow_mut().calendars = new_cals;
        // Web recomputes upcoming only here (renderSidebar, calendar.html:385)
        // and at loadAll - navigation alone must not change the list.
        {
            let evs = st.borrow().loaded_events.clone();
            let up = upcoming_events(&evs);
            st.borrow_mut().loaded_upcoming = up;
        }
                refresh_all(&st, &ui2);
            }
        });
    }

    // ---------- event callbacks ----------
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_new_event(move || {
            open_event_dialog(&st, &ui2, None, None);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_event_clicked(move |id| {
            if let Ok(eid) = Uuid::parse_str(&id) {
                let s = st.borrow();
                if let Some(ev) = s.loaded_events.iter().find(|e| e.id == eid).cloned() {
                    open_event_dialog(&st, &ui2, Some(ev), None);
                }
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_slot_clicked(move |_day_index, minutes| {
            let days = current_days(&st);
            let idx = (_day_index as usize).min(days.len().saturating_sub(1));
            let date = days.get(idx).copied().unwrap_or_else(|| Local::now().date_naive());
            open_event_dialog(&st, &ui2, None, Some((date, minutes as i64)));
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_month_cell_clicked(move |cell_index| {
            let grid_start = current_grid_start(&st);
            let date = grid_start + Duration::days(cell_index as i64);
            {
                let mut s = st.borrow_mut();
                s.cursor = date;
                s.view = 0;
            }
            ui2.set_view(0);
            refresh_all(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_chip_clicked(move |id| {
            if let Ok(eid) = Uuid::parse_str(&id) {
                let s = st.borrow();
                if let Some(ev) = s.loaded_events.iter().find(|e| e.id == eid).cloned() {
                    open_event_dialog(&st, &ui2, Some(ev), None);
                }
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_week_event_clicked(move |id, _day| {
            if let Ok(eid) = Uuid::parse_str(&id) {
                let s = st.borrow();
                if let Some(ev) = s.loaded_events.iter().find(|e| e.id == eid).cloned() {
                    open_event_dialog(&st, &ui2, Some(ev), None);
                }
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_week_header_clicked(move |col| {
            // Web week-header click: cursor = that day, view = Day
            // (calendar.html:597-600).
            {
                let mut s = st.borrow_mut();
                s.cursor = week_start_of(s.cursor) + Duration::days(col as i64);
                s.view = 0;
            }
            ui2.set_view(0);
            refresh_all(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_month_clicked(move |month_index| {
            let y = st.borrow().cursor.year();
            let m = (month_index + 1) as u32;
            st.borrow_mut().cursor = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(Local::now().date_naive());
            st.borrow_mut().view = 2;
            ui2.set_view(2);
            refresh_all(&st, &ui2);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_year_day_clicked(move |month_index, day| {
            let y = st.borrow().cursor.year();
            let m = (month_index + 1) as u32;
            let dim = days_in_month(y, m);
            st.borrow_mut().cursor = NaiveDate::from_ymd_opt(y, m, (day as u32).min(dim)).unwrap_or(Local::now().date_naive());
            st.borrow_mut().view = 0;
            ui2.set_view(0);
            refresh_all(&st, &ui2);
        });
    }

    // ---------- dialog callbacks ----------
    {
        let ui2 = ui.clone_strong();
        ui.on_cancel_event(move || {
            ui2.set_show_dialog(false);
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_save_event(move || {
            let title = ui2.get_dialog_title().to_string();
            // Web saveEvent: empty title refocuses and does NOT save/close
            // (calendar.html:790-792).
            if title.trim().is_empty() {
                let tok = ui2.get_dialog_title_token() + 1;
                ui2.set_dialog_title_token(tok);
                return;
            }
            let editing_start = st.borrow().editing_start.unwrap_or_else(Utc::now);
            let editing_end = st.borrow().editing_end.unwrap_or(editing_start + Duration::hours(1));
            // Web save builds start/end from the DATE/START/END fields
            // (calendar.html:793-795); previously the native saved the
            // untouched editing_start snapshot and ignored field edits.
            // Web builds the Date before its try block (calendar.html:794-795):
            // an empty/garbage DATE throws and NOTHING is saved, modal stays.
            let Some(date) = parse_modal_date(&ui2.get_dialog_date().to_string()) else {
                return;
            };
            // Web defaults for empty time fields (calendar.html:794-795):
            // `evStart.value || '09:00'`, end '10:00'.  Empty/invalid falls
            // back to those constants, not the pre-edit snapshot.  An
            // end <= start span is stored as-is (the web stores it too).
            let start_min = parse_hm(&ui2.get_dialog_start().to_string()).unwrap_or(9 * 60);
            let end_min = parse_hm(&ui2.get_dialog_end().to_string()).unwrap_or(10 * 60);
            let start = local_midnight(date) + Duration::minutes(start_min);
            let end = local_midnight(date) + Duration::minutes(end_min);
            let all_day = ui2.get_dialog_all_day();
            let recurrence = match ui2.get_dialog_recurrence() {
                1 => Some(Recurrence::Daily),
                2 => Some(Recurrence::Weekly),
                3 => Some(Recurrence::Monthly),
                4 => Some(Recurrence::Yearly),
                5 => Some(Recurrence::Weekdays),
                _ => None,
            };
            let reminders: Vec<ReminderKind> = ui2
                .get_dialog_reminders()
                .iter()
                .enumerate()
                .filter(|(_, r)| r.on)
                .map(|(i, _)| REMINDER_OPTIONS[i].1)
                .collect();
            let color = ui2
                .get_dialog_colors()
                .iter()
                .position(|c| c.on)
                .map(|i| EVENT_COLORS[i].to_string());
            let calendar_id = if ui2.get_dialog_calendar() < 0 {
                None
            } else {
                st.borrow().calendars.get(ui2.get_dialog_calendar() as usize).map(|c| c.id)
            };
            let location = ui2.get_dialog_location().to_string();
            let notes = ui2.get_dialog_notes().to_string();
            // Web body (calendar.html:803-804): location `trim() || null`,
            // notes `trim() || undefined`.  The server only assigns Some
            // values on PUT, so on EDIT an emptied field keeps the stored
            // value (clearing LOCATION/NOTES in the web editor resurrects
            // them on reopen - replicated).  Notes are trimmed before storing.
            let location_opt = if location.trim().is_empty() { None } else { Some(location.trim().to_string()) };
            let notes_opt = if notes.trim().is_empty() { None } else { Some(notes.trim().to_string()) };
            let final_title = title.trim().to_string();

            {
                let s = st.borrow();
                match s.editing_id {
                    Some(id) => {
                        if let Ok(Some(mut ev)) = cal_store::get_event(&s.db, id) {
                            ev.title = final_title;
                            ev.start = start;
                            ev.end = end;
                            ev.all_day = all_day;
                            // Recurrence + reminders preserved on edit (the web
                            // PUT has no such keys and the server keeps both).
                            let _ = &reminders;
                            // selectedColor carry (calendar.html:774,802):
                            // a non-empty stored colour is sent verbatim;
                            // null/"" becomes the first palette colour.
                            match &ev.color {
                                Some(c) if !c.is_empty() => {
                                    if let Some(col) = &color {
                                        if *col != *c {
                                            ev.color = Some(col.clone());
                                        }
                                    }
                                }
                                _ => {
                                    ev.color = Some(color.unwrap_or_else(|| EVENT_COLORS[0].to_string()));
                                }
                            }
                            ev.calendar_id = calendar_id;
                            if location_opt.is_some() {
                                ev.location = location_opt;
                            }
                            if let Some(n) = notes_opt.clone() {
                                ev.notes = n;
                            }
                            let _ = cal_store::update_event(&s.db, &ev);
                        }
                    }
                    None => {
                        let mut ev = Event::new(final_title, start, end);
                        ev.all_day = all_day;
                        ev.recurrence = recurrence;
                        ev.reminders = reminders;
                        ev.color = color;
                        ev.calendar_id = calendar_id;
                        ev.location = location_opt;
                        ev.notes = notes_opt.unwrap_or_default();
                        let _ = cal_store::create_event(&s.db, &ev);
                    }
                }
            }
            ui2.set_show_dialog(false);
            load_all_state(&st);
            refresh_all(&st, &ui2);
            toast(&ui2, "Event saved");
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_delete_event(move || {
            // Web delete is immediate (calendar.html:824-829): no confirm step.
            let id = st.borrow().editing_id;
            if let Some(id) = id {
                let s = st.borrow();
                let _ = cal_store::delete_event(&s.db, id);
            }
            st.borrow_mut().editing_id = None;
            ui2.set_show_delete(false);
            ui2.set_show_dialog(false);
            load_all_state(&st);
            refresh_all(&st, &ui2);
            toast(&ui2, "Event deleted");
        });
    }
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_delete_confirmed(move || {
            let id = st.borrow().editing_id;
            if let Some(id) = id {
                let s = st.borrow();
                let _ = cal_store::delete_event(&s.db, id);
            }
            st.borrow_mut().editing_id = None;
            ui2.set_show_delete(false);
            ui2.set_show_dialog(false);
            load_all_state(&st);
            refresh_all(&st, &ui2);
            toast(&ui2, "Event deleted");
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_reminder_toggled(move |index| {
            let mut list: Vec<ReminderOption> = ui2.get_dialog_reminders().iter().collect();
            if let Some(item) = list.get_mut(index as usize) {
                item.on = !item.on;
            }
            ui2.set_dialog_reminders(ModelRc::new(VecModel::from(list)));
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_color_picked(move |index| {
            let list: Vec<EventColor> = ui2
                .get_dialog_colors()
                .iter()
                .enumerate()
                .map(|(i, c)| EventColor { color: c.color, on: i == index as usize })
                .collect();
            ui2.set_dialog_colors(ModelRc::new(VecModel::from(list)));
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_calendar_picked(move |index| {
            ui2.set_dialog_calendar(index);
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_recurrence_picked(move |index| {
            ui2.set_dialog_recurrence(index);
        });
    }

    // ---------- reminders + clock ----------
    {
        let ui2 = ui.clone_strong();
        let st = state.clone();
        ui.on_reminder_tick(move || {
            // Keep now-line fresh in timeline views
            ui2.set_now_min(minutes_since_midnight(Utc::now()) as i32);
            for (id, occ, kind, title) in due_reminders(&st) {
                let key = (id, occ.timestamp(), kind as usize);
                if st.borrow_mut().fired_reminders.insert(key) {
                    let before = kind.minutes_before();
                    let msg = if before == 0 {
                        format!("Starting now — {title}")
                    } else {
                        format!("{title} starts in {before} minutes")
                    };
                    ui2.set_reminder_text(msg.into());
                    ui2.set_reminder_visible(true);
                }
            }
            if st.borrow().fired_reminders.len() > 200 {
                st.borrow_mut().fired_reminders.clear();
            }
        });
    }
    {
        let ui2 = ui.clone_strong();
        ui.on_dismiss_reminder(move || {
            ui2.set_reminder_visible(false);
        });
    }

    // The window used to be force-resized to 880x600 logical px 150ms after
    // launch. That fought every window manager: it overrides whatever size the
    // WM or a capture harness has just applied (xdotool windowsize 1536 864
    // became 880x600), and at SLINT_SCALE_FACTOR 1.25 it is 1100x750 device -
    // so the frame the harness screenshots is mostly Xvfb framebuffer, not the
    // app. The window's preferred size (880x600 in calendar.slint) is enough;
    // it is a minimum the WM honours, not a value to force afterwards.
    //
    // Kept as diagnostics only, so the scale and logical size are still
    // observable in the log if a frame ever looks wrong.
    {
        let ui2 = ui.clone_strong();
        slint::Timer::single_shot(std::time::Duration::from_millis(500), move || {
            eprintln!(
                "[calendar] 500ms: window size={:?} scale={} root.width-slint-units={}",
                ui2.window().size(),
                ui2.window().scale_factor(),
                ui2.get_debug_width()
            );
        });
    }


    {
        let ui2 = ui.clone_strong();
        slint::Timer::single_shot(std::time::Duration::from_millis(500), move || {
            let sz = ui2.window().size();
            eprintln!(
                "[calendar] 500ms: window size={:?} scale={} root.width-slint-units={}",
                sz,
                ui2.window().scale_factor(),
                ui2.get_debug_width()
            );
        });
    }

    {
        let ui2 = ui.clone_strong();
        slint::Timer::single_shot(std::time::Duration::from_millis(600), move || {
            eprintln!(
                "[calendar] 600ms: size={:?} scale={} root.width={}",
                ui2.window().size(),
                ui2.window().scale_factor(),
                ui2.get_debug_width()
            );
        });
    }

    ui.run()?;
    Ok(())
}


// ---------- Android entry point ----------
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: slint::android::AndroidApp) {
    // Initialize the Slint Android backend before creating any UI.
    slint::android::init(app).unwrap();
    // Android apps use the same UI entry point.
    if let Err(e) = run_ui() {
        eprintln!("[calendar] run_ui failed: {e:?}");
    }
}
