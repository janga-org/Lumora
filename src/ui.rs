//! Overlays drawn by Lumora itself, identical on macOS, Linux and the
//! framebuffer: pop-up menus, the preferences window, About and the manual.

use std::sync::Arc;


use crate::config::{Config, THEMES};
use crate::graphics::ImageData;
use crate::input::{self, Action, Key, Mods, Named};
use crate::mux::Rect;
use crate::scene::{alpha, mix, push_label, rgba, ui_units, ImageDraw, Layer, Palette};

use crate::i18n::{self, t, tf, Lang, LANGS};

pub const MANUAL_EN: &str = include_str!("../docs/MANUAL.md");
pub const MANUAL_ZH: &str = include_str!("../docs/MANUAL.zh.md");
pub const MANUAL_JA: &str = include_str!("../docs/MANUAL.ja.md");
pub const MANUAL_VI: &str = include_str!("../docs/MANUAL.vi.md");
pub const MANUAL_KO: &str = include_str!("../docs/MANUAL.ko.md");

fn manual_text(l: Lang) -> &'static str {
    match l {
        Lang::En => MANUAL_EN,
        Lang::Zh => MANUAL_ZH,
        Lang::Ja => MANUAL_JA,
        Lang::Vi => MANUAL_VI,
        Lang::Ko => MANUAL_KO,
    }
}
const ICON_PNG: &[u8] = include_bytes!("../packaging/icon.png");

