[English](MANUAL.md) · [中文](MANUAL.zh.md) · [日本語](MANUAL.ja.md) · [Tiếng Việt](MANUAL.vi.md) · [한국어](MANUAL.ko.md)

# Lumora 매뉴얼

Lumora 는 macOS 와 Linux(x86_64 · arm64 · riscv64)에서 쓰는 GPU 가속 터미널입니다. 탭과 화면 분할, 마우스로 하는 탭 합치기·나누기, 터미널 안 그림(Kitty · iTerm2 · Sixel), Tektronix 4010/4014 와 ReGIS 벡터 그래픽, 그리고 X11·Wayland 없이 돌아가는 리눅스 프레임버퍼 모드를 지원합니다. 메뉴, 환경설정, 이 매뉴얼은 영어·중국어·일본어·베트남어·한국어로 볼 수 있습니다.

## 1. 시작하기

- 맥: `Lumora.app` 을 응용 프로그램 폴더로 옮긴 뒤 실행합니다.
- 우분투: `sudo apt install ./lumora_<버전>_ubuntu24.04_<아키텍처>.deb` (amd64 · arm64 · riscv64).
- 다른 리눅스: 내려받은 `lumora-linux-<아키텍처>` 를 `PATH` 에 있는 폴더에 `lumora` 로 복사하고 실행합니다.
- 처음 실행하면 로그인 셸이 뜹니다. 다른 프로그램은 `lumora -e htop` 처럼 실행합니다.

| 명령 | 뜻 |
| --- | --- |
| `lumora` | 로그인 셸 실행 |
| `lumora -e 프로그램 인자…` | 셸 대신 프로그램 실행 |
| `lumora --config 파일` | 다른 설정 파일 사용 |
| `lumora --renderer auto/gpu/cpu` | 그리기 방식 선택 (환경 변수 `LUMORA_RENDERER` 도 같음) |
| `lumora --fb [/dev/fb0]` | 리눅스 프레임버퍼 모드 |
| `lumora --print-config` | 설명이 달린 기본 설정 출력 |
| `lumora -V` / `-h` | 버전 / 도움말 |

## 2. 화면 구성

- **탭 막대**: 맨 위에 탭이 나란히 있습니다. 맥에서는 창 제목 표시줄과 합쳐져 신호등 버튼 오른쪽에 놓입니다.
- **탭**: 번호와 제목이 보이고, 분할된 탭에는 `⧉2` 처럼 창 수가 붙습니다. 마우스를 올리면 닫기 단추 `×` 가 나옵니다.
- **＋ 단추**: 새 탭을 엽니다.
- **≡ 단추**: Lumora 메뉴를 엽니다 (새 탭, 분할, 합치기, 글자 크기, 환경설정, 매뉴얼, 정보, 끝내기).
- **분할선**: 분할된 창 사이의 선입니다. 마우스를 올리면 밝게 표시되고 끌어서 크기를 바꿉니다.
- **찾기** (⌘F, 리눅스 Ctrl+Shift+F): 창 오른쪽 위에 상자가 나오고 스크롤백 전체를 대소문자 구분 없이 찾습니다. Enter 나 ↓ 는 다음, Shift+Enter 나 ↑ 는 이전 결과로 가고 Esc 로 닫습니다. 찾은 곳은 모두 밝게 표시됩니다.
- **링크**: 글자 속 웹 주소와 프로그램이 보낸 링크(OSC 8)에 밑줄이 그어집니다. ⌘(리눅스 Ctrl)를 누른 채 누르면 열리고, 오른쪽 버튼 메뉴에 "링크 열기"·"링크 복사"가 나옵니다. http, https, file, ftp, mailto 링크만 엽니다. file 링크는 파일을 열지 않고 그 파일이 든 폴더를 보여 주므로, 링크로 프로그램이 실행되지 않습니다.
- **알림**: 프로그램이 OSC 9 나 OSC 777 로 데스크톱 알림을 띄울 수 있습니다 (1초에 한 번까지, 리눅스는 `notify-send` 사용).
- **글자**: 컬러 이모지, 결합 부호(베트남어 성조 등), 한글 자모가 한 칸 안에 조합됩니다. 합자가 있는 글꼴이면 "합자" 를 켰을 때 `->`, `!=` 같은 기호가 이어 그려집니다.

