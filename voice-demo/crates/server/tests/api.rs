//! API のテスト。モデルもエンジンも使わず、偽物（Transcriber、Synthesizer）に差し替えて、
//! サーバーを起動せずにルートを直接呼ぶ

use std::io::Cursor;
use std::sync::{Arc, Mutex};

use anyhow::{Result, bail};
use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::Value;
use stt_core::config::SttConfig;
use stt_core::stt::{Options, Segment, Transcriber, Transcript};
use tower::ServiceExt;
use tts_core::client::{Speaker, Style};
use tts_core::tts::Synthesizer;
use voice_server::config::ServerConfig;
use voice_server::web::{AppState, SttState, TtsState, router};

// ---- 偽物 ----

/// 受け取った設定を記録し、決まった結果を返す
#[derive(Default)]
struct FakeTranscriber {
    seen: Mutex<Vec<(usize, Options)>>,
}

impl Transcriber for FakeTranscriber {
    fn transcribe(&self, samples: &[f32], opts: &Options) -> Result<Transcript> {
        self.seen.lock().unwrap().push((samples.len(), opts.clone()));
        Ok(Transcript {
            text: "こんにちは".into(),
            segments: vec![Segment { start: 0.0, end: 1.0, text: "こんにちは".into() }],
            audio_secs: 1.0,
            infer_secs: 0.1,
            rtf: 0.1,
        })
    }
}

/// 受け取った依頼を記録する。fail なら、エンジンが落ちている状態を再現する
#[derive(Default)]
struct FakeSynthesizer {
    fail: bool,
    seen: Mutex<Vec<(String, i64)>>,
}

#[async_trait]
impl Synthesizer for FakeSynthesizer {
    async fn speakers(&self) -> Result<Vec<Speaker>> {
        if self.fail {
            bail!("エンジンに接続できません");
        }
        Ok(vec![Speaker { name: "まお".into(), styles: vec![Style { name: "ノーマル".into(), id: 7 }] }])
    }

    async fn synthesize(&self, text: &str, speaker: i64) -> Result<Vec<u8>> {
        if self.fail {
            bail!("エンジンに接続できません");
        }
        self.seen.lock().unwrap().push((text.to_string(), speaker));
        Ok(b"RIFF-fake-wav".to_vec())
    }
}

// ---- 道具 ----

struct Harness {
    app: Router,
    transcriber: Arc<FakeTranscriber>,
    synthesizer: Arc<FakeSynthesizer>,
    out_dir: tempfile::TempDir,
    _public: tempfile::TempDir, // 画面のフォルダ。テストの間だけ残す
}

fn harness(stt_enabled: bool, synth_fails: bool) -> Harness {
    let transcriber = Arc::new(FakeTranscriber::default());
    let synthesizer = Arc::new(FakeSynthesizer { fail: synth_fails, ..Default::default() });
    let out_dir = tempfile::tempdir().unwrap();
    let state = AppState {
        stt: stt_enabled.then(|| SttState::new(transcriber.clone(), &SttConfig::default())),
        tts: TtsState { synthesizer: synthesizer.clone(), out_dir: out_dir.path().join("out") },
    };
    let public = tempfile::tempdir().unwrap();
    std::fs::write(public.path().join("index.html"), "<h1>home</h1>").unwrap();
    let server = ServerConfig { public: public.path().to_path_buf(), ..ServerConfig::default() };
    Harness { app: router(state, &server), transcriber, synthesizer, out_dir, _public: public }
}

async fn send(app: &Router, req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let res = app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    (status, headers, res.into_body().collect().await.unwrap().to_bytes().to_vec())
}

fn json_post(uri: &str, body: &str) -> Request<Body> {
    Request::post(uri).header(header::CONTENT_TYPE, "application/json").body(Body::from(body.to_string())).unwrap()
}

fn json(body: &[u8]) -> Value {
    serde_json::from_slice(body).unwrap()
}

/// 16kHz・モノラル・16bit の無音 WAV（0.5 秒 = 8000 サンプル）
fn wav_bytes() -> Vec<u8> {
    let spec = hound::WavSpec { channels: 1, sample_rate: 16000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut cursor = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut cursor, spec).unwrap();
    for _ in 0..8000 {
        writer.write_sample(0i16).unwrap();
    }
    writer.finalize().unwrap();
    cursor.into_inner()
}

/// multipart/form-data で、指定の名前のフィールドにファイルを入れる
fn upload(uri: &str, field: &str, data: &[u8]) -> Request<Body> {
    let boundary = "XBOUNDARY";
    let mut body = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"a.wav\"\r\nContent-Type: audio/wav\r\n\r\n").into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    Request::post(uri)
        .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
        .body(Body::from(body))
        .unwrap()
}

// ---- 共通 ----