/// Something a menu item or button asks the application to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Act(Action),
    CloseTab(usize),
    /// Merge tab `.0` into tab `.1` (side by side).
    MergeTabs(usize, usize),
    MoveTab(usize, usize),
    EditConfig,
    ReloadConfig,
    SaveConfig,
    ResetConfig,
    OpenLink(String),
    CopyLink(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apply {
    /// Colors changed.
    Colors,
    /// Font family / size / line height changed.
    Fonts,
    /// Padding changed.
    Layout,
    /// Takes effect immediately without redraw work (flags).
    Other,
    /// Takes effect after a restart.
    Restart,
    /// UI language changed (menus are rebuilt).
    Language,
    /// Keyboard shortcuts changed (bindings and menus are rebuilt).
    Keys,
}

pub enum UiResult {
    /// Not for the overlay (no overlay open).
    Ignored,
    /// Consumed; redraw.
    Handled,
    Cmd(Cmd),
    Changed(Apply),
}

pub struct MenuItem {
    pub label: String,
    pub shortcut: String,
    pub cmd: Option<Cmd>,
}

impl MenuItem {
    pub fn new(label: &str, shortcut: String, cmd: Cmd) -> MenuItem {
        MenuItem { label: label.into(), shortcut, cmd: Some(cmd) }
    }

    pub fn disabled(label: &str) -> MenuItem {
        MenuItem { label: label.into(), shortcut: String::new(), cmd: None }
    }

    pub fn sep() -> MenuItem {
        MenuItem { label: "-".into(), shortcut: String::new(), cmd: None }
    }

    fn is_sep(&self) -> bool {
        self.label == "-"
    }
}

pub struct Menu {
    pub x: i32,
    pub y: i32,
    pub items: Vec<MenuItem>,
    hover: Option<usize>,
    /// Pointer has moved since the menu opened (press-drag-release selects).
    moved: bool,
    opened_at: (i32, i32),
    /// First item shown when the menu is taller than the window.
    top: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Language,
    Theme,
    Font,
    FontSize,
    LineHeight,
    Padding,
    Cursor,
    Scrollback,
    BoldBright,
    CopySelect,
    Ligatures,
    OptionAlt,
    Renderer,
    Decorations,
    Shortcuts,
}

fn fields() -> Vec<Field> {
    use Field::*;
    let mut v = vec![Language, Theme, Font, FontSize, LineHeight, Padding, Cursor, Scrollback, BoldBright, CopySelect, Ligatures];
    if cfg!(target_os = "macos") {
        v.push(OptionAlt);
    }
    v.push(Renderer);
    v.push(Decorations);
    v.push(Shortcuts);
    v
}

pub struct Prefs {
    sel: usize,
    families: Vec<String>,
    /// Family in use when no font_family is configured.
    current: String,
    pub dirty: bool,
    pub status: String,
    hover: Option<(i32, i32)>,
    /// The keyboard shortcut page, when open.
    keys: Option<KeysPage>,
}

#[derive(Default)]
struct KeysPage {
    sel: usize,
    top: usize,
    /// Waiting for the new key of the selected action.
    capture: bool,
    /// Text of the selected function key being typed (escaped form).
    edit: Option<String>,
}

/// Function keys listed after the commands on the shortcut page.
const FKEYS: usize = 12;

fn keys_total() -> usize {
    Action::editable().len() + FKEYS
}

/// The function key shown on row `i`, if it is one.
fn row_fkey(i: usize) -> Option<u8> {
    let n = Action::editable().len();
    (i >= n).then(|| (i - n + 1) as u8)
}

fn fkey_name(n: u8) -> String {
    tf("{} key", &[&format!("F{}", n)])
}

fn fn_value(u: &input::FnUse) -> String {
    match u {
        input::FnUse::Pass => t("Sent to the program").into(),
        input::FnUse::Text(s) => tf("Types “{}”", &[&input::escape_text(s)]),
        input::FnUse::Run(a) => action_title(*a),
    }
}

/// Next choice for a function key: program · text · each command.
fn fn_cycle(cur: &input::FnUse, d: i32) -> input::FnUse {
    use input::FnUse;
    let acts = Action::editable();
    let n = acts.len() + 2;
    let at = match cur {
        FnUse::Pass => 0,
        FnUse::Text(_) => 1,
        FnUse::Run(a) => acts.iter().position(|x| x == a).map(|i| i + 2).unwrap_or(0),
    };
    match (at as i32 + d).rem_euclid(n as i32) as usize {
        0 => FnUse::Pass,
        1 => FnUse::Text(match cur {
            FnUse::Text(s) => s.clone(),
            _ => String::new(),
        }),
        i => FnUse::Run(acts[i - 2]),
    }
}

/// Step function key `n` through its choices; choosing text starts typing it.
fn fn_step(p: &mut Prefs, cfg: &mut Config, n: u8, d: i32) -> UiResult {
    let cur = input::fn_use(&input::bindings_quiet(&cfg.keys), n);
    let next = fn_cycle(&cur, d);
    let Some(kp) = &mut p.keys else { return UiResult::Handled };
    if let input::FnUse::Text(s) = &next {
        kp.edit = Some(input::escape_text(s));
    }
    p.status = match &next {
        input::FnUse::Pass => tf("{} now goes to the program", &[&fkey_name(n)]),
        input::FnUse::Text(_) => String::new(),
        input::FnUse::Run(a) => tf("{} now runs “{}”", &[&fkey_name(n), &action_title(*a)]),
    };
    input::set_fn_use(&mut cfg.keys, n, next);
    p.dirty = true;
    UiResult::Changed(Apply::Keys)
}

type KeysButtonRect = (Rect, KeysButton, &'static str);

#[derive(Clone, Copy, PartialEq)]
enum KeysButton {
    ResetAll,
    Back,
    Save,
}

/// Name of an action in the shortcut list.
pub fn action_title(a: Action) -> String {
    use Action::*;
    let en = match a {
        NewTab => "New Tab",
        CloseTab => "Close Tab",
        ClosePane => "Close Pane",
        NextTab => "Next Tab",
        PrevTab => "Previous Tab",
        Tab(n) => return tf("Go to Tab {}", &[&n]),
        SplitHorizontal => "Split Left/Right",
        SplitVertical => "Split Top/Bottom",
        NextPane => "Next Pane",
        PrevPane => "Previous Pane",
        FocusLeft => "Focus Pane on the Left",
        FocusRight => "Focus Pane on the Right",
        FocusUp => "Focus Pane Above",
        FocusDown => "Focus Pane Below",
        DetachPane => "Move Pane to New Tab",
        MergeTab => "Merge Tab with Neighbour",
        Copy => "Copy",
        Paste => "Paste",
        SelectAll => "Select All",
        Find => "Find…",
        ClearScrollback => "Clear Scrollback",
        ScrollPageUp => "Scroll a Page Up",
        ScrollPageDown => "Scroll a Page Down",
        FontBigger => "Bigger Text",
        FontSmaller => "Smaller Text",
        FontReset => "Actual Text Size",
        ToggleFullscreen => "Full Screen",
        Minimize => "Minimize",
        EditConfig => "Edit Configuration File",
        ReloadConfig => "Reload Configuration File",
        Preferences => "Preferences…",
        Manual => "Lumora Manual",
        About => "About Lumora",
        Menu => "Menu",
        Quit => "Quit Lumora",
        SendText | None => "None",
    };
    t(en).into()
}

pub struct About {
    pub info: Vec<(String, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Text,
    H1,
    H2,
    Code,
    Rule,
}

struct MLine {
    style: Style,
    /// (start in tenths of a cell, text, emphasized)
    segs: Vec<(i32, String, bool)>,
}

pub struct Manual {
    top: usize,
    lines: Vec<MLine>,
    cols: usize,
    lang: Lang,
}

pub enum Overlay {
    None,
    Menu(Menu),
    Prefs(Prefs),
    About(About),
    Manual(Manual),
}

#[derive(Clone, Copy, Default)]
struct Geo {
    w: i32,
    h: i32,
    cw: i32,
    ch: i32,
    sc: f32,
}

pub struct Ui {
    pub overlay: Overlay,
    geo: Geo,
    icon: Option<Arc<ImageData>>,
}

// ---- geometry helpers --------------------------------------------------------

fn text_w(s: &str, cw: i32) -> i32 {
    crate::scene::label_w(s, cw)
}

struct MenuGeo {
    rect: Rect,
    /// One per item; items scrolled out of view have zero height.
    rows: Vec<Rect>,
    /// Scroll arrows, when the menu does not fit.
    up: Option<Rect>,
    down: Option<Rect>,
    max_top: usize,
}

struct Dialog {
    rect: Rect,
    /// Title bar height.
    head: i32,
    close: Rect,
}

impl Ui {
    pub fn new() -> Ui {
        Ui { overlay: Overlay::None, geo: Geo::default(), icon: None }
    }

    pub fn is_open(&self) -> bool {
        !matches!(self.overlay, Overlay::None)
    }

    /// A text field is being edited: typed text goes to `text`.
    pub fn wants_text(&self) -> bool {
        matches!(&self.overlay, Overlay::Prefs(Prefs { keys: Some(KeysPage { edit: Some(_), .. }), .. }))
    }

    pub fn text(&mut self, s: &str) {
        if let Overlay::Prefs(Prefs { keys: Some(KeysPage { edit: Some(buf), .. }), .. }) = &mut self.overlay {
            buf.extend(s.chars().filter(|c| !c.is_control()));
        }
    }

    /// Waiting for a new shortcut: menu key equivalents must not swallow it.
    pub fn capturing_keys(&self) -> bool {
        matches!(&self.overlay, Overlay::Prefs(Prefs { keys: Some(KeysPage { capture: true, .. }), .. }))
    }

    pub fn set_geo(&mut self, w: i32, h: i32, cw: i32, ch: i32, sc: f32) {
        self.geo = Geo { w, h, cw: cw.max(1), ch: ch.max(1), sc };
        if let Overlay::Manual(m) = &mut self.overlay {
            let cols = Self::manual_cols(&self.geo);
            if cols != m.cols {
                let keep = m.top as f32 / m.lines.len().max(1) as f32;
                *m = Manual::new(cols, m.lang);
                m.top = (keep * m.lines.len() as f32) as usize;
            }
        }
    }

    pub fn close(&mut self) {
        self.overlay = Overlay::None;
    }

    pub fn open_menu(&mut self, x: i32, y: i32, items: Vec<MenuItem>) {
        self.overlay = Overlay::Menu(Menu { x, y, items, hover: None, moved: false, opened_at: (x, y), top: 0 });
    }

    pub fn open_prefs(&mut self, mut families: Vec<String>, current: &str) {
        if !current.is_empty() && !families.iter().any(|f| f == current) {
            families.insert(0, current.to_string());
        }
        self.overlay = Overlay::Prefs(Prefs { sel: 0, families, current: current.to_string(), dirty: false, status: String::new(), hover: None, keys: None });
    }

    pub fn open_about(&mut self, info: Vec<(String, String)>) {
        if self.icon.is_none() {
            self.icon = crate::graphics::decode(ICON_PNG);
        }
        self.overlay = Overlay::About(About { info });
    }

    pub fn open_manual(&mut self) {
        self.overlay = Overlay::Manual(Manual::new(Self::manual_cols(&self.geo), i18n::current()));
    }

    fn manual_cols(g: &Geo) -> usize {
        let d = Self::dialog_rect(g, 92, 1000);
        ((d.rect.w - 4 * g.cw) / g.cw).max(20) as usize
    }

    fn menu_geo(&self, m: &Menu) -> MenuGeo {
        let g = self.geo;
        let item_h = g.ch + (10.0 * g.sc) as i32;
        let sep_h = (9.0 * g.sc) as i32;
        let pad = (6.0 * g.sc) as i32;
        let lw = m.items.iter().map(|i| text_w(&i.label, g.cw)).max().unwrap_or(0);
        let sw = m.items.iter().map(|i| text_w(&i.shortcut, g.cw)).max().unwrap_or(0);
        let w = lw + sw + g.cw * 6 + pad * 2;
        let heights: Vec<i32> = m.items.iter().map(|i| if i.is_sep() { sep_h } else { item_h }).collect();
        let h: i32 = heights.iter().sum::<i32>() + pad * 2;
        let x = m.x.min(g.w - w - 2).max(2);
        let avail = g.h - 4;
        if h <= avail {
            let y = if m.y + h > g.h { (m.y - h).max(2) } else { m.y };
            let mut rows = Vec::new();
            let mut cy = y + pad;
            for ih in heights {
                rows.push(Rect { x: x + pad, y: cy, w: w - pad * 2, h: ih });
                cy += ih;
            }
            return MenuGeo { rect: Rect { x, y, w, h }, rows, up: None, down: None, max_top: 0 };
        }
        // taller than the window: fill the height, scroll between two arrows
        let arrow_h = item_h;
        let y = 2;
        let inner = avail - pad * 2 - arrow_h * 2;
        let mut max_top = heights.len();
        let mut acc = 0;
        while max_top > 0 && acc + heights[max_top - 1] <= inner {
            max_top -= 1;
            acc += heights[max_top];
        }
        let top = m.top.min(max_top);
        let mut rows = Vec::new();
        let mut cy = y + pad + arrow_h;
        let mut more = false;
        for (i, ih) in heights.iter().enumerate() {
            if i < top || more || cy + ih > y + pad + arrow_h + inner {
                more |= i >= top;
                rows.push(Rect { x: x + pad, y: cy, w: w - pad * 2, h: 0 });
                continue;
            }
            rows.push(Rect { x: x + pad, y: cy, w: w - pad * 2, h: *ih });
            cy += ih;
        }
        let up = Rect { x: x + pad, y: y + pad, w: w - pad * 2, h: arrow_h };
        let down = Rect { x: x + pad, y: y + avail - pad - arrow_h, w: w - pad * 2, h: arrow_h };
        MenuGeo { rect: Rect { x, y, w, h: avail }, rows, up: Some(up), down: Some(down), max_top }
    }

    fn menu_scroll(&mut self, d: isize) {
        let max = if let Overlay::Menu(m) = &self.overlay { self.menu_geo(m).max_top } else { return };
        if let Overlay::Menu(m) = &mut self.overlay {
            m.top = (m.top as isize + d).clamp(0, max as isize) as usize;
        }
    }

    /// Scroll so the keyboard-selected item is in view.
    fn menu_reveal(&mut self) {
        for _ in 0..200 {
            let Overlay::Menu(m) = &self.overlay else { return };
            let Some(h) = m.hover else { return };
            let geo = self.menu_geo(m);
            let d = if h < m.top.min(geo.max_top) {
                -1
            } else if geo.rows[h].h == 0 && m.top < geo.max_top {
                1
            } else {
                return;
            };
            self.menu_scroll(d);
        }
    }

    /// Centered dialog `cols` cells wide (at most), `want_h` px high (at most).
    fn dialog_rect(g: &Geo, cols: i32, want_h: i32) -> Dialog {
        let margin = (24.0 * g.sc) as i32;
        let w = (cols * g.cw).min(g.w - margin * 2).max(g.cw * 20);
        let head = g.ch * 2 + (8.0 * g.sc) as i32;
        let h = want_h.min(g.h - margin * 2).max(head + g.ch * 3);
        let rect = Rect { x: (g.w - w) / 2, y: (g.h - h) / 2, w, h };
        let s = g.ch + (6.0 * g.sc) as i32;
        let close = Rect { x: rect.x + rect.w - s - (10.0 * g.sc) as i32, y: rect.y + (head - s) / 2, w: s, h: s };
        Dialog { rect, head, close }
    }

    fn prefs_layout(&self) -> (Dialog, Vec<Rect>, Vec<(Rect, Cmd, &'static str)>) {
        let g = self.geo;
        let n = fields().len() as i32;
        let row_h0 = (g.ch as f32 * 1.85) as i32;
        let foot = g.ch * 3;
        let probe = Self::dialog_rect(&g, 66, 0);
        let want = probe.head + row_h0 * n + foot + g.ch;
        let d = Self::dialog_rect(&g, 66, want);
        let row_h = ((d.rect.h - d.head - foot - g.ch) / n).min(row_h0).max(g.ch + 2);
        let mut rows = Vec::new();
        let mut y = d.rect.y + d.head + g.ch / 2;
        for _ in 0..n {
            rows.push(Rect { x: d.rect.x + g.cw * 2, y, w: d.rect.w - g.cw * 4, h: row_h });
            y += row_h;
        }
        let by = d.rect.y + d.rect.h - foot + g.ch / 2;
        let bh = g.ch * 2;
        let labels: [(&str, Cmd); 4] = [(t("Edit Config File"), Cmd::EditConfig), (t("Defaults"), Cmd::ResetConfig), (t("Close"), Cmd::Act(Action::None)), (t("Save"), Cmd::SaveConfig)];
        let mut buttons = Vec::new();
        let mut x = d.rect.x + g.cw * 2;
        for (i, (l, c)) in labels.into_iter().enumerate() {
            let bw = text_w(l, g.cw) + g.cw * 3;
            if i == 2 {
                // right-aligned group: [닫기] [저장]
                let save_w = text_w(t("Save"), g.cw) + g.cw * 3;
                x = d.rect.x + d.rect.w - g.cw * 2 - save_w - g.cw - bw;
            }
            buttons.push((Rect { x, y: by, w: bw, h: bh }, c, l));
            x += bw + g.cw;
        }
        (d, rows, buttons)
    }

    /// Shortcut page: the dialog, visible list rows (with their action index) and buttons.
    fn keys_layout(&self, top: usize) -> (Dialog, Vec<(Rect, usize)>, Vec<KeysButtonRect>) {
        let (d, _, _) = self.prefs_layout();
        let g = self.geo;
        let foot = g.ch * 3;
        let row_h = (g.ch as f32 * 1.45) as i32;
        let body_top = d.rect.y + d.head + g.ch / 2;
        let body_h = d.rect.h - d.head - foot - g.ch - g.ch / 2;
        let vis = (body_h / row_h).max(1) as usize;
        let n = keys_total();
        let rows = (top..n.min(top + vis))
            .enumerate()
            .map(|(i, a)| (Rect { x: d.rect.x + g.cw * 2, y: body_top + i as i32 * row_h, w: d.rect.w - g.cw * 4, h: row_h }, a))
            .collect();
        let by = d.rect.y + d.rect.h - foot + g.ch / 2;
        let bh = g.ch * 2;
        let bw = |l: &str| text_w(l, g.cw) + g.cw * 3;
        let (reset, back, save) = (t("Reset All"), t("Back"), t("Save"));
        let save_r = Rect { x: d.rect.x + d.rect.w - g.cw * 2 - bw(save), y: by, w: bw(save), h: bh };
        let back_r = Rect { x: save_r.x - g.cw - bw(back), y: by, w: bw(back), h: bh };
        let reset_r = Rect { x: d.rect.x + g.cw * 2, y: by, w: bw(reset), h: bh };
        (d, rows, vec![(reset_r, KeysButton::ResetAll, reset), (back_r, KeysButton::Back, back), (save_r, KeysButton::Save, save)])
    }

    fn keys_visible(&self) -> usize {
        self.keys_layout(0).1.len().max(1)
    }

    /// Value box of a preferences row and its "‹" / "›" (or "−" / "+") hot spots.
    fn value_box(&self, row: Rect) -> (Rect, Rect, Rect) {
        let g = self.geo;
        let bw = (g.cw * 30).min(row.w / 2 + g.cw * 4);
        let b = Rect { x: row.x + row.w - bw, y: row.y + (row.h - (g.ch + 8)) / 2, w: bw, h: g.ch + 8 };
        let s = g.cw * 3;
        (b, Rect { w: s, ..b }, Rect { x: b.x + b.w - s, w: s, ..b })
    }

    fn about_layout(&self) -> (Dialog, Rect, Rect) {
        let g = self.geo;
        let n = match &self.overlay {
            Overlay::About(a) => a.info.len() as i32,
            _ => 0,
        };
        let icon = g.ch * 5;
        let want = g.ch * 2 + icon + g.ch * 5 + n * (g.ch + 6) + g.ch * 5;
        let d = Self::dialog_rect(&g, 64, want);
        let bh = g.ch * 2;
        let by = d.rect.y + d.rect.h - bh - g.ch;
        let mw = text_w(t("View Manual"), g.cw) + g.cw * 3;
        let manual = Rect { x: d.rect.x + d.rect.w / 2 - mw - g.cw / 2, y: by, w: mw, h: bh };
        let cw = text_w(t("Close"), g.cw) + g.cw * 3;
        let close = Rect { x: d.rect.x + d.rect.w / 2 + g.cw / 2, y: by, w: cw, h: bh };
        (d, manual, close)
    }

    fn manual_layout(&self) -> (Dialog, Rect) {
        let g = self.geo;
        let d = Self::dialog_rect(&g, 92, 100_000);
        let body = Rect { x: d.rect.x + g.cw * 2, y: d.rect.y + d.head, w: d.rect.w - g.cw * 4, h: d.rect.h - d.head - g.ch };
        (d, body)
    }

    // ---- events --------------------------------------------------------------

    pub fn mouse_move(&mut self, x: i32, y: i32) -> bool {
        match &mut self.overlay {
            Overlay::Menu(_) => {
                let Overlay::Menu(m) = &self.overlay else { unreachable!() };
                let geo = self.menu_geo(m);
                let hit = geo.rows.iter().position(|r| r.contains(x, y)).filter(|&i| m.items[i].cmd.is_some());
                let Overlay::Menu(m) = &mut self.overlay else { unreachable!() };
                if (x - m.opened_at.0).abs() > 4 || (y - m.opened_at.1).abs() > 4 {
                    m.moved = true;
                }
                let changed = hit != m.hover;
                m.hover = hit;
                changed
            }
            Overlay::Prefs(p) => {
                p.hover = Some((x, y));
                true
            }
            Overlay::None => false,
            _ => true,
        }
    }

    pub fn mouse_down(&mut self, x: i32, y: i32, right: bool, cfg: &mut Config) -> UiResult {
        match &self.overlay {
            Overlay::None => UiResult::Ignored,
            Overlay::Menu(m) => {
                let geo = self.menu_geo(m);
                if !geo.rect.contains(x, y) {
                    self.close();
                    return UiResult::Handled;
                }
                if geo.up.map(|r| r.contains(x, y)).unwrap_or(false) {
                    self.menu_scroll(-3);
                    return UiResult::Handled;
                }
                if geo.down.map(|r| r.contains(x, y)).unwrap_or(false) {
                    self.menu_scroll(3);
                    return UiResult::Handled;
                }
                match geo.rows.iter().position(|r| r.contains(x, y)).and_then(|i| m.items[i].cmd.clone()) {
                    Some(c) if !right => {
                        self.close();
                        UiResult::Cmd(c)
                    }
                    _ => UiResult::Handled,
                }
            }
            Overlay::Prefs(_) => self.prefs_click(x, y, cfg),
            Overlay::About(_) => {
                let (d, manual, close) = self.about_layout();
                if manual.contains(x, y) {
                    self.open_manual();
                } else if close.contains(x, y) || d.close.contains(x, y) || !d.rect.contains(x, y) {
                    self.close();
                }
                UiResult::Handled
            }
            Overlay::Manual(_) => {
                let (d, _) = self.manual_layout();
                if d.close.contains(x, y) || !d.rect.contains(x, y) {
                    self.close();
                }
                UiResult::Handled
            }
        }
    }

    pub fn mouse_up(&mut self, x: i32, y: i32) -> UiResult {
        // press on a menu button, drag to an item, release: select it
        if let Overlay::Menu(m) = &self.overlay {
            if m.moved {
                let geo = self.menu_geo(m);
                if let Some(c) = geo.rows.iter().position(|r| r.contains(x, y)).and_then(|i| m.items[i].cmd.clone()) {
                    self.close();
                    return UiResult::Cmd(c);
                }
            }
            return UiResult::Handled;
        }
        if self.is_open() {
            UiResult::Handled
        } else {
            UiResult::Ignored
        }
    }

    pub fn wheel(&mut self, lines: isize) -> bool {
        if matches!(self.overlay, Overlay::Menu(_)) {
            self.menu_scroll(-lines);
            return true;
        }
        let rows = self.geo_rows();
        let self_vis = self.keys_visible();
        match &mut self.overlay {
            Overlay::Manual(m) => {
                m.scroll(-lines, rows);
                true
            }
            Overlay::Prefs(Prefs { keys: Some(kp), .. }) => {
                let max = keys_total().saturating_sub(self_vis) as isize;
                kp.top = (kp.top as isize - lines).clamp(0, max) as usize;
                true
            }
            Overlay::None => false,
            _ => true,
        }
    }

    fn geo_rows(&self) -> usize {
        let (_, body) = self.manual_layout();
        (body.h / self.geo.ch).max(1) as usize
    }

    pub fn key(&mut self, k: &Key, mods: Mods, cfg: &mut Config) -> UiResult {
        let rows = self.geo_rows();
        let vis = self.keys_visible();
        match &mut self.overlay {
            Overlay::None => UiResult::Ignored,
            Overlay::Menu(m) => {
                let n = m.items.len();
                let step = |from: Option<usize>, d: isize, m: &Menu| -> Option<usize> {
                    let mut i = from.map(|i| i as isize).unwrap_or(if d > 0 { -1 } else { n as isize });
                    for _ in 0..n {
                        i = (i + d).rem_euclid(n as isize);
                        if m.items[i as usize].cmd.is_some() {
                            return Some(i as usize);
                        }
                    }
                    None
                };
                match k {
                    Key::Named(Named::Escape) => self.close(),
                    Key::Named(Named::Down) => {
                        m.hover = step(m.hover, 1, m);
                        self.menu_reveal();
                    }
                    Key::Named(Named::Up) => {
                        m.hover = step(m.hover, -1, m);
                        self.menu_reveal();
                    }
                    Key::Named(Named::Enter) | Key::Named(Named::Space) => {
                        if let Some(c) = m.hover.and_then(|i| m.items[i].cmd.clone()) {
                            self.close();
                            return UiResult::Cmd(c);
                        }
                    }
                    _ => {}
                }
                UiResult::Handled
            }
            Overlay::Prefs(p) if p.keys.is_some() => keys_key(p, k, mods, cfg, vis),
            Overlay::Prefs(p) => {
                let f = fields();
                match k {
                    Key::Named(Named::Escape) => self.close(),
                    Key::Named(Named::Enter | Named::Space | Named::Right) if f[p.sel] == Field::Shortcuts => {
                        p.keys = Some(KeysPage::default());
                        p.status.clear();
                    }
                    Key::Named(Named::Down) => p.sel = (p.sel + 1) % f.len(),
                    Key::Named(Named::Up) => p.sel = (p.sel + f.len() - 1) % f.len(),
                    Key::Named(Named::Left) | Key::Named(Named::Right) | Key::Named(Named::Enter) | Key::Named(Named::Space) => {
                        let d = if matches!(k, Key::Named(Named::Left)) { -1 } else { 1 };
                        let field = f[p.sel];
                        let a = change(cfg, field, d, &p.families);
                        p.dirty = true;
                        p.status.clear();
                        return UiResult::Changed(a);
                    }
                    Key::Named(Named::PageUp | Named::PageDown) if cfg!(target_os = "linux") && f[p.sel] == Field::Font => {
                        let d = if matches!(k, Key::Named(Named::PageUp)) { -20 } else { 20 };
                        let a = change(cfg, Field::Font, d, &p.families);
                        p.dirty = true;
                        p.status.clear();
                        return UiResult::Changed(a);
                    }
                    Key::Char('s') => return UiResult::Cmd(Cmd::SaveConfig),
                    _ => {}
                }
                UiResult::Handled
            }
            Overlay::About(_) => {
                match k {
                    Key::Char('m') | Key::Named(Named::F(1)) => self.open_manual(),
                    _ => self.close(),
                }
                UiResult::Handled
            }
            Overlay::Manual(m) => {
                let page = rows.saturating_sub(1).max(1) as isize;
                match k {
                    Key::Named(Named::Escape) | Key::Char('q') => self.close(),
                    Key::Named(Named::Down) | Key::Char('j') | Key::Named(Named::Enter) => m.scroll(1, rows),
                    Key::Named(Named::Up) | Key::Char('k') => m.scroll(-1, rows),
                    Key::Named(Named::PageDown) | Key::Named(Named::Space) | Key::Char('f') => m.scroll(page, rows),
                    Key::Named(Named::PageUp) | Key::Char('b') => m.scroll(-page, rows),
                    Key::Named(Named::Home) | Key::Char('g') => m.top = 0,
                    Key::Named(Named::End) => m.scroll(isize::MAX / 2, rows),
                    Key::Char('l') => {
                        let i = LANGS.iter().position(|x| x.0 == m.lang).unwrap_or(0);
                        *m = Manual::new(m.cols, LANGS[(i + 1) % LANGS.len()].0);
                    }
                    _ => {}
                }
                UiResult::Handled
            }
        }
    }

    pub fn set_status(&mut self, s: String, saved: bool) {
        if let Overlay::Prefs(p) = &mut self.overlay {
            p.status = s;
            if saved {
                p.dirty = false;
            }
        }
    }

    fn prefs_click(&mut self, x: i32, y: i32, cfg: &mut Config) -> UiResult {
        if let Overlay::Prefs(Prefs { keys: Some(kp), .. }) = &self.overlay {
            return self.keys_click(x, y, kp.top, cfg);
        }
        let (d, rows, buttons) = self.prefs_layout();
        if d.close.contains(x, y) || !d.rect.contains(x, y) {
            self.close();
            return UiResult::Handled;
        }
        for (r, c, _) in &buttons {
            if r.contains(x, y) {
                if *c == Cmd::Act(Action::None) {
                    self.close();
                    return UiResult::Handled;
                }
                return UiResult::Cmd(c.clone());
            }
        }
        let f = fields();
        for (i, r) in rows.iter().enumerate() {
            if !r.contains(x, y) {
                continue;
            }
            let (b, dec, _) = self.value_box(*r);
            let Overlay::Prefs(p) = &mut self.overlay else { unreachable!() };
            p.sel = i;
            if f[i] == Field::Shortcuts {
                p.keys = Some(KeysPage::default());
                p.status.clear();
                return UiResult::Handled;
            }
            if !b.contains(x, y) && !is_toggle(f[i]) {
                return UiResult::Handled;
            }
            let delta = if dec.contains(x, y) && !is_toggle(f[i]) { -1 } else { 1 };
            let a = change(cfg, f[i], delta, &p.families);
            p.dirty = true;
            p.status.clear();
            return UiResult::Changed(a);
        }
        UiResult::Handled
    }

    fn keys_click(&mut self, x: i32, y: i32, top: usize, cfg: &mut Config) -> UiResult {
        let (d, rows, buttons) = self.keys_layout(top);
        let Overlay::Prefs(p) = &mut self.overlay else { unreachable!() };
        if d.close.contains(x, y) || !d.rect.contains(x, y) {
            self.close();
            return UiResult::Handled;
        }
        let Some(kp) = &mut p.keys else { unreachable!() };
        for (r, b, _) in &buttons {
            if r.contains(x, y) {
                match b {
                    KeysButton::Back => p.keys = None,
                    KeysButton::Save => return UiResult::Cmd(Cmd::SaveConfig),
                    KeysButton::ResetAll => {
                        cfg.keys.clear();
                        kp.capture = false;
                        kp.edit = None;
                        p.dirty = true;
                        p.status = t("All shortcuts are back to their defaults").into();
                        return UiResult::Changed(Apply::Keys);
                    }
                }
                return UiResult::Handled;
            }
        }
        if let Some((r, i)) = rows.iter().find(|(r, _)| r.contains(x, y)) {
            let was = kp.sel == *i;
            kp.sel = *i;
            kp.capture = false;
            kp.edit = None;
            p.status.clear();
            match row_fkey(*i) {
                Some(n) => {
                    let (dec, inc) = fn_arrows(*r, self.geo.cw);
                    if dec.contains(x, y) {
                        return fn_step(p, cfg, n, -1);
                    } else if inc.contains(x, y) {
                        return fn_step(p, cfg, n, 1);
                    } else if was {
                        let cur = input::fn_use(&input::bindings_quiet(&cfg.keys), n);
                        kp.edit = Some(match cur {
                            input::FnUse::Text(s) => input::escape_text(&s),
                            _ => String::new(),
                        });
                    }
                }
                None => kp.capture = true,
            }
        }
        UiResult::Handled
    }

    // ---- drawing ---------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn draw_keys(&self, l: &mut Layer, p: &Prefs, kp: &KeysPage, pal: &Palette, cfg: &Config, panel: [u8; 3], border: [u8; 3], r: f32) {
        let g = self.geo;
        let dim = pal.tab_inactive_text;
        dim_backdrop(l, &g, pal);
        let (d, rows, buttons) = self.keys_layout(kp.top);
        dialog_frame(l, &d, &g, pal, panel, border, r, t("Keyboard Shortcuts"));
        let acts = Action::editable();
        let bindings = input::bindings_quiet(&cfg.keys);
        let hov = |rc: Rect| p.hover.map(|(x, y)| rc.contains(x, y)).unwrap_or(false);
        for (row, i) in &rows {
            let ty = row.y + (row.h - g.ch) / 2;
            let sel = kp.sel == *i;
            if sel {
                l.quad(*row, rgba(mix(panel, pal.fg, 0.06)), 6.0 * g.sc);
                l.quad(Rect { x: row.x, y: row.y + row.h / 4, w: (3.0 * g.sc) as i32, h: row.h / 2 }, rgba(pal.cursor), 1.5 * g.sc);
            } else if hov(*row) {
                l.quad(*row, rgba(mix(panel, pal.fg, 0.03)), 6.0 * g.sc);
            }
            if let Some(n) = row_fkey(*i) {
                if n == 1 {
                    l.quad(Rect { x: row.x, y: row.y - 1, w: row.w, h: 1 }, rgba(border), 0.0);
                }
                let name = fkey_name(n);
                push_label(l, &name, row.x + g.cw, ty, g.cw, 34, rgba(pal.fg), false);
                let (dec, inc) = fn_arrows(*row, g.cw);
                let (text, color) = match (&kp.edit, sel) {
                    (Some(buf), true) => (format!("{}▏", buf), pal.cursor),
                    _ => {
                        let u = input::fn_use(&bindings, n);
                        let c = if u == input::FnUse::Pass { dim } else { pal.fg };
                        (fn_value(&u), c)
                    }
                };
                let max = ((inc.x - dec.x - dec.w) / g.cw - 1).max(4);
                let w = text_w(&text, g.cw).min(max * g.cw);
                push_label(l, &text, dec.x + dec.w + (inc.x - dec.x - dec.w - w) / 2, ty, g.cw, max as usize, rgba(color), sel && kp.edit.is_some());
                for (hs, ch) in [(dec, "‹"), (inc, "›")] {
                    let c = if hov(hs) { pal.fg } else { dim };
                    push_label(l, ch, hs.x + (hs.w - text_w(ch, g.cw)) / 2, ty, g.cw, 2, rgba(c), true);
                }
                continue;
            }
            let name = action_title(acts[*i]);
            push_label(l, &name, row.x + g.cw, ty, g.cw, 34, rgba(pal.fg), false);
            let (text, color, bold) = if sel && kp.capture {
                (t("Press the new shortcut…").to_string(), pal.cursor, true)
            } else {
                let v = input::shortcut_labels(&bindings, acts[*i]);
                if v.is_empty() { (t("None").to_string(), dim, false) } else { (v.join("   "), pal.fg, false) }
            };
            let max = ((row.w - text_w(&name, g.cw).min(34 * g.cw)) / g.cw - 4).max(4);
            let w = text_w(&text, g.cw).min(max * g.cw);
            push_label(l, &text, row.x + row.w - g.cw - w, ty, g.cw, max as usize, rgba(color), bold);
        }
        // scroll position
        let n = keys_total();
        if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
            if rows.len() < n {
                let track = Rect { x: d.rect.x + d.rect.w - g.cw, y: first.0.y, w: (3.0 * g.sc) as i32, h: last.0.y + last.0.h - first.0.y };
                let h = (track.h * rows.len() as i32 / n as i32).max(g.ch);
                let y = track.y + (track.h - h) * kp.top as i32 / (n - rows.len()).max(1) as i32;
                l.quad(Rect { y, h, ..track }, alpha(pal.fg, 60), 1.5 * g.sc);
            }
        }
        for (b, kind, label) in &buttons {
            let primary = *kind == KeysButton::Save;
            let fill = if primary && p.dirty { pal.cursor } else if hov(*b) { mix(panel, pal.fg, 0.14) } else { mix(panel, pal.fg, 0.07) };
            l.quad(*b, rgba(fill), 7.0 * g.sc);
            if !(primary && p.dirty) {
                outline(l, *b, rgba(border), 7.0 * g.sc);
            }
            let tc = if primary && p.dirty { pal.bg } else { pal.fg };
            push_label(l, label, b.x + (b.w - text_w(label, g.cw)) / 2, b.y + (b.h - g.ch) / 2, g.cw, 20, rgba(tc), primary);
        }
        let status = if kp.edit.is_some() {
            t("Type the text (\\n = Enter) · Enter saves · Esc cancels").into()
        } else if !p.status.is_empty() {
            p.status.clone()
        } else if row_fkey(kp.sel).is_some() {
            t("←→ choose · Enter type text · Del to program · R default · Esc back").into()
        } else if kp.capture {
            t("Press the keys to use · Esc cancels").into()
        } else {
            t("↑↓ move · Enter change · Del remove · R default · Esc back").into()
        };
        let sy = d.rect.y + d.rect.h - g.ch * 3 - g.ch / 2;
        push_label(l, &status, d.rect.x + g.cw * 2, sy, g.cw, ((d.rect.w - g.cw * 4) / g.cw) as usize, rgba(dim), false);
    }

    pub fn draw(&self, pal: &Palette, cfg: &Config) -> Option<Layer> {
        let g = self.geo;
        let mut l = Layer::default();
        let panel = mix(pal.bg, pal.fg, 0.07);
        let border = mix(pal.bg, pal.fg, 0.22);
        let dim = pal.tab_inactive_text;
        let r = 10.0 * g.sc;
        match &self.overlay {
            Overlay::None => return None,
            Overlay::Menu(m) => {
                let geo = self.menu_geo(m);
                shadowed_panel(&mut l, geo.rect, panel, border, 8.0 * g.sc, g.sc);
                let top = m.top.min(geo.max_top);
                for (r, ch, on) in [(geo.up, "▲", top > 0), (geo.down, "▼", top < geo.max_top)] {
                    if let Some(r) = r {
                        let c = if on { pal.fg } else { mix(panel, dim, 0.35) };
                        push_label(&mut l, ch, r.x + (r.w - text_w(ch, g.cw)) / 2, r.y + (r.h - g.ch) / 2, g.cw, 2, rgba(c), false);
                    }
                }
                for (i, (it, row)) in m.items.iter().zip(&geo.rows).enumerate() {
                    if row.h == 0 {
                        continue;
                    }
                    if it.is_sep() {
                        l.quad(Rect { x: row.x + g.cw / 2, y: row.y + row.h / 2, w: row.w - g.cw, h: 1 }, rgba(border), 0.0);
                        continue;
                    }
                    let enabled = it.cmd.is_some();
                    let hot = m.hover == Some(i);
                    if hot {
                        l.quad(*row, rgba(mix(panel, pal.cursor, 0.85)), 5.0 * g.sc);
                    }
                    let c = if hot { pal.bg } else if enabled { pal.fg } else { dim };
                    let ty = row.y + (row.h - g.ch) / 2;
                    push_label(&mut l, &it.label, row.x + g.cw, ty, g.cw, 200, rgba(c), false);
                    if !it.shortcut.is_empty() {
                        let sw = text_w(&it.shortcut, g.cw);
                        push_label(&mut l, &it.shortcut, row.x + row.w - g.cw - sw, ty, g.cw, 200, rgba(if hot { pal.bg } else { dim }), false);
                    }
                }
            }
            Overlay::Prefs(Prefs { keys: Some(kp), .. }) => {
                let Overlay::Prefs(p) = &self.overlay else { unreachable!() };
                self.draw_keys(&mut l, p, kp, pal, cfg, panel, border, r);
            }
            Overlay::Prefs(p) => {
                dim_backdrop(&mut l, &g, pal);
                let (d, rows, buttons) = self.prefs_layout();
                dialog_frame(&mut l, &d, &g, pal, panel, border, r, t("Preferences"));
                let f = fields();
                for (i, (field, row)) in f.iter().zip(&rows).enumerate() {
                    let ty = row.y + (row.h - g.ch) / 2;
                    if p.sel == i {
                        l.quad(*row, rgba(mix(panel, pal.fg, 0.06)), 6.0 * g.sc);
                        l.quad(Rect { x: row.x, y: row.y + row.h / 4, w: (3.0 * g.sc) as i32, h: row.h / 2 }, rgba(pal.cursor), 1.5 * g.sc);
                    }
                    push_label(&mut l, t(label(*field)), row.x + g.cw, ty, g.cw, 40, rgba(pal.fg), false);
                    let (b, dec, inc) = self.value_box(*row);
                    if is_toggle(*field) {
                        let on = toggle_on(cfg, *field);
                        let sw = Rect { x: b.x + b.w - g.cw * 5, y: b.y + (b.h - g.ch) / 2 + 1, w: g.cw * 4, h: g.ch - 2 };
                        l.quad(sw, rgba(if on { pal.cursor } else { border }), sw.h as f32 / 2.0);
                        let k = sw.h - (4.0 * g.sc) as i32;
                        let kx = if on { sw.x + sw.w - k - (2.0 * g.sc) as i32 } else { sw.x + (2.0 * g.sc) as i32 };
                        l.top_quad(Rect { x: kx, y: sw.y + (sw.h - k) / 2, w: k, h: k }, rgba(if on { pal.bg } else { pal.fg }), k as f32 / 2.0);
                        let s = if on { t("On") } else { t("Off") };
                        push_label(&mut l, s, sw.x - g.cw - text_w(s, g.cw), ty, g.cw, 12, rgba(dim), false);
                        continue;
                    }
                    let hov = |r: Rect| p.hover.map(|(x, y)| r.contains(x, y)).unwrap_or(false);
                    l.quad(b, rgba(mix(pal.bg, pal.fg, 0.03)), 6.0 * g.sc);
                    outline(&mut l, b, rgba(border), 6.0 * g.sc);
                    let numeric = matches!(field, Field::FontSize | Field::LineHeight | Field::Padding);
                    let (a, z) = if numeric { ("−", "+") } else { ("‹", "›") };
                    let arrows: &[(Rect, &str)] = if *field == Field::Shortcuts { &[(inc, z)] } else { &[(dec, a), (inc, z)] };
                    for &(hs, s) in arrows {
                        if hov(hs) {
                            l.quad(hs, alpha(pal.fg, 30), 6.0 * g.sc);
                        }
                        push_label(&mut l, s, hs.x + g.cw, ty, g.cw, 2, rgba(pal.cursor), true);
                    }
                    let mut v = value(cfg, *field, &p.families);
                    if *field == Field::Font && cfg.font_family.is_empty() {
                        v = tf("{} (auto)", &[&p.current]);
                    }
                    let max = ((b.w - g.cw * 7) / g.cw).max(1) as usize;
                    let vw = text_w(&v, g.cw).min(max as i32 * g.cw);
                    push_label(&mut l, &v, b.x + (b.w - vw) / 2, ty, g.cw, max, rgba(pal.fg), false);
                    if matches!(field, Field::Renderer | Field::Decorations) {
                        let note = t("after restart");
                        let nx = b.x - g.cw - text_w(note, g.cw);
                        // only when it fits between the label and the value box
                        if nx > row.x + g.cw * 2 + text_w(t(label(*field)), g.cw) {
                            push_label(&mut l, note, nx, ty, g.cw, 24, rgba(dim), false);
                        }
                    }
                }
                for (b, c, t) in &buttons {
                    let primary = *c == Cmd::SaveConfig;
                    let hov = p.hover.map(|(x, y)| b.contains(x, y)).unwrap_or(false);
                    let fill = if primary && p.dirty { pal.cursor } else if hov { mix(panel, pal.fg, 0.14) } else { mix(panel, pal.fg, 0.07) };
                    l.quad(*b, rgba(fill), 7.0 * g.sc);
                    if !(primary && p.dirty) {
                        outline(&mut l, *b, rgba(border), 7.0 * g.sc);
                    }
                    let tc = if primary && p.dirty { pal.bg } else { pal.fg };
                    push_label(&mut l, t, b.x + (b.w - text_w(t, g.cw)) / 2, b.y + (b.h - g.ch) / 2, g.cw, 20, rgba(tc), primary);
                }
                let status = if !p.status.is_empty() {
                    p.status.clone()
                } else if p.dirty {
                    t("Changes apply at once · Save keeps them").into()
                } else {
                    t("↑↓ move · ←→ change · S save · Esc close").into()
                };
                let sy = d.rect.y + d.rect.h - g.ch * 3 - g.ch / 2;
                push_label(&mut l, &status, d.rect.x + g.cw * 2, sy, g.cw, ((d.rect.w - g.cw * 4) / g.cw) as usize, rgba(dim), false);
            }
            Overlay::About(a) => {
                dim_backdrop(&mut l, &g, pal);
                let (d, manual, close) = self.about_layout();
                dialog_frame(&mut l, &d, &g, pal, panel, border, r, t("About Lumora"));
                let icon = g.ch * 5;
                let mut y = d.rect.y + d.head + g.ch / 2;
                if let Some(img) = &self.icon {
                    l.images.push(ImageDraw { img: img.clone(), x: d.rect.x + (d.rect.w - icon) / 2, y, w: icon, h: icon, clip: d.rect });
                }
                y += icon + g.ch / 2;
                let center = |l: &mut Layer, s: &str, y: i32, c: [u8; 3], bold: bool| {
                    push_label(l, s, d.rect.x + (d.rect.w - text_w(s, g.cw)) / 2, y, g.cw, 200, rgba(c), bold);
                };
                center(&mut l, "Lumora", y, pal.fg, true);
                y += g.ch + 4;
                center(&mut l, &tf("Version {}", &[&env!("CARGO_PKG_VERSION")]), y, dim, false);
                y += g.ch + 4;
                center(&mut l, t("GPU-accelerated terminal for macOS and Linux"), y, pal.fg, false);
                y += g.ch * 3 / 2;
                let kw = a.info.iter().map(|(k, _)| text_w(k, g.cw)).max().unwrap_or(0);
                let kx = d.rect.x + g.cw * 3;
                for (k, v) in &a.info {
                    push_label(&mut l, k, kx + kw - text_w(k, g.cw), y, g.cw, 40, rgba(dim), false);
                    let max = ((d.rect.x + d.rect.w - g.cw * 3 - (kx + kw + g.cw * 2)) / g.cw).max(4) as usize;
                    push_label(&mut l, v, kx + kw + g.cw * 2, y, g.cw, max, rgba(pal.fg), false);
                    y += g.ch + 6;
                }
                for (b, t, primary) in [(manual, t("View Manual"), false), (close, t("Close"), true)] {
                    l.quad(b, rgba(if primary { pal.cursor } else { mix(panel, pal.fg, 0.07) }), 7.0 * g.sc);
                    if !primary {
                        outline(&mut l, b, rgba(border), 7.0 * g.sc);
                    }
                    push_label(&mut l, t, b.x + (b.w - text_w(t, g.cw)) / 2, b.y + (b.h - g.ch) / 2, g.cw, 20, rgba(if primary { pal.bg } else { pal.fg }), primary);
                }
            }
            Overlay::Manual(m) => {
                dim_backdrop(&mut l, &g, pal);
                let (d, body) = self.manual_layout();
                dialog_frame(&mut l, &d, &g, pal, panel, border, r, i18n::tr(m.lang, "Lumora Manual"));
                let rows = (body.h / g.ch).max(1) as usize;
                let next = LANGS[(LANGS.iter().position(|x| x.0 == m.lang).unwrap_or(0) + 1) % LANGS.len()].2;
                let hint = format!("{} · L {}", tf("{}/{} · ↑↓ PgUp PgDn wheel · Esc close", &[&(m.top + rows).min(m.lines.len()), &m.lines.len()]), next);
                push_label(&mut l, &hint, d.close.x - g.cw - text_w(&hint, g.cw), d.rect.y + (d.head - g.ch) / 2, g.cw, 80, rgba(dim), false);
                let code_bg = rgba(mix(panel, pal.bg, 0.6));
                for (k, line) in m.lines.iter().skip(m.top).take(rows).enumerate() {
                    let y = body.y + k as i32 * g.ch;
                    let (c, bold) = match line.style {
                        Style::H1 => (pal.cursor, true),
                        Style::H2 => (pal.ansi[12], true),
                        Style::Code => (pal.ansi[10], false),
                        _ => (pal.fg, false),
                    };
                    match line.style {
                        Style::Code => l.quad(Rect { x: body.x - g.cw / 2, y, w: body.w + g.cw, h: g.ch }, code_bg, 0.0),
                        Style::Rule => {
                            l.quad(Rect { x: body.x, y: y + g.ch / 2, w: body.w, h: 1 }, rgba(border), 0.0);
                            continue;
                        }
                        Style::H1 => l.quad(Rect { x: body.x, y: y + g.ch - 2, w: body.w, h: 1 }, rgba(border), 0.0),
                        _ => {}
                    }
                    for (u, s, em) in &line.segs {
                        let col = if *em { pal.cursor } else { c };
                        push_label(&mut l, s, body.x + u * g.cw / 10, y, g.cw, 400, rgba(col), bold || *em);
                    }
                }
                // scroll bar
                if m.lines.len() > rows {
                    let track = Rect { x: d.rect.x + d.rect.w - (8.0 * g.sc) as i32, y: body.y, w: (4.0 * g.sc) as i32, h: body.h };
                    let th = ((rows as f32 / m.lines.len() as f32) * track.h as f32).max(g.ch as f32) as i32;
                    let pos = m.top as f32 / (m.lines.len() - rows) as f32;
                    l.top_quad(Rect { y: track.y + ((track.h - th) as f32 * pos) as i32, h: th, ..track }, alpha(pal.fg, 90), track.w as f32 / 2.0);
                }
            }
        }
        Some(l)
    }
}

fn shadowed_panel(l: &mut Layer, r: Rect, fill: [u8; 3], border: [u8; 3], radius: f32, sc: f32) {
    for k in 1..=4 {
        let o = (k as f32 * 2.0 * sc) as i32;
        l.quad(Rect { x: r.x - o / 2, y: r.y - o / 2 + o / 2, w: r.w + o, h: r.h + o }, [0, 0, 0, 22], radius + o as f32);
    }
    l.quad(r, rgba(border), radius);
    l.quad(Rect { x: r.x + 1, y: r.y + 1, w: r.w - 2, h: r.h - 2 }, rgba(fill), (radius - 1.0).max(0.0));
}

fn outline(l: &mut Layer, r: Rect, c: [u8; 4], radius: f32) {
    // a rounded outline: border-colored quad under a slightly smaller one is not
    // possible without knowing the fill, so draw four thin edges instead
    let _ = radius;
    for q in [Rect { x: r.x + 3, h: 1, w: r.w - 6, ..r }, Rect { x: r.x + 3, y: r.y + r.h - 1, h: 1, w: r.w - 6 }, Rect { y: r.y + 3, w: 1, h: r.h - 6, ..r }, Rect { x: r.x + r.w - 1, y: r.y + 3, w: 1, h: r.h - 6 }] {
        l.over.push(crate::scene::Quad { x: q.x, y: q.y, w: q.w, h: q.h, color: [c[0], c[1], c[2], 110], radius: 0.0 });
    }
}

fn dim_backdrop(l: &mut Layer, g: &Geo, pal: &Palette) {
    let _ = pal;
    l.quad(Rect { x: 0, y: 0, w: g.w, h: g.h }, [0, 0, 0, 110], 0.0);
}

#[allow(clippy::too_many_arguments)]
/// The find bar: a small box in the top right corner of `area`.
pub fn draw_find(pal: &Palette, area: Rect, cw: i32, ch: i32, sc: f32, query: &str, pos: Option<usize>, total: usize) -> Layer {
    let mut l = Layer::default();
    let status = if query.is_empty() {
        t("Enter next · Shift+Enter previous · Esc close").to_string()
    } else if total == 0 {
        t("No matches").to_string()
    } else {
        tf("{} of {}", &[&pos.map(|p| p + 1).unwrap_or(0), &total])
    };
    let label = t("Find");
    let w = (cw * 34).max(text_w(&status, cw) + text_w(label, cw) + cw * 6).min(area.w - cw * 2);
    let h = ch * 2 + (14.0 * sc) as i32;
    let r = Rect { x: area.x + area.w - w - cw, y: area.y + (6.0 * sc) as i32, w, h };
    let panel = mix(pal.bg, pal.fg, 0.08);
    let border = mix(pal.bg, pal.fg, 0.22);
    shadowed_panel(&mut l, r, panel, border, 8.0 * sc, sc);
    let ty = r.y + (5.0 * sc) as i32;
    push_label(&mut l, label, r.x + cw, ty, cw, 10, rgba(pal.cursor), true);
    let qx = r.x + cw * 2 + text_w(label, cw);
    let field = Rect { x: qx - cw / 2, y: ty - (2.0 * sc) as i32, w: r.x + r.w - qx - cw / 2, h: ch + (4.0 * sc) as i32 };
    l.quad(field, rgba(mix(pal.bg, pal.fg, 0.03)), 5.0 * sc);
    let max = ((field.w - cw) / cw).max(1) as usize;
    push_label(&mut l, query, qx, ty, cw, max, rgba(pal.fg), false);
    // caret
    let qw = text_w(query, cw).min(max as i32 * cw);
    l.top_quad(Rect { x: qx + qw + 1, y: ty, w: (2.0 * sc).max(1.0) as i32, h: ch }, rgba(pal.cursor), 0.0);
    let dim = mix(panel, pal.fg, 0.55);
    push_label(&mut l, &status, r.x + cw, ty + ch + (5.0 * sc) as i32, cw, ((r.w - cw * 2) / cw).max(1) as usize, rgba(if total == 0 && !query.is_empty() { pal.ansi[9] } else { dim }), false);
    l
}

fn dialog_frame(l: &mut Layer, d: &Dialog, g: &Geo, pal: &Palette, panel: [u8; 3], border: [u8; 3], r: f32, title: &str) {
    shadowed_panel(l, d.rect, panel, border, r, g.sc);
    l.quad(Rect { x: d.rect.x + 1, y: d.rect.y + d.head, w: d.rect.w - 2, h: 1 }, rgba(border), 0.0);
    push_label(l, title, d.rect.x + g.cw * 2, d.rect.y + (d.head - g.ch) / 2, g.cw, 40, rgba(pal.fg), true);
    crate::scene::cross(l, d.close, rgba(pal.tab_inactive_text), g.sc);
}

// ---- preferences model ---------------------------------------------------------

/// The ‹ › boxes of a function key row.
fn fn_arrows(row: Rect, cw: i32) -> (Rect, Rect) {
    let w = (cw * 36).min(row.w / 2);
    let dec = Rect { x: row.x + row.w - w, y: row.y, w: cw * 3, h: row.h };
    let inc = Rect { x: row.x + row.w - cw * 3, y: row.y, w: cw * 3, h: row.h };
    (dec, inc)
}

const SUPER: &str = if cfg!(target_os = "macos") { "⌘" } else { "Super" };

/// A key on the shortcut page.
fn keys_key(p: &mut Prefs, k: &Key, mods: Mods, cfg: &mut Config, vis: usize) -> UiResult {
    let acts = Action::editable();
    let Some(kp) = &mut p.keys else { return UiResult::Handled };
    if let Some(buf) = &mut kp.edit {
        match k {
            Key::Named(Named::Escape) => kp.edit = None,
            Key::Named(Named::Enter) => {
                let text = input::unescape_text(buf);
                kp.edit = None;
                if let Some(n) = row_fkey(kp.sel) {
                    p.status = if text.is_empty() {
                        tf("{} now goes to the program", &[&fkey_name(n)])
                    } else {
                        tf("{} now types “{}”", &[&fkey_name(n), &input::escape_text(&text)])
                    };
                    let u = if text.is_empty() { input::FnUse::Pass } else { input::FnUse::Text(text) };
                    input::set_fn_use(&mut cfg.keys, n, u);
                    p.dirty = true;
                    return UiResult::Changed(Apply::Keys);
                }
            }
            Key::Named(Named::Backspace) => {
                buf.pop();
            }
            Key::Named(Named::Space) => buf.push(' '),
            // the framebuffer sends typed characters as keys
            Key::Char(c) if !mods.ctrl && !mods.sup => buf.push(*c),
            _ => {}
        }
        return UiResult::Handled;
    }
    if kp.capture {
        if matches!(k, Key::Named(Named::Escape)) {
            kp.capture = false;
            p.status.clear();
            return UiResult::Handled;
        }
        let label = input::key_label(mods, k);
        if !input::usable_shortcut(mods, k) {
            p.status = tf("{} needs Ctrl, Alt or {} (function keys work alone)", &[&label, &SUPER]);
            return UiResult::Handled;
        }
        let a = acts[kp.sel];
        let prev = input::set_shortcut(&mut cfg.keys, a, Some((mods, k.clone())));
        kp.capture = false;
        p.dirty = true;
        p.status = match prev {
            Some(o) => tf("{} now runs “{}” instead of “{}”", &[&label, &action_title(a), &action_title(o)]),
            None => tf("{} now runs “{}”", &[&label, &action_title(a)]),
        };
        return UiResult::Changed(Apply::Keys);
    }
    let n = keys_total();
    let fk = row_fkey(kp.sel);
    let mut changed = false;
    match k {
        Key::Named(Named::Escape) => {
            p.keys = None;
            p.status.clear();
            return UiResult::Handled;
        }
        Key::Named(Named::Down) => kp.sel = (kp.sel + 1).min(n - 1),
        Key::Named(Named::Up) => kp.sel = kp.sel.saturating_sub(1),
        Key::Named(Named::PageDown) => kp.sel = (kp.sel + vis).min(n - 1),
        Key::Named(Named::PageUp) => kp.sel = kp.sel.saturating_sub(vis),
        Key::Named(Named::Home) => kp.sel = 0,
        Key::Named(Named::End) => kp.sel = n - 1,
        Key::Named(Named::Left | Named::Right) if fk.is_some() => {
            let d = if matches!(k, Key::Named(Named::Left)) { -1 } else { 1 };
            return fn_step(p, cfg, fk.unwrap_or(1), d);
        }
        Key::Named(Named::Enter | Named::Space) if fk.is_some() => {
            let cur = input::fn_use(&input::bindings_quiet(&cfg.keys), fk.unwrap_or(1));
            kp.edit = Some(match cur {
                input::FnUse::Text(s) => input::escape_text(&s),
                _ => String::new(),
            });
            p.status.clear();
        }
        Key::Named(Named::Backspace | Named::Delete) if fk.is_some() => {
            let n = fk.unwrap_or(1);
            input::set_fn_use(&mut cfg.keys, n, input::FnUse::Pass);
            p.status = tf("{} now goes to the program", &[&fkey_name(n)]);
            changed = true;
        }
        Key::Char('r') if fk.is_some() => {
            let n = fk.unwrap_or(1);
            input::reset_fn_use(&mut cfg.keys, n);
            p.status = tf("{} is back to its default", &[&fkey_name(n)]);
            changed = true;
        }
        Key::Named(Named::Enter | Named::Space) => {
            kp.capture = true;
            p.status.clear();
        }
        Key::Named(Named::Backspace | Named::Delete) => {
            input::set_shortcut(&mut cfg.keys, acts[kp.sel], None);
            p.status = tf("“{}” has no shortcut now", &[&action_title(acts[kp.sel])]);
            changed = true;
        }
        Key::Char('r') => {
            input::reset_shortcut(&mut cfg.keys, acts[kp.sel]);
            p.status = tf("“{}” is back to its default shortcut", &[&action_title(acts[kp.sel])]);
            changed = true;
        }
        Key::Char('s') => return UiResult::Cmd(Cmd::SaveConfig),
        _ => {}
    }
    if kp.sel < kp.top {
        kp.top = kp.sel;
    } else if kp.sel >= kp.top + vis {
        kp.top = kp.sel + 1 - vis;
    }
    if changed {
        p.dirty = true;
        return UiResult::Changed(Apply::Keys);
    }
    UiResult::Handled
}

fn label(f: Field) -> &'static str {
    match f {
        Field::Language => "Language",
        Field::Theme => "Color theme",
        Field::Font => "Font",
        Field::FontSize => "Font size",
        Field::LineHeight => "Line height",
        Field::Padding => "Padding",
        Field::Cursor => "Cursor shape",
        Field::Scrollback => "Scrollback lines",
        Field::BoldBright => "Bold text in bright colors",
        Field::CopySelect => "Copy on select",
        Field::Ligatures => "Ligatures",
        Field::OptionAlt => "Option key as Alt",
        Field::Renderer => "Renderer",
        Field::Decorations => "Window decorations",
        Field::Shortcuts => "Keyboard shortcuts",
    }
}

fn is_toggle(f: Field) -> bool {
    matches!(f, Field::BoldBright | Field::CopySelect | Field::Ligatures)
}

fn toggle_on(cfg: &Config, f: Field) -> bool {
    match f {
        Field::BoldBright => cfg.bold_is_bright,
        Field::CopySelect => cfg.copy_on_select,
        Field::Ligatures => cfg.ligatures,
        _ => false,
    }
}

const SCROLLBACK: [usize; 6] = [1_000, 5_000, 10_000, 20_000, 50_000, 100_000];
const CURSORS: [(&str, &str); 3] = [("block", "Block"), ("bar", "Bar"), ("underline", "Underline")];
const OPT_ALT: [(&str, &str); 4] = [("left", "Left Option"), ("right", "Right Option"), ("both", "Both"), ("none", "Not used")];
const RENDERERS: [(&str, &str); 3] = [("auto", "Auto (GPU → CPU)"), ("gpu", "GPU"), ("cpu", "CPU")];
const DECOR: [(&str, &str); 3] = [("auto", "Auto"), ("system", "System title bar"), ("lumora", "Lumora tab bar")];

fn lang_index(cfg: &Config) -> usize {
    let l = Lang::parse(&cfg.language);
    LANGS.iter().position(|x| x.0 == l).unwrap_or(0)
}

fn pick<'a>(list: &'a [(&'a str, &'a str)], cur: &str) -> usize {
    list.iter().position(|(k, _)| *k == cur).unwrap_or(0)
}

