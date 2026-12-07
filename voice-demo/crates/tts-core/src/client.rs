//! VOICEVOX 互換エンジンの API クライアント（HTTP のやりとりだけを担当）

use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{TtsConfig, VoiceConfig};

/// 話者（キャラクター）と、その声のスタイル
#[derive(Debug, Deserialize, Serialize)]
pub struct Speaker {
    pub name: String,
    pub styles: Vec<Style>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Style {
    pub name: String,
    pub id: i64,
}

pub struct Client {
    http: reqwest::Client,
    base_url: String,
}

impl Client {
    pub fn new(config: &TtsConfig) -> Result<Client> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.engine.timeout_secs))
            .build()?;
        Ok(Client { http, base_url: config.engine.base_url.trim_end_matches('/').to_string() })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    /// 接続できなかったときの案内つきでエラーにする
    fn describe(&self, err: reqwest::Error) -> anyhow::Error {
        if err.is_connect() || err.is_timeout() {
            anyhow::anyhow!(
                "エンジンに接続できません: {}\nエンジンを起動しているか、config.toml の base_url（ポート）を確認してください",
                self.base_url
            )
        } else {
            err.into()
        }
    }

    /// 話者の一覧を取得する
    pub async fn speakers(&self) -> Result<Vec<Speaker>> {
        let res = self.http.get(self.url("/speakers")).send().await.map_err(|e| self.describe(e))?;
        if !res.status().is_success() {
            bail!("話者の一覧を取得できません（HTTP {}）", res.status());
        }
        res.json().await.context("話者の一覧を読み取れません")
    }

    /// 手順1: テキストから、読みや抑揚の情報（audio_query）を作る
    pub async fn audio_query(&self, text: &str, speaker: i64) -> Result<Value> {
        let res = self
            .http
            .post(self.url("/audio_query"))
            .query(&[("text", text), ("speaker", &speaker.to_string())])
            .send()
            .await
            .map_err(|e| self.describe(e))?;
        if !res.status().is_success() {
            bail!("audio_query に失敗しました（HTTP {}）。声のID {} は正しいですか？", res.status(), speaker);
        }
        res.json().await.context("audio_query の応答を読み取れません")
    }

    /// 手順2: audio_query から、WAV の音声データを作る
    pub async fn synthesis(&self, query: &Value, speaker: i64) -> Result<Vec<u8>> {
        let res = self
            .http
            .post(self.url("/synthesis"))
            .query(&[("speaker", speaker.to_string())])
            .json(query)
            .send()
            .await
            .map_err(|e| self.describe(e))?;
        if !res.status().is_success() {
            bail!("synthesis に失敗しました（HTTP {}）。声のID {} が存在するか、`speakers` で確認してください", res.status(), speaker);
        }
        Ok(res.bytes().await?.to_vec())
    }
}

/// audio_query の結果に、設定の話し方（速さ・高さなど）を反映する
pub fn apply_voice(query: &mut Value, voice: &VoiceConfig) {
    query["speedScale"] = voice.speed.into();
    query["pitchScale"] = voice.pitch.into();
    query["intonationScale"] = voice.intonation.into();
    query["volumeScale"] = voice.volume.into();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_apply_voice() {
        let mut q = json!({"accent_phrases": [], "speedScale": 1.0});
        let voice = VoiceConfig { speed: 1.5, pitch: 0.1, ..VoiceConfig::default() };
        apply_voice(&mut q, &voice);
        assert_eq!(q["speedScale"], 1.5);
        assert_eq!(q["pitchScale"], 0.1);
        assert_eq!(q["intonationScale"], 1.0);
        assert!(q["accent_phrases"].is_array()); // 他の項目は変えない
    }

    #[test]
    fn test_url_trims_slash() {
        let mut c = TtsConfig::default();
        c.engine.base_url = "http://127.0.0.1:50021/".to_string();
        assert_eq!(Client::new(&c).unwrap().url("/speakers"), "http://127.0.0.1:50021/speakers");
    }

    #[tokio::test]
    async fn test_connect_error_message() {
        let mut c = TtsConfig::default();
        c.engine.base_url = "http://127.0.0.1:1".to_string(); // 何も待ち受けていないポート
        let msg = Client::new(&c).unwrap().speakers().await.unwrap_err().to_string();
        assert!(msg.contains("エンジンに接続できません"), "{msg}");
    }
}
