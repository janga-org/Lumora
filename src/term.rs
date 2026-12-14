//! Terminal state machine: VT/xterm escape-sequence parser, screen grid,
//! scrollback, modes and inline image placements.

use std::collections::VecDeque;
use std::sync::Arc;

use base64::Engine;
use unicode_width::UnicodeWidthChar;

use crate::graphics::{self, ImageData, KittyCmd, KittyState};
use crate::vector::{self, Canvas, Tek, TekResult};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Color {
    Default,
    Idx(u8),
    Rgb(u8, u8, u8),
}

pub mod attr {
    pub const BOLD: u16 = 1;
    pub const DIM: u16 = 2;
    pub const ITALIC: u16 = 4;
    pub const UNDERLINE: u16 = 8;
    pub const REVERSE: u16 = 16;
    pub const HIDDEN: u16 = 32;
    pub const STRIKE: u16 = 64;
    /// First half of a double-width character.
    pub const WIDE: u16 = 128;
    /// Second half of a double-width character (draw nothing).
    pub const SPACER: u16 = 256;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cell {
    pub c: char,
    pub fg: Color,
    pub bg: Color,
    pub flags: u16,
    /// Combining marks after `c` (index into `Terminal::marks`, 0 = none).
    pub comb: u16,
    /// OSC 8 hyperlink (index into `Terminal::links`, 0 = none).
    pub link: u16,
}

impl Cell {
    pub const BLANK: Cell = Cell { c: ' ', fg: Color::Default, bg: Color::Default, flags: 0, comb: 0, link: 0 };
    fn blank(bg: Color) -> Cell {
        Cell { bg, ..Cell::BLANK }
    }
}

#[derive(Clone)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// The line continues on the next row (soft wrap).
    pub wrapped: bool,
}

impl Row {
    fn new(cols: usize, bg: Color) -> Row {
        Row { cells: vec![Cell::blank(bg); cols], wrapped: false }
    }
    fn resize(&mut self, cols: usize) {
        self.cells.resize(cols, Cell::BLANK);
        if let Some(last) = self.cells.last_mut() {
            if last.flags & attr::WIDE != 0 {
                *last = Cell::BLANK;
            }
        }
    }
}

/// Append-only string table shared by cells (combining marks, links).
/// Index 0 means "none"; when full, new strings are dropped.
#[derive(Default)]
pub struct Interner {
    list: Vec<String>,
    map: std::collections::HashMap<String, u16>,
}

impl Interner {
    const MAX: usize = 16_000;

    pub fn add(&mut self, s: &str) -> u16 {
        if s.is_empty() {
            return 0;
        }
        if let Some(&i) = self.map.get(s) {
            return i;
        }
        if self.list.len() >= Self::MAX {
            return 0;
        }
        self.list.push(s.to_string());
        let i = self.list.len() as u16;
        self.map.insert(s.to_string(), i);
        i
    }

    pub fn get(&self, i: u16) -> &str {
        if i == 0 {
            return "";
        }
        self.list.get(i as usize - 1).map(|s| s.as_str()).unwrap_or("")
    }
}

/// A search hit: absolute line and column range [start, end).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Match {
    pub abs: i64,
    pub start: usize,
    pub end: usize,
}