fn value(cfg: &Config, f: Field, families: &[String]) -> String {
    let _ = families;
    match f {
        Field::Language => LANGS[lang_index(cfg)].2.into(),
        Field::Theme => {
            if cfg.colors.is_some() {
                t("Custom [colors]").into()
            } else {
                t(crate::config::Theme::find(&cfg.theme).name).to_string()
            }
        }
        Field::Font => cfg.font_family.first().cloned().unwrap_or_else(|| t("Auto").into()),
        Field::FontSize => format!("{}", cfg.font_size),
        Field::LineHeight => format!("{:.2}", cfg.line_height),
        Field::Padding => format!("{}", cfg.padding),
        Field::Cursor => t(CURSORS[pick(&CURSORS, &cfg.cursor_style)].1).into(),
        Field::Scrollback => tf("{} lines", &[&cfg.scrollback_lines]),
        Field::BoldBright | Field::CopySelect | Field::Ligatures => if toggle_on(cfg, f) { t("On") } else { t("Off") }.into(),
        Field::OptionAlt => t(OPT_ALT[pick(&OPT_ALT, &cfg.macos_option_as_alt)].1).into(),
        Field::Renderer => t(RENDERERS[pick(&RENDERERS, &cfg.renderer)].1).into(),
        Field::Decorations => t(DECOR[pick(&DECOR, &cfg.window_decorations)].1).into(),
        Field::Shortcuts => t("Change…").into(),
    }
}

