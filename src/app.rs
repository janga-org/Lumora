//! Front-end independent application core: actions, menus, preferences and
//! all mouse handling (tabs, splits, selection, drag and drop). The winit
//! window (`gui.rs`) and the Linux framebuffer (`fb.rs`) only translate their
//! input into calls here and carry out the requests left in `Out`.

use std::time::Instant;

use crate::i18n::t;
use crate::config::Config;
use crate::font::Fonts;
use crate::input::{self, Action, Binding, Key, Mods, Named};
use crate::mux::{tab_close_rect, Divider, Metrics, Mux, PaneId, Rect, Selection, Side, SpawnConfig, SplitDir, WinButton, Wake};
use crate::scene::{self, Frame, Palette, SceneInput};
use crate::ui::{Apply, Cmd, MenuItem, Ui, UiResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Pointer {
    #[default]
    Default,
    Text,
    Hand,
    ResizeH,
    ResizeV,
    Grab,
}

/// Requests for the front end, collected while handling an event.
#[derive(Default)]
pub struct Out {
    pub redraw: bool,
    pub quit: bool,
    pub drag_window: bool,
    pub toggle_fullscreen: bool,
    pub minimize: bool,
    pub maximize: bool,
    /// Put this text on the clipboard.
    pub copy: Option<String>,
    /// Read the clipboard and call `Core::paste`.
    pub paste: bool,
    /// Fonts or decorations changed: the front end may need to resize.
    pub fonts_changed: bool,
    /// UI language changed: rebuild native menus.
    pub menus_changed: bool,
}

/// Window geometry the front end provides (physical pixels).
#[derive(Clone, Copy, Debug, Default)]
pub struct Geom {
    pub width: i32,
    pub height: i32,
    pub scale: f32,
    /// Space reserved left of the tab bar (macOS window buttons), logical px.
    pub bar_left: f32,
    /// Always show the tab bar.
    pub always_bar: bool,
    /// Lumora draws minimize / maximize / close in the tab bar.
    pub window_buttons: bool,
}

enum Drag {
    None,
    Select(PaneId),
    Report(PaneId, u8),
    Divider(Divider),
    Tab { idx: usize, start: (i32, i32), moved: bool, was_active: usize },
    Pane { id: PaneId, start: (i32, i32), moved: bool },
}

enum Drop {
    /// Next to a pane.
    Pane(PaneId, Side, Rect),
    /// Reorder: tab position in the bar.
    TabSlot(usize),
    /// As a new tab.
    NewTab,
}

struct Click {
    at: Instant,
    x: i32,
    y: i32,
    count: u8,
}

pub struct Core {
    pub cfg: Config,
    pub pal: Palette,
    pub bindings: Vec<Binding>,
    pub mux: Mux,
    pub fonts: Fonts,
    pub font_size: f32,
    pub geom: Geom,
    pub ui: Ui,
    /// The shortcut editor was waiting for a key at the last UI event.
    capturing_keys: bool,
    pub mods: Mods,
    pub cursor: (i32, i32),
    pub focused: bool,
    pub preedit: String,
    pub pointer: Pointer,
    pub renderer_info: String,
    pub out: Out,
    drag: Drag,
    last_click: Option<Click>,
    wheel_accum: f64,
    hover_key: u64,
    /// Find bar state (search in the active pane).
    pub find: Option<Find>,
    /// Link under the pointer while the link modifier is held.
    link_hover: Option<(PaneId, i64, usize, usize, String)>,
    last_notify: Option<Instant>,
}

pub struct Find {
    pub query: String,
    pub matches: Vec<crate::term::Match>,
    pub current: Option<usize>,
    pane: PaneId,
}

/// Modifier that turns text links into clickable links (⌘ on macOS, Ctrl elsewhere).
fn link_mod(m: &Mods) -> bool {
    if cfg!(target_os = "macos") {
        m.sup
    } else {
        m.ctrl
    }
}

/// Open a link with the system's handler. Only well-known schemes are
/// accepted: links come from programs running in the terminal.
pub fn open_link(url: &str) {
    let ok = ["http://", "https://", "file://", "ftp://", "mailto:"].iter().any(|s| url.len() > s.len() && url.to_ascii_lowercase().starts_with(s));
    if !ok || url.chars().any(|c| c.is_control()) {
        log::warn!("refusing to open link: {:?}", url);
        return;
    }
    let prog = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let mut cmd = std::process::Command::new(prog);
    if url.to_ascii_lowercase().starts_with("file://") {
        // A file link may point at a script or an app, and the text shown for
        // an OSC 8 link need not match it: show the file in its folder instead
        // of opening it.
        let Some(path) = file_url_path(url) else {
            log::warn!("refusing to open link: {:?}", url);
            return;
        };
        if path.is_dir() {
            cmd.arg(&path);
        } else if cfg!(target_os = "macos") {
            cmd.arg("-R").arg(&path);
        } else {
            match path.parent() {
                Some(dir) => cmd.arg(dir),
                None => return,
            };
        }
    } else {
        cmd.arg(url);
    }
    spawn_detached(cmd, prog);
}

/// The local path of a `file://` URL (host empty or localhost), percent-decoded.
fn file_url_path(url: &str) -> Option<std::path::PathBuf> {
    let rest = &url[7..];
    let slash = rest.find('/')?;
    let host = &rest[..slash];
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        return None;
    }
    let raw = rest[slash..].split(['?', '#']).next()?.as_bytes();
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' && i + 2 < raw.len() {
            let hex = std::str::from_utf8(&raw[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
    use std::os::unix::ffi::OsStringExt;
    let p = std::path::PathBuf::from(std::ffi::OsString::from_vec(out));
    p.is_absolute().then_some(p)
}

/// Start a helper program without a terminal and reap it from a thread, so
/// finished helpers do not stay behind as zombies.
fn spawn_detached(mut cmd: std::process::Command, what: &str) {
    let r = cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    match r {
        Ok(mut child) => {
            let _ = std::thread::Builder::new().name("reap".into()).spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => log::warn!("{}: {}", what, e),
    }
}

/// Show a desktop notification (OSC 9 / 777). Text is passed as arguments,
/// never through a shell.
fn notify(title: &str, body: &str) {
    let cmd = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("osascript");
        c.args(["-e", "on run argv", "-e", "display notification (item 2 of argv) with title (item 1 of argv)", "-e", "end run", title, body]);
        c
    } else {
        let mut c = std::process::Command::new("notify-send");
        c.args(["--app-name=Lumora", "--", title, body]);
        c
    };
    spawn_detached(cmd, "notification");
}

/// Font work the scene cannot do: color emoji become images and runs of
/// ligature characters are shaped.
fn finish_layer(fonts: &mut Fonts, l: &mut crate::scene::Layer, cw: i32, ch: i32, ligatures: bool) {
    use unicode_width::UnicodeWidthChar;
    let mut keep = Vec::with_capacity(l.glyphs.len());
    for g in l.glyphs.drain(..) {
        if let Some(img) = fonts.color_glyph(g.key.c) {
            let bw = if g.key.c.width() == Some(2) { cw * 2 } else { cw };
            let s = bw.min(ch);
            l.images.push(crate::scene::ImageDraw { img, x: g.x + (bw - s) / 2, y: g.y + (ch - s) / 2, w: s, h: s, clip: Rect { x: g.x, y: g.y, w: bw, h: ch } });
        } else {
            keep.push(g);
        }
    }
    l.glyphs = keep;
    if !ligatures {
        return;
    }
    let lig = crate::font::ligature_char;
    let n = l.glyphs.len();
    let mut drop = vec![false; n];
    let mut i = 0;
    while i < n {
        let g = &l.glyphs[i];
        if !lig(g.key.c) || g.key.gid != 0 {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < n {
            let (p, q) = (&l.glyphs[j - 1], &l.glyphs[j]);
            if !lig(q.key.c) || q.y != p.y || q.x != p.x + cw || q.key.bold != g.key.bold || q.key.italic != g.key.italic {
                break;
            }
            j += 1;
        }
        if j - i >= 2 {
            let run: String = l.glyphs[i..j].iter().map(|g| g.key.c).collect();
            if let Some(ids) = fonts.ligatures(&run, g.key.bold, g.key.italic) {
                for (k, id) in ids.iter().enumerate() {
                    match *id {
                        u16::MAX => drop[i + k] = true,
                        0 => {}
                        id => l.glyphs[i + k].key.gid = id,
                    }
                }
            }
        }
        i = j;
    }
    let mut k = 0;
    l.glyphs.retain(|_| {
        k += 1;
        !drop[k - 1]
    });
}

impl Core {
    pub fn new(cfg: Config, program: String, args: Vec<String>, wake: Wake, geom: Geom) -> Result<Core, String> {
        crate::i18n::set(crate::i18n::Lang::parse(&cfg.language));
        let fonts = Fonts::new(&cfg.font_family, cfg.font_size * geom.scale, cfg.line_height)?;
        let pal = Palette::from_config(&cfg);
        let spawn = SpawnConfig { program: program.clone(), args, scrollback: cfg.scrollback_lines, fg: pal.fg, bg: pal.bg };
        let mux = Mux::new(spawn, wake, Metrics::default());
        let mut core = Core {
            bindings: input::bindings(&cfg.keys),
            font_size: cfg.font_size,
            cfg,
            pal,
            mux,
            fonts,
            geom,
            ui: Ui::new(),
            capturing_keys: false,
            mods: Mods::default(),
            cursor: (-1, -1),
            focused: true,
            preedit: String::new(),
            pointer: Pointer::Default,
            renderer_info: String::new(),
            out: Out::default(),
            drag: Drag::None,
            last_click: None,
            wheel_accum: 0.0,
            find: None,
            link_hover: None,
            last_notify: None,
            hover_key: 0,
        };
        core.mux.metrics = core.metrics();
        core.mux.new_tab().map_err(|e| format!("cannot start {}: {}", program, e))?;
        core.relayout();
        Ok(core)
    }

    pub fn take_out(&mut self) -> Out {
        std::mem::take(&mut self.out)
    }

    pub fn metrics(&self) -> Metrics {
        let g = self.geom;
        let sc = |v: f32| (v * g.scale).round() as i32;
        let cell_h = self.fonts.cell_h as i32;
        Metrics {
            width: g.width,
            height: g.height,
            cell_w: self.fonts.cell_w as i32,
            cell_h,
            padding: sc(self.cfg.padding as f32),
            tab_bar_h: (cell_h + sc(14.0)).max(sc(32.0)),
            gap: sc(1.0).max(1),
            bar_left: sc(g.bar_left),
            always_bar: g.always_bar,
            window_buttons: g.window_buttons,
        }
    }

    pub fn set_geom(&mut self, g: Geom) {
        let rescale = (g.scale - self.geom.scale).abs() > 0.001;
        self.geom = g;
        if rescale {
            self.fonts.set_size(self.font_size * g.scale);
        }
        self.relayout();
    }

    pub fn relayout(&mut self) {
        let m = self.metrics();
        self.mux.set_metrics(m);
        self.ui.set_geo(m.width, m.height, m.cell_w, m.cell_h, self.geom.scale);
        self.out.redraw = true;
    }

    pub fn frame(&mut self) -> Frame {
        let drop_hint = match self.drag {
            Drag::Tab { moved: true, .. } | Drag::Pane { moved: true, .. } => match self.drop_target(self.cursor.0, self.cursor.1) {
                Some(Drop::Pane(_, _, r)) => Some(r),
                Some(Drop::NewTab) => self.mux.layout.new_tab_button,
                _ => None,
            },
            _ => None,
        };
        let dragging_tab = match self.drag {
            Drag::Tab { idx, moved: true, .. } if self.mux.layout.tab_bar.map(|b| self.cursor.1 < b.y + b.h).unwrap_or(false) => Some((idx, self.cursor.0)),
            _ => None,
        };
        let hover = (self.cursor.0 >= 0 && !self.ui.is_open()).then_some(self.cursor);
        let fonts = std::cell::RefCell::new(&mut self.fonts);
        let mut f = scene::build(&SceneInput {
            mux: &self.mux,
            pal: &self.pal,
            window_focused: self.focused,
            preedit: &self.preedit,
            scale: self.geom.scale,
            hover,
            drop_hint,
            dragging_tab,
            matches: self.find.as_ref().filter(|f| Some(f.pane) == self.mux.active_pane_id()).map(|f| f.matches.as_slice()).unwrap_or(&[]),
            current_match: self.find.as_ref().and_then(|f| f.current),
            link: self.link_hover.as_ref().map(|l| (l.0, l.1, l.2, l.3)),
            fonts: &fonts,
        });
        drop(fonts);
        let m = self.mux.metrics;
        if let Some(l) = f.layers.first_mut() {
            finish_layer(&mut self.fonts, l, m.cell_w, m.cell_h, self.cfg.ligatures);
        }
        if let Some(fd) = &self.find {
            let area = self.mux.active_pane_id().and_then(|id| self.mux.layout.panes.iter().find(|(p, _)| *p == id).map(|(_, r)| *r));
            if let Some(area) = area {
                f.layers.push(crate::ui::draw_find(&self.pal, area, m.cell_w, m.cell_h, self.geom.scale, &fd.query, fd.current, fd.matches.len()));
            }
        }
        if let Some(l) = self.ui.draw(&self.pal, &self.cfg) {
            f.layers.push(l);
        }
        f
    }

    // ---- terminal I/O ----------------------------------------------------------

    pub fn write_active(&mut self, bytes: &[u8]) {
        if self.find.is_some() {
            self.find_input(&String::from_utf8_lossy(bytes));
            return;
        }
        // Tektronix GIN: the key is answered with the crosshair position
        if let Some(id) = self.mux.active_pane_id() {
            let rect = self.mux.layout.panes.iter().find(|(p, _)| *p == id).map(|(_, r)| *r);
            let pad = self.mux.metrics.padding;
            if let (Some(p), Some(rect)) = (self.mux.panes.get_mut(&id), rect) {
                let reply = {
                    let mut t = p.term.lock().unwrap();
                    if t.tek_gin() && !bytes.is_empty() {
                        let (cw, ch) = t.vector.as_ref().map(|c| (c.width, c.height)).unwrap_or((4096.0, 3120.0));
                        let (vr, s) = scene::vector_rect(rect, pad, cw, ch);
                        let (mx, my) = if vr.contains(self.cursor.0, self.cursor.1) { self.cursor } else { (vr.x + vr.w / 2, vr.y + vr.h / 2) };
                        Some(t.gin_report(bytes[0], (mx - vr.x) as f32 / s, (my - vr.y) as f32 / s))
                    } else {
                        None
                    }
                };
                if let Some(r) = reply {
                    p.write(&r);
                    self.out.redraw = true;
                    return;
                }
            }
        }
        if let Some(p) = self.mux.active_pane() {
            {
                let mut t = p.term.lock().unwrap();
                t.display_offset = 0;
                // a finished Tektronix / ReGIS picture is dismissed by typing
                if t.vector.is_some() && !t.tek_active() {
                    t.vector = None;
                    self.out.redraw = true;
                    return;
                }
            }
            p.selection = None;
            p.write(bytes);
        }
        self.out.redraw = true;
    }

    pub fn paste(&mut self, text: &str) {
        if self.find.is_some() {
            let line = text.lines().next().unwrap_or("").to_string();
            self.find_input(&line);
            return;
        }
        if let Some(p) = self.mux.active_pane() {
            p.term.lock().unwrap().display_offset = 0;
            p.paste(text);
        }
    }

    fn copy_selection(&mut self) {
        let Some(id) = self.mux.active_pane_id() else { return };
        let Some(p) = self.mux.panes.get(&id) else { return };
        let Some(sel) = p.selection else { return };
        let (s, e) = sel.ordered();
        let text = p.term.lock().unwrap().text_range(s, e);
        if !text.is_empty() {
            self.out.copy = Some(text);
        }
    }

    fn select_all(&mut self) {
        let Some(p) = self.mux.active_pane() else { return };
        let t = p.term.lock().unwrap();
        let first = t.dropped;
        let last = t.top_visible_abs() + t.display_offset as i64 + t.rows as i64 - 1;
        let cols = t.cols;
        drop(t);
        p.selection = Some(Selection { anchor: (first, 0), head: (last, cols - 1), dragging: false });
    }

    // ---- keys ------------------------------------------------------------------

    /// Handle a key press. Returns true when consumed (overlay or binding);
    /// otherwise the front end encodes it for the terminal.
    pub fn key(&mut self, key: Option<&Key>) -> bool {
        if self.find.is_some() && !self.ui.is_open() {
            if let Some(Key::Named(n)) = key {
                match n {
                    Named::Escape => self.find = None,
                    Named::Enter | Named::Down if !self.mods.shift => self.find_step(1),
                    Named::Enter | Named::Up => self.find_step(-1),
                    Named::Down => self.find_step(1),
                    Named::Backspace => {
                        if let Some(f) = &mut self.find {
                            f.query.pop();
                        }
                        self.find_refresh(true);
                    }
                    _ => {}
                }
                self.out.redraw = true;
                return true;
            }
        }
        if self.ui.is_open() {
            if let Some(k) = key {
                let r = self.ui.key(k, self.mods, &mut self.cfg);
                self.ui_result(r);
            }
            self.out.redraw = true;
            return true;
        }
        if let Some(k) = key {
            match input::lookup_binding(&self.bindings, self.mods, k).map(|b| (b.action, b.text.clone())) {
                // a key switched off goes to the program
                None | Some((Action::None, _)) => {}
                Some((Action::SendText, text)) => {
                    let text = text.unwrap_or_default();
                    if !text.is_empty() {
                        self.write_active(text.as_bytes());
                    }
                    return true;
                }
                Some((a, _)) => {
                    self.action(a);
                    return true;
                }
            }
        }
        false
    }

    /// Text typed while a dialog wants text (shortcut editor).
    pub fn ui_text(&mut self, text: &str) {
        self.ui.text(text);
        self.out.redraw = true;
    }

    pub fn shortcut(&self, a: Action) -> String {
        input::shortcut_label(&self.bindings, a)
    }

    // ---- actions ---------------------------------------------------------------

    pub fn action(&mut self, a: Action) {
        let res = match a {
            Action::NewTab => self.mux.new_tab(),
            Action::ClosePane => {
                if let Some(id) = self.mux.active_pane_id() {
                    self.mux.close_pane(id);
                }
                Ok(())
            }
            Action::CloseTab => {
                self.mux.close_tab();
                Ok(())
            }
            Action::NextTab => Ok(self.mux.cycle_tab(1)),
            Action::PrevTab => Ok(self.mux.cycle_tab(-1)),
            Action::Tab(n) => {
                let i = if n == 9 { self.mux.tabs.len().saturating_sub(1) } else { n as usize - 1 };
                Ok(self.mux.select_tab(i))
            }
            Action::SplitHorizontal => self.mux.split(SplitDir::Horizontal),
            Action::SplitVertical => self.mux.split(SplitDir::Vertical),
            Action::NextPane => Ok(self.mux.cycle_pane(1)),
            Action::PrevPane => Ok(self.mux.cycle_pane(-1)),
            Action::FocusLeft => Ok(self.mux.focus_dir(-1, 0)),
            Action::FocusRight => Ok(self.mux.focus_dir(1, 0)),
            Action::FocusUp => Ok(self.mux.focus_dir(0, -1)),
            Action::FocusDown => Ok(self.mux.focus_dir(0, 1)),
            Action::Copy => Ok(self.copy_selection()),
            Action::Paste => {
                self.out.paste = true;
                Ok(())
            }
            Action::SelectAll => Ok(self.select_all()),
            Action::Find => {
                if self.find.is_none() {
                    let pane = self.mux.active_pane_id().unwrap_or(0);
                    self.find = Some(Find { query: String::new(), matches: Vec::new(), current: None, pane });
                }
                Ok(())
            }
            Action::FontBigger => Ok(self.set_font_size(self.font_size + 1.0)),
            Action::FontSmaller => Ok(self.set_font_size(self.font_size - 1.0)),
            Action::FontReset => Ok(self.set_font_size(self.cfg.font_size)),
            Action::ScrollPageUp | Action::ScrollPageDown => {
                if let Some(p) = self.mux.active_pane() {
                    let mut t = p.term.lock().unwrap();
                    let page = t.rows as isize - 1;
                    t.scroll_view(if a == Action::ScrollPageUp { page } else { -page });
                }
                Ok(())
            }
            Action::ClearScrollback => {
                if let Some(p) = self.mux.active_pane() {
                    p.term.lock().unwrap().clear_scrollback();
                }
                Ok(())
            }
            Action::ToggleFullscreen => {
                self.out.toggle_fullscreen = true;
                Ok(())
            }
            Action::Minimize => {
                self.out.minimize = true;
                Ok(())
            }
            Action::EditConfig => {
                self.cmd(Cmd::EditConfig);
                Ok(())
            }
            Action::ReloadConfig => {
                self.cmd(Cmd::ReloadConfig);
                Ok(())
            }
            Action::Quit => {
                self.out.quit = true;
                Ok(())
            }
            Action::Preferences => {
                let fams = self.fonts.installed_families();
                let cur = self.fonts.family.clone();
                self.ui.open_prefs(fams, &cur);
                Ok(())
            }
            Action::Manual => Ok(self.ui.open_manual()),
            Action::About => {
                let info = self.about_info();
                self.ui.open_about(info);
                Ok(())
            }
            Action::Menu => {
                let at = self.mux.layout.menu_button.map(|b| (b.x + b.w, b.y + b.h)).unwrap_or((self.geom.width, 0));
                let items = self.main_menu();
                self.ui.open_menu(at.0, at.1, items);
                Ok(())
            }
            Action::DetachPane => {
                if let Some(id) = self.mux.active_pane_id() {
                    self.mux.detach_pane(id);
                }
                Ok(())
            }
            Action::MergeTab => {
                let i = self.mux.active_tab;
                if self.mux.tabs.len() > 1 {
                    let dst = if i > 0 { i - 1 } else { 1 };
                    self.merge_tabs(i, dst);
                }
                Ok(())
            }
            Action::None | Action::SendText => Ok(()),
        };
        if let Err(e) = res {
            log::error!("{:?}: {}", a, e);
        }
        if self.mux.is_empty() {
            self.out.quit = true;
        }
        self.out.redraw = true;
    }

    fn merge_tabs(&mut self, src: usize, dst: usize) {
        let Some(target) = self.mux.tabs.get(dst).map(|t| t.active) else { return };
        self.mux.merge_tab(src, target, Side::Right);
    }

    pub fn cmd(&mut self, c: Cmd) {
        match c {
            Cmd::Act(a) => self.action(a),
            Cmd::CloseTab(i) => {
                if let Some(t) = self.mux.tabs.get(i) {
                    for id in t.panes() {
                        self.mux.close_pane(id);
                    }
                }
                if self.mux.is_empty() {
                    self.out.quit = true;
                }
            }
            Cmd::MergeTabs(a, b) => self.merge_tabs(a, b),
            Cmd::MoveTab(a, b) => self.mux.move_tab(a, b),
            Cmd::OpenLink(url) => open_link(&url),
            Cmd::CopyLink(url) => self.out.copy = Some(url),
            Cmd::EditConfig => {
                if !self.cfg.path.exists() {
                    if let Err(e) = self.cfg.save() {
                        self.ui.set_status(crate::i18n::tf("Could not create: {}", &[&e]), false);
                        return;
                    }
                }
                let editor = std::env::var("VISUAL").or_else(|_| std::env::var("EDITOR")).unwrap_or_else(|_| if cfg!(target_os = "macos") { "vi".into() } else { "nano".into() });
                let path = self.cfg.path.display().to_string();
                let r = self.mux.new_tab_with("/bin/sh", &["-c".into(), format!("{} \"$0\" || vi \"$0\"", editor), path]);
                if let Err(e) = r {
                    log::error!("editor: {}", e);
                }
                self.ui.close();
            }
            Cmd::ReloadConfig => {
                let cfg = Config::load(Some(self.cfg.path.clone()));
                self.apply_config(cfg);
            }
            Cmd::SaveConfig => {
                let mut c = self.cfg.clone();
                c.font_size = self.cfg.font_size;
                match c.save() {
                    Ok(()) => self.ui.set_status(crate::i18n::tf("Saved: {}", &[&self.cfg.path.display()]), true),
                    Err(e) => self.ui.set_status(crate::i18n::tf("Could not save: {}", &[&e]), false),
                }
            }
            Cmd::ResetConfig => {
                let path = self.cfg.path.clone();
                let keys = self.cfg.keys.clone();
                let cfg = Config { path, keys, ..Config::default() };
                self.apply_config(cfg);
                self.ui.set_status(t("Defaults restored (save to keep them)").into(), false);
            }
        }
        self.out.redraw = true;
    }

    /// Replace the whole configuration and apply what can change live.
    pub fn apply_config(&mut self, cfg: Config) {
        let fonts = cfg.font_family != self.cfg.font_family || cfg.line_height != self.cfg.line_height || cfg.font_size != self.cfg.font_size || cfg.ligatures != self.cfg.ligatures || cfg.language != self.cfg.language;
        if cfg.language != self.cfg.language {
            crate::i18n::set(crate::i18n::Lang::parse(&cfg.language));
            self.out.menus_changed = true;
        }
        if cfg.keys != self.cfg.keys {
            self.out.menus_changed = true;
        }
        self.cfg = cfg;
        self.bindings = input::bindings(&self.cfg.keys);
        self.apply(Apply::Colors);
        if fonts {
            self.apply(Apply::Fonts);
        }
        self.apply(Apply::Layout);
    }

    fn apply(&mut self, a: Apply) {
        match a {
            Apply::Colors => {
                self.pal = Palette::from_config(&self.cfg);
                self.mux.set_spawn_colors(self.pal.fg, self.pal.bg, self.cfg.scrollback_lines);
            }
            Apply::Fonts => {
                match Fonts::new(&self.cfg.font_family, self.cfg.font_size * self.geom.scale, self.cfg.line_height) {
                    Ok(f) => self.fonts = f,
                    Err(e) => log::error!("fonts: {}", e),
                }
                self.font_size = self.cfg.font_size;
                self.out.fonts_changed = true;
                self.relayout();
            }
            Apply::Layout => self.relayout(),
            Apply::Other => self.mux.set_spawn_colors(self.pal.fg, self.pal.bg, self.cfg.scrollback_lines),
            Apply::Restart => {}
            Apply::Language => {
                self.out.menus_changed = true;
                // CJK fallback order follows the language
                self.apply(Apply::Fonts);
            }
            Apply::Keys => {
                self.bindings = input::bindings(&self.cfg.keys);
                self.out.menus_changed = true;
            }
        }
        self.out.redraw = true;
    }

    fn ui_result(&mut self, r: UiResult) {
        match r {
            UiResult::Cmd(c) => self.cmd(c),
            UiResult::Changed(a) => {
                self.apply(a);
                if a == Apply::Restart {
                    self.ui.set_status(t("Takes effect after saving and restarting Lumora").into(), false);
                }
            }
            UiResult::Handled | UiResult::Ignored => {}
        }
        // the macOS menu bar drops its key equivalents while a new shortcut is being typed
        let capturing = self.ui.capturing_keys();
        if capturing != self.capturing_keys {
            self.capturing_keys = capturing;
            self.out.menus_changed = true;
        }
        self.out.redraw = true;
    }

    pub fn set_font_size(&mut self, size: f32) {
        self.font_size = size.clamp(5.0, 72.0);
        self.fonts.set_size(self.font_size * self.geom.scale);
        self.out.fonts_changed = true;
        self.relayout();
    }

    /// Text typed while the find bar is open.
    fn find_input(&mut self, text: &str) {
        let Some(f) = &mut self.find else { return };
        for c in text.chars() {
            match c {
                '\x7f' | '\x08' => {
                    f.query.pop();
                }
                '\r' | '\n' => {}
                '\x1b' => {
                    self.find = None;
                    self.out.redraw = true;
                    return;
                }
                c if !c.is_control() && f.query.chars().count() < 200 => f.query.push(c),
                _ => {}
            }
        }
        self.find_refresh(true);
    }

    /// Search again (the text or the pane changed). `jump` selects the hit
    /// nearest the bottom of the view and scrolls to it.
    fn find_refresh(&mut self, jump: bool) {
        let Some(id) = self.mux.active_pane_id() else { return };
        let Some(f) = &mut self.find else { return };
        f.pane = id;
        let Some(p) = self.mux.panes.get(&id) else { return };
        let mut t = p.term.lock().unwrap();
        f.matches = t.find(&f.query, 5000);
        if f.matches.is_empty() {
            f.current = None;
        } else if jump || f.current.map(|c| c >= f.matches.len()).unwrap_or(true) {
            let bottom = t.top_visible_abs() + t.rows as i64;
            let k = f.matches.iter().rposition(|m| m.abs < bottom).unwrap_or(f.matches.len() - 1);
            f.current = Some(k);
            if jump {
                t.reveal(f.matches[k].abs);
            }
        }
        self.out.redraw = true;
    }

    fn find_step(&mut self, d: isize) {
        self.find_refresh(false);
        let Some(f) = &mut self.find else { return };
        let n = f.matches.len();
        if n == 0 {
            return;
        }
        let k = (f.current.map(|c| c as isize).unwrap_or(0) + d).rem_euclid(n as isize) as usize;
        f.current = Some(k);
        let abs = f.matches[k].abs;
        if let Some(p) = self.mux.panes.get(&f.pane) {
            p.term.lock().unwrap().reveal(abs);
        }
    }

    /// Link under a screen position (for the link modifier and the pane menu).
    fn link_at(&self, x: i32, y: i32) -> Option<(PaneId, i64, usize, usize, String)> {
        let (id, col, row) = self.mux.hit(x, y)?;
        let t = self.mux.panes.get(&id)?.term.lock().unwrap();
        let abs = t.top_visible_abs() + row as i64;
        let (url, a, b) = t.link_at(abs, col)?;
        Some((id, abs, a, b, url))
    }

    fn about_info(&self) -> Vec<(String, String)> {
        let os = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
        vec![
            (t("Renderer").into(), self.renderer_info.clone()),
            (t("Font").into(), format!("{} {}pt", self.fonts.family, self.font_size)),
            (t("System").into(), os),
            (t("Config file").into(), self.cfg.path.display().to_string()),
            (t("License").into(), "MIT".into()),
            (t("Libraries").into(), "winit · wgpu · softbuffer · ab_glyph · fontdb".into()),
            ("".into(), "image · arboard · serde · toml · muda".into()),
        ]
    }

    // ---- menus -------------------------------------------------------------------

    fn item(&self, label: &'static str, a: Action) -> MenuItem {
        MenuItem::new(t(label), self.shortcut(a), Cmd::Act(a))
    }

    pub fn main_menu(&self) -> Vec<MenuItem> {
        let multi_pane = self.mux.tabs.get(self.mux.active_tab).map(|t| t.panes().len() > 1).unwrap_or(false);
        let multi_tab = self.mux.tabs.len() > 1;
        let mut v = vec![
            self.item("New Tab", Action::NewTab),
            self.item("Split Left/Right", Action::SplitHorizontal),
            self.item("Split Top/Bottom", Action::SplitVertical),
        ];
        v.push(if multi_tab { self.item("Merge Tab with Neighbour", Action::MergeTab) } else { MenuItem::disabled(t("Merge Tab with Neighbour")) });
        v.push(if multi_pane { self.item("Move Pane to New Tab", Action::DetachPane) } else { MenuItem::disabled(t("Move Pane to New Tab")) });
        v.extend([
            MenuItem::sep(),
            self.item("Bigger Text", Action::FontBigger),
            self.item("Smaller Text", Action::FontSmaller),
            self.item("Actual Text Size", Action::FontReset),
            self.item("Full Screen", Action::ToggleFullscreen),
            MenuItem::sep(),
            self.item("Preferences…", Action::Preferences),
            self.item("Edit Configuration File", Action::EditConfig),
            self.item("Reload Configuration File", Action::ReloadConfig),
            MenuItem::sep(),
            self.item("Manual", Action::Manual),
            self.item("About Lumora", Action::About),
            MenuItem::sep(),
            self.item("Quit", Action::Quit),
        ]);
        v
    }

    fn pane_menu(&self) -> Vec<MenuItem> {
        let mut v = Vec::new();
        if let Some((.., url)) = self.link_at(self.cursor.0, self.cursor.1) {
            v.push(MenuItem::new(t("Open Link"), String::new(), Cmd::OpenLink(url.clone())));
            v.push(MenuItem::new(t("Copy Link"), String::new(), Cmd::CopyLink(url)));
            v.push(MenuItem::sep());
        }
        v.extend(self.pane_menu_base());
        v
    }

    fn edit_menu(&self) -> Vec<MenuItem> {
        let has_sel = self.mux.active_pane_id().and_then(|id| self.mux.panes.get(&id)).and_then(|p| p.selection).is_some();
        vec![
            if has_sel { self.item("Copy", Action::Copy) } else { MenuItem::disabled(t("Copy")) },
            self.item("Paste", Action::Paste),
            self.item("Select All", Action::SelectAll),
            self.item("Find…", Action::Find),
            MenuItem::sep(),
            self.item("Clear Scrollback", Action::ClearScrollback),
        ]
    }

    fn pane_menu_base(&self) -> Vec<MenuItem> {
        let multi_pane = self.mux.tabs.get(self.mux.active_tab).map(|t| t.panes().len() > 1).unwrap_or(false);
        let mut v = self.edit_menu();
        v.extend([
            MenuItem::sep(),
            self.item("Split Left/Right", Action::SplitHorizontal),
            self.item("Split Top/Bottom", Action::SplitVertical),
        ]);
        if multi_pane {
            v.push(self.item("Move Pane to New Tab", Action::DetachPane));
        }
        v.extend([
            self.item("Close Pane", Action::ClosePane),
            MenuItem::sep(),
            self.item("Preferences…", Action::Preferences),
            self.item("Manual", Action::Manual),
        ]);
        v
    }

    fn tab_menu(&self, i: usize) -> Vec<MenuItem> {
        let n = self.mux.tabs.len();
        let mut v = vec![self.item("New Tab", Action::NewTab), MenuItem::new(t("Close Tab"), String::new(), Cmd::CloseTab(i)), MenuItem::sep()];
        v.push(if i > 0 { MenuItem::new(t("Merge with Left Tab"), String::new(), Cmd::MergeTabs(i, i - 1)) } else { MenuItem::disabled(t("Merge with Left Tab")) });
        v.push(if i + 1 < n { MenuItem::new(t("Merge with Right Tab"), String::new(), Cmd::MergeTabs(i, i + 1)) } else { MenuItem::disabled(t("Merge with Right Tab")) });
        v.push(MenuItem::sep());
        v.push(if i > 0 { MenuItem::new(t("Move Left"), String::new(), Cmd::MoveTab(i, i - 1)) } else { MenuItem::disabled(t("Move Left")) });
        v.push(if i + 1 < n { MenuItem::new(t("Move Right"), String::new(), Cmd::MoveTab(i, i + 1)) } else { MenuItem::disabled(t("Move Right")) });
        v
    }

    // ---- mouse ---------------------------------------------------------------------

    fn grab(&self) -> i32 {
        (4.0 * self.geom.scale) as i32
    }

    fn divider_at(&self, x: i32, y: i32) -> Option<Divider> {
        let g = self.grab();
        self.mux.layout.dividers.iter().find(|d| Rect { x: d.rect.x - g, y: d.rect.y - g, w: d.rect.w + 2 * g, h: d.rect.h + 2 * g }.contains(x, y)).cloned()
    }

    fn in_bar(&self, x: i32, y: i32) -> bool {
        self.mux.layout.tab_bar.map(|b| b.contains(x, y)).unwrap_or(false)
    }

    fn drop_target(&self, x: i32, y: i32) -> Option<Drop> {
        let bar = self.mux.layout.tab_bar;
        if bar.map(|b| y < b.y + b.h).unwrap_or(false) {
            if let Drag::Pane { .. } = self.drag {
                return Some(Drop::NewTab);
            }
            if let Drag::Tab { .. } = self.drag {
                let tabs = &self.mux.layout.tabs;
                let slot = tabs.iter().position(|(r, _)| x < r.x + r.w / 2).unwrap_or(tabs.len());
                return Some(Drop::TabSlot(slot));
            }
            return None;
        }
        let (id, r) = *self.mux.layout.panes.iter().find(|(_, r)| r.contains(x, y))?;
        match self.drag {
            Drag::Tab { idx, .. } if idx == self.mux.active_tab => None,
            Drag::Pane { id: src, .. } if src == id => None,
            _ => {
                let side = Side::nearest(r, x, y);
                Some(Drop::Pane(id, side, side.half(r)))
            }
        }
    }

    pub fn mouse_down(&mut self, button: Button, x: i32, y: i32) {
        self.cursor = (x, y);
        self.out.redraw = true;
        if self.ui.is_open() {
            let r = self.ui.mouse_down(x, y, button == Button::Right, &mut self.cfg);
            self.ui_result(r);
            return;
        }
        let layout = &self.mux.layout;
        // window buttons (Lumora decorations)
        if let Some((_, kind)) = layout.window_buttons.iter().find(|(r, _)| r.contains(x, y)) {
            if button == Button::Left {
                match kind {
                    WinButton::Minimize => self.out.minimize = true,
                    WinButton::Maximize => self.out.maximize = true,
                    WinButton::Close => self.out.quit = true,
                }
            }
            return;
        }
        if layout.new_tab_button.map(|b| b.contains(x, y)).unwrap_or(false) {
            if button == Button::Left {
                self.action(Action::NewTab);
            }
            return;
        }
        if let Some(b) = layout.menu_button.filter(|b| b.contains(x, y)) {
            let items = self.main_menu();
            self.ui.open_menu(b.x + b.w, b.y + b.h, items);
            return;
        }
        if let Some(b) = layout.edit_button.filter(|b| b.contains(x, y)) {
            self.ui.open_menu(b.x, b.y + b.h, self.edit_menu());
            return;
        }
        if let Some(&(r, i)) = layout.tabs.iter().find(|(r, _)| r.contains(x, y)) {
            match button {
                Button::Left if tab_close_rect(r).contains(x, y) => self.cmd(Cmd::CloseTab(i)),
                Button::Left => self.drag = Drag::Tab { idx: i, start: (x, y), moved: false, was_active: self.mux.active_tab },
                Button::Middle => self.cmd(Cmd::CloseTab(i)),
                Button::Right => {
                    let items = self.tab_menu(i);
                    self.ui.open_menu(x, y, items);
                }
            }
            return;
        }
        if self.in_bar(x, y) {
            if button == Button::Left {
                let now = Instant::now();
                let double = self.last_click.as_ref().map(|c| now.duration_since(c.at).as_millis() < 400 && (c.x - x).abs() < 6 && (c.y - y).abs() < 6).unwrap_or(false);
                self.last_click = Some(Click { at: now, x, y, count: 1 });
                if double {
                    self.out.maximize = true;
                } else {
                    self.out.drag_window = true;
                }
            } else if button == Button::Right {
                let items = self.main_menu();
                self.ui.open_menu(x, y, items);
            }
            return;
        }
        if button == Button::Left {
            if let Some(d) = self.divider_at(x, y) {
                self.drag = Drag::Divider(d);
                return;
            }
        }
        if button == Button::Left && link_mod(&self.mods) {
            if let Some((.., url)) = self.link_at(x, y) {
                open_link(&url);
                return;
            }
        }
        let Some((id, col, row)) = self.mux.hit(x, y) else { return };
        self.mux.focus(id);
        let mods = self.mods;
        // Ctrl+Shift drag (or Alt+Super drag) moves a pane
        if button == Button::Left && ((mods.ctrl && mods.shift) || (mods.sup && mods.alt)) {
            self.drag = Drag::Pane { id, start: (x, y), moved: false };
            return;
        }
        let (mouse_mode, sgr, top_abs) = {
            let t = self.mux.panes[&id].term.lock().unwrap();
            (t.modes.mouse, t.modes.mouse_sgr, t.top_visible_abs())
        };
        let bcode = match button {
            Button::Left => 0,
            Button::Middle => 1,
            Button::Right => 2,
        };
        if mouse_mode != 0 && !mods.shift {
            let bytes = input::encode_mouse(bcode, col, row, true, mods, sgr);
            self.mux.panes.get_mut(&id).unwrap().write(&bytes);
            self.drag = Drag::Report(id, bcode);
            return;
        }
        match button {
            Button::Left => {
                let now = Instant::now();
                let count = match &self.last_click {
                    Some(c) if now.duration_since(c.at).as_millis() < 400 && (c.x - x).abs() < 6 && (c.y - y).abs() < 6 => c.count % 3 + 1,
                    _ => 1,
                };
                self.last_click = Some(Click { at: now, x, y, count });
                let abs = top_abs + row as i64;
                let p = self.mux.panes.get_mut(&id).unwrap();
                let t = p.term.lock().unwrap();
                let (a, b) = match count {
                    2 => match t.word_at(abs, col) {
                        Some((s, e)) => ((abs, s), (abs, e)),
                        None => ((abs, col), (abs, col)),
                    },
                    3 => ((abs, 0), (abs, t.cols - 1)),
                    _ => ((abs, col), (abs, col)),
                };
                drop(t);
                if mods.shift && count == 1 && p.selection.is_some() {
                    // extend the existing selection
                    p.selection.as_mut().unwrap().head = b;
                    p.selection.as_mut().unwrap().dragging = true;
                } else {
                    p.selection = Some(Selection { anchor: a, head: b, dragging: true });
                }
                self.drag = Drag::Select(id);
            }
            Button::Middle => self.out.paste = true,
            Button::Right => {
                let items = self.pane_menu();
                self.ui.open_menu(x, y, items);
            }
        }
    }

    pub fn mouse_up(&mut self, button: Button, x: i32, y: i32) {
        self.cursor = (x, y);
        if self.ui.is_open() {
            let r = self.ui.mouse_up(x, y);
            self.ui_result(r);
            return;
        }
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        match drag {
            Drag::None => {}
            Drag::Report(id, b) => {
                if let Some((_, col, row)) = self.mux.hit(x, y).filter(|h| h.0 == id) {
                    let sgr = self.mux.panes[&id].term.lock().unwrap().modes.mouse_sgr;
                    let bytes = input::encode_mouse(b, col, row, false, self.mods, sgr);
                    self.mux.panes.get_mut(&id).unwrap().write(&bytes);
                }
            }
            Drag::Select(id) => {
                if button != Button::Left {
                    self.drag = Drag::Select(id);
                    return;
                }
                if let Some(p) = self.mux.panes.get_mut(&id) {
                    if let Some(sel) = &mut p.selection {
                        sel.dragging = false;
                        if sel.anchor == sel.head && self.last_click.as_ref().map(|c| c.count == 1).unwrap_or(true) {
                            p.selection = None;
                        }
                    }
                }
                if self.cfg.copy_on_select {
                    self.copy_selection();
                }
            }
            Drag::Divider(_) => {}
            Drag::Tab { idx, moved, was_active, .. } => {
                if !moved {
                    self.mux.select_tab(idx);
                } else {
                    self.drag = Drag::Tab { idx, start: (0, 0), moved, was_active };
                    let target = self.drop_target(x, y);
                    self.drag = Drag::None;
                    match target {
                        Some(Drop::TabSlot(slot)) => {
                            let to = if slot > idx { slot - 1 } else { slot };
                            self.mux.move_tab(idx, to.min(self.mux.tabs.len() - 1));
                        }
                        Some(Drop::Pane(target, side, _)) => self.mux.merge_tab(idx, target, side),
                        _ => {}
                    }
                }
            }
            Drag::Pane { id, moved, .. } => {
                if moved {
                    self.drag = Drag::Pane { id, start: (0, 0), moved };
                    let target = self.drop_target(x, y);
                    self.drag = Drag::None;
                    match target {
                        Some(Drop::Pane(t, side, _)) => self.mux.move_pane(id, t, side),
                        Some(Drop::NewTab) => self.mux.detach_pane(id),
                        _ => {}
                    }
                }
            }
        }
        self.update_pointer();
        self.out.redraw = true;
    }

    pub fn mouse_move(&mut self, x: i32, y: i32) {
        self.cursor = (x, y);
        if self.ui.is_open() {
            if self.ui.mouse_move(x, y) {
                self.out.redraw = true;
            }
            self.pointer = Pointer::Default;
            return;
        }
        match &mut self.drag {
            Drag::Select(id) => {
                let id = *id;
                if let Some(pos) = self.cell_in_pane(id, x, y) {
                    if let Some(sel) = self.mux.panes.get_mut(&id).and_then(|p| p.selection.as_mut()) {
                        if sel.head != pos {
                            sel.head = pos;
                            self.out.redraw = true;
                        }
                    }
                }
                return;
            }
            Drag::Divider(d) => {
                let d = d.clone();
                self.mux.set_divider(&d, x, y);
                // the tree changed: refresh the divider (its area moved too)
                if let Some(nd) = self.mux.layout.dividers.iter().find(|n| n.path == d.path) {
                    self.drag = Drag::Divider(nd.clone());
                }
                self.out.redraw = true;
                return;
            }
            Drag::Tab { start, moved, .. } | Drag::Pane { start, moved, .. } => {
                if !*moved && ((x - start.0).abs() > 6 || (y - start.1).abs() > 6) {
                    *moved = true;
                }
                // dragging a pane over a tab shows that tab, so it can be dropped there
                if let Drag::Pane { moved: true, .. } = self.drag {
                    if let Some(i) = self.mux.tab_at(x, y) {
                        if i != self.mux.active_tab {
                            self.mux.select_tab(i);
                        }
                    }
                }
                self.pointer = Pointer::Grab;
                self.out.redraw = true;
                return;
            }
            Drag::Report(..) | Drag::None => {}
        }
        // mouse reporting (motion)
        if let Some((id, col, row)) = self.mux.hit(x, y) {
            let (mode, sgr) = {
                let t = self.mux.panes[&id].term.lock().unwrap();
                (t.modes.mouse, t.modes.mouse_sgr)
            };
            let held = match self.drag {
                Drag::Report(rid, b) if rid == id => Some(b),
                _ => None,
            };
            if mode == 1003 || (mode == 1002 && held.is_some()) {
                let b = held.unwrap_or(3) + 32;
                let bytes = input::encode_mouse(b, col, row, true, self.mods, sgr);
                self.mux.panes.get_mut(&id).unwrap().write(&bytes);
            }
        }
        if let Some(p) = self.mux.active_pane() {
            if p.term.lock().unwrap().tek_gin() {
                self.out.redraw = true; // the crosshair follows the pointer
            }
        }
        let lh = if link_mod(&self.mods) && matches!(self.drag, Drag::None) { self.link_at(x, y) } else { None };
        if lh.as_ref().map(|l| (l.0, l.1, l.2)) != self.link_hover.as_ref().map(|l| (l.0, l.1, l.2)) {
            self.link_hover = lh;
            self.out.redraw = true;
        }
        self.update_pointer();
        if self.link_hover.is_some() {
            self.pointer = Pointer::Hand;
        }
        let key = self.hover_key();
        if key != self.hover_key {
            self.hover_key = key;
            self.out.redraw = true;
        }
    }

    pub fn mouse_left(&mut self) {
        self.cursor = (-1, -1);
        self.hover_key = 0;
        self.out.redraw = true;
    }

    /// Identifies what the pointer is over, so hover changes trigger a redraw.
    fn hover_key(&self) -> u64 {
        let (x, y) = self.cursor;
        let l = &self.mux.layout;
        if let Some(i) = l.tabs.iter().position(|(r, _)| r.contains(x, y)) {
            let close = tab_close_rect(l.tabs[i].0).contains(x, y) as u64;
            return 100 + i as u64 * 2 + close;
        }
        if l.new_tab_button.map(|b| b.contains(x, y)).unwrap_or(false) {
            return 2;
        }
        if l.menu_button.map(|b| b.contains(x, y)).unwrap_or(false) {
            return 3;
        }
        if l.edit_button.map(|b| b.contains(x, y)).unwrap_or(false) {
            return 4;
        }
        if let Some(i) = l.window_buttons.iter().position(|(r, _)| r.contains(x, y)) {
            return 10 + i as u64;
        }
        if let Some(d) = self.divider_at(x, y) {
            return 1000 + d.path.len() as u64 * 7 + d.path.iter().map(|&p| p as u64).sum::<u64>();
        }
        1
    }

    fn update_pointer(&mut self) {
        let (x, y) = self.cursor;
        self.pointer = if let Drag::Divider(d) = &self.drag {
            if d.dir == SplitDir::Horizontal { Pointer::ResizeH } else { Pointer::ResizeV }
        } else if let Some(d) = self.divider_at(x, y) {
            if d.dir == SplitDir::Horizontal { Pointer::ResizeH } else { Pointer::ResizeV }
        } else if self.in_bar(x, y) {
            let l = &self.mux.layout;
            let on_button = l.tabs.iter().any(|(r, _)| r.contains(x, y))
                || l.new_tab_button.map(|b| b.contains(x, y)).unwrap_or(false)
                || l.menu_button.map(|b| b.contains(x, y)).unwrap_or(false)
                || l.edit_button.map(|b| b.contains(x, y)).unwrap_or(false)
                || l.window_buttons.iter().any(|(r, _)| r.contains(x, y));
            if on_button { Pointer::Hand } else { Pointer::Default }
        } else if self.mux.hit(x, y).is_some() {
            Pointer::Text
        } else {
            Pointer::Default
        };
    }

    /// Wheel: `lines` > 0 scrolls up (towards history).
    pub fn wheel_lines(&mut self, lines: f64, pixels: bool) {
        let lines = if pixels {
            self.wheel_accum += lines / self.fonts.cell_h.max(1) as f64;
            let whole = self.wheel_accum.trunc();
            self.wheel_accum -= whole;
            whole
        } else {
            lines * 3.0
        };
        let n = lines as isize;
        if n == 0 {
            return;
        }
        if self.ui.is_open() {
            if self.ui.wheel(n) {
                self.out.redraw = true;
            }
            return;
        }
        let (x, y) = self.cursor;
        if self.in_bar(x, y) && !self.mux.tabs.is_empty() {
            self.mux.cycle_tab(if n > 0 { -1 } else { 1 });
            self.out.redraw = true;
            return;
        }
        let Some((id, col, row)) = self.mux.hit(x, y) else { return };
        let mods = self.mods;
        let p = self.mux.panes.get_mut(&id).unwrap();
        let (alt, mode, sgr, app_cursor) = {
            let t = p.term.lock().unwrap();
            (t.alt, t.modes.mouse, t.modes.mouse_sgr, t.modes.app_cursor)
        };
        if mode != 0 && !mods.shift {
            let b = if n > 0 { 64 } else { 65 };
            for _ in 0..n.unsigned_abs().min(10) {
                let bytes = input::encode_mouse(b, col, row, true, mods, sgr);
                p.write(&bytes);
            }
        } else if alt {
            let k = if n > 0 { Named::Up } else { Named::Down };
            for _ in 0..n.unsigned_abs().min(10) {
                let bytes = input::encode_named(k, Mods::default(), app_cursor);
                p.write(&bytes);
            }
        } else {
            p.term.lock().unwrap().scroll_view(n);
        }
        self.out.redraw = true;
    }

    /// Absolute cell position for a pixel inside a given pane (clamped).
    fn cell_in_pane(&self, id: PaneId, x: i32, y: i32) -> Option<(i64, usize)> {
        let p = self.mux.panes.get(&id)?;
        let m = self.mux.metrics;
        let t = p.term.lock().unwrap();
        let col = ((x - p.rect.x - m.padding) / m.cell_w.max(1)).clamp(0, t.cols as i32 - 1) as usize;
        let row = ((y - p.rect.y - m.padding) as f32 / m.cell_h.max(1) as f32).floor() as i64;
        let row = row.clamp(0, t.rows as i64 - 1);
        Some((t.top_visible_abs() + row, col))
    }

    /// Process output of the panes: reap exited ones, clipboard, bell.
    /// Returns true when the bell rang.
    pub fn after_output(&mut self) -> bool {
        self.mux.reap();
        if self.mux.is_empty() {
            self.out.quit = true;
            return false;
        }
        let mut bell = false;
        for p in self.mux.panes.values() {
            let mut t = p.term.lock().unwrap();
            if let Some(c) = t.clipboard_set.take() {
                self.out.copy = Some(c);
            }
            if std::mem::take(&mut t.bell) {
                bell = true;
            }
            if let Some((title, body)) = t.notify.take() {
                let now = Instant::now();
                if self.last_notify.map(|l| now.duration_since(l).as_millis() > 1000).unwrap_or(true) {
                    self.last_notify = Some(now);
                    notify(&title, &body);
                }
            }
        }
        if self.find.as_ref().map(|f| !f.query.is_empty()).unwrap_or(false) {
            self.find_refresh(false);
        }
        self.out.redraw = true;
        bell
    }

    /// Advance image animations; returns when to call again.
    pub fn tick(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let mut next: Option<Instant> = None;
        for p in self.mux.panes.values() {
            let (changed, n) = p.term.lock().unwrap().tick(now);
            if changed {
                self.out.redraw = true;
            }
            if let Some(n) = n {
                next = Some(next.map(|m| m.min(n)).unwrap_or(n));
            }
        }
        next
    }

    pub fn title(&self) -> String {
        self.mux.active_pane_id().and_then(|id| self.mux.panes.get(&id)).map(|p| p.title()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::file_url_path;
    use std::path::PathBuf;

    #[test]
    fn file_links() {
        assert_eq!(file_url_path("file:///tmp/a%20b.txt"), Some(PathBuf::from("/tmp/a b.txt")));
        assert_eq!(file_url_path("file://localhost/etc/hosts#x"), Some(PathBuf::from("/etc/hosts")));
        assert_eq!(file_url_path("file://other-host/etc/hosts"), None);
        assert_eq!(file_url_path("file://"), None);
        assert_eq!(file_url_path("file:///bad%zz"), None);
        assert_eq!(file_url_path("file:///end%2"), Some(PathBuf::from("/end%2")));
    }
}