/// An image anchored to an absolute line (survives scrolling).
pub struct Placement {
    pub img: Arc<ImageData>,
    pub abs_line: i64,
    pub col: usize,
    pub cols: usize,
    pub rows: usize,
    pub alt: bool,
    pub kitty_id: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CursorShape {
    Block,
    Underline,
    Bar,
}

#[derive(Clone, Copy)]
struct Pen {
    fg: Color,
    bg: Color,
    flags: u16,
}

impl Default for Pen {
    fn default() -> Self {
        Pen { fg: Color::Default, bg: Color::Default, flags: 0 }
    }
}

#[derive(Clone, Copy, Default)]
struct Saved {
    x: usize,
    y: usize,
    pen: Pen,
    origin: bool,
    charsets: [bool; 2],
    gl: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Modes {
    pub app_cursor: bool,
    pub app_keypad: bool,
    pub autowrap: bool,
    pub origin: bool,
    pub insert: bool,
    pub newline: bool,
    pub bracketed_paste: bool,
    pub cursor_visible: bool,
    /// 0 = off, 1000 = clicks, 1002 = drag, 1003 = any motion.
    pub mouse: u16,
    pub mouse_sgr: bool,
    pub focus_events: bool,
    pub reverse_video: bool,
}

impl Default for Modes {
    fn default() -> Self {
        Modes {
            app_cursor: false,
            app_keypad: false,
            autowrap: true,
            origin: false,
            insert: false,
            newline: false,
            bracketed_paste: false,
            cursor_visible: true,
            mouse: 0,
            mouse_sgr: false,
            focus_events: false,
            reverse_video: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Ground,
    Esc,
    EscInter,
    Csi,
    Osc,
    OscEsc,
    Str,
    StrEsc,
}

#[derive(Clone, Copy, PartialEq)]
enum StrKind {
    Dcs,
    Apc,
    Ignore,
}

/// Limit for OSC / DCS / APC payloads (inline images can be large).
const MAX_STRING: usize = 64 * 1024 * 1024;
const MAX_PLACEMENTS: usize = 512;
const MAX_KITTY_IMAGES: usize = 256;
/// Pixel memory for all images of one terminal (stored, animated, shown).
const MAX_IMAGE_BYTES: usize = 512 * 1024 * 1024;

pub struct Terminal {
    pub cols: usize,
    pub rows: usize,
    pub cell_w: u32,
    pub cell_h: u32,
    lines: Vec<Row>,
    /// The inactive screen (primary while alt is active, and vice versa).
    other: Vec<Row>,
    pub alt: bool,
    pub scrollback: VecDeque<Row>,
    max_scrollback: usize,
    /// Number of lines ever dropped off the front of the scrollback.
    pub dropped: i64,
    /// How many lines the view is scrolled back (0 = live).
    pub display_offset: usize,
    pub cx: usize,
    pub cy: usize,
    pending_wrap: bool,
    pen: Pen,
    saved: Saved,
    saved_alt: Saved,
    top: usize,
    bottom: usize,
    tabs: Vec<bool>,
    pub modes: Modes,
    pub cursor_shape: CursorShape,
    charsets: [bool; 2],
    gl: usize,
    last_char: char,
    pub title: String,
    /// Bytes the terminal must send back to the application (replies).
    pub output: Vec<u8>,
    /// OSC 52 clipboard write request.
    pub clipboard_set: Option<String>,
    pub bell: bool,
    /// Desktop notification request (OSC 9 / OSC 777): title, body.
    pub notify: Option<(String, String)>,
    /// Combining mark sequences and hyperlink targets used by cells.
    pub marks: Interner,
    pub links: Interner,
    /// Hyperlink applied to newly printed cells (OSC 8).
    link: u16,
    pub placements: Vec<Placement>,
    kitty: KittyState,
    /// Colors reported for OSC 10 / 11 queries.
    pub fg_rgb: [u8; 3],
    pub bg_rgb: [u8; 3],
    /// Tektronix / ReGIS drawing shown over the pane.
    pub vector: Option<Canvas>,
    /// Tektronix mode is active: bytes go to the Tek parser.
    tek: Option<Tek>,
    // parser
    state: State,
    str_kind: StrKind,
    utf8: [u8; 4],
    utf8_len: usize,
    utf8_need: usize,
    inter: Vec<u8>,
    buf: Vec<u8>,
}

impl Terminal {
    pub fn new(cols: usize, rows: usize, scrollback: usize) -> Terminal {
        let cols = cols.max(2);
        let rows = rows.max(1);
        Terminal {
            cols,
            rows,
            cell_w: 8,
            cell_h: 16,
            lines: (0..rows).map(|_| Row::new(cols, Color::Default)).collect(),
            other: (0..rows).map(|_| Row::new(cols, Color::Default)).collect(),
            alt: false,
            scrollback: VecDeque::new(),
            max_scrollback: scrollback,
            dropped: 0,
            display_offset: 0,
            cx: 0,
            cy: 0,
            pending_wrap: false,
            pen: Pen::default(),
            saved: Saved::default(),
            saved_alt: Saved::default(),
            top: 0,
            bottom: rows - 1,
            tabs: (0..cols).map(|i| i % 8 == 0).collect(),
            modes: Modes::default(),
            cursor_shape: CursorShape::Block,
            charsets: [false; 2],
            gl: 0,
            last_char: ' ',
            title: String::new(),
            output: Vec::new(),
            clipboard_set: None,
            bell: false,
            notify: None,
            marks: Interner::default(),
            links: Interner::default(),
            link: 0,
            placements: Vec::new(),
            kitty: KittyState::default(),
            fg_rgb: [0xdd, 0xdd, 0xdd],
            bg_rgb: [0x1e, 0x1e, 0x1e],
            vector: None,
            tek: None,
            state: State::Ground,
            str_kind: StrKind::Ignore,
            utf8: [0; 4],
            utf8_len: 0,
            utf8_need: 0,
            inter: Vec::new(),
            buf: Vec::new(),
        }
    }

    // ------------------------------------------------------------------
    // Public accessors used by renderers and the multiplexer
    // ------------------------------------------------------------------

    /// Absolute line index of screen row `y`.
    pub fn abs_of_screen(&self, y: usize) -> i64 {
        self.dropped + self.scrollback.len() as i64 + y as i64
    }

    /// Absolute line index of the first visible row.
    pub fn top_visible_abs(&self) -> i64 {
        self.abs_of_screen(0) - self.display_offset as i64
    }

    /// Row at an absolute line index, if still stored.
    pub fn row_at_abs(&self, abs: i64) -> Option<&Row> {
        let idx = abs - self.dropped;
        if idx < 0 {
            return None;
        }
        let idx = idx as usize;
        if idx < self.scrollback.len() {
            self.scrollback.get(idx)
        } else {
            self.lines.get(idx - self.scrollback.len())
        }
    }

    /// The row shown at visible position `r` (taking scrollback view into account).
    pub fn visible_row(&self, r: usize) -> Option<&Row> {
        self.row_at_abs(self.top_visible_abs() + r as i64)
    }

    pub fn scroll_view(&mut self, delta: isize) {
        if self.alt {
            return;
        }
        let max = self.scrollback.len() as isize;
        self.display_offset = (self.display_offset as isize + delta).clamp(0, max) as usize;
    }

    pub fn clear_scrollback(&mut self) {
        self.dropped += self.scrollback.len() as i64;
        self.scrollback.clear();
        self.display_offset = 0;
        let d = self.dropped;
        self.placements.retain(|p| p.alt || p.abs_line + p.rows as i64 > d);
    }

    /// Text between two absolute positions (inclusive), for copying.
    pub fn text_range(&self, start: (i64, usize), end: (i64, usize)) -> String {
        let (s, e) = if start <= end { (start, end) } else { (end, start) };
        let mut out = String::new();
        for abs in s.0..=e.0 {
            let Some(row) = self.row_at_abs(abs) else { continue };
            let from = if abs == s.0 { s.1 } else { 0 };
            let to = if abs == e.0 { e.1.min(row.cells.len().saturating_sub(1)) } else { row.cells.len().saturating_sub(1) };
            let mut line = String::new();
            for x in from..=to.min(row.cells.len().saturating_sub(1)) {
                if from > to {
                    break;
                }
                let c = row.cells[x];
                if c.flags & attr::SPACER != 0 {
                    continue;
                }
                line.push(c.c);
                line.push_str(self.marks.get(c.comb));
            }
            let wrapped = row.wrapped && abs != e.0;
            if !wrapped {
                let trimmed = line.trim_end_matches(' ').len();
                line.truncate(trimmed);
            }
            out.push_str(&line);
            if abs != e.0 && !wrapped {
                out.push('\n');
            }
        }
        out
    }

    /// Absolute line range currently stored (scrollback and screen).
    pub fn abs_range(&self) -> (i64, i64) {
        (self.dropped, self.dropped + self.scrollback.len() as i64 + self.rows as i64)
    }

    /// Case-insensitive search through scrollback and screen. Matches do
    /// not cross line ends. At most `limit` hits, oldest first.
    pub fn find(&self, query: &str, limit: usize) -> Vec<Match> {
        let q: Vec<char> = query.chars().flat_map(|c| c.to_lowercase()).collect();
        let mut out = Vec::new();
        if q.is_empty() {
            return out;
        }
        let (a, b) = self.abs_range();
        for abs in a..b {
            let Some(row) = self.row_at_abs(abs) else { continue };
            // characters with their columns (spacers skipped)
            let mut chars: Vec<(char, usize)> = Vec::with_capacity(row.cells.len());
            for (x, c) in row.cells.iter().enumerate() {
                if c.flags & attr::SPACER == 0 {
                    for l in c.c.to_lowercase() {
                        chars.push((l, x));
                    }
                }
            }
            if chars.len() < q.len() {
                continue;
            }
            let mut i = 0;
            while i + q.len() <= chars.len() {
                if chars[i..i + q.len()].iter().zip(&q).all(|(a, b)| a.0 == *b) {
                    let last = chars[i + q.len() - 1].1;
                    let w = if row.cells[last].flags & attr::WIDE != 0 { 2 } else { 1 };
                    out.push(Match { abs, start: chars[i].1, end: last + w });
                    if out.len() >= limit {
                        return out;
                    }
                    i += q.len();
                } else {
                    i += 1;
                }
            }
        }
        out
    }

    /// Scroll the view so that absolute line `abs` is visible (centered).
    pub fn reveal(&mut self, abs: i64) {
        let top_live = self.dropped + self.scrollback.len() as i64;
        if abs >= top_live {
            self.display_offset = 0;
            return;
        }
        let want_top = (abs - self.rows as i64 / 2).max(self.dropped);
        self.display_offset = (top_live - want_top).clamp(0, self.scrollback.len() as i64) as usize;
    }

    /// Link under a cell: an OSC 8 hyperlink, or a URL written in the text.
    /// Returns the target and the column range it covers.
    pub fn link_at(&self, abs: i64, col: usize) -> Option<(String, usize, usize)> {
        let row = self.row_at_abs(abs)?;
        let cell = row.cells.get(col)?;
        if cell.link != 0 {
            let (mut a, mut b) = (col, col);
            while a > 0 && row.cells[a - 1].link == cell.link {
                a -= 1;
            }
            while b + 1 < row.cells.len() && row.cells[b + 1].link == cell.link {
                b += 1;
            }
            return Some((self.links.get(cell.link).to_string(), a, b + 1));
        }
        let text: Vec<char> = row.cells.iter().map(|c| c.c).collect();
        let s: String = text.iter().collect();
        for scheme in ["https://", "http://", "file://", "ftp://", "mailto:"] {
            let mut from = 0;
            while let Some(p) = s[from..].find(scheme) {
                let start_byte = from + p;
                let start = s[..start_byte].chars().count();
                let mut end = start;
                while end < text.len() && !text[end].is_whitespace() && !"\"'<>`{}|^".contains(text[end]) && row.cells[end].flags & attr::SPACER == 0 {
                    end += 1;
                }
                // trailing punctuation is usually not part of the URL
                while end > start && ".,;:!?)]".contains(text[end - 1]) {
                    if text[end - 1] == ')' && text[start..end].contains(&'(') {
                        break;
                    }
                    end -= 1;
                }
                if col >= start && col < end && end - start > scheme.len() {
                    return Some((text[start..end].iter().collect(), start, end));
                }
                from = start_byte + scheme.len();
            }
        }
        None
    }

    /// Word boundaries around an absolute position (for double-click).
    pub fn word_at(&self, abs: i64, col: usize) -> Option<(usize, usize)> {
        let row = self.row_at_abs(abs)?;
        let is_word = |c: char| !c.is_whitespace() && !"\"'`()[]{}<>|│,;".contains(c);
        if col >= row.cells.len() || !is_word(row.cells[col].c) {
            return None;
        }
        let mut a = col;
        while a > 0 && is_word(row.cells[a - 1].c) {
            a -= 1;
        }
        let mut b = col;
        while b + 1 < row.cells.len() && is_word(row.cells[b + 1].c) {
            b += 1;
        }
        Some((a, b))
    }

    pub fn resize(&mut self, cols: usize, rows: usize, cell_w: u32, cell_h: u32) {
        self.cell_w = cell_w.max(1);
        self.cell_h = cell_h.max(1);
        let cols = cols.max(2);
        let rows = rows.max(1);
        if cols == self.cols && rows == self.rows {
            return;
        }
        for r in self.lines.iter_mut().chain(self.other.iter_mut()) {
            r.resize(cols);
        }
        // Shrink: push lines that would fall below the cursor off the top.
        if rows < self.rows {
            let shift = (self.cy + 1).saturating_sub(rows);
            for _ in 0..shift {
                let row = self.lines.remove(0);
                if !self.alt {
                    self.push_scrollback(row);
                }
            }
            self.cy -= shift;
            self.lines.truncate(rows);
            let other_shift = self.other.len().saturating_sub(rows);
            if self.alt {
                // `other` is the primary screen: keep its bottom part in history.
                for _ in 0..other_shift {
                    let row = self.other.remove(0);
                    self.push_scrollback(row);
                }
            } else {
                self.other.truncate(rows);
            }
        }
        while self.lines.len() < rows {
            self.lines.push(Row::new(cols, Color::Default));
        }
        while self.other.len() < rows {
            self.other.push(Row::new(cols, Color::Default));
        }
        self.cols = cols;
        self.rows = rows;
        self.top = 0;
        self.bottom = rows - 1;
        self.tabs = (0..cols).map(|i| i % 8 == 0).collect();
        self.cx = self.cx.min(cols - 1);
        self.cy = self.cy.min(rows - 1);
        self.pending_wrap = false;
        self.display_offset = self.display_offset.min(self.scrollback.len());
    }

    // ------------------------------------------------------------------
    // Parser
    // ------------------------------------------------------------------

    pub fn feed(&mut self, data: &[u8]) {
        for &b in data {
            self.step(b);
        }
    }

    pub fn tek_active(&self) -> bool {
        self.tek.is_some()
    }

    /// Tektronix graphic input: a crosshair is waiting for a key.
    pub fn tek_gin(&self) -> bool {
        self.tek.as_ref().map(|t| t.gin).unwrap_or(false)
    }

    /// Answer GIN with `key` at canvas position (x, y).
    pub fn gin_report(&mut self, key: u8, x: f32, y: f32) -> Vec<u8> {
        match (self.tek.as_mut(), self.vector.as_ref()) {
            (Some(t), Some(cv)) => t.gin_report(key, x, y, cv),
            _ => Vec::new(),
        }
    }

    fn step(&mut self, b: u8) {
        if let Some(tek) = self.tek.as_mut() {
            let cv = self.vector.get_or_insert_with(|| Canvas::new(vector::Kind::Tek));
            if let TekResult::Exit = tek.byte(b, cv) {
                self.tek = None;
                return;
            }
            if tek.enq {
                let r = tek.status_report(cv);
                self.output.extend_from_slice(&r);
            }
            return;
        }
        match self.state {
            State::Ground => self.ground(b),
            State::Esc => {
                match b {
                    0x18 | 0x1a => self.state = State::Ground,
                    0x1b => {}
                    0x00..=0x1f => self.execute(b),
                    0x20..=0x2f => {
                        self.inter.push(b);
                        self.state = State::EscInter;
                    }
                    b'[' => {
                        self.buf.clear();
                        self.state = State::Csi;
                    }
                    b']' => {
                        self.buf.clear();
                        self.state = State::Osc;
                    }
                    b'P' => self.start_str(StrKind::Dcs),
                    b'_' => self.start_str(StrKind::Apc),
                    b'^' | b'X' => self.start_str(StrKind::Ignore),
                    _ => {
                        self.state = State::Ground;
                        self.esc_dispatch(b);
                    }
                }
            }
            State::EscInter => match b {
                0x20..=0x2f => {
                    // real sequences have one or two; keep a few at most
                    if self.inter.len() < 4 {
                        self.inter.push(b);
                    }
                }
                0x30..=0x7e => {
                    self.state = State::Ground;
                    self.esc_dispatch(b);
                }
                0x1b => self.enter_esc(),
                0x18 | 0x1a => self.state = State::Ground,
                0x00..=0x1f => self.execute(b),
                _ => self.state = State::Ground,
            },
            State::Csi => match b {
                0x20..=0x3f => {
                    if self.buf.len() < 256 {
                        self.buf.push(b);
                    }
                }
                0x40..=0x7e => {
                    self.state = State::Ground;
                    self.csi_dispatch(b);
                }
                0x1b => self.enter_esc(),
                0x18 | 0x1a => self.state = State::Ground,
                0x00..=0x1f => self.execute(b),
                _ => {}
            },
            State::Osc => match b {
                0x07 => {
                    self.state = State::Ground;
                    self.osc_dispatch();
                }
                0x1b => self.state = State::OscEsc,
                0x18 | 0x1a => self.state = State::Ground,
                _ => {
                    if self.buf.len() < MAX_STRING {
                        self.buf.push(b);
                    }
                }
            },
            State::OscEsc => {
                self.state = State::Ground;
                self.osc_dispatch();
                if b != b'\\' {
                    self.enter_esc();
                    self.step(b);
                }
            }
            State::Str => match b {
                0x1b => self.state = State::StrEsc,
                0x18 | 0x1a => self.state = State::Ground,
                _ => {
                    if self.str_kind != StrKind::Ignore && self.buf.len() < MAX_STRING {
                        self.buf.push(b);
                    }
                }
            },
            State::StrEsc => {
                self.state = State::Ground;
                self.str_dispatch();
                if b != b'\\' {
                    self.enter_esc();
                    self.step(b);
                }
            }
        }
    }

    fn enter_esc(&mut self) {
        self.inter.clear();
        self.state = State::Esc;
    }

    fn start_str(&mut self, kind: StrKind) {
        self.buf.clear();
        self.str_kind = kind;
        self.state = State::Str;
    }

    fn ground(&mut self, b: u8) {
        if self.utf8_need > 0 {
            if b & 0xc0 == 0x80 {
                self.utf8[self.utf8_len] = b;
                self.utf8_len += 1;
                if self.utf8_len == self.utf8_need {
                    self.utf8_need = 0;
                    let c = std::str::from_utf8(&self.utf8[..self.utf8_len])
                        .ok()
                        .and_then(|s| s.chars().next())
                        .unwrap_or('\u{fffd}');
                    self.print(c);
                }
                return;
            }
            self.utf8_need = 0;
            self.print('\u{fffd}');
        }
        match b {
            0x1b => self.enter_esc(),
            0x00..=0x1f | 0x7f => self.execute(b),
            0x20..=0x7e => self.print(b as char),
            0xc2..=0xdf | 0xe0..=0xef | 0xf0..=0xf4 => {
                self.utf8[0] = b;
                self.utf8_len = 1;
                self.utf8_need = if b < 0xe0 { 2 } else if b < 0xf0 { 3 } else { 4 };
            }
            _ => self.print('\u{fffd}'),
        }
    }

    fn execute(&mut self, b: u8) {
        match b {
            0x07 => self.bell = true,
            0x08 => {
                if self.cx > 0 {
                    self.cx -= 1;
                }
                self.pending_wrap = false;
            }
            0x09 => self.tab_forward(1),
            0x0a..=0x0c => {
                self.linefeed();
                if self.modes.newline {
                    self.cx = 0;
                }
            }
            0x0d => {
                self.cx = 0;
                self.pending_wrap = false;
            }
            0x0e => self.gl = 1,
            0x0f => self.gl = 0,
            _ => {}
        }
    }

    // ------------------------------------------------------------------
    // Printing and cursor movement
    // ------------------------------------------------------------------

    fn print(&mut self, c: char) {
        let c = if self.charsets[self.gl] { dec_special(c) } else { c };
        let w = match c.width() {
            Some(w) if w > 0 => w.min(2),
            _ => return self.combine(c),
        };
        if self.display_offset > 0 && !self.alt {
            // keep scrolled-back view stable; new output does not jump
        }
        if self.pending_wrap && self.modes.autowrap {
            self.lines[self.cy].wrapped = true;
            self.cx = 0;
            self.linefeed();
        }
        self.pending_wrap = false;
        if w == 2 && self.cx + 1 >= self.cols {
            if self.modes.autowrap {
                let bg = self.pen.bg;
                self.lines[self.cy].cells[self.cx] = Cell::blank(bg);
                self.lines[self.cy].wrapped = true;
                self.cx = 0;
                self.linefeed();
            } else {
                self.cx = self.cols - 2;
            }
        }
        if self.modes.insert {
            self.insert_blanks(w);
        }
        self.fix_wide_overwrite(self.cx);
        if w == 2 {
            self.fix_wide_overwrite(self.cx + 1);
        }
        let pen = self.pen;
        let row = &mut self.lines[self.cy];
        let link = self.link;
        row.cells[self.cx] = Cell { c, fg: pen.fg, bg: pen.bg, flags: pen.flags | if w == 2 { attr::WIDE } else { 0 }, comb: 0, link };
        if w == 2 {
            row.cells[self.cx + 1] = Cell { c: ' ', fg: pen.fg, bg: pen.bg, flags: pen.flags | attr::SPACER, comb: 0, link };
        }
        self.last_char = c;
        self.cx += w;
        if self.cx >= self.cols {
            self.cx = self.cols - 1;
            self.pending_wrap = true;
        }
    }

    /// A zero-width character joins the previously printed cell: it is
    /// composed into one character when Unicode allows (Vietnamese tones,
    /// Hangul conjoining jamo, é = e + ´), otherwise kept as a mark.
    fn combine(&mut self, c: char) {
        use unicode_normalization::UnicodeNormalization;
        // the cell just written: left of the cursor, or under it when the
        // next print would wrap
        let mut x = if self.pending_wrap { self.cx } else if self.cx > 0 { self.cx - 1 } else { return };
        let y = self.cy;
        if self.lines[y].cells[x].flags & attr::SPACER != 0 && x > 0 {
            x -= 1;
        }
        let cell = self.lines[y].cells[x];
        if cell.c == ' ' && cell.comb == 0 {
            return;
        }
        let mut seq = String::new();
        seq.push(cell.c);
        seq.push_str(self.marks.get(cell.comb));
        if seq.chars().count() >= 16 {
            return;
        }
        seq.push(c);
        let nfc: String = seq.nfc().collect();
        let mut it = nfc.chars();
        let base = it.next().unwrap_or(cell.c);
        let rest: String = it.collect();
        let comb = self.marks.add(&rest);
        let cells = &mut self.lines[y].cells;
        cells[x].c = base;
        cells[x].comb = comb;
        // a jamo leading consonant is already wide; precomposed Latin stays narrow
        let w = base.width().unwrap_or(1);
        if w == 2 && cells[x].flags & attr::WIDE == 0 && x + 1 < cells.len() {
            cells[x].flags |= attr::WIDE;
            cells[x + 1] = Cell { c: ' ', flags: (cells[x].flags & !attr::WIDE) | attr::SPACER, comb: 0, ..cells[x] };
            if !self.pending_wrap {
                self.cx = (x + 2).min(self.cols - 1);
            }
        }
    }

    /// Writing over half of a wide character clears the other half.
    fn fix_wide_overwrite(&mut self, x: usize) {
        let row = &mut self.lines[self.cy];
        if x >= row.cells.len() {
            return;
        }
        let f = row.cells[x].flags;
        if f & attr::SPACER != 0 && x > 0 {
            row.cells[x - 1].c = ' ';
            row.cells[x - 1].flags &= !attr::WIDE;
        }
        if f & attr::WIDE != 0 && x + 1 < row.cells.len() {
            row.cells[x + 1].c = ' ';
            row.cells[x + 1].flags &= !attr::SPACER;
        }
    }

    fn linefeed(&mut self) {
        self.pending_wrap = false;
        if self.cy == self.bottom {
            self.scroll_up(1);
        } else if self.cy + 1 < self.rows {
            self.cy += 1;
        }
    }

    fn reverse_index(&mut self) {
        self.pending_wrap = false;
        if self.cy == self.top {
            self.scroll_down(1);
        } else if self.cy > 0 {
            self.cy -= 1;
        }
    }

    fn push_scrollback(&mut self, row: Row) {
        if self.max_scrollback == 0 {
            self.dropped += 1;
            return;
        }
        self.scrollback.push_back(row);
        if self.display_offset > 0 {
            self.display_offset += 1;
        }
        if self.scrollback.len() > self.max_scrollback {
            self.scrollback.pop_front();
            self.dropped += 1;
            let d = self.dropped;
            self.placements.retain(|p| p.alt || p.abs_line + p.rows as i64 > d);
        }
        self.display_offset = self.display_offset.min(self.scrollback.len());
    }

    fn scroll_up(&mut self, n: usize) {
        let n = n.min(self.bottom - self.top + 1);
        let bg = self.pen.bg;
        for _ in 0..n {
            let row = self.lines.remove(self.top);
            if self.top == 0 && !self.alt {
                self.push_scrollback(row);
            }
            self.lines.insert(self.bottom, Row::new(self.cols, bg));
        }
    }

    fn scroll_down(&mut self, n: usize) {
        let n = n.min(self.bottom - self.top + 1);
        let bg = self.pen.bg;
        for _ in 0..n {
            self.lines.remove(self.bottom);
            self.lines.insert(self.top, Row::new(self.cols, bg));
        }
    }

    fn tab_forward(&mut self, n: usize) {
        for _ in 0..n {
            let mut x = self.cx + 1;
            while x < self.cols - 1 && !self.tabs[x] {
                x += 1;
            }
            self.cx = x.min(self.cols - 1);
        }
        self.pending_wrap = false;
    }

    fn tab_backward(&mut self, n: usize) {
        for _ in 0..n {
            let mut x = self.cx.saturating_sub(1);
            while x > 0 && !self.tabs[x] {
                x -= 1;
            }
            self.cx = x;
        }
        self.pending_wrap = false;
    }

    fn goto(&mut self, x: usize, y: usize) {
        let (minr, maxr) = if self.modes.origin { (self.top, self.bottom) } else { (0, self.rows - 1) };
        let y = if self.modes.origin { y + self.top } else { y };
        self.cx = x.min(self.cols - 1);
        self.cy = y.clamp(minr, maxr);
        self.pending_wrap = false;
    }

    fn insert_blanks(&mut self, n: usize) {
        let bg = self.pen.bg;
        let x = self.cx;
        let row = &mut self.lines[self.cy];
        let n = n.min(row.cells.len() - x);
        for _ in 0..n {
            row.cells.pop();
            row.cells.insert(x, Cell::blank(bg));
        }
    }

    fn erase_cells(&mut self, y: usize, from: usize, to: usize) {
        let bg = self.pen.bg;
        let row = &mut self.lines[y];
        let to = to.min(row.cells.len());
        for c in &mut row.cells[from.min(to)..to] {
            *c = Cell::blank(bg);
        }
        if from == 0 && to == row.cells.len() {
            row.wrapped = false;
        }
    }

    fn remove_placements_on_screen(&mut self) {
        let top = self.abs_of_screen(0);
        let bot = self.abs_of_screen(self.rows);
        let alt = self.alt;
        self.placements.retain(|p| p.alt != alt || p.abs_line + p.rows as i64 <= top || p.abs_line >= bot);
    }

    fn save_cursor(&mut self) {
        let s = Saved { x: self.cx, y: self.cy, pen: self.pen, origin: self.modes.origin, charsets: self.charsets, gl: self.gl };
        if self.alt {
            self.saved_alt = s;
        } else {
            self.saved = s;
        }
    }

    fn restore_cursor(&mut self) {
        let s = if self.alt { self.saved_alt } else { self.saved };
        self.cx = s.x.min(self.cols - 1);
        self.cy = s.y.min(self.rows - 1);
        self.pen = s.pen;
        self.modes.origin = s.origin;
        self.charsets = s.charsets;
        self.gl = s.gl;
        self.pending_wrap = false;
    }

    fn set_alt(&mut self, on: bool, save: bool, clear: bool) {
        if on == self.alt {
            return;
        }
        if on {
            if save {
                self.save_cursor();
            }
            std::mem::swap(&mut self.lines, &mut self.other);
            self.alt = true;
            self.display_offset = 0;
            let cols = self.cols;
            for r in &mut self.lines {
                *r = Row::new(cols, Color::Default);
            }
        } else {
            if clear {
                let cols = self.cols;
                for r in &mut self.lines {
                    *r = Row::new(cols, Color::Default);
                }
            }
            std::mem::swap(&mut self.lines, &mut self.other);
            self.alt = false;
            self.placements.retain(|p| !p.alt);
            if save {
                self.restore_cursor();
            }
        }
        self.top = 0;
        self.bottom = self.rows - 1;
    }

    fn reset(&mut self) {
        self.link = 0;
        let (cols, rows, max, cw, ch) = (self.cols, self.rows, self.max_scrollback, self.cell_w, self.cell_h);
        let (fg, bg) = (self.fg_rgb, self.bg_rgb);
        let sb = std::mem::take(&mut self.scrollback);
        let dropped = self.dropped;
        *self = Terminal::new(cols, rows, max);
        self.scrollback = sb;
        self.dropped = dropped;
        self.cell_w = cw;
        self.cell_h = ch;
        self.fg_rgb = fg;
        self.bg_rgb = bg;
    }

    // ------------------------------------------------------------------
    // ESC / CSI dispatch
    // ------------------------------------------------------------------

    fn esc_dispatch(&mut self, b: u8) {
        let inter = std::mem::take(&mut self.inter);
        match (inter.first().copied(), b) {
            (None, b'7') => self.save_cursor(),
            (None, b'8') => self.restore_cursor(),
            (None, b'D') => self.linefeed(),
            (None, b'E') => {
                self.cx = 0;
                self.linefeed();
            }
            (None, b'H') => {
                if self.cx < self.cols {
                    self.tabs[self.cx] = true;
                }
            }
            (None, b'M') => self.reverse_index(),
            (None, b'c') => self.reset(),
            (None, b'=') => self.modes.app_keypad = true,
            (None, b'>') => self.modes.app_keypad = false,
            (Some(b'('), c) => self.charsets[0] = c == b'0',
            (Some(b')'), c) => self.charsets[1] = c == b'0',
            (Some(b'#'), b'8') => {
                for r in &mut self.lines {
                    for c in &mut r.cells {
                        *c = Cell { c: 'E', ..Cell::BLANK };
                    }
                }
            }
            _ => {}
        }
    }

    fn csi_dispatch(&mut self, fin: u8) {
        let raw = std::mem::take(&mut self.buf);
        let mut private = 0u8;
        let mut inter = 0u8;
        let mut params: Vec<Vec<u32>> = Vec::new();
        let mut cur: Vec<u32> = Vec::new();
        let mut num: Option<u32> = None;
        for (i, &b) in raw.iter().enumerate() {
            match b {
                b'0'..=b'9' => num = Some(num.unwrap_or(0).saturating_mul(10).saturating_add((b - b'0') as u32)),
                b':' => {
                    cur.push(num.take().unwrap_or(0));
                }
                b';' => {
                    cur.push(num.take().unwrap_or(0));
                    params.push(std::mem::take(&mut cur));
                }
                b'<' | b'=' | b'>' | b'?' if i == 0 => private = b,
                0x20..=0x2f => inter = b,
                _ => {}
            }
        }
        if num.is_some() || !cur.is_empty() || !params.is_empty() {
            cur.push(num.unwrap_or(0));
            params.push(cur);
        }
        let p = |i: usize, d: u32| -> u32 {
            match params.get(i).and_then(|v| v.first()) {
                Some(&0) | None => d,
                Some(&v) => v,
            }
        };
        let n1 = p(0, 1) as usize;

        match (private, inter, fin) {
            (0, 0, b'@') => self.insert_blanks(n1),
            (0, 0, b'A') => {
                let min = if self.cy >= self.top { self.top } else { 0 };
                self.cy = self.cy.saturating_sub(n1).max(min);
                self.pending_wrap = false;
            }
            (0, 0, b'B') | (0, 0, b'e') => {
                let max = if self.cy <= self.bottom { self.bottom } else { self.rows - 1 };
                self.cy = (self.cy + n1).min(max);
                self.pending_wrap = false;
            }
            (0, 0, b'C') | (0, 0, b'a') => {
                self.cx = (self.cx + n1).min(self.cols - 1);
                self.pending_wrap = false;
            }
            (0, 0, b'D') => {
                self.cx = self.cx.saturating_sub(n1);
                self.pending_wrap = false;
            }
            (0, 0, b'E') => {
                self.cy = (self.cy + n1).min(self.bottom.max(self.cy));
                self.cx = 0;
                self.pending_wrap = false;
            }
            (0, 0, b'F') => {
                self.cy = self.cy.saturating_sub(n1).max(if self.cy >= self.top { self.top } else { 0 });
                self.cx = 0;
                self.pending_wrap = false;
            }
            (0, 0, b'G') | (0, 0, b'`') => {
                self.cx = (n1 - 1).min(self.cols - 1);
                self.pending_wrap = false;
            }
            (0, 0, b'H') | (0, 0, b'f') => self.goto(p(1, 1) as usize - 1, n1 - 1),
            (0, 0, b'I') => self.tab_forward(n1),
            (0, 0, b'Z') => self.tab_backward(n1),
            (0, 0, b'J') | (b'?', 0, b'J') => {
                let (cx, cy, rows, cols) = (self.cx, self.cy, self.rows, self.cols);
                match p(0, 0) {
                    0 => {
                        self.erase_cells(cy, cx, cols);
                        for y in cy + 1..rows {
                            self.erase_cells(y, 0, cols);
                        }
                    }
                    1 => {
                        for y in 0..cy {
                            self.erase_cells(y, 0, cols);
                        }
                        self.erase_cells(cy, 0, cx + 1);
                    }
                    2 => {
                        for y in 0..rows {
                            self.erase_cells(y, 0, cols);
                        }
                        self.remove_placements_on_screen();
                        self.vector = None;
                    }
                    3 => self.clear_scrollback(),
                    _ => {}
                }
                self.pending_wrap = false;
            }
            (0, 0, b'K') | (b'?', 0, b'K') => {
                let (cx, cy, cols) = (self.cx, self.cy, self.cols);
                match p(0, 0) {
                    0 => self.erase_cells(cy, cx, cols),
                    1 => self.erase_cells(cy, 0, cx + 1),
                    2 => self.erase_cells(cy, 0, cols),
                    _ => {}
                }
                self.pending_wrap = false;
            }
            (0, 0, b'L') | (0, 0, b'M') => {
                if self.cy >= self.top && self.cy <= self.bottom {
                    let saved_top = self.top;
                    self.top = self.cy;
                    if fin == b'L' {
                        self.scroll_down(n1);
                    } else {
                        let alt = self.alt;
                        // DL never feeds the scrollback.
                        self.alt = true;
                        self.scroll_up(n1);
                        self.alt = alt;
                    }
                    self.top = saved_top;
                    self.cx = 0;
                    self.pending_wrap = false;
                }
            }
            (0, 0, b'P') => {
                let bg = self.pen.bg;
                let x = self.cx;
                let row = &mut self.lines[self.cy];
                let n = n1.min(row.cells.len() - x);
                for _ in 0..n {
                    row.cells.remove(x);
                    row.cells.push(Cell::blank(bg));
                }
                self.pending_wrap = false;
            }
            (0, 0, b'S') => self.scroll_up_region_only(n1),
            (0, 0, b'T') => self.scroll_down(n1),
            (0, 0, b'X') => {
                let (cx, cy) = (self.cx, self.cy);
                self.erase_cells(cy, cx, cx + n1);
                self.pending_wrap = false;
            }
            (0, 0, b'b') => {
                let c = self.last_char;
                for _ in 0..n1.min(65535) {
                    self.print(c);
                }
            }
            (0, 0, b'c') => self.output.extend_from_slice(b"\x1b[?62;4;22c"),
            (b'>', 0, b'c') => self.output.extend_from_slice(b"\x1b[>1;10;0c"),
            (0, 0, b'd') => {
                let x = self.cx;
                self.goto(x, n1 - 1);
            }
            (0, 0, b'g') => match p(0, 0) {
                0 => {
                    if self.cx < self.cols {
                        self.tabs[self.cx] = false;
                    }
                }
                3 => self.tabs.iter_mut().for_each(|t| *t = false),
                _ => {}
            },
            (0, 0, b'h') | (0, 0, b'l') => {
                let on = fin == b'h';
                for v in &params {
                    match v.first().copied().unwrap_or(0) {
                        4 => self.modes.insert = on,
                        20 => self.modes.newline = on,
                        _ => {}
                    }
                }
            }
            (b'?', 0, b'h') | (b'?', 0, b'l') => {
                let on = fin == b'h';
                for v in &params {
                    self.set_private_mode(v.first().copied().unwrap_or(0), on);
                }
            }
            (0, 0, b'm') => self.sgr(&params),
            (0, 0, b'n') => match p(0, 0) {
                5 => self.output.extend_from_slice(b"\x1b[0n"),
                6 => {
                    let y = if self.modes.origin { self.cy - self.top } else { self.cy };
                    let s = format!("\x1b[{};{}R", y + 1, self.cx + 1);
                    self.output.extend_from_slice(s.as_bytes());
                }
                _ => {}
            },
            (0, 0, b'r') => {
                let top = p(0, 1) as usize - 1;
                let bot = (p(1, self.rows as u32) as usize).min(self.rows) - 1;
                if top < bot {
                    self.top = top;
                    self.bottom = bot;
                    self.goto(0, 0);
                }
            }
            (0, 0, b's') => self.save_cursor(),
            (0, 0, b'u') => self.restore_cursor(),
            (0, 0, b't') => {
                let s = match p(0, 0) {
                    14 => format!("\x1b[4;{};{}t", self.rows as u32 * self.cell_h, self.cols as u32 * self.cell_w),
                    16 => format!("\x1b[6;{};{}t", self.cell_h, self.cell_w),
                    18 => format!("\x1b[8;{};{}t", self.rows, self.cols),
                    _ => String::new(),
                };
                self.output.extend_from_slice(s.as_bytes());
            }
            (0, b' ', b'q') => {
                self.cursor_shape = match p(0, 1) {
                    3 | 4 => CursorShape::Underline,
                    5 | 6 => CursorShape::Bar,
                    _ => CursorShape::Block,
                }
            }
            (b'?', b'$', b'p') => {
                let m = p(0, 0);
                let st = match self.private_mode(m) {
                    Some(true) => 1,
                    Some(false) => 2,
                    None => 0,
                };
                let s = format!("\x1b[?{};{}$y", m, st);
                self.output.extend_from_slice(s.as_bytes());
            }
            _ => log::debug!("unhandled CSI {:?} {:?} {}", private as char, params, fin as char),
        }
    }

    /// CSI S: scroll the region up without adding to scrollback.
    fn scroll_up_region_only(&mut self, n: usize) {
        let alt = self.alt;
        self.alt = true;
        self.scroll_up(n);
        self.alt = alt;
    }

    fn private_mode(&self, m: u32) -> Option<bool> {
        Some(match m {
            1 => self.modes.app_cursor,
            5 => self.modes.reverse_video,
            6 => self.modes.origin,
            7 => self.modes.autowrap,
            25 => self.modes.cursor_visible,
            47 | 1047 | 1049 => self.alt,
            1000 => self.modes.mouse == 1000,
            1002 => self.modes.mouse == 1002,
            1003 => self.modes.mouse == 1003,
            1004 => self.modes.focus_events,
            1006 => self.modes.mouse_sgr,
            2004 => self.modes.bracketed_paste,
            2026 => false,
            38 => self.tek.is_some(),
            _ => return None,
        })
    }

    fn set_private_mode(&mut self, m: u32, on: bool) {
        match m {
            1 => self.modes.app_cursor = on,
            5 => self.modes.reverse_video = on,
            6 => {
                self.modes.origin = on;
                self.goto(0, 0);
            }
            7 => self.modes.autowrap = on,
            25 => self.modes.cursor_visible = on,
            47 => self.set_alt(on, false, false),
            1047 => self.set_alt(on, false, true),
            1048 => {
                if on {
                    self.save_cursor()
                } else {
                    self.restore_cursor()
                }
            }
            1049 => self.set_alt(on, true, true),
            1000 | 1002 | 1003 => self.modes.mouse = if on { m as u16 } else { 0 },
            1004 => self.modes.focus_events = on,
            1006 => self.modes.mouse_sgr = on,
            2004 => self.modes.bracketed_paste = on,
            38 => {
                if on {
                    let mut cv = Canvas::new(vector::Kind::Tek);
                    let mut tek = Tek::new(self.fg_rgb);
                    tek.reset_page(&mut cv);
                    self.vector = Some(cv);
                    self.tek = Some(tek);
                } else {
                    self.tek = None;
                }
            }
            _ => {}
        }
    }

    fn sgr(&mut self, params: &[Vec<u32>]) {
        if params.is_empty() {
            self.pen = Pen::default();
            return;
        }
        let mut i = 0;
        while i < params.len() {
            let p = &params[i];
            let code = p[0];
            match code {
                0 => self.pen = Pen::default(),
                1 => self.pen.flags |= attr::BOLD,
                2 => self.pen.flags |= attr::DIM,
                3 => self.pen.flags |= attr::ITALIC,
                4 => {
                    if p.get(1) == Some(&0) {
                        self.pen.flags &= !attr::UNDERLINE;
                    } else {
                        self.pen.flags |= attr::UNDERLINE;
                    }
                }
                7 => self.pen.flags |= attr::REVERSE,
                8 => self.pen.flags |= attr::HIDDEN,
                9 => self.pen.flags |= attr::STRIKE,
                21 => self.pen.flags |= attr::UNDERLINE,
                22 => self.pen.flags &= !(attr::BOLD | attr::DIM),
                23 => self.pen.flags &= !attr::ITALIC,
                24 => self.pen.flags &= !attr::UNDERLINE,
                27 => self.pen.flags &= !attr::REVERSE,
                28 => self.pen.flags &= !attr::HIDDEN,
                29 => self.pen.flags &= !attr::STRIKE,
                30..=37 => self.pen.fg = Color::Idx((code - 30) as u8),
                39 => self.pen.fg = Color::Default,
                40..=47 => self.pen.bg = Color::Idx((code - 40) as u8),
                49 => self.pen.bg = Color::Default,
                90..=97 => self.pen.fg = Color::Idx((code - 90 + 8) as u8),
                100..=107 => self.pen.bg = Color::Idx((code - 100 + 8) as u8),
                38 | 48 | 58 => {
                    let (color, used) = parse_ext_color(params, i);
                    if let Some(c) = color {
                        match code {
                            38 => self.pen.fg = c,
                            48 => self.pen.bg = c,
                            _ => {}
                        }
                    }
                    i += used;
                }
                _ => {}
            }
            i += 1;
        }
    }

    // ------------------------------------------------------------------
    // OSC / DCS / APC
    // ------------------------------------------------------------------

    fn osc_dispatch(&mut self) {
        let raw = std::mem::take(&mut self.buf);
        let (num, rest) = match raw.iter().position(|&b| b == b';') {
            Some(p) => (&raw[..p], &raw[p + 1..]),
            None => (&raw[..], &raw[raw.len()..]),
        };
        match num {
            b"0" | b"2" => {
                self.title = String::from_utf8_lossy(rest).chars().take(256).collect();
            }
            b"10" | b"11" if rest == b"?" => {
                let (n, c) = if num == b"10" { (10, self.fg_rgb) } else { (11, self.bg_rgb) };
                let s = format!(
                    "\x1b]{};rgb:{:02x}{:02x}/{:02x}{:02x}/{:02x}{:02x}\x1b\\",
                    n, c[0], c[0], c[1], c[1], c[2], c[2]
                );
                self.output.extend_from_slice(s.as_bytes());
            }
            b"52" => {
                if let Some(p) = rest.iter().position(|&b| b == b';') {
                    let data = &rest[p + 1..];
                    if data != b"?" {
                        if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) {
                            self.clipboard_set = Some(String::from_utf8_lossy(&bytes).into_owned());
                        }
                    }
                }
            }
            b"1337" => self.iterm_image(rest),
            b"8" => {
                // OSC 8 ; params ; URI  (empty URI ends the link)
                let uri = rest.iter().position(|&b| b == b';').map(|p| &rest[p + 1..]).unwrap_or(b"");
                let uri = String::from_utf8_lossy(&uri[..uri.len().min(2048)]).into_owned();
                self.link = if uri.is_empty() { 0 } else { self.links.add(&uri) };
            }
            b"9" if !rest.is_empty() && !rest.starts_with(b"4;") => {
                // OSC 9 ; message (iTerm2 / ConEmu style; 9;4 is progress)
                let body: String = String::from_utf8_lossy(rest).chars().take(512).collect();
                self.notify = Some(("Lumora".into(), body));
            }
            b"777" => {
                // OSC 777 ; notify ; title ; body
                let s = String::from_utf8_lossy(rest).into_owned();
                let mut parts = s.splitn(3, ';');
                if parts.next() == Some("notify") {
                    let title: String = parts.next().unwrap_or("").chars().take(128).collect();
                    let body: String = parts.next().unwrap_or("").chars().take(512).collect();
                    self.notify = Some((if title.is_empty() { "Lumora".into() } else { title }, body));
                }
            }
            _ => {}
        }
    }

    fn str_dispatch(&mut self) {
        let raw = std::mem::take(&mut self.buf);
        match self.str_kind {
            StrKind::Dcs => {
                // params / intermediates, then final byte, then data
                let fin = raw.iter().position(|&b| (0x40..=0x7e).contains(&b));
                if let Some(f) = fin {
                    let head = &raw[..f];
                    if raw[f] == b'q' && !head.contains(&b'$') && !head.contains(&b'+') {
                        if let Some(img) = graphics::decode_sixel(&raw[f + 1..]) {
                            self.place_image(img, None, None, ImageCursor::NextLine, None);
                        }
                    } else if raw[f] == b'p' && !head.contains(&b'$') {
                        let fresh = !matches!(&self.vector, Some(c) if c.kind == vector::Kind::Regis);
                        if fresh {
                            self.vector = Some(Canvas::new(vector::Kind::Regis));
                        }
                        let cv = self.vector.as_mut().unwrap();
                        vector::Regis::new(self.fg_rgb).run(&raw[f + 1..], cv);
                    } else if raw[f] == b'q' && head == b"$" {
                        // DECRQSS: report "invalid request"
                        self.output.extend_from_slice(b"\x1bP0$r\x1b\\");
                    }
                }
            }
            StrKind::Apc => {
                if raw.first() == Some(&b'G') {
                    self.kitty_apc(&raw);
                }
            }
            StrKind::Ignore => {}
        }
    }

    fn iterm_image(&mut self, rest: &[u8]) {
        let Some(rest) = rest.strip_prefix(b"File=") else { return };
        let Some(colon) = rest.iter().position(|&b| b == b':') else { return };
        let args = String::from_utf8_lossy(&rest[..colon]).into_owned();
        let mut inline = false;
        let (mut wspec, mut hspec) = (String::new(), String::new());
        for kv in args.split(';') {
            let mut it = kv.splitn(2, '=');
            match (it.next(), it.next()) {
                (Some("inline"), Some(v)) => inline = v == "1",
                (Some("width"), Some(v)) => wspec = v.to_string(),
                (Some("height"), Some(v)) => hspec = v.to_string(),
                _ => {}
            }
        }
        if !inline {
            return;
        }
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&rest[colon + 1..]) else { return };
        let Some(img) = graphics::decode(&bytes) else { return };
        let cols = self.dim_spec(&wspec, self.cell_w, self.cols, img.w);
        let rows = self.dim_spec(&hspec, self.cell_h, self.rows, img.h);
        // Keep aspect ratio when only one side is given.
        let (cols, rows) = match (cols, rows) {
            (Some(c), None) => {
                let px_w = c as f64 * self.cell_w as f64;
                let px_h = px_w * img.h as f64 / img.w as f64;
                (Some(c), Some((px_h / self.cell_h as f64).ceil().max(1.0) as usize))
            }
            (None, Some(r)) => {
                let px_h = r as f64 * self.cell_h as f64;
                let px_w = px_h * img.w as f64 / img.h as f64;
                (Some((px_w / self.cell_w as f64).ceil().max(1.0) as usize), Some(r))
            }
            other => other,
        };
        self.place_image(img, cols, rows, ImageCursor::AfterImage, None);
    }

