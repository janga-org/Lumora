//! Font discovery (fontdb), fallback and glyph rasterization (ab_glyph).
//! Box-drawing and block characters are drawn procedurally so lines join
//! seamlessly between cells.

use std::collections::HashMap;
use std::sync::Arc;

use ab_glyph::{point, Font, FontVec, ScaleFont};
use fontdb::{Database, Family, Query, Style, Weight, ID};
use unicode_width::UnicodeWidthChar;

/// 8-bit coverage bitmap, positioned relative to the cell's top-left corner.
pub struct GlyphBitmap {
    pub left: i32,
    pub top: i32,
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

#[derive(Hash, Eq, PartialEq, Clone, Copy, Debug)]
pub struct GlyphKey {
    pub c: char,
    pub bold: bool,
    pub italic: bool,
    /// Shaped glyph id in the primary face (ligatures); 0 = use `c`.
    pub gid: u16,
}

/// Characters that may form programming ligatures (=> != -> <= ...).
pub fn ligature_char(c: char) -> bool {
    "!#$%&*+-./:;<=>?@\\^_|~".contains(c)
}

struct Fallback {
    id: ID,
    loaded: Option<Option<usize>>,
}

pub struct Fonts {
    db: Database,
    fonts: Vec<FontVec>,
    /// regular, bold, italic, bold-italic
    styles: [usize; 4],
    synth_bold: [bool; 4],
    primary_monospaced: bool,
    fallbacks: Vec<Fallback>,
    /// Face index inside the font file, per loaded font (for shaping).
    face_index: Vec<u32>,
    /// Loaded font is a color (bitmap emoji) font.
    color: Vec<bool>,
    color_cache: HashMap<char, Option<Arc<crate::graphics::ImageData>>>,
    shape_cache: HashMap<(String, usize), Option<Vec<u16>>>,
    char_font: HashMap<char, Option<usize>>,
    cache: HashMap<GlyphKey, Option<Arc<GlyphBitmap>>>,
    line_height: f32,
    pub px: f32,
    pub cell_w: u32,
    pub cell_h: u32,
    baseline: f32,
    /// Bumped whenever cached bitmaps become invalid (size change).
    pub generation: u64,
    /// Family name of the primary face.
    pub family: String,
}

fn primary_candidates() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["JetBrains Mono", "SF Mono", "Menlo", "Monaco"]
    } else {
        &["JetBrains Mono", "DejaVu Sans Mono", "Noto Sans Mono", "Liberation Mono", "Ubuntu Mono", "Hack"]
    }
}

const CJK_ZH: &[&str] = &["PingFang SC", "Noto Sans Mono CJK SC", "Noto Sans CJK SC", "WenQuanYi Zen Hei Mono", "WenQuanYi Micro Hei"];
const CJK_JA: &[&str] = &["Hiragino Sans", "Hiragino Kaku Gothic ProN", "Noto Sans Mono CJK JP", "Noto Sans CJK JP", "TakaoGothic"];

/// Fallback faces in order: the UI language's CJK faces come first so Han
/// characters take the expected regional forms.
fn fallback_names() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = match crate::i18n::current() {
        crate::i18n::Lang::Zh => CJK_ZH.to_vec(),
        crate::i18n::Lang::Ja => CJK_JA.to_vec(),
        _ => Vec::new(),
    };
    v.extend(FALLBACKS.iter().filter(|f| !v.contains(f)).copied().collect::<Vec<_>>());
    v
}

const FALLBACKS: &[&str] = &[
    "D2Coding",
    "Apple SD Gothic Neo",
    "Noto Sans Mono CJK KR",
    "Noto Sans CJK KR",
    "NanumGothicCoding",
    "NanumGothic",
    "Symbols Nerd Font Mono",
    "Symbols Nerd Font",
    "Apple Symbols",
    "Noto Sans Symbols 2",
    "Noto Sans Symbols",
    "DejaVu Sans",
    "Menlo",
    "Hiragino Sans",
    "PingFang SC",
    "Noto Sans CJK SC",
    "Noto Sans CJK JP",
    "Noto Sans CJK TC",
    "WenQuanYi Zen Hei",
    "Arial Unicode MS",
    "Apple Color Emoji",
    "Noto Color Emoji",
    "Segoe UI Emoji",
];

fn load_face(db: &Database, id: ID) -> Option<(FontVec, u32)> {
    db.with_face_data(id, |data, index| FontVec::try_from_vec_and_index(data.to_vec(), index).ok().map(|f| (f, index))).flatten()
}

