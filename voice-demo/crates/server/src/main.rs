//! voice の入口（引数の処理だけを行う）
//!
//! | サブコマンド | 内容 |
//! | ---- | ---- |
//! | serve | 画面と API のサーバーを起動する |
//! | transcribe | 音声ファイルを文字起こしする |
//! | say | テキストを音声（WAV）にする |
//! | speakers | 使える声の一覧を表示する |

use std::fs::File;
use std::io::{BufReader, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use stt_core::audio::{decode_with_ffmpeg, read_wav};
use stt_core::output::{render_stats, render_text};
use stt_core::stt::{self, Options, WhisperTranscriber};
use tts_core::client::Client;
use tts_core::tts::{create_unique, synthesize, wav_secs};
use voice_server::config::Config;
use voice_server::history::HistoryStore;
use voice_server::web::{self, AppState};

/// 音声認識（whisper）と音声合成（VOICEVOX 互換エンジン）
#[derive(Parser)]
#[command(version)]
struct Args {
    /// 設定ファイル（省略時は config.toml があれば読み込む）
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// 画面と API のサーバーを起動する
    Serve {
        /// 待ち受けるアドレス
        #[arg(long)]
        addr: Option<std::net::SocketAddr>,
        /// 画面（HTML と JS）を配信するフォルダ
        #[arg(long)]
        public: Option<PathBuf>,
        /// 音声認識を使わない（モデルを読み込まない）
        #[arg(long)]
        no_stt: bool,
        /// モデルの名前（tiny、small など）またはファイル
        #[arg(short, long)]
        model: Option<String>,
        /// 同時に実行する推論の数
        #[arg(short, long)]
        concurrency: Option<usize>,
        /// アップロードできる最大サイズ（MB）
        #[arg(long)]
        max_upload_mb: Option<usize>,
        /// 合成した音声の保存先
        #[arg(long)]
        out_dir: Option<PathBuf>,
        /// 音声合成エンジンのアドレス
        #[arg(long)]
        base_url: Option<String>,
    },
    /// 音声ファイルを文字起こしする
    Transcribe {
        /// 入力する音声ファイル（16kHz・モノラル・16bit PCM の WAV。それ以外は --convert）
        input: PathBuf,
        /// モデルの名前（tiny、small など）またはファイル
        #[arg(short, long)]
        model: Option<String>,
        /// 言語コード（ja、en など）。auto で自動判定
        #[arg(short, long)]
        language: Option<String>,
        /// 推論に使うスレッド数
        #[arg(short = 't', long)]
        threads: Option<i32>,
        /// ビームサーチの幅（1 で Greedy）
        #[arg(short, long)]
        beam: Option<i32>,
        /// 各行の先頭に時刻を付けない
        #[arg(long)]
        no_timestamps: bool,
        /// WAV 以外の形式も ffmpeg で変換して読み込む
        #[arg(long)]
        convert: bool,
    },
    /// 使える声（話者とスタイルのID）の一覧を表示する
    Speakers {
        /// 音声合成エンジンのアドレス
        #[arg(long)]
        base_url: Option<String>,
    },
    /// テキストを音声（WAV）にする
    Say {
        /// 読み上げるテキスト
        text: String,
        /// 出力する WAV ファイル（同名があれば -1, -2 … を付ける）
        #[arg(short, long, default_value = "out.wav")]
        output: PathBuf,
        /// 声のID。設定ファイルより優先
        #[arg(short, long)]
        speaker: Option<i64>,
        /// 話す速さ
        #[arg(long)]
        speed: Option<f64>,
        /// 音声合成エンジンのアドレス
        #[arg(long)]
        base_url: Option<String>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    // 優先順位: コマンドライン > 設定ファイル > 既定値
    let mut config = Config::load(args.config.as_deref())?;

    match args.command {
        Command::Serve { addr, public, no_stt, model, concurrency, max_upload_mb, out_dir, base_url } => {
            if let Some(v) = addr {
                config.server.addr = v;
            }
            if let Some(v) = public {
                config.server.public = v;
            }
            if let Some(v) = &model {
                config.stt.model.select(v);
            }
            if let Some(v) = concurrency {
                config.stt.concurrency = v;
            }
            if let Some(v) = max_upload_mb {
                config.server.max_upload_mb = v;
            }
            if let Some(v) = out_dir {
                config.tts.out_dir.0 = v;
            }
            if let Some(v) = base_url {
                config.tts.engine.base_url = v;
            }
            config.validate()?;

            let stt = if no_stt {
                None
            } else {
                let path = config.stt.model.locate()?;
                eprintln!("モデルを読み込み中: {}", path.display());
                let model = stt::load_model(&path)?;
                Some(web::SttState::new(Arc::new(WhisperTranscriber::new(model)), &config.stt))
            };
            let history = config.history.enabled.then(|| Arc::new(HistoryStore::new(&config.history.path)));
            let state = AppState { stt, tts: web::TtsState::new(&config.tts)?, history };
            web::serve(state, &config).await
        }
        Command::Transcribe { input, model, language, threads, beam, no_timestamps, convert } => {
            if let Some(v) = &model {
                config.stt.model.select(v);
            }
            if let Some(v) = language {
                config.stt.transcribe.language = v;
            }
            if let Some(v) = threads {
                config.stt.transcribe.threads = v;
            }
            if let Some(v) = beam {
                config.stt.transcribe.beam = v;
            }
            config.validate()?;

            let samples = if convert {
                let data = std::fs::read(&input).with_context(|| format!("開けません: {}", input.display()))?;
                decode_with_ffmpeg(&data)?
            } else {
                let file = File::open(&input).with_context(|| format!("開けません: {}", input.display()))?;
                read_wav(BufReader::new(file)).with_context(|| {
                    format!(
                        "{0} を読み込めません。変換例: ffmpeg -i {0} -ar 16000 -ac 1 -c:a pcm_s16le out.wav（または --convert）",
                        input.display()
                    )
                })?
            };

            // モデルの読み込み（初回ロード時間として分けて計測）
            let model_path = config.stt.model.locate()?;
            let t = Instant::now();
            let model = stt::load_model(&model_path)?;
            let load_secs = t.elapsed().as_secs_f64();
            let result = stt::transcribe(&model, &samples, &Options::from(&config.stt.transcribe))?;

            // 結果は標準出力、計測値は標準エラー（リダイレクトしても混ざらない）
            println!("{}", render_text(&result, !no_timestamps));
            eprintln!("{}", render_stats(&result, load_secs));
            Ok(())
        }
        Command::Speakers { base_url } => {
            if let Some(v) = base_url {
                config.tts.engine.base_url = v;
            }
            config.validate()?;
            for speaker in Client::new(&config.tts)?.speakers().await? {
                println!("{}", speaker.name);
                for style in speaker.styles {
                    println!("  {:>12}  {}", style.id, style.name);
                }
            }
            Ok(())
        }
        Command::Say { text, output, speaker, speed, base_url } => {
            if let Some(v) = base_url {
                config.tts.engine.base_url = v;
            }
            if speaker.is_some() {
                config.tts.voice.speaker = speaker;
            }
            if let Some(v) = speed {
                config.tts.voice.speed = v;
            }
            config.validate()?;
            let client = Client::new(&config.tts)?;
            let wav = synthesize(&client, &config.tts, &text).await?;
            let (mut file, output) = create_unique(&output)?;
            file.write_all(&wav).with_context(|| format!("書き込めません: {}", output.display()))?;
            match wav_secs(&wav) {
                Some(secs) => eprintln!("保存しました: {}（{:.2} 秒）", output.display(), secs),
                None => eprintln!("保存しました: {}", output.display()),
            }
            Ok(())
        }
    }
}
