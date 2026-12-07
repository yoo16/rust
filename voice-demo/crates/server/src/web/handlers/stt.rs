//! 音声認識のハンドラー

use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Multipart, Query, State};
use stt_core::audio::decode_audio;
use stt_core::stt::{Options, Transcript};

use crate::history::{Entry, now_secs};
use crate::web::state::SttState;
use crate::web::AppState;
use crate::web::model::{ApiError, TranscribeParams};

/// POST /api/stt/transcribe  （multipart/form-data の file フィールドに音声を入れる）
pub async fn transcribe(
    State(state): State<Arc<AppState>>,
    Query(params): Query<TranscribeParams>,
    mut multipart: Multipart,
) -> Result<Json<Transcript>, ApiError> {
    let stt = state
        .stt
        .as_ref()
        .ok_or_else(|| ApiError::Unavailable("音声認識は無効です（--no-stt なしで起動してください）".into()))?;

    // アップロードされた file フィールドを取り出す
    let mut data = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(format!("リクエストを読み取れません: {e}")))?
    {
        if field.name() == Some("file") {
            let bytes = field
                .bytes()
                .await
                .map_err(|e| ApiError::BadRequest(format!("ファイルを読み取れません: {e}")))?;
            data = Some(bytes);
            break;
        }
    }
    let data = data.ok_or_else(|| ApiError::BadRequest("file フィールドがありません".into()))?;
    if data.is_empty() {
        return Err(ApiError::BadRequest("ファイルが空です".into()));
    }

    let opts = params.apply(&stt.defaults);
    let language = opts.language.clone();

    let result = infer(stt, data, opts).await?;

    state
        .record(Entry::Transcribe { at: now_secs(), text: result.text.clone(), language, audio_secs: result.audio_secs })
        .await;
    Ok(Json(result))
}

/// 音声を文字起こしする（順番待ち、変換、推論）。音声認識を使うハンドラーが共用する
pub(super) async fn infer(stt: &SttState, data: Bytes, opts: Options) -> Result<Transcript, ApiError> {
    // 同時実行数の上限まで待つ（待っている間も、他のリクエストは受け付けられる）
    let permit = stt
        .limiter
        .clone()
        .acquire_owned()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    // 推論は重い同期処理なので、非同期のスレッドから分離して実行する
    let transcriber = stt.transcriber.clone();
    tokio::task::spawn_blocking(move || {
        let _permit = permit; // 処理が終わるまで保持する
        let samples = decode_audio(&data).map_err(|e| ApiError::BadRequest(e.to_string()))?;
        transcriber.transcribe(&samples, &opts).map_err(|e| ApiError::Internal(e.to_string()))
    })
    .await
    .map_err(|e| ApiError::Internal(format!("処理が異常終了しました: {e}")))?
}
