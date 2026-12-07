//! axum サーバー
//!
//! | ファイル | 役割（MVC の対応） |
//! | ---- | ---- |
//! | model | リクエスト・エラーの型（Model） |
//! | handlers | リクエストを受けて、stt-core / tts-core を呼ぶ（Controller） |
//! | routes | パスとハンドラーの対応づけ |
//! | state | リクエストをまたいで共有する状態 |
//!
//! 画面（View）は `public/` の HTML と JS。

mod handlers;
mod model;
mod routes;
mod state;

use anyhow::{Context, Result};

use crate::config::Config;
pub use routes::router;
pub use state::{AppState, SttState, TtsState};

/// サーバーを起動する（Ctrl+C で終了）
pub async fn serve(state: AppState, config: &Config) -> Result<()> {
    let public = &config.server.public;
    if !public.join("index.html").exists() {
        eprintln!("注意: {} に index.html がありません（画面は表示されません）", public.display());
    }
    let app = router(state, &config.server);
    let addr = config.server.addr;
    let listener = tokio::net::TcpListener::bind(addr).await.with_context(|| format!("待ち受けできません: {addr}"))?;
    eprintln!("http://{addr} を開いてください（Ctrl+C で終了）");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
