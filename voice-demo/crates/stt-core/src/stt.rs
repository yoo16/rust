//! 文字起こしの本体（whisper-rs）。画面や HTTP のことは知らない

use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use serde::Serialize;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::config::TranscribeConfig;

/// 読み込み済みのモデル
pub use whisper_rs::WhisperContext as Model;

/// 文字起こしの設定
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// 言語コード（None で自動判定）
    pub language: Option<String>,
    pub threads: i32,
    /// 1 以下で Greedy、2 以上でビームサーチ
    pub beam: i32,
}

impl From<&TranscribeConfig> for Options {
    fn from(config: &TranscribeConfig) -> Self {
        Options {
            language: (config.language != "auto").then(|| config.language.clone()),
            threads: config.threads,
            beam: config.beam,
        }
    }
}

/// 1 単語と、認識の確信度
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Word {
    pub text: String,
    /// 0〜1。単語を作るトークンのうち、最も低いもの
    pub prob: f32,
}

/// 1 区間の結果（時刻は秒）
#[derive(Debug, Clone, Serialize)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub text: String,
    /// 単語ごとの確信度（英語のように、空白で区切る言語向け）
    pub words: Vec<Word>,
}

/// トークン（文字の断片と確信度）の列を、単語にまとめる。
/// 先頭に空白があるトークンから、新しい単語が始まる。句読点だけのトークンは、確信度に含めない。
pub fn group_words<'a>(tokens: impl IntoIterator<Item = (&'a str, f32)>) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    for (text, prob) in tokens {
        let has_letters = text.chars().any(|c| c.is_alphanumeric());
        match words.last_mut() {
            Some(last) if !text.starts_with(' ') => {
                last.text.push_str(text);
                if has_letters {
                    last.prob = last.prob.min(prob);
                }
            }
            _ if text.trim().is_empty() => {}
            _ => words.push(Word { text: text.trim().to_string(), prob }),
        }
    }
    words
}

/// 文字起こし全体の結果
#[derive(Debug, Clone, Serialize)]
pub struct Transcript {
    pub text: String,
    pub segments: Vec<Segment>,
    pub audio_secs: f64,
    pub infer_secs: f64,
    /// Real Time Factor（推論時間 / 音声の長さ）
    pub rtf: f64,
}

/// モデルを読み込む
pub fn load_model(path: &Path) -> Result<Model> {
    let mut params = WhisperContextParameters::default();
    params.use_gpu(false);
    let path_str = path.to_str().context("モデルのパスが不正です")?;
    WhisperContext::new_with_params(path_str, params)
        .with_context(|| format!("モデルを読み込めません: {}", path.display()))
}

/// 文字起こしの差し替え口。サーバーはこの trait だけを知る（テストでは偽物に差し替える）
pub trait Transcriber: Send + Sync {
    /// 文字起こしを実行する（重い同期処理。async からは spawn_blocking で呼ぶ）
    fn transcribe(&self, samples: &[f32], opts: &Options) -> Result<Transcript>;
}

/// whisper のモデルによる Transcriber
pub struct WhisperTranscriber {
    model: Model,
}

impl WhisperTranscriber {
    pub fn new(model: Model) -> Self {
        Self { model }
    }
}

impl Transcriber for WhisperTranscriber {
    fn transcribe(&self, samples: &[f32], opts: &Options) -> Result<Transcript> {
        transcribe(&self.model, samples, opts)
    }
}

/// 文字起こしを実行する（重い同期処理。async からは spawn_blocking で呼ぶ）
pub fn transcribe(model: &Model, samples: &[f32], opts: &Options) -> Result<Transcript> {
    let mut state = model.create_state()?;

    let strategy = if opts.beam > 1 {
        SamplingStrategy::BeamSearch {
            beam_size: opts.beam,
            patience: -1.0,
        }
    } else {
        SamplingStrategy::Greedy { best_of: 1 }
    };
    let mut params = FullParams::new(strategy);
    params.set_language(opts.language.as_deref());
    params.set_n_threads(opts.threads);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);

    let t = Instant::now();
    state.full(params, samples).context("推論に失敗しました")?;
    let infer_secs = t.elapsed().as_secs_f64();

    let mut segments = Vec::new();
    let eot = model.token_eot(); // これ以上の ID は、特別なトークン（時刻、言語など）
    for seg in state.as_iter() {
        let mut tokens = Vec::new();
        for i in 0..seg.n_tokens() {
            let Some(token) = seg.get_token(i) else { continue };
            if token.token_id() >= eot {
                continue;
            }
            tokens.push((token.to_str_lossy()?.into_owned(), token.token_probability()));
        }
        segments.push(Segment {
            start: seg.start_timestamp() as f64 / 100.0,
            end: seg.end_timestamp() as f64 / 100.0,
            text: seg.to_str_lossy()?.trim().to_string(),
            words: group_words(tokens.iter().map(|(t, p)| (t.as_str(), *p))),
        });
    }
    let text = segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join("");
    let audio_secs = samples.len() as f64 / 16000.0;
    Ok(Transcript {
        text,
        segments,
        audio_secs,
        infer_secs,
        rtf: infer_secs / audio_secs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_options_from_config() {
        let config = TranscribeConfig::default();
        let opts = Options::from(&config);
        assert_eq!(opts.language.as_deref(), Some("ja"));
        assert_eq!(opts.threads, 4);

        let auto = TranscribeConfig {
            language: "auto".to_string(),
            ..TranscribeConfig::default()
        };
        assert_eq!(Options::from(&auto).language, None);
    }

    #[test]
    fn test_group_words() {
        // " Hel" "lo" "," " world" "." → Hello, と world.
        let words = group_words([(" Hel", 0.9), ("lo", 0.4), (",", 0.1), (" world", 0.8), (".", 0.2)]);
        assert_eq!(
            words,
            vec![Word { text: "Hello,".into(), prob: 0.4 }, Word { text: "world.".into(), prob: 0.8 }]
        );
        assert!(group_words([]).is_empty());
        assert!(group_words([(" ", 0.5)]).is_empty(), "空白だけは単語にしない");
    }
}