    fn dim_spec(&self, spec: &str, cell: u32, total: usize, _px: u32) -> Option<usize> {
        if spec.is_empty() || spec == "auto" {
            None
        } else if let Some(v) = spec.strip_suffix("px") {
            v.parse::<u32>().ok().map(|p| (p.div_ceil(cell.max(1))).max(1) as usize)
        } else if let Some(v) = spec.strip_suffix('%') {
            v.parse::<usize>().ok().map(|p| (total * p.min(100) / 100).max(1))
        } else {
            spec.parse::<usize>().ok().map(|c| c.clamp(1, 1000))
        }
    }

    fn kitty_apc(&mut self, raw: &[u8]) {
        let (cmd, payload) = graphics::parse_kitty(raw);
        if let Some((first, mut data)) = self.kitty.chunk.take() {
            data.extend_from_slice(payload);
            if cmd.num(b'm') == 1 {
                if data.len() < MAX_STRING {
                    self.kitty.chunk = Some((first, data));
                }
                return;
            }
            self.kitty_exec(first, &data);
            return;
        }
        if cmd.num(b'm') == 1 {
            self.kitty.chunk = Some((cmd, payload.to_vec()));
            return;
        }
        let payload = payload.to_vec();
        self.kitty_exec(cmd, &payload);
    }

