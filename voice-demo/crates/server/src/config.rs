//! 設定ファイル（config.toml）全体の読み込みと検証
//!
//! | セクション | 持ち主 |
//! | ---- | ---- |
//! | [server] | このクレート（待ち受け、アップロード上限、画面のフォルダ） |
//! | [stt] | stt-core（モデル、文字起こし、同時実行数） |
//! | [tts] | tts-core（エンジン、声、保存先） |
//! | [history] | このクレート（履歴の保存先と、保存するかどうか） |

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use stt_core::config::SttConfig;
use tts_core::config::TtsConfig;

/// 設定ファイルを指定しなかったときに探すファイル名
pub const DEFAULT_CONFIG_PATH: &str = "config.toml";

/// 設定全体。書かなかった項目は既定値、未知の項目はエラー（書き間違いの検出）
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub server: ServerConfig,
    pub stt: SttConfig,
    pub tts: TtsConfig,
    pub history: HistoryConfig,
}

/// HTTP サーバーの設定
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct ServerConfig {
    pub addr: SocketAddr,
    pub max_upload_mb: usize,
    /// 画面（HTML と JS）を置くフォルダ
    pub public: PathBuf,
}

/// 履歴の設定（認識した文と、読み上げた文を JSON Lines で追記する）
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct HistoryConfig {
    /// false なら、何も保存しない
    pub enabled: bool,
    pub path: PathBuf,
}

impl Default for HistoryConfig {
    fn default() -> Self {
        Self { enabled: true, path: PathBuf::from("output/history.jsonl") }
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self { addr: "127.0.0.1:3000".parse().expect("固定の文字列"), max_upload_mb: 100, public: PathBuf::from("public") }
    }
}

impl Config {
    /// path を指定したらそのファイルが必須。省略時は config.toml があれば読み、なければ既定値
    pub fn load(path: Option<&Path>) -> Result<Config> {
        let config = match path {
            Some(p) => Self::from_file(p)?,
            None if Path::new(DEFAULT_CONFIG_PATH).is_file() => Self::from_file(Path::new(DEFAULT_CONFIG_PATH))?,
            None => Config::default(),
        };
        config.validate()?;
        Ok(config)
    }

    fn from_file(path: &Path) -> Result<Config> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("設定ファイルを読み込めません: {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("設定ファイルの内容が正しくありません: {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Config> {
        Ok(toml::from_str(text)?)
    }

    /// 値の範囲を確認する（コマンドラインの上書きのあとにも呼ぶ）
    pub fn validate(&self) -> Result<()> {
        if self.server.max_upload_mb < 1 {
            bail!("[server] max_upload_mb は 1 以上にしてください");
        }
        self.stt.validate()?;
        self.tts.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults_are_valid() {
        assert!(Config::default().validate().is_ok());
    }

    #[test]
    fn test_partial_sections() {
        let c = Config::parse("[stt.model]\nname = \"tiny\"\n[tts.voice]\nspeaker = 3\n").unwrap();
        assert_eq!(c.stt.model.name, "tiny");
        assert_eq!(c.tts.voice.speaker, Some(3));
        assert_eq!(c.server.addr.port(), 3000); // 書かなければ既定値
        assert_eq!(c.stt.concurrency, 1);
    }

    #[test]
    fn test_history_defaults_and_override() {
        let c = Config::default();
        assert!(c.history.enabled);
        assert_eq!(c.history.path, PathBuf::from("output/history.jsonl"));
        let c = Config::parse("[history]\nenabled = false\n").unwrap();
        assert!(!c.history.enabled);
    }

    #[test]
    fn test_unknown_field_is_error() {
        assert!(Config::parse("[stt.model]\nnmae = \"tiny\"\n").is_err());
        assert!(Config::parse("[tss]\n").is_err());
    }

    #[test]
    fn test_validation_reaches_each_section() {
        assert!(Config::parse("[server]\nmax_upload_mb = 0\n").unwrap().validate().is_err());
        assert!(Config::parse("[stt]\nconcurrency = 0\n").unwrap().validate().is_err());
        assert!(Config::parse("[tts.engine]\nbase_url = \"x\"\n").unwrap().validate().is_err());
    }
}
