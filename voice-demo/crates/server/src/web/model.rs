//! API で受け渡す型（リクエストとエラー）

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

/// GET /api/stt/transcribe のクエリ（例: ?language=en&beam=5）
#[derive(Debug, Deserialize)]
pub struct TranscribeParams {
    pub language: Option<String>,
    pub beam: Option<i32>,
}

impl TranscribeParams {
    /// 既定の設定に、クエリの指定を重ねる
    pub fn apply(self, defaults: &stt_core::stt::Options) -> stt_core::stt::Options {
        let mut opts = defaults.clone();
        if let Some(language) = self.language {
            opts.language = (language != "auto").then_some(language);
        }
        if let Some(beam) = self.beam {
            opts.beam = beam.max(1);
        }
        opts
    }
}

/// POST /api/practice/score の結果
#[derive(Debug, Serialize)]
pub struct PracticeResponse {
    /// お手本の文（送られたまま）
    pub reference: String,
    /// 聞き取れた文（認識結果）
    pub heard: String,
    #[serde(flatten)]
    pub score: score_core::Score,
    pub audio_secs: f64,
    pub infer_secs: f64,
}

/// POST /api/tts/say のリクエスト
#[derive(Debug, Deserialize)]
pub struct SayRequest {
    pub text: String,
    pub speaker: i64,
}

/// エラー。すべて `{ "error": "..." }` の JSON で返す
#[derive(Debug)]
pub enum ApiError {
    /// 入力が正しくない（400）
    BadRequest(String),
    /// このサーバーの内部エラー（500）
    Internal(String),
    /// 音声合成エンジンなど、外部の失敗（502）
    Upstream(String),
    /// 無効にしている機能（503）
    Unavailable(String),
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error: &'a str,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            ApiError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            ApiError::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, m),
            ApiError::Upstream(m) => (StatusCode::BAD_GATEWAY, m),
            ApiError::Unavailable(m) => (StatusCode::SERVICE_UNAVAILABLE, m),
        };
        (status, Json(ErrorBody { error: &message })).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stt_core::stt::Options;

    #[test]
    fn test_params_override_defaults() {
        let defaults = Options { language: Some("ja".into()), threads: 4, beam: 1 };

        let opts = TranscribeParams { language: None, beam: None }.apply(&defaults);
        assert_eq!(opts, defaults);

        let opts = TranscribeParams { language: Some("en".into()), beam: Some(5) }.apply(&defaults);
        assert_eq!(opts.language.as_deref(), Some("en"));
        assert_eq!(opts.beam, 5);
        assert_eq!(opts.threads, 4);

        let opts = TranscribeParams { language: Some("auto".into()), beam: Some(-3) }.apply(&defaults);
        assert_eq!(opts.language, None);
        assert_eq!(opts.beam, 1);
    }
}
