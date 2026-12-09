//! Configuration file (`~/.config/lumora/lumora.toml`).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// User interface language: en zh ja vi ko, or "auto" (system locale).
    pub language: String,
    /// Built-in color theme (see `THEMES`); a [colors] table overrides it.
    pub theme: String,
    /// Font families tried in order; system fallbacks are appended.
    pub font_family: Vec<String>,
    /// Font size in points (logical pixels).
    pub font_size: f32,
    /// Line height multiplier.
    pub line_height: f32,
    /// Program to run instead of the login shell.
    pub shell: Option<String>,
    pub shell_args: Vec<String>,
    pub scrollback_lines: usize,
    /// Padding around the terminal grid, in logical pixels.
    pub padding: u32,
    pub initial_cols: u16,
    pub initial_rows: u16,
    /// "auto" (GPU, falling back to CPU), "gpu" or "cpu".
    pub renderer: String,
    /// Bold text uses the bright variant of the first 8 colors.
    pub bold_is_bright: bool,
    /// macOS: which Option keys act as Alt ("none", "left", "right", "both").
    pub macos_option_as_alt: String,
    pub cursor_style: String,
    /// Copy text to the clipboard as soon as it is selected.
    pub copy_on_select: bool,
    /// Draw programming ligatures (=> != …) when the font has them.
    pub ligatures: bool,
    /// Linux framebuffer: leader key (default ctrl+b, like tmux).
    pub fb_leader: String,
    /// Linux framebuffer: font size in pixels (0 = font_size).
    pub fb_font_size: f32,
    /// Linux framebuffer: mouse device ("" = none).
    pub fb_mouse: String,
    /// "auto" (macOS: tabs in the title bar; Linux: system title bar),
    /// "system" (always the system title bar) or "lumora" (Lumora draws
    /// the window buttons in the tab bar).
    pub window_decorations: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colors: Option<Colors>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<KeyBinding>,
    /// File this configuration was read from (and is saved to).
    #[serde(skip)]
    pub path: PathBuf,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Colors {
    pub foreground: String,
    pub background: String,
    pub cursor: String,
    pub cursor_text: String,
    pub selection_background: String,
    pub selection_foreground: String,
    pub tab_bar: String,
    pub tab_active: String,
    pub tab_inactive_text: String,
    pub split: String,
    /// 16 ANSI colors: black red green yellow blue magenta cyan white, then bright.
    pub palette: Vec<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct KeyBinding {
    /// e.g. "super+t", "ctrl+shift+d"
    pub key: String,
    /// e.g. "new_tab", "split_horizontal", "none", "send_text"
    pub action: String,
    /// What "send_text" types into the terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// A built-in theme: id, display name, then fg bg cursor cursor_text sel_bg sel_fg
/// tab_bar tab_active tab_inactive_text split, then 16 palette colors.
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub ui: [&'static str; 10],
    pub palette: [&'static str; 16],
}

pub const THEMES: &[Theme] = &[
    Theme {
        id: "lumora-dark",
        name: "Lumora Dark",
        ui: ["#d8dee9", "#1b1e26", "#f0c674", "#1b1e26", "#3e4a61", "#ffffff", "#12141a", "#2c3242", "#7a8296", "#3b4252"],
        palette: [
            "#2e3440", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#d8dee9",
            "#5c6370", "#ff7a85", "#b5e890", "#ffd68a", "#7cc4ff", "#de95f0", "#7fd4df", "#ffffff",
        ],
    },
    Theme {
        id: "lumora-light",
        name: "Lumora Light",
        ui: ["#2b303b", "#f7f6f2", "#c2410c", "#ffffff", "#cfd8e6", "#1b1e26", "#e9e7e0", "#ffffff", "#7b7f8a", "#d5d2c8"],
        palette: [
            "#2b303b", "#c8303b", "#3f8f2e", "#a86b00", "#2a64c5", "#9a3fbf", "#11808a", "#a8acb5",
            "#5f6472", "#e0404c", "#52a83c", "#c68400", "#3d7be0", "#b356d8", "#1a9aa6", "#2b303b",
        ],
    },
    Theme {
        id: "midnight",
        name: "Midnight (deep blue)",
        ui: ["#c8d3f5", "#0f1424", "#7fdbff", "#0f1424", "#2a3557", "#ffffff", "#0a0e1a", "#1d2640", "#6b7699", "#25304f"],
        palette: [
            "#1b2238", "#ff6e7f", "#8ee3a4", "#ffd479", "#6fa8ff", "#c099ff", "#6fe0e8", "#c8d3f5",
            "#4b5577", "#ff8f9c", "#a9f0bc", "#ffe29e", "#93bfff", "#d4b8ff", "#93ecf2", "#ffffff",
        ],
    },
    Theme {
        id: "ember",
        name: "Ember (warm brown)",
        ui: ["#ebdbc7", "#201a16", "#ff9f43", "#201a16", "#4a3a2e", "#ffffff", "#17120f", "#352a22", "#8f7f70", "#43362c"],
        palette: [
            "#2e2520", "#e76f51", "#a7c957", "#f4a261", "#7ea8be", "#d08bb6", "#7fc8a9", "#ebdbc7",
            "#6e5e52", "#ff8a6b", "#c3e07a", "#ffbe85", "#9cc4d8", "#e8a8cf", "#9fe0c3", "#fff5e8",
        ],
    },
    Theme {
        id: "forest",
        name: "Forest (deep green)",
        ui: ["#d3e4d0", "#141d18", "#b8e986", "#141d18", "#2f4a3a", "#ffffff", "#0e1511", "#22332a", "#71877a", "#2c3d33"],
        palette: [
            "#1f2b24", "#e57373", "#8bd17c", "#e6c86e", "#6cb2d9", "#c49be0", "#64c9b4", "#d3e4d0",
            "#56685d", "#ff9090", "#a9e89b", "#f5dc8f", "#8ccbec", "#d9b6f0", "#88e0cd", "#f2fff0",
        ],
    },
    Theme {
        id: "paper",
        name: "Paper (soft cream)",
        ui: ["#3b3428", "#f4ecd8", "#8a5a2b", "#f4ecd8", "#e0d2b0", "#2a241a", "#e8dec6", "#fbf6ea", "#8b8170", "#d6cbb0"],
        palette: [
            "#3b3428", "#b5452f", "#5c7f2a", "#9a6b12", "#3d6592", "#8a4f8f", "#2f7b72", "#a39a86",
            "#6f6656", "#cf573e", "#6f9a33", "#b8821a", "#4f7cb0", "#a462a9", "#3b958a", "#3b3428",
        ],
    },
];

impl Theme {
    pub fn colors(&self) -> Colors {
        let u = |i: usize| self.ui[i].to_string();
        Colors {
            foreground: u(0),
            background: u(1),
            cursor: u(2),
            cursor_text: u(3),
            selection_background: u(4),
            selection_foreground: u(5),
            tab_bar: u(6),
            tab_active: u(7),
            tab_inactive_text: u(8),
            split: u(9),
            palette: self.palette.iter().map(|s| s.to_string()).collect(),
        }
    }

    pub fn find(id: &str) -> &'static Theme {
        THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0])
    }
}

