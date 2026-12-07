//! 発音練習の採点（英語）。お手本の文と、音声認識で聞き取れた単語を比べる
//!
//! 純粋な関数だけで、HTTP も音声認識も知らない。
//!
//! | 状態 | 意味 | 減点 |
//! | ---- | ---- | ---- |
//! | match | 合っている | 0 |
//! | shaky | 合っているが、認識の自信が低い（発音があいまいな可能性） | 0.5 |
//! | wrong | 別の単語に聞こえた | 1 |
//! | missing | 言っていない（抜けた） | 1 |
//! | extra | 余分な単語が入った | 1 |
//!
//! 点数 = 100 × (1 − 減点の合計 ÷ お手本の単語数)。0 未満は 0。
//!
//! > Whisper は言語モデルを持つので、多少あいまいな発音でも、正しい文に直して認識することがある。
//! > そのため、単語ごとの確信度（shaky）も見る。点数は、あくまで目安。

use serde::Serialize;

/// 聞き取れた1単語と、認識の確信度（0〜1。なければ None）
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    pub text: String,
    pub prob: Option<f32>,
}

impl Heard {
    pub fn new(text: &str, prob: f32) -> Self {
        Self { text: text.to_string(), prob: Some(prob) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Match,
    Shaky,
    Wrong,
    Missing,
    Extra,
}

impl Status {
    fn penalty(self) -> f64 {
        match self {
            Status::Match => 0.0,
            Status::Shaky => 0.5,
            Status::Wrong | Status::Missing | Status::Extra => 1.0,
        }
    }
}

/// 1単語ぶんの結果（お手本と聞き取りの対応）
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WordResult {
    /// お手本の単語（extra のときは None）
    pub reference: Option<String>,
    /// 聞き取れた単語（missing のときは None）
    pub heard: Option<String>,
    pub status: Status,
    pub prob: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Score {
    /// 0〜100
    pub percent: u32,
    /// お手本の単語数
    pub total: usize,
    pub matched: usize,
    pub shaky: usize,
    pub wrong: usize,
    pub missing: usize,
    pub extra: usize,
    pub words: Vec<WordResult>,
}

/// 小文字にして、英数字とアポストロフィ以外を区切りとして、単語に分ける（don't は1語）
pub fn normalize_words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace(['’', '‘'], "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|w| w.trim_matches('\'').to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

/// お手本と聞き取りを比べて採点する。shaky_below 未満の確信度は shaky
pub fn score(reference: &str, heard: &[Heard], shaky_below: f32) -> Score {
    let reference = normalize_words(reference);
    // 聞き取りも同じ規則で正規化する（1語が複数語に分かれたら、確信度を引き継ぐ）
    let heard: Vec<Heard> = heard
        .iter()
        .flat_map(|h| normalize_words(&h.text).into_iter().map(move |w| Heard { text: w, prob: h.prob }))
        .collect();

    let (n, m) = (reference.len(), heard.len());
    // 編集距離の表（dp[i][j] = お手本の i 語と、聞き取りの j 語の距離）
    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in dp.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=m {
        dp[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(reference[i - 1] != heard[j - 1].text);
            dp[i][j] = (dp[i - 1][j - 1] + cost).min(dp[i - 1][j] + 1).min(dp[i][j - 1] + 1);
        }
    }

    // 後ろからたどって、対応を作る（同じ距離なら、一致・置換を優先）
    let mut words = Vec::new();
    let (mut i, mut j) = (n, m);
    while i > 0 || j > 0 {
        if i > 0 && j > 0 {
            let same = reference[i - 1] == heard[j - 1].text;
            if dp[i][j] == dp[i - 1][j - 1] + usize::from(!same) {
                let h = &heard[j - 1];
                let status = match (same, h.prob) {
                    (false, _) => Status::Wrong,
                    (true, Some(p)) if p < shaky_below => Status::Shaky,
                    (true, _) => Status::Match,
                };
                words.push(WordResult {
                    reference: Some(reference[i - 1].clone()),
                    heard: Some(h.text.clone()),
                    status,
                    prob: h.prob,
                });
                i -= 1;
                j -= 1;
                continue;
            }
        }
        if i > 0 && dp[i][j] == dp[i - 1][j] + 1 {
            words.push(WordResult { reference: Some(reference[i - 1].clone()), heard: None, status: Status::Missing, prob: None });
            i -= 1;
        } else {
            let h = &heard[j - 1];
            words.push(WordResult { reference: None, heard: Some(h.text.clone()), status: Status::Extra, prob: h.prob });
            j -= 1;
        }
    }
    words.reverse();

    let count = |s: Status| words.iter().filter(|w| w.status == s).count();
    let penalty: f64 = words.iter().map(|w| w.status.penalty()).sum();
    let percent = if n == 0 { 0 } else { (100.0 * (1.0 - penalty / n as f64)).clamp(0.0, 100.0).round() as u32 };
    Score {
        percent,
        total: n,
        matched: count(Status::Match),
        shaky: count(Status::Shaky),
        wrong: count(Status::Wrong),
        missing: count(Status::Missing),
        extra: count(Status::Extra),
        words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(text: &str) -> Vec<Heard> {
        text.split_whitespace().map(|w| Heard::new(w, 0.95)).collect()
    }
    fn statuses(s: &Score) -> Vec<Status> {
        s.words.iter().map(|w| w.status).collect()
    }

    #[test]
    fn test_normalize_words() {
        assert_eq!(normalize_words("Hello, World!"), vec!["hello", "world"]);
        assert_eq!(normalize_words("I don't know."), vec!["i", "don't", "know"]);
        assert_eq!(normalize_words("It’s a well-known 'fact'."), vec!["it's", "a", "well", "known", "fact"]);
        assert!(normalize_words("  ... ").is_empty());
    }

    #[test]
    fn test_perfect() {
        let s = score("I like apples.", &heard("I like apples"), 0.5);
        assert_eq!(s.percent, 100);
        assert_eq!((s.total, s.matched), (3, 3));
        assert_eq!(statuses(&s), vec![Status::Match; 3]);
    }

    #[test]
    fn test_wrong_word() {
        let s = score("I like apples", &heard("I light apples"), 0.5);
        assert_eq!(statuses(&s), vec![Status::Match, Status::Wrong, Status::Match]);
        assert_eq!(s.words[1].reference.as_deref(), Some("like"));
        assert_eq!(s.words[1].heard.as_deref(), Some("light"));
        assert_eq!(s.percent, 67);
    }

    #[test]
    fn test_missing_and_extra() {
        let s = score("I really like apples", &heard("I like apples"), 0.5);
        assert_eq!(statuses(&s), vec![Status::Match, Status::Missing, Status::Match, Status::Match]);
        assert_eq!((s.missing, s.percent), (1, 75));

        let s = score("I like apples", &heard("I really like apples"), 0.5);
        assert_eq!(statuses(&s), vec![Status::Match, Status::Extra, Status::Match, Status::Match]);
        assert_eq!(s.extra, 1);
        assert_eq!(s.words[1].reference, None);
    }

    #[test]
    fn test_shaky_when_confidence_is_low() {
        let h = vec![Heard::new("I", 0.9), Heard::new("like", 0.3), Heard::new("apples", 0.8)];
        let s = score("I like apples", &h, 0.5);
        assert_eq!(statuses(&s), vec![Status::Match, Status::Shaky, Status::Match]);
        assert_eq!(s.words[1].prob, Some(0.3));
        assert_eq!(s.percent, 83, "shaky は半分だけ減点");
        // 確信度がなければ、shaky にはしない
        let h = vec![Heard { text: "like".into(), prob: None }];
        assert_eq!(score("like", &h, 0.5).words[0].status, Status::Match);
    }

    #[test]
    fn test_case_and_punctuation_are_ignored() {
        let s = score("Hello, World!", &[Heard::new("hello", 0.9), Heard::new("WORLD.", 0.9)], 0.5);
        assert_eq!(s.percent, 100);
    }

    #[test]
    fn test_nothing_heard_and_empty_reference() {
        let s = score("good morning", &[], 0.5);
        assert_eq!((s.percent, s.missing), (0, 2));
        assert_eq!(statuses(&s), vec![Status::Missing; 2]);

        let s = score("", &heard("hello"), 0.5);
        assert_eq!((s.percent, s.total, s.extra), (0, 0, 1));
    }

    #[test]
    fn test_percent_never_below_zero() {
        let s = score("a", &heard("x y z w"), 0.5);
        assert_eq!(s.percent, 0);
    }

    #[test]
    fn test_alignment_finds_best_match_around_a_gap() {
        // 途中の1語が抜けても、後ろの単語は正しく対応づく
        let s = score("the quick brown fox jumps", &heard("the brown fox jumps"), 0.5);
        assert_eq!((s.matched, s.missing, s.wrong), (4, 1, 0));
        assert_eq!(s.words[1].status, Status::Missing);
        assert_eq!(s.words[1].reference.as_deref(), Some("quick"));
    }
}