fn is_color_family(db: &Database, id: ID) -> bool {
    db.face(id).map(|f| f.families.iter().any(|(n, _)| n.contains("Emoji"))).unwrap_or(false)
}

fn query(db: &Database, family: &str, bold: bool, italic: bool) -> Option<ID> {
    let fam = [Family::Name(family)];
    let q = Query {
        families: &fam,
        weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        style: if italic { Style::Italic } else { Style::Normal },
        ..Query::default()
    };
    let id = db.query(&q)?;
    // fontdb returns the closest face of the family; require the family to match.
    let face = db.face(id)?;
    face.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(family)).then_some(id)
}

impl Fonts {
    pub fn new(user_families: &[String], px: f32, line_height: f32) -> Result<Fonts, String> {
        let mut db = Database::new();
        db.load_system_fonts();
        let mut families: Vec<String> = user_families.to_vec();
        families.extend(primary_candidates().iter().map(|s| s.to_string()));

        let mut fonts = Vec::new();
        let mut face_index = Vec::new();
        let mut styles = [0usize; 4];
        let mut synth_bold = [false; 4];
        let mut primary_family = None;
        let mut primary_monospaced = true;
        for fam in &families {
            if let Some(id) = query(&db, fam, false, false) {
                if let Some((f, ix)) = load_face(&db, id) {
                    // Symbol and emoji faces can supplement text without supplying its grid metrics.
                    if f.glyph_id('0').0 == 0 || f.glyph_id('M').0 == 0 || is_color_family(&db, id) {
                        continue;
                    }
                    primary_monospaced = db.face(id).is_some_and(|face| face.monospaced);
                    fonts.push(f);
                    face_index.push(ix);
                    primary_family = Some(fam.clone());
                    break;
                }
            }
        }
        let mut family = primary_family.clone().unwrap_or_default();
        if fonts.is_empty() {
            // Any monospace face at all.
            let id = db.query(&Query { families: &[Family::Monospace], ..Query::default() }).ok_or("no usable font found")?;
            let (f, ix) = load_face(&db, id).ok_or("cannot load font")?;
            fonts.push(f);
            face_index.push(ix);
            if let Some(face) = db.face(id) {
                primary_monospaced = face.monospaced;
                family = face.families.first().map(|n| n.0.clone()).unwrap_or_default();
            }
        }
        if let Some(fam) = &primary_family {
            for (i, (b, it)) in [(true, false), (false, true), (true, true)].into_iter().enumerate() {
                let slot = i + 1;
                let id = query(&db, fam, b, it).filter(|id| {
                    let f = db.face(*id).unwrap();
                    (!b || f.weight.0 >= 600) && (!it || f.style != Style::Normal)
                });
                match id.and_then(|id| load_face(&db, id)) {
                    Some((f, ix)) => {
                        fonts.push(f);
                        face_index.push(ix);
                        styles[slot] = fonts.len() - 1;
                    }
                    None => {
                        // Fall back to the regular (or italic) face, emboldened.
                        styles[slot] = if it && styles[2] != 0 { styles[2] } else { 0 };
                        synth_bold[slot] = b;
                    }
                }
            }
        } else {
            synth_bold = [false, true, false, true];
        }

        let mut seen = std::collections::HashSet::new();
        let fallbacks = user_families.iter().map(String::as_str)
            .chain(fallback_names())
            .filter(|f| !f.eq_ignore_ascii_case(&family))
            .filter_map(|f| query(&db, f, false, false))
            .filter(|id| seen.insert(*id))
            .map(|id| Fallback { id, loaded: None })
            .collect();

        let mut me = Fonts {
            db,
            fonts,
            styles,
            synth_bold,
            primary_monospaced,
            fallbacks,
            color: vec![false; face_index.len()],
            face_index,
            color_cache: HashMap::new(),
            shape_cache: HashMap::new(),
            char_font: HashMap::new(),
            cache: HashMap::new(),
            line_height,
            px,
            cell_w: 1,
            cell_h: 1,
            baseline: 0.0,
            generation: 0,
            family,
        };
        me.set_size(px);
        Ok(me)
    }

    /// Installed font families, sorted for the preferences picker.
    pub fn installed_families(&self) -> Vec<String> {
        let mut families: Vec<String> = self.db.faces()
            .filter(|face| cfg!(target_os = "linux") || face.monospaced)
            .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
            .collect();
        families.sort_by_cached_key(|name| name.to_lowercase());
        families.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        families
    }

