//! リクエストを受けて処理を呼び、応答に直す（Controller）

pub mod history;
pub mod practice;
pub mod stt;
pub mod tts;

pub async fn health() -> &'static str {
    "ok"
}
