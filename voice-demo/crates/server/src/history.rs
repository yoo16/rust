//! 履歴の保存（JSON Lines）。1行に1件の JSON を追記する
//!
//! 追記だけなので、途中で止まっても壊れるのは最後の1行だけ。読むときは、読めない行を飛ばす。

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// 履歴の1件。`kind` で種類を区別する（時刻 `at` は UNIX 秒）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    /// 音声認識（認識した文）
    Transcribe { at: u64, text: String, language: Option<String>, audio_secs: f64 },
    /// 音声合成（読み上げた文と、保存した WAV のファイル名）
    Say { at: u64, text: String, speaker: i64, file: String },
}

/// 現在の時刻（UNIX 秒）
pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub struct HistoryStore {
    path: PathBuf,
    /// 同時に書き込んで、行が混ざらないようにする
    lock: Mutex<()>,
}

impl HistoryStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into(), lock: Mutex::new(()) }
    }

    /// 1件を末尾に追記する（保存先のフォルダがなければ作る）
    pub fn append(&self, entry: &Entry) -> Result<()> {
        let mut line = serde_json::to_string(entry)?;
        line.push('\n');
        let _guard = self.lock.lock().map_err(|_| anyhow::anyhow!("履歴のロックが壊れています"))?;
        if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir).with_context(|| format!("履歴の保存先を作れません: {}", dir.display()))?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .with_context(|| format!("履歴を開けません: {}", self.path.display()))?;
        file.write_all(line.as_bytes()).context("履歴を書き込めません")
    }

    /// 新しい順に、最大 limit 件を返す。ファイルがなければ空。読めない行は飛ばす
    pub fn list(&self, limit: usize) -> Result<Vec<Entry>> {
        let _guard = self.lock.lock().map_err(|_| anyhow::anyhow!("履歴のロックが壊れています"))?;
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e).with_context(|| format!("履歴を読めません: {}", self.path.display())),
        };
        Ok(text.lines().rev().filter_map(|l| serde_json::from_str(l).ok()).take(limit).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(n: u64) -> Entry {
        Entry::Say { at: n, text: format!("文{n}"), speaker: 1, file: format!("say-{n}.wav") }
    }

    #[test]
    fn test_append_and_list_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let store = HistoryStore::new(dir.path().join("sub/history.jsonl")); // フォルダがなくても作る
        assert!(store.list(10).unwrap().is_empty(), "ファイルがなければ空");

        for n in 1..=3 {
            store.append(&say(n)).unwrap();
        }
        let list = store.list(10).unwrap();
        assert_eq!(list, vec![say(3), say(2), say(1)]);
        assert_eq!(store.list(2).unwrap(), vec![say(3), say(2)], "limit で件数を絞る");
    }

    #[test]
    fn test_one_json_per_line_with_kind() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.jsonl");
        let store = HistoryStore::new(&path);
        store.append(&say(1)).unwrap();
        store
            .append(&Entry::Transcribe { at: 2, text: "こんにちは".into(), language: None, audio_secs: 1.5 })
            .unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        let v: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!(v["kind"], "transcribe");
        assert_eq!(v["text"], "こんにちは");
    }

    #[test]
    fn test_broken_line_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.jsonl");
        let store = HistoryStore::new(&path);
        store.append(&say(1)).unwrap();
        // 書き込み途中で止まった行を再現する
        fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"{\"kind\":\"say\",\"at\":").unwrap();
        fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"\n").unwrap();
        store.append(&say(2)).unwrap();
        assert_eq!(store.list(10).unwrap(), vec![say(2), say(1)]);
    }

    #[test]
    fn test_concurrent_appends_keep_lines_intact() {
        let dir = tempfile::tempdir().unwrap();
        let store = std::sync::Arc::new(HistoryStore::new(dir.path().join("h.jsonl")));
        let handles: Vec<_> = (0..8)
            .map(|t| {
                let store = store.clone();
                std::thread::spawn(move || (0..25).for_each(|n| store.append(&say(t * 100 + n)).unwrap()))
            })
            .collect();
        handles.into_iter().for_each(|h| h.join().unwrap());
        assert_eq!(store.list(1000).unwrap().len(), 200, "全件が、壊れずに読める");
    }
}