impl Default for Colors {
    fn default() -> Self {
        THEMES[0].colors()
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            language: "en".into(),
            theme: "lumora-dark".into(),
            font_family: Vec::new(),
            font_size: if cfg!(target_os = "linux") { 12.0 } else { 14.0 },
            line_height: 1.15,
            shell: None,
            shell_args: Vec::new(),
            scrollback_lines: 10_000,
            padding: 6,
            initial_cols: if cfg!(target_os = "linux") { 80 } else { 100 },
            initial_rows: if cfg!(target_os = "linux") { 24 } else { 30 },
            renderer: "auto".into(),
            bold_is_bright: true,
            macos_option_as_alt: "left".into(),
            cursor_style: "block".into(),
            copy_on_select: false,
            ligatures: true,
            fb_leader: "ctrl+b".into(),
            fb_font_size: 0.0,
            fb_mouse: "/dev/input/mice".into(),
            window_decorations: "auto".into(),
            colors: None,
            keys: Vec::new(),
            path: config_path(),
        }
    }
}

pub fn config_path() -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(x).join("lumora/lumora.toml");
    }
    dirs::home_dir().unwrap_or_default().join(".config/lumora/lumora.toml")
}

impl Config {
    /// Load the config file; errors are reported and defaults are used.
    pub fn load(path: Option<PathBuf>) -> Config {
        let path = path.unwrap_or_else(config_path);
        let mut c = match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Config>(&text) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("lumora: {}: {}", path.display(), e);
                    Config::default()
                }
            },
            Err(_) => Config::default(),
        };
        c.path = path;
        c
    }

    /// Effective colors: the [colors] table, or the theme.
    pub fn colors(&self) -> Colors {
        self.colors.clone().unwrap_or_else(|| Theme::find(&self.theme).colors())
    }

    /// Write the configuration back to its file (keeps a .bak of the old one).
    pub fn save(&self) -> Result<(), String> {
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        if self.path.exists() {
            let _ = std::fs::copy(&self.path, self.path.with_extension("toml.bak"));
        }
        let header = "# Lumora configuration (saved from Preferences). See `lumora --print-config`.\n\n";
        std::fs::write(&self.path, format!("{}{}", header, text)).map_err(|e| format!("{}: {}", self.path.display(), e))
    }
}

