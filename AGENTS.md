# AGENTS.md — Lumora

English first; a Korean translation follows. / 영어 다음에 한국어 번역이 있습니다.

GPU terminal emulator in Rust for macOS and Linux (x86_64, aarch64, riscv64).

## Layout
- `src/term.rs` VT/xterm parser, grid, scrollback, image placements (has unit tests)
- `src/graphics.rs` image decode, Sixel, Kitty command parsing
- `src/vector.rs` Tektronix 4010/4014 and ReGIS canvases
- `src/mux.rs` panes, split tree, tabs, layout, pane move/merge/detach, dividers; `src/pty.rs` pty spawn
- `src/app.rs` `Core`: front-end-neutral controller (actions, mouse, menus, preferences) shared by the window and the framebuffer
- `src/ui.rs` overlays drawn by Lumora: menus, preferences, about, manual viewer
- `src/scene.rs` mux state -> renderer-neutral `Frame` (layers)
- `src/render/gpu.rs` wgpu renderer, `src/render/cpu.rs` software renderer (also used by fb)
- `src/gui.rs` winit window, keys, IME, macOS menu bar (muda); `src/fb.rs` Linux framebuffer front end (console keys, ImPS/2 mouse)
- `src/input.rs` key bindings and xterm input encoding; `src/config.rs` TOML config, themes, save
- `docs/MANUAL.md` / `docs/MANUAL.ko.md` are embedded in the app as the manual
- `scripts/` builds (`build-macos.sh`, `build-linux.sh`) and releases (`release.sh`, `package-linux.py`, `publish-release.sh`); `packaging/` icons and macOS bundle files

## Rules
- Keep the GPU and CPU renderers visually identical; every draw goes through `scene::Frame`.
- Keep the window and framebuffer behaviour identical: put shared logic in `app::Core`, not in `gui.rs`/`fb.rs`.
- Renderer selection must keep falling back to CPU when no hardware GPU exists.
- Shortcuts must work with non-Latin input sources (physical key fallback in `gui.rs`).
- Linux-only code stays behind `#[cfg(target_os = "linux")]`, macOS-only code behind `#[cfg(target_os = "macos")]`;
  check with `cargo check --target x86_64-unknown-linux-gnu` (and aarch64 / riscv64gc).
- Add a unit test for every parser change (`cargo test`).
- Documentation exists in English and Korean (`*.md` and `*.ko.md`); update both together.
- On this Mac run builds and tests through `~/.local/bin/netac-build lumora <command>`.
- Do not commit `dist/` or `target/`. No push, merge or release without the owner's approval.

## Releases
1. Raise the version in `Cargo.toml` (and `Cargo.lock`) and in `packaging/macos/Info.plist`
   (`CFBundleShortVersionString`, and `CFBundleVersion` by one); commit "Release Lumora X.Y.Z: ...".
2. Tag it: `git tag -a vX.Y.Z -m "Lumora X.Y.Z"`.
3. `scripts/release.sh X.Y.Z` builds everything into `dist/vX.Y.Z/`: the macOS zip, Ubuntu 24.04
   `.deb` and `.tar.gz` with `install.sh` for x86_64, aarch64 and riscv64, and `SHA256SUMS.txt`.
4. With the owner's approval push `main` and the tag to `origin` (Gitea) and `github`, write the
   notes (English, then Korean, then a "Files" list) and run `scripts/publish-release.sh X.Y.Z notes.md`.

## AI collaboration
Codex leads implementation, Claude Code independently reviews, Copilot assists IDE editing and
PR review. Never claim unrun tests passed. Report changes, evidence, blockers and review findings.

---

## 한국어

맥과 리눅스(x86_64 · aarch64 · riscv64)용 Rust GPU 터미널입니다.

