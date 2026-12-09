//! Linux framebuffer front end: draws on /dev/fbN with the CPU renderer and
//! reads the keyboard from the controlling tty (a Linux virtual console).
//!
//! Tabs and splits are driven by a tmux-like leader key (default Ctrl+B):
//!   c new tab · n / p next / previous tab · 1-9 select tab
//!   % split left/right · " split top/bottom · o next pane · arrows focus
//!   x close pane · [ / ] scroll page up / down · + / - font size · q quit
//!   leader twice sends the leader key itself

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::Arc;

use crate::config::Config;
use crate::font::Fonts;
use crate::mux::{Metrics, Mux, SpawnConfig, SplitDir};
use crate::render::cpu;
use crate::scene::{self, Palette, SceneInput};

#[repr(C)]
#[derive(Default, Clone, Copy, Debug)]
struct Bitfield {
    offset: u32,
    length: u32,
    msb_right: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy, Debug)]
struct VarInfo {
    xres: u32,
    yres: u32,
    xres_virtual: u32,
    yres_virtual: u32,
    xoffset: u32,
    yoffset: u32,
    bits_per_pixel: u32,
    grayscale: u32,
    red: Bitfield,
    green: Bitfield,
    blue: Bitfield,
    transp: Bitfield,
    nonstd: u32,
    activate: u32,
    height: u32,
    width: u32,
    accel_flags: u32,
    pixclock: u32,
    left_margin: u32,
    right_margin: u32,
    upper_margin: u32,
    lower_margin: u32,
    hsync_len: u32,
    vsync_len: u32,
    sync: u32,
    vmode: u32,
    rotate: u32,
    colorspace: u32,
    reserved: [u32; 4],
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FixInfo {
    id: [u8; 16],
    smem_start: libc::c_ulong,
    smem_len: u32,
    type_: u32,
    type_aux: u32,
    visual: u32,
    xpanstep: u16,
    ypanstep: u16,
    ywrapstep: u16,
    line_length: u32,
    mmio_start: libc::c_ulong,
    mmio_len: u32,
    accel: u32,
    capabilities: u16,
    reserved: [u16; 2],
}

const FBIOGET_VSCREENINFO: libc::c_ulong = 0x4600;
const FBIOGET_FSCREENINFO: libc::c_ulong = 0x4602;
const KDSETMODE: libc::c_ulong = 0x4B3A;
const KD_TEXT: libc::c_ulong = 0;
const KD_GRAPHICS: libc::c_ulong = 1;

struct Framebuffer {
    _file: std::fs::File,
    mem: *mut u8,
    len: usize,
    var: VarInfo,
    line_length: usize,
}

impl Framebuffer {
    fn open(dev: &str) -> Result<Framebuffer, String> {
        let file = OpenOptions::new().read(true).write(true).open(dev).map_err(|e| format!("{}: {}", dev, e))?;
        let fd = file.as_raw_fd();
        let mut var = VarInfo::default();
        let mut fix = FixInfo::default();
        unsafe {
            if libc::ioctl(fd, FBIOGET_VSCREENINFO as _, &mut var) < 0 || libc::ioctl(fd, FBIOGET_FSCREENINFO as _, &mut fix) < 0 {
                return Err(format!("{}: not a framebuffer device", dev));
            }
        }
        if !matches!(var.bits_per_pixel, 16 | 24 | 32) {
            return Err(format!("{}: unsupported {} bits per pixel", dev, var.bits_per_pixel));
        }
        let len = (fix.line_length as usize * var.yres_virtual.max(var.yres) as usize).min(fix.smem_len as usize).max(fix.line_length as usize * var.yres as usize);
        let mem = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
        if mem == libc::MAP_FAILED {
            return Err(format!("{}: mmap failed: {}", dev, std::io::Error::last_os_error()));
        }
        Ok(Framebuffer { _file: file, mem: mem as *mut u8, len, var, line_length: fix.line_length as usize })
    }

    fn pack(&self, p: u32) -> u32 {
        let v = &self.var;
        let ch = |c: u32, bf: &Bitfield| if bf.length == 0 { 0 } else { (c >> (8 - bf.length.min(8))) << bf.offset };
        ch((p >> 16) & 0xff, &v.red) | ch((p >> 8) & 0xff, &v.green) | ch(p & 0xff, &v.blue) | if v.transp.length > 0 { ((1 << v.transp.length) - 1) << v.transp.offset } else { 0 }
    }

