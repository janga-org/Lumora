//! Multiplexer: panes (terminal + pty), split trees, tabs and layout.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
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

pub struct Pane {
    pub id: PaneId,
    pub term: Arc<Mutex<Terminal>>,
    pty: Pty,
    writer: File,
    pub exited: Arc<AtomicBool>,
    pub selection: Option<Selection>,
    /// Outer rectangle (including padding) in physical pixels.
    pub rect: Rect,
    pub program: String,
}

impl Pane {
    pub fn write(&mut self, data: &[u8]) {
        if !data.is_empty() {
            let _ = self.writer.write_all(data);
        }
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

    fn split(&mut self, target: PaneId, new: PaneId, dir: SplitDir) -> bool {
        match self {
            Node::Leaf(id) if *id == target => {
                *self = Node::Split { dir, ratio: 0.5, a: Box::new(Node::Leaf(target)), b: Box::new(Node::Leaf(new)) };
                true
            }
            Node::Leaf(_) => false,
            Node::Split { a, b, .. } => a.split(target, new, dir) || b.split(target, new, dir),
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

    fn layout(&self, r: Rect, gap: i32, out: &mut Vec<(PaneId, Rect)>, dividers: &mut Vec<Rect>) {
        match self {
            Node::Leaf(id) => out.push((*id, r)),
            Node::Split { dir, ratio, a, b } => match dir {
                SplitDir::Horizontal => {
                    let wa = ((r.w - gap) as f32 * ratio).round() as i32;
                    let ra = Rect { w: wa, ..r };
                    let rb = Rect { x: r.x + wa + gap, w: r.w - wa - gap, ..r };
                    dividers.push(Rect { x: r.x + wa, w: gap, ..r });
                    a.layout(ra, gap, out, dividers);
                    b.layout(rb, gap, out, dividers);
                }
                SplitDir::Vertical => {
                    let ha = ((r.h - gap) as f32 * ratio).round() as i32;
                    let ra = Rect { h: ha, ..r };
                    let rb = Rect { y: r.y + ha + gap, h: r.h - ha - gap, ..r };
                    dividers.push(Rect { y: r.y + ha, h: gap, ..r });
                    a.layout(ra, gap, out, dividers);
                    b.layout(rb, gap, out, dividers);
                }
            },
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
}

#[derive(Default)]
pub struct Layout {
    pub tab_bar: Option<Rect>,
    pub tabs: Vec<(Rect, usize)>,
    pub panes: Vec<(PaneId, Rect)>,
    pub dividers: Vec<Rect>,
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
        let m = self.metrics;
        let (cols, rows) = (80u16, 24u16);
        let (pty, mut child) = Pty::spawn(&self.spawn.program, &self.spawn.args, cwd.as_deref(), cols, rows, (cols as i32 * m.cell_w) as u16, (rows as i32 * m.cell_h) as u16)?;
        let id = self.next_id;
        self.next_id += 1;
        let mut term = Terminal::new(cols as usize, rows as usize, self.spawn.scrollback);
        term.fg_rgb = self.spawn.fg;
        term.bg_rgb = self.spawn.bg;
        let term = Arc::new(Mutex::new(term));
        let exited = Arc::new(AtomicBool::new(false));
        let mut reader = pty.reader()?;
        let mut replies = pty.writer()?;
        let writer = pty.writer()?;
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
                            if !out.is_empty() {
                                let _ = replies.write_all(&out);
                            }
                            wake();
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
                let _ = child.wait();
                exited.store(true, Ordering::SeqCst);
                wake();
            })?;
        }
        self.panes.insert(id, Pane { id, term, pty, writer, exited, selection: None, rect: Rect::default(), program: self.spawn.program.clone() });
        Ok(id)
    }

    fn current_cwd(&self) -> Option<PathBuf> {
        let id = self.active_pane_id()?;
        self.panes.get(&id)?.cwd()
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
        tab.root.split(cur, id, dir);
        tab.active = id;
        self.relayout();
        Ok(())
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
            let max_w = m.cell_w * 28;
            let tw = ((m.width - left - m.padding) / n).min(max_w).max(m.cell_w * 4);
            for i in 0..self.tabs.len() {
                layout.tabs.push((Rect { x: left + i as i32 * tw, y: 0, w: tw, h: m.tab_bar_h }, i));
            }
        }
        if let Some(tab) = self.tabs.get(self.active_tab) {
            let area = Rect { x: 0, y: top, w: m.width, h: (m.height - top).max(1) };
            tab.root.layout(area, m.gap, &mut layout.panes, &mut layout.dividers);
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
