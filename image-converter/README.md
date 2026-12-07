# image-converter

Rust 製の画像リサイズ・形式変換 CLI。[`image`](https://docs.rs/image/) でリサイズ（Lanczos3）と変換を行い、[Rayon](https://docs.rs/rayon/) で複数ファイルを並列処理します。

## ビルド

```bash
cargo build --release
```

## 使い方

```bash
# ディレクトリ内の画像をまとめて 1280x720 の JPEG に変換
cargo run --release -- samples -o out --width 1280 --height 720

# 縦横比を無視して引き伸ばす
cargo run --release -- samples -o out --width 1280 --height 720 --exact

# 1 ファイルを WebP に変換（幅 640px、縦横比は維持）
cargo run --release -- samples/noise.jpg -o out.webp -f webp --width 640

# 並列数を 4 に固定
cargo run --release -- samples -o out -j 4 --width 1280 --height 720
```

### オプション

| オプション | 既定値 | 内容 |
| ---- | ---- | ---- |
| `<INPUT>` | （必須） | 入力ファイル、またはディレクトリ |
| `-o, --output` | `output` | 出力先。単一ファイル入力で拡張子付きならファイル名として扱う |
| `--width` | なし | 出力幅 (px) |
| `--height` | なし | 出力高さ (px) |
| `--exact` | off | 縦横比を無視して `width x height` に引き伸ばす（両方の指定が必要） |
| `-f, --format` | `jpeg` | 出力形式（`jpeg` / `png` / `webp`） |
| `-q, --quality` | `85` | JPEG 品質（1〜100） |
| `-j, --jobs` | `0` | 並列数（0 で CPU コア数） |

### 動作の仕様

- `--width` / `--height` の片方だけを指定すると、縦横比を保って縮小します。両方を指定し `--exact` を付けない場合は、その枠に収まるよう縮小します（拡大もします）。
- 出力ファイル名は、元の名前の拡張子だけを出力形式に合わせて変えたものです（`a.png` → `a.jpg`）。同名のファイルは確認なしで上書きします。
- 同じ名前で拡張子だけ違う入力（`a.png` と `a.jpg`）は、出力先で衝突して一方が上書きされます。
- JPEG はアルファチャンネルを持たないため、RGB に変換して保存します。
- WebP は可逆圧縮のみです（`image` クレートの標準機能）。
- 一部のファイルが失敗しても残りは処理を続け、最後に成功数・失敗数・所要時間を表示します。失敗があれば終了コード 1 を返します。

## サンプル画像

`examples/gen_samples.rs` が、テスト用の画像を `samples/` に 6 枚生成します（外部クレート不要、固定シードで毎回同じ画像）。

```bash
cargo run --release --example gen_samples
```

| ファイル | サイズ | 内容 |
| ---- | ---- | ---- |
| `gradient.jpg` | 3840×2160 | グラデーション |
| `mandelbrot.png` | 3840×2160 | マンデルブロ集合（細かい模様） |
| `shapes.jpg` | 3840×2160 | ランダムな円と四角 |
| `noise.jpg` | 3840×2160 | ぼかしたノイズ |
| `transparent.png` | 1920×1080 | 半透明の円（アルファ処理の確認用） |
| `portrait.jpg` | 1080×1920 | 縦長画像（縦横比の確認用） |

## ソース構成

| ファイル | 役割 |
| ---- | ---- |
| `src/main.rs` | 引数の検証、処理の流れ、結果の集計 |
| `src/cli.rs` | 引数定義（clap） |
| `src/convert.rs` | 入力列挙、リサイズ、保存、Rayon による並列実行 |
| `examples/gen_samples.rs` | サンプル画像の生成 |

## 性能を比較するときの注意

- 必ず `--release` でビルドして計測してください。
- 並列数は `-j 1 / 2 / 4 / 8` で切り替えられます。
- 同じ品質値でも、JPEG エンコーダーが違えば出力サイズや画質は一致しません。Pillow など他実装と比べる際は、この点を踏まえてください。
- この CLI は処理時間のみ表示します。CPU 使用率やピークメモリは、外部ツール（macOS なら `/usr/bin/time -l` など）で計測してください。
