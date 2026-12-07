//! 音声の読み込みと変換

use std::io::{Read, Seek};
use std::process::Command;

use anyhow::{Context, Result, bail};

/// 16kHz・モノラル・16bit PCM の WAV を f32（-1.0 〜 1.0）に変換する
pub fn read_wav<R: Read + Seek>(reader: R) -> Result<Vec<f32>> {
    let mut reader = hound::WavReader::new(reader).context("WAV として読めません")?;
    let spec = reader.spec();
    if spec.channels != 1
        || spec.sample_rate != 16000
        || spec.bits_per_sample != 16
        || spec.sample_format != hound::SampleFormat::Int
    {
        bail!(
            "16kHz・モノラル・16bit PCM の WAV が必要です（入力: {}Hz {}ch {}bit）",
            spec.sample_rate,
            spec.channels,
            spec.bits_per_sample
        );
    }
    reader
        .samples::<i16>()
        .map(|s| s.map(|v| v as f32 / 32768.0).map_err(Into::into))
        .collect()
}

/// 任意の音声データを ffmpeg で 16kHz モノラル WAV にして読み込む
pub fn decode_with_ffmpeg(data: &[u8]) -> Result<Vec<f32>> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("input");
    let output = dir.path().join("output.wav");
    std::fs::write(&input, data)?;

    let result = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-y", "-i"])
        .arg(&input)
        .args(["-ar", "16000", "-ac", "1", "-c:a", "pcm_s16le"])
        .arg(&output)
        .output()
        .context("ffmpeg を実行できません（インストールされていますか？）")?;
    if !result.status.success() {
        bail!(
            "音声を変換できません: {}",
            String::from_utf8_lossy(&result.stderr).trim().lines().last().unwrap_or("")
        );
    }
    read_wav(std::io::BufReader::new(std::fs::File::open(&output)?))
}

/// 音声データを f32 サンプルにする（WAV はそのまま、それ以外は ffmpeg で変換）
pub fn decode_audio(data: &[u8]) -> Result<Vec<f32>> {
    match read_wav(std::io::Cursor::new(data)) {
        Ok(samples) => Ok(samples),
        Err(_) => decode_with_ffmpeg(data),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav_bytes(channels: u16, sample_rate: u32, samples: &[i16]) -> std::io::Cursor<Vec<u8>> {
        let mut buf = std::io::Cursor::new(Vec::new());
        let spec = hound::WavSpec {
            channels,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::new(&mut buf, spec).unwrap();
        for s in samples {
            w.write_sample(*s).unwrap();
        }
        w.finalize().unwrap();
        buf.set_position(0);
        buf
    }

    #[test]
    fn test_read_wav_ok() {
        let samples = read_wav(wav_bytes(1, 16000, &[i16::MAX])).unwrap();
        assert_eq!(samples.len(), 1);
        assert!((samples[0] - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_read_wav_rejects_other_format() {
        assert!(read_wav(wav_bytes(2, 44100, &[0, 0])).is_err());
        assert!(read_wav(wav_bytes(1, 44100, &[0])).is_err());
    }

    #[test]
    fn test_read_wav_rejects_non_wav() {
        assert!(read_wav(std::io::Cursor::new(b"not audio".to_vec())).is_err());
    }
}
