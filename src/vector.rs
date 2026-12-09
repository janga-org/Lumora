//! Vector graphics: Tektronix 4010/4014 mode (entered with `CSI ? 38 h`,
//! left with `ESC ETX`) and a ReGIS subset (`DCS p ... ST`).
//!
//! Both build a `Canvas` of lines and text in their own coordinate space; the
//! scene scales it to the pane and rasterizes it.

use std::sync::Arc;

use crate::graphics::ImageData;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Tek,
    Regis,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub color: [u8; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    /// Top-left corner of the first character, canvas coordinates (y down).
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub color: [u8; 3],
}

pub struct Canvas {
    pub kind: Kind,
    pub width: f32,
    pub height: f32,
    pub lines: Vec<Line>,
    pub texts: Vec<Text>,
    /// Bumped on every change (raster cache key).
    pub version: u64,
    /// Character cell size in canvas units (for text layout).
    pub char_w: f32,
    pub char_h: f32,
    /// Cached raster: (version, width, height, image)
    pub raster: Option<(u64, i32, i32, Arc<ImageData>)>,
}

const MAX_ITEMS: usize = 200_000;

impl Canvas {
    pub fn new(kind: Kind) -> Canvas {
        let (width, height, char_w, char_h) = match kind {
            // 4014 addressable area; 74 x 35 characters in the large font
            Kind::Tek => (4096.0, 3120.0, 4096.0 / 74.0, 3120.0 / 35.0),
            Kind::Regis => (800.0, 480.0, 9.0, 20.0),
        };
        Canvas { kind, width, height, lines: Vec::new(), texts: Vec::new(), version: 1, char_w, char_h, raster: None }
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.texts.clear();
        self.version += 1;
    }

    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: [u8; 3]) {
        if self.lines.len() < MAX_ITEMS {
            self.lines.push(Line { x0, y0, x1, y1, color });
            self.version += 1;
        }
    }

    fn text(&mut self, x: f32, y: f32, c: char, color: [u8; 3]) {
        // Append to the previous run when it continues on the same line.
        if let Some(t) = self.texts.last_mut() {
            let next_x = t.x + t.text.chars().count() as f32 * self.char_w;
            if (t.y - y).abs() < 0.5 && (next_x - x).abs() < 0.5 && t.color == color {
                t.text.push(c);
                self.version += 1;
                return;
            }
        }
        if self.texts.len() < MAX_ITEMS {
            self.texts.push(Text { x, y, text: c.to_string(), color });
            self.version += 1;
        }
    }

    /// Rasterize the lines (not the text) at `w` x `h` pixels over `bg`.
    pub fn rasterize(&mut self, w: i32, h: i32, bg: [u8; 3], thickness: f32) -> Arc<ImageData> {
        if let Some((v, rw, rh, img)) = &self.raster {
            if *v == self.version && *rw == w && *rh == h {
                return img.clone();
            }
        }
        let (w, h) = (w.max(1), h.max(1));
        let mut px = vec![0u8; (w * h * 4) as usize];
        for p in px.chunks_exact_mut(4) {
            p.copy_from_slice(&[bg[0], bg[1], bg[2], 255]);
        }
        let sx = w as f32 / self.width;
        let sy = h as f32 / self.height;
        let r = (thickness / 2.0).max(0.5);
        for l in &self.lines {
            stroke(&mut px, w, h, l.x0 * sx, l.y0 * sy, l.x1 * sx, l.y1 * sy, r, l.color);
        }
        let img = crate::graphics::new_image(w as u32, h as u32, px).expect("raster size");
        self.raster = Some((self.version, w, h, img.clone()));
        img
    }
}

