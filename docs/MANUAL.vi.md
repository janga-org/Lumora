[English](MANUAL.md) · [中文](MANUAL.zh.md) · [日本語](MANUAL.ja.md) · [Tiếng Việt](MANUAL.vi.md) · [한국어](MANUAL.ko.md)

# Hướng dẫn sử dụng Lumora

Lumora là trình giả lập terminal tăng tốc bằng GPU cho macOS và Linux (x86_64, arm64 và riscv64). Lumora có thẻ và chia khung, gộp và tách thẻ bằng chuột, hiển thị hình ảnh trong terminal (Kitty, iTerm2, Sixel), đồ họa vector Tektronix 4010/4014 và ReGIS, cùng chế độ framebuffer trên Linux chạy không cần X11 hay Wayland. Menu, phần tùy chỉnh và tài liệu này có bằng tiếng Anh, tiếng Trung, tiếng Nhật, tiếng Việt và tiếng Hàn.

## 1. Bắt đầu

- macOS: chuyển `Lumora.app` vào thư mục Applications rồi mở.
- Ubuntu: `sudo apt install ./lumora_<phiên-bản>_ubuntu24.04_<kiến-trúc>.deb` (amd64, arm64, riscv64).
- Linux khác: chép `lumora-linux-<kiến-trúc>` vào một thư mục trong `PATH` với tên `lumora` rồi chạy.
- Lumora mở shell đăng nhập của bạn. Để chạy chương trình khác, dùng `lumora -e htop`.

| Lệnh | Ý nghĩa |
| --- | --- |
| `lumora` | Mở shell đăng nhập |
| `lumora -e chương-trình tham-số…` | Chạy chương trình thay cho shell |
| `lumora --config tệp` | Dùng tệp cấu hình khác |
| `lumora --renderer auto/gpu/cpu` | Chọn cách kết xuất (giống `LUMORA_RENDERER`) |
| `lumora --fb [/dev/fb0]` | Chế độ framebuffer trên Linux |
| `lumora --print-config` | In cấu hình mặc định kèm chú thích |
| `lumora -V` / `-h` | Phiên bản / trợ giúp |

## 2. Cửa sổ

- **Thanh thẻ**: các thẻ nằm cạnh nhau ở phía trên. Trên macOS, thanh thẻ gộp với thanh tiêu đề, nằm bên phải các nút cửa sổ.
- **Thẻ** hiện số thứ tự và tiêu đề; thẻ đã chia có thêm số khung, ví dụ `⧉2`. Nút đóng `×` hiện ra khi rê chuột lên.
- **Nút ＋**: mở thẻ mới.
- **Nút ≡**: mở menu Lumora (thẻ mới, chia khung, gộp, cỡ chữ, tùy chỉnh, hướng dẫn, giới thiệu, thoát).
- **Đường chia** giữa các khung sáng lên khi rê chuột; kéo để đổi kích thước.
- **Tìm** (⌘F, Linux Ctrl+Shift+F): một ô ở góc trên bên phải của khung tìm trong toàn bộ lịch sử cuộn, không phân biệt chữ hoa chữ thường. Enter hoặc ↓ chuyển tới kết quả sau, Shift+Enter hoặc ↑ về kết quả trước, Esc để đóng. Mọi kết quả đều được tô sáng.
- **Liên kết**: địa chỉ web trong văn bản và liên kết do chương trình gửi (OSC 8) được gạch chân. Giữ ⌘ (Linux Ctrl) rồi nhấp để mở; menu chuột phải có "Mở liên kết" và "Sao chép liên kết". Chỉ mở liên kết http, https, file, ftp và mailto. Liên kết file không mở tệp mà hiện thư mục chứa tệp đó, nên liên kết không thể chạy chương trình.
- **Thông báo**: chương trình có thể hiện thông báo trên màn hình bằng OSC 9 hoặc OSC 777 (tối đa một thông báo mỗi giây; Linux dùng `notify-send`).
- **Chữ**: emoji màu, dấu kết hợp (như dấu thanh tiếng Việt) và chữ cái Hangul được ghép trong ô. Với phông có chữ ghép, khi bật "Chữ ghép" các ký hiệu như `->` và `!=` được vẽ liền nhau.

