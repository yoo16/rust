//! 履歴のハンドラー

use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;

use crate::history::Entry;
use crate::web::AppState;
use crate::web::model::ApiError;

const DEFAULT_LIMIT: usize = 100;
const MAX_LIMIT: usize = 1000;

#[derive(Debug, Deserialize)]
pub struct HistoryParams {
    pub limit: Option<usize>,
}

/// GET /api/history?limit=100  新しい順。履歴を使わない設定のときは空
pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HistoryParams>,
) -> Result<Json<Vec<Entry>>, ApiError> {
    let Some(history) = state.history.clone() else {
        return Ok(Json(Vec::new()));
    };
    let limit = params.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let entries = tokio::task::spawn_blocking(move || history.list(limit))
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(entries))
}
