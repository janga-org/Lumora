[English](MANUAL.md) · [中文](MANUAL.zh.md) · [日本語](MANUAL.ja.md) · [Tiếng Việt](MANUAL.vi.md) · [한국어](MANUAL.ko.md)

# Lumora Manual

Lumora is a GPU-accelerated terminal for macOS and Linux (x86_64, arm64 and riscv64). It has tabs and split panes, mouse-driven tab merging and splitting, inline images (Kitty, iTerm2, Sixel), Tektronix 4010/4014 and ReGIS vector graphics, and a Linux framebuffer mode that runs without X11 or Wayland. Menus, preferences and this manual are available in English, Chinese, Japanese, Vietnamese and Korean.

## 1. Getting started

- macOS: move `Lumora.app` to Applications and open it.
- Ubuntu: `sudo apt install ./lumora_<version>_ubuntu24.04_<arch>.deb` (amd64, arm64, riscv64).
- Other Linux: copy `lumora-linux-<arch>` to a folder on your `PATH` as `lumora` and run it.
- Lumora starts your login shell. Run another program with `lumora -e htop`.

| Command | Meaning |
| --- | --- |
| `lumora` | Start the login shell |
| `lumora -e program args…` | Run a program instead of the shell |
| `lumora --config file` | Use another configuration file |
| `lumora --renderer auto/gpu/cpu` | Choose the renderer (same as `LUMORA_RENDERER`) |
| `lumora --fb [/dev/fb0]` | Linux framebuffer mode |
| `lumora --print-config` | Print a commented default configuration |
| `lumora -V` / `-h` | Version / help |

## 2. The window

- **Tab bar**: tabs sit side by side at the top. On macOS the bar is merged with the title bar, right of the window buttons.
- **Tabs** show a number and a title; split tabs get a pane count such as `⧉2`. A close button `×` appears on hover.
- **＋ button**: opens a new tab.
- **≡ button**: opens the Lumora menu (new tab, splits, merge, font size, preferences, manual, about, quit).
- **Split lines** between panes light up on hover; drag them to resize.
- **Find** (⌘F, Linux Ctrl+Shift+F): a box at the top right of the pane searches the scrollback, ignoring case. Enter or ↓ goes to the next match, Shift+Enter or ↑ to the previous one, Esc closes. All matches are highlighted.
- **Links**: web addresses in the text and links sent by programs (OSC 8) are underlined. Hold ⌘ (Linux Ctrl) and click to open one; right-click offers "Open Link" and "Copy Link". Only http, https, file, ftp and mailto links are opened; a file link shows the file in its folder instead of opening it, so a link cannot start a program.
- **Notifications**: programs can show a desktop notification with OSC 9 or OSC 777 (at most one per second; Linux uses `notify-send`).
- **Text**: color emoji, combining accents (such as Vietnamese tone marks) and Hangul jamo are composed in their cells. With a font that has them, ligatures such as `->` and `!=` are drawn when "Ligatures" is on.

## 3. Mouse

| Action | Result |
| --- | --- |
| Click a tab | Switch to it |
| Click a tab's `×`, or middle-click it | Close the tab |
| Drag a tab sideways | Reorder tabs |
| Drag a tab down onto a pane | **Merge**: its panes join the visible tab, on the side where you drop |
| Right-click a tab | Tab menu (close, merge with left/right tab, move) |
| Drag empty tab bar space | Move the window (double-click maximizes) |
| Wheel over the tab bar | Switch tabs |
| Drag a split line | Resize panes |
| Drag in a pane | Select text (double-click word, triple-click line) |
| Shift + click | Extend the selection / select while an app uses the mouse |
| Ctrl+Shift + drag (also ⌘⌥ + drag on macOS) | **Move a pane**: drop it next to another pane, or on the tab bar to make it a new tab. Passing over a tab while dragging shows that tab, so panes can move between tabs |
| Right-click in a pane | Pane menu (copy, paste, select all, split, move to new tab, close …) |
| Middle-click | Paste |
| Wheel | Scroll back (full-screen apps get arrow keys or mouse reports) |

While dragging, the drop position is previewed as a highlighted rectangle. Dropping near an edge of a pane (left, right, top or bottom) takes that half.

## 4. Keyboard shortcuts