    pub fn set_size(&mut self, px: f32) {
        let px = px.clamp(4.0, 300.0);
        self.px = px;
        let f = &self.fonts[self.styles[0]];
        let scale = f.pt_to_px_scale(px).unwrap_or(px.into());
        let sf = f.as_scaled(scale);
        let natural = sf.ascent() - sf.descent();
        let cell_h = (natural * self.line_height).round().max(1.0);
        self.cell_w = sf.h_advance(f.glyph_id('0')).round().max(1.0) as u32;
        self.cell_h = cell_h as u32;
        self.baseline = ((cell_h - natural) / 2.0 + sf.ascent()).round();
        self.cache.clear();
        self.color_cache.clear();
        self.generation += 1;
    }

    fn font_for(&mut self, c: char) -> Option<usize> {
        if let Some(r) = self.char_font.get(&c) {
            return *r;
        }
        let mut found = None;
        if self.fonts[self.styles[0]].glyph_id(c).0 != 0 {
            found = Some(self.styles[0]);
        } else {
            for i in 0..self.fallbacks.len() {
                let idx = match self.fallbacks[i].loaded {
                    Some(v) => v,
                    None => {
                        let id = self.fallbacks[i].id;
                        let color = is_color_family(&self.db, id);
                        let v = load_face(&self.db, id).map(|(f, ix)| {
                            self.fonts.push(f);
                            self.face_index.push(ix);
                            self.color.push(color);
                            self.fonts.len() - 1
                        });
                        self.fallbacks[i].loaded = Some(v);
                        v
                    }
                };
                if let Some(idx) = idx {
                    if self.fonts[idx].glyph_id(c).0 != 0 {
                        found = Some(idx);
                        break;
                    }
                }
            }
        }
        self.char_font.insert(c, found);
        found
    }

    fn render_gid(&mut self, key: GlyphKey) -> Option<GlyphBitmap> {
        let slot = key.bold as usize + 2 * key.italic as usize;
        let fi = self.styles[slot];
        let synth = self.synth_bold[slot];
        let font = &self.fonts[fi];
        let scale = font.pt_to_px_scale(self.px).unwrap_or(self.px.into());
        let glyph = ab_glyph::GlyphId(key.gid).with_scale_and_position(scale, point(0.0, self.baseline));
        let outlined = font.outline_glyph(glyph)?;
        bitmap(&outlined, synth)
    }

    /// Glyph ids for a run of ligature characters, when the font's
    /// ligatures change anything: one entry per char, 0 = draw the char
    /// itself, u16::MAX = covered by a ligature on an earlier char.
    pub fn ligatures(&mut self, run: &str, bold: bool, italic: bool) -> Option<Vec<u16>> {
        if !self.primary_monospaced {
            return None;
        }
        let slot = bold as usize + 2 * italic as usize;
        let fi = self.styles[slot];
        let key = (run.to_string(), fi);
        if let Some(v) = self.shape_cache.get(&key) {
            return v.clone();
        }
        let r = self.shape(run, fi);
        if self.shape_cache.len() > 4096 {
            self.shape_cache.clear();
        }
        self.shape_cache.insert(key, r.clone());
        r
    }

    fn shape(&self, run: &str, fi: usize) -> Option<Vec<u16>> {
        let font = &self.fonts[fi];
        let face = rustybuzz::Face::from_slice(font.as_slice(), self.face_index[fi])?;
        let mut buf = rustybuzz::UnicodeBuffer::new();
        buf.push_str(run);
        let out = rustybuzz::shape(&face, &[], buf);
        let starts: Vec<usize> = run.char_indices().map(|(b, _)| b).collect();
        let mut ids = vec![u16::MAX; starts.len()];
        let mut changed = false;
        for g in out.glyph_infos() {
            let Some(ci) = starts.iter().position(|&b| b == g.cluster as usize) else { continue };
            if ids[ci] != u16::MAX {
                continue; // several glyphs for one char: keep the char
            }
            let ch = run[starts[ci]..].chars().next().unwrap();
            let plain = font.glyph_id(ch).0;
            let gid = g.glyph_id as u16;
            ids[ci] = if gid == plain { 0 } else { gid };
            changed |= gid != plain;
        }
        if ids.iter().any(|&g| g == u16::MAX) {
            changed = true;
        }
        changed.then_some(ids)
    }

