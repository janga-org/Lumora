//! Multiplexer: panes (terminal + pty), split trees, tabs and layout.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::pty::Pty;
use crate::term::Terminal;

pub type PaneId = u64;
pub type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub anchor: (i64, usize),
    pub head: (i64, usize),
    /// Mouse button still down.
    pub dragging: bool,
}

impl Selection {
    pub fn ordered(&self) -> ((i64, usize), (i64, usize)) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }
    pub fn contains(&self, abs: i64, col: usize) -> bool {
        let (s, e) = self.ordered();
        (abs, col) >= s && (abs, col) <= e
    }
}

/// Writes to the pty from its own thread, so neither the UI nor the reader
/// waits for a program that is not reading its input.
#[derive(Clone)]
struct PtyWriter {
    tx: std::sync::mpsc::Sender<Vec<u8>>,
    queued: Arc<AtomicUsize>,
}

/// Most bytes waiting for the program: replies beyond it are dropped, typed and
/// pasted text up to the larger limit.
const MAX_QUEUED_REPLIES: usize = 1024 * 1024;
const MAX_QUEUED_INPUT: usize = 64 * 1024 * 1024;

impl PtyWriter {
    fn spawn(mut file: File, id: PaneId) -> std::io::Result<PtyWriter> {
        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        let queued = Arc::new(AtomicUsize::new(0));
        let q = queued.clone();
        std::thread::Builder::new().name(format!("pty-w-{}", id)).spawn(move || {
            for buf in rx {
                let ok = file.write_all(&buf).is_ok();
                q.fetch_sub(buf.len(), Ordering::SeqCst);
                if !ok {
                    break;
                }
            }
        })?;
        Ok(PtyWriter { tx, queued })
    }

    /// Queue `data` unless more than `limit` bytes are already waiting.
    fn send(&self, data: &[u8], limit: usize) {
        if data.is_empty() || self.queued.load(Ordering::SeqCst) + data.len() > limit {
            return;
        }
        self.queued.fetch_add(data.len(), Ordering::SeqCst);
        if self.tx.send(data.to_vec()).is_err() {
            self.queued.fetch_sub(data.len(), Ordering::SeqCst);
        }
    }
}

pub struct Pane {
    pub id: PaneId,
    pub term: Arc<Mutex<Terminal>>,
    pty: Pty,
    writer: PtyWriter,
    pub exited: Arc<AtomicBool>,
    pub selection: Option<Selection>,
    /// Outer rectangle (including padding) in physical pixels.
    pub rect: Rect,
    pub program: String,
}

impl Pane {
    pub fn write(&mut self, data: &[u8]) {
        self.writer.send(data, MAX_QUEUED_INPUT);
    }

    /// Paste text, honoring bracketed-paste mode.
    pub fn paste(&mut self, text: &str) {
        let bracketed = self.term.lock().unwrap().modes.bracketed_paste;
        let clean = text.replace("\r\n", "\r").replace('\n', "\r");
        if bracketed {
            let clean = clean.replace("\x1b[201~", "");
            self.write(format!("\x1b[200~{}\x1b[201~", clean).as_bytes());
        } else {
            self.write(clean.as_bytes());
        }
    }

    pub fn title(&self) -> String {
        let t = self.term.lock().unwrap();
        if !t.title.is_empty() {
            return t.title.clone();
        }
        std::path::Path::new(&self.program).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }

