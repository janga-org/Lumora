//! Inline image support: image decoding, Sixel decoding and Kitty graphics
//! command parsing. Placement on the grid lives in `term.rs`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Decoded RGBA image shared between the terminal and the renderers.
pub struct ImageData {
    /// Process-wide unique id, used by renderers as a texture cache key.
    pub id: u64,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

static NEXT_IMAGE_ID: AtomicU64 = AtomicU64::new(1);

/// Largest image side we accept, to bound memory use.
const MAX_SIDE: u32 = 4096;

pub fn new_image(w: u32, h: u32, rgba: Vec<u8>) -> Option<Arc<ImageData>> {
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE || rgba.len() != (w * h * 4) as usize {
        return None;
    }
    Some(Arc::new(ImageData { id: NEXT_IMAGE_ID.fetch_add(1, Ordering::Relaxed), w, h, rgba }))
}

/// Decode PNG / JPEG / GIF / BMP bytes.
pub fn decode(bytes: &[u8]) -> Option<Arc<ImageData>> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    new_image(w, h, img.into_raw())
}

/// Raw pixels from the Kitty protocol: `f=24` (RGB) or `f=32` (RGBA).
pub fn from_raw(format: u32, w: u32, h: u32, bytes: &[u8]) -> Option<Arc<ImageData>> {
    let n = (w as usize).checked_mul(h as usize)?;
    match format {
        32 if bytes.len() >= n * 4 => new_image(w, h, bytes[..n * 4].to_vec()),
        24 if bytes.len() >= n * 3 => {
            let mut out = Vec::with_capacity(n * 4);
            for p in bytes[..n * 3].chunks_exact(3) {
                out.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
            new_image(w, h, out)
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Sixel
// ---------------------------------------------------------------------------

const VT340: [[u8; 3]; 16] = [
    [0, 0, 0], [51, 51, 204], [204, 36, 36], [51, 204, 51],
    [204, 51, 204], [51, 204, 204], [204, 204, 51], [135, 135, 135],
    [66, 66, 66], [84, 84, 153], [153, 66, 66], [84, 153, 84],
    [153, 84, 153], [84, 153, 153], [153, 153, 84], [204, 204, 204],
];

fn hls_to_rgb(h: u32, l: u32, s: u32) -> [u8; 3] {
    // Sixel hue 0 is blue; shift to the usual convention where 0 is red.
    let h = ((h + 240) % 360) as f32;
    let l = l.min(100) as f32 / 100.0;
    let s = s.min(100) as f32 / 100.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h as u32 / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let f = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [f(r), f(g), f(b)]
}

struct SixelCanvas {
    w: usize,
    h: usize,
    px: Vec<u8>,
    used_w: usize,
    used_h: usize,
}

impl SixelCanvas {
    fn ensure(&mut self, w: usize, h: usize) -> bool {
        if w > MAX_SIDE as usize || h > MAX_SIDE as usize {
            return false;
        }
        if w <= self.w && h <= self.h {
            return true;
        }
        let nw = w.max(self.w).max(64).next_power_of_two().min(MAX_SIDE as usize).max(w);
        let nh = h.max(self.h).max(6).next_power_of_two().min(MAX_SIDE as usize).max(h);
        let mut np = vec![0u8; nw * nh * 4];
        for y in 0..self.h {
            np[y * nw * 4..y * nw * 4 + self.w * 4]
                .copy_from_slice(&self.px[y * self.w * 4..(y + 1) * self.w * 4]);
        }
        self.px = np;
        self.w = nw;
        self.h = nh;
        true
    }
}

/// Decode a Sixel DCS body (everything after the final `q`).
pub fn decode_sixel(data: &[u8]) -> Option<Arc<ImageData>> {
    let mut pal: Vec<[u8; 3]> = (0..256).map(|i| if i < 16 { VT340[i] } else { [0, 0, 0] }).collect();
    let mut cv = SixelCanvas { w: 0, h: 0, px: Vec::new(), used_w: 0, used_h: 0 };
    let mut color = pal[0];
    let (mut x, mut y) = (0usize, 0usize);
    let mut i = 0;

    let read_nums = |i: &mut usize| -> Vec<u32> {
        let mut out = vec![0u32];
        while *i < data.len() {
            match data[*i] {
                b'0'..=b'9' => {
                    let last = out.last_mut().unwrap();
                    *last = last.saturating_mul(10).saturating_add((data[*i] - b'0') as u32);
                }
                b';' => out.push(0),
                _ => break,
            }
            *i += 1;
        }
        out
    };

    while i < data.len() {
        let b = data[i];
        i += 1;
        match b {
            b'"' => {
                let n = read_nums(&mut i);
                if n.len() >= 4 && n[2] > 0 && n[3] > 0 && !cv.ensure(n[2] as usize, n[3] as usize) {
                    return None;
                }
            }
            b'#' => {
                let n = read_nums(&mut i);
                let idx = (n[0] as usize).min(255);
                if n.len() >= 5 {
                    pal[idx] = match n[1] {
                        1 => hls_to_rgb(n[2], n[3], n[4]),
                        _ => {
                            let p = |v: u32| (v.min(100) * 255 / 100) as u8;
                            [p(n[2]), p(n[3]), p(n[4])]
                        }
                    };
                }
                color = pal[idx];
            }
            b'!' => {
                let n = read_nums(&mut i);
                if i < data.len() && (0x3f..=0x7e).contains(&data[i]) {
                    let bits = data[i] - 0x3f;
                    i += 1;
                    let rep = n[0].max(1) as usize;
                    if !paint(&mut cv, x, y, rep, bits, color) {
                        return None;
                    }
                    x += rep;
                }
            }
            b'$' => x = 0,
            b'-' => {
                x = 0;
                y += 6;
            }
            0x3f..=0x7e => {
                if !paint(&mut cv, x, y, 1, b - 0x3f, color) {
                    return None;
                }
                x += 1;
            }
            _ => {}
        }
    }

    let (w, h) = (cv.used_w, cv.used_h);
    if w == 0 || h == 0 {
        return None;
    }
    let mut out = vec![0u8; w * h * 4];
    for row in 0..h {
        out[row * w * 4..(row + 1) * w * 4].copy_from_slice(&cv.px[row * cv.w * 4..row * cv.w * 4 + w * 4]);
    }
    new_image(w as u32, h as u32, out)
}

fn paint(cv: &mut SixelCanvas, x: usize, y: usize, rep: usize, bits: u8, c: [u8; 3]) -> bool {
    if !cv.ensure(x + rep, y + 6) {
        return false;
    }
    cv.used_w = cv.used_w.max(x + rep);
    if bits == 0 {
        return true;
    }
    for k in 0..6 {
        if bits & (1 << k) != 0 {
            let row = y + k;
            cv.used_h = cv.used_h.max(row + 1);
            for xx in x..x + rep {
                let o = (row * cv.w + xx) * 4;
                cv.px[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Kitty graphics protocol
// ---------------------------------------------------------------------------

/// Parsed control keys of one `ESC _ G ... ESC \` command.
#[derive(Default, Clone)]
pub struct KittyCmd {
    pub keys: HashMap<u8, String>,
}

impl KittyCmd {
    pub fn get(&self, k: u8) -> Option<&str> {
        self.keys.get(&k).map(|s| s.as_str())
    }
    pub fn num(&self, k: u8) -> u32 {
        self.get(k).and_then(|v| v.parse().ok()).unwrap_or(0)
    }
    pub fn ch(&self, k: u8, default: u8) -> u8 {
        self.get(k).and_then(|v| v.bytes().next()).unwrap_or(default)
    }
}

/// Split `Gkey=val,key=val;payload` into keys and payload.
pub fn parse_kitty(body: &[u8]) -> (KittyCmd, &[u8]) {
    let body = body.strip_prefix(b"G").unwrap_or(body);
    let (ctrl, payload) = match body.iter().position(|&b| b == b';') {
        Some(p) => (&body[..p], &body[p + 1..]),
        None => (body, &body[body.len()..]),
    };
    let mut cmd = KittyCmd::default();
    for kv in ctrl.split(|&b| b == b',') {
        if kv.len() >= 2 && kv[1] == b'=' {
            cmd.keys.insert(kv[0], String::from_utf8_lossy(&kv[2..]).into_owned());
        }
    }
    (cmd, payload)
}

/// State kept across chunked (`m=1`) transmissions and stored images.
#[derive(Default)]
pub struct KittyState {
    pub images: HashMap<u32, Arc<ImageData>>,
    pub chunk: Option<(KittyCmd, Vec<u8>)>,
    /// Animated images (frame 1 is the image itself).
    pub anims: HashMap<u32, Anim>,
    /// Stored image ids, oldest first (for eviction).
    pub order: std::collections::VecDeque<u32>,
}

impl KittyState {
    pub fn store(&mut self, id: u32, img: Arc<ImageData>) {
        self.images.insert(id, img);
        self.order.retain(|&x| x != id);
        self.order.push_back(id);
    }

    pub fn forget(&mut self, id: u32) {
        self.images.remove(&id);
        self.anims.remove(&id);
        self.order.retain(|&x| x != id);
    }

    pub fn clear(&mut self) {
        self.images.clear();
        self.anims.clear();
        self.order.clear();
    }

    /// Drop the oldest stored image and its animation; false when none is left.
    pub fn evict_oldest(&mut self) -> bool {
        match self.order.pop_front() {
            Some(id) => {
                self.images.remove(&id);
                self.anims.remove(&id);
                true
            }
            None => false,
        }
    }
}

/// A Kitty animation: frames with their gaps, and the playback state.
pub struct Anim {
    pub frames: Vec<(Arc<ImageData>, u32)>,
    pub current: usize,
    /// 1 stopped, 2 waiting for frames, 3 running.
    pub state: u32,
    /// Loops left (0 = forever).
    pub loops: u32,
    pub next: Option<std::time::Instant>,
}

/// Largest decompressed payload accepted (`o=z`).
pub const MAX_INFLATE: usize = 256 * 1024 * 1024;

/// Undo `o=z` (zlib) compression.
pub fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, MAX_INFLATE).ok()
}

/// Paste `src` over `dst` at (x, y): alpha blending, or replacing pixels.
pub fn compose(dst: &ImageData, src: &ImageData, x: u32, y: u32, replace: bool) -> Option<Arc<ImageData>> {
    let mut px = dst.rgba.clone();
    for sy in 0..src.h {
        let dy = y + sy;
        if dy >= dst.h {
            break;
        }
        for sx in 0..src.w {
            let dx = x + sx;
            if dx >= dst.w {
                break;
            }
            let s = ((sy * src.w + sx) * 4) as usize;
            let d = ((dy * dst.w + dx) * 4) as usize;
            let a = src.rgba[s + 3] as u32;
            if replace || a == 255 {
                px[d..d + 4].copy_from_slice(&src.rgba[s..s + 4]);
            } else if a > 0 {
                for k in 0..3 {
                    px[d + k] = ((src.rgba[s + k] as u32 * a + px[d + k] as u32 * (255 - a)) / 255) as u8;
                }
                px[d + 3] = (a + px[d + 3] as u32 * (255 - a) / 255).min(255) as u8;
            }
        }
    }
    new_image(dst.w, dst.h, px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixel_basic() {
        // 2 columns, full 6-pixel band, red.
        let img = decode_sixel(b"#1;2;100;0;0#1~~").unwrap();
        assert_eq!((img.w, img.h), (2, 6));
        assert_eq!(&img.rgba[0..4], &[255, 0, 0, 255]);
    }

    #[test]
    fn sixel_repeat_and_newline() {
        let img = decode_sixel(b"#0!5~-!3~").unwrap();
        assert_eq!((img.w, img.h), (5, 12));
    }

    #[test]
    fn kitty_parse() {
        let (c, p) = parse_kitty(b"Ga=T,f=100,i=7;QUJD");
        assert_eq!(c.ch(b'a', b't'), b'T');
        assert_eq!(c.num(b'f'), 100);
        assert_eq!(c.num(b'i'), 7);
        assert_eq!(p, b"QUJD");
    }

    #[test]
    fn raw_rgb() {
        let img = from_raw(24, 1, 1, &[1, 2, 3]).unwrap();
        assert_eq!(img.rgba, vec![1, 2, 3, 255]);
    }
}
