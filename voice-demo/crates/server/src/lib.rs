//! 音声認識（stt-core）と音声合成（tts-core）を、1つのサーバーと CLI にまとめる
//!
//! | モジュール | 役割 |
//! | ---- | ---- |
//! | config | 設定ファイル全体（[server] [stt] [tts]）の読み込みと検証 |
//! | history | 履歴の保存（JSON Lines） |
//! | web | axum サーバー（routes、handlers、model、state） |

pub mod config;
pub mod history;
pub mod web;
