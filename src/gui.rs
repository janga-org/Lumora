//! Windowed front end (winit): turns window events into `app::Core` calls and
//! carries out its requests. On macOS it also installs the menu bar.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WKey, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{CursorIcon, Fullscreen, ResizeDirection, Window, WindowId};

use crate::app::{Button, Core, Geom, Pointer};
use crate::config::Config;
use crate::input::{self, Key, Mods, Named};
use crate::render::{self, Renderer};

pub enum UserEvent {
    Wake,
    /// A macOS menu bar item ("a:<action>" or "c:<command>").
    #[allow(dead_code)]
    Menu(String),
}

pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
}

pub fn run(cfg: Config, launch: Launch) -> Result<(), String> {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build().map_err(|e| e.to_string())?;
    let proxy = event_loop.create_proxy();
    let mut app = App {
        cfg,
        launch,
        proxy,
        pending: Arc::new(AtomicBool::new(false)),
        st: None,
        error: None,
        #[cfg(target_os = "macos")]
        menu: None,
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
    proxy: EventLoopProxy<UserEvent>,
    pending: Arc<AtomicBool>,
    st: Option<WinState>,
    error: Option<String>,
    #[cfg(target_os = "macos")]
    menu: Option<muda::Menu>,
}

struct WinState {
    window: Arc<Window>,
    renderer: Box<dyn Renderer>,
    core: Core,
    mods: ModifiersState,
    clipboard: Option<arboard::Clipboard>,
    last_title: String,
    /// IME on (off while a menu or dialog takes the keys).
    ime: bool,
    /// Lumora draws the window decorations (borderless window).
    own_decorations: bool,
    integrated: bool,
    /// UI language changed: rebuild the menu bar.
    menus_dirty: bool,
}

impl WinState {
    fn geom(&self) -> Geom {
        let s = self.window.inner_size();
        let fullscreen = self.window.fullscreen().is_some();
        // macOS: the content extends under a transparent title bar, so the
        // tab bar starts right of the window buttons.
        let integrated = self.integrated && !fullscreen;
        Geom {
            width: s.width as i32,
            height: s.height as i32,
            scale: self.window.scale_factor() as f32,
            bar_left: if integrated { 78.0 } else { 0.0 },
            always_bar: true,
            window_buttons: self.own_decorations && !fullscreen,
        }
    }

    fn mods(&self) -> Mods {
        Mods { shift: self.mods.shift_key(), ctrl: self.mods.control_key(), alt: self.mods.alt_key(), sup: self.mods.super_key() }
    }

    /// Carry out what the core asked for.
    fn flush(&mut self, el: &ActiveEventLoop) {
        for _ in 0..4 {
            let out = self.core.take_out();
            if out.quit {
                el.exit();
                return;
            }
            if let Some(text) = out.copy {
                if let Some(cb) = &mut self.clipboard {
                    if let Err(error) = cb.set_text(text) {
                        log::warn!("could not copy text: {error}");
                    }
                }
            }
            if out.paste {
                if let Some(cb) = &mut self.clipboard {
                    match cb.get_text() {
                        Ok(text) => self.core.paste(&text),
                        Err(arboard::Error::ContentNotAvailable) => {}
                        Err(error) => log::warn!("could not paste text: {error}"),
                    }
                }
            }
            if out.drag_window {
                let _ = self.window.drag_window();
            }
            if out.minimize {
                self.window.set_minimized(true);
            }
            if out.maximize {
                self.window.set_maximized(!self.window.is_maximized());
            }
            if out.toggle_fullscreen {
                let fs = if self.window.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) };
                self.window.set_fullscreen(fs);
                let g = self.geom();
                self.core.set_geom(g);
            }
            if out.menus_changed {
                self.menus_dirty = true;
            }
            if out.redraw {
                self.window.request_redraw();
            }
            // paste / geometry changes may leave new requests
            if !(out.paste || out.toggle_fullscreen) {
                break;
            }
        }
        // menus and dialogs read plain keys: keep the IME from composing them
        let want_ime = !self.core.ui.is_open();
        if want_ime != self.ime {
            self.ime = want_ime;
            self.window.set_ime_allowed(want_ime);
            self.core.preedit.clear();
        }
        self.window.set_cursor(match self.core.pointer {
            Pointer::Default => CursorIcon::Default,
            Pointer::Text => CursorIcon::Text,
            Pointer::Hand => CursorIcon::Pointer,
            Pointer::ResizeH => CursorIcon::ColResize,
            Pointer::ResizeV => CursorIcon::RowResize,
            Pointer::Grab => CursorIcon::Grabbing,
        });
    }

    /// Borderless window: resize from the edges.
    fn edge(&self, x: i32, y: i32) -> Option<ResizeDirection> {
        if !self.own_decorations || self.window.is_maximized() || self.window.fullscreen().is_some() {
            return None;
        }
        let s = self.window.inner_size();
        let b = (5.0 * self.window.scale_factor()) as i32;
        let (l, r, t, bo) = (x < b, x >= s.width as i32 - b, y < b, y >= s.height as i32 - b);
        Some(match (l, r, t, bo) {
            (true, _, true, _) => ResizeDirection::NorthWest,
            (_, true, true, _) => ResizeDirection::NorthEast,
            (true, _, _, true) => ResizeDirection::SouthWest,
            (_, true, _, true) => ResizeDirection::SouthEast,
            (true, ..) => ResizeDirection::West,
            (_, true, ..) => ResizeDirection::East,
            (_, _, true, _) => ResizeDirection::North,
            (_, _, _, true) => ResizeDirection::South,
            _ => return None,
        })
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
        let probe = crate::font::Fonts::new(&cfg.font_family, cfg.font_size, cfg.line_height)?;
        let pad = cfg.padding as f64;
        let bar = (probe.cell_h as f64 + 14.0).max(32.0);
        let size = LogicalSize::new(probe.cell_w as f64 * cfg.initial_cols as f64 + pad * 2.0, probe.cell_h as f64 * cfg.initial_rows as f64 + pad * 2.0 + bar);
        drop(probe);
        #[cfg(target_os = "linux")]
        let size = if let Some(monitor) = el.primary_monitor().or_else(|| el.available_monitors().next()) {
            let screen = monitor.size().to_logical::<f64>(monitor.scale_factor());
            // Leave room for desktop panels and window decorations, even with a saved large grid.
            LogicalSize::new(size.width.min(screen.width * 0.8), size.height.min(screen.height * 0.8))
        } else {
            size
        };
        let deco = cfg.window_decorations.as_str();
        let integrated = cfg!(target_os = "macos") && deco != "system";
        let own_decorations = !cfg!(target_os = "macos") && deco == "lumora";
        #[allow(unused_mut)]
        let mut attrs = Window::default_attributes()
            .with_title("Lumora")
            .with_inner_size(size)
            .with_min_inner_size(LogicalSize::new(240.0, 140.0))
            .with_decorations(!own_decorations);
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::{OptionAsAlt, WindowAttributesExtMacOS};
            let opt = match cfg.macos_option_as_alt.as_str() {
                "both" => OptionAsAlt::Both,
                "right" => OptionAsAlt::OnlyRight,
                "none" => OptionAsAlt::None,
                _ => OptionAsAlt::OnlyLeft,
            };
            attrs = attrs.with_option_as_alt(opt);
            if integrated {
                attrs = attrs.with_titlebar_transparent(true).with_fullsize_content_view(true).with_title_hidden(true);
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            use winit::platform::wayland::WindowAttributesExtWayland;
            attrs = WindowAttributesExtWayland::with_name(attrs, "lumora", "lumora");
        }
        let window = Arc::new(el.create_window(attrs).map_err(|e| e.to_string())?);
        window.set_ime_allowed(true);
        let renderer = render::create(window.clone(), &cfg.renderer)?;
        log::info!("renderer: {}", renderer.info());
        let s = window.inner_size();
        let geom = Geom {
            width: s.width as i32,
            height: s.height as i32,
            scale: window.scale_factor() as f32,
            bar_left: if integrated { 78.0 } else { 0.0 },
            always_bar: true,
            window_buttons: own_decorations,
        };
        let mut core = Core::new(cfg.clone(), self.launch.program.clone(), self.launch.args.clone(), self.wake_fn(), geom)?;
        core.renderer_info = renderer.info();
        let clipboard = arboard::Clipboard::new().map_err(|error| log::warn!("could not open the system clipboard: {error}")).ok();
        let mut st = WinState { window, renderer, core, mods: ModifiersState::empty(), clipboard, last_title: String::new(), ime: true, own_decorations, integrated, menus_dirty: false };
        let g = st.geom();
        st.core.set_geom(g);
        Ok(st)
    }

    fn key(&mut self, el: &ActiveEventLoop, ev: KeyEvent) {
        let Some(st) = self.st.as_mut() else { return };
        let mods = st.mods();
        st.core.mods = mods;
        let key = match &ev.logical_key {
            WKey::Named(n) => map_named(n).map(Key::Named),
            _ => None,
        }
        .or_else(|| match ev.key_without_modifiers() {
            WKey::Character(s) => s.chars().next().filter(|c| c.is_ascii_graphic()).map(|c| Key::Char(c.to_ascii_lowercase())),
            _ => None,
        })
        // Non-Latin input sources (e.g. Korean): fall back to the physical key.
        .or_else(|| physical_char(&ev.physical_key).map(Key::Char));
        // typing the text of a function key: keep case and symbols
        if st.core.ui.wants_text() && !mods.ctrl && !mods.sup && !matches!(key, Some(Key::Named(_))) {
            if let Some(t) = ev.text.as_ref().filter(|t| !t.chars().any(|c| c.is_control())) {
                st.core.ui_text(t);
                st.flush(el);
                return;
            }
        }
        if st.core.key(key.as_ref()) {
            st.flush(el);
            return;
        }
        if !st.core.preedit.is_empty() {
            return; // the IME owns this key
        }
        let app_cursor = st.core.mux.active_pane().map(|p| p.term.lock().unwrap().modes.app_cursor).unwrap_or(false);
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
            st.core.write_active(&bytes);
        }
        st.flush(el);
    }

    fn redraw(&mut self) {
        if self.st.as_ref().map(|s| s.menus_dirty).unwrap_or(false) {
            self.st.as_mut().unwrap().menus_dirty = false;
            #[cfg(target_os = "macos")]
            self.install_menu();
        }
        let Some(st) = self.st.as_mut() else { return };
        let title = st.core.title();
        if title != st.last_title {
            st.window.set_title(if title.is_empty() { "Lumora" } else { &title });
            st.last_title = title;
        }
        // keep the IME candidate window next to the cursor
        if let Some(id) = st.core.mux.active_pane_id() {
            if let Some(p) = st.core.mux.panes.get(&id) {
                let m = st.core.mux.metrics;
                let t = p.term.lock().unwrap();
                let x = p.rect.x + m.padding + t.cx as i32 * m.cell_w;
                let y = p.rect.y + m.padding + t.cy as i32 * m.cell_h;
                drop(t);
                st.window.set_ime_cursor_area(PhysicalPosition::new(x, y), PhysicalSize::new(m.cell_w as u32, m.cell_h as u32));
            }
        }
        let frame = st.core.frame();
        st.renderer.render(&frame, &mut st.core.fonts);
    }

    #[cfg(target_os = "macos")]
    fn install_menu(&mut self) {
        let Some(st) = self.st.as_ref() else { return };
        match mac_menu::build(&st.core) {
            Ok(m) => {
                m.init_for_nsapp();
                let proxy = std::sync::Mutex::new(self.proxy.clone());
                muda::MenuEvent::set_event_handler(Some(Arc::new(move |e: muda::MenuEvent| {
                    let _ = proxy.lock().unwrap().send_event(UserEvent::Menu(e.id.0));
                })));
                self.menu = Some(m);
            }
            Err(e) => log::warn!("menu: {}", e),
        }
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
                #[cfg(target_os = "macos")]
                self.install_menu();
            }
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(st) = self.st.as_mut() else { return };
        // image animations (Kitty a=f / a=a) need timed redraws
        match st.core.tick() {
            Some(t) => el.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(t)),
            None => el.set_control_flow(winit::event_loop::ControlFlow::Wait),
        }
        st.flush(el);
    }

    fn user_event(&mut self, el: &ActiveEventLoop, ev: UserEvent) {
        let Some(st) = self.st.as_mut() else { return };
        match ev {
            UserEvent::Wake => {
                self.pending.store(false, Ordering::SeqCst);
                if st.core.after_output() && !st.core.focused {
                    st.window.request_user_attention(Some(winit::window::UserAttentionType::Informational));
                }
            }
            UserEvent::Menu(id) => {
                if let Some(a) = id.strip_prefix("a:").and_then(crate::input::Action::parse) {
                    st.core.action(a);
                } else if let Some(c) = id.strip_prefix("c:") {
                    let cmd = match c {
                        "edit_config" => Some(crate::ui::Cmd::EditConfig),
                        "reload_config" => Some(crate::ui::Cmd::ReloadConfig),
                        _ => None,
                    };
                    if let Some(c) = cmd {
                        st.core.cmd(c);
                    }
                }
            }
        }
        st.flush(el);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let WindowEvent::RedrawRequested = event {
            return self.redraw();
        }
        if let WindowEvent::KeyboardInput { event, is_synthetic: false, .. } = event {
            if event.state == ElementState::Pressed {
                self.key(el, event);
            }
            return;
        }
        let Some(st) = self.st.as_mut() else { return };
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => {
                st.renderer.resize(size.width, size.height);
                let g = st.geom();
                st.core.set_geom(g);
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                let g = st.geom();
                st.core.set_geom(g);
            }
            WindowEvent::Focused(f) => {
                st.core.focused = f;
                if let Some(p) = st.core.mux.active_pane() {
                    if p.term.lock().unwrap().modes.focus_events {
                        p.write(if f { b"\x1b[I" } else { b"\x1b[O" });
                    }
                }
                st.core.out.redraw = true;
            }
            WindowEvent::ModifiersChanged(m) => {
                st.mods = m.state();
                st.core.mods = st.mods();
            }
            WindowEvent::Ime(ime) => {
                match ime {
                    Ime::Preedit(text, _) => st.core.preedit = text,
                    Ime::Commit(text) => {
                        st.core.preedit.clear();
                        if st.core.ui.wants_text() {
                            st.core.ui_text(&text);
                        } else if st.core.ui.is_open() {
                            // typing into an overlay: treat letters as keys
                            for c in text.chars() {
                                st.core.key(Some(&Key::Char(c)));
                            }
                        } else {
                            st.core.write_active(text.as_bytes());
                        }
                    }
                    Ime::Enabled | Ime::Disabled => st.core.preedit.clear(),
                }
                st.core.out.redraw = true;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x as i32, position.y as i32);
                st.core.mouse_move(x, y);
                if let Some(d) = st.edge(x, y) {
                    st.window.set_cursor(match d {
                        ResizeDirection::East | ResizeDirection::West => CursorIcon::EwResize,
                        ResizeDirection::North | ResizeDirection::South => CursorIcon::NsResize,
                        ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::NeswResize,
                        _ => CursorIcon::NwseResize,
                    });
                    if st.core.out.redraw {
                        st.window.request_redraw();
                    }
                    return;
                }
            }
            WindowEvent::CursorLeft { .. } => st.core.mouse_left(),
            WindowEvent::MouseInput { state, button, .. } => {
                let b = match button {
                    MouseButton::Left => Button::Left,
                    MouseButton::Middle => Button::Middle,
                    MouseButton::Right => Button::Right,
                    _ => return,
                };
                let (x, y) = st.core.cursor;
                if state == ElementState::Pressed {
                    if b == Button::Left {
                        if let Some(d) = st.edge(x, y) {
                            let _ = st.window.drag_resize_window(d);
                            return;
                        }
                    }
                    st.core.mouse_down(b, x, y);
                } else {
                    st.core.mouse_up(b, x, y);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => match delta {
                MouseScrollDelta::LineDelta(_, y) => st.core.wheel_lines(y as f64, false),
                MouseScrollDelta::PixelDelta(p) => st.core.wheel_lines(p.y, true),
            },
            _ => {}
        }
        st.flush(el);
    }
}

