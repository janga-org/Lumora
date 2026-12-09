//! Windowed front end (winit): window, keyboard / IME / mouse handling.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WKey, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{Fullscreen, Window, WindowId};

use crate::config::Config;
use crate::font::Fonts;
use crate::input::{self, Action, Binding, Key, Mods, Named};
use crate::mux::{Metrics, Mux, PaneId, Selection, SpawnConfig, SplitDir};
use crate::render::{self, Renderer};
use crate::scene::{self, Palette, SceneInput};

pub enum UserEvent {
    Wake,
}

pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
}

pub fn run(cfg: Config, launch: Launch) -> Result<(), String> {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build().map_err(|e| e.to_string())?;
    let proxy = event_loop.create_proxy();
    let mut app = App {
        bindings: input::bindings(&cfg.keys),
        pal: Palette::from_config(&cfg),
        cfg,
        launch,
        proxy,
        pending: Arc::new(AtomicBool::new(false)),
        st: None,
        error: None,
    };
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    match app.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

struct App {
    cfg: Config,
    launch: Launch,
    bindings: Vec<Binding>,
    pal: Palette,
    proxy: EventLoopProxy<UserEvent>,
    pending: Arc<AtomicBool>,
    st: Option<WinState>,
    error: Option<String>,
}

struct Click {
    at: Instant,
    x: i32,
    y: i32,
    count: u8,
}

struct WinState {
    window: Arc<Window>,
    renderer: Box<dyn Renderer>,
    fonts: Fonts,
    mux: Mux,
    mods: ModifiersState,
    cursor: (i32, i32),
    preedit: String,
    clipboard: Option<arboard::Clipboard>,
    focused: bool,
    scale: f64,
    font_size: f32,
    last_click: Option<Click>,
    /// Pane receiving a selection drag.
    selecting: Option<PaneId>,
    /// Pane receiving mouse reports while a button is held.
    reporting: Option<(PaneId, u8)>,
    wheel_accum: f64,
    last_title: String,
}

impl WinState {
    fn metrics(&self, cfg: &Config) -> Metrics {
        let s = self.window.inner_size();
        let cell_h = self.fonts.cell_h as i32;
        let sc = |v: f64| (v * self.scale).round() as i32;
        // macOS: the content extends under a transparent title bar, so the
        // tab bar is always shown and starts right of the window buttons.
        let integrated = cfg!(target_os = "macos") && self.window.fullscreen().is_none();
        Metrics {
            width: s.width as i32,
            height: s.height as i32,
            cell_w: self.fonts.cell_w as i32,
            cell_h,
            padding: sc(cfg.padding as f64),
            tab_bar_h: (cell_h + sc(12.0)).max(sc(30.0)),
            gap: sc(1.0).max(1),
            bar_left: if integrated { sc(78.0) } else { 0 },
            always_bar: integrated,
        }
    }

    fn mods(&self) -> Mods {
        Mods { shift: self.mods.shift_key(), ctrl: self.mods.control_key(), alt: self.mods.alt_key(), sup: self.mods.super_key() }
    }

    fn write_active(&mut self, bytes: &[u8]) {
        if let Some(p) = self.mux.active_pane() {
            {
                let mut t = p.term.lock().unwrap();
                t.display_offset = 0;
                // a finished Tektronix / ReGIS picture is dismissed by typing
                if t.vector.is_some() && !t.tek_active() {
                    t.vector = None;
                    return self.window.request_redraw();
                }
            }
            p.selection = None;
            p.write(bytes);
        }
        self.window.request_redraw();
    }

    fn set_font_size(&mut self, cfg: &Config, size: f32) {
        self.font_size = size.clamp(5.0, 72.0);
        self.fonts.set_size(self.font_size * self.scale as f32);
        let m = self.metrics(cfg);
        self.mux.set_metrics(m);
    }

    fn copy_selection(&mut self) {
        let Some(id) = self.mux.active_pane_id() else { return };
        let Some(p) = self.mux.panes.get(&id) else { return };
        let Some(sel) = p.selection else { return };
        let (s, e) = sel.ordered();
        let text = p.term.lock().unwrap().text_range(s, e);
        if let Some(cb) = &mut self.clipboard {
            let _ = cb.set_text(text);
        }
    }

    fn paste(&mut self) {
        let text = self.clipboard.as_mut().and_then(|cb| cb.get_text().ok());
        if let (Some(text), Some(p)) = (text, self.mux.active_pane()) {
            p.term.lock().unwrap().display_offset = 0;
            p.paste(&text);
        }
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
}

/// US-layout character for a physical key, so shortcuts work with any input source.
fn physical_char(k: &PhysicalKey) -> Option<char> {
    let PhysicalKey::Code(c) = k else { return None };
    use KeyCode::*;
    Some(match c {
        KeyA => 'a', KeyB => 'b', KeyC => 'c', KeyD => 'd', KeyE => 'e', KeyF => 'f', KeyG => 'g',
        KeyH => 'h', KeyI => 'i', KeyJ => 'j', KeyK => 'k', KeyL => 'l', KeyM => 'm', KeyN => 'n',
        KeyO => 'o', KeyP => 'p', KeyQ => 'q', KeyR => 'r', KeyS => 's', KeyT => 't', KeyU => 'u',
        KeyV => 'v', KeyW => 'w', KeyX => 'x', KeyY => 'y', KeyZ => 'z',
        Digit0 => '0', Digit1 => '1', Digit2 => '2', Digit3 => '3', Digit4 => '4',
        Digit5 => '5', Digit6 => '6', Digit7 => '7', Digit8 => '8', Digit9 => '9',
        Minus => '-', Equal => '=', BracketLeft => '[', BracketRight => ']', Backslash => '\\',
        Semicolon => ';', Quote => '\'', Comma => ',', Period => '.', Slash => '/', Backquote => '`',
        _ => return None,
    })
}

fn map_named(n: &NamedKey) -> Option<Named> {
    Some(match n {
        NamedKey::Enter => Named::Enter,
        NamedKey::Tab => Named::Tab,
        NamedKey::Backspace => Named::Backspace,
        NamedKey::Escape => Named::Escape,
        NamedKey::ArrowUp => Named::Up,
        NamedKey::ArrowDown => Named::Down,
        NamedKey::ArrowLeft => Named::Left,
        NamedKey::ArrowRight => Named::Right,
        NamedKey::Home => Named::Home,
        NamedKey::End => Named::End,
        NamedKey::PageUp => Named::PageUp,
        NamedKey::PageDown => Named::PageDown,
        NamedKey::Insert => Named::Insert,
        NamedKey::Delete => Named::Delete,
        NamedKey::Space => Named::Space,
        NamedKey::F1 => Named::F(1),
        NamedKey::F2 => Named::F(2),
        NamedKey::F3 => Named::F(3),
        NamedKey::F4 => Named::F(4),
        NamedKey::F5 => Named::F(5),
        NamedKey::F6 => Named::F(6),
        NamedKey::F7 => Named::F(7),
        NamedKey::F8 => Named::F(8),
        NamedKey::F9 => Named::F(9),
        NamedKey::F10 => Named::F(10),
        NamedKey::F11 => Named::F(11),
        NamedKey::F12 => Named::F(12),
        _ => return None,
    })
}

impl App {
    fn wake_fn(&self) -> crate::mux::Wake {
        let proxy = self.proxy.clone();
        let pending = self.pending.clone();
        Arc::new(move || {
            if !pending.swap(true, Ordering::SeqCst) {
                let _ = proxy.send_event(UserEvent::Wake);
            }
        })
    }

    fn create_window(&mut self, el: &ActiveEventLoop) -> Result<WinState, String> {
        let cfg = &self.cfg;
        let probe = Fonts::new(&cfg.font_family, cfg.font_size, cfg.line_height)?;
        let pad = cfg.padding as f64;
        let size = LogicalSize::new(
            probe.cell_w as f64 * cfg.initial_cols as f64 + pad * 2.0,
            probe.cell_h as f64 * cfg.initial_rows as f64 + pad * 2.0 + if cfg!(target_os = "macos") { (probe.cell_h as f64 + 12.0).max(30.0) } else { 0.0 },
        );
        #[allow(unused_mut)]
        let mut attrs = Window::default_attributes().with_title("Lumora").with_inner_size(size).with_min_inner_size(LogicalSize::new(200.0, 120.0));
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::{OptionAsAlt, WindowAttributesExtMacOS};
            let opt = match cfg.macos_option_as_alt.as_str() {
                "both" => OptionAsAlt::Both,
                "right" => OptionAsAlt::OnlyRight,
                "none" => OptionAsAlt::None,
                _ => OptionAsAlt::OnlyLeft,
            };
            attrs = attrs
                .with_option_as_alt(opt)
                .with_titlebar_transparent(true)
                .with_fullsize_content_view(true)
                .with_title_hidden(true);
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            use winit::platform::wayland::WindowAttributesExtWayland;
            attrs = WindowAttributesExtWayland::with_name(attrs, "lumora", "lumora");
        }
        let window = Arc::new(el.create_window(attrs).map_err(|e| e.to_string())?);
        window.set_ime_allowed(true);
        let scale = window.scale_factor();
        let mut fonts = probe;
        fonts.set_size(cfg.font_size * scale as f32);
        let renderer = render::create(window.clone(), &cfg.renderer)?;
        log::info!("renderer: {}", renderer.name());
        let spawn = SpawnConfig {
            program: self.launch.program.clone(),
            args: self.launch.args.clone(),
            scrollback: cfg.scrollback_lines,
            fg: self.pal.fg,
            bg: self.pal.bg,
        };
        let mux = Mux::new(spawn, self.wake_fn(), Metrics::default());
        let mut st = WinState {
            window: window.clone(),
            renderer,
            fonts,
            mux,
            mods: ModifiersState::empty(),
            cursor: (0, 0),
            preedit: String::new(),
            clipboard: arboard::Clipboard::new().ok(),
            focused: true,
            scale,
            font_size: cfg.font_size,
            last_click: None,
            selecting: None,
            reporting: None,
            wheel_accum: 0.0,
            last_title: String::new(),
        };
        st.mux.metrics = st.metrics(cfg);
        st.mux.new_tab().map_err(|e| format!("cannot start {}: {}", self.launch.program, e))?;
        Ok(st)
    }

    fn action(&mut self, el: &ActiveEventLoop, a: Action) {
        let cfg = self.cfg.clone();
        let Some(st) = self.st.as_mut() else { return };
        let res = match a {
            Action::NewTab => st.mux.new_tab(),
            Action::ClosePane => {
                if let Some(id) = st.mux.active_pane_id() {
                    st.mux.close_pane(id);
                }
                Ok(())
            }
            Action::CloseTab => {
                st.mux.close_tab();
                Ok(())
            }
            Action::NextTab => Ok(st.mux.cycle_tab(1)),
            Action::PrevTab => Ok(st.mux.cycle_tab(-1)),
            Action::Tab(n) => {
                let i = if n == 9 { st.mux.tabs.len().saturating_sub(1) } else { n as usize - 1 };
                Ok(st.mux.select_tab(i))
            }
            Action::SplitHorizontal => st.mux.split(SplitDir::Horizontal),
            Action::SplitVertical => st.mux.split(SplitDir::Vertical),
            Action::NextPane => Ok(st.mux.cycle_pane(1)),
            Action::PrevPane => Ok(st.mux.cycle_pane(-1)),
            Action::FocusLeft => Ok(st.mux.focus_dir(-1, 0)),
            Action::FocusRight => Ok(st.mux.focus_dir(1, 0)),
            Action::FocusUp => Ok(st.mux.focus_dir(0, -1)),
            Action::FocusDown => Ok(st.mux.focus_dir(0, 1)),
            Action::Copy => Ok(st.copy_selection()),
            Action::Paste => Ok(st.paste()),
            Action::FontBigger => Ok(st.set_font_size(&cfg, st.font_size + 1.0)),
            Action::FontSmaller => Ok(st.set_font_size(&cfg, st.font_size - 1.0)),
            Action::FontReset => Ok(st.set_font_size(&cfg, cfg.font_size)),
            Action::ScrollPageUp | Action::ScrollPageDown => {
                if let Some(p) = st.mux.active_pane() {
                    let mut t = p.term.lock().unwrap();
                    let page = t.rows as isize - 1;
                    t.scroll_view(if a == Action::ScrollPageUp { page } else { -page });
                }
                Ok(())
            }
            Action::ClearScrollback => {
                if let Some(p) = st.mux.active_pane() {
                    p.term.lock().unwrap().clear_scrollback();
                }
                Ok(())
            }
            Action::ToggleFullscreen => {
                let fs = if st.window.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) };
                st.window.set_fullscreen(fs);
                let m = st.metrics(&cfg);
                st.mux.set_metrics(m);
                Ok(())
            }
            Action::Quit => {
                el.exit();
                Ok(())
            }
            Action::None => Ok(()),
        };
        if let Err(e) = res {
            log::error!("{:?}: {}", a, e);
        }
        if st.mux.is_empty() {
            el.exit();
        }
        st.window.request_redraw();
    }

    fn key(&mut self, el: &ActiveEventLoop, ev: KeyEvent) {
        let Some(st) = self.st.as_mut() else { return };
        let mods = st.mods();
        let key = match &ev.logical_key {
            WKey::Named(n) => map_named(n).map(Key::Named),
            _ => None,
        }
        .or_else(|| match ev.key_without_modifiers() {
            WKey::Character(s) => s.chars().next().filter(|c| c.is_ascii()).map(|c| Key::Char(c.to_ascii_lowercase())),
            _ => None,
        })
        // Non-Latin input sources (e.g. Korean): fall back to the physical key.
        .or_else(|| physical_char(&ev.physical_key).map(Key::Char));
        if let Some(k) = &key {
            if let Some(a) = input::lookup(&self.bindings, mods, k) {
                self.action(el, a);
                return;
            }
        }
        if !st.preedit.is_empty() {
            return; // the IME owns this key
        }
        let app_cursor = st.mux.active_pane().map(|p| p.term.lock().unwrap().modes.app_cursor).unwrap_or(false);
        let bytes = match key {
            Some(Key::Named(n)) => input::encode_named(n, mods, app_cursor),
            _ => {
                if mods.sup {
                    return;
                }
                let Some(text) = ev.text.as_ref().map(|t| t.to_string()) else { return };
                let base = match ev.key_without_modifiers() {
                    WKey::Character(s) => s.chars().next().filter(|c| c.is_ascii()),
                    _ => None,
                }
                .or_else(|| if mods.ctrl || mods.alt { physical_char(&ev.physical_key) } else { None });
                // macOS Option used for composing (é, ∫...) rather than as Alt
                let composed = mods.alt && !mods.ctrl && base.map(|b| !text.starts_with(b) && !text.starts_with(b.to_ascii_uppercase())).unwrap_or(false);
                let m = if composed { Mods { alt: false, ..mods } } else { mods };
                input::encode_text(&text, base, m)
            }
        };
        if !bytes.is_empty() {
            st.write_active(&bytes);
        }
    }

    fn mouse_button(&mut self, button: MouseButton, state: ElementState) {
        let cfg_copy_on_select = self.cfg.copy_on_select;
        let Some(st) = self.st.as_mut() else { return };
        let (x, y) = st.cursor;
        let mods = st.mods();
        let pressed = state == ElementState::Pressed;
        let bcode = match button {
            MouseButton::Left => 0,
            MouseButton::Middle => 1,
            MouseButton::Right => 2,
            _ => return,
        };

        if pressed {
            if let Some(i) = st.mux.tab_at(x, y) {
                st.mux.select_tab(i);
                st.window.request_redraw();
                return;
            }
            if st.mux.layout.tab_bar.map(|b| b.contains(x, y)).unwrap_or(false) {
                let _ = st.window.drag_window();
                return;
            }
        }
        // finish an ongoing mouse report / selection
        if !pressed {
            if let Some((id, b)) = st.reporting.take() {
                if let Some(p) = st.mux.panes.get_mut(&id) {
                    let t = p.term.lock().unwrap();
                    let (sgr, abs_top) = (t.modes.mouse_sgr, t.top_visible_abs());
                    drop(t);
                    if let Some((_, col, row)) = st.mux.hit(x, y).filter(|h| h.0 == id) {
                        let _ = abs_top;
                        let bytes = input::encode_mouse(b, col, row, false, mods, sgr);
                        st.mux.panes.get_mut(&id).unwrap().write(&bytes);
                    }
                }
                return;
            }
            if button == MouseButton::Left {
                if let Some(id) = st.selecting.take() {
                    if let Some(p) = st.mux.panes.get_mut(&id) {
                        if let Some(sel) = &mut p.selection {
                            sel.dragging = false;
                            if sel.anchor == sel.head && st.last_click.as_ref().map(|c| c.count == 1).unwrap_or(true) {
                                p.selection = None;
                            }
                        }
                    }
                    if cfg_copy_on_select {
                        st.copy_selection();
                    }
                    st.window.request_redraw();
                }
            }
            return;
        }

        let Some((id, col, row)) = st.mux.hit(x, y) else { return };
        st.mux.focus(id);
        let (mouse_mode, sgr, top_abs) = {
            let t = st.mux.panes[&id].term.lock().unwrap();
            (t.modes.mouse, t.modes.mouse_sgr, t.top_visible_abs())
        };
        if mouse_mode != 0 && !mods.shift {
            let bytes = input::encode_mouse(bcode, col, row, true, mods, sgr);
            st.mux.panes.get_mut(&id).unwrap().write(&bytes);
            st.reporting = Some((id, bcode));
            st.window.request_redraw();
            return;
        }
        match button {
            MouseButton::Left => {
                let now = Instant::now();
                let count = match &st.last_click {
                    Some(c) if now.duration_since(c.at).as_millis() < 400 && (c.x - x).abs() < 6 && (c.y - y).abs() < 6 => c.count % 3 + 1,
                    _ => 1,
                };
                st.last_click = Some(Click { at: now, x, y, count });
                let abs = top_abs + row as i64;
                let p = st.mux.panes.get_mut(&id).unwrap();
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
                p.selection = Some(Selection { anchor: a, head: b, dragging: true });
                st.selecting = Some(id);
            }
            MouseButton::Middle => st.paste(),
            _ => {}
        }
        st.window.request_redraw();
    }

    fn mouse_move(&mut self, x: i32, y: i32) {
        let Some(st) = self.st.as_mut() else { return };
        st.cursor = (x, y);
        if let Some(id) = st.selecting {
            if let Some(pos) = st.cell_in_pane(id, x, y) {
                if let Some(sel) = st.mux.panes.get_mut(&id).and_then(|p| p.selection.as_mut()) {
                    if sel.head != pos {
                        sel.head = pos;
                        st.window.request_redraw();
                    }
                }
            }
            return;
        }
        let Some((id, col, row)) = st.mux.hit(x, y) else { return };
        let (mode, sgr) = {
            let t = st.mux.panes[&id].term.lock().unwrap();
            (t.modes.mouse, t.modes.mouse_sgr)
        };
        let held = st.reporting.filter(|r| r.0 == id).map(|r| r.1);
        if mode == 1003 || (mode == 1002 && held.is_some()) {
            let b = held.unwrap_or(3) + 32;
            let mods = st.mods();
            let bytes = input::encode_mouse(b, col, row, true, mods, sgr);
            st.mux.panes.get_mut(&id).unwrap().write(&bytes);
        }
    }

    fn wheel(&mut self, delta: MouseScrollDelta) {
        let Some(st) = self.st.as_mut() else { return };
        let lines = match delta {
            MouseScrollDelta::LineDelta(_, y) => y as f64 * 3.0,
            MouseScrollDelta::PixelDelta(p) => {
                st.wheel_accum += p.y / st.fonts.cell_h.max(1) as f64;
                let whole = st.wheel_accum.trunc();
                st.wheel_accum -= whole;
                whole
            }
        };
        let n = lines as isize;
        if n == 0 {
            return;
        }
        let (x, y) = st.cursor;
        let Some((id, col, row)) = st.mux.hit(x, y) else { return };
        let mods = st.mods();
        let p = st.mux.panes.get_mut(&id).unwrap();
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
        st.window.request_redraw();
    }

    fn after_output(&mut self, el: &ActiveEventLoop) {
        let Some(st) = self.st.as_mut() else { return };
        st.mux.reap();
        if st.mux.is_empty() {
            el.exit();
            return;
        }
        let mut clip = None;
        for p in st.mux.panes.values() {
            let mut t = p.term.lock().unwrap();
            if let Some(c) = t.clipboard_set.take() {
                clip = Some(c);
            }
            if std::mem::take(&mut t.bell) && !st.focused {
                st.window.request_user_attention(Some(winit::window::UserAttentionType::Informational));
            }
        }
        if let (Some(c), Some(cb)) = (clip, st.clipboard.as_mut()) {
            let _ = cb.set_text(c);
        }
        st.window.request_redraw();
    }

    fn redraw(&mut self) {
        let Some(st) = self.st.as_mut() else { return };
        let title = st.mux.active_pane_id().and_then(|id| st.mux.panes.get(&id)).map(|p| p.title()).unwrap_or_default();
        if title != st.last_title {
            st.window.set_title(if title.is_empty() { "Lumora" } else { &title });
            st.last_title = title;
        }
        // keep the IME candidate window next to the cursor
        if let Some(id) = st.mux.active_pane_id() {
            if let Some(p) = st.mux.panes.get(&id) {
                let m = st.mux.metrics;
                let t = p.term.lock().unwrap();
                let x = p.rect.x + m.padding + t.cx as i32 * m.cell_w;
                let y = p.rect.y + m.padding + t.cy as i32 * m.cell_h;
                drop(t);
                st.window.set_ime_cursor_area(PhysicalPosition::new(x, y), PhysicalSize::new(m.cell_w as u32, m.cell_h as u32));
            }
        }
        let frame = scene::build(&SceneInput { mux: &st.mux, pal: &self.pal, window_focused: st.focused, preedit: &st.preedit, scale: st.scale as f32 });
        st.renderer.render(&frame, &mut st.fonts);
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.st.is_some() {
            return;
        }
        match self.create_window(el) {
            Ok(st) => {
                st.window.request_redraw();
                self.st = Some(st);
            }
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, _ev: UserEvent) {
        self.pending.store(false, Ordering::SeqCst);
        self.after_output(el);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let cfg = self.cfg.clone();
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => {
                if let Some(st) = self.st.as_mut() {
                    st.renderer.resize(size.width, size.height);
                    let m = st.metrics(&cfg);
                    st.mux.set_metrics(m);
                    st.window.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(st) = self.st.as_mut() {
                    st.scale = scale_factor;
                    let size = st.font_size;
                    st.set_font_size(&cfg, size);
                }
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Focused(f) => {
                if let Some(st) = self.st.as_mut() {
                    st.focused = f;
                    if let Some(p) = st.mux.active_pane() {
                        if p.term.lock().unwrap().modes.focus_events {
                            p.write(if f { b"\x1b[I" } else { b"\x1b[O" });
                        }
                    }
                    st.window.request_redraw();
                }
            }
            WindowEvent::ModifiersChanged(m) => {
                if let Some(st) = self.st.as_mut() {
                    st.mods = m.state();
                }
            }
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => {
                if event.state == ElementState::Pressed {
                    self.key(el, event);
                }
            }
            WindowEvent::Ime(ime) => {
                if let Some(st) = self.st.as_mut() {
                    match ime {
                        Ime::Preedit(text, _) => st.preedit = text,
                        Ime::Commit(text) => {
                            st.preedit.clear();
                            st.write_active(text.as_bytes());
                        }
                        Ime::Enabled | Ime::Disabled => st.preedit.clear(),
                    }
                    st.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => self.mouse_move(position.x as i32, position.y as i32),
            WindowEvent::MouseInput { state, button, .. } => self.mouse_button(button, state),
            WindowEvent::MouseWheel { delta, .. } => self.wheel(delta),
            _ => {}
        }
    }
}
