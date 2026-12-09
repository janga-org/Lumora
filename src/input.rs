//! Platform-neutral keys, key bindings and xterm input encoding.

use crate::config::KeyBinding;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub sup: bool,
}

impl Mods {
    /// xterm modifier parameter (1 = none).
    fn param(self) -> u8 {
        1 + self.shift as u8 + 2 * self.alt as u8 + 4 * self.ctrl as u8
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Named {
    Enter,
    Tab,
    Backspace,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    F(u8),
    Space,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Key {
    Named(Named),
    /// The key's character without modifiers applied (lowercase letter).
    Char(char),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    NewTab,
    ClosePane,
    CloseTab,
    NextTab,
    PrevTab,
    Tab(u8),
    SplitHorizontal,
    SplitVertical,
    NextPane,
    PrevPane,
    FocusLeft,
    FocusRight,
    FocusUp,
    FocusDown,
    Copy,
    Paste,
    FontBigger,
    FontSmaller,
    FontReset,
    ScrollPageUp,
    ScrollPageDown,
    ClearScrollback,
    ToggleFullscreen,
    Quit,
    /// Open the preferences window.
    Preferences,
    /// Show the manual.
    Manual,
    /// About Lumora.
    About,
    /// Open the menu.
    Menu,
    /// Move the focused pane out of its split into a new tab.
    DetachPane,
    /// Merge the current tab into the previous one (side by side).
    MergeTab,
    SelectAll,
    Find,
    None,
}

impl Action {
    pub fn parse(s: &str) -> Option<Action> {
        use Action::*;
        Some(match s {
            "new_tab" => NewTab,
            "close_pane" => ClosePane,
            "close_tab" => CloseTab,
            "next_tab" => NextTab,
            "prev_tab" => PrevTab,
            "split_horizontal" => SplitHorizontal,
            "split_vertical" => SplitVertical,
            "next_pane" => NextPane,
            "prev_pane" => PrevPane,
            "focus_left" => FocusLeft,
            "focus_right" => FocusRight,
            "focus_up" => FocusUp,
            "focus_down" => FocusDown,
            "copy" => Copy,
            "paste" => Paste,
            "font_bigger" => FontBigger,
            "font_smaller" => FontSmaller,
            "font_reset" => FontReset,
            "scroll_page_up" => ScrollPageUp,
            "scroll_page_down" => ScrollPageDown,
            "clear_scrollback" => ClearScrollback,
            "toggle_fullscreen" => ToggleFullscreen,
            "quit" => Quit,
            "preferences" => Preferences,
            "manual" => Manual,
            "about" => About,
            "menu" => Menu,
            "detach_pane" => DetachPane,
            "merge_tab" => MergeTab,
            "select_all" => SelectAll,
            "find" => Find,
            "none" => None,
            t if t.starts_with("tab_") => Tab(t[4..].parse().ok().filter(|n| (1..=9).contains(n))?),
            _ => return Option::None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Binding {
    pub mods: Mods,
    pub key: Key,
    pub action: Action,
}

fn parse_key_name(s: &str) -> Option<Key> {
    let k = match s {
        "enter" | "return" => Key::Named(Named::Enter),
        "tab" => Key::Named(Named::Tab),
        "backspace" => Key::Named(Named::Backspace),
        "escape" | "esc" => Key::Named(Named::Escape),
        "up" => Key::Named(Named::Up),
        "down" => Key::Named(Named::Down),
        "left" => Key::Named(Named::Left),
        "right" => Key::Named(Named::Right),
        "home" => Key::Named(Named::Home),
        "end" => Key::Named(Named::End),
        "pageup" => Key::Named(Named::PageUp),
        "pagedown" => Key::Named(Named::PageDown),
        "insert" => Key::Named(Named::Insert),
        "delete" => Key::Named(Named::Delete),
        "space" => Key::Named(Named::Space),
        "plus" => Key::Char('+'),
        "comma" => Key::Char(','),
        "minus" => Key::Char('-'),
        f if f.len() >= 2 && f.starts_with('f') && f[1..].chars().all(|c| c.is_ascii_digit()) => Key::Named(Named::F(f[1..].parse().ok()?)),
        c if c.chars().count() == 1 => Key::Char(c.chars().next()?.to_ascii_lowercase()),
        _ => return None,
    };
    Some(k)
}

/// Parse "ctrl+shift+t" style specs.
pub fn parse_binding(spec: &str, action: &str) -> Option<Binding> {
    let action = Action::parse(action)?;
    let mut mods = Mods::default();
    let parts: Vec<&str> = spec.split('+').collect();
    // "super++" means super and the plus key
    let (mod_parts, key_part) = if spec.ends_with("++") {
        (&parts[..parts.len() - 2], "+")
    } else {
        (&parts[..parts.len() - 1], *parts.last()?)
    };
    for m in mod_parts {
        match m.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods.ctrl = true,
            "shift" => mods.shift = true,
            "alt" | "opt" | "option" | "meta" => mods.alt = true,
            "super" | "cmd" | "command" | "win" => mods.sup = true,
            _ => return None,
        }
    }
    let key = parse_key_name(&key_part.to_ascii_lowercase())?;
    Some(Binding { mods, key, action })
}

pub fn default_bindings() -> Vec<Binding> {
    let mac = cfg!(target_os = "macos");
    let list: &[(&str, &str)] = if mac {
        &[
            ("super+t", "new_tab"),
            ("super+w", "close_pane"),
            ("super+shift+w", "close_tab"),
            ("super+shift+]", "next_tab"),
            ("super+shift+[", "prev_tab"),
            ("ctrl+tab", "next_tab"),
            ("ctrl+shift+tab", "prev_tab"),
            ("super+d", "split_horizontal"),
            ("super+shift+d", "split_vertical"),
            ("super+]", "next_pane"),
            ("super+[", "prev_pane"),
            ("super+alt+left", "focus_left"),
            ("super+alt+right", "focus_right"),
            ("super+alt+up", "focus_up"),
            ("super+alt+down", "focus_down"),
            ("super+c", "copy"),
            ("super+v", "paste"),
            ("super+=", "font_bigger"),
            ("super+shift+=", "font_bigger"),
            ("super+-", "font_smaller"),
            ("super+0", "font_reset"),
            ("shift+pageup", "scroll_page_up"),
            ("shift+pagedown", "scroll_page_down"),
            ("super+k", "clear_scrollback"),
            ("super+ctrl+f", "toggle_fullscreen"),
            ("super+q", "quit"),
            ("super+,", "preferences"),
            ("f1", "manual"),
            ("super+shift+t", "detach_pane"),
            ("super+shift+m", "merge_tab"),
            ("super+a", "select_all"),
            ("super+f", "find"),
        ]
    } else {
        &[
            ("ctrl+shift+t", "new_tab"),
            ("ctrl+shift+w", "close_pane"),
            ("ctrl+shift+q", "close_tab"),
            ("ctrl+tab", "next_tab"),
            ("ctrl+shift+tab", "prev_tab"),
            ("ctrl+pagedown", "next_tab"),
            ("ctrl+pageup", "prev_tab"),
            ("ctrl+shift+d", "split_horizontal"),
            ("ctrl+shift+e", "split_vertical"),
            ("ctrl+shift+]", "next_pane"),
            ("ctrl+shift+[", "prev_pane"),
            ("ctrl+shift+left", "focus_left"),
            ("ctrl+shift+right", "focus_right"),
            ("ctrl+shift+up", "focus_up"),
            ("ctrl+shift+down", "focus_down"),
            ("ctrl+shift+c", "copy"),
            ("ctrl+shift+v", "paste"),
            ("ctrl+insert", "copy"),
            ("shift+insert", "paste"),
            ("ctrl+=", "font_bigger"),
            ("ctrl+shift+=", "font_bigger"),
            ("ctrl+-", "font_smaller"),
            ("ctrl+0", "font_reset"),
            ("shift+pageup", "scroll_page_up"),
            ("shift+pagedown", "scroll_page_down"),
            ("ctrl+shift+k", "clear_scrollback"),
            ("f11", "toggle_fullscreen"),
            ("ctrl+shift+,", "preferences"),
            ("ctrl+shift+p", "preferences"),
            ("f1", "manual"),
            ("ctrl+shift+n", "detach_pane"),
            ("ctrl+shift+m", "merge_tab"),
            ("ctrl+shift+a", "select_all"),
            ("ctrl+shift+f", "find"),
            ("f10", "menu"),
        ]
    };
    let mut v: Vec<Binding> = list.iter().filter_map(|(k, a)| parse_binding(k, a)).collect();
    let tab_mod = if mac { "super" } else { "alt" };
    for n in 1..=9 {
        if let Some(b) = parse_binding(&format!("{}+{}", tab_mod, n), &format!("tab_{}", n)) {
            v.push(b);
        }
    }
    v
}

/// Defaults with user bindings taking precedence.
pub fn bindings(user: &[KeyBinding]) -> Vec<Binding> {
    let mut v = Vec::new();
    for kb in user {
        match parse_binding(&kb.key, &kb.action) {
            Some(b) => v.push(b),
            None => eprintln!("lumora: ignoring bad key binding {:?} -> {:?}", kb.key, kb.action),
        }
    }
    v.extend(default_bindings());
    v
}

pub fn lookup(bindings: &[Binding], mods: Mods, key: &Key) -> Option<Action> {
    bindings.iter().find(|b| b.mods == mods && &b.key == key).map(|b| b.action)
}

/// The first key bound to `a` (that is not shadowed), for menus.
pub fn binding_for(bindings: &[Binding], a: Action) -> Option<&Binding> {
    bindings.iter().find(|b| b.action == a && lookup(bindings, b.mods, &b.key) == Some(a))
}

/// Human-readable shortcut, e.g. "⌘⇧D" (macOS) or "Ctrl+Shift+D".
pub fn shortcut_label(bindings: &[Binding], a: Action) -> String {
    let Some(b) = binding_for(bindings, a) else { return String::new() };
    let key = match &b.key {
        Key::Char(c) => c.to_ascii_uppercase().to_string(),
        Key::Named(n) => match n {
            Named::Enter => "Enter".into(),
            Named::Tab => "Tab".into(),
            Named::Backspace => "⌫".into(),
            Named::Escape => "Esc".into(),
            Named::Up => "↑".into(),
            Named::Down => "↓".into(),
            Named::Left => "←".into(),
            Named::Right => "→".into(),
            Named::Home => "Home".into(),
            Named::End => "End".into(),
            Named::PageUp => "PgUp".into(),
            Named::PageDown => "PgDn".into(),
            Named::Insert => "Ins".into(),
            Named::Delete => "Del".into(),
            Named::Space => "Space".into(),
            Named::F(n) => format!("F{}", n),
        },
    };
    let m = b.mods;
    if cfg!(target_os = "macos") {
        let mut s = String::new();
        if m.ctrl {
            s.push('⌃');
        }
        if m.alt {
            s.push('⌥');
        }
        if m.shift {
            s.push('⇧');
        }
        if m.sup {
            s.push('⌘');
        }
        s + &key
    } else {
        let mut parts = Vec::new();
        if m.ctrl {
            parts.push("Ctrl");
        }
        if m.alt {
            parts.push("Alt");
        }
        if m.shift {
            parts.push("Shift");
        }
        if m.sup {
            parts.push("Super");
        }
        parts.push(&key);
        parts.join("+")
    }
}

/// Encode a named key for the application.
pub fn encode_named(k: Named, m: Mods, app_cursor: bool) -> Vec<u8> {
    let mp = m.param();
    let esc_alt = |mut v: Vec<u8>| {
        if m.alt {
            v.insert(0, 0x1b);
        }
        v
    };
    let cursor = |c: u8| -> Vec<u8> {
        if mp > 1 {
            format!("\x1b[1;{}{}", mp, c as char).into_bytes()
        } else if app_cursor {
            vec![0x1b, b'O', c]
        } else {
            vec![0x1b, b'[', c]
        }
    };
    let tilde = |n: u8| -> Vec<u8> {
        if mp > 1 {
            format!("\x1b[{};{}~", n, mp).into_bytes()
        } else {
            format!("\x1b[{}~", n).into_bytes()
        }
    };
    match k {
        Named::Enter => esc_alt(vec![b'\r']),
        Named::Tab => {
            if m.shift {
                b"\x1b[Z".to_vec()
            } else {
                esc_alt(vec![b'\t'])
            }
        }
        Named::Backspace => {
            if m.ctrl {
                esc_alt(vec![0x08])
            } else {
                esc_alt(vec![0x7f])
            }
        }
        Named::Escape => esc_alt(vec![0x1b]),
        Named::Space => {
            if m.ctrl {
                vec![0]
            } else {
                esc_alt(vec![b' '])
            }
        }
        Named::Up => cursor(b'A'),
        Named::Down => cursor(b'B'),
        Named::Right => cursor(b'C'),
        Named::Left => cursor(b'D'),
        Named::Home => cursor(b'H'),
        Named::End => cursor(b'F'),
        Named::PageUp => tilde(5),
        Named::PageDown => tilde(6),
        Named::Insert => tilde(2),
        Named::Delete => tilde(3),
        Named::F(n @ 1..=4) => {
            let c = b"PQRS"[(n - 1) as usize];
            if mp > 1 {
                format!("\x1b[1;{}{}", mp, c as char).into_bytes()
            } else {
                vec![0x1b, b'O', c]
            }
        }
        Named::F(n) => {
            let code = match n {
                5 => 15,
                6 => 17,
                7 => 18,
                8 => 19,
                9 => 20,
                10 => 21,
                11 => 23,
                12 => 24,
                _ => return Vec::new(),
            };
            tilde(code)
        }
    }
}

/// Encode typed text, applying Ctrl and Alt.
pub fn encode_text(text: &str, base: Option<char>, m: Mods) -> Vec<u8> {
    let mut out = Vec::new();
    if m.ctrl {
        let c = base.unwrap_or_else(|| text.chars().next().unwrap_or('\0'));
        let b = match c {
            'a'..='z' => Some(c as u8 - b'a' + 1),
            'A'..='Z' => Some(c as u8 - b'A' + 1),
            '@' | ' ' | '2' => Some(0),
            '[' | '3' => Some(0x1b),
            '\\' | '4' => Some(0x1c),
            ']' | '5' => Some(0x1d),
            '^' | '6' => Some(0x1e),
            '_' | '-' | '7' => Some(0x1f),
            '8' | '?' => Some(0x7f),
            _ => None,
        };
        if let Some(b) = b {
            if m.alt {
                out.push(0x1b);
            }
            out.push(b);
            return out;
        }
    }
    if m.alt {
        out.push(0x1b);
        if let Some(b) = base {
            let mut tmp = [0u8; 4];
            let s = if m.shift { b.to_uppercase().next().unwrap_or(b) } else { b };
            out.extend_from_slice(s.encode_utf8(&mut tmp).as_bytes());
            return out;
        }
    }
    out.extend_from_slice(text.as_bytes());
    out
}

/// xterm mouse report. `button`: 0 left, 1 middle, 2 right, 3 release,
/// 64/65 wheel up/down; add 32 for motion.
pub fn encode_mouse(button: u8, col: usize, row: usize, pressed: bool, m: Mods, sgr: bool) -> Vec<u8> {
    let mut b = button as u32;
    if m.shift {
        b += 4;
    }
    if m.alt {
        b += 8;
    }
    if m.ctrl {
        b += 16;
    }
    if sgr {
        format!("\x1b[<{};{};{}{}", b, col + 1, row + 1, if pressed { 'M' } else { 'm' }).into_bytes()
    } else {
        let b = if pressed { b } else { 3 + (b & !3) };
        let enc = |v: usize| -> u8 { (32 + v.min(222) + 1) as u8 };
        vec![0x1b, b'[', b'M', (32 + b.min(223)) as u8, enc(col), enc(row)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_specs() {
        let b = parse_binding("super+shift+d", "split_vertical").unwrap();
        assert!(b.mods.sup && b.mods.shift && !b.mods.ctrl);
        assert_eq!(b.key, Key::Char('d'));
        let b = parse_binding("ctrl++", "font_bigger").unwrap();
        assert_eq!(b.key, Key::Char('+'));
        assert!(parse_binding("hyper+x", "copy").is_none());
        assert_eq!(Action::parse("tab_3"), Some(Action::Tab(3)));
    }

    #[test]
    fn encodes_keys() {
        let none = Mods::default();
        assert_eq!(encode_named(Named::Up, none, false), b"\x1b[A");
        assert_eq!(encode_named(Named::Up, none, true), b"\x1bOA");
        let ctrl = Mods { ctrl: true, ..none };
        assert_eq!(encode_named(Named::Right, ctrl, false), b"\x1b[1;5C");
        assert_eq!(encode_text("c", Some('c'), ctrl), vec![3]);
        let alt = Mods { alt: true, ..none };
        assert_eq!(encode_text("∫", Some('b'), alt), b"\x1bb");
        assert_eq!(encode_named(Named::F(5), none, false), b"\x1b[15~");
    }

    #[test]
    fn mouse_sgr() {
        assert_eq!(encode_mouse(0, 4, 2, true, Mods::default(), true), b"\x1b[<0;5;3M");
    }
}