#[cfg(target_os = "macos")]
mod mac_menu {
    use muda::accelerator::{Accelerator, Code, Modifiers};
    use muda::{Menu, MenuItem, PredefinedMenuItem, Submenu};

    use crate::app::Core;
    use crate::input::{binding_for, Action, Key, Named};

    fn code(k: &Key) -> Option<Code> {
        use Code::*;
        Some(match k {
            Key::Char(c) => match c {
                'a' => KeyA, 'b' => KeyB, 'c' => KeyC, 'd' => KeyD, 'e' => KeyE, 'f' => KeyF, 'g' => KeyG,
                'h' => KeyH, 'i' => KeyI, 'j' => KeyJ, 'k' => KeyK, 'l' => KeyL, 'm' => KeyM, 'n' => KeyN,
                'o' => KeyO, 'p' => KeyP, 'q' => KeyQ, 'r' => KeyR, 's' => KeyS, 't' => KeyT, 'u' => KeyU,
                'v' => KeyV, 'w' => KeyW, 'x' => KeyX, 'y' => KeyY, 'z' => KeyZ,
                '0' => Digit0, '1' => Digit1, '2' => Digit2, '3' => Digit3, '4' => Digit4,
                '5' => Digit5, '6' => Digit6, '7' => Digit7, '8' => Digit8, '9' => Digit9,
                '-' => Minus, '=' => Equal, '[' => BracketLeft, ']' => BracketRight, ',' => Comma,
                '.' => Period, '/' => Slash, ';' => Semicolon, '\'' => Quote, '`' => Backquote, '\\' => Backslash,
                _ => return None,
            },
            Key::Named(n) => match n {
                Named::Up => ArrowUp,
                Named::Down => ArrowDown,
                Named::Left => ArrowLeft,
                Named::Right => ArrowRight,
                Named::PageUp => PageUp,
                Named::PageDown => PageDown,
                Named::Tab => Tab,
                Named::Enter => Enter,
                _ => return None,
            },
        })
    }

