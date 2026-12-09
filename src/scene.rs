//! Turns multiplexer state into a renderer-independent list of draw
//! commands, shared by the GPU, CPU and framebuffer back ends.

use std::sync::Arc;

use unicode_width::UnicodeWidthChar;

use crate::config::{parse_hex, Config};
use crate::font::GlyphKey;
use crate::graphics::ImageData;
use crate::mux::{Mux, Rect};
use crate::term::{attr, Color, CursorShape};

pub type Rgba = [u8; 4];

pub struct Quad {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub color: Rgba,
    pub radius: f32,
}

pub struct GlyphDraw {
    pub x: i32,
    pub y: i32,
    pub key: GlyphKey,
    pub color: Rgba,
}

pub struct ImageDraw {
    pub img: Arc<ImageData>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub clip: Rect,
}

/// One drawing layer: background quads, images, text, then foreground quads.
#[derive(Default)]
pub struct Layer {
    pub under: Vec<Quad>,
    pub images: Vec<ImageDraw>,
    pub glyphs: Vec<GlyphDraw>,
    pub over: Vec<Quad>,
}

impl Layer {
    pub fn quad(&mut self, r: Rect, color: Rgba, radius: f32) {
        self.under.push(Quad { x: r.x, y: r.y, w: r.w, h: r.h, color, radius });
    }

    pub fn top_quad(&mut self, r: Rect, color: Rgba, radius: f32) {
        self.over.push(Quad { x: r.x, y: r.y, w: r.w, h: r.h, color, radius });
    }
}

/// Layers are drawn in order; later layers cover earlier ones (menus, dialogs).
pub struct Frame {
    pub clear: Rgba,
    pub layers: Vec<Layer>,
}

#[derive(Clone)]
pub struct Palette {
    pub fg: [u8; 3],
    pub bg: [u8; 3],
    pub cursor: [u8; 3],
    pub cursor_text: [u8; 3],
    pub sel_bg: [u8; 3],
    pub sel_fg: [u8; 3],
    pub tab_bar: [u8; 3],
    pub tab_active: [u8; 3],
    pub tab_inactive_text: [u8; 3],
    pub split: [u8; 3],
    pub ansi: [[u8; 3]; 256],
    pub bold_is_bright: bool,
    pub cursor_shape: Option<CursorShape>,
}

impl Palette {
    pub fn from_config(c: &Config) -> Palette {
        let d = crate::config::Colors::default();
        let cc = c.colors();
        let col = |s: &str, def: &str| parse_hex(s).or_else(|| parse_hex(def)).unwrap_or([0, 0, 0]);
        let mut ansi = [[0u8; 3]; 256];
        for i in 0..16 {
            let user = cc.palette.get(i).map(|s| s.as_str()).unwrap_or("");
            ansi[i] = col(user, &d.palette[i]);
        }
        let steps = [0u8, 95, 135, 175, 215, 255];
        for i in 0..216 {
            ansi[16 + i] = [steps[i / 36], steps[(i / 6) % 6], steps[i % 6]];
        }
        for i in 0..24 {
            let v = 8 + i as u8 * 10;
            ansi[232 + i] = [v, v, v];
        }
        Palette {
            fg: col(&cc.foreground, &d.foreground),
            bg: col(&cc.background, &d.background),
            cursor: col(&cc.cursor, &d.cursor),
            cursor_text: col(&cc.cursor_text, &d.cursor_text),
            sel_bg: col(&cc.selection_background, &d.selection_background),
            sel_fg: col(&cc.selection_foreground, &d.selection_foreground),
            tab_bar: col(&cc.tab_bar, &d.tab_bar),
            tab_active: col(&cc.tab_active, &d.tab_active),
            tab_inactive_text: col(&cc.tab_inactive_text, &d.tab_inactive_text),
            split: col(&cc.split, &d.split),
            ansi,
            bold_is_bright: c.bold_is_bright,
            cursor_shape: match c.cursor_style.as_str() {
                "underline" => Some(CursorShape::Underline),
                "bar" | "beam" => Some(CursorShape::Bar),
                "block" => None,
                _ => None,
            },
        }
    }

    fn resolve(&self, c: Color, default: [u8; 3], bold: bool) -> [u8; 3] {
        match c {
            Color::Default => default,
            Color::Idx(n) if bold && self.bold_is_bright && n < 8 => self.ansi[n as usize + 8],
            Color::Idx(n) => self.ansi[n as usize],
            Color::Rgb(r, g, b) => [r, g, b],
        }
    }
}