    /// Copy rows that changed since `prev`.
    fn blit(&mut self, cur: &[u32], prev: &mut Vec<u32>, w: usize, h: usize) {
        let bpp = (self.var.bits_per_pixel / 8) as usize;
        let full = prev.len() != cur.len();
        for y in 0..h {
            let row = &cur[y * w..(y + 1) * w];
            if !full && row == &prev[y * w..(y + 1) * w] {
                continue;
            }
            let off = (y + self.var.yoffset as usize) * self.line_length + self.var.xoffset as usize * bpp;
            if off + w * bpp > self.len {
                break;
            }
            let dst = unsafe { std::slice::from_raw_parts_mut(self.mem.add(off), w * bpp) };
            for (x, &p) in row.iter().enumerate() {
                let v = self.pack(p).to_le_bytes();
                dst[x * bpp..x * bpp + bpp].copy_from_slice(&v[..bpp]);
            }
        }
        prev.clear();
        prev.extend_from_slice(cur);
    }
}

impl Drop for Framebuffer {
    fn drop(&mut self) {
        unsafe {
            libc::munmap(self.mem as *mut libc::c_void, self.len);
        }
    }
}

/// Puts the console into raw / graphics mode and restores it on drop.
struct Console {
    saved: Option<libc::termios>,
    graphics: bool,
}

impl Console {
    fn enter() -> Console {
        let mut c = Console { saved: None, graphics: false };
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::isatty(0) == 1 && libc::tcgetattr(0, &mut t) == 0 {
                c.saved = Some(t);
                let mut raw = t;
                libc::cfmakeraw(&mut raw);
                libc::tcsetattr(0, libc::TCSANOW, &raw);
            }
            let _ = std::io::stdout().write_all(b"\x1b[?25l");
            let _ = std::io::stdout().flush();
            c.graphics = libc::ioctl(0, KDSETMODE as _, KD_GRAPHICS) == 0;
        }
        c
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        unsafe {
            if self.graphics {
                libc::ioctl(0, KDSETMODE as _, KD_TEXT);
            }
            if let Some(t) = self.saved {
                libc::tcsetattr(0, libc::TCSANOW, &t);
            }
        }
        let _ = std::io::stdout().write_all(b"\x1b[?25h\x1b[2J\x1b[H");
        let _ = std::io::stdout().flush();
    }
}

fn leader_byte(spec: &str) -> u8 {
    let s = spec.to_ascii_lowercase();
    if let Some(k) = s.strip_prefix("ctrl+") {
        if let Some(c) = k.chars().next() {
            if c.is_ascii_lowercase() {
                return c as u8 - b'a' + 1;
            }
        }
    }
    0x02
}

fn metrics(fb: &Framebuffer, fonts: &Fonts, cfg: &Config) -> Metrics {
    let ch = fonts.cell_h as i32;
    Metrics {
        width: fb.var.xres as i32,
        height: fb.var.yres as i32,
        cell_w: fonts.cell_w as i32,
        cell_h: ch,
        padding: cfg.padding as i32,
        tab_bar_h: ch + 8,
        gap: 1,
        bar_left: 0,
        always_bar: false,
    }
}