fn cycle(n: usize, cur: usize, d: i32) -> usize {
    (cur as i32 + d).rem_euclid(n as i32) as usize
}

fn change(cfg: &mut Config, f: Field, d: i32, families: &[String]) -> Apply {
    match f {
        Field::Language => {
            let l = LANGS[cycle(LANGS.len(), lang_index(cfg), d)].0;
            cfg.language = l.id().into();
            i18n::set(l);
            Apply::Language
        }
        Field::Theme => {
            let cur = if cfg.colors.is_some() { THEMES.len() - 1 } else { THEMES.iter().position(|t| t.id == cfg.theme).unwrap_or(0) };
            cfg.colors = None;
            cfg.theme = THEMES[cycle(THEMES.len(), cur, d)].id.into();
            Apply::Colors
        }
        Field::Font => {
            if families.is_empty() {
                return Apply::Other;
            }
            let cur = cfg.font_family.first().and_then(|f| families.iter().position(|x| x.eq_ignore_ascii_case(f)));
            let next = match cur {
                Some(i) => cycle(families.len(), i, d),
                None => cycle(families.len(), if d > 0 { families.len() - 1 } else { 0 }, d),
            };
            let fam = families[next].clone();
            if !cfg.font_family.is_empty() {
                cfg.font_family.remove(0);
            }
            cfg.font_family.retain(|f| !f.eq_ignore_ascii_case(&fam));
            cfg.font_family.insert(0, fam);
            Apply::Fonts
        }
        Field::FontSize => {
            cfg.font_size = (cfg.font_size + d as f32).clamp(6.0, 48.0);
            Apply::Fonts
        }
        Field::LineHeight => {
            cfg.line_height = ((cfg.line_height + d as f32 * 0.05) * 100.0).round() / 100.0;
            cfg.line_height = cfg.line_height.clamp(0.9, 2.0);
            Apply::Fonts
        }
        Field::Padding => {
            cfg.padding = (cfg.padding as i32 + d * 2).clamp(0, 40) as u32;
            Apply::Layout
        }
        Field::Cursor => {
            cfg.cursor_style = CURSORS[cycle(3, pick(&CURSORS, &cfg.cursor_style), d)].0.into();
            Apply::Colors
        }
        Field::Scrollback => {
            let cur = SCROLLBACK.iter().position(|&n| n >= cfg.scrollback_lines).unwrap_or(2);
            cfg.scrollback_lines = SCROLLBACK[cycle(SCROLLBACK.len(), cur, d)];
            Apply::Other
        }
        Field::BoldBright => {
            cfg.bold_is_bright = !cfg.bold_is_bright;
            Apply::Colors
        }
        Field::CopySelect => {
            cfg.copy_on_select = !cfg.copy_on_select;
            Apply::Other
        }
        Field::Ligatures => {
            cfg.ligatures = !cfg.ligatures;
            Apply::Fonts
        }
        Field::OptionAlt => {
            cfg.macos_option_as_alt = OPT_ALT[cycle(4, pick(&OPT_ALT, &cfg.macos_option_as_alt), d)].0.into();
            Apply::Restart
        }
        Field::Renderer => {
            cfg.renderer = RENDERERS[cycle(3, pick(&RENDERERS, &cfg.renderer), d)].0.into();
            Apply::Restart
        }
        Field::Decorations => {
            cfg.window_decorations = DECOR[cycle(3, pick(&DECOR, &cfg.window_decorations), d)].0.into();
            Apply::Restart
        }
        // opens its own page instead of cycling a value
        Field::Shortcuts => Apply::Other,
    }
}

