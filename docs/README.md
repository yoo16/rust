# Rust 教材

`Rust`、`WebAssembly`、音声認識、音声合成を、サンプルで学ぶ教材です。形式は `logicoya_next/docs/style_guide.md`（`topics/STYLE.md`）と `svg_style.md`（`topics/SVG.md`）に準拠しています。

コース「超入門 Rust × Webassembly」（`logicoya_next` の `courses.id = 80`）の教材に対応しています。

| 章 | ファイル | 内容 | コース 80 |
| ---- | ---- | ---- | ---- |
| 1 | topics/01_intro.md | はじめに（Rust とは、環境構築、エディタの準備） | no.1 はじめに |
| 2 | topics/02_rust_start.md | Rust をはじめる（cargo、Hello World、基本文法） | no.2 Rustをはじめる |
| 3 | topics/03_webassembly.md | WebAssembly（wasm-bindgen、ビルド、ブラウザで表示） | no.3 WebAssembly |
| 4 | topics/04_color_tools.md | 色のツール（コントラスト比、配色、グラデーション） | 応用 |
| 5 | topics/05_stt_server.md | 音声認識サーバー（whisper-rs と axum） | 応用（別コース想定） |
| 6 | topics/06_tts.md | 音声合成（AivisSpeech と VOICEVOX の API を Rust から呼ぶ） | 応用（別コース想定） |

> コース 80 の no.20「Electron」は、今回は対象外です。

## サンプルプロジェクト

| プロジェクト | 内容 | 使う章 |
| ---- | ---- | ---- |
| hello | 最小の WebAssembly プロジェクト | 2、3 |
| wasm | 基本文法と、色のツール（hello、add、コントラスト比、配色、グラデーション） | 2、4 |
| voice-demo | 音声認識（whisper-rs）と音声合成（VOICEVOX 互換エンジン）を1つにまとめた CLI と Web サーバー。画面は入口、音声認識、音声合成、対話の4ページ | 5、6 |
| image-converter | 画像のリサイズと形式変換の CLI（別のテーマ） | なし |

図は `svg/` に保存しています。本文の `/storage/teaching_material/` 参照は、公開先に `svg/` の中身を配置してください。