/// Anti-aliased thick line using a distance-to-segment test over its bounding box.
#[allow(clippy::too_many_arguments)]
fn stroke(px: &mut [u8], w: i32, h: i32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, c: [u8; 3]) {
    let minx = (x0.min(x1) - r - 1.0).floor().max(0.0) as i32;
    let maxx = (x0.max(x1) + r + 1.0).ceil().min(w as f32 - 1.0) as i32;
    let miny = (y0.min(y1) - r - 1.0).floor().max(0.0) as i32;
    let maxy = (y0.max(y1) + r + 1.0).ceil().min(h as f32 - 1.0) as i32;
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len2 = dx * dx + dy * dy;
    for y in miny..=maxy {
        for x in minx..=maxx {
            let (pxf, pyf) = (x as f32 + 0.5, y as f32 + 0.5);
            let t = if len2 > 0.0 { (((pxf - x0) * dx + (pyf - y0) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
            let (qx, qy) = (x0 + t * dx - pxf, y0 + t * dy - pyf);
            let d = (qx * qx + qy * qy).sqrt();
            let cov = (r + 0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                let o = ((y * w + x) * 4) as usize;
                for k in 0..3 {
                    px[o + k] = (c[k] as f32 * cov + px[o + k] as f32 * (1.0 - cov)).round() as u8;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tektronix 4010 / 4014
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum TekMode {
    Alpha,
    Graph,
    Point,
    Incremental,
}

pub struct Tek {
    mode: TekMode,
    esc: bool,
    hix: u32,
    hiy: u32,
    lox: u32,
    loy: u32,
    extra: u32,
    got_loy: bool,
    /// The first address after GS is a move, not a draw.
    dark: bool,
    pen: bool,
    pub x: f32,
    pub y: f32,
    color: [u8; 3],
}

pub enum TekResult {
    Continue,
    /// ESC ETX: return to the VT parser.
    Exit,
}

impl Tek {
    pub fn new(color: [u8; 3]) -> Tek {
        Tek { mode: TekMode::Alpha, esc: false, hix: 0, hiy: 0, lox: 0, loy: 0, extra: 0, got_loy: false, dark: true, pen: false, x: 0.0, y: 0.0, color }
    }

    fn home(&mut self, cv: &Canvas) {
        self.x = 0.0;
        self.y = cv.char_h * 0.8; // top line, baseline below the edge
    }

    pub fn reset_page(&mut self, cv: &mut Canvas) {
        cv.clear();
        self.mode = TekMode::Alpha;
        self.home(cv);
    }

    fn addr_complete(&mut self, cv: &mut Canvas) {
        let x = ((self.hix << 5 | self.lox) << 2 | (self.extra & 3)) as f32;
        let y = ((self.hiy << 5 | self.loy) << 2 | ((self.extra >> 2) & 3)) as f32;
        // Tek origin is bottom-left; the canvas uses y down.
        let ny = cv.height - 1.0 - y.min(cv.height - 1.0);
        match self.mode {
            TekMode::Graph => {
                if !self.dark {
                    cv.line(self.x, self.y, x, ny, self.color);
                }
                self.dark = false;
            }
            TekMode::Point => cv.line(x, ny, x, ny, self.color),
            _ => {}
        }
        self.x = x;
        self.y = ny;
        self.got_loy = false;
    }

    pub fn byte(&mut self, b: u8, cv: &mut Canvas) -> TekResult {
        if self.esc {
            self.esc = false;
            match b {
                0x03 => return TekResult::Exit,
                0x0c => self.reset_page(cv),
                _ => {} // character size, line style, GIN: ignored
            }
            return TekResult::Continue;
        }
        match b {
            0x1b => self.esc = true,
            0x1d => {
                self.mode = TekMode::Graph;
                self.dark = true;
                self.got_loy = false;
            }
            0x1c => {
                self.mode = TekMode::Point;
                self.got_loy = false;
            }
            0x1e => {
                self.mode = TekMode::Incremental;
                self.pen = false;
            }
            0x1f => self.mode = TekMode::Alpha,
            0x07 | 0x00 => {}
            0x0d => {
                self.x = 0.0;
                if self.mode != TekMode::Alpha {
                    self.mode = TekMode::Alpha;
                }
            }
            0x0a => {
                self.y += cv.char_h;
                if self.y > cv.height {
                    self.y = cv.char_h * 0.8;
                }
            }
            0x08 => self.x = (self.x - cv.char_w).max(0.0),
            0x09 => self.x += cv.char_w,
            0x0b => self.y = (self.y - cv.char_h).max(cv.char_h * 0.8),
            // 0x7f (DEL) is a valid low-Y byte in graph mode
            0x20..=0x7f => match self.mode {
                TekMode::Graph | TekMode::Point => match b {
                    0x20..=0x3f => {
                        if self.got_loy {
                            self.hix = (b & 0x1f) as u32;
                        } else {
                            self.hiy = (b & 0x1f) as u32;
                        }
                    }
                    0x60..=0x7f => {
                        if self.got_loy {
                            // two low-Y bytes in a row: the first was the 4014 extra byte
                            self.extra = self.loy;
                        }
                        self.loy = (b & 0x1f) as u32;
                        self.got_loy = true;
                    }
                    _ => {
                        self.lox = (b & 0x1f) as u32;
                        self.addr_complete(cv);
                    }
                },
                TekMode::Incremental => {
                    let step = 4.0;
                    let (dx, dy) = match b {
                        b' ' => {
                            self.pen = false;
                            return TekResult::Continue;
                        }
                        b'P' => {
                            self.pen = true;
                            return TekResult::Continue;
                        }
                        b'A' => (1.0, 0.0),
                        b'E' => (1.0, -1.0),
                        b'D' => (0.0, -1.0),
                        b'F' => (-1.0, -1.0),
                        b'B' => (-1.0, 0.0),
                        b'J' => (-1.0, 1.0),
                        b'H' => (0.0, 1.0),
                        b'I' => (1.0, 1.0),
                        _ => return TekResult::Continue,
                    };
                    let (nx, ny) = (self.x + dx * step, self.y + dy * step);
                    if self.pen {
                        cv.line(self.x, self.y, nx, ny, self.color);
                    }
                    self.x = nx;
                    self.y = ny;
                }
                TekMode::Alpha if b == 0x7f => {}
                TekMode::Alpha => {
                    // y is the baseline; store text by its top edge
                    let top = self.y - cv.char_h * 0.8;
                    cv.text(self.x, top, b as char, self.color);
                    self.x += cv.char_w;
                    if self.x + cv.char_w > cv.width {
                        self.x = 0.0;
                        self.y += cv.char_h;
                    }
                }
            },
            _ => {}
        }
        TekResult::Continue
    }
}

// ---------------------------------------------------------------------------
// ReGIS (subset: P, V, C, T, S(E), W(I(...)))
// ---------------------------------------------------------------------------

pub struct Regis {
    x: f32,
    y: f32,
    color: [u8; 3],
}

const REGIS_COLORS: [[u8; 3]; 8] = [
    [0, 0, 0],       // D dark
    [51, 51, 204],   // B
    [204, 36, 36],   // R
    [51, 204, 51],   // G
    [204, 51, 204],  // M
    [51, 204, 204],  // C
    [204, 204, 51],  // Y
    [220, 220, 220], // W
];

fn regis_color_letter(c: u8) -> Option<[u8; 3]> {
    Some(match c.to_ascii_uppercase() {
        b'D' => REGIS_COLORS[0],
        b'B' => REGIS_COLORS[1],
        b'R' => REGIS_COLORS[2],
        b'G' => REGIS_COLORS[3],
        b'M' => REGIS_COLORS[4],
        b'C' => REGIS_COLORS[5],
        b'Y' => REGIS_COLORS[6],
        b'W' => REGIS_COLORS[7],
        _ => return None,
    })
}

impl Regis {
    pub fn new(fg: [u8; 3]) -> Regis {
        Regis { x: 0.0, y: 0.0, color: fg }
    }

    /// Parse `[x,y]` at `i`; relative values start with + or -.
    fn point(&self, s: &[u8], i: &mut usize) -> (f32, f32) {
        debug_assert_eq!(s[*i], b'[');
        *i += 1;
        let mut parts: [Option<(bool, f32)>; 2] = [None, None];
        let mut k = 0;
        let mut cur = String::new();
        while *i < s.len() && s[*i] != b']' {
            match s[*i] {
                b',' => {
                    parts[k.min(1)] = parse_coord(&cur);
                    cur.clear();
                    k += 1;
                }
                c if c.is_ascii_digit() || c == b'+' || c == b'-' || c == b'.' => cur.push(c as char),
                _ => {}
            }
            *i += 1;
        }
        parts[k.min(1)] = parse_coord(&cur);
        *i += 1; // ']'
        let resolve = |p: Option<(bool, f32)>, base: f32| match p {
            Some((true, v)) => base + v,
            Some((false, v)) => v,
            None => base,
        };
        (resolve(parts[0], self.x), resolve(parts[1], self.y))
    }

    pub fn run(&mut self, s: &[u8], cv: &mut Canvas) {
        let mut i = 0;
        let mut cmd = 0u8;
        while i < s.len() {
            let c = s[i];
            match c {
                b'[' => {
                    let (x, y) = self.point(s, &mut i);
                    match cmd {
                        b'V' => {
                            cv.line(self.x, self.y, x, y, self.color);
                            self.x = x;
                            self.y = y;
                        }
                        b'C' => {
                            let r = ((x - self.x).powi(2) + (y - self.y).powi(2)).sqrt();
                            let n = ((r * 0.5) as usize).clamp(24, 360);
                            for k in 0..n {
                                let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
                                let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
                                cv.line(self.x + r * a0.cos(), self.y + r * a0.sin(), self.x + r * a1.cos(), self.y + r * a1.sin(), self.color);
                            }
                        }
                        _ => {
                            // P (and anything else) just moves
                            self.x = x;
                            self.y = y;
                        }
                    }
                    continue;
                }
                b'(' => {
                    let start = i;
                    let mut depth = 0;
                    while i < s.len() {
                        match s[i] {
                            b'(' => depth += 1,
                            b')' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                        i += 1;
                    }
                    let opt = &s[start + 1..i.min(s.len())];
                    self.option(cmd, opt, cv);
                    i += 1;
                    continue;
                }
                b'\'' | b'"' => {
                    let q = c;
                    i += 1;
                    let start = i;
                    while i < s.len() && s[i] != q {
                        i += 1;
                    }
                    if cmd == b'T' {
                        let text = String::from_utf8_lossy(&s[start..i.min(s.len())]).into_owned();
                        for ch in text.chars() {
                            cv.text(self.x, self.y, ch, self.color);
                            self.x += cv.char_w;
                        }
                    }
                    i += 1;
                    continue;
                }
                b'A'..=b'Z' | b'a'..=b'z' => cmd = c.to_ascii_uppercase(),
                _ => {}
            }
            i += 1;
        }
    }

    fn option(&mut self, cmd: u8, opt: &[u8], cv: &mut Canvas) {
        let up: Vec<u8> = opt.iter().map(|c| c.to_ascii_uppercase()).collect();
        match cmd {
            b'S' if up.first() == Some(&b'E') => cv.clear(),
            b'W' => {
                // W(I(R)) or W(I3)
                if let Some(p) = up.iter().position(|&c| c == b'I') {
                    let rest: Vec<u8> = up[p + 1..].iter().copied().filter(|c| *c != b'(' && *c != b')').collect();
                    if let Some(&c0) = rest.first() {
                        if c0.is_ascii_digit() {
                            let n = (c0 - b'0') as usize;
                            self.color = REGIS_COLORS[n.min(7)];
                        } else if let Some(col) = regis_color_letter(c0) {
                            self.color = col;
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn parse_coord(s: &str) -> Option<(bool, f32)> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let rel = s.starts_with('+') || s.starts_with('-');
    s.parse::<f32>().ok().map(|v| (rel, v))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encode a 10-bit Tek address (4010 style).
    fn addr(x: u32, y: u32) -> Vec<u8> {
        vec![0x20 | (y >> 5) as u8, 0x60 | (y & 31) as u8, 0x20 | (x >> 5) as u8, 0x40 | (x & 31) as u8]
    }

    #[test]
    fn tek_draws_vector() {
        let mut cv = Canvas::new(Kind::Tek);
        let mut t = Tek::new([255, 255, 255]);
        t.reset_page(&mut cv);
        let mut data = vec![0x1d];
        data.extend(addr(0, 0));
        data.extend(addr(100, 100));
        for b in data {
            t.byte(b, &mut cv);
        }
        assert_eq!(cv.lines.len(), 1);
        let l = cv.lines[0];
        assert_eq!((l.x0, l.x1), (0.0, 400.0));
        assert!(l.y0 > l.y1); // y flipped: upward on screen
    }

    #[test]
    fn tek_low_y_31_is_del() {
        let mut cv = Canvas::new(Kind::Tek);
        let mut t = Tek::new([255, 255, 255]);
        t.reset_page(&mut cv);
        let mut data = vec![0x1d];
        data.extend(addr(10, 31));
        data.extend(addr(20, 63));
        for b in data {
            t.byte(b, &mut cv);
        }
        let l = cv.lines[0];
        assert_eq!(cv.height - 1.0 - l.y0, 124.0);
        assert_eq!(cv.height - 1.0 - l.y1, 252.0);
    }

    #[test]
    fn tek_text_and_exit() {
        let mut cv = Canvas::new(Kind::Tek);
        let mut t = Tek::new([255, 255, 255]);
        t.reset_page(&mut cv);
        for b in b"Hi" {
            t.byte(*b, &mut cv);
        }
        assert_eq!(cv.texts[0].text, "Hi");
        t.byte(0x1b, &mut cv);
        assert!(matches!(t.byte(0x03, &mut cv), TekResult::Exit));
    }

    #[test]
    fn regis_lines_circle_text() {
        let mut cv = Canvas::new(Kind::Regis);
        let mut r = Regis::new([255, 255, 255]);
        r.run(b"S(E)W(I(R))P[100,100]V[200,100][+0,+50]C[+10,0]T'ok'", &mut cv);
        assert_eq!(cv.lines[0], Line { x0: 100.0, y0: 100.0, x1: 200.0, y1: 100.0, color: REGIS_COLORS[2] });
        assert_eq!((cv.lines[1].x1, cv.lines[1].y1), (200.0, 150.0));
        assert!(cv.lines.len() > 20);
        assert_eq!(cv.texts[0].text, "ok");
    }

    #[test]
    fn raster_caches() {
        let mut cv = Canvas::new(Kind::Regis);
        let mut r = Regis::new([255, 0, 0]);
        r.run(b"P[0,0]V[800,480]", &mut cv);
        let a = cv.rasterize(80, 48, [0, 0, 0], 1.0);
        let b = cv.rasterize(80, 48, [0, 0, 0], 1.0);
        assert_eq!(a.id, b.id);
        assert!(a.rgba[0] > 150 && a.rgba[1] == 0);
    }
}
