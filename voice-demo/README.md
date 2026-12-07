# voice-demo

音声認識（**whisper-rs**）と音声合成（**VOICEVOX 互換エンジン**）を、1つの axum サーバーと CLI にまとめたものです。ブラウザでは、入口、音声認識、音声合成、対話の4ページを使えます。

## 事前準備

| 項目 | 内容 |
| ---- | ---- |
| Rust | rustup で導入 |
| CMake と C++ コンパイラ | whisper.cpp のビルドに必要（macOS は Xcode Command Line Tools と cmake） |
| ffmpeg | WAV 以外の音声を変換する（任意。録音の認識には必要） |
| モデル | whisper.cpp 形式のファイルを `models/` に置く（`*.bin` は git 管理外） |
| 合成エンジン | AivisSpeech（10101）または VOICEVOX（50021）を起動しておく |

```bash
mkdir -p models
curl -L -o models/ggml-small.bin https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin
```

## 起動

```bash
cargo run --release -- serve              # http://127.0.0.1:3000
cargo run --release -- serve --no-stt     # 音声認識なし（モデルを読み込まない）
```

| ページ | 内容 |
| ---- | ---- |
| `/` | 入口 |
| `/stt.html` | 音声ファイルや録音を文字起こし |
| `/tts.html` | 声を選んでセリフを送り、再生・ダウンロード（`output/` にも自動保存） |
| `/talk.html` | マイクで話すと、文字起こしをして、選んだ声で読み上げ直す（認識結果は直して読み上げ直せる） |

## CLI

```bash
cargo run --release -- transcribe input.wav -m tiny
cargo run -- speakers
cargo run -- say "こんにちは" -s <ID> -o hello.wav   # 同名があれば hello-1.wav のように連番
```

## 設定（config.toml）

セクションごとに、持ち主のクレートが分かれています。優先順位は、コマンドライン、設定ファイル、既定値です。書き間違った項目名はエラーになります。

| セクション | 主な項目 | 持ち主 |
| ---- | ---- | ---- |
| [server] | addr、max_upload_mb、public | server |
| [stt] / [stt.model] / [stt.transcribe] | concurrency、モデル、言語、threads、beam | stt-core |
| [tts] / [tts.engine] / [tts.voice] | out_dir、base_url、speaker、speed など | tts-core |

## API

| メソッド | パス | 内容 |
| ---- | ---- | ---- |
| GET | `/health` | 動作確認 |
| POST | `/api/stt/transcribe` | multipart の `file` を文字起こし（クエリ `language`、`beam`）。JSON を返す |
| GET | `/api/tts/speakers` | 話者とスタイルの一覧 |
| POST | `/api/tts/say` | `{"text", "speaker"}` を合成し、WAV を返す（ヘッダー `X-Saved-As` に保存名） |

エラーは `{ "error": "..." }` の JSON です。400 は入力の誤り、502 は合成エンジンの失敗、503 は `--no-stt` で無効にした機能です。

## 構成

| 場所 | 役割（MVC の対応） |
| ---- | ---- |
| public/ | 各ページの HTML と JS、共通ナビ nav.js（View） |
| crates/server/src/web/handlers | リクエストを受けて core を呼ぶ（Controller） |
| crates/server/src/web/model.rs | リクエストとエラーの型（Model） |
| crates/server/src/web/routes.rs | パスとハンドラーの対応づけ |
| crates/server/src/web/state.rs | 共有する状態（モデル、エンジンのクライアント） |
| crates/server/src/config.rs | 設定全体の読み込みと検証 |
| crates/server/src/main.rs | CLI の入口（serve、transcribe、speakers、say） |
| crates/stt-core | 文字起こし（HTTP を知らない） |
| crates/tts-core | 合成の API クライアントと手順（HTTP サーバーを知らない） |

> 対話ページ（`talk.html`）は、サーバーに専用の API を持たず、`/api/stt/transcribe` と `/api/tts/say` をブラウザが順番に呼びます。音声認識を `--no-stt` で無効にすると使えません。

> 2つの core は互いに依存しません。`public/` は、アクセスのたびにディスクから読むので、HTML と JS は再起動なしで編集できます。

## 注意

- 認証がないため、`--addr 0.0.0.0:3000` のように公開するのは、信頼できるネットワークだけにしてください。
- マイク録音は、`localhost` と HTTPS のページでしか使えません。
- 声（モデル）ごとに、商用利用や配布の条件が違います。音声を公開する前に、規約を確認してください。