    fn kitty_reply(&mut self, cmd: &KittyCmd, msg: &str) {
        let id = cmd.num(b'i');
        let quiet = cmd.num(b'q');
        let is_err = msg != "OK";
        if id == 0 || quiet >= 2 || (quiet == 1 && !is_err) {
            return;
        }
        let s = format!("\x1b_Gi={};{}\x1b\\", id, msg);
        self.output.extend_from_slice(s.as_bytes());
    }

    fn kitty_exec(&mut self, cmd: KittyCmd, payload_b64: &[u8]) {
        let action = cmd.ch(b'a', b't');
        let id = cmd.num(b'i');
        match action {
            b't' | b'T' | b'q' | b'f' => {
                let Ok(mut bytes) = base64::engine::general_purpose::STANDARD.decode(payload_b64) else {
                    self.kitty_reply(&cmd, "EINVAL:bad base64");
                    return;
                };
                let medium = cmd.ch(b't', b'd');
                if medium == b'f' || medium == b't' {
                    let path = String::from_utf8_lossy(&bytes).into_owned();
                    match std::fs::read(&path) {
                        Ok(b) => {
                            if medium == b't' && path.contains("tty-graphics-protocol") {
                                let _ = std::fs::remove_file(&path);
                            }
                            bytes = b;
                        }
                        Err(_) => {
                            self.kitty_reply(&cmd, "EBADF:cannot read file");
                            return;
                        }
                    }
                } else if medium != b'd' {
                    self.kitty_reply(&cmd, "ENOTSUP:medium not supported");
                    return;
                }
                match cmd.get(b'o') {
                    None => {}
                    Some("z") => match graphics::inflate(&bytes) {
                        Some(b) => bytes = b,
                        None => {
                            self.kitty_reply(&cmd, "EINVAL:bad zlib data");
                            return;
                        }
                    },
                    Some(_) => {
                        self.kitty_reply(&cmd, "ENOTSUP:unknown compression");
                        return;
                    }
                }
                let fmt = match cmd.num(b'f') {
                    0 => 32,
                    f => f,
                };
                let img = if fmt == 100 {
                    graphics::decode(&bytes)
                } else {
                    graphics::from_raw(fmt, cmd.num(b's'), cmd.num(b'v'), &bytes)
                };
                let Some(img) = img else {
                    self.kitty_reply(&cmd, "EINVAL:cannot decode image");
                    return;
                };
                if action == b'q' {
                    self.kitty_reply(&cmd, "OK");
                    return;
                }
                if action == b'f' {
                    let r = self.kitty_frame(&cmd, img);
                    self.kitty_reply(&cmd, r);
                    return;
                }
                if id != 0 {
                    self.kitty.store(id, img.clone());
                    self.trim_images();
                }
                if action == b'T' {
                    self.kitty_place(&cmd, img);
                }
                self.kitty_reply(&cmd, "OK");
            }
            b'p' => match self.kitty.images.get(&id).cloned() {
                Some(img) => {
                    self.kitty_place(&cmd, img);
                    self.kitty_reply(&cmd, "OK");
                }
                None => self.kitty_reply(&cmd, "ENOENT:no such image"),
            },
            b'd' => {
                let what = cmd.ch(b'd', b'a');
                match what {
                    b'i' | b'I' => {
                        self.placements.retain(|p| p.kitty_id != Some(id));
                        if what == b'I' {
                            self.kitty.forget(id);
                        }
                    }
                    _ => {
                        self.placements.retain(|p| p.kitty_id.is_none());
                        if what == b'A' {
                            self.kitty.clear();
                        }
                    }
                }
            }
            b'a' => {
                let r = self.kitty_animate(&cmd);
                if r != "OK" {
                    self.kitty_reply(&cmd, r);
                }
            }
            _ => {}
        }
    }

