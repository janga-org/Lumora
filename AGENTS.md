# AGENTS.md — Lumora

GPU terminal emulator in Rust for macOS and Linux (x86_64, aarch64).

## Layout
- `src/term.rs` VT/xterm parser, grid, scrollback, image placements (has unit tests)
- `src/graphics.rs` image decode, Sixel, Kitty command parsing
- `src/vector.rs` Tektronix 4010/4014 and ReGIS canvases
- `src/mux.rs` panes, split tree, tabs, layout; `src/pty.rs` pty spawn
- `src/scene.rs` mux state -> renderer-neutral `Frame`
- `src/render/gpu.rs` wgpu renderer, `src/render/cpu.rs` software renderer (also used by fb)
- `src/gui.rs` winit window, keys, IME, mouse; `src/fb.rs` Linux framebuffer front end
- `src/input.rs` key bindings and xterm input encoding; `src/config.rs` TOML config

## Rules
- Keep the GPU and CPU renderers visually identical; every draw goes through `scene::Frame`.
- Renderer selection must keep falling back to CPU when no hardware GPU exists.
- Shortcuts must work with non-Latin input sources (physical key fallback in `gui.rs`).
- Linux-only code stays behind `#[cfg(target_os = "linux")]`; check both Linux targets with
  `cargo check --target x86_64-unknown-linux-gnu` and `--target aarch64-unknown-linux-gnu`.
- Add a unit test for every parser change (`cargo test`).
- On this Mac run builds and tests through `~/.local/bin/netac-build lumora <command>`.
- Do not commit `dist/` or `target/`. No push, merge or release without the owner's approval.

## AI collaboration
Codex leads implementation, Claude Code independently reviews, Copilot assists IDE editing and
PR review. Never claim unrun tests passed. Report changes, evidence, blockers and review findings.