pub fn rgba(c: [u8; 3]) -> Rgba {
    [c[0], c[1], c[2], 255]
}

pub fn alpha(c: [u8; 3], a: u8) -> Rgba {
    [c[0], c[1], c[2], a]
}

pub fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let f = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t).round() as u8;
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])]
}

pub struct SceneInput<'a> {
    pub mux: &'a Mux,
    pub pal: &'a Palette,
    pub window_focused: bool,
    pub preedit: &'a str,
    /// Device scale factor (for rounded corners etc.).
    pub scale: f32,
    /// Mouse position (for hover highlights).
    pub hover: Option<(i32, i32)>,
    /// Where a dragged tab / pane would land.
    pub drop_hint: Option<Rect>,
    /// Tab being dragged (drawn lifted) and the pointer x.
    pub dragging_tab: Option<(usize, i32)>,
    /// Search hits in the active pane and the current one.
    pub matches: &'a [crate::term::Match],
    pub current_match: Option<usize>,
    /// Link under the pointer (pane, absolute line, columns) to underline.
    pub link: Option<(crate::mux::PaneId, i64, usize, usize)>,
}

/// Where a Tektronix / ReGIS canvas of `cw` x `ch` units is drawn inside
/// pane rectangle `r`, and its scale (pixels per unit).
pub fn vector_rect(r: Rect, padding: i32, cw: f32, ch: f32) -> (Rect, f32) {
    let (iw, ih) = (r.w - 2 * padding, r.h - 2 * padding);
    let s = (iw as f32 / cw).min(ih as f32 / ch).max(0.0001);
    let (dw, dh) = ((cw * s) as i32, (ch * s) as i32);
    (Rect { x: r.x + padding + (iw - dw) / 2, y: r.y + padding + (ih - dh) / 2, w: dw, h: dh }, s)
}

