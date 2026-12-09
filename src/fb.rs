//! Linux framebuffer front end: draws on /dev/fbN with the CPU renderer and
//! reads the keyboard from the controlling tty (a Linux virtual console).
//!
//! The mouse is read from /dev/input/mice (ImPS/2, with wheel) and drawn by
//! Lumora; tabs, menus, preferences and drag and drop work as in the window.
//!
//! A tmux-like leader key (default Ctrl+B) drives everything from the keyboard:
//!   c new tab · n / p next / previous tab · 1-9 select tab
//!   % split left/right · " split top/bottom · o next pane · arrows focus
//!   x close pane · ! pane to new tab · & merge tab · [ / ] scroll
//!   + / - font size · , preferences · ? manual · i about · m menu · q quit
//!   leader twice sends the leader key itself

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::Arc;

use crate::app::{Button, Core, Geom, Pointer};
use crate::config::Config;
use crate::input::{Action, Key, Mods, Named};
use crate::render::cpu;
use crate::scene::{Layer, Quad};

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

/// PS/2 mouse from /dev/input/mice (switched to ImPS/2 for the wheel).
struct Mouse {
    file: std::fs::File,
    wheel: bool,
    buf: Vec<u8>,
    buttons: u8,
}

struct MouseEvent {
    dx: i32,
    dy: i32,
    wheel: i32,
    /// (button, pressed)
    changes: Vec<(Button, bool)>,
}

