//! VOICEVOX 互換エンジン（AivisSpeech、VOICEVOX）で音声合成するライブラリ。HTTP サーバーや画面は知らない
//!
//! | モジュール | 役割 |
//! | ---- | ---- |
//! | config | 設定（エンジンの接続先、声） |
//! | client | エンジンの API を呼ぶ（HTTP だけ） |
//! | tts | 合成の手順、WAV の長さ、重複しないファイルの作成 |

pub mod client;
pub mod config;
pub mod tts;