    /// `a=f`: add a frame to image `i` (or edit frame `r`).
    fn kitty_frame(&mut self, cmd: &KittyCmd, data: Arc<ImageData>) -> &'static str {
        let id = cmd.num(b'i');
        let Some(base) = self.kitty.images.get(&id).cloned() else { return "ENOENT:no such image" };
        let anim = self.kitty.anims.entry(id).or_insert_with(|| graphics::Anim { frames: vec![(base.clone(), 40)], current: 0, state: 1, loops: 0, next: None });
        if anim.frames.len() >= 1000 {
            return "ENOSPC:too many frames";
        }
        let edit = cmd.num(b'r') as usize;
        // background: another frame (c=n), or the frame being edited, or a blank canvas
        let bgf = cmd.num(b'c') as usize;
        let bg = if bgf >= 1 && bgf <= anim.frames.len() {
            anim.frames[bgf - 1].0.clone()
        } else if edit >= 1 && edit <= anim.frames.len() {
            anim.frames[edit - 1].0.clone()
        } else {
            match graphics::new_image(base.w, base.h, vec![0; (base.w * base.h * 4) as usize]) {
                Some(i) => i,
                None => return "EINVAL:bad size",
            }
        };
        let replace = cmd.num(b'X') == 1;
        let Some(img) = graphics::compose(&bg, &data, cmd.num(b'x'), cmd.num(b'y'), replace) else { return "EINVAL:bad frame" };
        let gap = match cmd.get(b'z') {
            Some(_) => cmd.num(b'z').max(1),
            None => 40,
        };
        if edit >= 1 && edit <= anim.frames.len() {
            anim.frames[edit - 1] = (img, gap);
        } else {
            anim.frames.push((img, gap));
        }
        self.trim_images();
        "OK"
    }

