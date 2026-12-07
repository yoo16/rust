//! 音声認識の設定（モデルの選択と、文字起こしの既定値）。config.toml の [stt] に対応する

use std::path::PathBuf;

use anyhow::{Result, bail};
use serde::Deserialize;

/// [stt] セクション全体。書かなかった項目は既定値、未知の項目はエラー
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct SttConfig {
    pub model: ModelConfig,
    pub transcribe: TranscribeConfig,
    /// 同時に実行する推論の数（超えた分は順番待ち）
    pub concurrency: usize,
}

impl Default for SttConfig {
    fn default() -> Self {
        Self { model: ModelConfig::default(), transcribe: TranscribeConfig::default(), concurrency: 1 }
    }
}

impl SttConfig {
    /// 値の範囲を確認する（コマンドラインの上書きのあとにも呼ぶ）
    pub fn validate(&self) -> Result<()> {
        let name = &self.model.name;
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
            bail!("[stt.model] name は英数字と . _ - だけで指定してください: {:?}", name);
        }
        if name.contains("..") {
            bail!("[stt.model] name に .. は使えません: {:?}", name);
        }
        if self.transcribe.language.trim().is_empty() {
            bail!("[stt.transcribe] language が空です（ja、en、auto など）");
        }
        if self.transcribe.threads < 1 {
            bail!("[stt.transcribe] threads は 1 以上にしてください: {}", self.transcribe.threads);
        }
        if self.transcribe.beam < 1 {
            bail!("[stt.transcribe] beam は 1 以上にしてください: {}", self.transcribe.beam);
        }
        if self.concurrency < 1 {
            bail!("[stt] concurrency は 1 以上にしてください");
        }
        Ok(())
    }
}

/// どのモデルを使うか
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct ModelConfig {
    /// モデルの名前（tiny、small など）。models/ggml-<name>.bin になる
    pub name: String,
    /// モデルを置くフォルダ
    pub dir: PathBuf,
    /// ファイルの直接指定（あれば name と dir より優先）
    pub path: Option<PathBuf>,
}

/// 文字起こしの設定
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct TranscribeConfig {
    /// 言語コード。auto で自動判定
    pub language: String,
    pub threads: i32,
    pub beam: i32,
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            name: "small".to_string(),
            dir: PathBuf::from("models"),
            path: None,
        }
    }
}

impl Default for TranscribeConfig {
    fn default() -> Self {
        Self {
            language: "ja".to_string(),
            threads: 4,
            beam: 1,
        }
    }
}

impl ModelConfig {
    /// モデルファイルのパス（path があればそれ、なければ dir/ggml-name.bin）
    pub fn resolve_path(&self) -> PathBuf {
        match &self.path {
            Some(path) => path.clone(),
            None => self.dir.join(format!("ggml-{}.bin", self.name)),
        }
    }

    /// コマンドラインの -m の値を反映する。名前（small）でも、パス（models/x.bin）でもよい
    pub fn select(&mut self, value: &str) {
        let looks_like_path = value.contains('/') || value.contains('\\') || value.ends_with(".bin");
        if looks_like_path {
            self.path = Some(PathBuf::from(value));
        } else {
            self.name = value.to_string();
            self.path = None;
        }
    }

    /// dir の中にあるモデルの名前の一覧（ggml-<name>.bin の name）
    pub fn available(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter_map(|file| {
                let stem = file.strip_prefix("ggml-")?.strip_suffix(".bin")?;
                Some(stem.to_string())
            })
            .collect();
        names.sort();
        names
    }

    /// 使うモデルのパスを返す。ファイルがなければ、選べるモデルを添えてエラーにする
    pub fn locate(&self) -> Result<PathBuf> {
        let path = self.resolve_path();
        if path.is_file() {
            return Ok(path);
        }
        let available = self.available();
        let hint = if available.is_empty() {
            format!("{} にモデルがありません。README の手順で取得してください", self.dir.display())
        } else {
            format!("選べるモデル: {}（config.toml の [stt.model] name か、-m で指定）", available.join("、"))
        };
        bail!("モデルが見つかりません: {}\n{}", path.display(), hint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_model_path() {
        let config = SttConfig::default();
        assert_eq!(config.model.resolve_path(), PathBuf::from("models/ggml-small.bin"));
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_select_overrides() {
        let mut model = ModelConfig::default();
        model.select("tiny");
        assert_eq!(model.resolve_path(), PathBuf::from("models/ggml-tiny.bin"));
        model.select("other/dir/x.bin");
        assert_eq!(model.resolve_path(), PathBuf::from("other/dir/x.bin"));
        model.select("base"); // 名前に戻すと path は解除される
        assert_eq!(model.resolve_path(), PathBuf::from("models/ggml-base.bin"));
    }

    #[test]
    fn test_validation() {
        let bad = |f: fn(&mut SttConfig)| {
            let mut c = SttConfig::default();
            f(&mut c);
            c.validate().is_err()
        };
        assert!(bad(|c| c.model.name = "../etc/passwd".into()));
        assert!(bad(|c| c.model.name = String::new()));
        assert!(bad(|c| c.transcribe.threads = 0));
        assert!(bad(|c| c.transcribe.beam = 0));
        assert!(bad(|c| c.transcribe.language = String::new()));
        assert!(bad(|c| c.concurrency = 0));
    }

    #[test]
    fn test_available_and_locate() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("ggml-tiny.bin"), b"x").unwrap();
        std::fs::write(dir.path().join("ggml-small.bin"), b"x").unwrap();
        std::fs::write(dir.path().join("notes.txt"), b"x").unwrap();

        let mut model = ModelConfig { dir: dir.path().to_path_buf(), ..ModelConfig::default() };
        assert_eq!(model.available(), vec!["small", "tiny"]);
        assert!(model.locate().is_ok());

        model.name = "large".to_string();
        let message = model.locate().unwrap_err().to_string();
        assert!(message.contains("モデルが見つかりません"));
        assert!(message.contains("small、tiny"), "選べるモデルが案内される: {message}");
    }
}