## 3. 마우스

| 동작 | 결과 |
| --- | --- |
| 탭 누르기 | 그 탭으로 이동 |
| 탭 `×` 누르기 또는 가운데 버튼 | 탭 닫기 |
| 탭을 좌우로 끌기 | 탭 순서 바꾸기 |
| 탭을 아래 창 위로 끌어 놓기 | **탭 합치기**: 그 탭의 창들이 지금 보이는 창 옆(놓은 쪽)으로 들어옵니다 |
| 탭 오른쪽 버튼 | 탭 메뉴 (닫기, 왼쪽·오른쪽 탭과 합치기, 옮기기) |
| 탭 막대 빈 곳 끌기 | 창 이동 (두 번 누르면 최대화) |
| 탭 막대 휠 | 탭 넘기기 |
| 분할선 끌기 | 창 크기 조절 |
| 창 안에서 끌기 | 글자 선택 (두 번 누르면 단어, 세 번 누르면 줄) |
| Shift + 누르기 | 선택 넓히기 / 프로그램이 마우스를 쓰는 중에도 선택 |
| Ctrl+Shift + 끌기 (맥은 ⌘⌥ + 끌기도 가능) | **창 옮기기**: 다른 창 옆에 놓거나, 탭 막대에 놓으면 새 탭으로 분리. 끄는 중에 다른 탭 위를 지나면 그 탭이 보여 다른 탭으로도 옮길 수 있습니다 |
| 오른쪽 버튼 | 창 메뉴 (복사, 붙여넣기, 모두 선택, 분할, 새 탭으로 분리, 닫기 …) |
| 가운데 버튼 | 붙여넣기 |
| 휠 | 스크롤백 보기 (전체 화면 프로그램에는 화살표나 마우스 신호로 전달) |

끄는 동안 놓을 자리가 밝은 색 사각형으로 미리 보입니다. 창의 가장자리 쪽(왼쪽·오른쪽·위·아래)에 놓으면 그쪽 절반을 차지합니다.

## 4. 단축키

