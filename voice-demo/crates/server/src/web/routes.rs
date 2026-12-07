//! パスとハンドラーの対応づけ

use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use tower_http::services::ServeDir;

use super::AppState;
use super::handlers::{health, history, practice, stt, tts};
use crate::config::ServerConfig;

/// ルートを組み立てる（API 以外のパスは、画面のファイルを配信する）
pub fn router(state: AppState, server: &ServerConfig) -> Router {
    // 保存した音声を、履歴の画面から再生できるようにする（/output/<ファイル名>）
    let out_dir = ServeDir::new(&state.tts.out_dir);
    Router::new()
        .route("/health", get(health))
        .route("/api/stt/transcribe", post(stt::transcribe))
        .route("/api/tts/speakers", get(tts::speakers))
        .route("/api/tts/say", post(tts::say))
        .route("/api/practice/score", post(practice::score))
        .route("/api/history", get(history::list))
        .nest_service("/output", out_dir)
        .fallback_service(ServeDir::new(&server.public))
        .layer(DefaultBodyLimit::max(server.max_upload_mb * 1024 * 1024))
        .with_state(Arc::new(state))
}