// ---- manual ------------------------------------------------------------------------

impl Manual {
    fn new(cols: usize, lang: Lang) -> Manual {
        Manual { top: 0, lines: layout_markdown(manual_text(lang), cols), cols, lang }
    }

    fn scroll(&mut self, d: isize, rows: usize) {
        let max = self.lines.len().saturating_sub(rows) as isize;
        self.top = (self.top as isize + d).clamp(0, max.max(0)) as usize;
    }
}

/// Split `**bold**` and `` `code` `` spans (both shown emphasized).
fn spans(s: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut em = false;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        let toggle = if c == '`' {
            true
        } else if c == '*' && it.peek() == Some(&'*') {
            it.next();
            true
        } else {
            false
        };
        if toggle {
            if !cur.is_empty() {
                out.push((std::mem::take(&mut cur), em));
            }
            em = !em;
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push((cur, em));
    }
    out
}

fn units(s: &str) -> i32 {
    s.chars().map(ui_units).sum()
}

/// Lay out spans starting at `start` units, wrapping at `width` units;
/// continuation lines start at `indent` units.
fn wrap(segs: Vec<(String, bool)>, width: i32, start: i32, indent: i32, style: Style, out: &mut Vec<MLine>) {
    // words keep their trailing space
    let mut words: Vec<(String, bool)> = Vec::new();
    for (s, em) in segs {
        let mut w = String::new();
        for c in s.chars() {
            // Hangul words are separated by spaces like English; Chinese and Japanese are not.
            let wide = ui_units(c) > 10 && !matches!(c, '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{ac00}'..='\u{d7a3}');
            // Chinese and Japanese text has no spaces: a line may break before and after any wide character,
            // but closing punctuation stays with the character before it.
            let closing = "。、，．）」』】〉》！？：；ー".contains(c);
            if closing && w.is_empty() {
                if let Some(last) = words.last_mut().filter(|l| l.1 == em && !l.0.ends_with(' ')) {
                    last.0.push(c);
                    continue;
                }
            }
            if wide && !w.is_empty() && !closing && !w.ends_with(|p: char| "（「『【〈《".contains(p)) {
                words.push((std::mem::take(&mut w), em));
            }
            w.push(c);
            if c == ' ' || (wide && !"（「『【〈《".contains(c)) {
                words.push((std::mem::take(&mut w), em));
            }
        }
        if !w.is_empty() {
            words.push((w, em));
        }
    }
    let mut line: Vec<(i32, String, bool)> = Vec::new();
    let mut x = start;
    for (w, em) in words {
        let ww = units(w.trim_end());
        if x + ww > width && x > indent {
            out.push(MLine { style, segs: std::mem::take(&mut line) });
            x = indent;
        }
        if ww > width - x {
            // a very long word: break by characters
            let mut piece = String::new();
            let mut px = x;
            for c in w.chars() {
                let u = ui_units(c);
                if x + u > width && !piece.is_empty() {
                    line.push((px, std::mem::take(&mut piece), em));
                    out.push(MLine { style, segs: std::mem::take(&mut line) });
                    x = indent;
                    px = x;
                }
                piece.push(c);
                x += u;
            }
            line.push((px, piece, em));
            continue;
        }
        let wu = units(&w);
        line.push((x, w, em));
        x += wu;
    }
    out.push(MLine { style, segs: line });
}

