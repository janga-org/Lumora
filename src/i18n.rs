//! User interface languages. English is the default; the `language`
//! option (or the Language row in Preferences) picks another one.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Zh,
    Ja,
    Vi,
    Ko,
}

/// Configuration id and native name of every language, in menu order.
pub const LANGS: [(Lang, &str, &str); 5] = [
    (Lang::En, "en", "English"),
    (Lang::Zh, "zh", "中文 (简体)"),
    (Lang::Ja, "ja", "日本語"),
    (Lang::Vi, "vi", "Tiếng Việt"),
    (Lang::Ko, "ko", "한국어"),
];

static CURRENT: AtomicU8 = AtomicU8::new(0);

impl Lang {
    fn index(self) -> usize {
        LANGS.iter().position(|(l, _, _)| *l == self).unwrap_or(0)
    }

    pub fn id(self) -> &'static str {
        LANGS[self.index()].1
    }

    /// "en", "ko", "zh_CN.UTF-8", "ja-JP" … ; "auto" follows the system
    /// locale; anything unknown is English.
    pub fn parse(s: &str) -> Lang {
        let s = s.trim().to_ascii_lowercase();
        if s == "auto" {
            return system();
        }
        LANGS.iter().find(|(_, id, _)| s.starts_with(id)).map(|(l, _, _)| *l).unwrap_or(Lang::En)
    }
}

