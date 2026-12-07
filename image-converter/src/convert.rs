use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};
use rayon::prelude::*;

use crate::cli::{Args, Format};

/// 入力がファイルならそのまま、ディレクトリなら中の画像ファイルを列挙する
pub fn collect_inputs(input: &Path) -> Result<Vec<PathBuf>> {
    if input.is_file() {
        return Ok(vec![input.to_path_buf()]);
    }
    let mut files: Vec<PathBuf> = fs::read_dir(input)
        .with_context(|| format!("読み込めません: {}", input.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && ImageFormat::from_path(p).is_ok())
        .collect();
    files.sort();
    Ok(files)
}

fn resize(img: DynamicImage, args: &Args) -> DynamicImage {
    match (args.width, args.height) {
        (None, None) => img,
        (Some(w), Some(h)) if args.exact => img.resize_exact(w, h, FilterType::Lanczos3),
        (w, h) => img.resize(
            w.unwrap_or(u32::MAX),
            h.unwrap_or(u32::MAX),
            FilterType::Lanczos3,
        ),
    }
}

/// 1 枚の画像を読み込み、リサイズして dst に保存する
fn convert(src: &Path, dst: &Path, args: &Args) -> Result<()> {
    let img = image::open(src).with_context(|| format!("開けません: {}", src.display()))?;
    let img = resize(img, args);

    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    match args.format {
        Format::Jpeg => {
            let out = BufWriter::new(File::create(dst)?);
            // JPEG はアルファ非対応のため RGB に変換
            JpegEncoder::new_with_quality(out, args.quality).encode_image(&img.to_rgb8())?;
        }
        Format::Png => img.save_with_format(dst, ImageFormat::Png)?,
        Format::Webp => img.save_with_format(dst, ImageFormat::WebP)?,
    }
    Ok(())
}

/// Rayon のスレッド数を設定する（0 なら CPU コア数）
pub fn init_thread_pool(jobs: usize) -> Result<()> {
    if jobs > 0 {
        rayon::ThreadPoolBuilder::new()
            .num_threads(jobs)
            .build_global()?;
    }
    Ok(())
}

/// 入力ファイルに対応する出力パスを決める
fn output_path(src: &Path, args: &Args) -> PathBuf {
    // 単一ファイル入力で、出力に拡張子があればそのファイル名として扱う
    if args.input.is_file() && args.output.extension().is_some() {
        return args.output.clone();
    }
    let stem = src.file_stem().unwrap_or_default();
    args.output.join(stem).with_extension(args.format.ext())
}

/// 全ファイルを並列に変換し、ファイルごとの結果を返す
pub fn convert_all(inputs: &[PathBuf], args: &Args) -> Vec<Result<()>> {
    inputs
        .par_iter()
        .map(|src| {
            convert(src, &output_path(src, args), args).with_context(|| src.display().to_string())
        })
        .collect()
}
