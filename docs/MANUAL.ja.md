[English](MANUAL.md) · [中文](MANUAL.zh.md) · [日本語](MANUAL.ja.md) · [Tiếng Việt](MANUAL.vi.md) · [한국어](MANUAL.ko.md)

# Lumora マニュアル

Lumora は macOS と Linux（x86_64・arm64・riscv64）で使える GPU アクセラレーション対応のターミナルです。タブと画面分割、マウスによるタブの結合・分割、ターミナル内の画像（Kitty・iTerm2・Sixel）、Tektronix 4010/4014 と ReGIS のベクターグラフィックス、そして X11 や Wayland なしで動く Linux フレームバッファモードに対応しています。メニュー、環境設定、このマニュアルは英語・中国語・日本語・ベトナム語・韓国語で表示できます。

## 1. はじめに

- macOS：`Lumora.app` を「アプリケーション」フォルダへ移動して開きます。
- Ubuntu：`sudo apt install ./lumora_<バージョン>_ubuntu24.04_<アーキテクチャ>.deb`（amd64・arm64・riscv64）。
- その他の Linux：`lumora-linux-<アーキテクチャ>` を `PATH` 上のフォルダに `lumora` という名前でコピーして実行します。
- Lumora はログインシェルを起動します。別のプログラムは `lumora -e htop` のように実行します。

| コマンド | 意味 |
| --- | --- |
| `lumora` | ログインシェルを起動 |
| `lumora -e プログラム 引数…` | シェルの代わりにプログラムを実行 |
| `lumora --config ファイル` | 別の設定ファイルを使う |
| `lumora --renderer auto/gpu/cpu` | 描画方式を選ぶ（`LUMORA_RENDERER` と同じ） |
| `lumora --fb [/dev/fb0]` | Linux フレームバッファモード |
| `lumora --print-config` | コメント付きの既定の設定を出力 |
| `lumora -V` / `-h` | バージョン / ヘルプ |

## 2. ウインドウ

- **タブバー**：タブは上部に横に並びます。macOS ではタイトルバーと一体になり、ウインドウボタンの右に置かれます。
- **タブ**には番号とタイトルが表示され、分割したタブには `⧉2` のようにペイン数が付きます。ポインタを合わせると閉じるボタン `×` が出ます。
- **＋ ボタン**：新しいタブを開きます。
- **≡ ボタン**：Lumora メニューを開きます（新しいタブ、分割、結合、文字サイズ、環境設定、マニュアル、情報、終了）。
- **分割線**：ペインの間の線です。ポインタを合わせると明るくなり、ドラッグで大きさを変えます。
- **検索**（⌘F、Linux は Ctrl+Shift+F）：ペインの右上に検索欄が出て、スクロールバック全体を大文字と小文字を区別せずに検索します。Enter か ↓ で次、Shift+Enter か ↑ で前の結果へ移り、Esc で閉じます。見つかった箇所はすべて強調されます。
- **リンク**：テキスト中の URL と、プログラムが送ったリンク（OSC 8）に下線が付きます。⌘（Linux は Ctrl）を押しながらクリックすると開きます。右クリックメニューには「リンクを開く」「リンクをコピー」があります。開くのは http、https、file、ftp、mailto のリンクだけです。
- **通知**：プログラムは OSC 9 または OSC 777 でデスクトップ通知を出せます（1 秒に 1 件まで。Linux では `notify-send` を使用）。
- **文字**：カラー絵文字、結合文字（ベトナム語の声調記号など）、ハングル字母はセルの中で合成されます。合字を持つフォントで「合字」をオンにすると、`->` や `!=` などがつながって描かれます。

## 3. マウス