    /// Color bitmap (emoji) for a character, when a color font draws it.
    pub fn color_glyph(&mut self, c: char) -> Option<Arc<crate::graphics::ImageData>> {
        if (c as u32) < 0x2000 {
            return None;
        }
        if let Some(v) = self.color_cache.get(&c) {
            return v.clone();
        }
        let r = self.font_for(c).filter(|&fi| self.color.get(fi).copied().unwrap_or(false)).and_then(|fi| {
            let font = &self.fonts[fi];
            let want = (self.cell_h as u16).saturating_mul(2).max(32);
            let img = font.glyph_raster_image2(font.glyph_id(c), want)?;
            match img.format {
                ab_glyph::GlyphImageFormat::Png => {
                    let dec = image::load_from_memory_with_format(img.data, image::ImageFormat::Png).ok()?.to_rgba8();
                    crate::graphics::new_image(dec.width(), dec.height(), dec.into_raw())
                }
                ab_glyph::GlyphImageFormat::BitmapPremulBgra32 => {
                    let (w, h) = (img.width as u32, img.height as u32);
                    let mut px = img.data.to_vec();
                    for p in px.chunks_exact_mut(4) {
                        p.swap(0, 2);
                    }
                    crate::graphics::new_image(w, h, px)
                }
                _ => None,
            }
        });
        // emoji images are large: keep a few thousand
        if self.color_cache.len() >= 2048 {
            self.color_cache.clear();
        }
        self.color_cache.insert(c, r.clone());
        r
    }

    pub fn glyph(&mut self, key: GlyphKey) -> Option<Arc<GlyphBitmap>> {
        if let Some(g) = self.cache.get(&key) {
            return g.clone();
        }
        let g = self.render(key).map(Arc::new);
        // a program can print every character there is: start over past a
        // limit (bitmaps are cheap to draw again)
        if self.cache.len() >= 32_768 {
            self.cache.clear();
        }
        self.cache.insert(key, g.clone());
        g
    }

    /// A character for a cell of `cell_w` x `cell_h` pixels, whatever the
    /// terminal font size (text of Tektronix / ReGIS drawings, which scales
    /// with the drawing). The bitmap is placed relative to the cell's top-left.
    pub fn glyph_at(&mut self, c: char, cell_w: f32, cell_h: f32) -> Option<GlyphBitmap> {
        if c.is_whitespace() || c.is_control() || !(2.0..=1000.0).contains(&cell_h) || !(1.0..=1000.0).contains(&cell_w) {
            return None;
        }
        let ratio = cell_h / self.cell_h.max(1) as f32;
        let fi = self.font_for(c)?;
        let font = &self.fonts[fi];
        let gid = font.glyph_id(c);
        let px = self.px * ratio;
        let mut scale = font.pt_to_px_scale(px).unwrap_or(px.into());
        let adv = font.as_scaled(scale).h_advance(gid);
        // one cell per character: wide characters are squeezed into it
        let dx = if adv > cell_w * 1.05 {
            let fit = cell_w / adv;
            scale.x *= fit;
            scale.y *= fit.max(0.6);
            0.0
        } else {
            ((cell_w - adv) / 2.0).max(0.0)
        };
        let glyph = gid.with_scale_and_position(scale, point(dx, self.baseline * ratio));
        let outlined = font.outline_glyph(glyph)?;
        bitmap(&outlined, false)
    }