#[tokio::test]
async fn health_and_static_files() {
    let h = harness(true, false);
    let (status, _, body) = send(&h.app, Request::get("/health").body(Body::empty()).unwrap()).await;
    assert_eq!((status, body.as_slice()), (StatusCode::OK, b"ok".as_slice()));

    let (status, _, body) = send(&h.app, Request::get("/index.html").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, b"<h1>home</h1>");

    let (status, ..) = send(&h.app, Request::get("/nothing.html").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// ---- 音声合成 ----

#[tokio::test]
async fn tts_speakers_ok() {
    let h = harness(false, false);
    let (status, _, body) = send(&h.app, Request::get("/api/tts/speakers").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v[0]["name"], "まお");
    assert_eq!(v[0]["styles"][0]["id"], 7);
}

#[tokio::test]
async fn tts_speakers_engine_down_is_502() {
    let h = harness(false, true);
    let (status, _, body) = send(&h.app, Request::get("/api/tts/speakers").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(json(&body)["error"].as_str().unwrap().contains("接続できません"));
}

#[tokio::test]
async fn tts_say_returns_wav_and_saves_without_overwriting() {
    let h = harness(false, false);
    let req = || json_post("/api/tts/say", r#"{"text":"こんにちは","speaker":7}"#);

    let (status, headers, body) = send(&h.app, req()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "audio/wav");
    assert_eq!(body, b"RIFF-fake-wav");
    // 依頼の内容（テキストと声のID）が、そのまま合成に渡る
    assert_eq!(h.synthesizer.seen.lock().unwrap()[0], ("こんにちは".to_string(), 7));

    // 同じ秒に続けて送っても、別のファイルとして保存される
    let first = headers["x-saved-as"].to_str().unwrap().to_string();
    let (_, headers2, _) = send(&h.app, req()).await;
    let second = headers2["x-saved-as"].to_str().unwrap().to_string();
    assert_ne!(first, second);
    for name in [&first, &second] {
        assert_eq!(std::fs::read(h.out_dir.path().join("out").join(name)).unwrap(), b"RIFF-fake-wav");
    }
}

#[tokio::test]
async fn tts_say_rejects_bad_input() {
    let h = harness(false, false);
    let (status, _, body) = send(&h.app, json_post("/api/tts/say", r#"{"text":"  ","speaker":1}"#)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json(&body)["error"], "セリフが空です");

    // JSON の形が違う（speaker がない）
    let (status, ..) = send(&h.app, json_post("/api/tts/say", r#"{"text":"a"}"#)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(h.synthesizer.seen.lock().unwrap().is_empty(), "不正な入力では合成を呼ばない");
}

#[tokio::test]
async fn tts_say_engine_down_is_502_and_saves_nothing() {
    let h = harness(false, true);
    let (status, _, body) = send(&h.app, json_post("/api/tts/say", r#"{"text":"a","speaker":1}"#)).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert!(json(&body)["error"].as_str().is_some());
    assert!(!h.out_dir.path().join("out").exists());
}

// ---- 音声認識 ----

#[tokio::test]
async fn stt_transcribe_ok_with_default_and_query_options() {
    let h = harness(true, false);
    let (status, _, body) = send(&h.app, upload("/api/stt/transcribe", "file", &wav_bytes())).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v["text"], "こんにちは");
    assert_eq!(v["segments"][0]["end"], 1.0);

    // クエリの指定が、既定の設定に重なる
    send(&h.app, upload("/api/stt/transcribe?language=en&beam=5", "file", &wav_bytes())).await;
    let seen = h.transcriber.seen.lock().unwrap();
    assert_eq!(seen[0].0, 8000, "WAV がサンプルに変換されて渡る");
    assert_eq!(seen[0].1.language.as_deref(), Some("ja"));
    assert_eq!(seen[1].1.language.as_deref(), Some("en"));
    assert_eq!(seen[1].1.beam, 5);
}

#[tokio::test]
async fn stt_transcribe_rejects_bad_input() {
    let h = harness(true, false);
    let (status, _, body) = send(&h.app, upload("/api/stt/transcribe", "other", &wav_bytes())).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(json(&body)["error"].as_str().unwrap().contains("file フィールド"));

    let (status, ..) = send(&h.app, upload("/api/stt/transcribe", "file", b"")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(h.transcriber.seen.lock().unwrap().is_empty(), "不正な入力では推論を呼ばない");
}

#[tokio::test]
async fn stt_disabled_is_503_but_tts_still_works() {
    let h = harness(false, false);
    let (status, _, body) = send(&h.app, upload("/api/stt/transcribe", "file", &wav_bytes())).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(json(&body)["error"].as_str().unwrap().contains("無効"));

    let (status, ..) = send(&h.app, Request::get("/api/tts/speakers").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn stt_upload_over_limit_is_rejected() {
    let transcriber = Arc::new(FakeTranscriber::default());
    let state = AppState {
        stt: Some(SttState::new(transcriber.clone(), &SttConfig::default())),
        tts: TtsState { synthesizer: Arc::new(FakeSynthesizer::default()), out_dir: "unused".into() },
    };
    let server = ServerConfig { max_upload_mb: 1, ..ServerConfig::default() };
    let app = router(state, &server);
    let big = vec![0u8; 2 * 1024 * 1024];
    let (status, ..) = send(&app, upload("/api/stt/transcribe", "file", &big)).await;
    assert!(status.is_client_error(), "上限を超えたら拒否: {status}");
    assert!(transcriber.seen.lock().unwrap().is_empty());
}
