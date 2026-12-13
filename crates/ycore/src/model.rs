//! Unified data model shared by the Notes and Calendar apps.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ---------- Notes ----------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NotesSort {
    Updated,
    Created,
    Title,
    Manual,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Note {
    pub id: Uuid,
    pub title: String,
    /// Raw markdown body.
    pub body: String,
    pub folder_id: Option<Uuid>,
    pub tags: Vec<String>,
    pub pinned: bool,
    pub favorite: bool,
    /// Hex color, e.g. "#F4E9C8". None = app default.
    pub color: Option<String>,
    pub archived: bool,
    pub trashed: bool,
    /// User-controlled order for Manual sorting.
    pub sort_order: i64,
    /// True when title/body/tags are stored encrypted at rest.
    pub encrypted: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Note {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            body: body.into(),
            folder_id: None,
            tags: Vec::new(),
            pinned: false,
            favorite: false,
            color: None,
            archived: false,
            trashed: false,
            sort_order: 0,
            encrypted: false,
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Folder {
    pub id: Uuid,
    pub name: String,
    pub parent_id: Option<Uuid>,
    pub icon: Option<String>,
    /// Hex color for the folder glyph.
    pub color: Option<String>,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
}

impl Folder {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            parent_id: None,
            icon: None,
            color: None,
            sort_order: 0,
            created_at: Utc::now(),
        }
    }
}

/// A lightweight summary used for list views.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NoteSummary {
    pub id: Uuid,
    pub title: String,
    /// First ~140 visible chars of the body, markdown stripped.
    pub preview: String,
    pub folder_id: Option<Uuid>,
    pub tags: Vec<String>,
    pub pinned: bool,
    pub favorite: bool,
    pub color: Option<String>,
    pub updated_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub sort_order: i64,
    pub image_count: i64,
}

impl From<&Note> for NoteSummary {
    fn from(n: &Note) -> Self {
        // Web parity: card bodies are raw text with newlines preserved
        // (app.js renders searchableBody un-stripped); the card line-clamp
        // (prefs.clamp) handles visual clipping. Cap only absurd bodies.
        let preview = truncate_preview(&n.body, 4096);
        Self {
            id: n.id,
            title: n.title.clone(),
            preview,
            folder_id: n.folder_id,
            tags: n.tags.clone(),
            pinned: n.pinned,
            favorite: n.favorite,
            color: n.color.clone(),
            updated_at: n.updated_at,
            created_at: n.created_at,
            sort_order: n.sort_order,
            image_count: 0,
        }
    }
}

/// Cut a string to at most `max_chars` characters, backing off to the last
/// word boundary so the result never ends mid-word; appends an ellipsis.
pub fn truncate_preview(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let cut = s.char_indices().nth(max_chars).map(|(i, _)| i).unwrap_or(s.len());
    let head = &s[..cut];
    match head.rfind(char::is_whitespace) {
        Some(i) if i > 0 => format!("{}…", head[..i].trim_end()),
        _ => format!("{}…", head.trim_end()),
    }
}

/// Parse a CSS colour string the way a browser paints it raw (cards and
/// calendar chips paint stored strings directly): #rgb/#rgba/#rrggbb/
/// #rrggbbaa (alpha = low byte for the 8-digit form) and the 148 CSS
/// named colours.  Returns (r, g, b, a).  None for empty/invalid input -
/// callers decide their own fallback (web drops invalid declarations).
pub fn parse_css_color(s: &str) -> Option<(u8, u8, u8, u8)> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if t.eq_ignore_ascii_case("transparent") {
        return Some((0, 0, 0, 0));
    }
    if let Some((r, g, b)) = named_css_color(&t.to_ascii_lowercase()) {
        return Some((r, g, b, 255));
    }
    // Functional rgb()/rgba(): comma-separated channels, alpha a float
    // 0..1 or a percentage.  (hsl() is intentionally unsupported: no
    // client in this ecosystem writes it, and the web's own writers emit
    // hex only.)
    let lower = t.to_ascii_lowercase();
    for fname in ["rgba(", "rgb("] {
        if let Some(inner) = lower.strip_prefix(fname).and_then(|r| r.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
            if parts.len() != 3 && parts.len() != 4 {
                return None;
            }
            let chan = |p: &str| -> Option<u8> {
                if let Some(pct) = p.strip_suffix('%') {
                    let v: f32 = pct.parse().ok()?;
                    return Some(((v.clamp(0.0, 100.0) / 100.0) * 255.0).round() as u8);
                }
                let v: i32 = p.parse().ok()?;
                Some(v.clamp(0, 255) as u8)
            };
            let r = chan(parts[0])?;
            let g = chan(parts[1])?;
            let b = chan(parts[2])?;
            let a: u8 = if parts.len() == 4 {
                if let Some(pct) = parts[3].strip_suffix('%') {
                    let v: f32 = pct.parse().ok()?;
                    ((v.clamp(0.0, 100.0) / 100.0) * 255.0).round() as u8
                } else {
                    let v: f32 = parts[3].parse().ok()?;
                    (v.clamp(0.0, 1.0) * 255.0).round() as u8
                }
            } else {
                255
            };
            return Some((r, g, b, a));
        }
    }
    let h = t.strip_prefix('#')?;
    let full: String = match h.len() {
        3 | 4 => h.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => h.to_string(),
        _ => return None,
    };
    let v = u32::from_str_radix(&full, 16).ok()?;
    if full.len() == 8 {
        Some((
            ((v >> 24) & 0xff) as u8,
            ((v >> 16) & 0xff) as u8,
            ((v >> 8) & 0xff) as u8,
            (v & 0xff) as u8,
        ))
    } else {
        Some((
            ((v >> 16) & 0xff) as u8,
            ((v >> 8) & 0xff) as u8,
            (v & 0xff) as u8,
            255,
        ))
    }
}