    fn render(&mut self, key: GlyphKey) -> Option<GlyphBitmap> {
        let c = key.c;
        if c == ' ' || c == '\u{a0}' || c == '\u{200d}' || ('\u{fe00}'..='\u{fe0f}').contains(&c) {
            return None;
        }
        if key.gid != 0 {
            return self.render_gid(key);
        }
        if let Some(g) = crate::font::boxdraw(c, self.cell_w, self.cell_h) {
            return Some(g);
        }
        let slot = key.bold as usize + 2 * key.italic as usize;
        let primary = self.styles[0];
        let fi = match self.font_for(c)? {
            i if i == primary => self.styles[slot],
            i => i,
        };
        let synth = self.synth_bold[slot] || (key.bold && fi != self.styles[slot]);
        let font = &self.fonts[fi];
        let gid = font.glyph_id(c);
        let mut scale = font.pt_to_px_scale(self.px).unwrap_or(self.px.into());
        let cells = c.width().unwrap_or(1).clamp(1, 2) as f32;
        let target = self.cell_w as f32 * cells;
        let mut adv = font.as_scaled(scale).h_advance(gid);
        let is_fallback = fi != self.styles[slot] && fi != primary;
        if adv > target * 1.05 {
            let fit = target / adv;
            scale.x *= fit;
            if is_fallback || self.primary_monospaced {
                scale.y *= fit;
            }
            adv = target;
        }
        // Keep proportional letters centered on the same terminal grid.
        let mut dx = if is_fallback || !self.primary_monospaced { ((target - adv) / 2.0).max(0.0).round() } else { 0.0 };
        if c.width() == Some(0) {
            // Combining mark drawn at its base cell: zero-advance marks hang
            // left of their origin, so put the origin at the cell's end.
            dx = if adv < self.cell_w as f32 * 0.3 { self.cell_w as f32 } else { ((self.cell_w as f32 - adv) / 2.0).round() };
        }
        let glyph = gid.with_scale_and_position(scale, point(dx, self.baseline));
        let outlined = font.outline_glyph(glyph)?;
        bitmap(&outlined, synth)
    }
}

fn bitmap(outlined: &ab_glyph::OutlinedGlyph, synth: bool) -> Option<GlyphBitmap> {
    {
        let b = outlined.px_bounds();
        let (w, h) = (b.width().ceil() as u32, b.height().ceil() as u32);
        if w == 0 || h == 0 {
            return None;
        }
        let extra = synth as u32;
        let mut data = vec![0u8; ((w + extra) * h) as usize];
        outlined.draw(|x, y, v| {
            if x < w && y < h {
                let o = (y * (w + extra) + x) as usize;
                data[o] = (v.clamp(0.0, 1.0) * 255.0) as u8;
            }
        });
        if synth {
            let stride = (w + 1) as usize;
            for y in 0..h as usize {
                for x in (1..stride).rev() {
                    let o = y * stride + x;
                    data[o] = data[o].max(data[o - 1]);
                }
            }
        }
        Some(GlyphBitmap { left: b.min.x.floor() as i32, top: b.min.y.floor() as i32, w: w + extra, h, data })
    }
}

/// Weights for the four arms (up, down, left, right): 0 none, 1 light, 2 heavy.
fn box_arms(c: char) -> Option<[u8; 4]> {
    Some(match c {
        '─' => [0, 0, 1, 1],
        '━' => [0, 0, 2, 2],
        '│' => [1, 1, 0, 0],
        '┃' => [2, 2, 0, 0],
        '┌' => [0, 1, 0, 1],
        '┏' => [0, 2, 0, 2],
        '┐' => [0, 1, 1, 0],
        '┓' => [0, 2, 2, 0],
        '└' => [1, 0, 0, 1],
        '┗' => [2, 0, 0, 2],
        '┘' => [1, 0, 1, 0],
        '┛' => [2, 0, 2, 0],
        '├' => [1, 1, 0, 1],
        '┣' => [2, 2, 0, 2],
        '┤' => [1, 1, 1, 0],
        '┫' => [2, 2, 2, 0],
        '┬' => [0, 1, 1, 1],
        '┳' => [0, 2, 2, 2],
        '┴' => [1, 0, 1, 1],
        '┻' => [2, 0, 2, 2],
        '┼' => [1, 1, 1, 1],
        '╋' => [2, 2, 2, 2],
        '╴' => [0, 0, 1, 0],
        '╵' => [1, 0, 0, 0],
        '╶' => [0, 0, 0, 1],
        '╷' => [0, 1, 0, 0],
        _ => return None,
    })
}

