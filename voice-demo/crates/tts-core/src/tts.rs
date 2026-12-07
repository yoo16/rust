//! 音声合成の手順。HTTP の細部は client に任せる

use std::fs::{File, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use async_trait::async_trait;

use crate::client::{Client, Speaker, apply_voice};
use crate::config::{TtsConfig, VoiceConfig};

/// 音声合成の差し替え口。サーバーはこの trait だけを知る（テストでは偽物に差し替える）
#[async_trait]
pub trait Synthesizer: Send + Sync {
    /// 話者（キャラクター）とスタイルの一覧
    async fn speakers(&self) -> Result<Vec<Speaker>>;
    /// テキストを、指定した声のID で WAV にする
    async fn synthesize(&self, text: &str, speaker: i64) -> Result<Vec<u8>>;
}

/// VOICEVOX 互換エンジンによる Synthesizer（話し方は設定の声を使う）
pub struct EngineSynthesizer {
    client: Client,
    voice: VoiceConfig,
}

impl EngineSynthesizer {
    pub fn new(config: &TtsConfig) -> Result<Self> {
        Ok(Self { client: Client::new(config)?, voice: config.voice.clone() })
    }
}

#[async_trait]
impl Synthesizer for EngineSynthesizer {
    async fn speakers(&self) -> Result<Vec<Speaker>> {
        self.client.speakers().await
    }

    async fn synthesize(&self, text: &str, speaker: i64) -> Result<Vec<u8>> {
        synthesize_as(&self.client, &self.voice, text, speaker).await
    }
}

/// テキストを WAV の音声データにする（声のID は設定の speaker）
pub async fn synthesize(client: &Client, config: &TtsConfig, text: &str) -> Result<Vec<u8>> {
    let Some(speaker) = config.voice.speaker else {
        bail!("声のIDが未指定です。`speakers` で一覧を表示し、config.toml の [tts.voice] speaker か --speaker で指定してください");
    };
    synthesize_as(client, &config.voice, text, speaker).await
}

/// 声のID を指定して、テキストを WAV にする
pub async fn synthesize_as(client: &Client, voice: &VoiceConfig, text: &str, speaker: i64) -> Result<Vec<u8>> {
    if text.trim().is_empty() {
        bail!("テキストが空です");
    }
    let mut query = client.audio_query(text, speaker).await?;
    apply_voice(&mut query, voice);
    client.synthesis(&query, speaker).await
}

/// 既存のファイルを上書きしないよう、重複したら `-1`, `-2` … を付けて新規作成する
pub fn create_unique(path: &Path) -> Result<(File, PathBuf)> {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
    let ext = path.extension().and_then(|s| s.to_str());
    for n in 0.. {
        let candidate = if n == 0 {
            path.to_path_buf()
        } else {
            let name = match ext {
                Some(e) => format!("{stem}-{n}.{e}"),
                None => format!("{stem}-{n}"),
            };
            path.with_file_name(name)
        };
        match OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(f) => return Ok((f, candidate)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("書き込めません: {}", candidate.display())),
        }
    }
    unreachable!()
}

/// WAV の長さ（秒）。ヘッダーから計算し、読めなければ None
pub fn wav_secs(data: &[u8]) -> Option<f64> {
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return None;
    }
    let byte_rate = u32::from_le_bytes(data[28..32].try_into().ok()?) as f64;
    if byte_rate == 0.0 {
        return None;
    }
    Some((data.len() - 44) as f64 / byte_rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_empty_text_and_missing_speaker() {
        let mut c = TtsConfig::default();
        let client = Client::new(&c).unwrap();
        c.voice.speaker = Some(1);
        assert!(synthesize(&client, &c, "  ").await.unwrap_err().to_string().contains("空"));
        c.voice.speaker = None;
        // speaker 未指定は、通信する前にエラーになる
        assert!(synthesize(&client, &c, "こんにちは").await.unwrap_err().to_string().contains("声のID"));
    }

    #[test]
    fn test_wav_secs() {
        let mut wav = vec![0u8; 44 + 48000];
        wav[0..4].copy_from_slice(b"RIFF");
        wav[8..12].copy_from_slice(b"WAVE");
        wav[28..32].copy_from_slice(&48000u32.to_le_bytes()); // 24kHz・16bit・モノラル
        assert_eq!(wav_secs(&wav), Some(1.0));
        assert_eq!(wav_secs(b"not wav"), None);
    }
}
