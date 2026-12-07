//! リクエストをまたいで共有する状態

use std::path::PathBuf;
use std::sync::Arc;

use crate::history::{Entry, HistoryStore};
use stt_core::config::SttConfig;
use stt_core::stt::{Options, Transcriber};
use tokio::sync::Semaphore;
use tts_core::config::TtsConfig;
use tts_core::tts::{EngineSynthesizer, Synthesizer};

/// 音声認識の状態。Transcriber（モデル）は起動時に1回だけ作り、全リクエストで共有する
pub struct SttState {
    pub transcriber: Arc<dyn Transcriber>,
    /// 同時に動かす推論の数を制限する
    pub limiter: Arc<Semaphore>,
    /// クエリで指定されなかったときの設定
    pub defaults: Options,
}

impl SttState {
    pub fn new(transcriber: Arc<dyn Transcriber>, config: &SttConfig) -> Self {
        Self {
            transcriber,
            limiter: Arc::new(Semaphore::new(config.concurrency.max(1))),
            defaults: Options::from(&config.transcribe),
        }
    }
}

/// 音声合成の状態
pub struct TtsState {
    pub synthesizer: Arc<dyn Synthesizer>,
    /// 合成した音声の保存先
    pub out_dir: PathBuf,
}

impl TtsState {
    /// VOICEVOX 互換エンジンを使う状態を作る
    pub fn new(config: &TtsConfig) -> anyhow::Result<Self> {
        Ok(Self { synthesizer: Arc::new(EngineSynthesizer::new(config)?), out_dir: config.out_dir.0.clone() })
    }
}

pub struct AppState {
    /// None なら音声認識は無効（モデルを読み込まずに起動した）
    pub stt: Option<SttState>,
    pub tts: TtsState,
    /// None なら、履歴を保存しない
    pub history: Option<Arc<HistoryStore>>,
}

impl AppState {
    /// 履歴に1件追記する。保存に失敗しても、リクエスト自体は失敗させない（標準エラーに出すだけ）
    pub async fn record(&self, entry: Entry) {
        let Some(history) = self.history.clone() else { return };
        let result = tokio::task::spawn_blocking(move || history.append(&entry)).await;
        match result {
            Ok(Ok(())) => {}
            Ok(Err(e)) => eprintln!("履歴を保存できません: {e:#}"),
            Err(e) => eprintln!("履歴の保存が異常終了しました: {e}"),
        }
    }
}
