//! Vector graphics: Tektronix 4010/4014 mode (entered with `CSI ? 38 h`,
//! left with `ESC ETX`) and a ReGIS subset (`DCS p ... ST`).
//!
//! Both build a `Canvas` of lines and text in their own coordinate space; the
//! scene scales it to the pane and rasterizes it.

use std::sync::Arc;

use crate::font::GlyphBitmap;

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

/// A filled polygon (ReGIS F command), canvas coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub pts: Vec<(f32, f32)>,
    pub color: [u8; 3],
}

pub struct Canvas {
    pub kind: Kind,
    pub width: f32,
    pub height: f32,
    pub fills: Vec<Fill>,
    pub lines: Vec<Line>,
    pub texts: Vec<Text>,
    /// Bumped on every change (raster cache key).
    pub version: u64,
    /// Character cell size in canvas units (for text layout).
    pub char_w: f32,
    pub char_h: f32,
    /// Cached raster: (version, width, height, font generation, image)
    pub raster: Option<(u64, i32, i32, u64, Arc<ImageData>)>,
}

const MAX_ITEMS: usize = 200_000;

impl Canvas {
    pub fn new(kind: Kind) -> Canvas {
        let (width, height, char_w, char_h) = match kind {
            // 4014 addressable area; 74 x 35 characters in the large font
            Kind::Tek => (4096.0, 3120.0, 4096.0 / 74.0, 3120.0 / 35.0),
            Kind::Regis => (800.0, 480.0, 9.0, 20.0),
        };
        Canvas { kind, width, height, fills: Vec::new(), lines: Vec::new(), texts: Vec::new(), version: 1, char_w, char_h, raster: None }
    }

