# Copilot instructions — Lumora

- Rust 2021, terminal emulator for macOS and Linux. See AGENTS.md for the module layout.
- Match the existing style (rustfmt defaults with long lines, no new crates without need).
- Parsers in `term.rs`, `graphics.rs`, `vector.rs` handle untrusted bytes: keep all sizes bounded.
- Any drawing change goes through `scene.rs` so the GPU and CPU renderers stay identical.
- Keep Linux-only code behind `#[cfg(target_os = "linux")]`.
- Add or update unit tests next to the code (`#[cfg(test)] mod tests`).