| Action | macOS | Linux |
| --- | --- | --- |
| New tab | ⌘T | Ctrl+Shift+T |
| Close pane | ⌘W | Ctrl+Shift+W |
| Close tab | ⌘⇧W | Ctrl+Shift+Q |
| Next / previous tab | ⌘⇧] / ⌘⇧[, Ctrl+Tab | Ctrl+Tab, Ctrl+PgDn / PgUp |
| Tab 1–9 | ⌘1 … ⌘9 | Alt+1 … Alt+9 |
| Split left/right | ⌘D | Ctrl+Shift+D |
| Split top/bottom | ⌘⇧D | Ctrl+Shift+E |
| Next / previous pane | ⌘] / ⌘[ | Ctrl+Shift+] / [ |
| Focus pane in a direction | ⌘⌥ arrows | Ctrl+Shift+arrows |
| Move pane to a new tab | ⌘⇧T | Ctrl+Shift+N |
| Merge tab with its neighbour | ⌘⇧M | Ctrl+Shift+M |
| Copy / paste | ⌘C / ⌘V | Ctrl+Shift+C / Ctrl+Shift+V, Ctrl+Insert / Shift+Insert, or the Edit menu |
| Select all | ⌘A | Ctrl+Shift+A |
| Find | ⌘F | Ctrl+Shift+F |
| Font bigger / smaller / reset | ⌘= / ⌘- / ⌘0 | Ctrl+= / Ctrl+- / Ctrl+0 |
| Scroll a page | ⇧PgUp / ⇧PgDn | same |
| Clear scrollback | ⌘K | Ctrl+Shift+K |
| Full screen | ⌘⌃F | F11 |
| Preferences | ⌘, | Ctrl+Shift+, or Ctrl+Shift+P |
| Manual | F1 | F1 |
| Open the menu | (menu bar) | F10 |
| Quit | ⌘Q | close the window |

Shortcuts follow key positions (US layout), so they work with any input source, Korean included. Change them in Preferences → Keyboard shortcuts, or with `[[keys]]` in the configuration (chapter 8). Menus always show the keys in use.

## 5. Menus

On Linux, the tab bar has **Menu** and **Edit** buttons. In framebuffer mode, Ctrl+B then Y copies the selection and Ctrl+B then V pastes from Lumora's clipboard.

- **macOS menu bar**: Lumora (about, preferences, edit/reload configuration, hide, quit) · Shell (new tab, splits, move to new tab, merge, close) · Edit (copy, paste, select all, find, clear scrollback) · View (font size, full screen) · Window · Help (manual).
- **≡ menu / right-click menus** look the same on macOS, Linux and the framebuffer. Pick with the mouse, or with ↑↓ and Enter; Esc closes. A menu taller than the window scrolls with the wheel or the ▲ ▼ arrows.
- **Manual**: F1 opens this manual in the current language; L switches between the five languages.

## 6. Preferences

Open with ⌘, (Linux Ctrl+Shift+,) or "Preferences…" in a menu. Changes apply at once; **Save** writes them to the configuration file so they persist.

| Item | Values |
| --- | --- |
| Language | English · 中文 · 日本語 · Tiếng Việt · 한국어 (menus change at once) |
| Color theme | Lumora Dark · Lumora Light · Midnight · Ember · Forest · Paper |
| Font | Installed font families on Linux, including proportional fonts, or installed monospaced families on macOS. Use Page Up/Down to move through the Linux list. |
| Font size · line height · padding | −/＋. Linux starts at 12 pt with an 80×24 grid by default and limits the opening window to 80% of the display. |
| Cursor shape | block · bar · underline |
| Scrollback lines | 1,000 to 100,000 |
| Bold text in bright colors | on / off |
| Copy on select | on / off |
| Ligatures | on / off |
| Option as Alt (macOS) | left · right · both · none (after restart) |
| Renderer | auto (GPU, else CPU) · GPU · CPU (after restart) |
| Window decorations | auto · system title bar · Lumora tab bar (after restart) |
| Keyboard shortcuts | Change… opens the shortcut list (below) |

On the Orange Pi RV2, automatic mode uses CPU rendering to avoid a crash in the board's PowerVR driver.

Keys: ↑↓ move, ←→ change, S save, Esc close. Buttons: edit configuration file (opens `$EDITOR` in a new tab), defaults, close, save.

### Keyboard shortcuts

Choose **Keyboard shortcuts → Change…** to list every command with its keys. Select a command and press Enter (or click it), then press the new combination; Esc cancels. Letters, Enter, arrows and similar keys need Ctrl, Alt or ⌘ (Super on Linux); function keys work alone. If the key belonged to another command, that command loses it and the status line says so. Del removes a command's shortcut, R restores its default, **Reset All** restores every default. Changes take effect at once and appear in the ≡ menu, the pane menu and the macOS menu bar; **Save** keeps them. On macOS only ⌘ shortcuts appear in the menu bar; the others still work. The list also has Edit Configuration File, Reload Configuration File and Minimize.

**Function keys F1–F12** are listed at the end. For each one, ←→ (or the ‹ › arrows) chooses what it does: send it to the program as usual, type a text, or run any Lumora command. That also replaces a built-in function key, such as F1 for the manual. Enter (or a click on the selected row) types the text: `\n` is Enter, `\t` Tab, `\e` Escape. For example `git status\n` runs the command at once. Del hands the key back to the program, R restores its default. Function key settings apply in both the window and framebuffer modes.

## 7. Images and vector graphics

- **Kitty graphics**: tools such as `kitty +kitten icat picture.png` work (PNG, RGB, RGBA, zlib-compressed `o=z`, chunked transfer, delete, and animation frames).
- **iTerm2 inline images**: `imgcat` and other tools using `ESC ] 1337 ; File=inline=1:…`.
- **Sixel**: `img2sixel`, gnuplot `set term sixelgd`, and more.
- **Tektronix 4010/4014**: entered with `CSI ? 38 h`, left with `ESC ETX`. Try gnuplot `set term tek40xx`. GIN mode (`ESC SUB`) shows a crosshair: move the mouse and press a key to send the position; `ESC ENQ` reports the beam position.
- **ReGIS**: P (position), V (vector), C (circle, arc `C(A…)`, curves `C(B)` / `C(S)` … `C(E)`), F(…) (fill), T (text), S(E) (erase), W(I(…)) (color) and macros (`@:X…@;`, used as `@X`) inside `ESC P p … ESC \`.

Vector pictures are shown over the pane; when drawing has finished, any key or `clear` dismisses them.

## 8. Configuration file

Location: `~/.config/lumora/lumora.toml` (under `XDG_CONFIG_HOME` when set). `lumora --print-config > ~/.config/lumora/lumora.toml` writes a commented default. "Reload configuration" in the menu applies it without restarting.

```toml
language = "en"                 # en | zh | ja | vi | ko | auto
theme = "midnight"              # lumora-dark lumora-light midnight ember forest paper
font_family = ["JetBrains Mono", "D2Coding"]
font_size = 15
line_height = 1.15
padding = 6
cursor_style = "bar"            # block | bar | underline
scrollback_lines = 20000
copy_on_select = true
ligatures = true
renderer = "auto"               # auto | gpu | cpu
window_decorations = "auto"     # auto | system | lumora
macos_option_as_alt = "left"    # none | left | right | both
shell = "/bin/zsh"
fb_leader = "ctrl+b"            # framebuffer leader key
fb_font_size = 0                # framebuffer font size in px, 0 = font_size
fb_mouse = "/dev/input/mice"    # framebuffer mouse, "" = none

[[keys]]
key = "super+shift+enter"
action = "split_vertical"
```

Shortcuts changed in Preferences are saved as `[[keys]]` entries; `action = "none"` switches a default key off and lets the key reach the program; `action = "send_text"` with `text = "…"` types a text.

A `[colors]` table replaces the theme (foreground, background, cursor, cursor_text, selection_background, selection_foreground, tab_bar, tab_active, tab_inactive_text, split, and a 16-color palette).

Action names: new_tab close_pane close_tab next_tab prev_tab tab_1 … tab_9 split_horizontal split_vertical next_pane prev_pane focus_left focus_right focus_up focus_down copy paste select_all find font_bigger font_smaller font_reset scroll_page_up scroll_page_down clear_scrollback toggle_fullscreen preferences manual about menu detach_pane merge_tab quit none. Modifiers are super, ctrl, alt and shift.

## 9. Linux framebuffer mode

Run `lumora --fb` on a virtual console (Ctrl+Alt+F3 …) without X11 or Wayland. Everything is drawn as in the window (tab bar, menus, preferences, about, manual) and Lumora draws the mouse pointer itself.

- Permissions: `/dev/fb0` needs the `video` group and `/dev/input/mice` the `input` group: `sudo usermod -aG video,input $USER`, then log in again.
- Mouse: wheel mice (ImPS/2) scroll too. All mouse actions (dragging tabs, merging, resizing splits, menus) work as in the window.
- Clipboard: a clipboard private to the framebuffer session.

After the leader key (default Ctrl+B, like tmux):

| Key | Action |
| --- | --- |
| c | New tab |
| n · p | Next · previous tab |
| 1 – 9 | Select tab |
| % · " | Split left/right · top/bottom |
| o · arrows | Next pane · focus in a direction |
| x | Close pane |
| ! | Move pane to a new tab |
| & | Merge tab with its neighbour |
| [ · ] | Scroll a page up · down |
| + · - · 0 | Font bigger · smaller · reset |
| , | Preferences |
| ? | Manual |
| i | About Lumora |
| m | Menu |
| y · v | Copy · paste |
| q | Quit |
| Ctrl+B again | Send Ctrl+B to the program |

## 10. Troubleshooting

- **Blank or broken window**: try `lumora --renderer cpu`. Without a GPU Lumora switches to the CPU renderer by itself.
- **Korean (or other CJK) text shows boxes**: install D2Coding, Noto Sans CJK or Nanum fonts (Ubuntu: `fonts-noto-cjk`).
- **Emoji show as boxes**: install a color emoji font (Ubuntu: `fonts-noto-color-emoji`).
- **No mouse in the framebuffer**: check the `input` group and the `fb_mouse` path.
- **Configuration errors** are printed with the line at start-up and defaults are used. Saving keeps the previous file as `lumora.toml.bak`.
- **Logs**: `RUST_LOG=info lumora` shows the renderer and GPU in use.

## 11. About

Lumora is MIT licensed. Libraries and their licenses are listed in THIRD-PARTY-NOTICES and under "About Lumora" in the menu.
