<p align="center"><img src="packaging/icon.png" width="128" alt="Lumora"></p>

[English](README.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [Tiếng Việt](README.vi.md) · [한국어](README.ko.md)

# Lumora

Lumora は Rust で書かれた、macOS と Linux（x86_64・arm64・riscv64）で動く GPU アクセラレーション対応のターミナルです。タブと画面分割、マウスによるタブの結合・分離、環境設定ウインドウ、ターミナル内の画像表示、Tektronix 4010/4014 と ReGIS のベクターグラフィックス、Linux フレームバッファモードに対応しています。

メニュー、環境設定、マニュアルは英語・中国語・日本語・ベトナム語・韓国語で表示できます（既定は英語）。詳しい使い方はマニュアル（[English](docs/MANUAL.md) · [中文](docs/MANUAL.zh.md) · [日本語](docs/MANUAL.ja.md) · [Tiếng Việt](docs/MANUAL.vi.md) · [한국어](docs/MANUAL.ko.md)）にあり、アプリの中でも F1（またはメニューの「マニュアル」）で開けます。

<p align="center"><img src="docs/screenshots/main.png" width="900" alt="分割した画面でのトゥルーカラー、ターミナル内の画像（Kitty プロトコル）、ReGIS ベクターグラフィックス"></p>

## 機能

| 機能 | 内容 |
| --- | --- |
| 描画 | GPU（wgpu：macOS は Metal、Linux は Vulkan/OpenGL）。GPU がないかソフトウェア GPU しかないときは **CPU 描画に切り替え** |
| ターミナル | xterm 互換の VT パーサ、256 色とトゥルーカラー、太字・斜体・下線・取り消し線・反転、代替画面、スクロール領域、マウス報告（SGR 1006）、ブラケットペースト、OSC 52 クリップボード |
| CJK | 全角文字、IME の変換中文字の表示、代替フォントの自動選択（D2Coding、Apple SD Gothic Neo、Noto CJK …） |
| 文字 | カラー絵文字、結合文字（ベトナム語の声調記号、ハングル字母）、合字を持つフォントでの合字 |
| 検索・リンク・通知 | スクロールバックの検索（⌘F / Ctrl+Shift+F）、⌘/Ctrl クリックで URL と OSC 8 リンクを開く、デスクトップ通知（OSC 9、OSC 777） |
| 言語 | メニュー、環境設定、マニュアルは English・中文・日本語・Tiếng Việt・한국어、環境設定で切り替え |
| タブと分割 | タブ、左右・上下の分割、境界線のドラッグで大きさを変更、矢印キーでフォーカス移動、新しいタブと分割は今のフォルダで開始 |
| マウスで結合・分離 | タブをドラッグして並べ替え、タブを別のタブのペインに落とすと**結合**、ペインを（Ctrl+Shift+ドラッグで）別のペインの横や別のタブへ移動、タブバーに落とすと新しいタブに**分離** |
| メニューと環境設定 | ≡ メニュー、右クリックメニュー、macOS のメニューバー。環境設定（6 種類のテーマ、フォント、サイズ、カーソル、スクロールバック、キーボードショートカット …）はすぐに反映され、設定ファイルに保存 |
| 情報とマニュアル | アプリ内の「Lumora について」ウインドウとマニュアルビューア（5 言語、`L` で切り替え） |
| 画像 | Kitty グラフィックスプロトコル（`o=z` 圧縮とアニメーションを含む）、iTerm2 インライン画像（OSC 1337）、Sixel |
| ベクターグラフィックス | Tektronix 4010/4014（`CSI ?38h` で開始、`ESC ETX` で終了）、ReGIS（`DCS p … ST`、P·V·C·T·S(E)·W(I) コマンド、塗りつぶし、曲線、円弧、マクロ）、Tektronix GIN の十字カーソル入力 |
| Linux フレームバッファ | X11 や Wayland なしで `/dev/fb0` に直接描画（`lumora --fb`）。マウス（ホイールを含む）、メニュー、環境設定はウインドウ版と同じ |
| macOS と Linux で同じ画面 | Lumora がタブバーとメニューを自分で描くので、どちらも同じ見た目です。Linux では `window_decorations = "lumora"` で枠のないウインドウになります |

## スクリーンショット

| 環境設定 | キーボードショートカット（環境設定 → 変更…） |
| --- | --- |
| <img src="docs/screenshots/preferences.png" alt="環境設定"> | <img src="docs/screenshots/shortcuts.png" alt="キーボードショートカット（環境設定 → 変更…）"> |

## インストール

[Releases](../../releases) ページからファイルをダウンロードします：

| システム | ファイル | インストール方法 |
| --- | --- | --- |
| macOS（Apple シリコン） | `Lumora-<バージョン>-macOS-arm64.zip` | 展開して `Lumora.app` を「アプリケーション」へ移動 |
| Ubuntu 24.04 | `lumora_<バージョン>_ubuntu24.04_<アーキテクチャ>.deb` | `sudo apt install ./lumora_<バージョン>_ubuntu24.04_<アーキテクチャ>.deb` |
| その他の Linux（glibc 2.28 以降） | `lumora-<バージョン>-linux-<アーキテクチャ>.tar.gz` | 展開して `./install.sh` を実行（`~/.local` にインストール。全ユーザー向けは `sudo ./install.sh /usr/local`） |

Linux 用は x86_64（amd64）、aarch64（arm64）、riscv64 があります。チェックサムは `SHA256SUMS.txt` にあります。

## ビルド

Rust 1.80 以降が必要です。

```bash
cargo build --release
```

macOS アプリケーションバンドル（`dist/Lumora.app`）：

```bash
scripts/build-macos.sh
```

macOS 上で Linux 用バイナリをクロスビルド（zig が必要、glibc 2.28 以降が対象、`dist/lumora-linux-x86_64`、`-aarch64`、`-riscv64` を出力）：

```bash
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu riscv64gc-unknown-linux-gnu
scripts/build-linux.sh                 # 3 つすべて
scripts/build-linux.sh riscv64         # 1 つだけ
```

Linux 上では `cargo build --release` だけで十分です。実行時、Vulkan か OpenGL のドライバがあれば GPU を使い、なければ CPU で描画します。

## 実行

```
lumora                     ログインシェルを起動
lumora -e htop             別のプログラムを実行
lumora --renderer cpu      CPU 描画を強制（gpu / auto、または環境変数 LUMORA_RENDERER も可）
lumora --fb [/dev/fb0]     Linux フレームバッファモード（仮想コンソールで実行。video と input グループが必要）
lumora --print-config      コメント付きの既定設定を出力
```

## よく使うショートカット

| 操作 | macOS | Linux |
| --- | --- | --- |
| 新しいタブ | ⌘T | Ctrl+Shift+T |
| ペインを閉じる / タブを閉じる | ⌘W / ⌘⇧W | Ctrl+Shift+W / Ctrl+Shift+Q |
| 左右に分割 / 上下に分割 | ⌘D / ⌘⇧D | Ctrl+Shift+D / Ctrl+Shift+E |
| ペインを新しいタブへ / タブを結合 | ⌘⇧T / ⌘⇧M | Ctrl+Shift+N / Ctrl+Shift+M |
| コピー / ペースト | ⌘C / ⌘V | Ctrl+Shift+C / Ctrl+Shift+V |
| 環境設定 / マニュアル | ⌘, / F1 | Ctrl+Shift+, / F1 |

すべてのショートカット、マウス操作、フレームバッファモードのプレフィックスキー（Ctrl+B のあとに `c` `%` `"` `!` `&` `,` `?` …）は[マニュアル](docs/MANUAL.ja.md)にあります。

## 設定

環境設定（⌘,）で変更して**保存**を押すか（キーボードショートカットと F1〜F12 も環境設定 → キーボードショートカットで変更でき、メニューには使用中のキーが表示されます）、`~/.config/lumora/lumora.toml` を直接編集します。`lumora --print-config > ~/.config/lumora/lumora.toml` でコメント付きの既定ファイルを作れます。

```toml
theme = "midnight"
font_family = ["JetBrains Mono", "D2Coding"]
font_size = 15

[[keys]]
key = "super+shift+enter"
action = "split_vertical"
```

## 画像とベクターグラフィックスを試す

```bash
# iTerm2（imgcat 風）、Kitty（kitty +kitten icat 風）、Sixel（img2sixel 風）のどれでも表示できます
printf '\e]1337;File=inline=1:%s\a\n' "$(base64 < picture.png)"

# Tektronix：gnuplot で  set term tek40xx ; plot sin(x)
# ReGIS
printf '\eP0pS(E)P[400,240]C[+120,+0]T"hello"\e\\'
```

ほかのテスト用スクリプトは `examples/` にあります。

## 既知の制限

- ZWJ でつながった絵文字（家族の絵文字など）は、構成要素ごとに分かれて表示されます。
- 合字は `->` や `!=` のような記号の並びにだけ適用され、文字には適用されません。
- Linux のウインドウ版とフレームバッファモードは、クロスビルドと単体テストでのみ確認しており、実際の Linux ハードウェアではまだ動かしていません。

## ライセンス

MIT（[LICENSE](LICENSE)）。サードパーティのライブラリは [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) にあります。
