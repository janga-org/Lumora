<p align="center"><img src="packaging/icon.png" width="128" alt="Lumora"></p>

[English](README.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [Tiếng Việt](README.vi.md) · [한국어](README.ko.md)

# Lumora

맥(macOS)과 리눅스(x86_64 · arm64 · riscv64)에서 돌아가는 GPU 가속 터미널입니다. Rust 로 작성했고, 탭·화면 분할과 마우스로 하는 탭 합치기·나누기, 환경설정 창, 터미널 안 그림 표시, Tektronix 4010/4014 와 ReGIS 벡터 그래픽, 리눅스 프레임버퍼 모드를 지원합니다.

메뉴, 환경설정, 매뉴얼은 영어·중국어·일본어·베트남어·한국어로 볼 수 있습니다(기본은 영어). 자세한 사용법은 매뉴얼([English](docs/MANUAL.md) · [中文](docs/MANUAL.zh.md) · [日本語](docs/MANUAL.ja.md) · [Tiếng Việt](docs/MANUAL.vi.md) · [한국어](docs/MANUAL.ko.md))에 있고, 앱 안에서도 F1 (또는 메뉴의 "매뉴얼") 로 볼 수 있습니다.

<p align="center"><img src="docs/screenshots/main.ko.png" width="900" alt="화면 분할, 트루컬러, 터미널 안 그림(Kitty 프로토콜), ReGIS 벡터 그래픽"></p>

## 주요 기능

| 기능 | 내용 |
| --- | --- |
| 그리기 | GPU(wgpu: 맥은 Metal, 리눅스는 Vulkan/OpenGL). GPU 가 없거나 소프트웨어 GPU 뿐이면 **CPU 렌더러로 자동 전환** |
| 터미널 | xterm 호환 VT 해석기, 256색·트루컬러, 굵게·기울임·밑줄·취소선·반전, 대체 화면, 스크롤 영역, 마우스 보고(SGR 1006), 괄호 붙여넣기, OSC 52 클립보드 |
| 한글 | 넓은 글자(2칸) 처리, 입력기(IME) 조합 중 글자 표시, 대체 글꼴 자동 선택(D2Coding · Apple SD Gothic Neo · Noto CJK 등) |
| 글자 | 컬러 이모지, 결합 부호(베트남어 성조, 한글 자모 조합), 합자가 있는 글꼴의 합자 |
| 찾기·링크·알림 | 스크롤백 찾기(⌘F / Ctrl+Shift+F), 주소와 OSC 8 링크를 ⌘/Ctrl+클릭으로 열기, 데스크톱 알림(OSC 9 · OSC 777) |
| 다국어 | 메뉴, 환경설정, 매뉴얼을 English · 中文 · 日本語 · Tiếng Việt · 한국어 로 표시, 환경설정에서 바꿈 |
| 탭·분할 | 여러 탭, 좌우·상하 분할, 분할선 끌어 크기 조절, 방향키로 창 이동, 새 탭·분할은 현재 폴더에서 시작 |
| 마우스로 합치기·나누기 | 탭을 끌어 순서 바꾸기, 탭을 다른 탭 화면에 놓아 **합치기**, 창을 끌어(Ctrl+Shift+끌기) 다른 창 옆이나 다른 탭으로 옮기기, 탭 막대에 놓아 **새 탭으로 분리** |
| 메뉴·환경설정 | ≡ 메뉴와 오른쪽 버튼 메뉴, 맥 메뉴 막대. 환경설정 창(테마 6종, 글꼴, 크기, 커서, 스크롤백, 단축키 …)은 바로 적용되고 설정 파일로 저장 |
| 정보·매뉴얼 | 앱 안의 "Lumora 정보" 창과 매뉴얼 보기(다섯 언어, `L` 키로 전환) |
| 그림 | Kitty 그래픽 프로토콜(`o=z` 압축, 애니메이션 포함), iTerm2 인라인 그림(OSC 1337), Sixel |
| 벡터 그래픽 | Tektronix 4010/4014 (`CSI ?38h` 로 진입, `ESC ETX` 로 복귀), ReGIS (`DCS p … ST`, P·V·C·T·S(E)·W(I) 명령, 채우기·곡선·호·매크로), Tektronix GIN 십자선 입력 |
| 리눅스 프레임버퍼 | X11 · Wayland 없이 `/dev/fb0` 에 직접 그리기 (`lumora --fb`). 마우스(휠 포함), 메뉴, 환경설정까지 창 모드와 같음 |
| 맥·리눅스 같은 화면 | 탭 막대와 메뉴를 Lumora 가 직접 그려 두 운영체제에서 같은 모양. 리눅스는 `window_decorations = "lumora"` 로 테두리 없는 창도 가능 |

## 스크린샷

| 환경설정 | 단축키 (환경설정 → 바꾸기…) |
| --- | --- |
| <img src="docs/screenshots/preferences.ko.png" alt="환경설정"> | <img src="docs/screenshots/shortcuts.ko.png" alt="단축키 (환경설정 → 바꾸기…)"> |

## 설치

[Releases](../../releases) 페이지에서 파일을 받습니다.

| 시스템 | 파일 | 설치 방법 |
| --- | --- | --- |
| macOS (Apple 실리콘) | `Lumora-<버전>-macOS-arm64.zip` | 압축을 풀고 `Lumora.app` 을 응용 프로그램 폴더로 옮김 |
| Ubuntu 24.04 | `lumora_<버전>_ubuntu24.04_<아키텍처>.deb` | `sudo apt install ./lumora_<버전>_ubuntu24.04_<아키텍처>.deb` |
| 그 밖의 리눅스 (glibc 2.28 이상) | `lumora-<버전>-linux-<아키텍처>.tar.gz` | 압축을 풀고 `./install.sh` 실행 (`~/.local` 에 설치, 모든 사용자용은 `sudo ./install.sh /usr/local`) |

리눅스용은 x86_64(amd64), aarch64(arm64), riscv64 가 있습니다. 체크섬은 `SHA256SUMS.txt` 에 있습니다.

## 빌드

Rust(1.80 이상)가 필요합니다.

```bash
cargo build --release
```

맥 앱 묶음(`dist/Lumora.app`) 만들기:

```bash
scripts/build-macos.sh
```

맥에서 리눅스용 실행 파일 교차 빌드 (zig 필요, glibc 2.28 이상 대상, 결과는 `dist/lumora-linux-x86_64`, `-aarch64`, `-riscv64`):

```bash
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu
scripts/build-linux.sh                 # 셋 다
scripts/build-linux.sh riscv64         # 하나만
```

리눅스에서 직접 빌드할 때는 `cargo build --release` 로 충분합니다. 실행할 때 Vulkan · OpenGL 드라이버가 있으면 GPU 를, 없으면 CPU 렌더러를 씁니다.

## 실행

```
lumora                     로그인 셸 실행
lumora -e htop             다른 프로그램 실행
lumora --renderer cpu      CPU 렌더러 강제 (gpu / auto 도 가능, 환경 변수 LUMORA_RENDERER 도 같음)
lumora --fb [/dev/fb0]     리눅스 프레임버퍼 모드 (가상 콘솔에서, video · input 그룹 권한 필요)
lumora --print-config      설명이 달린 기본 설정 출력
```

## 자주 쓰는 단축키

| 동작 | macOS | Linux |
| --- | --- | --- |
| 새 탭 | ⌘T | Ctrl+Shift+T |
| 창(분할) 닫기 / 탭 닫기 | ⌘W / ⌘⇧W | Ctrl+Shift+W / Ctrl+Shift+Q |
| 좌우 분할 / 상하 분할 | ⌘D / ⌘⇧D | Ctrl+Shift+D / Ctrl+Shift+E |
| 이 창을 새 탭으로 분리 / 탭 합치기 | ⌘⇧T / ⌘⇧M | Ctrl+Shift+N / Ctrl+Shift+M |
| 복사 / 붙여넣기 | ⌘C / ⌘V | Ctrl+Shift+C / Ctrl+Shift+V |
| 환경설정 / 매뉴얼 | ⌘, / F1 | Ctrl+Shift+, / F1 |

전체 단축키, 마우스 동작, 프레임버퍼 선행 키(Ctrl+B 다음 `c` `%` `"` `!` `&` `,` `?` …)는 [매뉴얼](docs/MANUAL.ko.md) 에 있습니다.

## 설정

환경설정 창(⌘,)에서 바꾸고 **저장** 하거나(단축키와 F1~F12 도 환경설정 → 단축키에서 바꾸며, 메뉴에 바뀐 키가 표시됨), `~/.config/lumora/lumora.toml` 을 직접 고칩니다. `lumora --print-config > ~/.config/lumora/lumora.toml` 로 설명이 달린 기본 파일을 만들 수 있습니다.

```toml
theme = "midnight"
font_family = ["JetBrains Mono", "D2Coding"]
font_size = 15

[[keys]]
key = "super+shift+enter"
action = "split_vertical"
```

## 그림·벡터 그래픽 시험

```bash
# iTerm2 형식 (imgcat 류), Kitty 형식 (kitty +kitten icat 류), Sixel (img2sixel 류) 모두 표시됨
printf '\e]1337;File=inline=1:%s\a\n' "$(base64 < 그림.png)"

# Tektronix: gnuplot 에서  set term tek40xx ; plot sin(x)
# ReGIS
printf '\eP0pS(E)P[400,240]C[+120,+0]T"hello"\e\\'
```

`examples/` 폴더에 시험용 스크립트가 있습니다.

## 알려진 제한

- ZWJ 로 이어진 이모지(가족 이모지 등)는 낱개로 나뉘어 그려집니다.
- 합자는 `->`, `!=` 같은 기호 묶음에만 적용하고 글자에는 적용하지 않습니다.
- 리눅스 창 모드와 프레임버퍼 모드는 교차 빌드와 단위 테스트까지만 확인했고, 실제 리눅스 장비에서는 아직 시험하지 않았습니다.

## 라이선스

MIT ([LICENSE](LICENSE)). 사용한 외부 라이브러리는 [THIRD-PARTY-NOTICES.ko.md](THIRD-PARTY-NOTICES.ko.md) 를 보세요.