| 操作 | 結果 |
| --- | --- |
| タブをクリック | そのタブへ切り替え |
| タブの `×` をクリック、または中ボタンでクリック | タブを閉じる |
| タブを左右にドラッグ | タブの順序を変更 |
| タブを下のペインへドラッグ | **結合**：そのタブのペインが、表示中のタブのドロップした側に入ります |
| タブを右クリック | タブメニュー（閉じる、左右のタブと結合、移動） |
| タブバーの空き部分をドラッグ | ウインドウを移動（ダブルクリックで最大化） |
| タブバー上でホイール | タブを切り替え |
| 分割線をドラッグ | ペインの大きさを変更 |
| ペイン内でドラッグ | 文字を選択（ダブルクリックで単語、トリプルクリックで行） |
| Shift + クリック | 選択を広げる / プログラムがマウスを使っていても選択 |
| Ctrl+Shift + ドラッグ（macOS では ⌘⌥ + ドラッグも可） | **ペインを移動**：別のペインの横に置くか、タブバーに置くと新しいタブになります。ドラッグ中に別のタブの上を通るとそのタブが表示されるので、タブ間でも移動できます |
| ペイン内を右クリック | ペインメニュー（コピー、ペースト、すべて選択、分割、新しいタブへ移動、閉じる …） |
| 中ボタンでクリック | ペースト |
| ホイール | スクロールバックを表示（全画面のプログラムには矢印キーかマウス報告を送る） |

ドラッグ中は、置く位置が明るい四角形で表示されます。ペインの端（左・右・上・下）の近くに置くと、その側の半分を占めます。

## 4. キーボードショートカット

