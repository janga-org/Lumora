//! Software rasterizer: draws a `Frame` into a 0x00RRGGBB pixel buffer.
//! Used by the CPU window renderer and the Linux framebuffer back end.

use crate::font::Fonts;
use crate::scene::{Frame, Layer, Quad, Rgba};

pub struct Canvas<'a> {
    pub buf: &'a mut [u32],
    pub w: i32,
    pub h: i32,
}

#[inline]
fn blend(dst: u32, c: Rgba, a: u32) -> u32 {
    // a in 0..=255
    if a >= 255 {
        return (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
    }
    if a == 0 {
        return dst;
    }
    let inv = 255 - a;
    let dr = (dst >> 16) & 0xff;
    let dg = (dst >> 8) & 0xff;
    let db = dst & 0xff;
    let r = (c[0] as u32 * a + dr * inv + 127) / 255;
    let g = (c[1] as u32 * a + dg * inv + 127) / 255;
    let b = (c[2] as u32 * a + db * inv + 127) / 255;
    r << 16 | g << 8 | b
}

impl Canvas<'_> {
    fn quad(&mut self, q: &Quad) {
        let x0 = q.x.max(0);
        let y0 = q.y.max(0);
        let x1 = (q.x + q.w).min(self.w);
        let y1 = (q.y + q.h).min(self.h);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let a = q.color[3] as u32;
        if q.radius <= 0.5 {
            for y in y0..y1 {
                let row = &mut self.buf[(y * self.w) as usize..((y + 1) * self.w) as usize];
                for px in &mut row[x0 as usize..x1 as usize] {
                    *px = blend(*px, q.color, a);
                }
            }
            return;
        }
        let r = q.radius.min(q.w as f32 / 2.0).min(q.h as f32 / 2.0);
        let (hw, hh) = (q.w as f32 / 2.0, q.h as f32 / 2.0);
        for y in y0..y1 {
            for x in x0..x1 {
                let lx = (x - q.x) as f32 + 0.5 - hw;
                let ly = (y - q.y) as f32 + 0.5 - hh;
                let qx = lx.abs() - (hw - r);
                let qy = ly.abs() - (hh - r);
                let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
                let d = outside + qx.max(qy).min(0.0) - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let o = (y * self.w + x) as usize;
                    self.buf[o] = blend(self.buf[o], q.color, (a as f32 * cov) as u32);
                }
            }
        }
    }
}

pub fn draw(frame: &Frame, fonts: &mut Fonts, buf: &mut [u32], w: i32, h: i32) {
    let clear = (frame.clear[0] as u32) << 16 | (frame.clear[1] as u32) << 8 | frame.clear[2] as u32;
    buf.fill(clear);
    for layer in &frame.layers {
        draw_layer(layer, fonts, buf, w, h);
    }
}

fn draw_layer(frame: &Layer, fonts: &mut Fonts, buf: &mut [u32], w: i32, h: i32) {
    let mut cv = Canvas { buf, w, h };
    for q in &frame.under {
        cv.quad(q);
    }
    for im in &frame.images {
        let cx0 = im.x.max(im.clip.x).max(0);
        let cy0 = im.y.max(im.clip.y).max(0);
        let cx1 = (im.x + im.w).min(im.clip.x + im.clip.w).min(w);
        let cy1 = (im.y + im.h).min(im.clip.y + im.clip.h).min(h);
        let (iw, ih) = (im.img.w as i64, im.img.h as i64);
        for y in cy0..cy1 {
            let sy = ((y - im.y) as i64 * ih / im.h as i64).min(ih - 1) as usize;
            for x in cx0..cx1 {
                let sx = ((x - im.x) as i64 * iw / im.w as i64).min(iw - 1) as usize;
                let o = (sy * iw as usize + sx) * 4;
                let p = &im.img.rgba[o..o + 4];
                let d = (y * w + x) as usize;
                cv.buf[d] = blend(cv.buf[d], [p[0], p[1], p[2], 255], p[3] as u32);
            }
        }
    }
    for g in &frame.glyphs {
        let Some(bm) = fonts.glyph(g.key) else { continue };
        let gx = g.x + bm.left;
        let gy = g.y + bm.top;
        for yy in 0..bm.h as i32 {
            let y = gy + yy;
            if y < 0 || y >= h {
                continue;
            }
            for xx in 0..bm.w as i32 {
                let x = gx + xx;
                if x < 0 || x >= w {
                    continue;
                }
                let cov = bm.data[(yy as u32 * bm.w + xx as u32) as usize] as u32;
                if cov > 0 {
                    let d = (y * w + x) as usize;
                    cv.buf[d] = blend(cv.buf[d], g.color, cov * g.color[3] as u32 / 255);
                }
            }
        }
    }
    for q in &frame.over {
        cv.quad(q);
    }
}

/// Window renderer on top of softbuffer.
pub struct CpuRenderer {
    _ctx: softbuffer::Context<std::sync::Arc<winit::window::Window>>,
    surface: softbuffer::Surface<std::sync::Arc<winit::window::Window>, std::sync::Arc<winit::window::Window>>,
    size: (u32, u32),
}

impl CpuRenderer {
    pub fn new(window: std::sync::Arc<winit::window::Window>) -> Result<CpuRenderer, String> {
        let ctx = softbuffer::Context::new(window.clone()).map_err(|e| e.to_string())?;
        let surface = softbuffer::Surface::new(&ctx, window.clone()).map_err(|e| e.to_string())?;
        let s = window.inner_size();
        let mut r = CpuRenderer { _ctx: ctx, surface, size: (0, 0) };
        super::Renderer::resize(&mut r, s.width, s.height);
        Ok(r)
    }
}

impl super::Renderer for CpuRenderer {
    fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        if let (Some(nw), Some(nh)) = (std::num::NonZeroU32::new(w), std::num::NonZeroU32::new(h)) {
            if self.surface.resize(nw, nh).is_ok() {
                self.size = (w, h);
            }
        }
    }

    fn render(&mut self, frame: &Frame, fonts: &mut Fonts) {
        let (w, h) = self.size;
        if w == 0 || h == 0 {
            return;
        }
        let Ok(mut buf) = self.surface.buffer_mut() else { return };
        if buf.len() < (w * h) as usize {
            return;
        }
        draw(frame, fonts, &mut buf, w as i32, h as i32);
        let _ = buf.present();
    }

    fn name(&self) -> &'static str {
        "cpu"
    }

    fn info(&self) -> String {
        "CPU (소프트웨어 그리기)".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_math() {
        assert_eq!(blend(0x000000, [255, 255, 255, 255], 255), 0xffffff);
        assert_eq!(blend(0x000000, [255, 0, 0, 255], 128), 0x800000);
        assert_eq!(blend(0x123456, [0, 0, 0, 255], 0), 0x123456);
    }
}