fn named_css_color(name: &str) -> Option<(u8, u8, u8)> {
    Some(match name {
        "aliceblue" => (240, 248, 255),
        "antiquewhite" => (250, 235, 215),
        "aqua" => (0, 255, 255),
        "aquamarine" => (127, 255, 212),
        "azure" => (240, 255, 255),
        "beige" => (245, 245, 220),
        "bisque" => (255, 228, 196),
        "black" => (0, 0, 0),
        "blanchedalmond" => (255, 235, 205),
        "blue" => (0, 0, 255),
        "blueviolet" => (138, 43, 226),
        "brown" => (165, 42, 42),
        "burlywood" => (222, 184, 135),
        "cadetblue" => (95, 158, 160),
        "chartreuse" => (127, 255, 0),
        "chocolate" => (210, 105, 30),
        "coral" => (255, 127, 80),
        "cornflowerblue" => (100, 149, 237),
        "cornsilk" => (255, 248, 220),
        "crimson" => (220, 20, 60),
        "cyan" => (0, 255, 255),
        "darkblue" => (0, 0, 139),
        "darkcyan" => (0, 139, 139),
        "darkgoldenrod" => (184, 134, 11),
        "darkgray" => (169, 169, 169),
        "darkgreen" => (0, 100, 0),
        "darkgrey" => (169, 169, 169),
        "darkkhaki" => (189, 183, 107),
        "darkmagenta" => (139, 0, 139),
        "darkolivegreen" => (85, 107, 47),
        "darkorange" => (255, 140, 0),
        "darkorchid" => (153, 50, 204),
        "darkred" => (139, 0, 0),
        "darksalmon" => (233, 150, 122),
        "darkseagreen" => (143, 188, 143),
        "darkslateblue" => (72, 61, 139),
        "darkslategray" => (47, 79, 79),
        "darkslategrey" => (47, 79, 79),
        "darkturquoise" => (0, 206, 209),
        "darkviolet" => (148, 0, 211),
        "deeppink" => (255, 20, 147),
        "deepskyblue" => (0, 191, 255),
        "dimgray" => (105, 105, 105),
        "dimgrey" => (105, 105, 105),
        "dodgerblue" => (30, 144, 255),
        "firebrick" => (178, 34, 34),
        "floralwhite" => (255, 250, 240),
        "forestgreen" => (34, 139, 34),
        "fuchsia" => (255, 0, 255),
        "gainsboro" => (220, 220, 220),
        "ghostwhite" => (248, 248, 255),
        "gold" => (255, 215, 0),
        "goldenrod" => (218, 165, 32),
        "gray" => (128, 128, 128),
        "green" => (0, 128, 0),
        "greenyellow" => (173, 255, 47),
        "grey" => (128, 128, 128),
        "honeydew" => (240, 255, 240),
        "hotpink" => (255, 105, 180),
        "indianred" => (205, 92, 92),
        "indigo" => (75, 0, 130),
        "ivory" => (255, 255, 240),
        "khaki" => (240, 230, 140),
        "lavender" => (230, 230, 250),
        "lavenderblush" => (255, 240, 245),
        "lawngreen" => (124, 252, 0),
        "lemonchiffon" => (255, 250, 205),
        "lightblue" => (173, 216, 230),
        "lightcoral" => (240, 128, 128),
        "lightcyan" => (224, 255, 255),
        "lightgoldenrodyellow" => (250, 250, 210),
        "lightgray" => (211, 211, 211),
        "lightgreen" => (144, 238, 144),
        "lightgrey" => (211, 211, 211),
        "lightpink" => (255, 182, 193),
        "lightsalmon" => (255, 160, 122),
        "lightseagreen" => (32, 178, 170),
        "lightskyblue" => (135, 206, 250),
        "lightslategray" => (119, 136, 153),
        "lightslategrey" => (119, 136, 153),
        "lightsteelblue" => (176, 196, 222),
        "lightyellow" => (255, 255, 224),
        "lime" => (0, 255, 0),
        "limegreen" => (50, 205, 50),
        "linen" => (250, 240, 230),
        "magenta" => (255, 0, 255),
        "maroon" => (128, 0, 0),
        "mediumaquamarine" => (102, 205, 170),
        "mediumblue" => (0, 0, 205),
        "mediumorchid" => (186, 85, 211),
        "mediumpurple" => (147, 112, 219),
        "mediumseagreen" => (60, 179, 113),
        "mediumslateblue" => (123, 104, 238),
        "mediumspringgreen" => (0, 250, 154),
        "mediumturquoise" => (72, 209, 204),
        "mediumvioletred" => (199, 21, 133),
        "midnightblue" => (25, 25, 112),
        "mintcream" => (245, 255, 250),
        "mistyrose" => (255, 228, 225),
        "moccasin" => (255, 228, 181),
        "navajowhite" => (255, 222, 173),
        "navy" => (0, 0, 128),
        "oldlace" => (253, 245, 230),
        "olive" => (128, 128, 0),
        "olivedrab" => (107, 142, 35),
        "orange" => (255, 165, 0),
        "orangered" => (255, 69, 0),
        "orchid" => (218, 112, 214),
        "palegoldenrod" => (238, 232, 170),
        "palegreen" => (152, 251, 152),
        "paleturquoise" => (175, 238, 238),
        "palevioletred" => (219, 112, 147),
        "papayawhip" => (255, 239, 213),
        "peachpuff" => (255, 218, 185),
        "peru" => (205, 133, 63),
        "pink" => (255, 192, 203),
        "plum" => (221, 160, 221),
        "powderblue" => (176, 224, 230),
        "purple" => (128, 0, 128),
        "rebeccapurple" => (102, 51, 153),
        "red" => (255, 0, 0),
        "rosybrown" => (188, 143, 143),
        "royalblue" => (65, 105, 225),
        "saddlebrown" => (139, 69, 19),
        "salmon" => (250, 128, 114),
        "sandybrown" => (244, 164, 96),
        "seagreen" => (46, 139, 87),
        "seashell" => (255, 245, 238),
        "sienna" => (160, 82, 45),
        "silver" => (192, 192, 192),
        "skyblue" => (135, 206, 235),
        "slateblue" => (106, 90, 205),
        "slategray" => (112, 128, 144),
        "slategrey" => (112, 128, 144),
        "snow" => (255, 250, 250),
        "springgreen" => (0, 255, 127),
        "steelblue" => (70, 130, 180),
        "tan" => (210, 180, 140),
        "teal" => (0, 128, 128),
        "thistle" => (216, 191, 216),
        "tomato" => (255, 99, 71),
        "turquoise" => (64, 224, 208),
        "violet" => (238, 130, 238),
        "wheat" => (245, 222, 179),
        "white" => (255, 255, 255),
        "whitesmoke" => (245, 245, 245),
        "yellow" => (255, 255, 0),
        "yellowgreen" => (154, 205, 50),
        _ => return None,
    })
}

