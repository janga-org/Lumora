[English](MANUAL.md) · [中文](MANUAL.zh.md) · [日本語](MANUAL.ja.md) · [Tiếng Việt](MANUAL.vi.md) · [한국어](MANUAL.ko.md)

# Lumora 使用手册

Lumora 是一款适用于 macOS 和 Linux（x86_64、arm64、riscv64）的 GPU 加速终端。它支持标签页和分屏、用鼠标合并与拆分标签页、终端内图片（Kitty、iTerm2、Sixel）、Tektronix 4010/4014 与 ReGIS 矢量图形，以及无需 X11 或 Wayland 的 Linux 帧缓冲模式。菜单、偏好设置和本手册提供英语、中文、日语、越南语和韩语版本。

## 1. 快速上手

- macOS：把 `Lumora.app` 移到“应用程序”文件夹后打开。
- Ubuntu：`sudo apt install ./lumora_<版本>_ubuntu24.04_<架构>.deb`（amd64、arm64、riscv64）。
- 其他 Linux：把 `lumora-linux-<架构>` 复制到 `PATH` 中的某个文件夹并命名为 `lumora`，然后运行。
- Lumora 启动时打开你的登录 shell。要运行其他程序，请用 `lumora -e htop`。

| 命令 | 含义 |
| --- | --- |
| `lumora` | 启动登录 shell |
| `lumora -e 程序 参数…` | 运行程序而不是 shell |
| `lumora --config 文件` | 使用其他配置文件 |
| `lumora --renderer auto/gpu/cpu` | 选择渲染方式（与 `LUMORA_RENDERER` 相同） |
| `lumora --fb [/dev/fb0]` | Linux 帧缓冲模式 |
| `lumora --print-config` | 输出带注释的默认配置 |
| `lumora -V` / `-h` | 版本 / 帮助 |

## 2. 窗口

- **标签栏**：标签页在顶部并排显示。在 macOS 上，标签栏与标题栏合并，位于窗口按钮右侧。
- **标签页**显示编号和标题；分屏的标签页会带有窗格数，例如 `⧉2`。鼠标悬停时出现关闭按钮 `×`。
- **＋ 按钮**：打开新标签页。
- **≡ 按钮**：打开 Lumora 菜单（新标签页、分屏、合并、字号、偏好设置、使用手册、关于、退出）。
- **分隔线**：窗格之间的线，悬停时高亮，拖动可调整大小。
- **查找**（⌘F，Linux 为 Ctrl+Shift+F）：窗格右上角出现查找框，在整个回滚内容中不区分大小写地查找。Enter 或 ↓ 跳到下一个结果，Shift+Enter 或 ↑ 跳到上一个，Esc 关闭。所有结果都会高亮。
- **链接**：文本中的网址和程序发送的链接（OSC 8）带有下划线。按住 ⌘（Linux 为 Ctrl）点击即可打开；右键菜单中有“打开链接”和“复制链接”。只会打开 http、https、file、ftp 和 mailto 链接。file 链接不会打开文件，而是显示文件所在的文件夹，因此链接无法启动程序。
- **通知**：程序可以通过 OSC 9 或 OSC 777 显示桌面通知（每秒最多一条；Linux 使用 `notify-send`）。
- **文字**：彩色表情符号、组合附加符号（如越南语声调）和韩文字母会在单元格内组合显示。若字体带有连字，并打开“连字”，`->`、`!=` 等符号会连起来绘制。

## 3. 鼠标

| 操作 | 结果 |
| --- | --- |
| 点击标签页 | 切换到该标签页 |
| 点击标签页的 `×`，或用中键点击 | 关闭标签页 |
| 左右拖动标签页 | 调整标签页顺序 |
| 把标签页向下拖到窗格上 | **合并**：其窗格会加入当前标签页，位于放下的一侧 |
| 右键点击标签页 | 标签页菜单（关闭、与左/右标签页合并、移动） |
| 拖动标签栏空白处 | 移动窗口（双击最大化） |
| 在标签栏上滚动滚轮 | 切换标签页 |
| 拖动分隔线 | 调整窗格大小 |
| 在窗格内拖动 | 选择文字（双击选词，三击选行） |
| Shift + 点击 | 扩展选择 / 在程序使用鼠标时也能选择 |
| Ctrl+Shift + 拖动（macOS 也可用 ⌘⌥ + 拖动） | **移动窗格**：放到另一个窗格旁，或放到标签栏上成为新标签页。拖动时经过某个标签页会显示该标签页，因此可以把窗格移到其他标签页 |
| 在窗格内右键点击 | 窗格菜单（复制、粘贴、全选、分屏、移到新标签页、关闭 …） |
| 中键点击 | 粘贴 |
| 滚轮 | 查看回滚内容（全屏程序会收到方向键或鼠标报告） |