/// Procedural box-drawing lines and block elements.
pub fn boxdraw(c: char, cw: u32, ch: u32) -> Option<GlyphBitmap> {
    let (w, h) = (cw as i32, ch as i32);
    let mut data = vec![0u8; (cw * ch) as usize];
    let mut fill = |x0: i32, y0: i32, x1: i32, y1: i32, v: u8| {
        for y in y0.max(0)..y1.min(h) {
            for x in x0.max(0)..x1.min(w) {
                data[(y * w + x) as usize] = v;
            }
        }
    };
    if let Some(arms) = box_arms(c) {
        let light = ((cw as f32) / 9.0).round().max(1.0) as i32;
        let thick = |wt: u8| if wt == 2 { light * 2 + 1 } else { light };
        let cx = w / 2;
        let cy = h / 2;
        let maxv = arms.iter().map(|&a| thick(a)).max().unwrap_or(light);
        let [u, d, l, r] = arms;
        if u > 0 {
            let t = thick(u);
            fill(cx - t / 2, 0, cx - t / 2 + t, cy + maxv - maxv / 2, 255);
        }
        if d > 0 {
            let t = thick(d);
            fill(cx - t / 2, cy - maxv / 2, cx - t / 2 + t, h, 255);
        }
        if l > 0 {
            let t = thick(l);
            fill(0, cy - t / 2, cx + maxv - maxv / 2, cy - t / 2 + t, 255);
        }
        if r > 0 {
            let t = thick(r);
            fill(cx - maxv / 2, cy - t / 2, w, cy - t / 2 + t, 255);
        }
    } else {
        match c {
            '█' => fill(0, 0, w, h, 255),
            '▀' => fill(0, 0, w, h / 2, 255),
            '▄' => fill(0, h - h / 2, w, h, 255),
            '▌' => fill(0, 0, w / 2, h, 255),
            '▐' => fill(w - w / 2, 0, w, h, 255),
            '░' => fill(0, 0, w, h, 64),
            '▒' => fill(0, 0, w, h, 128),
            '▓' => fill(0, 0, w, h, 192),
            '▁'..='▇' => {
                let n = c as i32 - '▁' as i32 + 1;
                fill(0, h - h * n / 8, w, h, 255)
            }
            '▉'..='▏' => {
                let n = 8 - (c as i32 - '▉' as i32 + 1);
                fill(0, 0, w * n / 8, h, 255)
            }
            '▔' => fill(0, 0, w, (h / 8).max(1), 255),
            '▕' => fill(w - (w / 8).max(1), 0, w, h, 255),
            '▖' => fill(0, h / 2, w / 2, h, 255),
            '▗' => fill(w / 2, h / 2, w, h, 255),
            '▘' => fill(0, 0, w / 2, h / 2, 255),
            '▝' => fill(w / 2, 0, w, h / 2, 255),
            '▙' => {
                fill(0, 0, w / 2, h, 255);
                fill(0, h / 2, w, h, 255)
            }
            '▛' => {
                fill(0, 0, w, h / 2, 255);
                fill(0, 0, w / 2, h, 255)
            }
            '▜' => {
                fill(0, 0, w, h / 2, 255);
                fill(w / 2, 0, w, h, 255)
            }
            '▟' => {
                fill(w / 2, 0, w, h, 255);
                fill(0, h / 2, w, h, 255)
            }
            '▚' => {
                fill(0, 0, w / 2, h / 2, 255);
                fill(w / 2, h / 2, w, h, 255)
            }
            '▞' => {
                fill(w / 2, 0, w, h / 2, 255);
                fill(0, h / 2, w / 2, h, 255)
            }
            _ => return None,
        }
    }
    Some(GlyphBitmap { left: 0, top: 0, w: cw, h: ch, data })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_line_spans_cell() {
        let g = boxdraw('─', 10, 20).unwrap();
        let row: Vec<u8> = (0..10).map(|x| g.data[(10 * 10 + x) as usize]).collect();
        assert!(row.iter().all(|&v| v == 255));
        assert!(boxdraw('a', 10, 20).is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn proportional_system_family_can_be_selected() {
        let fonts = Fonts::new(&[], 12.0, 1.15).expect("default fonts");
        let family = fonts.db.faces().filter(|face| !face.monospaced)
            .filter_map(|face| face.families.first().map(|(name, _)| name))
            .find(|name| matches!(name.as_str(), "DejaVu Sans" | "Liberation Sans" | "Noto Sans"));
        if let Some(family) = family {
            assert!(fonts.installed_families().contains(family));
            let mut fonts = Fonts::new(&[family.clone()], 12.0, 1.15).unwrap();
            assert_eq!(&fonts.family, family);
            assert!(!fonts.primary_monospaced);
            assert!(fonts.glyph(GlyphKey { c: 'W', bold: false, italic: false, gid: 0 }).is_some());
        }
    }

    #[test]
    fn system_fonts_load() {
        let mut f = Fonts::new(&[], 14.0, 1.2).expect("font");
        assert!(f.cell_w > 0 && f.cell_h > f.cell_w);
        assert!(f.glyph(GlyphKey { c: 'A', bold: false, italic: false, gid: 0 }).is_some());
        assert!(f.glyph(GlyphKey { c: 'A', bold: true, italic: false, gid: 0 }).is_some());
    }
}