/// The deployed web app's `stripMd()` (notes.html:320-330), mirrored
/// step-for-step so the native card previews byte-match the web's:
///   1. `^#{1,6}\s+`                -> ""        (per line)
///   2. `^\s*>\s?`                  -> ""        (per line)
///   3. `\[([^\]]+)\]\([^)]*\)`    -> "$1"
///   4. `[*_`~]{1,3}([^*_`~]+)[*_`~]{1,3}` -> "$2"
///   5. `!\[([^\]]*)\]\([^)]*\)`   -> "$1"
///   6. ``([^`]+)``                  -> "$1"
///   7. `\n+`                       -> " "
///   8. trim
/// Note the web runs the image rule AFTER the link rule, so `![alt](src)`
/// collapses to `!alt`; and it keeps `- ` list markers and `[[wikilinks]]`.
pub fn strip_md_web(md: &str) -> String {
    fn is_ws(c: char) -> bool {
        c == ' ' || c == '\t'
    }
    let mut lines: Vec<String> = Vec::new();
    for line in md.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let mut l = line;
        // 1. ^#{1,6}\s+
        let hashes = l.bytes().take(6).take_while(|b| *b == b'#').count();
        if hashes > 0 {
            let after = &l[hashes..];
            if after.starts_with(is_ws) {
                l = after.trim_start_matches(is_ws);
            }
        }
        // 2. ^\s*>\s?
        let t = l.trim_start_matches(is_ws);
        if let Some(rest) = t.strip_prefix('>') {
            l = rest.strip_prefix(' ').unwrap_or(rest);
        }
        lines.push(l.to_string());
    }
    let mut s = lines.join("\n");

    // 3. [text](url) -> text   (and 5. ![alt](src) -> alt for empty text)
    s = web_links(&s);
    s = web_images(&s);
    // 4. * _ ` ~ {1,3}(text)...{1,3} -> text
    s = web_emphasis(&s);
    // 6. `code` -> code
    s = web_code(&s);
    // 7. \n+ -> " "
    let mut out = String::with_capacity(s.len());
    let mut prev_nl = false;
    for ch in s.chars() {
        if ch == '\n' {
            if !prev_nl {
                out.push(' ');
            }
            prev_nl = true;
        } else {
            prev_nl = false;
            out.push(ch);
        }
    }
    out.trim().to_string()
}

