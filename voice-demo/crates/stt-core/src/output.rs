//! 結果の表示用の整形（標準出力に出す文字列を作る）

use crate::stt::Transcript;

/// 秒を mm:ss.cs 形式にする
pub fn format_time(secs: f64) -> String {
    let centis = (secs * 100.0).round() as i64;
    let total = centis / 100;
    format!("{:02}:{:02}.{:02}", total / 60, total % 60, centis % 100)
}

/// 区間ごとに 1 行にした文字列を作る
pub fn render_text(transcript: &Transcript, timestamps: bool) -> String {
    transcript
        .segments
        .iter()
        .map(|seg| {
            if timestamps {
                format!("[{} - {}] {}", format_time(seg.start), format_time(seg.end), seg.text)
            } else {
                seg.text.clone()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// 計測値の表示（標準エラーに出す）
pub fn render_stats(transcript: &Transcript, load_secs: f64) -> String {
    format!(
        "---\n音声の長さ  : {:.2} 秒\nモデル読込  : {:.2} 秒\n推論時間    : {:.2} 秒\nRTF         : {:.3}（小さいほど高速）",
        transcript.audio_secs, load_secs, transcript.infer_secs, transcript.rtf
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stt::Segment;

    fn sample() -> Transcript {
        Transcript {
            text: "こんにちは今日は".to_string(),
            segments: vec![
                Segment { start: 0.0, end: 1.5, text: "こんにちは".to_string(), words: vec![] },
                Segment { start: 1.5, end: 61.25, text: "今日は".to_string(), words: vec![] },
            ],
            audio_secs: 61.25,
            infer_secs: 3.0,
            rtf: 3.0 / 61.25,
        }
    }

    #[test]
    fn test_format_time() {
        assert_eq!(format_time(0.0), "00:00.00");
        assert_eq!(format_time(1.5), "00:01.50");
        assert_eq!(format_time(61.25), "01:01.25");
    }

    #[test]
    fn test_render_text() {
        let t = sample();
        assert_eq!(render_text(&t, false), "こんにちは\n今日は");
        assert_eq!(
            render_text(&t, true),
            "[00:00.00 - 00:01.50] こんにちは\n[00:01.50 - 01:01.25] 今日は"
        );
    }

    #[test]
    fn test_render_stats() {
        let s = render_stats(&sample(), 0.2);
        assert!(s.contains("モデル読込  : 0.20 秒"));
        assert!(s.contains("RTF"));
    }
}
