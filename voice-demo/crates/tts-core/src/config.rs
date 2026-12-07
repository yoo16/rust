//! 音声合成の設定。config.toml の [tts] に対応する

use std::path::PathBuf;

use anyhow::{Result, bail};
use serde::Deserialize;

/// [tts] セクション全体。書かなかった項目は既定値、未知の項目はエラー（書き間違いの検出）
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct TtsConfig {
    pub engine: EngineConfig,
    pub voice: VoiceConfig,
    /// 画面から合成した音声の保存先
    pub out_dir: OutDir,
}

/// 保存先のフォルダ（既定は output）
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct OutDir(pub PathBuf);

impl Default for OutDir {
    fn default() -> Self {
        OutDir(PathBuf::from("output"))
    }
}

/// 接続先のエンジン
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct EngineConfig {
    pub base_url: String,
    pub timeout_secs: u64,
}

/// 声の設定
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct VoiceConfig {
    /// 声のID。未指定なら speakers で調べてもらう
    pub speaker: Option<i64>,
    pub speed: f64,
    pub pitch: f64,
    pub intonation: f64,
    pub volume: f64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self { base_url: "http://127.0.0.1:10101".to_string(), timeout_secs: 60 }
    }
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self { speaker: None, speed: 1.0, pitch: 0.0, intonation: 1.0, volume: 1.0 }
    }
}

impl TtsConfig {
    pub fn validate(&self) -> Result<()> {
        let url = &self.engine.base_url;
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            bail!("[tts.engine] base_url は http:// で始めてください: {url:?}");
        }
        if self.engine.timeout_secs < 1 {
            bail!("[tts.engine] timeout_secs は 1 以上にしてください");
        }
        if self.voice.speed <= 0.0 || self.voice.volume < 0.0 {
            bail!("[tts.voice] speed は 0 より大きく、volume は 0 以上にしてください");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults() {
        let c = TtsConfig::default();
        assert_eq!(c.engine.base_url, "http://127.0.0.1:10101");
        assert_eq!(c.voice.speaker, None);
        assert_eq!(c.out_dir.0, PathBuf::from("output"));
        assert!(c.validate().is_ok());
    }

    #[test]
    fn test_validation() {
        let mut c = TtsConfig::default();
        c.engine.base_url = "localhost".into();
        assert!(c.validate().is_err());
        let mut c = TtsConfig::default();
        c.voice.speed = 0.0;
        assert!(c.validate().is_err());
    }
}
