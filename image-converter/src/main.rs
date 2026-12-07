mod cli;
mod convert;

use std::time::Instant;

use anyhow::{bail, Result};
use clap::Parser;

use cli::Args;
use convert::{collect_inputs, convert_all, init_thread_pool};

fn main() -> Result<()> {
    let args = Args::parse();
    if args.exact && (args.width.is_none() || args.height.is_none()) {
        bail!("--exact には --width と --height の両方が必要です");
    }
    init_thread_pool(args.jobs)?;

    let inputs = collect_inputs(&args.input)?;
    if inputs.is_empty() {
        bail!("変換対象の画像がありません: {}", args.input.display());
    }

    let start = Instant::now();
    let results = convert_all(&inputs, &args);

    let mut failed = 0;
    for r in &results {
        if let Err(e) = r {
            failed += 1;
            eprintln!("失敗: {e:#}");
        }
    }
    println!(
        "{} 枚成功 / {} 枚失敗 ({:.2?})",
        results.len() - failed,
        failed,
        start.elapsed()
    );
    if failed > 0 {
        std::process::exit(1);
    }
    Ok(())
}
