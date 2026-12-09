<p align="center"><img src="packaging/icon.png" width="128" alt="Lumora"></p>

# Lumora

맥(macOS)과 리눅스(x86_64·arm64)에서 돌아가는 GPU 가속 터미널입니다. Rust로 작성했고, 탭·화면 분할·설정 파일·터미널 안 그림 표시, Tektronix 4010/4014와 ReGIS 벡터 그래픽, 리눅스 프레임버퍼 모드를 지원합니다.

## 주요 기능

| 기능 | 내용 |
| --- | --- |
| 그리기 | GPU(wgpu: 맥은 Metal, 리눅스는 Vulkan/OpenGL). GPU가 없거나 소프트웨어 GPU뿐이면 **CPU 렌더러로 자동 전환** |
| 터미널 | xterm 호환 VT 해석기, 256색·트루컬러, 굵게·기울임·밑줄·취소선·반전, 대체 화면, 스크롤 영역, 마우스 보고(SGR 1006), 괄호 붙여넣기, OSC 52 클립보드 |
| 한글 | 넓은 글자(2칸) 처리, 입력기(IME) 조합 중 글자 표시, 대체 글꼴 자동 선택(D2Coding·Apple SD Gothic Neo·Noto CJK 등) |
| 상자 그림 | `─│┌┐…`·블록 문자(`▁▂▃█░▒▓`)를 직접 그려 칸 사이 틈 없이 이어짐 |
| 탭·분할 | 여러 탭, 좌우·상하 분할, 방향키로 창 이동, 새 탭·분할은 현재 폴더에서 시작 |
| 그림 | Kitty 그래픽 프로토콜, iTerm2 인라인 그림(OSC 1337), Sixel |
| 벡터 그래픽 | Tektronix 4010/4014 (`CSI ?38h` 로 진입, `ESC ETX` 로 복귀), ReGIS (`DCS p … ST`, P·V·C·T·S(E)·W(I) 명령) |
| 리눅스 프레임버퍼 | X11·Wayland 없이 `/dev/fb0` 에 직접 그리기 (`lumora --fb`) |
| 설정 | `~/.config/lumora/lumora.toml` (글꼴·색·단축키·렌더러 등) |

## 빌드

Rust(1.80 이상)가 필요합니다.

```bash
cargo build --release
```

맥 앱 묶음(`dist/Lumora.app`) 만들기:

```bash
scripts/build-macos.sh
```

맥에서 리눅스용 실행 파일 교차 빌드(zig 필요, glibc 2.28 이상 대상, 결과는 `dist/lumora-linux-x86_64`, `dist/lumora-linux-aarch64`):

```bash
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu
scripts/build-linux.sh
```

리눅스에서 직접 빌드할 때는 `cargo build --release` 로 충분합니다. 실행에는 X11 또는 Wayland, 그리고 Vulkan·OpenGL 드라이버가 있으면 GPU를, 없으면 CPU 렌더러를 씁니다.

## 실행

```
lumora                     로그인 셸 실행
lumora -e htop             다른 프로그램 실행
lumora --renderer cpu      CPU 렌더러 강제 (gpu / auto 도 가능, 환경 변수 LUMORA_RENDERER 도 같음)
lumora --fb [/dev/fb0]     리눅스 프레임버퍼 모드 (가상 콘솔에서 실행, video 그룹 권한 필요)
lumora --print-config      설명이 달린 기본 설정 출력
```

## 단축키

| 동작 | macOS | Linux |
| --- | --- | --- |
| 새 탭 | ⌘T | Ctrl+Shift+T |
| 창(분할) 닫기 / 탭 닫기 | ⌘W / ⌘⇧W | Ctrl+Shift+W / Ctrl+Shift+Q |
| 다음·이전 탭 | ⌘⇧] ⌘⇧[ , Ctrl+Tab | Ctrl+Tab, Ctrl+PageDown/Up |
| 탭 1~9 | ⌘1 … ⌘9 | Alt+1 … Alt+9 |
| 좌우 분할 / 상하 분할 | ⌘D / ⌘⇧D | Ctrl+Shift+D / Ctrl+Shift+E |
| 다음·이전 창 | ⌘] ⌘[ | Ctrl+Shift+] Ctrl+Shift+[ |
| 방향으로 창 이동 | ⌘⌥ 방향키 | Ctrl+Shift+방향키 |
| 복사 / 붙여넣기 | ⌘C / ⌘V | Ctrl+Shift+C / Ctrl+Shift+V |
| 글자 크게·작게·원래대로 | ⌘= ⌘- ⌘0 | Ctrl+= Ctrl+- Ctrl+0 |
| 한 쪽 위·아래로 스크롤 | ⇧PageUp ⇧PageDown | 같음 |
| 스크롤백 지우기 | ⌘K | Ctrl+Shift+K |
| 전체 화면 | ⌘⌃F | F11 |

한글 입력기가 켜져 있어도 단축키는 자판 위치(영문 배열)로 동작합니다. 마우스: 끌어서 선택, 두 번 누르면 단어, 세 번 누르면 줄 선택, 가운데 버튼은 붙여넣기, 휠은 스크롤백(전체 화면 프로그램에서는 프로그램으로 전달). 앱이 마우스를 쓰는 중에도 Shift 를 누르면 선택할 수 있습니다.

### 프레임버퍼 모드 단축키 (선행 키 Ctrl+B, tmux 와 비슷)

`c` 새 탭 · `n`/`p` 다음/이전 탭 · `1`~`9` 탭 선택 · `%` 좌우 분할 · `"` 상하 분할 · `o` 다음 창 · 방향키 창 이동 · `x` 창 닫기 · `[`/`]` 스크롤 · `+`/`-` 글자 크기 · `q` 끝내기 · Ctrl+B 두 번이면 Ctrl+B 자체를 보냄. 선행 키는 설정의 `fb_leader` 로 바꿀 수 있습니다.

## 설정

`lumora --print-config > ~/.config/lumora/lumora.toml` 로 기본 설정을 만든 뒤 고치면 됩니다. 단축키는 이렇게 덧붙입니다.

```toml
font_family = ["JetBrains Mono", "D2Coding"]
font_size = 15

[[keys]]
key = "super+shift+enter"
action = "split_vertical"
```

## 그림·벡터 그래픽 시험

```bash
# iTerm2 형식 (imgcat 류 도구), Kitty 형식 (kitty +kitten icat 류), Sixel (img2sixel 류) 모두 표시됨
printf '\e]1337;File=inline=1:%s\a\n' "$(base64 < 그림.png)"

# Tektronix: gnuplot 에서
#   set term tek40xx ; plot sin(x)
# ReGIS
printf '\eP0pS(E)P[400,240]C[+120,+0]T"hello"\e\\'
```

Tektronix·ReGIS 그림은 창 위에 겹쳐 보이며, 다 그린 뒤 아무 키나 누르거나 `clear` 하면 사라집니다.

## 알려진 제한

- 합자(리거처)·컬러 이모지·결합 문자(자모 조합형)는 아직 그리지 않습니다.
- Kitty 그림의 압축 전송(`o=z`)·애니메이션, ReGIS 의 채우기·곡선·매크로, Tektronix GIN(그래픽 입력)은 지원하지 않습니다.
- 분할 경계 끌어서 크기 조절은 아직 없습니다.

## 라이선스

MIT. 사용한 외부 라이브러리는 [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) 를 보세요.
