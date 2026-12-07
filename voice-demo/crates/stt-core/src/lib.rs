//! 音声認識（whisper-rs）のライブラリ。HTTP や画面は知らない
//!
//! | モジュール | 役割 |
//! | ---- | ---- |
//! | config | 設定（モデルの選択、文字起こしの既定値） |
//! | audio | 音声の読み込みと変換 |
//! | stt | 文字起こしの本体 |
//! | output | 結果の表示用の整形 |

pub mod audio;
pub mod config;
pub mod output;
pub mod stt;
