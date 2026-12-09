//! Configuration file (`~/.config/lumora/lumora.toml`).

use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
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
    /// Linux framebuffer: leader key (default ctrl+b, like tmux).
    pub fb_leader: String,
    /// Linux framebuffer: font size in pixels (0 = font_size).
    pub fb_font_size: f32,
    pub colors: Colors,
    pub keys: Vec<KeyBinding>,
}

#[derive(Deserialize, Clone, Debug)]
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

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct KeyBinding {
    /// e.g. "super+t", "ctrl+shift+d"
    pub key: String,
    /// e.g. "new_tab", "split_horizontal", "none"
    pub action: String,
}

impl Default for Colors {
    fn default() -> Self {
        Colors {
            foreground: "#d8dee9".into(),
            background: "#1b1e26".into(),
            cursor: "#f0c674".into(),
            cursor_text: "#1b1e26".into(),
            selection_background: "#3e4a61".into(),
            selection_foreground: "#ffffff".into(),
            tab_bar: "#12141a".into(),
            tab_active: "#2c3242".into(),
            tab_inactive_text: "#7a8296".into(),
            split: "#3b4252".into(),
            palette: [
                "#2e3440", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#d8dee9",
                "#5c6370", "#ff7a85", "#b5e890", "#ffd68a", "#7cc4ff", "#de95f0", "#7fd4df", "#ffffff",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            font_family: Vec::new(),
            font_size: 14.0,
            line_height: 1.15,
            shell: None,
            shell_args: Vec::new(),
            scrollback_lines: 10_000,
            padding: 6,
            initial_cols: 100,
            initial_rows: 30,
            renderer: "auto".into(),
            bold_is_bright: true,
            macos_option_as_alt: "left".into(),
            cursor_style: "block".into(),
            copy_on_select: false,
            fb_leader: "ctrl+b".into(),
            fb_font_size: 0.0,
            colors: Colors::default(),
            keys: Vec::new(),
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
        match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Config>(&text) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("lumora: {}: {}", path.display(), e);
                    Config::default()
                }
            },
            Err(_) => Config::default(),
        }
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

pub const DEFAULT_CONFIG: &str = r##"# Lumora configuration — ~/.config/lumora/lumora.toml
# Every key is optional; remove what you do not need.

# font_family = ["JetBrains Mono", "D2Coding"]   # tried first, system fallbacks follow
font_size = 14.0          # points (logical pixels)
line_height = 1.15
# shell = "/bin/zsh"      # default: your login shell
# shell_args = []
scrollback_lines = 10000
padding = 6
initial_cols = 100
initial_rows = 30
renderer = "auto"         # auto = GPU, falls back to CPU; or "gpu" / "cpu"
bold_is_bright = true
macos_option_as_alt = "left"   # none | left | right | both
cursor_style = "block"    # block | underline | bar
copy_on_select = false
fb_leader = "ctrl+b"      # Linux framebuffer mode leader key
fb_font_size = 0          # Linux framebuffer font size in px (0 = font_size)

[colors]
foreground = "#d8dee9"
background = "#1b1e26"
cursor = "#f0c674"
cursor_text = "#1b1e26"
selection_background = "#3e4a61"
selection_foreground = "#ffffff"
tab_bar = "#12141a"
tab_active = "#2c3242"
tab_inactive_text = "#7a8296"
split = "#3b4252"
palette = [
  "#2e3440", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#d8dee9",
  "#5c6370", "#ff7a85", "#b5e890", "#ffd68a", "#7cc4ff", "#de95f0", "#7fd4df", "#ffffff",
]

# Extra key bindings (override the defaults). Modifiers: super ctrl alt shift.
# Actions: new_tab close_pane close_tab next_tab prev_tab tab_1..tab_9
#   split_horizontal split_vertical next_pane prev_pane
#   focus_left focus_right focus_up focus_down
#   copy paste font_bigger font_smaller font_reset
#   scroll_page_up scroll_page_down clear_scrollback toggle_fullscreen quit none
# [[keys]]
# key = "super+shift+enter"
# action = "split_vertical"
"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_parses() {
        let c: Config = toml::from_str(DEFAULT_CONFIG).unwrap();
        assert_eq!(c.colors.palette.len(), 16);
        assert_eq!(c.renderer, "auto");
    }

    #[test]
    fn hex() {
        assert_eq!(parse_hex("#0a0b0c"), Some([10, 11, 12]));
        assert_eq!(parse_hex("bad"), None);
    }
}