| 操作 | macOS | Linux |
| --- | --- | --- |
| 新しいタブ | ⌘T | Ctrl+Shift+T |
| ペインを閉じる | ⌘W | Ctrl+Shift+W |
| タブを閉じる | ⌘⇧W | Ctrl+Shift+Q |
| 次 / 前のタブ | ⌘⇧] / ⌘⇧[、Ctrl+Tab | Ctrl+Tab、Ctrl+PgDn / PgUp |
| タブ 1–9 | ⌘1 … ⌘9 | Alt+1 … Alt+9 |
| 左右に分割 | ⌘D | Ctrl+Shift+D |
| 上下に分割 | ⌘⇧D | Ctrl+Shift+E |
| 次 / 前のペイン | ⌘] / ⌘[ | Ctrl+Shift+] / [ |
| 方向でペインを移動 | ⌘⌥ 矢印キー | Ctrl+Shift+矢印キー |
| ペインを新しいタブへ | ⌘⇧T | Ctrl+Shift+N |
| 隣のタブと結合 | ⌘⇧M | Ctrl+Shift+M |
| コピー / ペースト | ⌘C / ⌘V | Ctrl+Shift+C / Ctrl+Shift+V、Ctrl+Insert / Shift+Insert、または「編集」メニュー |
| すべて選択 | ⌘A | Ctrl+Shift+A |
| 検索 | ⌘F | Ctrl+Shift+F |
| 文字を大きく / 小さく / 元に戻す | ⌘= / ⌘- / ⌘0 | Ctrl+= / Ctrl+- / Ctrl+0 |
| 1 ページずつスクロール | ⇧PgUp / ⇧PgDn | 同じ |
| スクロールバックを消去 | ⌘K | Ctrl+Shift+K |
| 全画面 | ⌘⌃F | F11 |
| 環境設定 | ⌘, | Ctrl+Shift+, または Ctrl+Shift+P |
| マニュアル | F1 | F1 |
| メニューを開く | （メニューバー） | F10 |
| 終了 | ⌘Q | ウインドウを閉じる |

ショートカットはキーの位置（US 配列）で判定するので、日本語入力中でも使えます。環境設定 → キーボードショートカット、または設定ファイルの `[[keys]]` で変更できます（第 8 章）。メニューには常に使用中のキーが表示されます。

## 5. メニュー

Linux ではタブバーに **メニュー** と **編集** ボタンがあります。フレームバッファモードでは Ctrl+B の次に Y で選択範囲をコピーし、Ctrl+B の次に V で Lumora 内部のクリップボードからペーストします。

- **macOS メニューバー**：Lumora（情報、環境設定、設定ファイルの編集・再読み込み、隠す、終了）・シェル（新しいタブ、分割、新しいタブへ移動、結合、閉じる）・編集（コピー、ペースト、すべて選択、検索、スクロールバックを消去）・表示（文字サイズ、全画面）・ウインドウ・ヘルプ（マニュアル）。
- **≡ メニュー / 右クリックメニュー**は macOS、Linux、フレームバッファで同じ見た目です。マウスか ↑↓ と Enter で選び、Esc で閉じます。
- **マニュアル**：F1 で現在の言語のマニュアルが開きます。L キーで 5 つの言語を切り替えます。

## 6. 環境設定

⌘,（Linux は Ctrl+Shift+,）かメニューの「環境設定…」で開きます。変更はすぐに反映され、**保存** を押すと設定ファイルに書き込まれ、次回の起動でも保持されます。

| 項目 | 値 |
| --- | --- |
| 言語 | English · 中文 · 日本語 · Tiếng Việt · 한국어（メニューもすぐに切り替わる） |
| カラーテーマ | Lumora ダーク · Lumora ライト · ミッドナイト · 残り火 · 森 · 紙 |
| フォント | Linux ではプロポーショナルを含むインストール済みのすべてのフォント、macOS ではインストール済みの等幅フォント。Linux の一覧は Page Up/Down で速く移動できます。 |
| 文字サイズ · 行の高さ · 余白 | −/＋。Linux の既定は 12 pt・80×24 で、最初に開くウインドウは画面の 80% 以内に収めます。 |
| カーソルの形 | ブロック · 縦棒 · 下線 |
| スクロールバック行数 | 1,000〜100,000 |
| 太字を明るい色で表示 | オン / オフ |
| 選択するとコピー | オン / オフ |
| 合字 | オン / オフ |
| Option キーを Alt として使用（macOS） | 左 · 右 · 両方 · 使わない（再起動後） |
| 描画 | 自動（GPU、使えなければ CPU）· GPU · CPU（再起動後） |
| ウインドウの枠 | 自動 · システムのタイトルバー · Lumora タブバー（再起動後） |
| キーボードショートカット | 「変更…」でショートカット一覧を開く（下記） |

Orange Pi RV2 では、ボードの PowerVR ドライバのクラッシュを避けるため、自動モードは CPU で描画します。

キー：↑↓ 項目の移動、←→ 値の変更、S 保存、Esc 閉じる。下のボタン：設定ファイルを編集（新しいタブで `$EDITOR` が開く）、既定値に戻す、閉じる、保存。

### キーボードショートカット

**キーボードショートカット → 変更…** を選ぶと、すべてのコマンドとそのキーが一覧表示されます。コマンドを選んで Enter を押し（クリックでも可）、新しい組み合わせを押します。Esc で取り消します。文字、Enter、矢印などのキーには Ctrl・Alt・⌘（Linux は Super）のいずれかが必要で、ファンクションキーは単独で使えます。そのキーを別のコマンドが使っていた場合、そのコマンドからは外れ、ステータス行に表示されます。Del でショートカットを削除、R でそのコマンドを既定に戻し、**すべて既定に戻す** で全部を戻します。変更はすぐに反映され、≡ メニュー、ペインメニュー、macOS のメニューバーに表示されます。**保存** で次回以降も保持されます。macOS のメニューバーには ⌘ を含むショートカットだけが表示されますが、それ以外も動作します。

## 7. 画像とベクターグラフィックス

- **Kitty グラフィックス**：`kitty +kitten icat 画像.png` などのツールがそのまま使えます（PNG、RGB、RGBA、zlib 圧縮 `o=z`、分割転送、削除、アニメーションフレーム）。
- **iTerm2 インライン画像**：`imgcat` など、`ESC ] 1337 ; File=inline=1:…` を使うツール。
- **Sixel**：`img2sixel`、gnuplot の `set term sixelgd` など。
- **Tektronix 4010/4014**：`CSI ? 38 h` で入り、`ESC ETX` で戻ります。gnuplot の `set term tek40xx` で試せます。GIN モード（`ESC SUB`）では十字線が表示され、マウスで動かしてキーを押すと位置を送ります。`ESC ENQ` は現在位置を報告します。
- **ReGIS**：`ESC P p … ESC \` の中の P（位置）、V（直線）、C（円、円弧 `C(A…)`、曲線 `C(B)` / `C(S)` … `C(E)`）、F(…)（塗りつぶし）、T（文字）、S(E)（消去）、W(I(…))（色）コマンドと、マクロ（`@:X…@;` で定義し `@X` で呼び出す）。

ベクター画像はペインの上に重ねて表示され、描き終わったら任意のキーか `clear` で消えます。

## 8. 設定ファイル

場所：`~/.config/lumora/lumora.toml`（`XDG_CONFIG_HOME` があればその下）。`lumora --print-config > ~/.config/lumora/lumora.toml` でコメント付きの既定ファイルを作れます。メニューの「設定ファイルを再読み込み」で再起動せずに反映します。

```toml
language = "en"                 # en | zh | ja | vi | ko | auto
theme = "midnight"              # lumora-dark lumora-light midnight ember forest paper
font_family = ["JetBrains Mono", "Noto Sans Mono CJK JP"]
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
fb_leader = "ctrl+b"            # フレームバッファモードのプレフィックスキー
fb_font_size = 0                # フレームバッファの文字サイズ（px）、0 = font_size
fb_mouse = "/dev/input/mice"    # フレームバッファのマウス、"" = 使わない

[[keys]]
key = "super+shift+enter"
action = "split_vertical"
```

環境設定で変更したショートカットは `[[keys]]` として保存されます。`action = "none"` は既定のキーを無効にします。

`[colors]` テーブルを書くと、テーマの代わりにその色を使います（foreground、background、cursor、cursor_text、selection_background、selection_foreground、tab_bar、tab_active、tab_inactive_text、split、16 色の palette）。

アクション名：new_tab close_pane close_tab next_tab prev_tab tab_1 … tab_9 split_horizontal split_vertical next_pane prev_pane focus_left focus_right focus_up focus_down copy paste select_all find font_bigger font_smaller font_reset scroll_page_up scroll_page_down clear_scrollback toggle_fullscreen preferences manual about menu detach_pane merge_tab quit none。修飾キーは super、ctrl、alt、shift です。

## 9. Linux フレームバッファモード

X11 や Wayland なしで、仮想コンソール（Ctrl+Alt+F3 など）で `lumora --fb` を実行します。画面はウインドウモードと同じように描かれ（タブバー、メニュー、環境設定、情報、マニュアル）、マウスポインタは Lumora 自身が描きます。

- 権限：`/dev/fb0` には `video` グループ、`/dev/input/mice` には `input` グループが必要です。`sudo usermod -aG video,input $USER` の後、ログインし直してください。
- マウス：ホイール付きマウス（ImPS/2）はホイールでスクロールもできます。マウス操作（タブのドラッグ、結合、分割線の調整、メニュー）はすべてウインドウモードと同じです。
- クリップボード：フレームバッファのセッション内だけで使うクリップボードです。

プレフィックスキー（既定は Ctrl+B、tmux と同様）の後に：

| キー | 操作 |
| --- | --- |
| c | 新しいタブ |
| n · p | 次 · 前のタブ |
| 1 – 9 | タブを選ぶ |
| % · " | 左右 · 上下に分割 |
| o · 矢印キー | 次のペイン · 方向でペインを移動 |
| x | ペインを閉じる |
| ! | ペインを新しいタブへ |
| & | 隣のタブと結合 |
| [ · ] | 1 ページ上 · 下へスクロール |
| + · - · 0 | 文字を大きく · 小さく · 元に戻す |
| , | 環境設定 |
| ? | マニュアル |
| i | Lumora について |
| m | メニュー |
| y · v | コピー · ペースト |
| q | 終了 |
| もう一度 Ctrl+B | Ctrl+B をプログラムへ送る |

## 10. トラブルシューティング

- **画面が出ない、または崩れる**：`lumora --renderer cpu` を試してください。GPU がなければ Lumora は自動で CPU 描画に切り替えます。
- **日本語・中国語・韓国語が四角で表示される**：Noto Sans CJK などの CJK フォントをインストールしてください（Ubuntu：`fonts-noto-cjk`）。
- **絵文字が四角で表示される**：カラー絵文字フォントをインストールしてください（Ubuntu：`fonts-noto-color-emoji`）。
- **フレームバッファでマウスが動かない**：`input` グループの権限と `fb_mouse` のパスを確認してください。
- **設定ファイルのエラー**：起動時に誤りのある行が表示され、既定値で起動します。保存時には以前のファイルが `lumora.toml.bak` として残ります。
- **ログ**：`RUST_LOG=info lumora` で、使用中の描画方式と GPU が表示されます。

## 11. 情報

Lumora は MIT ライセンスです。使用しているライブラリとそのライセンスは THIRD-PARTY-NOTICES と、メニューの「Lumora について」で確認できます。