/// `\[([^\]]+)\]\([^)]*\)` -> "$1"
fn web_links(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'[' {
            if let Some(close) = find_byte(b, i + 1, b']') {
                if close > i + 1 && close + 1 < b.len() && b[close + 1] == b'(' {
                    if let Some(end) = find_byte(b, close + 2, b')') {
                        out.push_str(&s[i + 1..close]);
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// `!\[([^\]]*)\]\([^)]*\)` -> "$1"
fn web_images(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'!' && i + 1 < b.len() && b[i + 1] == b'[' {
            if let Some(close) = find_byte(b, i + 2, b']') {
                if close + 1 < b.len() && b[close + 1] == b'(' {
                    if let Some(end) = find_byte(b, close + 2, b')') {
                        out.push_str(&s[i + 2..close]);
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// `[*_`~]{1,3}([^*_`~]+)[*_`~]{1,3}` -> "$2"
fn web_emphasis(s: &str) -> String {
    const SET: [char; 5] = ['*', '_', '`', '~', '*'];
    let in_set = |c: char| SET.contains(&c);
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if in_set(chars[i]) {
            let mut open = i;
            while open < chars.len() && open - i < 3 && in_set(chars[open]) {
                open += 1;
            }
            let mut j = open;
            while j < chars.len() && !in_set(chars[j]) {
                j += 1;
            }
            // the closing run must be 1..3 set chars and the inner must be non-empty
            if j < chars.len() && j > open {
                let mut close = j;
                while close < chars.len() && close - j < 3 && in_set(chars[close]) {
                    close += 1;
                }
                if close > j {
                    for c in &chars[open..j] {
                        out.push(*c);
                    }
                    i = close;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// `` `([^`]+)` `` -> "$1"
fn web_code(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '`' {
            if let Some(close) = (i + 1..chars.len()).find(|&k| chars[k] == '`') {
                if close > i + 1 {
                    for c in &chars[i + 1..close] {
                        out.push(*c);
                    }
                    i = close + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn find_byte(b: &[u8], from: usize, needle: u8) -> Option<usize> {
    (from..b.len()).find(|&i| b[i] == needle)
}

/// Cheap markdown → plain text for previews. Strips inline formatting
/// (** __ * _ ` ~~), links/images/wikilinks collapse to their visible text,
/// checklist markers drop, HTML tags drop. Keeps the result single-line for
/// the card line-clamp.
pub fn strip_markdown(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for line in input.lines() {
        let t = line
            .trim_start_matches(['#', '>', '-', '*', '+', ' '])
            .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ')');
        // drop checklist markers: "- [ ] buy milk" -> "buy milk"
        let t = t
            .strip_prefix("[ ] ").or_else(|| t.strip_prefix("[x] ")).or_else(|| t.strip_prefix("[X] "))
            .unwrap_or(t);
        // ![[target]] / [[target]] / [[target|display]] -> display or target
        let mut t = replace_wikilinks(t);
        // ![alt](src) / [text](url) / [text][ref] -> alt or text
        t = replace_md_links(&t);
        // strip HTML tags
        t = strip_html_tags(&t);
        // inline markers: `code`, ** __ * _ ~~ — remove the delimiters, keep text
        let t = t
            .replace("**", "")
            .replace("__", "")
            .replace("``", "")
            .replace('`', "")
            .replace("~~", "");
        // single * / _ emphasis leftovers (underscores inside words are kept by
        // only removing paired markers — simple approach: drop lone * and
        // `_` at word edges)
        let t = t.replace('*', "");
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&t);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn replace_wikilinks(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with("[[") {
            if let Some(end) = s[i + 2..].find("]]") {
                let inner = &s[i + 2..i + 2 + end];
                if let Some((_, display)) = inner.split_once('|') {
                    out.push_str(display);
                } else {
                    out.push_str(inner);
                }
                i += 2 + end + 2;
                continue;
            }
        }
        out.push_str(&s[i..i + s[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1)]);
        i += s[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    out
}

fn replace_md_links(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        // image? trailing '!' belongs to the image syntax, not the text
        let is_image = out.ends_with('!');
        if is_image {
            out.pop();
        }
        if let Some(close) = after.find(']') {
            let label = &after[..close];
            let after_close = &after[close + 1..];
            if let Some(paren_end) = after_close.strip_prefix('(').and_then(|r| r.find(')')) {
                // [label](url) / ![alt](src) — keep the visible text
                out.push_str(label);
                rest = &after_close[paren_end + 2..];
                continue;
            }
            if after_close.starts_with('[') {
                // [label][ref]
                out.push_str(label);
                if let Some(ref_end) = after_close.find(']') {
                    rest = &after_close[ref_end + 1..];
                    continue;
                }
            }
            out.push('[');
            rest = after;
            continue;
        }
        out.push('[');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NoteImageMeta {
    pub id: Uuid,
    pub note_id: Uuid,
    pub name: String,
    pub mime: String,
    pub size: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NoteImage {
    #[serde(flatten)]
    pub meta: NoteImageMeta,
    pub bytes: Vec<u8>,
}

// ---------- Calendar ----------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Recurrence {
    Daily,
    Weekly,
    EveryNWeeks(u32),
    Monthly,
    Yearly,
    Weekdays,
    Custom,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ReminderKind {
    AtTime,
    FiveMinutes,
    FifteenMinutes,
    ThirtyMinutes,
    OneHour,
    OneDay,
    OneWeek,
}

impl ReminderKind {
    pub fn minutes_before(self) -> i64 {
        match self {
            ReminderKind::AtTime => 0,
            ReminderKind::FiveMinutes => 5,
            ReminderKind::FifteenMinutes => 15,
            ReminderKind::ThirtyMinutes => 30,
            ReminderKind::OneHour => 60,
            ReminderKind::OneDay => 60 * 24,
            ReminderKind::OneWeek => 60 * 24 * 7,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Event {
    pub id: Uuid,
    pub title: String,
    pub notes: String,
    pub location: Option<String>,
    /// ISO-8601 local date-time without tz for all-day events, else UTC instant.
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    pub color: Option<String>,
    pub recurrence: Option<Recurrence>,
    pub reminders: Vec<ReminderKind>,
    pub calendar_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Event {
    pub fn new(title: impl Into<String>, start: DateTime<Utc>, end: DateTime<Utc>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            notes: String::new(),
            location: None,
            start,
            end,
            all_day: false,
            color: None,
            recurrence: None,
            reminders: Vec::new(),
            calendar_id: None,
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Calendar {
    pub id: Uuid,
    pub name: String,
    pub color: String,
    pub visible: bool,
    pub sort_order: i32,
}

impl Calendar {
    pub fn new(name: impl Into<String>, color: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            color: color.into(),
            visible: true,
            sort_order: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::strip_markdown;

    #[test]
    fn strips_inline_markdown() {
        // the Welcome-note leak: Ctrl+N** must not survive into previews
        assert_eq!(strip_markdown("- **Ctrl+N** — new note"), "Ctrl+N — new note");
        assert_eq!(strip_markdown("__bold__ and `code`"), "bold and code");
        assert_eq!(strip_markdown("see [Docs](https://example.com) now"), "see Docs now");
        assert_eq!(strip_markdown("goto [[Welcome to Notes]]"), "goto Welcome to Notes");
        assert_eq!(strip_markdown("goto [[a|Alias]]"), "goto Alias");
        assert_eq!(strip_markdown("- [ ] buy milk"), "buy milk");
        assert_eq!(strip_markdown("- [x] done task"), "done task");
        assert_eq!(strip_markdown("![cat](cat.png) hello"), "cat hello");
    }
}