## 3. Chuột

| Thao tác | Kết quả |
| --- | --- |
| Nhấp vào thẻ | Chuyển sang thẻ đó |
| Nhấp `×` của thẻ, hoặc nhấp chuột giữa | Đóng thẻ |
| Kéo thẻ sang ngang | Đổi thứ tự thẻ |
| Kéo thẻ xuống một khung | **Gộp**: các khung của thẻ đó vào thẻ đang hiện, ở phía bạn thả |
| Nhấp chuột phải vào thẻ | Menu thẻ (đóng, gộp với thẻ bên trái/phải, di chuyển) |
| Kéo phần trống của thanh thẻ | Di chuyển cửa sổ (nhấp đúp để phóng to) |
| Lăn chuột trên thanh thẻ | Chuyển thẻ |
| Kéo đường chia | Đổi kích thước khung |
| Kéo trong khung | Chọn chữ (nhấp đúp chọn từ, nhấp ba lần chọn dòng) |
| Shift + nhấp | Mở rộng vùng chọn / chọn cả khi chương trình đang dùng chuột |
| Ctrl+Shift + kéo (trên macOS cũng có thể ⌘⌥ + kéo) | **Di chuyển khung**: thả cạnh khung khác, hoặc thả lên thanh thẻ để thành thẻ mới. Khi kéo qua một thẻ, thẻ đó hiện ra, nên có thể chuyển khung giữa các thẻ |
| Nhấp chuột phải trong khung | Menu khung (sao chép, dán, chọn tất cả, chia, chuyển sang thẻ mới, đóng …) |
| Nhấp chuột giữa | Dán |
| Lăn chuột | Xem lịch sử cuộn (chương trình toàn màn hình nhận phím mũi tên hoặc báo cáo chuột) |

Khi kéo, vị trí thả được xem trước bằng một hình chữ nhật sáng. Thả gần một cạnh của khung (trái, phải, trên hoặc dưới) sẽ chiếm nửa bên đó.

## 4. Phím tắt