    /// `a=a`: animation control (state, loops, gaps, current frame).
    fn kitty_animate(&mut self, cmd: &KittyCmd) -> &'static str {
        let id = cmd.num(b'i');
        if !self.kitty.images.contains_key(&id) {
            return "ENOENT:no such image";
        }
        let base = self.kitty.images[&id].clone();
        let anim = self.kitty.anims.entry(id).or_insert_with(|| graphics::Anim { frames: vec![(base, 40)], current: 0, state: 1, loops: 0, next: None });
        let r = cmd.num(b'r') as usize;
        if r >= 1 && r <= anim.frames.len() && cmd.get(b'z').is_some() {
            anim.frames[r - 1].1 = cmd.num(b'z').max(1);
        }
        if cmd.get(b'v').is_some() {
            anim.loops = cmd.num(b'v').saturating_sub(1);
        }
        let c = cmd.num(b'c') as usize;
        let mut show = None;
        if c >= 1 && c <= anim.frames.len() {
            anim.current = c - 1;
            show = Some(anim.frames[c - 1].0.clone());
        }
        match cmd.num(b's') {
            1 => {
                anim.state = 1;
                anim.next = None;
            }
            s @ (2 | 3) => {
                anim.state = s;
                let gap = anim.frames[anim.current].1;
                anim.next = Some(std::time::Instant::now() + std::time::Duration::from_millis(gap as u64));
            }
            _ => {}
        }
        if let Some(img) = show {
            self.show_frame(id, img);
        }
        "OK"
    }

    fn show_frame(&mut self, id: u32, img: Arc<ImageData>) {
        for p in self.placements.iter_mut().filter(|p| p.kitty_id == Some(id)) {
            p.img = img.clone();
        }
    }

