<p align="center"><img src="packaging/icon.png" width="128" alt="Lumora"></p>

[English](README.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [Tiếng Việt](README.vi.md) · [한국어](README.ko.md)

# Lumora

A GPU-accelerated terminal for macOS and Linux (x86_64, arm64, riscv64), written in Rust. It has tabs and split panes with mouse-driven merging and splitting, a preferences window, inline images, Tektronix 4010/4014 and ReGIS vector graphics, and a Linux framebuffer mode.

Menus, preferences and the manual come in English, Chinese, Japanese, Vietnamese and Korean (English by default). See the manual ([English](docs/MANUAL.md) · [中文](docs/MANUAL.zh.md) · [日本語](docs/MANUAL.ja.md) · [Tiếng Việt](docs/MANUAL.vi.md) · [한국어](docs/MANUAL.ko.md)); inside the app press F1 (or choose "Manual" in the menu).

<p align="center"><img src="docs/screenshots/main.png" width="900" alt="Split panes with true color, an inline image (Kitty protocol) and ReGIS vector graphics"></p>

## Features

| Feature | Details |
| --- | --- |
| Rendering | GPU (wgpu: Metal on macOS, Vulkan/OpenGL on Linux). **Falls back to a CPU renderer** when there is no GPU or only a software one |
| Terminal | xterm-compatible VT parser, 256 colors and true color, bold/italic/underline/strikethrough/inverse, alternate screen, scroll regions, mouse reporting (SGR 1006), bracketed paste, OSC 52 clipboard |
| CJK | Double-width characters, IME preedit display, automatic fallback fonts (D2Coding, Apple SD Gothic Neo, Noto CJK …) |
| Text | Color emoji, combining marks (Vietnamese tone marks, Hangul jamo), ligatures with fonts that have them |
| Find, links, notifications | Scrollback find (⌘F / Ctrl+Shift+F), URLs and OSC 8 links opened with ⌘/Ctrl-click, desktop notifications (OSC 9, OSC 777) |
| Languages | English, 中文, 日本語, Tiếng Việt, 한국어 for menus, preferences and the manual; switch in Preferences |
| Tabs and splits | Tabs, left/right and top/bottom splits, drag split lines to resize, move focus with arrows, new tabs and splits start in the current folder |
| Merge and split by mouse | Drag tabs to reorder, drop a tab onto another tab's panes to **merge**, drag a pane (Ctrl+Shift+drag) next to another pane or into another tab, drop it on the tab bar to **detach** it into a new tab |
| Menus and preferences | ≡ menu, right-click menus, macOS menu bar. Preferences (6 themes, font, size, cursor, scrollback, keyboard shortcuts …) apply at once and save to the configuration file |
| About and manual | In-app "About Lumora" window and manual viewer (five languages, `L` switches) |
| Images | Kitty graphics protocol (including `o=z` compression and animation), iTerm2 inline images (OSC 1337), Sixel |
| Vector graphics | Tektronix 4010/4014 (enter with `CSI ?38h`, leave with `ESC ETX`), ReGIS (`DCS p … ST`, P·V·C·T·S(E)·W(I) commands, fill, curves, arcs and macros), Tektronix GIN crosshair input |
| Linux framebuffer | Draws straight to `/dev/fb0` without X11 or Wayland (`lumora --fb`), with mouse (and wheel), menus and preferences as in the window |
| Same UI on macOS and Linux | Lumora draws its own tab bar and menus, so both look the same. On Linux `window_decorations = "lumora"` gives a borderless window |

## Screenshots

| Preferences | Keyboard shortcuts (Preferences → Change…) |
| --- | --- |
| <img src="docs/screenshots/preferences.png" alt="Preferences"> | <img src="docs/screenshots/shortcuts.png" alt="Keyboard shortcuts (Preferences → Change…)"> |

## Install

Download a file from the [Releases](../../releases) page:

| System | File | How to install |
| --- | --- | --- |
| macOS (Apple silicon) | `Lumora-<version>-macOS-arm64.zip` | Unzip and move `Lumora.app` to Applications |
| Ubuntu 24.04 | `lumora_<version>_ubuntu24.04_<arch>.deb` | `sudo apt install ./lumora_<version>_ubuntu24.04_<arch>.deb` |
| Other Linux (glibc 2.28 or later) | `lumora-<version>-linux-<arch>.tar.gz` | Unpack it and run `./install.sh` (installs to `~/.local`; `sudo ./install.sh /usr/local` for all users) |

Linux files come for x86_64 (amd64), aarch64 (arm64) and riscv64. `SHA256SUMS.txt` lists the checksums.

## Building

Requires Rust 1.80 or later.

```bash
cargo build --release
```

macOS app bundle (`dist/Lumora.app`):

```bash
scripts/build-macos.sh
```

Cross-build Linux binaries on macOS (needs zig, targets glibc 2.28+, writes `dist/lumora-linux-x86_64`, `-aarch64`, `-riscv64`):

```bash
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu
scripts/build-linux.sh                 # all three
scripts/build-linux.sh riscv64         # just one
```

On Linux itself `cargo build --release` is enough. At run time Lumora uses the GPU when Vulkan or OpenGL drivers are present, otherwise the CPU renderer.

## Running

```
lumora                     start the login shell
lumora -e htop             run another program
lumora --renderer cpu      force the CPU renderer (also gpu / auto, or LUMORA_RENDERER)
lumora --fb [/dev/fb0]     Linux framebuffer mode (on a virtual console; needs the video and input groups)
lumora --print-config      print a commented default configuration
```

## Common shortcuts

| Action | macOS | Linux |
| --- | --- | --- |
| New tab | ⌘T | Ctrl+Shift+T |
| Close pane / close tab | ⌘W / ⌘⇧W | Ctrl+Shift+W / Ctrl+Shift+Q |
| Split left/right / top/bottom | ⌘D / ⌘⇧D | Ctrl+Shift+D / Ctrl+Shift+E |
| Move pane to new tab / merge tab | ⌘⇧T / ⌘⇧M | Ctrl+Shift+N / Ctrl+Shift+M |
| Copy / paste | ⌘C / ⌘V | Ctrl+Shift+C / Ctrl+Shift+V |
| Preferences / manual | ⌘, / F1 | Ctrl+Shift+, / F1 |

All shortcuts, mouse actions and the framebuffer leader keys (Ctrl+B, then `c` `%` `"` `!` `&` `,` `?` …) are in the [manual](docs/MANUAL.md).

## Configuration

Change settings in Preferences (⌘,) and press **Save** (keyboard shortcuts and F1–F12 too: Preferences → Keyboard shortcuts; menus show the keys in use), or edit `~/.config/lumora/lumora.toml`. `lumora --print-config > ~/.config/lumora/lumora.toml` writes a commented default.

```toml
theme = "midnight"
font_family = ["JetBrains Mono", "D2Coding"]
font_size = 15

[[keys]]
key = "super+shift+enter"
action = "split_vertical"
```

## Trying images and vector graphics

```bash
# iTerm2 (imgcat-like), Kitty (kitty +kitten icat-like) and Sixel (img2sixel-like) all display
printf '\e]1337;File=inline=1:%s\a\n' "$(base64 < picture.png)"

# Tektronix: in gnuplot  set term tek40xx ; plot sin(x)
# ReGIS
printf '\eP0pS(E)P[400,240]C[+120,+0]T"hello"\e\\'
```

More test scripts are in `examples/`.

## Known limitations

- Emoji joined with ZWJ (such as family emoji) are drawn as their separate parts.
- Ligatures are applied to runs of punctuation such as `->` and `!=`, not to letters.
- The Linux window and framebuffer modes are checked by cross builds and unit tests only; they have not been run on real Linux hardware yet.

## License

MIT ([LICENSE](LICENSE)). Third-party libraries are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