pub fn build(inp: &SceneInput) -> Frame {
    let mux = inp.mux;
    let pal = inp.pal;
    let m = mux.metrics;
    let (cw, ch) = (m.cell_w, m.cell_h);
    let mut f = Layer::default();
    let sc = inp.scale;
    let hover = |r: Rect| inp.hover.map(|(x, y)| r.contains(x, y)).unwrap_or(false);

    // ---- tab bar ---------------------------------------------------------
    if let Some(bar) = mux.layout.tab_bar {
        f.quad(bar, rgba(pal.tab_bar), 0.0);
        f.top_quad(Rect { y: bar.y + bar.h - 1, h: 1, ..bar }, rgba(mix(pal.tab_bar, pal.split, 0.6)), 0.0);
        let inset = (3.0 * sc).round() as i32;
        for (r, i) in &mux.layout.tabs {
            let active = *i == mux.active_tab;
            let tab = &mux.tabs[*i];
            let title = mux.panes.get(&tab.active).map(|p| p.title()).unwrap_or_default();
            let mut r = *r;
            let lifted = inp.dragging_tab.map(|(d, _)| d == *i).unwrap_or(false);
            if let Some((_, px)) = inp.dragging_tab.filter(|_| lifted) {
                r.x = px - r.w / 2;
            }
            let pill = Rect { x: r.x + inset, y: r.y + inset, w: r.w - inset * 2, h: r.h - inset * 2 };
            let hovered = hover(r);
            if active || lifted {
                f.quad(pill, rgba(pal.tab_active), 6.0 * sc);
                f.top_quad(Rect { x: pill.x + pill.w / 4, y: pill.y + pill.h - (2.0 * sc) as i32, w: pill.w / 2, h: (2.0 * sc).max(1.0) as i32 }, rgba(pal.cursor), 1.0 * sc);
            } else if hovered {
                f.quad(pill, rgba(mix(pal.tab_bar, pal.tab_active, 0.55)), 6.0 * sc);
            }
            let panes = tab.panes().len();
            let color = if active { pal.fg } else { pal.tab_inactive_text };
            let label = if panes > 1 { format!("{}  {}  ⧉{}", i + 1, title, panes) } else { format!("{}  {}", i + 1, title) };
            let close = crate::mux::tab_close_rect(r);
            let show_close = (active || hovered) && mux.tabs.len() > 0;
            let text_w = if show_close { close.x - pill.x - cw / 2 } else { pill.w - cw };
            let max_cells = (text_w / cw).max(1) as usize;
            let text_y = r.y + (r.h - ch) / 2;
            push_label(&mut f, &label, pill.x + cw / 2, text_y, cw, max_cells, rgba(color), active);
            if show_close {
                if hover(close) {
                    f.quad(close, alpha(pal.fg, 40), close.w as f32 / 2.0);
                }
                cross(&mut f, close, alpha(color, 230), sc);
            }
        }
        // "+" and "≡" buttons
        let menu_icon = if cfg!(target_os = "linux") { None } else { mux.layout.menu_button };
        for (btn, plus) in [(mux.layout.new_tab_button, true), (menu_icon, false)] {
            let Some(b) = btn else { continue };
            let s = (b.h as f32 * 0.62) as i32;
            let inner = Rect { x: b.x + (b.w - s) / 2, y: b.y + (b.h - s) / 2, w: s, h: s };
            if hover(b) {
                f.quad(inner, alpha(pal.fg, 34), 5.0 * sc);
            }
            let c = rgba(if hover(b) { pal.fg } else { pal.tab_inactive_text });
            let t = (1.5 * sc).round().max(1.0) as i32;
            let l = s * 5 / 9;
            let (cx, cy) = (inner.x + s / 2, inner.y + s / 2);
            if plus {
                f.top_quad(Rect { x: cx - l / 2, y: cy - t / 2, w: l, h: t }, c, t as f32 / 2.0);
                f.top_quad(Rect { x: cx - t / 2, y: cy - l / 2, w: t, h: l }, c, t as f32 / 2.0);
            } else {
                for k in -1..=1 {
                    f.top_quad(Rect { x: cx - l / 2, y: cy - t / 2 + k * l * 2 / 5, w: l, h: t }, c, t as f32 / 2.0);
                }
            }
        }
        #[cfg(target_os = "linux")]
        for (button, label) in [(mux.layout.edit_button, "Edit"), (mux.layout.menu_button, "Menu")] {
            use unicode_width::UnicodeWidthStr;

            if let Some(b) = button {
                let label = crate::i18n::t(label);
                let label_x = b.x + (b.w - label.width() as i32 * cw) / 2;
                if hover(b) {
                    f.quad(b, alpha(pal.fg, 34), 5.0 * sc);
                }
                push_label(&mut f, label, label_x, b.y + (b.h - ch) / 2, cw, (b.w / cw) as usize, rgba(pal.fg), false);
            }
        }
        // window buttons drawn by Lumora (Linux "lumora" decorations)
        for (b, kind) in &mux.layout.window_buttons {
            let hov = hover(*b);
            let close = *kind == crate::mux::WinButton::Close;
            if hov {
                f.quad(*b, if close { [214, 64, 64, 255] } else { alpha(pal.fg, 34) }, 0.0);
            }
            let c = rgba(if hov { if close { [255, 255, 255] } else { pal.fg } } else { pal.tab_inactive_text });
            let s = (b.h as f32 * 0.30) as i32;
            let icon = Rect { x: b.x + (b.w - s) / 2, y: b.y + (b.h - s) / 2, w: s, h: s };
            let t = sc.round().max(1.0) as i32;
            match kind {
                crate::mux::WinButton::Minimize => f.top_quad(Rect { y: icon.y + s / 2, h: t, ..icon }, c, 0.0),
                crate::mux::WinButton::Maximize => {
                    for q in [Rect { h: t, ..icon }, Rect { y: icon.y + s - t, h: t, ..icon }, Rect { w: t, ..icon }, Rect { x: icon.x + s - t, w: t, ..icon }] {
                        f.top_quad(q, c, 0.0);
                    }
                }
                crate::mux::WinButton::Close => cross(&mut f, icon, c, sc),
            }
        }
    }

    // ---- panes -----------------------------------------------------------
    let active_id = mux.active_pane_id();
    let multi = mux.layout.panes.len() > 1;
    for (id, r) in &mux.layout.panes {
        let Some(pane) = mux.panes.get(id) else { continue };
        let is_active = Some(*id) == active_id;
        let mut t = pane.term.lock().unwrap();
        let (dfg, dbg) = if t.modes.reverse_video { (pal.bg, pal.fg) } else { (pal.fg, pal.bg) };
        if t.modes.reverse_video {
            f.under.push(Quad { x: r.x, y: r.y, w: r.w, h: r.h, color: rgba(dbg), radius: 0.0 });
        }
        let ox = r.x + m.padding;
        let oy = r.y + m.padding;
        let clip = Rect { x: r.x, y: r.y, w: r.w, h: r.h };
        let top_abs = t.top_visible_abs();
        let sel = pane.selection;
        let line_th = (ch / 14).max(1);

        // Tektronix / ReGIS overlay replaces the text view
        if t.vector.is_some() {
            let tek_active = t.tek_active();
            let gin = t.tek_gin();
            let cv = t.vector.as_mut().unwrap();
            let (vr, s) = vector_rect(*r, m.padding, cv.width, cv.height);
            let (dx, dy, dw, dh) = (vr.x, vr.y, vr.w, vr.h);
            if gin {
                // crosshair at the pointer (or the centre)
                let (hx, hy) = inp.hover.filter(|&(x, y)| vr.contains(x, y)).unwrap_or((dx + dw / 2, dy + dh / 2));
                let c = rgba(pal.cursor);
                f.over.push(Quad { x: dx, y: hy, w: dw, h: 1, color: c, radius: 0.0 });
                f.over.push(Quad { x: hx, y: dy, w: 1, h: dh, color: c, radius: 0.0 });
            }
            let img = cv.rasterize(dw, dh, dbg, (1.2 * inp.scale).max(1.0));
            f.images.push(ImageDraw { img, x: dx, y: dy, w: dw, h: dh, clip });
            for tx in &cv.texts {
                for (k, c) in tx.text.chars().enumerate() {
                    if c == ' ' {
                        continue;
                    }
                    let gx = dx + ((tx.x + k as f32 * cv.char_w) * s) as i32;
                    let gy = dy + (tx.y * s) as i32;
                    f.glyphs.push(GlyphDraw { x: gx, y: gy, key: GlyphKey { c, bold: false, italic: false, gid: 0 }, color: rgba(tx.color) });
                }
            }
            let frame_c = [pal.split[0], pal.split[1], pal.split[2], 255];
            for q in [(dx, dy, dw, 1), (dx, dy + dh - 1, dw, 1), (dx, dy, 1, dh), (dx + dw - 1, dy, 1, dh)] {
                f.over.push(Quad { x: q.0, y: q.1, w: q.2, h: q.3, color: frame_c, radius: 0.0 });
            }
            let label = match (cv.kind, tek_active) {
                (crate::vector::Kind::Tek, true) if gin => crate::i18n::t("Tektronix GIN · move the crosshair, press a key").to_string(),
                (crate::vector::Kind::Tek, true) => "Tektronix 4014".to_string(),
                (crate::vector::Kind::Tek, false) => crate::i18n::t("Tektronix 4014 · press any key to return").to_string(),
                (crate::vector::Kind::Regis, _) => crate::i18n::t("ReGIS · press any key to return").to_string(),
            };
            let lw: usize = label.chars().map(|c| c.width().unwrap_or(0)).sum();
            let lx = r.x + r.w - m.padding - lw as i32 * cw - cw;
            let ly = r.y + r.h - m.padding - ch;
            push_text(&mut f, &label, lx, ly, cw, lw + 1, [pal.tab_inactive_text[0], pal.tab_inactive_text[1], pal.tab_inactive_text[2], 255], false);
            if multi && !is_active {
                f.over.push(Quad { x: r.x, y: r.y, w: r.w, h: r.h, color: [dbg[0], dbg[1], dbg[2], 70], radius: 0.0 });
            }
            continue;
        }

        // images
        for p in &t.placements {
            if p.alt != t.alt {
                continue;
            }
            let row = p.abs_line - top_abs;
            if row + p.rows as i64 <= 0 || row >= t.rows as i64 {
                continue;
            }
            let area_w = p.cols as i32 * cw;
            let area_h = p.rows as i32 * ch;
            let (iw, ih) = (p.img.w as f32, p.img.h as f32);
            let fits_native = area_w >= iw as i32 && area_h >= ih as i32 && area_w - (iw as i32) < cw && area_h - (ih as i32) < ch;
            let s = if fits_native { 1.0 } else { (area_w as f32 / iw).min(area_h as f32 / ih) };
            f.images.push(ImageDraw {
                img: p.img.clone(),
                x: ox + p.col as i32 * cw,
                y: oy + row as i32 * ch,
                w: (iw * s).round().max(1.0) as i32,
                h: (ih * s).round().max(1.0) as i32,
                clip,
            });
        }

        // cells
        for y in 0..t.rows {
            let Some(row) = t.visible_row(y) else { continue };
            let abs = top_abs + y as i64;
            let py = oy + y as i32 * ch;
            let mut run: Option<(i32, i32, [u8; 3])> = None; // x0, x1, color
            let ncols = row.cells.len().min(t.cols);
            for x in 0..ncols {
                let cell = row.cells[x];
                let bold = cell.flags & attr::BOLD != 0;
                let mut fg = pal.resolve(cell.fg, dfg, bold);
                let mut bg = pal.resolve(cell.bg, dbg, false);
                if cell.flags & attr::REVERSE != 0 {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if cell.flags & attr::DIM != 0 {
                    fg = mix(fg, bg, 0.45);
                }
                if is_active && !inp.matches.is_empty() {
                    use std::cmp::Ordering;
                    let found = inp.matches.binary_search_by(|m| {
                        if m.abs < abs || (m.abs == abs && m.end <= x) {
                            Ordering::Less
                        } else if m.abs > abs || m.start > x {
                            Ordering::Greater
                        } else {
                            Ordering::Equal
                        }
                    });
                    if let Ok(k) = found {
                        let cur = inp.current_match == Some(k);
                        bg = if cur { pal.cursor } else { mix(pal.bg, pal.cursor, 0.35) };
                        fg = if cur { pal.bg } else { pal.fg };
                    }
                }
                if sel.map(|s| s.contains(abs, x)).unwrap_or(false) {
                    fg = pal.sel_fg;
                    bg = pal.sel_bg;
                }
                if cell.flags & attr::HIDDEN != 0 {
                    fg = bg;
                }
                let px = ox + x as i32 * cw;
                // background runs
                if bg != dbg {
                    match &mut run {
                        Some((_, x1, c)) if *c == bg && *x1 == px => *x1 = px + cw,
                        _ => {
                            if let Some((x0, x1, c)) = run.take() {
                                f.under.push(Quad { x: x0, y: py, w: x1 - x0, h: ch, color: rgba(c), radius: 0.0 });
                            }
                            run = Some((px, px + cw, bg));
                        }
                    }
                } else if let Some((x0, x1, c)) = run.take() {
                    f.under.push(Quad { x: x0, y: py, w: x1 - x0, h: ch, color: rgba(c), radius: 0.0 });
                }
                if cell.flags & attr::SPACER != 0 {
                    continue;
                }
                let wide = cell.flags & attr::WIDE != 0;
                let width = if wide { cw * 2 } else { cw };
                let italic = cell.flags & attr::ITALIC != 0;
                if cell.c != ' ' {
                    f.glyphs.push(GlyphDraw { x: px, y: py, key: GlyphKey { c: cell.c, bold, italic, gid: 0 }, color: rgba(fg) });
                }
                if cell.comb != 0 {
                    for mc in t.marks.get(cell.comb).chars() {
                        f.glyphs.push(GlyphDraw { x: px, y: py, key: GlyphKey { c: mc, bold, italic, gid: 0 }, color: rgba(fg) });
                    }
                }
                let hovered_link = inp.link.map(|(lp, la, a, b)| lp == *id && la == abs && x >= a && x < b).unwrap_or(false);
                if hovered_link || (cell.link != 0 && cell.flags & attr::UNDERLINE == 0) {
                    // links: dotted underline, solid while hovered
                    let c = if hovered_link { rgba(pal.cursor) } else { alpha(fg, 140) };
                    let step = if hovered_link { width } else { (line_th * 2).max(2) };
                    let mut lx = px;
                    while lx < px + width {
                        f.over.push(Quad { x: lx, y: py + ch - line_th * 2, w: if hovered_link { width } else { line_th.max(1) }, h: line_th, color: c, radius: 0.0 });
                        lx += step;
                    }
                }
                if cell.flags & attr::UNDERLINE != 0 {
                    f.over.push(Quad { x: px, y: py + ch - line_th * 2, w: width, h: line_th, color: rgba(fg), radius: 0.0 });
                }
                if cell.flags & attr::STRIKE != 0 {
                    f.over.push(Quad { x: px, y: py + ch / 2, w: width, h: line_th, color: rgba(fg), radius: 0.0 });
                }
            }
            if let Some((x0, x1, c)) = run.take() {
                f.under.push(Quad { x: x0, y: py, w: x1 - x0, h: ch, color: rgba(c), radius: 0.0 });
            }
        }

        // cursor
        let show_cursor = t.display_offset == 0 && t.modes.cursor_visible;
        if show_cursor {
            let px = ox + t.cx as i32 * cw;
            let py = oy + t.cy as i32 * ch;
            let cell = t.visible_row(t.cy).and_then(|r| r.cells.get(t.cx)).copied();
            let wide = cell.map(|c| c.flags & attr::WIDE != 0).unwrap_or(false);
            let w = if wide { cw * 2 } else { cw };
            let focused = is_active && inp.window_focused;
            let shape = pal.cursor_shape.filter(|_| t.cursor_shape == CursorShape::Block).unwrap_or(t.cursor_shape);
            let cur = rgba(pal.cursor);
            if is_active && !inp.preedit.is_empty() {
                // IME composition: draw the preedit text over the cursor.
                let pw: i32 = inp.preedit.chars().map(|c| c.width().unwrap_or(1) as i32).sum::<i32>() * cw;
                let pw = pw.max(cw);
                // hide the cell text underneath, then draw the composition
                f.glyphs.retain(|g| !(g.y == py && g.x >= px && g.x < px + pw));
                f.under.push(Quad { x: px, y: py, w: pw, h: ch, color: rgba(mix(pal.bg, pal.cursor, 0.25)), radius: 0.0 });
                push_text(&mut f, inp.preedit, px, py, cw, 64, rgba(pal.fg), false);
                f.over.push(Quad { x: px, y: py + ch - line_th * 2, w: pw, h: line_th, color: cur, radius: 0.0 });
            } else if focused {
                match shape {
                    CursorShape::Block => {
                        f.under.push(Quad { x: px, y: py, w, h: ch, color: cur, radius: 0.0 });
                        if let Some(c) = cell {
                            if c.c != ' ' && c.flags & attr::SPACER == 0 {
                                // recolor the glyph under the cursor
                                for g in f.glyphs.iter_mut().rev() {
                                    if g.x == px && g.y == py {
                                        g.color = rgba(pal.cursor_text);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    CursorShape::Bar => f.over.push(Quad { x: px, y: py, w: (cw / 8).max(2), h: ch, color: cur, radius: 0.0 }),
                    CursorShape::Underline => f.over.push(Quad { x: px, y: py + ch - (ch / 10).max(2), w, h: (ch / 10).max(2), color: cur, radius: 0.0 }),
                }
            } else {
                let b = (inp.scale.round() as i32).max(1);
                f.over.push(Quad { x: px, y: py, w, h: b, color: cur, radius: 0.0 });
                f.over.push(Quad { x: px, y: py + ch - b, w, h: b, color: cur, radius: 0.0 });
                f.over.push(Quad { x: px, y: py, w: b, h: ch, color: cur, radius: 0.0 });
                f.over.push(Quad { x: px + w - b, y: py, w: b, h: ch, color: cur, radius: 0.0 });
            }
        }

        // scrollback position indicator
        if t.display_offset > 0 {
            let total = t.scrollback.len() + t.rows;
            let track_h = r.h - 2 * m.padding;
            let thumb_h = ((t.rows as f32 / total as f32) * track_h as f32).max(ch as f32) as i32;
            let pos = 1.0 - (t.display_offset as f32 / t.scrollback.len().max(1) as f32);
            let ty = r.y + m.padding + ((track_h - thumb_h) as f32 * pos) as i32;
            let tw = (4.0 * inp.scale) as i32;
            f.over.push(Quad { x: r.x + r.w - tw - (2.0 * inp.scale) as i32, y: ty, w: tw, h: thumb_h, color: [pal.fg[0], pal.fg[1], pal.fg[2], 90], radius: tw as f32 / 2.0 });
        }

        if multi && !is_active {
            f.over.push(Quad { x: r.x, y: r.y, w: r.w, h: r.h, color: [dbg[0], dbg[1], dbg[2], 70], radius: 0.0 });
        }
    }

    let grab = (4.0 * sc) as i32;
    for d in &mux.layout.dividers {
        let r = d.rect;
        let near = inp.hover.map(|(x, y)| Rect { x: r.x - grab, y: r.y - grab, w: r.w + grab * 2, h: r.h + grab * 2 }.contains(x, y)).unwrap_or(false);
        if near && inp.drop_hint.is_none() {
            let t = (3.0 * sc) as i32;
            let hr = match d.dir {
                crate::mux::SplitDir::Horizontal => Rect { x: r.x + r.w / 2 - t / 2, w: t, ..r },
                crate::mux::SplitDir::Vertical => Rect { y: r.y + r.h / 2 - t / 2, h: t, ..r },
            };
            f.top_quad(hr, rgba(pal.cursor), t as f32 / 2.0);
        } else {
            f.top_quad(r, rgba(pal.split), 0.0);
        }
    }

    if let Some(h) = inp.drop_hint {
        f.top_quad(h, alpha(pal.cursor, 46), 8.0 * sc);
        let t = (2.0 * sc) as i32;
        for q in [Rect { h: t, ..h }, Rect { y: h.y + h.h - t, h: t, ..h }, Rect { w: t, ..h }, Rect { x: h.x + h.w - t, w: t, ..h }] {
            f.top_quad(q, alpha(pal.cursor, 200), 0.0);
        }
    }
    Frame { clear: rgba(pal.bg), layers: vec![f] }
}

/// An "×" drawn from small squares along both diagonals.
pub fn cross(f: &mut Layer, r: Rect, c: Rgba, sc: f32) {
    let n = r.w.max(4);
    let t = (1.4 * sc).max(1.0);
    let (x0, y0) = (r.x as f32 + r.w as f32 * 0.28, r.y as f32 + r.h as f32 * 0.28);
    let len = r.w as f32 * 0.44;
    for k in 0..=n {
        let p = k as f32 / n as f32 * len;
        for (x, y) in [(x0 + p, y0 + p), (x0 + len - p, y0 + p)] {
            f.over.push(Quad { x: (x - t / 2.0).round() as i32, y: (y - t / 2.0).round() as i32, w: t.round() as i32, h: t.round() as i32, color: c, radius: t / 2.0 });
        }
    }
}

/// Advance of a character in UI text, in tenths of a cell: wide (CJK)
/// characters are set closer than in the terminal grid, which reads better.
pub fn ui_units(c: char) -> i32 {
    match c.width().unwrap_or(0) {
        0 => 0,
        2 => 17,
        _ => 10,
    }
}

/// Width of UI text in pixels.
pub fn label_w(s: &str, cw: i32) -> i32 {
    s.chars().map(ui_units).sum::<i32>() * cw / 10
}

/// UI text (menus, dialogs, tab titles): like `push_text` but with
/// tighter CJK spacing. `max_cells` limits the width (an ellipsis ends it).
pub fn push_label(f: &mut Layer, s: &str, x: i32, y: i32, cw: i32, max_cells: usize, color: Rgba, bold: bool) {
    let max = max_cells as i32 * 10;
    let total: i32 = s.chars().map(ui_units).sum();
    let mut used = 0;
    for c in s.chars() {
        let u = ui_units(c);
        if u == 0 {
            continue;
        }
        if total > max && used + u + 10 > max {
            f.glyphs.push(GlyphDraw { x: x + used * cw / 10, y, key: GlyphKey { c: '…', bold, italic: false, gid: 0 }, color });
            break;
        }
        if c != ' ' {
            // wide glyphs are centered in two cells; pull them back to the pen
            let off = if u == 17 { cw * 3 / 20 } else { 0 };
            f.glyphs.push(GlyphDraw { x: x + used * cw / 10 - off, y, key: GlyphKey { c, bold, italic: false, gid: 0 }, color });
        }
        used += u;
    }
}

pub fn push_text(f: &mut Layer, s: &str, x: i32, y: i32, cw: i32, max_cells: usize, color: Rgba, bold: bool) {
    let mut used = 0usize;
    let total: usize = s.chars().map(|c| c.width().unwrap_or(0)).sum();
    let mut px = x;
    for c in s.chars() {
        let w = c.width().unwrap_or(0);
        if w == 0 {
            continue;
        }
        if total > max_cells && used + w >= max_cells {
            f.glyphs.push(GlyphDraw { x: px, y, key: GlyphKey { c: '…', bold, italic: false, gid: 0 }, color });
            break;
        }
        if used + w > max_cells {
            break;
        }
        if c != ' ' {
            f.glyphs.push(GlyphDraw { x: px, y, key: GlyphKey { c, bold, italic: false, gid: 0 }, color });
        }
        px += cw * w as i32;
        used += w;
    }
}
