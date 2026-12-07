//! 音声合成のハンドラー

use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, header};
use axum::response::{IntoResponse, Response};
use tts_core::tts::create_unique;

use crate::history::{Entry, now_secs};
use crate::web::AppState;
use crate::web::model::{ApiError, SayRequest};

/// GET /api/tts/speakers
pub async fn speakers(State(state): State<Arc<AppState>>) -> Result<Response, ApiError> {
    let list = state.tts.synthesizer.speakers().await.map_err(|e| ApiError::Upstream(e.to_string()))?;
    Ok(Json(list).into_response())
}

/// POST /api/tts/say  （{"text": "...", "speaker": ID} を送ると WAV を返し、out_dir にも保存する）
pub async fn say(State(state): State<Arc<AppState>>, Json(req): Json<SayRequest>) -> Result<Response, ApiError> {
    if req.text.trim().is_empty() {
        return Err(ApiError::BadRequest("セリフが空です".into()));
    }
    let tts = &state.tts;
    let wav = tts
        .synthesizer
        .synthesize(&req.text, req.speaker)
        .await
        .map_err(|e| ApiError::Upstream(e.to_string()))?;

    // ファイル保存は同期の処理なので、非同期のスレッドから分離する
    let out_dir = tts.out_dir.clone();
    let (wav, name) = tokio::task::spawn_blocking(move || save(&out_dir, &wav).map(|name| (wav, name)))
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    state.record(Entry::Say { at: now_secs(), text: req.text, speaker: req.speaker, file: name.clone() }).await;

    let headers = [(header::CONTENT_TYPE, "audio/wav".to_string()), (HeaderName::from_static("x-saved-as"), name)];
    Ok((headers, wav).into_response())
}

/// 音声を out_dir に保存する（say-<時刻>.wav。同名があれば連番）。保存したファイル名を返す
fn save(out_dir: &Path, wav: &[u8]) -> Result<String> {
    std::fs::create_dir_all(out_dir).with_context(|| format!("保存先を作れません: {}", out_dir.display()))?;
    let secs = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let (mut file, path) = create_unique(&out_dir.join(format!("say-{secs}.wav")))?;
    file.write_all(wav).with_context(|| format!("書き込めません: {}", path.display()))?;
    Ok(path.file_name().and_then(|n| n.to_str()).unwrap_or("say.wav").to_string())
}