拖动时，放置位置会以高亮矩形预览。放在窗格的边缘附近（左、右、上、下）会占据那一半。

## 4. 快捷键

| 操作 | macOS | Linux |
| --- | --- | --- |
| 新标签页 | ⌘T | Ctrl+Shift+T |
| 关闭窗格 | ⌘W | Ctrl+Shift+W |
| 关闭标签页 | ⌘⇧W | Ctrl+Shift+Q |
| 下一个 / 上一个标签页 | ⌘⇧] / ⌘⇧[、Ctrl+Tab | Ctrl+Tab、Ctrl+PgDn / PgUp |
| 标签页 1–9 | ⌘1 … ⌘9 | Alt+1 … Alt+9 |
| 左右分屏 | ⌘D | Ctrl+Shift+D |
| 上下分屏 | ⌘⇧D | Ctrl+Shift+E |
| 下一个 / 上一个窗格 | ⌘] / ⌘[ | Ctrl+Shift+] / [ |
| 按方向切换窗格 | ⌘⌥ 方向键 | Ctrl+Shift+方向键 |
| 把窗格移到新标签页 | ⌘⇧T | Ctrl+Shift+N |
| 与相邻标签页合并 | ⌘⇧M | Ctrl+Shift+M |
| 复制 / 粘贴 | ⌘C / ⌘V | Ctrl+Shift+C / Ctrl+Shift+V、Ctrl+Insert / Shift+Insert，或“编辑”菜单 |
| 全选 | ⌘A | Ctrl+Shift+A |
| 查找 | ⌘F | Ctrl+Shift+F |
| 放大 / 缩小 / 还原字号 | ⌘= / ⌘- / ⌘0 | Ctrl+= / Ctrl+- / Ctrl+0 |
| 翻一页 | ⇧PgUp / ⇧PgDn | 相同 |
| 清除回滚 | ⌘K | Ctrl+Shift+K |
| 全屏 | ⌘⌃F | F11 |
| 偏好设置 | ⌘, | Ctrl+Shift+, 或 Ctrl+Shift+P |
| 使用手册 | F1 | F1 |
| 打开菜单 | （菜单栏） | F10 |
| 退出 | ⌘Q | 关闭窗口 |

快捷键按键位（美式键盘布局）识别，因此在任何输入法下都能使用。可在偏好设置 → 键盘快捷键中修改，也可在配置文件的 `[[keys]]` 中修改（第 8 章）。菜单始终显示当前使用的按键。

## 5. 菜单

在 Linux 上，标签栏有 **菜单** 和 **编辑** 按钮。在帧缓冲模式下，先按 Ctrl+B 再按 Y 复制所选文字，先按 Ctrl+B 再按 V 从 Lumora 内部剪贴板粘贴。

- **macOS 菜单栏**：Lumora（关于、偏好设置、编辑/重新载入配置文件、隐藏、退出）· 终端（新标签页、分屏、移到新标签页、合并、关闭）· 编辑（复制、粘贴、全选、查找、清除回滚）· 显示（字号、全屏）· 窗口 · 帮助（使用手册）。
- **≡ 菜单 / 右键菜单**在 macOS、Linux 和帧缓冲模式中外观相同。用鼠标选择，或用 ↑↓ 和 Enter 选择；Esc 关闭。菜单比窗口高时，可用滚轮或 ▲ ▼ 箭头上下滚动。
- **使用手册**：F1 以当前语言打开本手册；按 L 在五种语言之间切换。

## 6. 偏好设置

用 ⌘,（Linux 为 Ctrl+Shift+,）或菜单中的“偏好设置…”打开。更改会立即生效；点击 **保存** 写入配置文件，下次启动仍然保留。

| 项目 | 取值 |
| --- | --- |
| 语言 | English · 中文 · 日本語 · Tiếng Việt · 한국어（菜单立即切换） |
| 配色主题 | Lumora 深色 · Lumora 浅色 · 午夜 · 余烬 · 森林 · 纸张 |
| 字体 | Linux 上可选择所有已安装字体（包括比例字体），macOS 上可选择已安装的等宽字体。在 Linux 列表中可用 Page Up/Down 快速移动。 |
| 字号 · 行高 · 内边距 | −/＋。Linux 默认 12 pt、80×24，首次打开的窗口不超过屏幕的 80%。 |
| 光标形状 | 方块 · 竖线 · 下划线 |
| 回滚行数 | 1,000 至 100,000 |
| 粗体使用亮色 | 开 / 关 |
| 选中即复制 | 开 / 关 |
| 连字 | 开 / 关 |
| Option 键用作 Alt（macOS） | 左 · 右 · 两侧 · 不使用（重启后生效） |
| 渲染 | 自动（GPU，不可用时 CPU）· GPU · CPU（重启后生效） |
| 窗口边框 | 自动 · 系统标题栏 · Lumora 标签栏（重启后生效） |
| 键盘快捷键 | 点击“修改…”打开快捷键列表（见下文） |

在 Orange Pi RV2 上，自动模式会使用 CPU 渲染，以避开该板 PowerVR 驱动的崩溃问题。

按键：↑↓ 移动，←→ 更改，S 保存，Esc 关闭。底部按钮：编辑配置文件（在新标签页中用 `$EDITOR` 打开）、恢复默认、关闭、保存。

### 键盘快捷键

选择 **键盘快捷键 → 修改…** 会列出所有命令及其按键。选中命令后按 Enter（或直接点击），再按下新的组合键即可；Esc 取消。字母、Enter、方向键等需要配合 Ctrl、Alt 或 ⌘（Linux 为 Super）；功能键可单独使用。如果该键原属于其他命令，那个命令会失去它，状态栏会提示。Del 删除快捷键，R 恢复该命令的默认值，**全部恢复默认** 恢复所有默认值。更改立即生效，并显示在 ≡ 菜单、窗格菜单和 macOS 菜单栏中；点击 **保存** 才会保留。macOS 菜单栏只显示含 ⌘ 的快捷键，其他快捷键仍然有效。列表中还有编辑配置文件、重新载入配置文件和最小化。

**功能键 F1–F12** 列在最后。每个键可用 ←→（或 ‹ › 箭头）选择用途：照常交给程序、输入文字，或执行任意 Lumora 命令。像 F1 打开手册这样的内置功能键也可以这样更改。按 Enter（或再次点击选中的行）输入文字：`\n` 是回车，`\t` 是 Tab，`\e` 是 Esc。例如 `git status\n` 会立即执行该命令。Del 把键交还给程序，R 恢复默认。功能键设置在窗口模式和帧缓冲模式中都会生效。

## 7. 图片与矢量图形

- **Kitty 图形**：`kitty +kitten icat 图片.png` 等工具可直接使用（PNG、RGB、RGBA、zlib 压缩 `o=z`、分块传输、删除、动画帧）。
- **iTerm2 内联图片**：`imgcat` 以及其他使用 `ESC ] 1337 ; File=inline=1:…` 的工具。
- **Sixel**：`img2sixel`、gnuplot 的 `set term sixelgd` 等。
- **Tektronix 4010/4014**：用 `CSI ? 38 h` 进入，用 `ESC ETX` 退出。可用 gnuplot 的 `set term tek40xx` 试用。GIN 模式（`ESC SUB`）会显示十字线：移动鼠标后按任意键即可发送位置；`ESC ENQ` 报告当前位置。
- **ReGIS**：`ESC P p … ESC \` 中的 P（位置）、V（直线）、C（圆、圆弧 `C(A…)`、曲线 `C(B)` / `C(S)` … `C(E)`）、F(…)（填充）、T（文字）、S(E)（擦除）、W(I(…))（颜色）命令，以及宏（用 `@:X…@;` 定义，用 `@X` 调用）。

矢量图形叠加显示在窗格上；绘制完成后，按任意键或执行 `clear` 即可关闭。

## 8. 配置文件

位置：`~/.config/lumora/lumora.toml`（若设置了 `XDG_CONFIG_HOME` 则在其下）。`lumora --print-config > ~/.config/lumora/lumora.toml` 会写出带注释的默认配置。菜单中的“重新载入配置文件”无需重启即可生效。

```toml
language = "en"                 # en | zh | ja | vi | ko | auto
theme = "midnight"              # lumora-dark lumora-light midnight ember forest paper
font_family = ["JetBrains Mono", "Noto Sans Mono CJK SC"]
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
fb_leader = "ctrl+b"            # 帧缓冲模式前导键
fb_font_size = 0                # 帧缓冲字号（像素），0 = font_size
fb_mouse = "/dev/input/mice"    # 帧缓冲鼠标，"" = 不使用

[[keys]]
key = "super+shift+enter"
action = "split_vertical"
```

在偏好设置中修改的快捷键会保存为 `[[keys]]` 条目；`action = "none"` 用于关闭某个默认按键并把它交给程序；`action = "send_text"` 加 `text = "…"` 会输入文字。

`[colors]` 表会替换主题颜色（foreground、background、cursor、cursor_text、selection_background、selection_foreground、tab_bar、tab_active、tab_inactive_text、split，以及 16 色 palette）。

动作名称：new_tab close_pane close_tab next_tab prev_tab tab_1 … tab_9 split_horizontal split_vertical next_pane prev_pane focus_left focus_right focus_up focus_down copy paste select_all find font_bigger font_smaller font_reset scroll_page_up scroll_page_down clear_scrollback toggle_fullscreen preferences manual about menu detach_pane merge_tab quit none。修饰键为 super、ctrl、alt 和 shift。

## 9. Linux 帧缓冲模式

在虚拟控制台（Ctrl+Alt+F3 等）中、无需 X11 或 Wayland，运行 `lumora --fb`。所有内容都与窗口模式一样绘制（标签栏、菜单、偏好设置、关于、使用手册），鼠标指针由 Lumora 自己绘制。

- 权限：`/dev/fb0` 需要 `video` 组，`/dev/input/mice` 需要 `input` 组：执行 `sudo usermod -aG video,input $USER` 后重新登录。
- 鼠标：带滚轮的鼠标（ImPS/2）也能滚动。所有鼠标操作（拖动标签页、合并、调整分屏、菜单）都与窗口模式相同。
- 剪贴板：仅在帧缓冲会话内使用的剪贴板。

按下前导键（默认 Ctrl+B，类似 tmux）后：

| 键 | 操作 |
| --- | --- |
| c | 新标签页 |
| n · p | 下一个 · 上一个标签页 |
| 1 – 9 | 选择标签页 |
| % · " | 左右 · 上下分屏 |
| o · 方向键 | 下一个窗格 · 按方向切换 |
| x | 关闭窗格 |
| ! | 把窗格移到新标签页 |
| & | 与相邻标签页合并 |
| [ · ] | 向上 · 向下翻一页 |
| + · - · 0 | 放大 · 缩小 · 还原字号 |
| , | 偏好设置 |
| ? | 使用手册 |
| i | 关于 Lumora |
| m | 菜单 |
| y · v | 复制 · 粘贴 |
| q | 退出 |
| 再按一次 Ctrl+B | 把 Ctrl+B 发送给程序 |

## 10. 故障排除

- **窗口空白或显示异常**：试试 `lumora --renderer cpu`。没有 GPU 时 Lumora 会自动改用 CPU 渲染。
- **中文、日文或韩文显示为方框**：安装 Noto Sans CJK 或其他 CJK 字体（Ubuntu：`fonts-noto-cjk`）。
- **表情符号显示为方框**：安装彩色表情字体（Ubuntu：`fonts-noto-color-emoji`）。
- **帧缓冲中没有鼠标**：检查 `input` 组权限和 `fb_mouse` 路径。
- **配置错误**：启动时会显示出错的行，并使用默认值。保存时旧文件会保留为 `lumora.toml.bak`。
- **日志**：`RUST_LOG=info lumora` 会显示正在使用的渲染方式和 GPU。

## 11. 关于

Lumora 采用 MIT 许可证。所用的库及其许可证列在 THIRD-PARTY-NOTICES 中，也可在菜单的“关于 Lumora”中查看。
