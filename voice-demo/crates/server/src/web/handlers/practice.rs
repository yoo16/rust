//! 発音練習のハンドラー（録音を認識して、お手本の文と比べる）

use std::sync::Arc;

use axum::Json;
use axum::extract::{Multipart, Query, State};
use serde::Deserialize;
use score_core::Heard;

use super::stt::infer;
use crate::web::AppState;
use crate::web::model::{ApiError, PracticeResponse};

/// 認識の確信度が、これ未満の単語は「あやしい」とする（既定値）。
/// Whisper は、あいまいな発音を正しい単語に直して認識するので、高めにしてある。
/// 実測では、はっきり発音した単語は 0.9 以上、「copy」と言って「coffee」と直された単語は 0.78 だった。
const DEFAULT_SHAKY_BELOW: f32 = 0.85;

#[derive(Debug, Deserialize)]
pub struct ScoreParams {
    /// 「あやしい」とする確信度のしきい値（0〜1）
    pub shaky_below: Option<f32>,
}

/// POST /api/practice/score  （multipart/form-data の file に録音、text にお手本の英文）
pub async fn score(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ScoreParams>,
    mut multipart: Multipart,
) -> Result<Json<PracticeResponse>, ApiError> {
    let stt = state
        .stt
        .as_ref()
        .ok_or_else(|| ApiError::Unavailable("音声認識は無効です（--no-stt なしで起動してください）".into()))?;

    let (mut data, mut reference) = (None, None);
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(format!("リクエストを読み取れません: {e}")))?
    {
        match field.name() {
            Some("file") => {
                data = Some(field.bytes().await.map_err(|e| ApiError::BadRequest(format!("ファイルを読み取れません: {e}")))?)
            }
            Some("text") => {
                reference = Some(field.text().await.map_err(|e| ApiError::BadRequest(format!("text を読み取れません: {e}")))?)
            }
            _ => {}
        }
    }
    let reference = reference.filter(|t| !t.trim().is_empty()).ok_or_else(|| ApiError::BadRequest("text（お手本の文）がありません".into()))?;
    let data = data.filter(|d| !d.is_empty()).ok_or_else(|| ApiError::BadRequest("file フィールドがありません".into()))?;

    // 英語の練習なので、言語は英語に固定する（別の言語に化けて認識されるのを防ぐ）
    let mut opts = stt.defaults.clone();
    opts.language = Some("en".into());
    let transcript = infer(stt, data, opts).await?;

    let heard: Vec<Heard> = transcript
        .segments
        .iter()
        .flat_map(|s| &s.words)
        .map(|w| Heard { text: w.text.clone(), prob: Some(w.prob) })
        .collect();
    let score = score_core::score(&reference, &heard, params.shaky_below.unwrap_or(DEFAULT_SHAKY_BELOW).clamp(0.0, 1.0));
    Ok(Json(PracticeResponse {
        reference,
        heard: transcript.text.clone(),
        score,
        audio_secs: transcript.audio_secs,
        infer_secs: transcript.infer_secs,
    }))
}
