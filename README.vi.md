<p align="center"><img src="packaging/icon.png" width="128" alt="Lumora"></p>

[English](README.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [Tiếng Việt](README.vi.md) · [한국어](README.ko.md)

# Lumora

Lumora là trình giả lập terminal tăng tốc bằng GPU, viết bằng Rust, chạy trên macOS và Linux (x86_64, arm64, riscv64). Lumora có thẻ và chia khung, gộp và tách thẻ bằng chuột, cửa sổ tùy chỉnh, hiển thị ảnh ngay trong terminal, đồ họa vector Tektronix 4010/4014 và ReGIS, cùng chế độ framebuffer trên Linux.

Menu, tùy chỉnh và hướng dẫn có bằng tiếng Anh, tiếng Trung, tiếng Nhật, tiếng Việt và tiếng Hàn (mặc định là tiếng Anh). Cách dùng chi tiết có trong hướng dẫn ([English](docs/MANUAL.md) · [中文](docs/MANUAL.zh.md) · [日本語](docs/MANUAL.ja.md) · [Tiếng Việt](docs/MANUAL.vi.md) · [한국어](docs/MANUAL.ko.md)); trong ứng dụng, nhấn F1 (hoặc chọn "Hướng dẫn" trong menu) để xem.

<p align="center"><img src="docs/screenshots/main.png" width="900" alt="Chia khung với màu thật, hình ảnh trong terminal (giao thức Kitty) và đồ họa vector ReGIS"></p>

## Tính năng

| Tính năng | Chi tiết |
| --- | --- |
| Kết xuất | GPU (wgpu: Metal trên macOS, Vulkan/OpenGL trên Linux). **Tự chuyển sang kết xuất bằng CPU** khi không có GPU hoặc chỉ có GPU phần mềm |
| Terminal | Bộ phân tích VT tương thích xterm, 256 màu và màu thật, đậm/nghiêng/gạch dưới/gạch ngang/đảo màu, màn hình phụ, vùng cuộn, báo cáo chuột (SGR 1006), dán có ngoặc (bracketed paste), clipboard OSC 52 |
| CJK | Ký tự rộng gấp đôi, hiển thị chữ đang soạn của bộ gõ, phông dự phòng tự động (D2Coding, Apple SD Gothic Neo, Noto CJK …) |
| Chữ | Emoji màu, dấu kết hợp (dấu thanh tiếng Việt, chữ cái Hangul), chữ ghép với phông có hỗ trợ |
| Tìm, liên kết, thông báo | Tìm trong vùng cuộn lại (⌘F / Ctrl+Shift+F), mở URL và liên kết OSC 8 bằng ⌘/Ctrl-nhấp, thông báo trên màn hình (OSC 9, OSC 777) |
| Ngôn ngữ | English, 中文, 日本語, Tiếng Việt, 한국어 cho menu, tùy chỉnh và hướng dẫn; đổi trong Tùy chỉnh |
| Thẻ và chia khung | Thẻ, chia trái/phải và trên/dưới, kéo đường chia để đổi kích thước, chuyển khung bằng phím mũi tên, thẻ và khung mới mở ở thư mục hiện tại |
| Gộp và tách bằng chuột | Kéo thẻ để sắp xếp lại, thả một thẻ lên các khung của thẻ khác để **gộp**, kéo một khung (Ctrl+Shift+kéo) sang cạnh khung khác hoặc sang thẻ khác, thả lên thanh thẻ để **tách** thành thẻ mới |
| Menu và tùy chỉnh | Menu ≡, menu chuột phải, thanh menu macOS. Tùy chỉnh (6 chủ đề, phông, cỡ chữ, con trỏ, vùng cuộn lại, phím tắt …) có hiệu lực ngay và được lưu vào tệp cấu hình |
| Giới thiệu và hướng dẫn | Cửa sổ "Giới thiệu Lumora" và trình xem hướng dẫn trong ứng dụng (năm ngôn ngữ, đổi bằng `L`) |
| Ảnh | Giao thức đồ họa Kitty (gồm nén `o=z` và ảnh động), ảnh nội tuyến iTerm2 (OSC 1337), Sixel |
| Đồ họa vector | Tektronix 4010/4014 (vào bằng `CSI ?38h`, ra bằng `ESC ETX`), ReGIS (`DCS p … ST`, các lệnh P·V·C·T·S(E)·W(I), tô màu, đường cong, cung tròn và macro), nhập con trỏ chữ thập Tektronix GIN |
| Framebuffer Linux | Vẽ thẳng lên `/dev/fb0` không cần X11 hay Wayland (`lumora --fb`), có chuột (kể cả con lăn), menu và tùy chỉnh như ở chế độ cửa sổ |
| Giao diện giống nhau trên macOS và Linux | Lumora tự vẽ thanh thẻ và menu nên hai bên trông giống nhau. Trên Linux, `window_decorations = "lumora"` cho cửa sổ không viền |

## Ảnh chụp màn hình

| Tùy chỉnh | Phím tắt (Tùy chỉnh → Thay đổi…) |
| --- | --- |
| <img src="docs/screenshots/preferences.png" alt="Tùy chỉnh"> | <img src="docs/screenshots/shortcuts.png" alt="Phím tắt (Tùy chỉnh → Thay đổi…)"> |

## Cài đặt

Tải tệp từ trang [Releases](../../releases):

| Hệ thống | Tệp | Cách cài |
| --- | --- | --- |
| macOS (Apple silicon) | `Lumora-<phiên bản>-macOS-arm64.zip` | Giải nén rồi chuyển `Lumora.app` vào Applications |
| Ubuntu 24.04 | `lumora_<phiên bản>_ubuntu24.04_<kiến trúc>.deb` | `sudo apt install ./lumora_<phiên bản>_ubuntu24.04_<kiến trúc>.deb` |
| Linux khác (glibc 2.28 trở lên) | `lumora-<phiên bản>-linux-<kiến trúc>.tar.gz` | Giải nén rồi chạy `./install.sh` (cài vào `~/.local`; cài cho mọi người dùng: `sudo ./install.sh /usr/local`) |

Tệp Linux có cho x86_64 (amd64), aarch64 (arm64) và riscv64. `SHA256SUMS.txt` liệt kê mã kiểm tra.

## Biên dịch

Cần Rust 1.80 trở lên.

```bash
cargo build --release
```

Gói ứng dụng macOS (`dist/Lumora.app`):

```bash
scripts/build-macos.sh
```

Biên dịch chéo tệp chạy Linux trên macOS (cần zig, nhắm tới glibc 2.28+, tạo `dist/lumora-linux-x86_64`, `-aarch64`, `-riscv64`):

```bash
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu
scripts/build-linux.sh                 # cả ba
scripts/build-linux.sh riscv64         # chỉ một
```

Trên chính Linux, chỉ cần `cargo build --release`. Khi chạy, Lumora dùng GPU nếu có trình điều khiển Vulkan hoặc OpenGL, nếu không thì kết xuất bằng CPU.

## Chạy

```
lumora                     mở shell đăng nhập
lumora -e htop             chạy chương trình khác
lumora --renderer cpu      bắt buộc kết xuất bằng CPU (cũng có gpu / auto, hoặc biến LUMORA_RENDERER)
lumora --fb [/dev/fb0]     chế độ framebuffer Linux (trên console ảo; cần nhóm video và input)
lumora --print-config      in cấu hình mặc định có chú thích
```

## Phím tắt thường dùng

| Thao tác | macOS | Linux |
| --- | --- | --- |
| Thẻ mới | ⌘T | Ctrl+Shift+T |
| Đóng khung / đóng thẻ | ⌘W / ⌘⇧W | Ctrl+Shift+W / Ctrl+Shift+Q |
| Chia trái/phải / trên/dưới | ⌘D / ⌘⇧D | Ctrl+Shift+D / Ctrl+Shift+E |
| Chuyển khung sang thẻ mới / gộp thẻ | ⌘⇧T / ⌘⇧M | Ctrl+Shift+N / Ctrl+Shift+M |
| Sao chép / dán | ⌘C / ⌘V | Ctrl+Shift+C / Ctrl+Shift+V |
| Tùy chỉnh / hướng dẫn | ⌘, / F1 | Ctrl+Shift+, / F1 |

Mọi phím tắt, thao tác chuột và phím tiền tố của chế độ framebuffer (Ctrl+B rồi `c` `%` `"` `!` `&` `,` `?` …) có trong [hướng dẫn](docs/MANUAL.vi.md).

## Cấu hình

Đổi cài đặt trong Tùy chỉnh (⌘,) rồi nhấn **Lưu** (phím tắt và F1–F12 cũng đổi được trong Tùy chỉnh → Phím tắt; menu hiện phím đang dùng), hoặc sửa trực tiếp `~/.config/lumora/lumora.toml`. `lumora --print-config > ~/.config/lumora/lumora.toml` tạo tệp mặc định có chú thích.

```toml
theme = "midnight"
font_family = ["JetBrains Mono", "D2Coding"]
font_size = 15

[[keys]]
key = "super+shift+enter"
action = "split_vertical"
```

## Thử ảnh và đồ họa vector

```bash
# iTerm2 (giống imgcat), Kitty (giống kitty +kitten icat) và Sixel (giống img2sixel) đều hiển thị được
printf '\e]1337;File=inline=1:%s\a\n' "$(base64 < picture.png)"

# Tektronix: trong gnuplot  set term tek40xx ; plot sin(x)
# ReGIS
printf '\eP0pS(E)P[400,240]C[+120,+0]T"hello"\e\\'
```

Các tập lệnh thử khác nằm trong `examples/`.

## Hạn chế đã biết

- Emoji nối bằng ZWJ (như emoji gia đình) được vẽ thành từng phần riêng.
- Chữ ghép chỉ áp dụng cho chuỗi dấu như `->` và `!=`, không áp dụng cho chữ cái.
- Chế độ cửa sổ và framebuffer trên Linux mới chỉ được kiểm tra bằng biên dịch chéo và kiểm thử đơn vị; chưa chạy trên phần cứng Linux thật.

## Giấy phép

MIT ([LICENSE](LICENSE)). Các thư viện bên thứ ba được liệt kê trong [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