    /// Advance running animations. Returns whether something changed and
    /// when the next frame is due.
    pub fn tick(&mut self, now: std::time::Instant) -> (bool, Option<std::time::Instant>) {
        let mut changed = Vec::new();
        let mut next: Option<std::time::Instant> = None;
        for (id, a) in self.kitty.anims.iter_mut() {
            let Some(due) = a.next else { continue };
            if a.state != 3 && a.state != 2 {
                continue;
            }
            if due <= now {
                let last = a.current + 1 >= a.frames.len();
                if last && a.state == 2 {
                    // waiting for more frames: stay on the last one
                    a.next = Some(now + std::time::Duration::from_millis(50));
                } else {
                    if last {
                        if a.loops == 1 {
                            a.state = 1;
                            a.next = None;
                            continue;
                        }
                        a.loops = a.loops.saturating_sub(1);
                    }
                    a.current = if last { 0 } else { a.current + 1 };
                    changed.push((*id, a.frames[a.current].0.clone()));
                    a.next = Some(now + std::time::Duration::from_millis(a.frames[a.current].1 as u64));
                }
            }
            if let Some(n) = a.next {
                next = Some(next.map(|m| m.min(n)).unwrap_or(n));
            }
        }
        let any = !changed.is_empty();
        for (id, img) in changed {
            self.show_frame(id, img);
        }
        (any, next)
    }

    fn kitty_place(&mut self, cmd: &KittyCmd, img: Arc<ImageData>) {
        let c = cmd.num(b'c');
        let r = cmd.num(b'r');
        let cols = (c > 0).then_some(c as usize);
        let rows = (r > 0).then_some(r as usize);
        let mode = if cmd.num(b'C') == 1 { ImageCursor::Stay } else { ImageCursor::AfterImage };
        let id = cmd.num(b'i');
        self.place_image(img, cols, rows, mode, (id != 0).then_some(id));
    }

    /// Pixel memory held by stored images, animation frames and placements
    /// (an image shared by several of them counts once).
    fn image_bytes(&self) -> usize {
        let mut seen = std::collections::HashSet::new();
        let mut total = 0;
        let mut add = |i: &Arc<ImageData>| {
            if seen.insert(i.id) {
                total += i.rgba.len();
            }
        };
        self.kitty.images.values().for_each(&mut add);
        self.kitty.anims.values().flat_map(|a| a.frames.iter()).for_each(|(i, _)| add(i));
        self.placements.iter().for_each(|p| add(&p.img));
        total
    }

    /// Keep image memory under `MAX_IMAGE_BYTES` and at most `MAX_KITTY_IMAGES`
    /// stored images: drop the oldest stored image, then the oldest placement.
    fn trim_images(&mut self) {
        while self.kitty.images.len() > MAX_KITTY_IMAGES && self.kitty.evict_oldest() {}
        while self.image_bytes() > MAX_IMAGE_BYTES {
            if !self.kitty.evict_oldest() {
                if self.placements.len() <= 1 {
                    break;
                }
                self.placements.remove(0);
            }
        }
    }

    fn place_image(&mut self, img: Arc<ImageData>, cols: Option<usize>, rows: Option<usize>, mode: ImageCursor, kitty_id: Option<u32>) {
        let cw = self.cell_w.max(1) as usize;
        let ch = self.cell_h.max(1) as usize;
        // Only one side given: the other keeps the image's aspect ratio.
        let (iw, ih) = (img.w.max(1) as usize, img.h.max(1) as usize);
        let (cols, rows) = match (cols, rows) {
            (Some(c), Option::None) => (c, (c * cw * ih).div_ceil(iw * ch)),
            (Option::None, Some(r)) => ((r * ch * iw).div_ceil(ih * cw), r),
            (c, r) => (c.unwrap_or(iw.div_ceil(cw)), r.unwrap_or(ih.div_ceil(ch))),
        };
        let (cols, rows) = (cols.clamp(1, 10_000), rows.clamp(1, 10_000));
        if self.pending_wrap {
            self.pending_wrap = false;
            self.cx = 0;
            self.linefeed();
        }
        let col = self.cx;
        let abs = self.abs_of_screen(self.cy);
        self.placements.push(Placement { img, abs_line: abs, col, cols, rows, alt: self.alt, kitty_id });
        if self.placements.len() > MAX_PLACEMENTS {
            self.placements.remove(0);
        }
        self.trim_images();
        match mode {
            ImageCursor::Stay => {}
            ImageCursor::AfterImage => {
                for _ in 0..rows - 1 {
                    self.linefeed();
                }
                self.cx = (col + cols).min(self.cols - 1);
            }
            ImageCursor::NextLine => {
                for _ in 0..rows {
                    self.linefeed();
                }
                self.cx = col;
            }
        }
    }
}

#[derive(Clone, Copy)]
enum ImageCursor {
    Stay,
    AfterImage,
    NextLine,
}

/// Parse `38;5;n`, `38;2;r;g;b` and the colon forms. Returns the color and
/// how many extra top-level parameters were consumed.
fn parse_ext_color(params: &[Vec<u32>], i: usize) -> (Option<Color>, usize) {
    let p = &params[i];
    if p.len() > 1 {
        return match p[1] {
            5 if p.len() > 2 => (Some(Color::Idx(p[2].min(255) as u8)), 0),
            2 if p.len() >= 6 => (Some(rgb(p[3], p[4], p[5])), 0),
            2 if p.len() == 5 => (Some(rgb(p[2], p[3], p[4])), 0),
            _ => (None, 0),
        };
    }
    let get = |k: usize| params.get(i + k).and_then(|v| v.first()).copied();
    match get(1) {
        Some(5) => (get(2).map(|n| Color::Idx(n.min(255) as u8)), 2),
        Some(2) => match (get(2), get(3), get(4)) {
            (Some(r), Some(g), Some(b)) => (Some(rgb(r, g, b)), 4),
            _ => (None, 4),
        },
        _ => (None, 0),
    }
}

fn rgb(r: u32, g: u32, b: u32) -> Color {
    Color::Rgb(r.min(255) as u8, g.min(255) as u8, b.min(255) as u8)
}