fn blank(out: &mut Vec<MLine>) {
    out.push(MLine { style: Style::Text, segs: Vec::new() });
}

fn layout_markdown(src: &str, cols: usize) -> Vec<MLine> {
    let width = cols as i32 * 10;
    let mut out = Vec::new();
    let mut in_code = false;
    let mut table: Vec<Vec<String>> = Vec::new();
    let flush_table = |table: &mut Vec<Vec<String>>, out: &mut Vec<MLine>| {
        if table.is_empty() {
            return;
        }
        let n = table.iter().map(|r| r.len()).max().unwrap_or(0);
        let mut widths = vec![0i32; n];
        for r in table.iter() {
            for (i, c) in r.iter().enumerate() {
                let w: i32 = spans(c).iter().map(|(s, _)| units(s)).sum();
                widths[i] = widths[i].max(w);
            }
        }
        // columns start at fixed positions; the last column wraps
        let mut starts = vec![0i32; n];
        for i in 1..n {
            starts[i] = (starts[i - 1] + widths[i - 1] + 20).min(width / 2 + 10 * i as i32);
        }
        for (ri, r) in table.iter().enumerate() {
            let mut line: Vec<(i32, String, bool)> = Vec::new();
            let mut extra: Vec<MLine> = Vec::new();
            for (i, c) in r.iter().enumerate() {
                let sp: Vec<(String, bool)> = spans(c).into_iter().map(|(s, e)| (s, e || ri == 0)).collect();
                let mut tmp = Vec::new();
                wrap(sp, if i + 1 == n { width } else { starts.get(i + 1).copied().unwrap_or(width) - 10 }, starts[i], starts[i], Style::Text, &mut tmp);
                let mut it = tmp.into_iter();
                if let Some(first) = it.next() {
                    line.extend(first.segs);
                }
                extra.extend(it);
            }
            out.push(MLine { style: Style::Text, segs: line });
            out.extend(extra);
        }
        blank(out);
        table.clear();
    };
    for raw in src.lines() {
        let line = raw.trim_end();
        if line.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            wrap(vec![(line.to_string(), false)], width, 20, 40, Style::Code, &mut out);
            continue;
        }
        if line.starts_with('|') {
            let cells: Vec<String> = line.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect();
            if cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' ')) {
                continue; // separator row
            }
            table.push(cells);
            continue;
        }
        flush_table(&mut table, &mut out);
        if line.starts_with('<') || line.starts_with("[English]") {
            continue; // html (logo) and language switch lines
        }
        if let Some(h) = line.strip_prefix("# ") {
            wrap(vec![(h.to_string(), false)], width, 0, 0, Style::H1, &mut out);
            blank(&mut out);
        } else if let Some(h) = line.strip_prefix("## ").or_else(|| line.strip_prefix("### ")) {
            if out.last().map(|l: &MLine| !l.segs.is_empty()).unwrap_or(false) {
                blank(&mut out);
            }
            wrap(vec![(format!("■ {}", h), false)], width, 0, 20, Style::H2, &mut out);
        } else if line == "---" {
            out.push(MLine { style: Style::Rule, segs: Vec::new() });
        } else if let Some(b) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            let mut segs = vec![("  • ".to_string(), false)];
            segs.extend(spans(b));
            wrap(segs, width, 0, 40, Style::Text, &mut out);
        } else if line.trim_start().starts_with("- ") {
            let ind = (line.len() - line.trim_start().len()) as i32 * 10;
            let mut segs = vec![("    ◦ ".to_string(), false)];
            segs.extend(spans(&line.trim_start()[2..]));
            wrap(segs, width, ind, ind + 60, Style::Text, &mut out);
        } else {
            wrap(spans(line), width, 0, 0, Style::Text, &mut out);
        }
    }
    flush_table(&mut table, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_split() {
        let s = spans("a **b** `c` d");
        assert_eq!(s, vec![("a ".into(), false), ("b".into(), true), (" ".into(), false), ("c".into(), true), (" d".into(), false)]);
    }

    #[test]
    fn manual_wraps_to_width() {
        for (doc, cols) in [(MANUAL_KO, 20), (MANUAL_KO, 40), (MANUAL_KO, 90), (MANUAL_EN, 30), (MANUAL_EN, 90), (MANUAL_ZH, 24), (MANUAL_JA, 24), (MANUAL_VI, 24), (MANUAL_VI, 90)] {
            for l in layout_markdown(doc, cols) {
                for (x, s, _) in &l.segs {
                    let end = x + units(s.trim_end());
                    assert!(end <= cols as i32 * 10, "{} > {} in {:?}", end, cols * 10, s);
                }
            }
        }
    }

    #[test]
    fn prefs_cycle() {
        let mut c = Config::default();
        change(&mut c, Field::Theme, 1, &[]);
        assert_eq!(c.theme, THEMES[1].id);
        change(&mut c, Field::Theme, -2, &[]);
        assert_eq!(c.theme, THEMES[THEMES.len() - 1].id);
        let fams = vec!["A".to_string(), "B".to_string()];
        change(&mut c, Field::Font, 1, &fams);
        assert_eq!(c.font_family, vec!["A".to_string()]);
        change(&mut c, Field::Font, 1, &fams);
        assert_eq!(c.font_family, vec!["B".to_string()]);
        c.font_family = vec!["A".into(), "B".into(), "C".into()];
        change(&mut c, Field::Font, 1, &fams);
        assert_eq!(c.font_family, vec!["B".to_string(), "C".to_string()]);
        assert_eq!(change(&mut c, Field::Renderer, 1, &[]), Apply::Restart);
        assert_eq!(c.renderer, "gpu");
    }

    #[test]
    fn menu_keys_skip_separators() {
        let mut ui = Ui::new();
        ui.set_geo(800, 600, 8, 16, 1.0);
        ui.open_menu(10, 10, vec![MenuItem::new("a", String::new(), Cmd::EditConfig), MenuItem::sep(), MenuItem::new("b", String::new(), Cmd::SaveConfig)]);
        let mut c = Config::default();
        ui.key(&Key::Named(Named::Down), Mods::default(), &mut c);
        ui.key(&Key::Named(Named::Down), Mods::default(), &mut c);
        match ui.key(&Key::Named(Named::Enter), Mods::default(), &mut c) {
            UiResult::Cmd(Cmd::SaveConfig) => {}
            _ => panic!("expected b"),
        }
        assert!(!ui.is_open());
    }
    #[test]
    fn shortcut_page_changes_a_binding() {
        let mut ui = Ui::new();
        ui.set_geo(1200, 900, 9, 18, 1.0);
        let mut c = Config::default();
        ui.open_prefs(vec!["A".into()], "A");
        let n = fields().len();
        for _ in 0..n - 1 {
            ui.key(&Key::Named(Named::Down), Mods::default(), &mut c);
        }
        ui.key(&Key::Named(Named::Enter), Mods::default(), &mut c);
        assert!(!ui.capturing_keys());
        ui.key(&Key::Named(Named::Enter), Mods::default(), &mut c);
        assert!(ui.capturing_keys());
        // a plain letter is refused and capture goes on
        ui.key(&Key::Char('x'), Mods::default(), &mut c);
        assert!(ui.capturing_keys() && c.keys.is_empty());
        let alt = Mods { alt: true, ..Mods::default() };
        assert!(matches!(ui.key(&Key::Char('n'), alt, &mut c), UiResult::Changed(Apply::Keys)));
        assert!(!ui.capturing_keys());
        let b = input::bindings_quiet(&c.keys);
        assert_eq!(input::lookup(&b, alt, &Key::Char('n')), Some(Action::NewTab));
        // Esc goes back to the main page, a second Esc closes preferences
        ui.key(&Key::Named(Named::Escape), Mods::default(), &mut c);
        assert!(ui.is_open());
        ui.key(&Key::Named(Named::Escape), Mods::default(), &mut c);
        assert!(!ui.is_open());
    }

    #[test]
    fn function_key_gets_text() {
        let mut ui = Ui::new();
        ui.set_geo(1200, 900, 9, 18, 1.0);
        let mut c = Config::default();
        ui.open_prefs(vec!["A".into()], "A");
        for _ in 0..fields().len() - 1 {
            ui.key(&Key::Named(Named::Down), Mods::default(), &mut c);
        }
        ui.key(&Key::Named(Named::Enter), Mods::default(), &mut c);
        ui.key(&Key::Named(Named::End), Mods::default(), &mut c);
        assert!(!ui.wants_text());
        // F12: program -> text, typing starts at once
        ui.key(&Key::Named(Named::Right), Mods::default(), &mut c);
        assert!(ui.wants_text());
        ui.text("git status\\n");
        assert!(matches!(ui.key(&Key::Named(Named::Enter), Mods::default(), &mut c), UiResult::Changed(Apply::Keys)));
        assert!(!ui.wants_text());
        let b = input::bindings_quiet(&c.keys);
        assert_eq!(input::fn_use(&b, 12), input::FnUse::Text("git status\r".into()));
        // one more step: the first command
        ui.key(&Key::Named(Named::Right), Mods::default(), &mut c);
        let b = input::bindings_quiet(&c.keys);
        assert_eq!(input::fn_use(&b, 12), input::FnUse::Run(Action::editable()[0]));
    }

    #[test]
    fn long_menu_scrolls() {
        let mut ui = Ui::new();
        ui.set_geo(800, 300, 9, 18, 1.0);
        let items: Vec<MenuItem> = (0..40).map(|i| MenuItem::new(&format!("item {}", i), String::new(), Cmd::Act(Action::NewTab))).collect();
        ui.open_menu(10, 10, items);
        let Overlay::Menu(m) = &ui.overlay else { panic!() };
        let geo = ui.menu_geo(m);
        assert!(geo.rect.y >= 0 && geo.rect.y + geo.rect.h <= 300);
        assert!(geo.max_top > 0 && geo.rows[39].h == 0);
        // the keyboard brings the last item into view
        for _ in 0..40 {
            ui.key(&Key::Named(Named::Down), Mods::default(), &mut Config::default());
        }
        let Overlay::Menu(m) = &ui.overlay else { panic!() };
        assert_eq!(m.hover, Some(39));
        assert!(ui.menu_geo(m).rows[39].h > 0);
        // the wheel goes back to the top
        ui.wheel(100);
        let Overlay::Menu(m) = &ui.overlay else { panic!() };
        assert_eq!(m.top, 0);
        assert!(ui.menu_geo(m).rows[0].h > 0);
    }

}