    pub fn clear(&mut self) {
        self.fills.clear();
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

    fn fill(&mut self, pts: Vec<(f32, f32)>, color: [u8; 3]) {
        if pts.len() >= 3 && self.fills.len() < 10_000 && pts.len() <= 100_000 {
            self.fills.push(Fill { pts, color });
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

    /// Rasterize fills, lines and text at `w` x `h` pixels over `bg`. Text is
    /// drawn at the canvas scale (one character cell is `char_w` x `char_h`
    /// units), so it keeps its place among the lines at any window size.
    /// `glyph(c, cell_w, cell_h)` gives a character's coverage bitmap for a
    /// cell of that many pixels; `font_gen` changes when the fonts do.
    pub fn rasterize(&mut self, w: i32, h: i32, bg: [u8; 3], thickness: f32, font_gen: u64, glyph: &mut dyn FnMut(char, f32, f32) -> Option<GlyphBitmap>) -> Arc<ImageData> {
        if let Some((v, rw, rh, g, img)) = &self.raster {
            if *v == self.version && *rw == w && *rh == h && *g == font_gen {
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
        for f in &self.fills {
            let pts: Vec<(f32, f32)> = f.pts.iter().map(|&(x, y)| (x * sx, y * sy)).collect();
            fill_polygon(&mut px, w, h, &pts, f.color);
        }
        for l in &self.lines {
            stroke(&mut px, w, h, l.x0 * sx, l.y0 * sy, l.x1 * sx, l.y1 * sy, r, l.color);
        }
        let (gw, gh) = (self.char_w * sx, self.char_h * sy);
        let mut cache: std::collections::HashMap<char, Option<GlyphBitmap>> = std::collections::HashMap::new();
        for t in &self.texts {
            for (k, c) in t.text.chars().enumerate() {
                if c == ' ' {
                    continue;
                }
                let Some(g) = cache.entry(c).or_insert_with(|| glyph(c, gw, gh)) else { continue };
                let ox = ((t.x + k as f32 * self.char_w) * sx).round() as i32 + g.left;
                let oy = (t.y * sy).round() as i32 + g.top;
                blend_glyph(&mut px, w, h, ox, oy, g, t.color);
            }
        }
        let img = crate::graphics::new_image(w as u32, h as u32, px).expect("raster size");
        self.raster = Some((self.version, w, h, font_gen, img.clone()));
        img
    }
}

/// Draw a coverage bitmap at (`ox`, `oy`) in color `c`, clipped to the image.
fn blend_glyph(px: &mut [u8], w: i32, h: i32, ox: i32, oy: i32, g: &GlyphBitmap, c: [u8; 3]) {
    for gy in 0..g.h as i32 {
        let y = oy + gy;
        if y < 0 || y >= h {
            continue;
        }
        for gx in 0..g.w as i32 {
            let x = ox + gx;
            let a = g.data[(gy * g.w as i32 + gx) as usize] as f32 / 255.0;
            if x < 0 || x >= w || a == 0.0 {
                continue;
            }
            let o = ((y * w + x) * 4) as usize;
            for k in 0..3 {
                px[o + k] = (c[k] as f32 * a + px[o + k] as f32 * (1.0 - a)).round() as u8;
            }
        }
    }
}

/// Even-odd scanline fill, sampled at pixel centers.
fn fill_polygon(px: &mut [u8], w: i32, h: i32, pts: &[(f32, f32)], c: [u8; 3]) {
    let miny = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor().max(0.0) as i32;
    let maxy = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil().min(h as f32 - 1.0) as i32;
    let mut xs: Vec<f32> = Vec::new();
    for y in miny..=maxy {
        let yc = y as f32 + 0.5;
        xs.clear();
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            if (a.1 <= yc && b.1 > yc) || (b.1 <= yc && a.1 > yc) {
                xs.push(a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in xs.chunks_exact(2) {
            let x0 = (pair[0] - 0.5).ceil().max(0.0) as i32;
            let x1 = (pair[1] - 0.5).floor().min(w as f32 - 1.0) as i32;
            for x in x0..=x1 {
                let o = ((y * w + x) * 4) as usize;
                px[o..o + 3].copy_from_slice(&c);
            }
        }
    }
}

/// Points of a Catmull-Rom spline through `p` (closed: back to the start).
fn spline(p: &[(f32, f32)], closed: bool) -> Vec<(f32, f32)> {
    let n = p.len();
    if n < 3 {
        return p.to_vec();
    }
    let at = |i: isize| -> (f32, f32) {
        if closed {
            p[i.rem_euclid(n as isize) as usize]
        } else {
            p[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let segs = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(segs * 16 + 1);
    for i in 0..segs as isize {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 0..16 {
            let t = k as f32 / 16.0;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3);
            out.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    out.push(if closed { p[0] } else { p[n - 1] });
    out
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
    // Pixels within reach of the line lie within `half` (in x) of the line
    // through it, so each row only tests that span, not the whole box.
    let half = if dy.abs() > 1e-6 { (r + 1.5) * len2.sqrt() / dy.abs() + 1.0 } else { f32::INFINITY };
    for y in miny..=maxy {
        let (mut x_lo, mut x_hi) = (minx, maxx);
        if half.is_finite() {
            let xc = x0 + (y as f32 + 0.5 - y0) * dx / dy;
            x_lo = x_lo.max((xc - half).floor() as i32);
            x_hi = x_hi.min((xc + half).ceil() as i32);
        }
        for x in x_lo..=x_hi {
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
    /// Graphic input (GIN) mode: a crosshair waits for a key (ESC SUB).
    pub gin: bool,
    /// Status / position report requested (ESC ENQ).
    pub enq: bool,
}

pub enum TekResult {
    Continue,
    /// ESC ETX: return to the VT parser.
    Exit,
}

impl Tek {
    pub fn new(color: [u8; 3]) -> Tek {
        Tek { mode: TekMode::Alpha, esc: false, hix: 0, hiy: 0, lox: 0, loy: 0, extra: 0, got_loy: false, dark: true, pen: false, x: 0.0, y: 0.0, color, gin: false, enq: false }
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

    /// Tek address bytes (HiX LoX HiY LoY, 10-bit) of a canvas position.
    fn address(x: f32, y: f32, cv: &Canvas) -> [u8; 4] {
        let tx = (x / 4.0).round().clamp(0.0, 1023.0) as u32;
        let ty = ((cv.height - 1.0 - y) / 4.0).round().clamp(0.0, 1023.0) as u32;
        [0x20 | (tx >> 5) as u8, 0x20 | (tx & 31) as u8, 0x20 | (ty >> 5) as u8, 0x20 | (ty & 31) as u8]
    }

    /// GIN answer: the key, the crosshair address, CR. Leaves GIN mode.
    pub fn gin_report(&mut self, key: u8, x: f32, y: f32, cv: &Canvas) -> Vec<u8> {
        self.gin = false;
        let mut v = vec![key];
        v.extend(Self::address(x, y, cv));
        v.push(b'\r');
        v
    }

    /// ESC ENQ answer: status byte, current position, CR.
    pub fn status_report(&mut self, cv: &Canvas) -> Vec<u8> {
        self.enq = false;
        let status = if self.mode == TekMode::Alpha { 0x24 } else { 0x20 };
        let mut v = vec![status];
        v.extend(Self::address(self.x, self.y, cv));
        v.push(b'\r');
        v
    }

    pub fn byte(&mut self, b: u8, cv: &mut Canvas) -> TekResult {
        if self.esc {
            self.esc = false;
            match b {
                0x03 => return TekResult::Exit,
                0x0c => self.reset_page(cv),
                0x1a => self.gin = true,
                0x05 => self.enq = true,
                _ => {} // character size, line style: ignored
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

/// Limits for ReGIS macros: expanded size, macro bytes read per command
/// string, body size.
const MAX_EXPANDED: usize = 1_000_000;
const MAX_MACRO_WORK: usize = 4_000_000;
const MAX_MACRO: usize = 64 * 1024;

pub struct Regis {
    x: f32,
    y: f32,
    color: [u8; 3],
    macros: std::collections::HashMap<u8, std::rc::Rc<[u8]>>,
    /// Points of a curve being collected (C(B) closed / C(S) open).
    curve: Option<(bool, Vec<(f32, f32)>)>,
    /// Polygon being collected inside F(...).
    poly: Option<Vec<(f32, f32)>>,
    /// Pending circle options: centre at the point (C(C)), arc angle (C(A n)).
    circle_center: bool,
    arc: Option<f32>,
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
        Regis { x: 0.0, y: 0.0, color: fg, macros: Default::default(), curve: None, poly: None, circle_center: false, arc: None }
    }

    /// Expand `@X` macro calls and record `@:X ... @;` definitions.
    /// `work` is how many macro bytes may still be read: a macro that calls
    /// itself several times would otherwise grow exponentially without output.
    /// Once it runs out, further calls are skipped and the rest still runs.
    fn expand(&mut self, s: &[u8], depth: u32, out: &mut Vec<u8>, work: &mut usize) {
        let mut i = 0;
        let mut quote = 0u8;
        while i < s.len() && out.len() < MAX_EXPANDED {
            let c = s[i];
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
                out.push(c);
                i += 1;
                continue;
            }
            if c == b'\'' || c == b'"' {
                quote = c;
                out.push(c);
                i += 1;
                continue;
            }
            if c == b'@' && i + 1 < s.len() {
                let n = s[i + 1];
                if n == b':' && i + 2 < s.len() {
                    let name = s[i + 2].to_ascii_uppercase();
                    let start = i + 3;
                    let end = s[start..].windows(2).position(|w| w == b"@;").map(|p| start + p).unwrap_or(s.len());
                    let body = &s[start..end];
                    self.macros.insert(name, body[..body.len().min(MAX_MACRO)].into());
                    i = (end + 2).min(s.len());
                    continue;
                }
                if n == b'.' {
                    self.macros.clear();
                    i += 2;
                    continue;
                }
                let name = n.to_ascii_uppercase();
                if let Some(body) = self.macros.get(&name).cloned() {
                    let cost = body.len().max(1);
                    if depth < 8 && *work >= cost {
                        *work -= cost;
                        self.expand(&body, depth + 1, out, work);
                    }
                }
                i += 2;
                continue;
            }
            out.push(c);
            i += 1;
        }
    }

    fn vector_to(&mut self, x: f32, y: f32, cv: &mut Canvas) {
        cv.line(self.x, self.y, x, y, self.color);
        if let Some(p) = &mut self.poly {
            if p.is_empty() {
                p.push((self.x, self.y));
            }
            p.push((x, y));
        }
        self.x = x;
        self.y = y;
    }

    fn circle(&mut self, x: f32, y: f32, cv: &mut Canvas) {
        // default: centre at the current position, the point on the rim;
        // C(C): centre at the point, the current position on the rim
        let (cx, cy, px, py) = if self.circle_center { (x, y, self.x, self.y) } else { (self.x, self.y, x, y) };
        let r = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
        let a0 = (py - cy).atan2(px - cx);
        // positive arcs run counter-clockwise on screen (y grows downward)
        let sweep = self.arc.map(|d| -d.to_radians()).unwrap_or(std::f32::consts::TAU);
        let n = ((r * sweep.abs() / std::f32::consts::TAU * 0.5) as usize).clamp(12, 360);
        let pts: Vec<(f32, f32)> = (0..=n).map(|k| {
            let a = a0 + sweep * k as f32 / n as f32;
            (cx + r * a.cos(), cy + r * a.sin())
        }).collect();
        for w in pts.windows(2) {
            cv.line(w[0].0, w[0].1, w[1].0, w[1].1, self.color);
        }
        if let Some(p) = &mut self.poly {
            p.extend(&pts);
        }
        if self.arc.is_some() {
            // an arc leaves the pen at its end
            let e = *pts.last().unwrap();
            if !self.circle_center {
                self.x = e.0;
                self.y = e.1;
            }
        }
    }

    fn finish_curve(&mut self, cv: &mut Canvas) {
        if let Some((closed, pts)) = self.curve.take() {
            let path = spline(&pts, closed);
            for w in path.windows(2) {
                cv.line(w[0].0, w[0].1, w[1].0, w[1].1, self.color);
            }
            if let Some(p) = &mut self.poly {
                p.extend(&path);
            }
            if let Some(&(x, y)) = pts.last() {
                self.x = x;
                self.y = y;
            }
        }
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
        let mut buf = Vec::new();
        let mut work = MAX_MACRO_WORK;
        self.expand(s, 0, &mut buf, &mut work);
        self.exec(&buf, cv);
        self.finish_curve(cv);
    }

    fn exec(&mut self, s: &[u8], cv: &mut Canvas) {
        let mut i = 0;
        let mut cmd = 0u8;
        while i < s.len() {
            let c = s[i];
            match c {
                b'[' => {
                    let (x, y) = self.point(s, &mut i);
                    match cmd {
                        b'V' => self.vector_to(x, y, cv),
                        b'C' => {
                            if let Some((_, pts)) = &mut self.curve {
                                if pts.len() < 10_000 {
                                    pts.push((x, y));
                                }
                            } else {
                                self.circle(x, y, cv);
                            }
                        }
                        _ => {
                            // P (and anything else) just moves
                            self.x = x;
                            self.y = y;
                            if let Some(p) = &mut self.poly {
                                p.clear();
                            }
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
                b'A'..=b'Z' | b'a'..=b'z' => {
                    let n = c.to_ascii_uppercase();
                    if n != cmd {
                        // circle options last until the next command
                        self.circle_center = false;
                        self.arc = None;
                    }
                    cmd = n;
                }
                _ => {}
            }
            i += 1;
        }
    }

    fn option(&mut self, cmd: u8, opt: &[u8], cv: &mut Canvas) {
        let up: Vec<u8> = opt.iter().map(|c| c.to_ascii_uppercase()).collect();
        match cmd {
            b'F' => {
                // F(...): run the inner commands and fill the outline they draw
                let outer = self.poly.replace(Vec::new());
                let saved = (self.x, self.y);
                self.exec(opt, cv);
                self.finish_curve(cv);
                let pts = self.poly.take().unwrap_or_default();
                self.poly = outer;
                cv.fill(pts, self.color);
                let _ = saved;
            }
            b'C' => match up.first() {
                Some(b'B') | Some(b'S') => {
                    self.finish_curve(cv);
                    self.curve = Some((up[0] == b'B', vec![(self.x, self.y)]));
                }
                Some(b'E') => self.finish_curve(cv),
                Some(b'C') => self.circle_center = true,
                Some(b'A') => {
                    let num: String = up[1..].iter().map(|&c| c as char).filter(|c| c.is_ascii_digit() || *c == '-' || *c == '+' || *c == '.').collect();
                    self.arc = num.parse::<f32>().ok().map(|a| a.clamp(-360.0, 360.0));
                    if up.contains(&b'C') {
                        self.circle_center = true;
                    }
                }
                _ => {}
            },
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
    fn tek_gin_report() {
        let mut cv = Canvas::new(Kind::Tek);
        let mut t = Tek::new([255, 255, 255]);
        t.reset_page(&mut cv);
        t.byte(0x1b, &mut cv);
        t.byte(0x1a, &mut cv);
        assert!(t.gin);
        // canvas (400, top) -> x 100, y 1023-ish
        let r = t.gin_report(b'A', 400.0, 0.0, &cv);
        assert!(!t.gin);
        assert_eq!(r[0], b'A');
        let x = ((r[1] & 31) as u32) << 5 | (r[2] & 31) as u32;
        let y = ((r[3] & 31) as u32) << 5 | (r[4] & 31) as u32;
        assert_eq!((x, y), (100, 780));
        assert_eq!(r[5], b'\r');
    }

    #[test]
    fn text_scales_with_the_drawing() {
        // text is drawn into the raster with cells sized by the canvas scale
        let mut cv = Canvas::new(Kind::Regis);
        let mut r = Regis::new([255; 3]);
        r.run(b"P[0,0]T'AB'", &mut cv);
        let mut seen = Vec::new();
        let mut glyph = |c: char, w: f32, h: f32| {
            seen.push((c, w, h));
            Some(GlyphBitmap { left: 0, top: 0, w: 1, h: 1, data: vec![255] })
        };
        let img = cv.rasterize(400, 240, [0; 3], 1.0, 0, &mut glyph);
        // half-size canvas: 9 x 20 unit cells become 4.5 x 10 pixels
        assert_eq!(seen, vec![('A', 4.5, 10.0), ('B', 4.5, 10.0)]);
        // A at its cell, B one (scaled) cell to the right
        let at = |x: usize, y: usize| img.rgba[(y * 400 + x) * 4];
        let y = cv.texts[0].y as usize / 2;
        assert_eq!((at(0, y), at(5, y), at(2, y)), (255, 255, 0));
        // same version, size and fonts: cached; new fonts: drawn again
        let again = cv.rasterize(400, 240, [0; 3], 1.0, 0, &mut |_, _, _| None);
        assert!(Arc::ptr_eq(&img, &again));
        let other = cv.rasterize(400, 240, [0; 3], 1.0, 1, &mut |_, _, _| None);
        assert!(!Arc::ptr_eq(&img, &other));
    }

    #[test]
    fn stroke_matches_full_box_test() {
        // reference: test every pixel of the bounding box
        fn slow(px: &mut [u8], w: i32, h: i32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) {
            let (dx, dy) = (x1 - x0, y1 - y0);
            let len2 = dx * dx + dy * dy;
            for y in 0..h {
                for x in 0..w {
                    let (pxf, pyf) = (x as f32 + 0.5, y as f32 + 0.5);
                    let t = if len2 > 0.0 { (((pxf - x0) * dx + (pyf - y0) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                    let (qx, qy) = (x0 + t * dx - pxf, y0 + t * dy - pyf);
                    let cov = (r + 0.5 - (qx * qx + qy * qy).sqrt()).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        let o = ((y * w + x) * 4) as usize;
                        px[o] = (255.0 * cov + px[o] as f32 * (1.0 - cov)).round() as u8;
                    }
                }
            }
        }
        let (w, h) = (97, 61);
        let mut seed = 7u32;
        let mut rnd = |m: f32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * m - 10.0
        };
        let mut segs = vec![(5.0, 5.0, 90.0, 5.2), (40.0, 2.0, 40.3, 58.0), (30.0, 30.0, 30.0, 30.0), (-20.0, 70.0, 120.0, -15.0)];
        for _ in 0..200 {
            segs.push((rnd(117.0), rnd(81.0), rnd(117.0), rnd(81.0)));
        }
        for r in [0.5, 0.6, 1.0, 2.5] {
            let (mut a, mut b) = (vec![0u8; (w * h * 4) as usize], vec![0u8; (w * h * 4) as usize]);
            for &(x0, y0, x1, y1) in &segs {
                stroke(&mut a, w, h, x0, y0, x1, y1, r, [255, 0, 0]);
                slow(&mut b, w, h, x0, y0, x1, y1, r);
            }
            let red = |v: &[u8]| v.iter().step_by(4).copied().collect::<Vec<u8>>();
            assert!(red(&a) == red(&b), "radius {r}");
        }
    }

    #[test]
    fn regis_macro_bomb_is_bounded() {
        // a macro that calls itself 40 times per level would make 40^8 calls
        let mut cv = Canvas::new(Kind::Regis);
        let mut r = Regis::new([255; 3]);
        let bomb = format!("@:A{}@;@AP[10,10]V[20,20]", "@A".repeat(40));
        let start = std::time::Instant::now();
        r.run(bomb.as_bytes(), &mut cv);
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
        // the drawing after the bomb still runs
        assert!(!cv.lines.is_empty());
        // bodies are capped
        let big = format!("@:B{}@;", "P[1,1]".repeat(20_000));
        r.run(big.as_bytes(), &mut cv);
        assert!(r.macros[&b'B'].len() <= MAX_MACRO);
    }

    #[test]
    fn regis_fill_curve_arc_macro() {
        let mut cv = Canvas::new(Kind::Regis);
        let mut r = Regis::new([255, 255, 255]);
        r.run(b"P[10,10]F(V[100,10][100,100][10,100][10,10])", &mut cv);
        assert_eq!(cv.fills.len(), 1);
        assert_eq!(cv.fills[0].pts.len(), 5);
        let n = cv.lines.len();
        r.run(b"P[0,0]C(S)[50,50][100,0][150,50]C(E)", &mut cv);
        assert!(cv.lines.len() > n + 30, "curve drawn as many short lines");
        r.run(b"P[200,200]C(A90)[250,200]", &mut cv);
        // a quarter arc ends above the centre (counter-clockwise on screen)
        let last = *cv.lines.last().unwrap();
        assert!((last.x1 - 200.0).abs() < 1.0 && (last.y1 - 150.0).abs() < 1.0, "{:?}", last);
        let before = cv.lines.len();
        r.run(b"@:AV[+10,+0]@;P[0,300]@A@A", &mut cv);
        assert_eq!(cv.lines.len(), before + 2);
        assert_eq!(cv.lines.last().unwrap().x1, 20.0);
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
        let a = cv.rasterize(80, 48, [0, 0, 0], 1.0, 0, &mut |_, _, _| None);
        let b = cv.rasterize(80, 48, [0, 0, 0], 1.0, 0, &mut |_, _, _| None);
        assert_eq!(a.id, b.id);
        assert!(a.rgba[0] > 150 && a.rgba[1] == 0);
    }
}