/// Parse "#rrggbb" (or "rrggbb").
pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

pub fn default_config_text() -> String {
    let defaults = Config::default();
    DEFAULT_CONFIG
        .replace("@FONT_SIZE@", &format!("{:.1}", defaults.font_size))
        .replace("@INITIAL_COLS@", &defaults.initial_cols.to_string())
        .replace("@INITIAL_ROWS@", &defaults.initial_rows.to_string())
}

const DEFAULT_CONFIG: &str = r##"# Lumora configuration — ~/.config/lumora/lumora.toml
# Every key is optional; remove what you do not need.

language = "en"           # en | zh | ja | vi | ko | auto (system locale)

# font_family = ["JetBrains Mono", "D2Coding"]   # tried first, system fallbacks follow
font_size = @FONT_SIZE@          # points
line_height = 1.15
# shell = "/bin/zsh"      # default: your login shell
# shell_args = []
scrollback_lines = 10000
padding = 6
initial_cols = @INITIAL_COLS@
initial_rows = @INITIAL_ROWS@
renderer = "auto"         # auto = GPU, falls back to CPU; or "gpu" / "cpu"
bold_is_bright = true
macos_option_as_alt = "left"   # none | left | right | both
cursor_style = "block"    # block | underline | bar
copy_on_select = false
ligatures = true          # draw => != -> … as one glyph when the font has them
fb_leader = "ctrl+b"      # Linux framebuffer mode leader key
fb_font_size = 0          # Linux framebuffer font size in px (0 = font_size)
fb_mouse = "/dev/input/mice"   # Linux framebuffer mouse ("" = no mouse)
window_decorations = "auto"    # auto | system | lumora (Lumora draws the window buttons)
theme = "lumora-dark"     # lumora-dark lumora-light midnight ember forest paper

# A [colors] table replaces the theme completely:
# [colors]
# foreground = "#d8dee9"
# background = "#1b1e26"
# cursor = "#f0c674"
# cursor_text = "#1b1e26"
# selection_background = "#3e4a61"
# selection_foreground = "#ffffff"
# tab_bar = "#12141a"
# tab_active = "#2c3242"
# tab_inactive_text = "#7a8296"
# split = "#3b4252"
# palette = [
#   "#2e3440", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#d8dee9",
#   "#5c6370", "#ff7a85", "#b5e890", "#ffd68a", "#7cc4ff", "#de95f0", "#7fd4df", "#ffffff",
# ]

# Extra key bindings (override the defaults). Modifiers: super ctrl alt shift.
# Actions: new_tab close_pane close_tab next_tab prev_tab tab_1..tab_9
#   split_horizontal split_vertical next_pane prev_pane
#   focus_left focus_right focus_up focus_down
#   copy paste font_bigger font_smaller font_reset
#   scroll_page_up scroll_page_down clear_scrollback toggle_fullscreen quit
#   preferences manual about menu detach_pane merge_tab select_all find none
# [[keys]]
# key = "super+shift+enter"
# action = "split_vertical"
"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_parses() {
        let c: Config = toml::from_str(&default_config_text()).unwrap();
        let defaults = Config::default();
        assert_eq!((c.font_size, c.initial_cols, c.initial_rows), (defaults.font_size, defaults.initial_cols, defaults.initial_rows));
        assert_eq!(c.colors().palette.len(), 16);
        assert_eq!(c.renderer, "auto");
    }

    #[test]
    fn themes_are_valid() {
        for t in THEMES {
            for s in t.ui.iter().chain(t.palette.iter()) {
                assert!(parse_hex(s).is_some(), "{} {}", t.id, s);
            }
        }
    }

    #[test]
    fn save_roundtrip() {
        let dir = std::env::temp_dir().join(format!("lumora-cfg-{}", std::process::id()));
        let mut c = Config { path: dir.join("lumora.toml"), ..Config::default() };
        c.font_size = 17.0;
        c.theme = "paper".into();
        c.save().unwrap();
        let back = Config::load(Some(c.path.clone()));
        assert_eq!(back.font_size, 17.0);
        assert_eq!(back.colors().background, "#f4ecd8");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn hex() {
        assert_eq!(parse_hex("#0a0b0c"), Some([10, 11, 12]));
        assert_eq!(parse_hex("bad"), None);
    }
}