| 동작 | macOS | Linux |
| --- | --- | --- |
| 새 탭 | ⌘T | Ctrl+Shift+T |
| 창(분할) 닫기 | ⌘W | Ctrl+Shift+W |
| 탭 닫기 | ⌘⇧W | Ctrl+Shift+Q |
| 다음 · 이전 탭 | ⌘⇧] · ⌘⇧[ , Ctrl+Tab | Ctrl+Tab, Ctrl+PgDn · PgUp |
| 탭 1~9 | ⌘1 … ⌘9 | Alt+1 … Alt+9 |
| 좌우로 나누기 | ⌘D | Ctrl+Shift+D |
| 위아래로 나누기 | ⌘⇧D | Ctrl+Shift+E |
| 다음 · 이전 창 | ⌘] · ⌘[ | Ctrl+Shift+] · [ |
| 방향으로 창 이동 | ⌘⌥ 방향키 | Ctrl+Shift+방향키 |
| 이 창을 새 탭으로 분리 | ⌘⇧T | Ctrl+Shift+N |
| 이 탭을 옆 탭과 합치기 | ⌘⇧M | Ctrl+Shift+M |
| 복사 · 붙여넣기 | ⌘C · ⌘V | Ctrl+Shift+C · Ctrl+Shift+V, Ctrl+Insert · Shift+Insert, 또는 편집 메뉴 |
| 모두 선택 | ⌘A | Ctrl+Shift+A |
| 찾기 | ⌘F | Ctrl+Shift+F |
| 글자 크게 · 작게 · 원래대로 | ⌘= · ⌘- · ⌘0 | Ctrl+= · Ctrl+- · Ctrl+0 |
| 한 쪽씩 스크롤 | ⇧PgUp · ⇧PgDn | 같음 |
| 스크롤백 지우기 | ⌘K | Ctrl+Shift+K |
| 전체 화면 | ⌘⌃F | F11 |
| 환경설정 | ⌘, | Ctrl+Shift+, 또는 Ctrl+Shift+P |
| 매뉴얼 | F1 | F1 |
| 메뉴 열기 | (메뉴 막대) | F10 |
| 끝내기 | ⌘Q | 창 닫기 |

한글 입력기가 켜져 있어도 단축키는 자판 위치(영문 배열 기준)로 동작합니다. 단축키는 환경설정 → 단축키에서 바꾸거나 설정 파일의 `[[keys]]` 로 바꿀 수 있습니다 (8장). 메뉴에는 언제나 지금 쓰는 키가 표시됩니다.

## 5. 메뉴

Linux 탭 막대에 **메뉴**와 **편집** 단추가 있습니다. 프레임버퍼에서는 Ctrl+B 다음 Y로 선택한 텍스트를 복사하고, Ctrl+B 다음 V로 Lumora 내부 클립보드에서 붙여넣습니다.

- **맥 메뉴 막대**: Lumora(정보, 환경설정, 설정 파일 편집·다시 읽기, 가리기, 끝내기) · 셸(새 탭, 분할, 분리, 합치기, 닫기) · 편집(복사, 붙여넣기, 모두 선택, 찾기, 스크롤백 지우기) · 보기(글자 크기, 전체 화면) · 윈도우 · 도움말(매뉴얼).
- **≡ 메뉴 / 오른쪽 버튼 메뉴**: 맥과 리눅스, 프레임버퍼 모두 같은 모양입니다. 마우스로 고르거나 ↑↓ 와 Enter 로 고르고 Esc 로 닫습니다. 메뉴가 창보다 길면 휠이나 ▲ ▼ 화살표로 위아래로 스크롤합니다.
- **매뉴얼**: F1 을 누르면 지금 언어로 이 매뉴얼이 열리고, L 키로 다섯 언어를 돌아가며 봅니다.

## 6. 환경설정 창

⌘, (리눅스 Ctrl+Shift+,) 나 메뉴의 "환경설정…" 으로 엽니다. 값은 바꾸는 즉시 적용되고, **저장** 을 누르면 설정 파일에 기록되어 다음 실행에도 유지됩니다.

| 항목 | 내용 |
| --- | --- |
| 언어 | English · 中文 · 日本語 · Tiếng Việt · 한국어 (메뉴도 바로 바뀜) |
| 색 테마 | Lumora 어둠 · Lumora 밝음 · 한밤 · 잉걸 · 숲 · 종이 |
| 글꼴 | Linux에서는 설치된 비고정폭 글꼴도 선택할 수 있고, Page Up/Down으로 목록을 건너뜁니다. macOS에서는 설치된 고정폭 글꼴을 선택합니다. |
| 글자 크기 · 줄 간격 · 안쪽 여백 | −/＋로 조절합니다. Linux 기본값은 12 pt와 80×24 격자이며, 처음 열리는 창은 화면 가로·세로의 80% 이내로 제한됩니다. |
| 커서 모양 | 블록 · 막대 · 밑줄 |
| 스크롤백 줄 수 | 1천 ~ 10만 줄 |
| 굵은 글자를 밝은 색으로 | 켜짐/꺼짐 |
| 선택하면 바로 복사 | 켜짐/꺼짐 |
| 합자(리거처) | 켜짐/꺼짐 |
| Option 키를 Alt 로 (맥) | 왼쪽 · 오른쪽 · 양쪽 · 쓰지 않음 (다시 시작 후 적용) |
| 그리기 방식 | 자동(GPU, 안 되면 CPU) · GPU · CPU (다시 시작 후 적용) |
| 창 테두리 | 자동 · 시스템 제목 표시줄 · Lumora 탭 막대 (다시 시작 후 적용) |
| 단축키 | 바꾸기… 를 누르면 단축키 목록이 열립니다 (아래) |

Orange Pi RV2에서 자동 모드는 PowerVR 드라이버 초기화 오류를 피하기 위해 CPU로 그립니다.

키보드: ↑↓ 항목 이동, ←→ 값 바꾸기, S 저장, Esc 닫기. 아래쪽 단추: 설정 파일 편집(새 탭에서 `$EDITOR` 로 열림), 기본값으로, 닫기, 저장.

### 단축키 바꾸기

**단축키 → 바꾸기…** 를 누르면 모든 명령과 그 키가 나옵니다. 명령을 골라 Enter 를 누르거나(클릭해도 됨) 새 조합을 누르면 바뀌고, Esc 는 취소입니다. 글자, Enter, 화살표 같은 키는 Ctrl, Alt, ⌘(리눅스는 Super) 중 하나와 함께 눌러야 하고, 기능 키(F1~)는 혼자 써도 됩니다. 다른 명령이 쓰던 키라면 그 명령에서는 빠지고 상태 줄에 알려 줍니다. Del 은 단축키 지우기, R 은 그 명령만 기본값으로, **모두 기본값으로** 는 전체를 되돌립니다. 바꾼 키는 바로 적용되어 ≡ 메뉴, 창 메뉴, 맥 메뉴 막대에 표시되고, **저장** 을 눌러야 다음 실행에도 남습니다. 맥 메뉴 막대에는 ⌘ 가 들어간 단축키만 표시되며, 나머지도 동작은 합니다. 목록에는 설정 파일 편집, 설정 파일 다시 읽기, 최소화도 있습니다.

**기능 키 F1~F12** 는 목록 맨 끝에 있습니다. 키마다 ←→ (또는 ‹ › 화살표) 로 할 일을 고릅니다: 원래대로 프로그램으로 보내기, 글자 입력, 또는 Lumora 명령 아무거나 실행. 매뉴얼을 여는 F1 처럼 원래 정해진 기능 키도 이렇게 바꿉니다. Enter (또는 고른 줄을 한 번 더 클릭) 를 누르면 보낼 글자를 적습니다. `\n` 은 Enter, `\t` 는 Tab, `\e` 는 Esc 입니다. 예를 들어 `git status\n` 이라고 적으면 누르는 즉시 명령이 실행됩니다. Del 은 그 키를 다시 프로그램으로 보내게 하고, R 은 기본값으로 되돌립니다. 기능 키 설정은 창 모드와 프레임버퍼 모드에 똑같이 적용됩니다.

## 7. 그림과 벡터 그래픽

- **Kitty 그래픽**: `kitty +kitten icat 그림.png` 같은 도구가 그대로 동작합니다 (PNG, RGB, RGBA, zlib 압축 `o=z`, 여러 조각 전송, 지우기, 애니메이션).
- **iTerm2 인라인 그림**: `imgcat` 처럼 `ESC ] 1337 ; File=inline=1:…` 를 쓰는 도구.
- **Sixel**: `img2sixel`, `gnuplot set term sixelgd` 등.
- **Tektronix 4010/4014**: `CSI ? 38 h` 로 들어가고 `ESC ETX` 로 돌아옵니다. gnuplot 의 `set term tek40xx` 로 시험할 수 있습니다. GIN 모드(`ESC SUB`)에서는 십자선이 나오고, 마우스로 옮긴 뒤 키를 누르면 위치를 보냅니다. `ESC ENQ` 는 현재 위치를 알려 줍니다.
- **ReGIS**: `ESC P p … ESC \` 안의 P(위치) · V(선) · C(원, 호 `C(A…)`, 곡선 `C(B)`·`C(S)` … `C(E)`) · F(…)(채우기) · T(글자) · S(E)(지우기) · W(I(…))(색) 명령과 매크로(`@:X…@;` 로 정의, `@X` 로 사용).

벡터 그림은 창 위에 겹쳐 보이고, 다 그리면 아무 키나 누르거나 `clear` 로 사라집니다.

## 8. 설정 파일

위치: `~/.config/lumora/lumora.toml` (`XDG_CONFIG_HOME` 이 있으면 그 아래). `lumora --print-config > ~/.config/lumora/lumora.toml` 로 설명이 달린 기본 파일을 만들 수 있습니다. 메뉴의 "설정 파일 다시 읽기" 로 다시 시작하지 않고 반영합니다.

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
fb_leader = "ctrl+b"            # 프레임버퍼 모드 선행 키
fb_font_size = 0                # 프레임버퍼 글자 크기(px), 0 = font_size
fb_mouse = "/dev/input/mice"    # 프레임버퍼 마우스, "" = 쓰지 않음

[[keys]]
key = "super+shift+enter"
action = "split_vertical"
```

환경설정에서 바꾼 단축키는 `[[keys]]` 항목으로 저장되고, `action = "none"` 은 기본 키를 끄고 그 키를 프로그램으로 보내며, `action = "send_text"` 와 `text = "…"` 는 글자를 입력합니다.

`[colors]` 표를 넣으면 테마 대신 그 색을 씁니다 (foreground, background, cursor, cursor_text, selection_background, selection_foreground, tab_bar, tab_active, tab_inactive_text, split, palette 16색).

단축키 동작 이름: new_tab close_pane close_tab next_tab prev_tab tab_1 … tab_9 split_horizontal split_vertical next_pane prev_pane focus_left focus_right focus_up focus_down copy paste select_all find font_bigger font_smaller font_reset scroll_page_up scroll_page_down clear_scrollback toggle_fullscreen preferences manual about menu detach_pane merge_tab quit none. 수식키는 super ctrl alt shift 입니다.

## 9. 리눅스 프레임버퍼 모드

X11 이나 Wayland 없이 가상 콘솔(Ctrl+Alt+F3 등)에서 `lumora --fb` 로 실행합니다. 화면은 창 모드와 똑같이 그려지고(탭 막대, 메뉴, 환경설정, 정보, 매뉴얼), 마우스 포인터는 Lumora 가 직접 그립니다.

- 권한: `/dev/fb0` 은 `video` 그룹, `/dev/input/mice` 는 `input` 그룹 권한이 필요합니다. `sudo usermod -aG video,input $USER` 후 다시 로그인하세요.
- 마우스: 휠이 있는 마우스(ImPS/2)는 휠 스크롤도 됩니다. 마우스로 하는 모든 동작(탭 끌기, 합치기, 분할선 조절, 메뉴)이 창 모드와 같습니다.
- 클립보드: 프레임버퍼 안에서만 쓰는 클립보드입니다.

선행 키(기본 Ctrl+B, tmux 와 비슷)를 누른 뒤:

| 키 | 동작 |
| --- | --- |
| c | 새 탭 |
| n · p | 다음 · 이전 탭 |
| 1 ~ 9 | 탭 고르기 |
| % · " | 좌우 · 위아래로 나누기 |
| o · 방향키 | 다음 창 · 방향으로 창 이동 |
| x | 창 닫기 |
| ! | 이 창을 새 탭으로 분리 |
| & | 이 탭을 옆 탭과 합치기 |
| [ · ] | 한 쪽 위 · 아래로 스크롤 |
| + · - · 0 | 글자 크게 · 작게 · 원래대로 |
| , | 환경설정 |
| ? | 매뉴얼 |
| i | Lumora 정보 |
| m | 메뉴 |
| y · v | 복사 · 붙여넣기 |
| q | 끝내기 |
| Ctrl+B 한 번 더 | Ctrl+B 자체를 프로그램에 보냄 |

## 10. 문제 해결

- **화면이 안 뜨거나 깨짐**: `lumora --renderer cpu` 로 CPU 그리기를 써 보세요. GPU 가 없으면 자동으로 CPU 로 바뀝니다.
- **한글이 네모로 보임**: D2Coding, Noto Sans CJK KR, Nanum 글꼴 중 하나를 설치하세요 (우분투: `fonts-noto-cjk`).
- **이모지가 네모로 보임**: 컬러 이모지 글꼴을 설치하세요 (우분투: `fonts-noto-color-emoji`).
- **프레임버퍼에서 마우스가 안 됨**: `input` 그룹 권한을 확인하고, 설정의 `fb_mouse` 경로를 확인하세요.
- **설정 파일 오류**: 실행할 때 터미널에 어느 줄이 틀렸는지 나오고 기본값으로 실행됩니다. 저장할 때 이전 파일은 `lumora.toml.bak` 로 남습니다.
- **로그 보기**: `RUST_LOG=info lumora` 로 실행하면 어떤 그리기 방식과 GPU 를 쓰는지 나옵니다.

## 11. 정보

Lumora 는 MIT 라이선스입니다. 사용한 라이브러리와 라이선스는 THIRD-PARTY-NOTICES 문서와 메뉴의 "Lumora 정보" 에서 볼 수 있습니다.
