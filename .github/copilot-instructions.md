# Copilot instructions — Lumora

English first; a Korean translation follows. / 영어 다음에 한국어 번역이 있습니다.

- Rust 2021, terminal emulator for macOS and Linux. See AGENTS.md for the module layout.
- Match the existing style (rustfmt defaults with long lines, no new crates without need).
- Parsers in `term.rs`, `graphics.rs`, `vector.rs` handle untrusted bytes: keep all sizes bounded.
- Any drawing change goes through `scene.rs` (and overlays through `ui.rs`) so the GPU and CPU renderers stay identical.
- Shared window/framebuffer behaviour belongs in `app.rs`.
- Keep Linux-only code behind `#[cfg(target_os = "linux")]`, macOS-only code behind `#[cfg(target_os = "macos")]`.
- Add or update unit tests next to the code (`#[cfg(test)] mod tests`).
- Docs come in English and Korean (`*.md`, `*.ko.md`); change both.

## 한국어

- Rust 2021, 맥·리눅스용 터미널입니다. 모듈 구성은 AGENTS.md 를 보세요.
- 기존 형식을 따릅니다 (긴 줄을 허용한 rustfmt 기본값, 꼭 필요할 때만 새 crate).
- `term.rs`, `graphics.rs`, `vector.rs` 의 해석기는 믿을 수 없는 바이트를 다루므로 모든 크기에 한도를 둡니다.
- 그리기 변경은 `scene.rs`(덮개 창은 `ui.rs`)를 거쳐 GPU·CPU 렌더러 결과가 같게 합니다.
- 창 모드와 프레임버퍼가 함께 쓰는 동작은 `app.rs` 에 둡니다.
- 리눅스 전용 코드는 `#[cfg(target_os = "linux")]`, 맥 전용 코드는 `#[cfg(target_os = "macos")]` 안에 둡니다.
- 단위 테스트는 코드 옆(`#[cfg(test)] mod tests`)에 더하거나 고칩니다.
- 문서는 영어와 한국어(`*.md`, `*.ko.md`) 두 벌이며 둘 다 고칩니다.