    use crate::i18n::t;

    fn item(core: &Core, label: &str, a: Action, name: &str) -> MenuItem {
        let acc = binding_for(&core.bindings, a).and_then(|b| {
            // only Command shortcuts go to the menu; others stay with the terminal.
            // None at all while the shortcut editor waits for a key, so ⌘ keys reach it.
            if !b.mods.sup || core.ui.capturing_keys() {
                return None;
            }
            let mut m = Modifiers::META;
            if b.mods.shift {
                m |= Modifiers::SHIFT;
            }
            if b.mods.alt {
                m |= Modifiers::ALT;
            }
            if b.mods.ctrl {
                m |= Modifiers::CONTROL;
            }
            code(&b.key).map(|c| Accelerator::new(m, c))
        });
        MenuItem::with_id(format!("a:{}", name), label, true, acc)
    }

    pub fn build(core: &Core) -> Result<Menu, String> {
        let e = |r: muda::Result<()>| r.map_err(|e| e.to_string());
        let menu = Menu::new();
        let app = Submenu::new("Lumora", true);
        e(app.append_items(&[
            &item(core, t("About Lumora"), Action::About, "about"),
            &PredefinedMenuItem::separator(),
            &item(core, t("Preferences…"), Action::Preferences, "preferences"),
            &item(core, t("Edit Configuration File"), Action::EditConfig, "edit_config"),
            &item(core, t("Reload Configuration File"), Action::ReloadConfig, "reload_config"),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::hide(Some(t("Hide Lumora"))),
            &PredefinedMenuItem::hide_others(Some(t("Hide Others"))),
            &PredefinedMenuItem::show_all(Some(t("Show All"))),
            &PredefinedMenuItem::separator(),
            &item(core, t("Quit Lumora"), Action::Quit, "quit"),
        ]))?;
        let shell = Submenu::new(t("Shell"), true);
        e(shell.append_items(&[
            &item(core, t("New Tab"), Action::NewTab, "new_tab"),
            &item(core, t("Split Left/Right"), Action::SplitHorizontal, "split_horizontal"),
            &item(core, t("Split Top/Bottom"), Action::SplitVertical, "split_vertical"),
            &PredefinedMenuItem::separator(),
            &item(core, t("Move Pane to New Tab"), Action::DetachPane, "detach_pane"),
            &item(core, t("Merge Tab with Neighbour"), Action::MergeTab, "merge_tab"),
            &PredefinedMenuItem::separator(),
            &item(core, t("Close Pane"), Action::ClosePane, "close_pane"),
            &item(core, t("Close Tab"), Action::CloseTab, "close_tab"),
        ]))?;
        let edit = Submenu::new(t("Edit"), true);
        e(edit.append_items(&[
            &item(core, t("Copy"), Action::Copy, "copy"),
            &item(core, t("Paste"), Action::Paste, "paste"),
            &item(core, t("Select All"), Action::SelectAll, "select_all"),
            &item(core, t("Find…"), Action::Find, "find"),
            &PredefinedMenuItem::separator(),
            &item(core, t("Clear Scrollback"), Action::ClearScrollback, "clear_scrollback"),
        ]))?;
        let view = Submenu::new(t("View"), true);
        e(view.append_items(&[
            &item(core, t("Bigger Text"), Action::FontBigger, "font_bigger"),
            &item(core, t("Smaller Text"), Action::FontSmaller, "font_smaller"),
            &item(core, t("Actual Text Size"), Action::FontReset, "font_reset"),
            &PredefinedMenuItem::separator(),
            &item(core, t("Full Screen"), Action::ToggleFullscreen, "toggle_fullscreen"),
        ]))?;
        let window = Submenu::new(t("Window"), true);
        e(window.append_items(&[
            &item(core, t("Minimize"), Action::Minimize, "minimize"),
            &PredefinedMenuItem::separator(),
            &item(core, t("Next Tab"), Action::NextTab, "next_tab"),
            &item(core, t("Previous Tab"), Action::PrevTab, "prev_tab"),
            &item(core, t("Next Pane"), Action::NextPane, "next_pane"),
            &item(core, t("Previous Pane"), Action::PrevPane, "prev_pane"),
        ]))?;
        let help = Submenu::new(t("Help"), true);
        e(help.append_items(&[&item(core, t("Lumora Manual"), Action::Manual, "manual")]))?;
        e(menu.append_items(&[&app, &shell, &edit, &view, &window, &help]))?;
        window.set_as_windows_menu_for_nsapp();
        help.set_as_help_menu_for_nsapp();
        Ok(menu)
    }
}