/// DEC Special Graphics (line drawing) character set.
fn dec_special(c: char) -> char {
    match c {
        '`' => '◆', 'a' => '▒', 'f' => '°', 'g' => '±', 'j' => '┘', 'k' => '┐',
        'l' => '┌', 'm' => '└', 'n' => '┼', 'o' => '⎺', 'p' => '⎻', 'q' => '─',
        'r' => '⎼', 's' => '⎽', 't' => '├', 'u' => '┤', 'v' => '┴', 'w' => '┬',
        'x' => '│', 'y' => '≤', 'z' => '≥', '{' => 'π', '|' => '≠', '}' => '£',
        '~' => '·',
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(t: &Terminal, y: usize) -> String {
        t.lines[y].cells.iter().filter(|c| c.flags & attr::SPACER == 0).map(|c| c.c).collect::<String>().trim_end().to_string()
    }

    #[test]
    fn prints_and_wraps() {
        let mut t = Terminal::new(5, 3, 100);
        t.feed(b"hello world");
        assert_eq!(line(&t, 0), "hello");
        assert_eq!(line(&t, 1), " worl");
        assert_eq!(line(&t, 2), "d");
        assert!(t.lines[0].wrapped);
    }

    #[test]
    fn scrolls_into_scrollback() {
        let mut t = Terminal::new(10, 2, 100);
        t.feed(b"a\r\nb\r\nc");
        assert_eq!(t.scrollback.len(), 1);
        assert_eq!(line(&t, 0), "b");
        assert_eq!(line(&t, 1), "c");
        t.scroll_view(1);
        assert_eq!(t.visible_row(0).unwrap().cells[0].c, 'a');
    }

    #[test]
    fn cursor_and_erase() {
        let mut t = Terminal::new(10, 3, 0);
        t.feed(b"abcdef\x1b[1;3H\x1b[K");
        assert_eq!(line(&t, 0), "ab");
        t.feed(b"\x1b[2J");
        assert_eq!(line(&t, 0), "");
    }

    #[test]
    fn sgr_colors() {
        let mut t = Terminal::new(10, 2, 0);
        t.feed(b"\x1b[1;31mR\x1b[38;2;1;2;3mG\x1b[38:5:200mB\x1b[0mN");
        let r = &t.lines[0].cells;
        assert_eq!(r[0].fg, Color::Idx(1));
        assert!(r[0].flags & attr::BOLD != 0);
        assert_eq!(r[1].fg, Color::Rgb(1, 2, 3));
        assert_eq!(r[2].fg, Color::Idx(200));
        assert_eq!(r[3].fg, Color::Default);
        assert_eq!(r[3].flags, 0);
    }

    #[test]
    fn wide_hangul() {
        let mut t = Terminal::new(6, 2, 0);
        t.feed("한글a".as_bytes());
        assert_eq!(t.lines[0].cells[0].c, '한');
        assert!(t.lines[0].cells[0].flags & attr::WIDE != 0);
        assert!(t.lines[0].cells[1].flags & attr::SPACER != 0);
        assert_eq!(t.lines[0].cells[4].c, 'a');
        assert_eq!(t.cx, 5);
    }

    #[test]
    fn wide_char_wraps_at_edge() {
        let mut t = Terminal::new(3, 2, 0);
        t.feed("ab한".as_bytes());
        assert_eq!(line(&t, 0), "ab");
        assert_eq!(t.lines[1].cells[0].c, '한');
    }

    #[test]
    fn alt_screen_roundtrip() {
        let mut t = Terminal::new(10, 2, 10);
        t.feed(b"main\x1b[?1049h\x1b[HALT");
        assert!(t.alt);
        assert_eq!(line(&t, 0), "ALT");
        t.feed(b"\x1b[?1049l");
        assert!(!t.alt);
        assert_eq!(line(&t, 0), "main");
        assert_eq!(t.cx, 4);
    }

    #[test]
    fn device_status_reply() {
        let mut t = Terminal::new(10, 5, 0);
        t.feed(b"\x1b[3;4H\x1b[6n");
        assert_eq!(t.output, b"\x1b[3;4R");
    }

    #[test]
    fn esc_intermediates_are_bounded() {
        let mut t = Terminal::new(10, 3, 0);
        let mut s = b"\x1b".to_vec();
        s.extend(std::iter::repeat_n(b' ', 100_000));
        s.extend(b"Fok");
        t.feed(&s);
        assert!(t.inter.capacity() < 64);
        assert_eq!(line(&t, 0), "ok");
    }

    #[test]
    fn osc_title_and_split_utf8() {
        let mut t = Terminal::new(10, 2, 0);
        t.feed(b"\x1b]0;hi there\x07");
        assert_eq!(t.title, "hi there");
        let bytes = "가".as_bytes();
        t.feed(&bytes[..1]);
        t.feed(&bytes[1..]);
        assert_eq!(t.lines[0].cells[0].c, '가');
    }

    #[test]
    fn scroll_region() {
        let mut t = Terminal::new(5, 4, 100);
        t.feed(b"1\r\n2\r\n3\r\n4\x1b[2;3r\x1b[3;1H\n");
        assert_eq!(line(&t, 0), "1");
        assert_eq!(line(&t, 1), "3");
        assert_eq!(line(&t, 2), "");
        assert_eq!(line(&t, 3), "4");
        assert_eq!(t.scrollback.len(), 0);
    }

    #[test]
    fn sixel_places_image() {
        let mut t = Terminal::new(10, 5, 10);
        t.resize(10, 5, 2, 3);
        t.feed(b"\x1bPq#1;2;100;0;0#1~~~~\x1b\\");
        assert_eq!(t.placements.len(), 1);
        let p = &t.placements[0];
        assert_eq!((p.cols, p.rows), (2, 2));
        assert_eq!(t.cy, 2);
    }

    #[test]
    fn kitty_chunked_png() {
        // 1x1 red PNG
        let png = {
            let mut v = Vec::new();
            let img = image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 0, 0, 255]));
            img.write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png).unwrap();
            v
        };
        let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
        let (a, b) = b64.split_at(b64.len() / 2);
        let mut t = Terminal::new(10, 5, 10);
        t.feed(format!("\x1b_Ga=T,f=100,i=3,m=1;{}\x1b\\", a).as_bytes());
        assert!(t.placements.is_empty());
        t.feed(format!("\x1b_Gm=0;{}\x1b\\", b).as_bytes());
        assert_eq!(t.placements.len(), 1);
        assert_eq!(t.output, b"\x1b_Gi=3;OK\x1b\\");
        t.feed(b"\x1b_Ga=d,d=I,i=3\x1b\\");
        assert!(t.placements.is_empty());
    }

    #[test]
    fn kitty_zlib_and_animation() {
        let b64 = |v: &[u8]| base64::engine::general_purpose::STANDARD.encode(v);
        // 2x1 RGBA, zlib-compressed
        let raw = [255u8, 0, 0, 255, 0, 255, 0, 255];
        let z = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6);
        let mut t = Terminal::new(10, 5, 10);
        t.feed(format!("\x1b_Ga=T,f=32,s=2,v=1,o=z,i=7;{}\x1b\\", b64(&z)).as_bytes());
        assert_eq!(t.placements.len(), 1);
        assert_eq!(t.placements[0].img.rgba, raw);
        // a second frame: one blue pixel at x=1 over a copy of frame 1
        t.feed(format!("\x1b_Ga=f,f=32,s=1,v=1,i=7,x=1,c=1,z=20;{}\x1b\\", b64(&[0, 0, 255, 255])).as_bytes());
        assert!(t.output.ends_with(b"OK\x1b\\"));
        // run the loop and step past the first gap
        t.feed(b"\x1b_Ga=a,i=7,s=3,v=1\x1b\\");
        let later = std::time::Instant::now() + std::time::Duration::from_millis(100);
        let (changed, next) = t.tick(later);
        assert!(changed && next.is_some());
        assert_eq!(t.placements[0].img.rgba, [255, 0, 0, 255, 0, 0, 255, 255]);
        // stop
        t.feed(b"\x1b_Ga=a,i=7,s=1\x1b\\");
        assert_eq!(t.tick(later + std::time::Duration::from_secs(1)), (false, None));
    }

    #[test]
    fn image_size_keeps_aspect() {
        let b64 = |v: &[u8]| base64::engine::general_purpose::STANDARD.encode(v);
        let mut t = Terminal::new(40, 30, 10);
        t.cell_w = 10;
        t.cell_h = 20;
        let px = vec![255u8; 100 * 100 * 4];
        // 100x100 image, 4 columns (40 px) wide -> 2 rows (40 px) high
        t.feed(format!("\x1b_Ga=T,f=32,s=100,v=100,c=4;{}\x1b\\", b64(&px)).as_bytes());
        assert_eq!((t.placements[0].cols, t.placements[0].rows), (4, 2));
        // 3 rows (60 px) high -> 6 columns
        t.feed(format!("\x1b_Ga=T,f=32,s=100,v=100,r=3;{}\x1b\\", b64(&px)).as_bytes());
        assert_eq!((t.placements[1].cols, t.placements[1].rows), (6, 3));
    }

    #[test]
    fn kitty_image_memory_is_bounded() {
        let b64 = |v: &[u8]| base64::engine::general_purpose::STANDARD.encode(v);
        let mut t = Terminal::new(10, 5, 10);
        // many small stored images: the oldest go first
        for i in 1..=300u32 {
            t.feed(format!("\x1b_Ga=t,f=32,s=1,v=1,i={};{}\x1b\\", i, b64(&[1, 2, 3, 255])).as_bytes());
        }
        assert_eq!(t.kitty.images.len(), MAX_KITTY_IMAGES);
        assert!(!t.kitty.images.contains_key(&1) && t.kitty.images.contains_key(&300));
        // an animation goes with its image
        t.feed(format!("\x1b_Ga=f,f=32,s=1,v=1,i=60;{}\x1b\\", b64(&[0, 0, 255, 255])).as_bytes());
        assert!(t.kitty.anims.contains_key(&60));
        t.feed(b"\x1b_Ga=d,d=I,i=60\x1b\\");
        assert!(!t.kitty.anims.contains_key(&60) && !t.kitty.order.contains(&60));
        // large images: memory stays under the limit
        let big = miniz_oxide::deflate::compress_to_vec_zlib(&vec![0u8; 2048 * 2048 * 4], 1);
        for i in 1000..1040u32 {
            t.feed(format!("\x1b_Ga=t,f=32,s=2048,v=2048,o=z,i={};{}\x1b\\", i, b64(&big)).as_bytes());
        }
        assert!(t.image_bytes() <= MAX_IMAGE_BYTES);
        assert!(t.kitty.images.contains_key(&1039));
    }

    #[test]
    fn tek_mode_roundtrip() {
        let mut t = Terminal::new(10, 3, 0);
        t.feed(b"\x1b[?38h\x1d\x20\x60\x20\x40\x21\x60\x21\x40\x1b\x03after");
        assert!(!t.tek_active());
        assert_eq!(t.vector.as_ref().unwrap().lines.len(), 1);
        assert_eq!(line(&t, 0), "after");
        t.feed(b"\x1b[2J");
        assert!(t.vector.is_none());
    }

    #[test]
    fn regis_dcs() {
        let mut t = Terminal::new(10, 3, 0);
        t.feed(b"\x1bP0pP[10,10]V[100,10]\x1b\\");
        assert_eq!(t.vector.as_ref().unwrap().lines.len(), 1);
    }

    #[test]
    fn combining_marks_compose() {
        let mut t = Terminal::new(10, 2, 10);
        // Vietnamese "ệ" as e + circumflex + dot below, then a plain x
        t.feed("e\u{302}\u{323}x".as_bytes());
        assert_eq!(t.lines[0].cells[0].c, 'ệ');
        assert_eq!(t.lines[0].cells[1].c, 'x');
        // Hangul conjoining jamo ᄒ ᅡ ᆫ -> 한
        t.feed("\r\n\u{1112}\u{1161}\u{11ab}a".as_bytes());
        assert_eq!(t.lines[1].cells[0].c, '한');
        assert_eq!(t.lines[1].cells[2].c, 'a');
        // a mark with no precomposed form is kept and copied
        t.feed("\x1b[H\x1b[2Jq\u{30c}".as_bytes());
        assert_eq!(t.lines[0].cells[0].c, 'q');
        assert_eq!(t.text_range((t.abs_of_screen(0), 0), (t.abs_of_screen(0), 3)), "q\u{30c}");
    }

    #[test]
    fn find_and_links() {
        let mut t = Terminal::new(40, 3, 10);
        t.feed(b"see https://example.com/a. or FOO foo\r\n");
        t.feed(b"\x1b]8;;https://lumora.test/x\x1b\\link\x1b]8;;\x1b\\ plain");
        let m = t.find("foo", 10);
        assert_eq!(m.len(), 2);
        assert_eq!((m[0].start, m[0].end), (30, 33));
        let r0 = t.abs_of_screen(0);
        assert_eq!(t.link_at(r0, 6).map(|l| l.0), Some("https://example.com/a".to_string()));
        assert_eq!(t.link_at(r0, 1), None);
        let r1 = t.abs_of_screen(1);
        assert_eq!(t.link_at(r1, 2), Some(("https://lumora.test/x".to_string(), 0, 4)));
        assert_eq!(t.link_at(r1, 6), None);
    }

    #[test]
    fn notifications() {
        let mut t = Terminal::new(10, 2, 10);
        t.feed(b"\x1b]777;notify;Build;done\x07");
        assert_eq!(t.notify.take(), Some(("Build".into(), "done".into())));
        t.feed(b"\x1b]9;hello\x07");
        assert_eq!(t.notify.take().map(|n| n.1), Some("hello".into()));
    }

    #[test]
    fn text_range_copies() {
        let mut t = Terminal::new(10, 3, 10);
        t.feed(b"foo  \r\nbar");
        let base = t.abs_of_screen(0);
        assert_eq!(t.text_range((base, 0), (base + 1, 9)), "foo\nbar");
    }

    #[test]
    fn resize_keeps_cursor_line() {
        let mut t = Terminal::new(10, 5, 100);
        t.feed(b"1\r\n2\r\n3\r\n4\r\n5");
        t.resize(10, 2, 8, 16);
        assert_eq!(line(&t, 1), "5");
        assert_eq!(t.cy, 1);
        assert_eq!(t.scrollback.len(), 3);
    }
}
