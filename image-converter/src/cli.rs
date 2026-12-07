use std::path::PathBuf;

use clap::{Parser, ValueEnum};

#[derive(Copy, Clone, ValueEnum)]
pub enum Format {
    Jpeg,
    Png,
    Webp,
}

impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
            Format::Webp => "webp",
        }
    }
}

/// 画像のリサイズ・形式変換ツール（ファイルまたはディレクトリを指定）
#[derive(Parser)]
#[command(version)]
pub struct Args {
    /// 入力ファイル、またはディレクトリ
    pub input: PathBuf,

    /// 出力先（ファイル or ディレクトリ）。ディレクトリ入力時は必ずディレクトリ
    #[arg(short, long, default_value = "output")]
    pub output: PathBuf,

    /// 出力幅 (px)
    #[arg(long)]
    pub width: Option<u32>,

    /// 出力高さ (px)
    #[arg(long)]
    pub height: Option<u32>,

    /// 縦横比を無視して width x height に引き伸ばす
    #[arg(long)]
    pub exact: bool,

    /// 出力形式
    #[arg(short, long, value_enum, default_value = "jpeg")]
    pub format: Format,

    /// JPEG 品質 (1-100)
    #[arg(short, long, default_value_t = 85, value_parser = clap::value_parser!(u8).range(1..=100))]
    pub quality: u8,

    /// 並列数（0 で CPU コア数）
    #[arg(short, long, default_value_t = 0)]
    pub jobs: usize,
}