/// Language of the system locale (English when unknown).
pub fn system() -> Lang {
    for v in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(l) = std::env::var(v) {
            if !l.is_empty() && l != "C" && l != "POSIX" && !l.starts_with("C.") {
                return Lang::parse(&l);
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(o) = std::process::Command::new("defaults").args(["read", "-g", "AppleLanguages"]).output() {
        let s = String::from_utf8_lossy(&o.stdout);
        if let Some(first) = s.split('"').nth(1) {
            return Lang::parse(first);
        }
    }
    Lang::En
}

pub fn set(l: Lang) {
    CURRENT.store(l.index() as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    LANGS[(CURRENT.load(Ordering::Relaxed) as usize).min(LANGS.len() - 1)].0
}

/// Translate an English UI string into the current language. Unknown
/// strings are returned unchanged.
pub fn t(en: &'static str) -> &'static str {
    tr(current(), en)
}

pub fn tr(lang: Lang, en: &'static str) -> &'static str {
    if lang == Lang::En {
        return en;
    }
    match TABLE.iter().find(|row| row[0] == en) {
        Some(row) => row[lang.index()],
        None => en,
    }
}

/// `t` with `{}` replaced by the arguments in order.
pub fn tf(en: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::new();
    let mut it = args.iter();
    let mut rest = t(en);
    while let Some(p) = rest.find("{}") {
        out.push_str(&rest[..p]);
        if let Some(a) = it.next() {
            out.push_str(&a.to_string());
        }
        rest = &rest[p + 2..];
    }
    out.push_str(rest);
    out
}

/// English, Chinese (Simplified), Japanese, Vietnamese, Korean.
const TABLE: &[[&str; 5]] = &[
    // ---- menus
    ["New Tab", "新建标签页", "新規タブ", "Thẻ mới", "새 탭"],
    ["Split Left/Right", "左右分屏", "左右に分割", "Chia trái/phải", "좌우로 나누기"],
    ["Split Top/Bottom", "上下分屏", "上下に分割", "Chia trên/dưới", "위아래로 나누기"],
    ["Merge Tab with Neighbour", "与相邻标签页合并", "隣のタブと結合", "Gộp thẻ với thẻ bên cạnh", "이 탭을 옆 탭과 합치기"],
    ["Move Pane to New Tab", "将窗格移到新标签页", "ペインを新規タブへ移動", "Chuyển khung sang thẻ mới", "이 창을 새 탭으로 분리"],
    ["Bigger Text", "放大文字", "文字を大きく", "Chữ lớn hơn", "글자 크게"],
    ["Smaller Text", "缩小文字", "文字を小さく", "Chữ nhỏ hơn", "글자 작게"],
    ["Actual Text Size", "默认文字大小", "標準の文字サイズ", "Cỡ chữ mặc định", "글자 원래 크기"],
    ["Full Screen", "全屏", "フルスクリーン", "Toàn màn hình", "전체 화면"],
    ["Preferences…", "偏好设置…", "環境設定…", "Tùy chỉnh…", "환경설정…"],
    ["Edit Configuration File", "编辑配置文件", "設定ファイルを編集", "Sửa tệp cấu hình", "설정 파일 편집"],
    ["Reload Configuration File", "重新载入配置文件", "設定ファイルを再読み込み", "Tải lại tệp cấu hình", "설정 파일 다시 읽기"],
    ["Manual", "使用手册", "マニュアル", "Hướng dẫn", "매뉴얼"],
    ["Lumora Manual", "Lumora 使用手册", "Lumora マニュアル", "Hướng dẫn Lumora", "Lumora 매뉴얼"],
    ["About Lumora", "关于 Lumora", "Lumora について", "Giới thiệu Lumora", "Lumora 정보"],
    ["Quit", "退出", "終了", "Thoát", "끝내기"],
    ["Quit Lumora", "退出 Lumora", "Lumora を終了", "Thoát Lumora", "Lumora 끝내기"],
    ["Hide Lumora", "隐藏 Lumora", "Lumora を隠す", "Ẩn Lumora", "Lumora 가리기"],
    ["Hide Others", "隐藏其他", "ほかを隠す", "Ẩn ứng dụng khác", "기타 가리기"],
    ["Show All", "全部显示", "すべてを表示", "Hiện tất cả", "모두 보기"],
    ["Copy", "复制", "コピー", "Sao chép", "복사"],
    ["Paste", "粘贴", "ペースト", "Dán", "붙여넣기"],
    ["Select All", "全选", "すべてを選択", "Chọn tất cả", "모두 선택"],
    ["Find…", "查找…", "検索…", "Tìm…", "찾기…"],
    ["Close Pane", "关闭窗格", "ペインを閉じる", "Đóng khung", "이 창 닫기"],
    ["Close Tab", "关闭标签页", "タブを閉じる", "Đóng thẻ", "이 탭 닫기"],
    ["Clear Scrollback", "清除回滚", "スクロールバックを消去", "Xóa lịch sử cuộn", "스크롤백 지우기"],
    ["Merge with Left Tab", "与左侧标签页合并", "左のタブと結合", "Gộp với thẻ bên trái", "왼쪽 탭과 합치기"],
    ["Merge with Right Tab", "与右侧标签页合并", "右のタブと結合", "Gộp với thẻ bên phải", "오른쪽 탭과 합치기"],
    ["Move Left", "向左移动", "左へ移動", "Chuyển sang trái", "왼쪽으로 옮기기"],
    ["Move Right", "向右移动", "右へ移動", "Chuyển sang phải", "오른쪽으로 옮기기"],
    ["Open Link", "打开链接", "リンクを開く", "Mở liên kết", "링크 열기"],
    ["Copy Link", "复制链接", "リンクをコピー", "Sao chép liên kết", "링크 복사"],
    ["Shell", "终端", "シェル", "Shell", "셸"],
    ["Menu", "菜单", "メニュー", "Menu", "메뉴"],
    ["Edit", "编辑", "編集", "Sửa", "편집"],
    ["View", "显示", "表示", "Xem", "보기"],
    ["Window", "窗口", "ウインドウ", "Cửa sổ", "윈도우"],
    ["Help", "帮助", "ヘルプ", "Trợ giúp", "도움말"],
    ["Minimize", "最小化", "しまう", "Thu nhỏ", "최소화"],
    ["Next Tab", "下一个标签页", "次のタブ", "Thẻ tiếp theo", "다음 탭"],
    ["Previous Tab", "上一个标签页", "前のタブ", "Thẻ trước", "이전 탭"],
    ["Next Pane", "下一个窗格", "次のペイン", "Khung tiếp theo", "다음 창(분할)"],
    ["Previous Pane", "上一个窗格", "前のペイン", "Khung trước", "이전 창(분할)"],
    // ---- status messages
    ["Could not create: {}", "无法创建：{}", "作成できません: {}", "Không tạo được: {}", "만들 수 없음: {}"],
    ["Saved: {}", "已保存：{}", "保存しました: {}", "Đã lưu: {}", "저장했습니다: {}"],
    ["Could not save: {}", "无法保存：{}", "保存できません: {}", "Không lưu được: {}", "저장하지 못했습니다: {}"],
    ["Defaults restored (save to keep them)", "已恢复默认值（保存后生效）", "既定値に戻しました（保存すると保持されます）", "Đã khôi phục mặc định (lưu để giữ lại)", "기본값으로 되돌렸습니다 (저장하면 유지됩니다)"],
    ["Takes effect after saving and restarting Lumora", "保存并重新启动 Lumora 后生效", "保存して Lumora を再起動すると反映されます", "Có hiệu lực sau khi lưu và khởi động lại Lumora", "이 설정은 저장한 뒤 Lumora 를 다시 시작하면 적용됩니다"],
    ["Changes apply at once · Save keeps them", "更改立即生效 · 保存后下次启动仍保留", "変更はすぐに反映 · 保存すると次回も保持", "Thay đổi áp dụng ngay · Lưu để giữ cho lần sau", "바뀐 설정은 바로 적용됩니다 · 저장하면 다음 실행에도 유지됩니다"],
    ["↑↓ move · ←→ change · S save · Esc close", "↑↓ 移动 · ←→ 更改 · S 保存 · Esc 关闭", "↑↓ 移動 · ←→ 変更 · S 保存 · Esc 閉じる", "↑↓ di chuyển · ←→ đổi · S lưu · Esc đóng", "↑↓ 항목 이동 · ←→ 값 바꾸기 · S 저장 · Esc 닫기"],
    ["Tektronix 4014 · press any key to return", "Tektronix 4014 · 按任意键返回", "Tektronix 4014 · 何かキーを押すと戻ります", "Tektronix 4014 · nhấn phím bất kỳ để quay lại", "Tektronix 4014 · 아무 키나 누르면 돌아갑니다"],
    ["ReGIS · press any key to return", "ReGIS · 按任意键返回", "ReGIS · 何かキーを押すと戻ります", "ReGIS · nhấn phím bất kỳ để quay lại", "ReGIS · 아무 키나 누르면 돌아갑니다"],
    ["Tektronix GIN · move the crosshair, press a key", "Tektronix GIN · 移动十字线后按键", "Tektronix GIN · 十字線を動かしてキーを押す", "Tektronix GIN · di chuyển chữ thập rồi nhấn phím", "Tektronix GIN · 십자선을 옮기고 키를 누르세요"],
    ["framebuffer", "帧缓冲", "フレームバッファ", "framebuffer", "프레임버퍼"],
    // ---- find bar
    ["Find", "查找", "検索", "Tìm", "찾기"],
    ["{} of {}", "第 {} 个，共 {} 个", "{} / {} 件", "{} / {}", "{} / {}"],
    ["No matches", "无匹配", "一致なし", "Không tìm thấy", "찾은 것 없음"],
    ["Enter next · Shift+Enter previous · Esc close", "Enter 下一个 · Shift+Enter 上一个 · Esc 关闭", "Enter 次 · Shift+Enter 前 · Esc 閉じる", "Enter tiếp · Shift+Enter trước · Esc đóng", "Enter 다음 · Shift+Enter 이전 · Esc 닫기"],
    // ---- dialogs
    ["Preferences", "偏好设置", "環境設定", "Tùy chỉnh", "환경설정"],
    ["Edit Config File", "编辑配置文件", "設定ファイルを編集", "Sửa tệp cấu hình", "설정 파일 편집"],
    ["Defaults", "恢复默认", "既定値に戻す", "Mặc định", "기본값으로"],
    ["Close", "关闭", "閉じる", "Đóng", "닫기"],
    ["Save", "保存", "保存", "Lưu", "저장"],
    ["View Manual", "查看手册", "マニュアルを見る", "Xem hướng dẫn", "매뉴얼 보기"],
    ["Version {}", "版本 {}", "バージョン {}", "Phiên bản {}", "버전 {}"],
    ["GPU-accelerated terminal for macOS and Linux", "适用于 macOS 和 Linux 的 GPU 加速终端", "macOS・Linux 用 GPU アクセラレーション端末", "Terminal tăng tốc GPU cho macOS và Linux", "macOS · Linux 용 GPU 가속 터미널"],
    ["{}/{} · ↑↓ PgUp PgDn wheel · Esc close", "{}/{} · ↑↓ PgUp PgDn 滚轮 · Esc 关闭", "{}/{} · ↑↓ PgUp PgDn ホイール · Esc 閉じる", "{}/{} · ↑↓ PgUp PgDn cuộn · Esc đóng", "{}/{} · ↑↓ PgUp PgDn 휠 · Esc 닫기"],
    ["Renderer", "渲染", "描画", "Kết xuất", "그리기 방식"],
    ["Font", "字体", "フォント", "Phông chữ", "글꼴"],
    ["System", "系统", "システム", "Hệ thống", "시스템"],
    ["Config file", "配置文件", "設定ファイル", "Tệp cấu hình", "설정 파일"],
    ["License", "许可证", "ライセンス", "Giấy phép", "라이선스"],
    ["Libraries", "使用的库", "ライブラリ", "Thư viện", "라이브러리"],
    // ---- preferences
    ["Language", "语言", "言語", "Ngôn ngữ", "언어"],
    ["Color theme", "配色主题", "カラーテーマ", "Chủ đề màu", "색 테마"],
    ["Font size", "字号", "文字サイズ", "Cỡ chữ", "글자 크기"],
    ["Line height", "行高", "行の高さ", "Chiều cao dòng", "줄 간격"],
    ["Padding", "内边距", "余白", "Lề trong", "안쪽 여백"],
    ["Cursor shape", "光标形状", "カーソルの形", "Kiểu con trỏ", "커서 모양"],
    ["Scrollback lines", "回滚行数", "スクロールバック行数", "Số dòng cuộn lại", "스크롤백 줄 수"],
    ["Bold text in bright colors", "粗体使用亮色", "太字を明るい色で表示", "Chữ đậm dùng màu sáng", "굵은 글자를 밝은 색으로"],
    ["Copy on select", "选中即复制", "選択するとコピー", "Chọn là sao chép", "선택하면 바로 복사"],
    ["Ligatures", "连字", "合字", "Chữ ghép", "합자(리거처)"],
    ["Option key as Alt", "Option 键用作 Alt", "Option キーを Alt として使用", "Phím Option làm Alt", "Option 키를 Alt 로"],
    ["Window decorations", "窗口边框", "ウインドウの枠", "Viền cửa sổ", "창 테두리"],
    // ---- keyboard shortcuts
    ["Keyboard shortcuts", "键盘快捷键", "キーボードショートカット", "Phím tắt", "단축키"],
    ["Keyboard Shortcuts", "键盘快捷键", "キーボードショートカット", "Phím tắt", "단축키"],
    ["{} key", "{} 键", "{} キー", "Phím {}", "{} 키"],
    ["Sent to the program", "交给程序", "プログラムへ送る", "Gửi cho chương trình", "프로그램으로 보냄"],
    ["Types “{}”", "输入“{}”", "「{}」を入力", "Gõ “{}”", "“{}” 입력"],
    ["{} now goes to the program", "{} 现在交给程序", "{} はプログラムへ送られます", "{} giờ được gửi cho chương trình", "{}: 이제 프로그램으로 보냄"],
    ["{} is back to its default", "{} 已恢复默认", "{} を既定に戻しました", "{} đã về mặc định", "{}: 기본값으로 되돌림"],
    ["{} now types “{}”", "{} 现在输入“{}”", "{} は「{}」を入力します", "{} giờ gõ “{}”", "{} → “{}” 입력"],
    ["Type the text (\\n = Enter) · Enter saves · Esc cancels", "输入文字（\\n = 回车）· Enter 确定 · Esc 取消", "文字を入力（\\n = Enter）· Enter で確定 · Esc で取り消し", "Nhập chữ (\\n = Enter) · Enter lưu · Esc hủy", "보낼 글자를 입력 (\\n = Enter) · Enter 확정 · Esc 취소"],
    ["←→ choose · Enter type text · Del to program · R default · Esc back", "←→ 选择 · Enter 输入文字 · Del 交给程序 · R 恢复默认 · Esc 返回", "←→ 選択 · Enter 文字を入力 · Del プログラムへ · R 既定に戻す · Esc 戻る", "←→ chọn · Enter nhập chữ · Del gửi cho chương trình · R mặc định · Esc quay lại", "←→ 고르기 · Enter 글자 입력 · Del 프로그램으로 · R 기본값 · Esc 뒤로"],
    ["Change…", "修改…", "変更…", "Thay đổi…", "바꾸기…"],
    ["Reset All", "全部恢复默认", "すべて既定に戻す", "Khôi phục tất cả", "모두 기본값으로"],
    ["Back", "返回", "戻る", "Quay lại", "뒤로"],
    ["None", "无", "なし", "Không có", "없음"],
    ["Go to Tab {}", "切换到标签页 {}", "タブ {} へ移動", "Chuyển đến thẻ {}", "{}번 탭으로"],
    ["Focus Pane on the Left", "切换到左侧窗格", "左のペインへ", "Chuyển sang khung bên trái", "왼쪽 창으로"],
    ["Focus Pane on the Right", "切换到右侧窗格", "右のペインへ", "Chuyển sang khung bên phải", "오른쪽 창으로"],
    ["Focus Pane Above", "切换到上方窗格", "上のペインへ", "Chuyển sang khung phía trên", "위쪽 창으로"],
    ["Focus Pane Below", "切换到下方窗格", "下のペインへ", "Chuyển sang khung phía dưới", "아래쪽 창으로"],
    ["Scroll a Page Up", "向上翻一页", "1 ページ上へスクロール", "Cuộn lên một trang", "한 쪽 위로 스크롤"],
    ["Scroll a Page Down", "向下翻一页", "1 ページ下へスクロール", "Cuộn xuống một trang", "한 쪽 아래로 스크롤"],
    ["Press the new shortcut…", "请按新的快捷键…", "新しいショートカットを押してください…", "Hãy nhấn phím tắt mới…", "새 단축키를 누르세요…"],
    ["Press the keys to use · Esc cancels", "按下要使用的按键 · Esc 取消", "使うキーを押してください · Esc で取り消し", "Nhấn tổ hợp phím muốn dùng · Esc để hủy", "쓸 키를 누르세요 · Esc 취소"],
    ["↑↓ move · Enter change · Del remove · R default · Esc back", "↑↓ 移动 · Enter 修改 · Del 删除 · R 恢复默认 · Esc 返回", "↑↓ 移動 · Enter 変更 · Del 削除 · R 既定に戻す · Esc 戻る", "↑↓ di chuyển · Enter đổi · Del xóa · R mặc định · Esc quay lại", "↑↓ 이동 · Enter 바꾸기 · Del 지우기 · R 기본값 · Esc 뒤로"],
    ["All shortcuts are back to their defaults", "所有快捷键已恢复默认", "すべてのショートカットを既定に戻しました", "Đã khôi phục mọi phím tắt về mặc định", "모든 단축키를 기본값으로 되돌렸습니다"],
    ["{} needs Ctrl, Alt or {} (function keys work alone)", "{} 需要配合 Ctrl、Alt 或 {}（功能键可单独使用）", "{} には Ctrl・Alt・{} のいずれかが必要です（ファンクションキーは単独で可）", "{} cần kèm Ctrl, Alt hoặc {} (phím chức năng dùng riêng được)", "{}: Ctrl, Alt, {} 중 하나와 함께 눌러야 합니다 (기능 키는 혼자 써도 됨)"],
    ["{} now runs “{}” instead of “{}”", "{} 现在执行“{}”，不再执行“{}”", "{} は「{}」になりました（以前は「{}」）", "{} giờ chạy “{}” thay cho “{}”", "{} → “{}” (전에는 “{}”)"],
    ["{} now runs “{}”", "{} 现在执行“{}”", "{} は「{}」になりました", "{} giờ chạy “{}”", "{} → “{}”"],
    ["“{}” has no shortcut now", "“{}”现在没有快捷键", "「{}」のショートカットを外しました", "“{}” giờ không có phím tắt", "“{}” 의 단축키를 지웠습니다"],
    ["“{}” is back to its default shortcut", "“{}”已恢复默认快捷键", "「{}」を既定のショートカットに戻しました", "“{}” đã về phím tắt mặc định", "“{}” 를 기본 단축키로 되돌렸습니다"],
    ["after restart", "重启后生效", "再起動後", "khởi động lại", "다시 시작 후"],
    ["On", "开", "オン", "Bật", "켜짐"],
    ["Off", "关", "オフ", "Tắt", "꺼짐"],
    ["Auto", "自动", "自動", "Tự động", "자동"],
    ["{} (auto)", "{}（自动）", "{}（自動）", "{} (tự động)", "{} (자동)"],
    ["Block", "方块", "ブロック", "Khối", "블록"],
    ["Bar", "竖线", "縦棒", "Thanh dọc", "막대"],
    ["Underline", "下划线", "下線", "Gạch dưới", "밑줄"],
    ["Left Option", "左 Option", "左 Option", "Option trái", "왼쪽 Option"],
    ["Right Option", "右 Option", "右 Option", "Option phải", "오른쪽 Option"],
    ["Both", "两侧", "両方", "Cả hai", "양쪽"],
    ["Not used", "不使用", "使わない", "Không dùng", "쓰지 않음"],
    ["Auto (GPU → CPU)", "自动 (GPU → CPU)", "自動 (GPU → CPU)", "Tự động (GPU → CPU)", "자동 (GPU → CPU)"],
    ["System title bar", "系统标题栏", "システムのタイトルバー", "Thanh tiêu đề hệ thống", "시스템 제목 표시줄"],
    ["Lumora tab bar", "Lumora 标签栏", "Lumora タブバー", "Thanh thẻ Lumora", "Lumora 탭 막대"],
    ["Custom [colors]", "自定义 [colors]", "カスタム [colors]", "Tùy chỉnh [colors]", "사용자 지정 [colors]"],
    ["{} lines", "{} 行", "{} 行", "{} dòng", "{} 줄"],
    // ---- themes
    ["Lumora Dark", "Lumora 深色", "Lumora ダーク", "Lumora Tối", "Lumora 어둠"],
    ["Lumora Light", "Lumora 浅色", "Lumora ライト", "Lumora Sáng", "Lumora 밝음"],
    ["Midnight (deep blue)", "午夜（深蓝）", "ミッドナイト（濃紺）", "Nửa đêm (xanh đậm)", "한밤 (짙은 파랑)"],
    ["Ember (warm brown)", "余烬（暖棕）", "残り火（暖かい茶）", "Than hồng (nâu ấm)", "잉걸 (따뜻한 갈색)"],
    ["Forest (deep green)", "森林（深绿）", "森（深い緑）", "Rừng (xanh lá đậm)", "숲 (짙은 초록)"],
    ["Paper (soft cream)", "纸张（米白）", "紙（やわらかいクリーム）", "Giấy (kem nhạt)", "종이 (연한 미색)"],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_rows_unique_and_complete() {
        for (i, a) in TABLE.iter().enumerate() {
            assert!(a.iter().all(|s| !s.is_empty()), "{:?}", a);
            // placeholders survive translation
            let n = a[0].matches("{}").count();
            assert!(a.iter().all(|s| s.matches("{}").count() == n), "{:?}", a);
            for b in &TABLE[i + 1..] {
                assert_ne!(a[0], b[0]);
            }
        }
    }

    #[test]
    fn parse_and_format() {
        assert_eq!(Lang::parse("ko_KR.UTF-8"), Lang::Ko);
        assert_eq!(Lang::parse("zh-Hans"), Lang::Zh);
        assert_eq!(Lang::parse("fr"), Lang::En);
        assert_eq!(tr(Lang::Ja, "Copy"), "コピー");
        assert_eq!(tr(Lang::Vi, "nonexistent"), "nonexistent");
        assert_eq!(tr(Lang::Ko, "{} lines"), "{} 줄");
    }
}
