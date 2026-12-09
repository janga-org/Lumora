<p align="center"><img src="packaging/icon.png" width="128" alt="Lumora"></p>

[English](README.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [Tiếng Việt](README.vi.md) · [한국어](README.ko.md)

# Lumora

Lumora 是一款用 Rust 编写、运行于 macOS 和 Linux（x86_64、arm64、riscv64）的 GPU 加速终端。它支持标签页和分屏、用鼠标合并与拆分标签页、偏好设置窗口、终端内图像、Tektronix 4010/4014 与 ReGIS 矢量图形，以及 Linux 帧缓冲模式。

菜单、偏好设置和手册提供英文、中文、日文、越南文和韩文（默认英文）。详细用法见手册（[English](docs/MANUAL.md) · [中文](docs/MANUAL.zh.md) · [日本語](docs/MANUAL.ja.md) · [Tiếng Việt](docs/MANUAL.vi.md) · [한국어](docs/MANUAL.ko.md)）；在应用中按 F1（或选择菜单中的“使用手册”）也可以查看。

<p align="center"><img src="docs/screenshots/main.png" width="900" alt="分屏中的真彩色、终端内图片（Kitty 协议）和 ReGIS 矢量图形"></p>

## 功能

| 功能 | 说明 |
| --- | --- |
| 渲染 | GPU（wgpu：macOS 上为 Metal，Linux 上为 Vulkan/OpenGL）。没有 GPU 或只有软件 GPU 时**自动改用 CPU 渲染** |
| 终端 | 兼容 xterm 的 VT 解析器，256 色与真彩色，粗体/斜体/下划线/删除线/反色，备用屏幕，滚动区域，鼠标报告（SGR 1006），括号粘贴，OSC 52 剪贴板 |
| CJK | 双宽字符，输入法预编辑显示，自动后备字体（D2Coding、Apple SD Gothic Neo、Noto CJK …） |
| 文字 | 彩色表情符号，组合字符（越南语声调符号、韩文字母），支持连字的字体可显示连字 |
| 查找、链接、通知 | 回滚缓冲区查找（⌘F / Ctrl+Shift+F），用 ⌘/Ctrl 点击打开 URL 和 OSC 8 链接，桌面通知（OSC 9、OSC 777） |
| 语言 | 菜单、偏好设置和手册支持 English、中文、日本語、Tiếng Việt、한국어，可在偏好设置中切换 |
| 标签页与分屏 | 标签页，左右与上下分屏，拖动分隔线调整大小，用方向键切换焦点，新标签页和分屏从当前文件夹启动 |
| 用鼠标合并与拆分 | 拖动标签页调整顺序，把标签页拖到另一个标签页的窗格上即可**合并**，拖动窗格（Ctrl+Shift+拖动）放到另一窗格旁或另一个标签页中，拖到标签栏上即可**拆分**为新标签页 |
| 菜单与偏好设置 | ≡ 菜单、右键菜单、macOS 菜单栏。偏好设置（6 种主题、字体、字号、光标、回滚、键盘快捷键 …）立即生效，并保存到配置文件 |
| 关于与手册 | 应用内的“关于 Lumora”窗口和手册查看器（五种语言，按 `L` 切换） |
| 图像 | Kitty 图形协议（包括 `o=z` 压缩和动画），iTerm2 内嵌图像（OSC 1337），Sixel |
| 矢量图形 | Tektronix 4010/4014（用 `CSI ?38h` 进入，用 `ESC ETX` 退出），ReGIS（`DCS p … ST`，P·V·C·T·S(E)·W(I) 命令、填充、曲线、圆弧和宏），Tektronix GIN 十字光标输入 |
| Linux 帧缓冲 | 不需要 X11 或 Wayland，直接绘制到 `/dev/fb0`（`lumora --fb`），鼠标（含滚轮）、菜单和偏好设置与窗口模式相同 |
| macOS 与 Linux 界面一致 | Lumora 自己绘制标签栏和菜单，因此两者外观相同。在 Linux 上 `window_decorations = "lumora"` 可得到无边框窗口 |

## 截图

| 偏好设置 | 键盘快捷键（偏好设置 → 修改…） |
| --- | --- |
| <img src="docs/screenshots/preferences.png" alt="偏好设置"> | <img src="docs/screenshots/shortcuts.png" alt="键盘快捷键（偏好设置 → 修改…）"> |

## 安装

从 [Releases](../../releases) 页面下载文件：

| 系统 | 文件 | 安装方法 |
| --- | --- | --- |
| macOS（Apple 芯片） | `Lumora-<版本>-macOS-arm64.zip` | 解压后把 `Lumora.app` 移到“应用程序” |
| Ubuntu 24.04 | `lumora_<版本>_ubuntu24.04_<架构>.deb` | `sudo apt install ./lumora_<版本>_ubuntu24.04_<架构>.deb` |
| 其他 Linux（glibc 2.28 及以上） | `lumora-<版本>-linux-<架构>.tar.gz` | 解压后运行 `./install.sh`（安装到 `~/.local`；为所有用户安装用 `sudo ./install.sh /usr/local`） |

Linux 文件提供 x86_64（amd64）、aarch64（arm64）和 riscv64 版本。`SHA256SUMS.txt` 中列有校验和。

## 构建

需要 Rust 1.80 或更高版本。

```bash
cargo build --release
```

macOS 应用程序包（`dist/Lumora.app`）：

```bash
scripts/build-macos.sh
```

在 macOS 上交叉编译 Linux 可执行文件（需要 zig，目标为 glibc 2.28+，生成 `dist/lumora-linux-x86_64`、`-aarch64`、`-riscv64`）：

```bash
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu
scripts/build-linux.sh                 # 全部三种
scripts/build-linux.sh riscv64         # 只构建一种
```

在 Linux 上直接运行 `cargo build --release` 即可。运行时如果有 Vulkan 或 OpenGL 驱动，Lumora 使用 GPU，否则使用 CPU 渲染。

## 运行

```
lumora                     启动登录 shell
lumora -e htop             运行其他程序
lumora --renderer cpu      强制使用 CPU 渲染（也可用 gpu / auto，或环境变量 LUMORA_RENDERER）
lumora --fb [/dev/fb0]     Linux 帧缓冲模式（在虚拟控制台中运行；需要 video 和 input 组）
lumora --print-config      输出带注释的默认配置
```

## 常用快捷键

| 操作 | macOS | Linux |
| --- | --- | --- |
| 新建标签页 | ⌘T | Ctrl+Shift+T |
| 关闭窗格 / 关闭标签页 | ⌘W / ⌘⇧W | Ctrl+Shift+W / Ctrl+Shift+Q |
| 左右分屏 / 上下分屏 | ⌘D / ⌘⇧D | Ctrl+Shift+D / Ctrl+Shift+E |
| 将窗格移到新标签页 / 合并标签页 | ⌘⇧T / ⌘⇧M | Ctrl+Shift+N / Ctrl+Shift+M |
| 复制 / 粘贴 | ⌘C / ⌘V | Ctrl+Shift+C / Ctrl+Shift+V |
| 偏好设置 / 手册 | ⌘, / F1 | Ctrl+Shift+, / F1 |

全部快捷键、鼠标操作和帧缓冲模式的前导键（先按 Ctrl+B，再按 `c` `%` `"` `!` `&` `,` `?` …）见[手册](docs/MANUAL.zh.md)。

## 配置

在偏好设置（⌘,）中修改后按**保存**（键盘快捷键和 F1–F12 也可在偏好设置 → 键盘快捷键中修改；菜单会显示当前使用的按键），或直接编辑 `~/.config/lumora/lumora.toml`。`lumora --print-config > ~/.config/lumora/lumora.toml` 可生成带注释的默认配置文件。

```toml
theme = "midnight"
font_family = ["JetBrains Mono", "D2Coding"]
font_size = 15

[[keys]]
key = "super+shift+enter"
action = "split_vertical"
```

## 试试图像和矢量图形

```bash
# iTerm2（类似 imgcat）、Kitty（类似 kitty +kitten icat）和 Sixel（类似 img2sixel）都能显示
printf '\e]1337;File=inline=1:%s\a\n' "$(base64 < picture.png)"

# Tektronix：在 gnuplot 中  set term tek40xx ; plot sin(x)
# ReGIS
printf '\eP0pS(E)P[400,240]C[+120,+0]T"hello"\e\\'
```

更多测试脚本在 `examples/` 中。

## 已知限制

- 用 ZWJ 连接的表情符号（如家庭表情）会分开显示为各个部分。
- 连字只用于 `->`、`!=` 这样的标点序列，不用于字母。
- Linux 窗口模式和帧缓冲模式只经过交叉编译和单元测试检查，尚未在真实的 Linux 硬件上运行。

## 许可证

MIT（[LICENSE](LICENSE)）。第三方库列在 [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) 中。