| Thao tác | macOS | Linux |
| --- | --- | --- |
| Thẻ mới | ⌘T | Ctrl+Shift+T |
| Đóng khung | ⌘W | Ctrl+Shift+W |
| Đóng thẻ | ⌘⇧W | Ctrl+Shift+Q |
| Thẻ sau / trước | ⌘⇧] / ⌘⇧[, Ctrl+Tab | Ctrl+Tab, Ctrl+PgDn / PgUp |
| Thẻ 1–9 | ⌘1 … ⌘9 | Alt+1 … Alt+9 |
| Chia trái/phải | ⌘D | Ctrl+Shift+D |
| Chia trên/dưới | ⌘⇧D | Ctrl+Shift+E |
| Khung sau / trước | ⌘] / ⌘[ | Ctrl+Shift+] / [ |
| Chuyển khung theo hướng | ⌘⌥ phím mũi tên | Ctrl+Shift+phím mũi tên |
| Chuyển khung sang thẻ mới | ⌘⇧T | Ctrl+Shift+N |
| Gộp thẻ với thẻ bên cạnh | ⌘⇧M | Ctrl+Shift+M |
| Sao chép / dán | ⌘C / ⌘V | Ctrl+Shift+C / Ctrl+Shift+V, Ctrl+Insert / Shift+Insert, hoặc menu Sửa |
| Chọn tất cả | ⌘A | Ctrl+Shift+A |
| Tìm | ⌘F | Ctrl+Shift+F |
| Chữ to / nhỏ / mặc định | ⌘= / ⌘- / ⌘0 | Ctrl+= / Ctrl+- / Ctrl+0 |
| Cuộn một trang | ⇧PgUp / ⇧PgDn | như trên |
| Xóa lịch sử cuộn | ⌘K | Ctrl+Shift+K |
| Toàn màn hình | ⌘⌃F | F11 |
| Tùy chỉnh | ⌘, | Ctrl+Shift+, hoặc Ctrl+Shift+P |
| Hướng dẫn | F1 | F1 |
| Mở menu | (thanh menu) | F10 |
| Thoát | ⌘Q | đóng cửa sổ |

Phím tắt dựa theo vị trí phím (bố cục US), nên dùng được với mọi bộ gõ, kể cả khi đang gõ tiếng Việt. Có thể đổi trong Tùy chỉnh → Phím tắt, hoặc bằng `[[keys]]` trong tệp cấu hình (mục 8). Menu luôn hiện phím đang dùng.

## 5. Menu

Trên Linux, thanh thẻ có nút **Menu** và **Sửa**. Ở chế độ framebuffer, nhấn Ctrl+B rồi Y để sao chép vùng chọn, Ctrl+B rồi V để dán từ bộ nhớ tạm riêng của Lumora.

- **Thanh menu macOS**: Lumora (giới thiệu, tùy chỉnh, sửa/tải lại tệp cấu hình, ẩn, thoát) · Shell (thẻ mới, chia khung, chuyển sang thẻ mới, gộp, đóng) · Sửa (sao chép, dán, chọn tất cả, tìm, xóa lịch sử cuộn) · Xem (cỡ chữ, toàn màn hình) · Cửa sổ · Trợ giúp (hướng dẫn).
- **Menu ≡ / menu chuột phải** trông giống nhau trên macOS, Linux và framebuffer. Chọn bằng chuột, hoặc bằng ↑↓ và Enter; Esc để đóng. Menu dài hơn cửa sổ thì cuộn lên xuống bằng con lăn hoặc mũi tên ▲ ▼.
- **Hướng dẫn**: F1 mở tài liệu này theo ngôn ngữ hiện tại; phím L chuyển qua lại giữa năm ngôn ngữ.

## 6. Tùy chỉnh

Mở bằng ⌘, (Linux Ctrl+Shift+,) hoặc "Tùy chỉnh…" trong menu. Thay đổi có hiệu lực ngay; **Lưu** ghi vào tệp cấu hình để giữ cho lần sau.

| Mục | Giá trị |
| --- | --- |
| Ngôn ngữ | English · 中文 · 日本語 · Tiếng Việt · 한국어 (menu đổi ngay) |
| Chủ đề màu | Lumora Tối · Lumora Sáng · Nửa đêm · Than hồng · Rừng · Giấy |
| Phông chữ | Trên Linux: mọi phông đã cài, kể cả phông tỷ lệ; trên macOS: các phông đơn cách đã cài. Dùng Page Up/Down để đi nhanh trong danh sách trên Linux. |
| Cỡ chữ · chiều cao dòng · lề trong | −/＋. Trên Linux mặc định là 12 pt với lưới 80×24, và cửa sổ mở ra không quá 80% màn hình. |
| Kiểu con trỏ | khối · thanh dọc · gạch dưới |
| Số dòng cuộn lại | 1.000 đến 100.000 |
| Chữ đậm dùng màu sáng | bật / tắt |
| Chọn là sao chép | bật / tắt |
| Chữ ghép | bật / tắt |
| Phím Option làm Alt (macOS) | trái · phải · cả hai · không dùng (sau khi khởi động lại) |
| Kết xuất | tự động (GPU, nếu không được thì CPU) · GPU · CPU (sau khi khởi động lại) |
| Viền cửa sổ | tự động · thanh tiêu đề hệ thống · thanh thẻ Lumora (sau khi khởi động lại) |
| Phím tắt | Thay đổi… mở danh sách phím tắt (xem bên dưới) |

Trên Orange Pi RV2, chế độ tự động dùng CPU để tránh lỗi trình điều khiển PowerVR của bo mạch.

Phím: ↑↓ di chuyển, ←→ đổi giá trị, S lưu, Esc đóng. Các nút: sửa tệp cấu hình (mở `$EDITOR` trong thẻ mới), mặc định, đóng, lưu.

### Phím tắt

Chọn **Phím tắt → Thay đổi…** để xem mọi lệnh cùng phím của nó. Chọn một lệnh rồi nhấn Enter (hoặc bấm chuột), sau đó nhấn tổ hợp mới; Esc để hủy. Chữ cái, Enter, phím mũi tên và các phím tương tự cần kèm Ctrl, Alt hoặc ⌘ (Super trên Linux); phím chức năng dùng riêng được. Nếu phím đó đang thuộc lệnh khác, lệnh kia sẽ mất phím và dòng trạng thái sẽ báo. Del xóa phím tắt, R trả lệnh về mặc định, **Khôi phục tất cả** trả mọi phím về mặc định. Thay đổi có hiệu lực ngay và hiện trong menu ≡, menu khung và thanh menu macOS; nhấn **Lưu** để giữ lại. Thanh menu macOS chỉ hiện phím tắt có ⌘, các phím khác vẫn hoạt động. Danh sách còn có Sửa tệp cấu hình, Tải lại tệp cấu hình và Thu nhỏ.

**Phím chức năng F1–F12** nằm ở cuối danh sách. Với mỗi phím, dùng ←→ (hoặc mũi tên ‹ ›) để chọn việc nó làm: gửi cho chương trình như thường, gõ một đoạn chữ, hoặc chạy bất kỳ lệnh Lumora nào. Các phím chức năng có sẵn như F1 mở hướng dẫn cũng đổi được theo cách này. Enter (hoặc bấm lại vào dòng đang chọn) để nhập chữ: `\n` là Enter, `\t` là Tab, `\e` là Esc. Ví dụ `git status\n` sẽ chạy lệnh ngay khi nhấn. Del trả phím về cho chương trình, R khôi phục mặc định. Cài đặt phím chức năng áp dụng cho cả chế độ cửa sổ lẫn framebuffer.

## 7. Hình ảnh và đồ họa vector

- **Đồ họa Kitty**: các công cụ như `kitty +kitten icat ảnh.png` dùng được ngay (PNG, RGB, RGBA, nén zlib `o=z`, truyền theo nhiều phần, xóa, khung hình động).
- **Ảnh nội dòng iTerm2**: `imgcat` và các công cụ dùng `ESC ] 1337 ; File=inline=1:…`.
- **Sixel**: `img2sixel`, gnuplot `set term sixelgd`, v.v.
- **Tektronix 4010/4014**: vào bằng `CSI ? 38 h`, thoát bằng `ESC ETX`. Thử với gnuplot `set term tek40xx`. Chế độ GIN (`ESC SUB`) hiện dấu thập: di chuột rồi nhấn một phím để gửi vị trí; `ESC ENQ` báo vị trí hiện tại.
- **ReGIS**: các lệnh P (vị trí), V (đường thẳng), C (đường tròn, cung `C(A…)`, đường cong `C(B)` / `C(S)` … `C(E)`), F(…) (tô màu), T (chữ), S(E) (xóa), W(I(…)) (màu) và macro (định nghĩa bằng `@:X…@;`, gọi bằng `@X`) bên trong `ESC P p … ESC \`.

Hình vector hiện đè lên khung; khi vẽ xong, nhấn phím bất kỳ hoặc `clear` để ẩn.

## 8. Tệp cấu hình

Vị trí: `~/.config/lumora/lumora.toml` (nằm dưới `XDG_CONFIG_HOME` nếu có). `lumora --print-config > ~/.config/lumora/lumora.toml` tạo tệp mặc định kèm chú thích. "Tải lại tệp cấu hình" trong menu áp dụng mà không cần khởi động lại.

```toml
language = "vi"                 # en | zh | ja | vi | ko | auto
theme = "midnight"              # lumora-dark lumora-light midnight ember forest paper
font_family = ["JetBrains Mono", "DejaVu Sans Mono"]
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
fb_leader = "ctrl+b"            # phím tiền tố ở chế độ framebuffer
fb_font_size = 0                # cỡ chữ framebuffer (px), 0 = font_size
fb_mouse = "/dev/input/mice"    # chuột framebuffer, "" = không dùng

[[keys]]
key = "super+shift+enter"
action = "split_vertical"
```

Phím tắt đổi trong Tùy chỉnh được lưu thành các mục `[[keys]]`; `action = "none"` tắt một phím mặc định và để phím đó tới chương trình; `action = "send_text"` cùng `text = "…"` sẽ gõ chữ.

Bảng `[colors]` thay cho màu của chủ đề (foreground, background, cursor, cursor_text, selection_background, selection_foreground, tab_bar, tab_active, tab_inactive_text, split và bảng màu palette 16 màu).

Tên thao tác: new_tab close_pane close_tab next_tab prev_tab tab_1 … tab_9 split_horizontal split_vertical next_pane prev_pane focus_left focus_right focus_up focus_down copy paste select_all find font_bigger font_smaller font_reset scroll_page_up scroll_page_down clear_scrollback toggle_fullscreen preferences manual about menu detach_pane merge_tab quit none. Phím bổ trợ là super, ctrl, alt và shift.

## 9. Chế độ framebuffer trên Linux

Chạy `lumora --fb` trên console ảo (Ctrl+Alt+F3 …) mà không cần X11 hay Wayland. Mọi thứ được vẽ giống như trong cửa sổ (thanh thẻ, menu, tùy chỉnh, giới thiệu, hướng dẫn) và Lumora tự vẽ con trỏ chuột.

- Quyền: `/dev/fb0` cần nhóm `video`, `/dev/input/mice` cần nhóm `input`: chạy `sudo usermod -aG video,input $USER` rồi đăng nhập lại.
- Chuột: chuột có con lăn (ImPS/2) cũng cuộn được. Mọi thao tác chuột (kéo thẻ, gộp, đổi kích thước khung, menu) giống như trong cửa sổ.
- Bộ nhớ tạm: bộ nhớ tạm riêng của phiên framebuffer.

Sau phím tiền tố (mặc định Ctrl+B, giống tmux):

| Phím | Thao tác |
| --- | --- |
| c | Thẻ mới |
| n · p | Thẻ sau · trước |
| 1 – 9 | Chọn thẻ |
| % · " | Chia trái/phải · trên/dưới |
| o · phím mũi tên | Khung sau · chuyển khung theo hướng |
| x | Đóng khung |
| ! | Chuyển khung sang thẻ mới |
| & | Gộp thẻ với thẻ bên cạnh |
| [ · ] | Cuộn lên · xuống một trang |
| + · - · 0 | Chữ to · nhỏ · mặc định |
| , | Tùy chỉnh |
| ? | Hướng dẫn |
| i | Giới thiệu Lumora |
| m | Menu |
| y · v | Sao chép · dán |
| q | Thoát |
| Ctrl+B lần nữa | Gửi Ctrl+B cho chương trình |

## 10. Xử lý sự cố

- **Cửa sổ trống hoặc hiển thị lỗi**: thử `lumora --renderer cpu`. Khi không có GPU, Lumora tự chuyển sang kết xuất bằng CPU.
- **Dấu tiếng Việt hiển thị sai**: dùng phông có đủ dấu tiếng Việt, ví dụ DejaVu Sans Mono hoặc Noto Sans Mono.
- **Chữ Trung, Nhật, Hàn hiện thành ô vuông**: cài Noto Sans CJK (Ubuntu: `fonts-noto-cjk`).
- **Emoji hiện thành ô vuông**: cài phông emoji màu (Ubuntu: `fonts-noto-color-emoji`).
- **Không có chuột trong framebuffer**: kiểm tra nhóm `input` và đường dẫn `fb_mouse`.
- **Lỗi cấu hình** được in kèm số dòng khi khởi động, và Lumora dùng giá trị mặc định. Khi lưu, tệp cũ được giữ lại thành `lumora.toml.bak`.
- **Nhật ký**: `RUST_LOG=info lumora` cho biết cách kết xuất và GPU đang dùng.

## 11. Giới thiệu

Lumora dùng giấy phép MIT. Các thư viện và giấy phép của chúng được liệt kê trong THIRD-PARTY-NOTICES và trong "Giới thiệu Lumora" ở menu.