### 구성
- `src/term.rs` VT/xterm 해석기, 화면 격자, 스크롤백, 그림 배치 (단위 테스트 있음)
- `src/graphics.rs` 그림 해독, Sixel, Kitty 명령 해석
- `src/vector.rs` Tektronix 4010/4014 와 ReGIS 화면
- `src/mux.rs` 창·분할 나무·탭·배치, 창 옮기기·합치기·분리, 분할선; `src/pty.rs` pty 실행
- `src/app.rs` `Core`: 창 모드와 프레임버퍼가 함께 쓰는 제어부 (동작, 마우스, 메뉴, 환경설정)
- `src/ui.rs` Lumora 가 직접 그리는 메뉴·환경설정·정보·매뉴얼 창
- `src/scene.rs` 화면 상태를 렌더러와 무관한 `Frame`(층)으로 변환
- `src/render/gpu.rs` wgpu 렌더러, `src/render/cpu.rs` 소프트웨어 렌더러 (프레임버퍼도 사용)
- `src/gui.rs` winit 창·키·입력기·맥 메뉴 막대(muda); `src/fb.rs` 리눅스 프레임버퍼 (콘솔 키, ImPS/2 마우스)
- `src/input.rs` 단축키와 xterm 입력 변환; `src/config.rs` TOML 설정, 테마, 저장
- `docs/MANUAL.md` / `docs/MANUAL.ko.md` 는 앱 안 매뉴얼로 들어갑니다
- `scripts/` 빌드(`build-macos.sh`, `build-linux.sh`)와 릴리스(`release.sh`, `package-linux.py`, `publish-release.sh`); `packaging/` 아이콘과 맥 앱 파일

### 규칙
- GPU 와 CPU 렌더러의 결과는 똑같아야 하며, 모든 그리기는 `scene::Frame` 을 거칩니다.
- 창 모드와 프레임버퍼 동작도 같아야 합니다. 공통 처리는 `gui.rs`/`fb.rs` 가 아니라 `app::Core` 에 둡니다.
- 하드웨어 GPU 가 없으면 CPU 렌더러로 넘어가는 동작을 유지합니다.
- 한글 등 비라틴 입력기에서도 단축키가 동작해야 합니다 (`gui.rs` 의 물리 키 대체).
- 리눅스 전용 코드는 `#[cfg(target_os = "linux")]`, 맥 전용 코드는 `#[cfg(target_os = "macos")]` 안에 둡니다.
  `cargo check --target x86_64-unknown-linux-gnu` (aarch64 · riscv64gc 도) 로 확인합니다.
- 해석기를 고치면 단위 테스트를 더합니다 (`cargo test`).
- 문서는 영어와 한국어(`*.md`, `*.ko.md`) 두 벌이며 함께 고칩니다.
- 이 맥에서는 빌드·테스트를 `~/.local/bin/netac-build lumora <명령>` 으로 실행합니다.
- `dist/`, `target/` 은 커밋하지 않습니다. 푸시·병합·배포는 주인의 승인 후에만 합니다.

### 릴리스
1. `Cargo.toml`(과 `Cargo.lock`), `packaging/macos/Info.plist` 의 버전을 올립니다
   (`CFBundleShortVersionString`, `CFBundleVersion` 은 1 증가). "Release Lumora X.Y.Z: ..." 로 커밋합니다.
2. 태그를 붙입니다: `git tag -a vX.Y.Z -m "Lumora X.Y.Z"`.
3. `scripts/release.sh X.Y.Z` 가 `dist/vX.Y.Z/` 에 모든 파일을 만듭니다: 맥 zip, Ubuntu 24.04 `.deb`,
   `install.sh` 가 든 `.tar.gz` (x86_64 · aarch64 · riscv64), `SHA256SUMS.txt`.
4. 주인의 승인을 받아 `main` 과 태그를 `origin`(Gitea)과 `github` 에 푸시하고, 릴리스 노트(영어, 한국어,
   "Files" 목록 순)를 쓴 뒤 `scripts/publish-release.sh X.Y.Z notes.md` 를 실행합니다.

### AI 협업
구현은 Codex, 독립 검토는 Claude Code, IDE 편집과 PR 검토 보조는 Copilot 이 맡습니다.
실행하지 않은 테스트를 통과했다고 하지 않습니다. 변경 내용, 근거, 막힌 점, 검토 결과를 보고합니다.