pub fn run(cfg: Config, dev: &str, program: String, args: Vec<String>) -> Result<(), String> {
    let mut fb = Framebuffer::open(dev)?;
    let px = if cfg.fb_font_size > 0.0 { cfg.fb_font_size } else { cfg.font_size };
    let mut font_px = px;
    let mut fonts = Fonts::new(&cfg.font_family, px, cfg.line_height)?;
    let pal = Palette::from_config(&cfg);
    let leader = leader_byte(&cfg.fb_leader);

    // self-pipe used by pty reader threads to wake the main loop
    let mut fds = [0; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err("pipe failed".into());
    }
    let wake_r = unsafe { OwnedFd::from_raw_fd(fds[0]) };
    let wake_w = unsafe { OwnedFd::from_raw_fd(fds[1]) };
    unsafe {
        libc::fcntl(wake_w.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK);
        libc::fcntl(wake_r.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK);
    }
    let wfd = Arc::new(wake_w);
    let wake: crate::mux::Wake = {
        let wfd = wfd.clone();
        Arc::new(move || unsafe {
            libc::write(wfd.as_raw_fd(), b"x".as_ptr() as *const libc::c_void, 1);
        })
    };

    let spawn = SpawnConfig { program: program.clone(), args, scrollback: cfg.scrollback_lines, fg: pal.fg, bg: pal.bg };
    let mut mux = Mux::new(spawn, wake, metrics(&fb, &fonts, &cfg));
    mux.new_tab().map_err(|e| format!("cannot start {}: {}", program, e))?;

    let _console = Console::enter();
    let (w, h) = (fb.var.xres as usize, fb.var.yres as usize);
    let mut scratch = vec![0u32; w * h];
    let mut prev: Vec<u32> = Vec::new();
    let mut leader_pending = false;
    let mut dirty = true;
    let mut stdin = std::io::stdin();
    let mut buf = [0u8; 4096];

    loop {
        if dirty {
            let frame = scene::build(&SceneInput { mux: &mux, pal: &pal, window_focused: true, preedit: "", scale: 1.0 });
            cpu::draw(&frame, &mut fonts, &mut scratch, w as i32, h as i32);
            fb.blit(&scratch, &mut prev, w, h);
            dirty = false;
        }
        let mut pfd = [
            libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: wake_r.as_raw_fd(), events: libc::POLLIN, revents: 0 },
        ];
        let n = unsafe { libc::poll(pfd.as_mut_ptr(), 2, 1000) };
        if n < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            break;
        }
        if pfd[1].revents != 0 {
            let mut sink = [0u8; 256];
            while unsafe { libc::read(wake_r.as_raw_fd(), sink.as_mut_ptr() as *mut libc::c_void, sink.len()) } > 0 {}
            mux.reap();
            if mux.is_empty() {
                break;
            }
            dirty = true;
            // coalesce bursts of output (~60 fps)
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        if pfd[0].revents & libc::POLLIN != 0 {
            let n = match stdin.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            let input = &buf[..n];
            let mut quit = false;
            let mut i = 0;
            while i < input.len() {
                let b = input[i];
                if leader_pending {
                    leader_pending = false;
                    let rest = &input[i..];
                    let mut used = 1;
                    let res = match b {
                        b'c' => mux.new_tab(),
                        b'n' => Ok(mux.cycle_tab(1)),
                        b'p' => Ok(mux.cycle_tab(-1)),
                        b'1'..=b'9' => Ok(mux.select_tab((b - b'1') as usize)),
                        b'%' => mux.split(SplitDir::Horizontal),
                        b'"' => mux.split(SplitDir::Vertical),
                        b'o' => Ok(mux.cycle_pane(1)),
                        b'x' => {
                            if let Some(id) = mux.active_pane_id() {
                                mux.close_pane(id);
                            }
                            Ok(())
                        }
                        b'[' | b']' => {
                            if let Some(p) = mux.active_pane() {
                                let mut t = p.term.lock().unwrap();
                                let page = t.rows as isize - 1;
                                t.scroll_view(if b == b'[' { page } else { -page });
                            }
                            Ok(())
                        }
                        b'+' | b'=' | b'-' => {
                            font_px = (font_px + if b == b'-' { -1.0 } else { 1.0 }).clamp(6.0, 64.0);
                            fonts.set_size(font_px);
                            mux.set_metrics(metrics(&fb, &fonts, &cfg));
                            Ok(())
                        }
                        b'q' => {
                            quit = true;
                            Ok(())
                        }
                        0x1b if rest.len() >= 3 && (rest[1] == b'[' || rest[1] == b'O') => {
                            used = 3;
                            match rest[2] {
                                b'A' => mux.focus_dir(0, -1),
                                b'B' => mux.focus_dir(0, 1),
                                b'C' => mux.focus_dir(1, 0),
                                b'D' => mux.focus_dir(-1, 0),
                                _ => {}
                            }
                            Ok(())
                        }
                        x if x == leader => {
                            if let Some(p) = mux.active_pane() {
                                p.write(&[leader]);
                            }
                            Ok(())
                        }
                        _ => Ok(()),
                    };
                    if let Err(e) = res {
                        log::error!("{}", e);
                    }
                    i += used;
                    continue;
                }
                if b == leader {
                    leader_pending = true;
                    i += 1;
                    continue;
                }
                // forward everything up to the next leader byte
                let end = input[i..].iter().position(|&c| c == leader).map(|p| i + p).unwrap_or(input.len());
                if let Some(p) = mux.active_pane() {
                    let app_cursor = {
                        let mut t = p.term.lock().unwrap();
                        t.display_offset = 0;
                        if t.vector.is_some() && !t.tek_active() {
                            t.vector = None;
                        }
                        t.modes.app_cursor
                    };
                    let chunk = &input[i..end];
                    if app_cursor && chunk.len() == 3 && chunk[0] == 0x1b && chunk[1] == b'[' && (b'A'..=b'D').contains(&chunk[2]) {
                        p.write(&[0x1b, b'O', chunk[2]]);
                    } else {
                        p.write(chunk);
                    }
                }
                i = end;
            }
            if quit || mux.is_empty() {
                break;
            }
            dirty = true;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_sizes_match_kernel_abi() {
        assert_eq!(std::mem::size_of::<VarInfo>(), 160);
        #[cfg(target_pointer_width = "64")]
        assert_eq!(std::mem::size_of::<FixInfo>(), 80);
    }

    #[test]
    fn leader_parse() {
        assert_eq!(leader_byte("ctrl+b"), 2);
        assert_eq!(leader_byte("ctrl+a"), 1);
    }
}