    pub fn cwd(&self) -> Option<PathBuf> {
        self.pty.cwd()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplitDir {
    /// Panes side by side.
    Horizontal,
    /// Panes stacked top / bottom.
    Vertical,
}

enum Node {
    Leaf(PaneId),
    Split { dir: SplitDir, ratio: f32, a: Box<Node>, b: Box<Node> },
}

impl Node {
    fn leaves(&self, out: &mut Vec<PaneId>) {
        match self {
            Node::Leaf(id) => out.push(*id),
            Node::Split { a, b, .. } => {
                a.leaves(out);
                b.leaves(out);
            }
        }
    }

    /// Replace leaf `target` by a split of itself and `new` (placed first when `new_first`).
    fn insert(&mut self, target: PaneId, new: Node, dir: SplitDir, new_first: bool) -> Result<(), Node> {
        match self {
            Node::Leaf(id) if *id == target => {
                let old = Box::new(Node::Leaf(target));
                let new = Box::new(new);
                let (a, b) = if new_first { (new, old) } else { (old, new) };
                *self = Node::Split { dir, ratio: 0.5, a, b };
                Ok(())
            }
            Node::Leaf(_) => Err(new),
            Node::Split { a, b, .. } => match a.insert(target, new, dir, new_first) {
                Ok(()) => Ok(()),
                Err(new) => b.insert(target, new, dir, new_first),
            },
        }
    }

    fn set_ratio(&mut self, path: &[u8], r: f32) {
        if let Node::Split { ratio, a, b, .. } = self {
            match path.split_first() {
                None => *ratio = r.clamp(0.08, 0.92),
                Some((0, rest)) => a.set_ratio(rest, r),
                Some((_, rest)) => b.set_ratio(rest, r),
            }
        }
    }

    /// Remove a leaf; returns false if `self` itself is that leaf.
    fn remove(&mut self, target: PaneId) -> bool {
        if let Node::Split { a, b, .. } = self {
            let a_hit = matches!(**a, Node::Leaf(id) if id == target);
            let b_hit = matches!(**b, Node::Leaf(id) if id == target);
            if a_hit || b_hit {
                let keep = if a_hit { std::mem::replace(&mut **b, Node::Leaf(0)) } else { std::mem::replace(&mut **a, Node::Leaf(0)) };
                *self = keep;
                return true;
            }
            return a.remove(target) || b.remove(target);
        }
        false
    }

    fn layout(&self, r: Rect, gap: i32, path: &mut Vec<u8>, out: &mut Vec<(PaneId, Rect)>, dividers: &mut Vec<Divider>) {
        match self {
            Node::Leaf(id) => out.push((*id, r)),
            Node::Split { dir, ratio, a, b } => {
                let (ra, rb, line) = match dir {
                    SplitDir::Horizontal => {
                        let wa = ((r.w - gap) as f32 * ratio).round() as i32;
                        (Rect { w: wa, ..r }, Rect { x: r.x + wa + gap, w: r.w - wa - gap, ..r }, Rect { x: r.x + wa, w: gap, ..r })
                    }
                    SplitDir::Vertical => {
                        let ha = ((r.h - gap) as f32 * ratio).round() as i32;
                        (Rect { h: ha, ..r }, Rect { y: r.y + ha + gap, h: r.h - ha - gap, ..r }, Rect { y: r.y + ha, h: gap, ..r })
                    }
                };
                dividers.push(Divider { rect: line, dir: *dir, area: r, path: path.clone() });
                path.push(0);
                a.layout(ra, gap, path, out, dividers);
                path.pop();
                path.push(1);
                b.layout(rb, gap, path, out, dividers);
                path.pop();
            }
        }
    }
}

pub struct Tab {
    root: Node,
    pub active: PaneId,
}

impl Tab {
    pub fn panes(&self) -> Vec<PaneId> {
        let mut v = Vec::new();
        self.root.leaves(&mut v);
        v
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Metrics {
    pub width: i32,
    pub height: i32,
    pub cell_w: i32,
    pub cell_h: i32,
    pub padding: i32,
    pub tab_bar_h: i32,
    pub gap: i32,
    /// Space left of the tab bar (macOS window buttons).
    pub bar_left: i32,
    /// Show the tab bar even with a single tab.
    pub always_bar: bool,
    /// Draw minimize / maximize / close buttons at the right of the tab bar.
    pub window_buttons: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinButton {
    Minimize,
    Maximize,
    Close,
}

/// A split line, with what is needed to drag it.
#[derive(Clone, Debug)]
pub struct Divider {
    pub rect: Rect,
    pub dir: SplitDir,
    /// The area the split divides.
    pub area: Rect,
    /// Path from the tab root to the split node (0 = first child).
    pub path: Vec<u8>,
}

/// Where a dragged tab or pane lands relative to a target pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    /// The side of `r` nearest to (x, y).
    pub fn nearest(r: Rect, x: i32, y: i32) -> Side {
        let fx = (x - r.x) as f32 / r.w.max(1) as f32;
        let fy = (y - r.y) as f32 / r.h.max(1) as f32;
        let d = [(fx, Side::Left), (1.0 - fx, Side::Right), (fy, Side::Top), (1.0 - fy, Side::Bottom)];
        d.iter().min_by(|a, b| a.0.partial_cmp(&b.0).unwrap()).unwrap().1
    }

    /// The half of `r` that the dropped item will take.
    pub fn half(self, r: Rect) -> Rect {
        match self {
            Side::Left => Rect { w: r.w / 2, ..r },
            Side::Right => Rect { x: r.x + r.w / 2, w: r.w - r.w / 2, ..r },
            Side::Top => Rect { h: r.h / 2, ..r },
            Side::Bottom => Rect { y: r.y + r.h / 2, h: r.h - r.h / 2, ..r },
        }
    }

    fn split(self) -> (SplitDir, bool) {
        match self {
            Side::Left => (SplitDir::Horizontal, true),
            Side::Right => (SplitDir::Horizontal, false),
            Side::Top => (SplitDir::Vertical, true),
            Side::Bottom => (SplitDir::Vertical, false),
        }
    }
}

#[derive(Default)]
pub struct Layout {
    pub tab_bar: Option<Rect>,
    pub tabs: Vec<(Rect, usize)>,
    pub panes: Vec<(PaneId, Rect)>,
    pub dividers: Vec<Divider>,
    /// "+" (new tab) and "≡" (menu) buttons in the tab bar.
    pub new_tab_button: Option<Rect>,
    pub menu_button: Option<Rect>,
    pub edit_button: Option<Rect>,
    pub window_buttons: Vec<(Rect, WinButton)>,
}

/// The close button inside a tab rectangle.
pub fn tab_close_rect(r: Rect) -> Rect {
    let s = (r.h * 9 / 20).max(8);
    Rect { x: r.x + r.w - s - r.h / 4, y: r.y + (r.h - s) / 2, w: s, h: s }
}

pub struct SpawnConfig {
    pub program: String,
    pub args: Vec<String>,
    pub scrollback: usize,
    pub fg: [u8; 3],
    pub bg: [u8; 3],
}

pub struct Mux {
    pub panes: HashMap<PaneId, Pane>,
    pub tabs: Vec<Tab>,
    pub active_tab: usize,
    next_id: PaneId,
    wake: Wake,
    spawn: SpawnConfig,
    pub metrics: Metrics,
    pub layout: Layout,
}

impl Mux {
    pub fn new(spawn: SpawnConfig, wake: Wake, metrics: Metrics) -> Mux {
        Mux { panes: HashMap::new(), tabs: Vec::new(), active_tab: 0, next_id: 1, wake, spawn, metrics, layout: Layout::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn active_pane_id(&self) -> Option<PaneId> {
        self.tabs.get(self.active_tab).map(|t| t.active)
    }

    pub fn active_pane(&mut self) -> Option<&mut Pane> {
        let id = self.active_pane_id()?;
        self.panes.get_mut(&id)
    }

    fn spawn_pane(&mut self, cwd: Option<PathBuf>) -> std::io::Result<PaneId> {
        let (prog, args) = (self.spawn.program.clone(), self.spawn.args.clone());
        self.spawn_program(cwd, &prog, &args)
    }

    fn spawn_program(&mut self, cwd: Option<PathBuf>, program: &str, args: &[String]) -> std::io::Result<PaneId> {
        let m = self.metrics;
        let (cols, rows) = (80u16, 24u16);
        let (pty, child) = Pty::spawn(program, args, cwd.as_deref(), cols, rows, (cols as i32 * m.cell_w) as u16, (rows as i32 * m.cell_h) as u16)?;
        let id = self.next_id;
        self.next_id += 1;
        let mut term = Terminal::new(cols as usize, rows as usize, self.spawn.scrollback);
        term.fg_rgb = self.spawn.fg;
        term.bg_rgb = self.spawn.bg;
        let term = Arc::new(Mutex::new(term));
        let exited = Arc::new(AtomicBool::new(false));
        let mut reader = pty.reader()?;
        let writer = PtyWriter::spawn(pty.writer()?, id)?;
        let reap = pty.reaper();
        let replies = writer.clone();
        {
            let term = term.clone();
            let exited = exited.clone();
            let wake = self.wake.clone();
            std::thread::Builder::new().name(format!("pty-{}", id)).spawn(move || {
                let mut buf = vec![0u8; 64 * 1024];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            let out = {
                                let mut t = term.lock().unwrap();
                                t.feed(&buf[..n]);
                                std::mem::take(&mut t.output)
                            };
                            replies.send(&out, MAX_QUEUED_REPLIES);
                            wake();
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
                reap(child);
                exited.store(true, Ordering::SeqCst);
                wake();
            })?;
        }
        self.panes.insert(id, Pane { id, term, pty, writer, exited, selection: None, rect: Rect::default(), program: program.to_string() });
        Ok(id)
    }

    fn current_cwd(&self) -> Option<PathBuf> {
        let id = self.active_pane_id()?;
        self.panes.get(&id)?.cwd()
    }

    /// Update colors / scrollback used for panes created from now on.
    pub fn set_spawn_colors(&mut self, fg: [u8; 3], bg: [u8; 3], scrollback: usize) {
        self.spawn.fg = fg;
        self.spawn.bg = bg;
        self.spawn.scrollback = scrollback;
        for p in self.panes.values() {
            let mut t = p.term.lock().unwrap();
            t.fg_rgb = fg;
            t.bg_rgb = bg;
        }
    }

    /// Open a tab running a specific program (manual viewer, editor...).
    pub fn new_tab_with(&mut self, program: &str, args: &[String]) -> std::io::Result<()> {
        let cwd = self.current_cwd();
        let id = self.spawn_program(cwd, program, args)?;
        self.push_tab(id);
        Ok(())
    }

    fn push_tab(&mut self, id: PaneId) {
        let at = if self.tabs.is_empty() { 0 } else { (self.active_tab + 1).min(self.tabs.len()) };
        self.tabs.insert(at, Tab { root: Node::Leaf(id), active: id });
        self.active_tab = at;
        self.relayout();
    }

    pub fn new_tab(&mut self) -> std::io::Result<()> {
        let cwd = self.current_cwd();
        let id = self.spawn_pane(cwd)?;
        let at = if self.tabs.is_empty() { 0 } else { self.active_tab + 1 };
        self.tabs.insert(at, Tab { root: Node::Leaf(id), active: id });
        self.active_tab = at;
        self.relayout();
        Ok(())
    }

    pub fn split(&mut self, dir: SplitDir) -> std::io::Result<()> {
        let Some(cur) = self.active_pane_id() else { return Ok(()) };
        let cwd = self.current_cwd();
        let id = self.spawn_pane(cwd)?;
        let tab = &mut self.tabs[self.active_tab];
        let _ = tab.root.insert(cur, Node::Leaf(id), dir, false);
        tab.active = id;
        self.relayout();
        Ok(())
    }

    fn tab_of(&self, id: PaneId) -> Option<usize> {
        self.tabs.iter().position(|t| t.panes().contains(&id))
    }

    /// Take a pane out of its tab's tree (the pane keeps running).
    /// Removes the tab if it becomes empty and keeps `active_tab` valid.
    fn unlink(&mut self, id: PaneId) -> bool {
        let Some(ti) = self.tab_of(id) else { return false };
        let active_id = self.tabs.get(self.active_tab).map(|t| t.active);
        let tab = &mut self.tabs[ti];
        if matches!(tab.root, Node::Leaf(x) if x == id) {
            self.tabs.remove(ti);
            if ti < self.active_tab || self.active_tab >= self.tabs.len() {
                self.active_tab = self.active_tab.saturating_sub(1);
            }
        } else {
            let order = tab.panes();
            let pos = order.iter().position(|&p| p == id).unwrap_or(0);
            tab.root.remove(id);
            if tab.active == id {
                let rest = tab.panes();
                tab.active = rest[pos.saturating_sub(1).min(rest.len() - 1)];
            }
        }
        let _ = active_id;
        true
    }

    /// Move a pane out of a split into its own new tab (after the current one).
    pub fn detach_pane(&mut self, id: PaneId) {
        let Some(ti) = self.tab_of(id) else { return };
        if self.tabs[ti].panes().len() < 2 {
            return;
        }
        self.unlink(id);
        self.active_tab = ti.min(self.tabs.len() - 1);
        self.push_tab(id);
    }

    /// Move a pane next to another pane (any tab).
    pub fn move_pane(&mut self, id: PaneId, target: PaneId, side: Side) {
        if id == target || self.tab_of(id).is_none() || self.tab_of(target).is_none() {
            return;
        }
        self.unlink(id);
        let Some(ti) = self.tab_of(target) else { return };
        let (dir, first) = side.split();
        let tab = &mut self.tabs[ti];
        let _ = tab.root.insert(target, Node::Leaf(id), dir, first);
        tab.active = id;
        self.active_tab = ti;
        self.relayout();
    }

    /// Merge every pane of tab `src` next to pane `target` (in another tab).
    pub fn merge_tab(&mut self, src: usize, target: PaneId, side: Side) {
        let Some(ti) = self.tab_of(target) else { return };
        if src >= self.tabs.len() || src == ti {
            return;
        }
        let tab = self.tabs.remove(src);
        let moved_active = tab.active;
        let ti = if src < ti { ti - 1 } else { ti };
        let (dir, first) = side.split();
        let t = &mut self.tabs[ti];
        let _ = t.root.insert(target, tab.root, dir, first);
        t.active = moved_active;
        self.active_tab = ti;
        self.relayout();
    }

    /// Reorder tabs.
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from >= self.tabs.len() || to >= self.tabs.len() || from == to {
            return;
        }
        let t = self.tabs.remove(from);
        self.tabs.insert(to, t);
        self.active_tab = to;
        self.relayout();
    }

    /// Drag a split line (ratio from the pointer position).
    pub fn set_divider(&mut self, d: &Divider, x: i32, y: i32) {
        let r = match d.dir {
            SplitDir::Horizontal => (x - d.area.x) as f32 / d.area.w.max(1) as f32,
            SplitDir::Vertical => (y - d.area.y) as f32 / d.area.h.max(1) as f32,
        };
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.root.set_ratio(&d.path, r);
        }
        self.relayout();
    }

    pub fn close_pane(&mut self, id: PaneId) {
        let Some(ti) = self.tabs.iter().position(|t| t.panes().contains(&id)) else { return };
        self.panes.remove(&id);
        let tab = &mut self.tabs[ti];
        if matches!(tab.root, Node::Leaf(x) if x == id) {
            self.tabs.remove(ti);
            if self.active_tab >= self.tabs.len() && !self.tabs.is_empty() {
                self.active_tab = self.tabs.len() - 1;
            } else if ti < self.active_tab {
                self.active_tab -= 1;
            }
        } else {
            let order = tab.panes();
            let pos = order.iter().position(|&p| p == id).unwrap_or(0);
            tab.root.remove(id);
            if tab.active == id {
                let rest = tab.panes();
                tab.active = rest[pos.saturating_sub(1).min(rest.len() - 1)];
            }
        }
        self.relayout();
    }

    pub fn close_tab(&mut self) {
        if let Some(tab) = self.tabs.get(self.active_tab) {
            for id in tab.panes() {
                self.close_pane(id);
            }
        }
    }

    /// Drop panes whose process has exited.
    pub fn reap(&mut self) -> bool {
        let dead: Vec<PaneId> = self.panes.values().filter(|p| p.exited.load(Ordering::SeqCst)).map(|p| p.id).collect();
        for id in &dead {
            self.close_pane(*id);
        }
        !dead.is_empty()
    }

    pub fn select_tab(&mut self, i: usize) {
        if i < self.tabs.len() {
            self.active_tab = i;
            self.relayout();
        }
    }

    pub fn cycle_tab(&mut self, delta: isize) {
        let n = self.tabs.len() as isize;
        if n > 0 {
            self.select_tab((self.active_tab as isize + delta).rem_euclid(n) as usize);
        }
    }

    pub fn cycle_pane(&mut self, delta: isize) {
        let Some(tab) = self.tabs.get_mut(self.active_tab) else { return };
        let order = tab.panes();
        let pos = order.iter().position(|&p| p == tab.active).unwrap_or(0) as isize;
        tab.active = order[(pos + delta).rem_euclid(order.len() as isize) as usize];
    }

    pub fn focus(&mut self, id: PaneId) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            if tab.panes().contains(&id) {
                tab.active = id;
            }
        }
    }

    /// Move focus to the nearest pane in a direction (dx, dy are -1/0/1).
    pub fn focus_dir(&mut self, dx: i32, dy: i32) {
        let Some(cur) = self.active_pane_id() else { return };
        let Some(&(_, r)) = self.layout.panes.iter().find(|(id, _)| *id == cur) else { return };
        let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
        let best = self
            .layout
            .panes
            .iter()
            .filter(|(id, _)| *id != cur)
            .filter(|(_, o)| {
                (dx < 0 && o.x + o.w <= r.x) || (dx > 0 && o.x >= r.x + r.w) || (dy < 0 && o.y + o.h <= r.y) || (dy > 0 && o.y >= r.y + r.h)
            })
            .min_by_key(|(_, o)| {
                let (ox, oy) = (o.x + o.w / 2, o.y + o.h / 2);
                let primary = if dx != 0 { (ox - cx).abs() } else { (oy - cy).abs() };
                let secondary = if dx != 0 { (oy - cy).abs() } else { (ox - cx).abs() };
                primary + secondary * 2
            })
            .map(|(id, _)| *id);
        if let Some(id) = best {
            self.focus(id);
        }
    }

    pub fn set_metrics(&mut self, m: Metrics) {
        self.metrics = m;
        self.relayout();
    }

    /// Recompute rectangles and resize terminals / ptys to fit.
    pub fn relayout(&mut self) {
        let m = self.metrics;
        let mut layout = Layout::default();
        let mut top = 0;
        if self.tabs.len() > 1 || m.always_bar {
            let bar = Rect { x: 0, y: 0, w: m.width, h: m.tab_bar_h };
            layout.tab_bar = Some(bar);
            top = m.tab_bar_h;
            let n = self.tabs.len().max(1) as i32;
            let left = m.bar_left.max(m.padding);
            let btn = m.tab_bar_h;
            let win_w = if m.window_buttons { btn * 3 / 2 * 3 } else { 0 };
            let right = m.width - win_w - if m.window_buttons { 0 } else { m.padding };
            if m.window_buttons {
                let bw = btn * 3 / 2;
                for (k, kind) in [WinButton::Minimize, WinButton::Maximize, WinButton::Close].into_iter().enumerate() {
                    layout.window_buttons.push((Rect { x: right + k as i32 * bw, y: 0, w: bw, h: btn }, kind));
                }
            }
            // Linux shows text buttons: size them to the translated label plus a cell each side.
            let text_w = |s: &'static str| (unicode_width::UnicodeWidthStr::width(crate::i18n::t(s)) as i32 + 2) * m.cell_w;
            let menu_w = if cfg!(target_os = "linux") { btn.max(text_w("Menu")) } else { btn };
            let edit_w = if cfg!(target_os = "linux") { btn.max(text_w("Edit")) } else { 0 };
            let menu_x = right - menu_w;
            let edit_x = menu_x - edit_w;
            let avail = edit_x - left - btn;
            let max_w = m.cell_w * 28;
            let tw = (avail / n).min(max_w).max(m.cell_w * 6);
            for i in 0..self.tabs.len() {
                layout.tabs.push((Rect { x: left + i as i32 * tw, y: 0, w: tw, h: m.tab_bar_h }, i));
            }
            let plus_x = (left + n * tw).min(edit_x - btn);
            layout.new_tab_button = Some(Rect { x: plus_x, y: 0, w: btn, h: btn });
            layout.menu_button = Some(Rect { x: menu_x, y: 0, w: menu_w, h: btn });
            if edit_w > 0 {
                layout.edit_button = Some(Rect { x: edit_x, y: 0, w: edit_w, h: btn });
            }
        }
        if let Some(tab) = self.tabs.get(self.active_tab) {
            let area = Rect { x: 0, y: top, w: m.width, h: (m.height - top).max(1) };
            tab.root.layout(area, m.gap, &mut Vec::new(), &mut layout.panes, &mut layout.dividers);
        }
        for (id, r) in &layout.panes {
            if let Some(p) = self.panes.get_mut(id) {
                p.rect = *r;
                let cols = ((r.w - 2 * m.padding) / m.cell_w.max(1)).max(2);
                let rows = ((r.h - 2 * m.padding) / m.cell_h.max(1)).max(1);
                let mut t = p.term.lock().unwrap();
                let changed = t.cols != cols as usize || t.rows != rows as usize;
                t.resize(cols as usize, rows as usize, m.cell_w as u32, m.cell_h as u32);
                drop(t);
                if changed {
                    p.pty.resize(cols as u16, rows as u16, (cols * m.cell_w) as u16, (rows * m.cell_h) as u16);
                }
            }
        }
        self.layout = layout;
        (self.wake)();
    }

    /// Pane and cell under a pixel position (cell may be clamped).
    pub fn hit(&self, x: i32, y: i32) -> Option<(PaneId, usize, usize)> {
        let m = self.metrics;
        let (id, r) = self.layout.panes.iter().find(|(_, r)| r.contains(x, y))?;
        let p = self.panes.get(id)?;
        let t = p.term.lock().unwrap();
        let col = ((x - r.x - m.padding).max(0) / m.cell_w.max(1)) as usize;
        let row = ((y - r.y - m.padding).max(0) / m.cell_h.max(1)) as usize;
        Some((*id, col.min(t.cols - 1), row.min(t.rows - 1)))
    }

    pub fn tab_at(&self, x: i32, y: i32) -> Option<usize> {
        self.layout.tabs.iter().find(|(r, _)| r.contains(x, y)).map(|(_, i)| *i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaves(n: &Node) -> Vec<PaneId> {
        let mut v = Vec::new();
        n.leaves(&mut v);
        v
    }

    #[test]
    fn insert_and_remove() {
        let mut n = Node::Leaf(1);
        n.insert(1, Node::Leaf(2), SplitDir::Horizontal, false).ok().unwrap();
        n.insert(2, Node::Leaf(3), SplitDir::Vertical, true).ok().unwrap();
        assert_eq!(leaves(&n), vec![1, 3, 2]);
        assert!(n.remove(3));
        assert_eq!(leaves(&n), vec![1, 2]);
        assert!(n.insert(9, Node::Leaf(4), SplitDir::Vertical, false).is_err());
    }

    #[test]
    fn divider_paths_and_ratio() {
        let mut n = Node::Leaf(1);
        n.insert(1, Node::Leaf(2), SplitDir::Horizontal, false).ok().unwrap();
        n.insert(2, Node::Leaf(3), SplitDir::Vertical, false).ok().unwrap();
        let (mut out, mut divs) = (Vec::new(), Vec::new());
        n.layout(Rect { x: 0, y: 0, w: 101, h: 101 }, 1, &mut Vec::new(), &mut out, &mut divs);
        assert_eq!(divs.len(), 2);
        assert_eq!(divs[1].path, vec![1]);
        n.set_ratio(&[], 0.25);
        let (mut out2, mut divs2) = (Vec::new(), Vec::new());
        n.layout(Rect { x: 0, y: 0, w: 101, h: 101 }, 1, &mut Vec::new(), &mut out2, &mut divs2);
        assert_eq!(out2[0].1.w, 25);
    }

    #[test]
    fn side_nearest() {
        let r = Rect { x: 0, y: 0, w: 100, h: 100 };
        assert_eq!(Side::nearest(r, 5, 50), Side::Left);
        assert_eq!(Side::nearest(r, 50, 95), Side::Bottom);
        assert_eq!(Side::Right.half(r), Rect { x: 50, y: 0, w: 50, h: 100 });
    }

    #[test]
    fn pty_writer_never_blocks() {
        use std::os::fd::FromRawFd;
        let mut fds = [0; 2];
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let mut r = unsafe { File::from_raw_fd(fds[0]) };
        let w = PtyWriter::spawn(unsafe { File::from_raw_fd(fds[1]) }, 0).unwrap();
        // nobody reads: 10 MB of replies must not block, and only ~1 MB waits
        let start = std::time::Instant::now();
        for _ in 0..1000 {
            w.send(&[b'x'; 10 * 1024], MAX_QUEUED_REPLIES);
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(1));
        assert!(w.queued.load(Ordering::SeqCst) <= MAX_QUEUED_REPLIES);
        // once the program reads, everything queued arrives
        let want = w.queued.load(Ordering::SeqCst) + 64 * 1024;
        drop(w);
        let mut got = Vec::new();
        r.read_to_end(&mut got).unwrap();
        assert!(got.len() <= want && got.len() >= MAX_QUEUED_REPLIES - 10 * 1024);
    }

}