impl Mouse {
    fn open(dev: &str) -> Option<Mouse> {
        if dev.is_empty() {
            return None;
        }
        let mut wheel = false;
        let file = match OpenOptions::new().read(true).write(true).open(dev) {
            Ok(mut f) => {
                // "set sample rate 200, 100, 80" switches to ImPS/2, then ask the id
                if f.write_all(&[0xf3, 200, 0xf3, 100, 0xf3, 80, 0xf2]).is_ok() {
                    let mut reply = [0u8; 16];
                    std::thread::sleep(std::time::Duration::from_millis(30));
                    unsafe { libc::fcntl(f.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
                    if let Ok(n) = f.read(&mut reply) {
                        wheel = reply[..n].iter().rev().find(|&&b| b != 0xfa) == Some(&3);
                    }
                }
                f
            }
            Err(_) => OpenOptions::new().read(true).open(dev).ok()?,
        };
        unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
        Some(Mouse { file, wheel, buf: Vec::new(), buttons: 0 })
    }

    fn read(&mut self) -> Vec<MouseEvent> {
        let mut tmp = [0u8; 256];
        while let Ok(n) = self.file.read(&mut tmp) {
            if n == 0 {
                break;
            }
            self.buf.extend_from_slice(&tmp[..n]);
        }
        let size = if self.wheel { 4 } else { 3 };
        let mut out = Vec::new();
        let mut i = 0;
        while i + size <= self.buf.len() {
            let p = &self.buf[i..i + size];
            if p[0] & 0x08 == 0 {
                i += 1; // resynchronize: bit 3 is always set in the first byte
                continue;
            }
            let dx = if p[0] & 0x10 != 0 { p[1] as i32 - 256 } else { p[1] as i32 };
            let dy = if p[0] & 0x20 != 0 { p[2] as i32 - 256 } else { p[2] as i32 };
            let wheel = if self.wheel { p[3] as i8 as i32 } else { 0 };
            let b = p[0] & 0x07;
            let mut changes = Vec::new();
            for (bit, btn) in [(1u8, Button::Left), (2, Button::Right), (4, Button::Middle)] {
                if (b ^ self.buttons) & bit != 0 {
                    changes.push((btn, b & bit != 0));
                }
            }
            self.buttons = b;
            out.push(MouseEvent { dx, dy: -dy, wheel, changes });
            i += size;
        }
        self.buf.drain(..i);
        out
    }
}

/// The mouse pointer, drawn on top of everything.
fn pointer_layer(x: i32, y: i32, kind: Pointer, s: i32) -> Layer {
    let mut l = Layer::default();
    let q = |l: &mut Layer, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]| l.over.push(Quad { x, y, w, h, color: c, radius: 0.0 });
    let (black, white) = ([0, 0, 0, 255], [255, 255, 255, 255]);
    match kind {
        Pointer::Text => {
            q(&mut l, x - s, y - 8 * s, 3 * s, 16 * s, black);
            q(&mut l, x - 3 * s, y - 9 * s, 7 * s, 3 * s, black);
            q(&mut l, x - 3 * s, y + 6 * s, 7 * s, 3 * s, black);
            q(&mut l, x, y - 7 * s, s, 14 * s, white);
            q(&mut l, x - 2 * s, y - 8 * s, 5 * s, s, white);
            q(&mut l, x - 2 * s, y + 7 * s, 5 * s, s, white);
        }
        _ => {
            // classic arrow: a white triangle with a black outline
            let h = 16;
            for r in 0..h {
                let w = (r * 2 / 3 + 1).min(11);
                q(&mut l, x, y + r * s, (w + 1) * s, s, black);
            }
            for r in 1..h - 1 {
                let w = (r * 2 / 3).min(10) - 1;
                if w > 0 {
                    q(&mut l, x + s, y + r * s, w * s, s, white);
                }
            }
        }
    }
    l
}

/// A key from the console, or text typed while a dialog wants text.
#[derive(Clone, Debug, PartialEq)]
enum Input {
    Key(Mods, Key),
    Text(String),
}

fn mods(shift: bool, ctrl: bool, alt: bool) -> Mods {
    Mods { shift, ctrl, alt, sup: false }
}

/// Modifiers from an xterm parameter (`1;5` -> ctrl).
fn csi_mods(p: Option<u32>) -> Mods {
    let m = p.unwrap_or(1).saturating_sub(1);
    mods(m & 1 != 0, m & 4 != 0, m & 2 != 0)
}

/// Named key of a console escape sequence after ESC, and its length.
/// Returns (None, len) for a sequence to skip.
fn escape_key(rest: &[u8]) -> (Option<(Mods, Named)>, usize) {
    let none = Mods::default();
    match rest {
        // Linux console F1-F5
        [b'[', b'[', c @ b'A'..=b'E', ..] => (Some((none, Named::F(c - b'A' + 1))), 4),
        // xterm F1-F4 and application-mode cursor keys
        [b'O', c, ..] => {
            let k = match c {
                b'P' => Named::F(1),
                b'Q' => Named::F(2),
                b'R' => Named::F(3),
                b'S' => Named::F(4),
                b'A' => Named::Up,
                b'B' => Named::Down,
                b'C' => Named::Right,
                b'D' => Named::Left,
                b'H' => Named::Home,
                b'F' => Named::End,
                _ => return (None, 3),
            };
            (Some((none, k)), 3)
        }
        [b'[', ..] => {
            // CSI params final
            let Some(fin) = rest.iter().skip(1).position(|c| (0x40..=0x7e).contains(c)).map(|p| p + 1) else {
                return (None, rest.len() + 1);
            };
            let used = fin + 2;
            let params: Vec<Option<u32>> = std::str::from_utf8(&rest[1..fin]).unwrap_or("").split(';').map(|p| p.parse().ok()).collect();
            let m = csi_mods(params.get(1).copied().flatten());
            let k = match rest[fin] {
                b'A' => Named::Up,
                b'B' => Named::Down,
                b'C' => Named::Right,
                b'D' => Named::Left,
                b'H' => Named::Home,
                b'F' => Named::End,
                b'P' => Named::F(1),
                b'Q' => Named::F(2),
                b'R' => Named::F(3),
                b'S' => Named::F(4),
                b'Z' => return (Some((mods(true, false, false), Named::Tab)), used),
                b'~' => match params.first().copied().flatten() {
                    Some(1 | 7) => Named::Home,
                    Some(2) => Named::Insert,
                    Some(3) => Named::Delete,
                    Some(4 | 8) => Named::End,
                    Some(5) => Named::PageUp,
                    Some(6) => Named::PageDown,
                    Some(n @ 11..=15) => Named::F((n - 10) as u8),
                    Some(n @ 17..=21) => Named::F((n - 11) as u8),
                    Some(n @ 23..=24) => Named::F((n - 12) as u8),
                    _ => return (None, used),
                },
                _ => return (None, used),
            };
            (Some((m, k)), used)
        }
        _ => (None, 0),
    }
}

/// Parse console input into keys for menus / dialogs. With `text`, printable
/// characters (any case, any script) come as text, as the window front end
/// sends them to a dialog that wants text.
fn parse_keys(input: &[u8], text: bool) -> Vec<Input> {
    let mut v = Vec::new();
    let mut i = 0;
    let none = Mods::default();
    while i < input.len() {
        let b = input[i];
        if b == 0x1b {
            let rest = &input[i + 1..];
            let (k, used) = escape_key(rest);
            if used > 0 {
                if let Some((m, k)) = k {
                    v.push(Input::Key(m, Key::Named(k)));
                }
                i += 1 + used;
                continue;
            }
            // ESC + key: Alt
            match rest.first() {
                Some(&c) if (0x21..=0x7e).contains(&c) => {
                    v.push(Input::Key(mods(c.is_ascii_uppercase(), false, true), Key::Char(c.to_ascii_lowercase() as char)));
                    i += 2;
                }
                _ => {
                    v.push(Input::Key(none, Key::Named(Named::Escape)));
                    i += 1;
                }
            }
            continue;
        }
        let k = match b {
            b'\r' | b'\n' => Key::Named(Named::Enter),
            b'\t' => Key::Named(Named::Tab),
            0x7f | 0x08 => Key::Named(Named::Backspace),
            0x00 => {
                v.push(Input::Key(mods(false, true, false), Key::Named(Named::Space)));
                i += 1;
                continue;
            }
            0x01..=0x1a => {
                v.push(Input::Key(mods(false, true, false), Key::Char((b'a' + b - 1) as char)));
                i += 1;
                continue;
            }
            0x1c..=0x1f => {
                v.push(Input::Key(mods(false, true, false), Key::Char((b'\\' + b - 0x1c) as char)));
                i += 1;
                continue;
            }
            b' ' if !text => Key::Named(Named::Space),
            _ if b >= 0x20 => {
                // one UTF-8 character
                let len = match b {
                    0xf0.. => 4,
                    0xe0.. => 3,
                    0xc0.. => 2,
                    _ => 1,
                };
                let end = (i + len).min(input.len());
                let s = String::from_utf8_lossy(&input[i..end]).into_owned();
                i = end;
                if text {
                    match v.last_mut() {
                        Some(Input::Text(t)) => t.push_str(&s),
                        _ => v.push(Input::Text(s)),
                    }
                } else if b.is_ascii_graphic() {
                    v.push(Input::Key(mods(b.is_ascii_uppercase(), false, false), Key::Char(b.to_ascii_lowercase() as char)));
                }
                continue;
            }
            _ => {
                i += 1;
                continue;
            }
        };
        v.push(Input::Key(none, k));
        i += 1;
    }
    v
}

/// Feed console keys to an open menu or dialog.
fn ui_input(core: &mut Core, input: &[u8]) {
    for k in parse_keys(input, core.ui.wants_text()) {
        match k {
            Input::Text(t) => core.ui_text(&t),
            Input::Key(m, k) => {
                core.mods = m;
                core.key(Some(&k));
            }
        }
    }
    core.mods = Mods::default();
}

/// A function key bound to a command or text runs it (as in the window);
/// returns the bytes used, or 0 when the input does not start with one.
fn fn_key_binding(core: &mut Core, input: &[u8]) -> usize {
    if input.first() != Some(&0x1b) {
        return 0;
    }
    let (Some((m, k @ Named::F(_))), used) = escape_key(&input[1..]) else { return 0 };
    core.mods = m;
    let done = core.key(Some(&Key::Named(k)));
    core.mods = Mods::default();
    if done {
        1 + used
    } else {
        0
    }
}

pub fn run(cfg: Config, dev: &str, program: String, args: Vec<String>) -> Result<(), String> {
    let mut fb = Framebuffer::open(dev)?;
    let leader = leader_byte(&cfg.fb_leader);
    let mut mouse = Mouse::open(&cfg.fb_mouse);
    if mouse.is_none() && !cfg.fb_mouse.is_empty() {
        log::warn!("no mouse: cannot open {} (add yourself to the 'input' group)", cfg.fb_mouse);
    }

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

    let (w, h) = (fb.var.xres as usize, fb.var.yres as usize);
    // fb_font_size renders the UI at that pixel size without touching font_size
    let scale = if cfg.fb_font_size > 0.0 { cfg.fb_font_size / cfg.font_size.max(1.0) } else { 1.0 };
    let geom = Geom { width: w as i32, height: h as i32, scale, bar_left: 0.0, always_bar: true, window_buttons: false };
    let mut core = Core::new(cfg, program, args, wake, geom)?;
    core.renderer_info = format!("CPU · {} {} ({}x{}, {}bpp)", crate::i18n::t("framebuffer"), dev, w, h, fb.var.bits_per_pixel);

    let _console = Console::enter();
    let mut scratch = vec![0u32; w * h];
    let mut prev: Vec<u32> = Vec::new();
    let mut leader_pending = false;
    let mut dirty = true;
    let mut stdin = std::io::stdin();
    let mut buf = [0u8; 4096];
    let mut clipboard = String::new();
    let (mut mx, mut my) = (w as i32 / 2, h as i32 / 2);
    let mut show_pointer = false;
    let psize = ((h as f32 / 720.0).round() as i32).max(1);

    loop {
        // carry out requests from the core
        let out = core.take_out();
        if out.quit {
            break;
        }
        if let Some(c) = out.copy {
            clipboard = c;
        }
        if out.paste && !clipboard.is_empty() {
            core.paste(&clipboard.clone());
        }
        if out.redraw {
            dirty = true;
        }
        if dirty {
            let mut frame = core.frame();
            if show_pointer {
                frame.layers.push(pointer_layer(mx, my, core.pointer, psize));
            }
            cpu::draw(&frame, &mut core.fonts, &mut scratch, w as i32, h as i32);
            fb.blit(&scratch, &mut prev, w, h);
            dirty = false;
        }
        let mfd = mouse.as_ref().map(|m| m.file.as_raw_fd()).unwrap_or(-1);
        let mut pfd = [
            libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: wake_r.as_raw_fd(), events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: mfd, events: libc::POLLIN, revents: 0 },
        ];
        // image animations need timed redraws
        let timeout = match core.tick() {
            Some(t) => t.saturating_duration_since(std::time::Instant::now()).as_millis().min(1000) as i32,
            None => 1000,
        };
        let n = unsafe { libc::poll(pfd.as_mut_ptr(), 3, timeout) };
        if n < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            break;
        }
        if pfd[1].revents != 0 {
            let mut sink = [0u8; 256];
            while unsafe { libc::read(wake_r.as_raw_fd(), sink.as_mut_ptr() as *mut libc::c_void, sink.len()) } > 0 {}
            core.after_output();
            // coalesce bursts of output (~60 fps)
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        if pfd[2].revents & libc::POLLIN != 0 {
            if let Some(m) = mouse.as_mut() {
                for ev in m.read() {
                    if ev.dx != 0 || ev.dy != 0 {
                        mx = (mx + ev.dx).clamp(0, w as i32 - 1);
                        my = (my + ev.dy).clamp(0, h as i32 - 1);
                        show_pointer = true;
                        core.mouse_move(mx, my);
                        dirty = true;
                    }
                    for (b, down) in ev.changes {
                        if down {
                            core.mouse_down(b, mx, my);
                        } else {
                            core.mouse_up(b, mx, my);
                        }
                    }
                    if ev.wheel != 0 {
                        core.wheel_lines(-ev.wheel as f64, false);
                    }
                }
            }
        }
        if pfd[0].revents & libc::POLLIN != 0 {
            let n = match stdin.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            let input = &buf[..n];
            show_pointer = false;
            dirty = true;
            // menus and dialogs take the keyboard
            if core.ui.is_open() {
                ui_input(&mut core, input);
                continue;
            }
            let mut i = 0;
            while i < input.len() {
                let b = input[i];
                if leader_pending {
                    leader_pending = false;
                    let rest = &input[i..];
                    let mut used = 1;
                    match b {
                        b'c' => core.action(Action::NewTab),
                        b'n' => core.action(Action::NextTab),
                        b'p' => core.action(Action::PrevTab),
                        b'1'..=b'9' => core.action(Action::Tab(b - b'0')),
                        b'%' => core.action(Action::SplitHorizontal),
                        b'"' => core.action(Action::SplitVertical),
                        b'o' => core.action(Action::NextPane),
                        b'x' => core.action(Action::ClosePane),
                        b'!' => core.action(Action::DetachPane),
                        b'&' => core.action(Action::MergeTab),
                        b'[' => core.action(Action::ScrollPageUp),
                        b']' => core.action(Action::ScrollPageDown),
                        b'+' | b'=' => core.action(Action::FontBigger),
                        b'-' => core.action(Action::FontSmaller),
                        b'0' => core.action(Action::FontReset),
                        b',' => core.action(Action::Preferences),
                        b'?' => core.action(Action::Manual),
                        b'i' => core.action(Action::About),
                        b'm' => core.action(Action::Menu),
                        b'y' => core.action(Action::Copy),
                        b'v' => core.action(Action::Paste),
                        b'q' => core.action(Action::Quit),
                        0x1b if rest.len() >= 3 && (rest[1] == b'[' || rest[1] == b'O') => {
                            used = 3;
                            match rest[2] {
                                b'A' => core.action(Action::FocusUp),
                                b'B' => core.action(Action::FocusDown),
                                b'C' => core.action(Action::FocusRight),
                                b'D' => core.action(Action::FocusLeft),
                                _ => {}
                            }
                        }
                        x if x == leader => core.write_active(&[leader]),
                        _ => {}
                    }
                    i += used;
                    continue;
                }
                if b == leader {
                    leader_pending = true;
                    i += 1;
                    continue;
                }
                let used = fn_key_binding(&mut core, &input[i..]);
                if used > 0 {
                    i += used;
                    // a command may open a menu: the rest of the input is for it
                    if core.ui.is_open() {
                        ui_input(&mut core, &input[i..]);
                        break;
                    }
                    continue;
                }
                // forward everything up to the next leader byte or escape
                // sequence (which may be a function key with a binding)
                let end = input[i + 1..].iter().position(|&c| c == leader || c == 0x1b).map(|p| i + 1 + p).unwrap_or(input.len());
                let app_cursor = core.mux.active_pane().map(|p| p.term.lock().unwrap().modes.app_cursor).unwrap_or(false);
                let chunk = &input[i..end];
                if app_cursor && chunk.len() == 3 && chunk[0] == 0x1b && chunk[1] == b'[' && (b'A'..=b'D').contains(&chunk[2]) {
                    core.write_active(&[0x1b, b'O', chunk[2]]);
                } else {
                    core.write_active(chunk);
                }
                i = end;
            }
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
    fn console_keys() {
        let n = Mods::default();
        let ctrl = mods(false, true, false);
        let k = |m, k| Input::Key(m, k);
        assert_eq!(
            parse_keys(b"\x1b[A\x1b\rq\x1b[6~", false),
            vec![k(n, Key::Named(Named::Up)), k(n, Key::Named(Named::Escape)), k(n, Key::Named(Named::Enter)), k(n, Key::Char('q')), k(n, Key::Named(Named::PageDown))]
        );
        // ctrl, alt, shift, function keys, delete
        assert_eq!(
            parse_keys(b"\x01\x1bxQ\x1b[[A\x1b[21~\x1b[24~\x1b[3~\x1b[15;5~", false),
            vec![
                k(ctrl, Key::Char('a')),
                k(mods(false, false, true), Key::Char('x')),
                k(mods(true, false, false), Key::Char('q')),
                k(n, Key::Named(Named::F(1))),
                k(n, Key::Named(Named::F(10))),
                k(n, Key::Named(Named::F(12))),
                k(n, Key::Named(Named::Delete)),
                k(ctrl, Key::Named(Named::F(5))),
            ]
        );
        // a dialog that wants text gets case, spaces and Hangul as they are
        assert_eq!(parse_keys("Ab 한\r".as_bytes(), true), vec![Input::Text("Ab 한".into()), k(n, Key::Named(Named::Enter))]);
    }

    #[test]
    fn leader_parse() {
        assert_eq!(leader_byte("ctrl+b"), 2);
        assert_eq!(leader_byte("ctrl+a"), 1);
    }
}
