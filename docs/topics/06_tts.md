## 音声合成（TTS）を作る

### 作るもの

テキストを送ると、**音声（WAV）にして返してくれる**エンジンを、`Rust` から呼ぶコマンドです。第5章の `STT`（音声から文字）と、逆向きの変換です。

| 項目 | 内容 |
| ---- | ---- |
| 入力 | 読み上げるテキスト、声のID |
| 出力 | WAV ファイル |
| 実装 | Rust の CLI（reqwest で HTTP を呼ぶ） |
| エンジン | AivisSpeech、VOICEVOX（別プロセスで動く） |

---

### 自分で作らない理由

音声合成のモデルは、**日本語の読みの推定**（漢字をどう読むか、アクセントはどこか）が難しく、自作は大変です。そこで、音声を作る部分は**エンジン**に任せ、`Rust` は呼び出しと保存を担当します。

| 担当 | 内容 |
| ---- | ---- |
| エンジン | 読みの推定、アクセント、音声の生成 |
| Rust | 設定の読み込み、API の呼び出し、WAV の保存 |

> 第5章の `whisper-rs` は、モデルを `Rust` のプログラムの中で動かしました。TTS は、**別のプロセスに HTTP で依頼する**形です。

### 使えるエンジン

AivisSpeech と VOICEVOX は、**同じ形の API**を持ちます。接続先を変えるだけで、同じコードが両方で動きます。

| エンジン | 特徴 | 既定のポート |
| ---- | ---- | ---- |
| AivisSpeech | 感情や抑揚が自然な読み上げ | 10101 |
| VOICEVOX | 声の種類が多く、定番 | 50021 |

> 声（モデル）ごとに、商用利用や配布の条件が違います。音声を公開する前に、規約を確認してください。

---

## 合成の手順

### 2回の API 呼び出し

音声の合成は、エンジンの `API` を**2回**呼びます。

<img src="/storage/teaching_material/tts_flow.svg" width="700">

1. `POST /audio_query` に、テキストと声のIDを送ります。読みやアクセントの情報（`JSON`）が返ります。
2. 返ってきた `JSON` の、速さや高さなどを書き換えます。
3. `POST /synthesis` に、その `JSON` を送ります。`WAV` の音声データが返ります。

| API | 送るもの | 返るもの |
| ---- | ---- | ---- |
| /speakers（GET） | なし | 話者と、声のスタイルのID |
| /audio_query（POST） | text、speaker | 読み・アクセント・抑揚（JSON） |
| /synthesis（POST） | speaker と、audio_query の JSON | WAV |

> 手順2が挟まるので、**話す速さや声の高さを、コードから自由に変えられます**。

### 声のIDを調べる

声のIDは、エンジンごと、声ごとに違います。まず `/speakers` で一覧を取得します。

```bash
cargo run -- speakers
```

```txt
まお
     888753760  ノーマル
     888753761  ふつー
     888753762  あまあま
```

> 表示されたIDを、`config.toml` の `speaker` か、`-s` で指定します。

---

## 設定ファイル

接続先と声は、コードに書かず、`config.toml` に書きます。第5章と同じ考え方です。

```toml
[tts]
out_dir = "output"   # 画面から合成した音声の保存先

[tts.engine]
base_url = "http://127.0.0.1:10101"
timeout_secs = 60

[tts.voice]
speaker = 888753760
speed = 1.0
pitch = 0.0
intonation = 1.0
volume = 1.0
```

| 項目 | 内容 |
| ---- | ---- |
| out_dir | 画面から合成した音声の保存先（同名があれば連番を付ける） |
| base_url | エンジンのアドレス。VOICEVOX ならポートを 50021 にする |
| timeout_secs | 通信の待ち時間 |
| speaker | 声のID（speakers で調べる） |
| speed | 話す速さ（1.0 が標準） |
| pitch | 声の高さ |
| intonation | 抑揚 |
| volume | 音量 |

- 優先順位は、**コマンドライン、設定ファイル、既定値**の順です。
- 書かなかった項目は、既定値になります。
- 項目名を書き間違えると、起動時にエラーになります（`deny_unknown_fields`）。

---

## 実装する

### 構成

通信、手順、入口を、ファイルで分けます。

| ファイル | 役割 |
| ---- | ---- |
| crates/tts-core/src/config.rs | 設定（[tts] セクション）の型と検証 |
| crates/tts-core/src/client.rs | エンジンの API を呼ぶ（HTTP だけ） |
| crates/tts-core/src/tts.rs | 合成の手順と、差し替え口（trait） |
| crates/server/src/main.rs | 入口（引数の処理だけ） |

> `client.rs` は HTTP だけ、`tts.rs` は手順だけを知っています。**エンジンの仕様が変わっても、直すのは `client.rs` だけ**です。`tts-core` は、HTTP サーバーも画面も知らないので、CLI とサーバーの両方から使えます。

### API を呼ぶ

`reqwest` の非同期（`async`）版を使います。CLI は1回ずつ順番に処理しますが、Web サーバーからも同じコードを呼ぶので、サーバーを止めない非同期にそろえます。

```rust
pub async fn audio_query(&self, text: &str, speaker: i64) -> Result<Value> {
    let res = self
        .http
        .post(self.url("/audio_query"))
        .query(&[("text", text), ("speaker", &speaker.to_string())])
        .send()
        .await
        .map_err(|e| self.describe(e))?;
    if !res.status().is_success() {
        bail!("audio_query に失敗しました（HTTP {}）", res.status());
    }
    res.json().await.context("audio_query の応答を読み取れません")
}
```

| 要素 | 内容 |
| ---- | ---- |
| .query() | URL のクエリを組み立てる（日本語は自動でエンコード） |
| Value | 中身の構造を決めず、JSON をそのまま扱う型（serde_json） |
| describe | 接続できないとき、起動とポートの確認を案内する |

> `audio_query` の `JSON` は、項目が多く、エンジンで変わることもあります。**構造体にせず `Value` のまま**扱うと、使う項目だけを書き換えて、他は変えずに送り返せます。

### 話し方を反映する

返ってきた `JSON` のうち、速さなどの4項目だけを書き換えます。

```rust
pub fn apply_voice(query: &mut Value, voice: &VoiceConfig) {
    query["speedScale"] = voice.speed.into();
    query["pitchScale"] = voice.pitch.into();
    query["intonationScale"] = voice.intonation.into();
    query["volumeScale"] = voice.volume.into();
}
```

### 手順をまとめる

```rust
pub async fn synthesize_as(client: &Client, voice: &VoiceConfig, text: &str, speaker: i64) -> Result<Vec<u8>> {
    if text.trim().is_empty() {
        bail!("テキストが空です");
    }
    let mut query = client.audio_query(text, speaker).await?;
    apply_voice(&mut query, voice);
    client.synthesis(&query, speaker).await
}
```

| 要素 | 内容 |
| ---- | ---- |
| 空のテキスト | 通信の前にエラーにする |
| 声のID | 未指定なら、通信の前にエラーにする |
| 戻り値 | WAV のバイト列（保存は呼び出す側が担当） |

CLI は、設定の `speaker` を使う `synthesize()` から、この関数を呼びます。画面からは、選んだ声のIDを渡します。

### 差し替え口（trait）

サーバーは、エンジンの `Client` を直接使わず、`Synthesizer` という `trait` だけを知っています。

```rust
#[async_trait]
pub trait Synthesizer: Send + Sync {
    async fn speakers(&self) -> Result<Vec<Speaker>>;
    async fn synthesize(&self, text: &str, speaker: i64) -> Result<Vec<u8>>;
}
```

| 実装 | 用途 |
| ---- | ---- |
| EngineSynthesizer | 本物のエンジンを呼ぶ |
| テスト用の偽物 | エンジンなしで、サーバーの動きを確かめる |

---

## 動かす

### 使い方

エンジンを起動した状態で、次のコマンドを実行します。

```bash
# 声のIDを調べる
cargo run -- speakers

# 音声を作る
cargo run -- say "こんにちは。今日は、ラストで音声合成を試します。" -s 888753760 -o hello.wav

# 話す速さを変える
cargo run -- say "少し速く話します" --speed 1.3
```

```txt
保存しました: hello.wav（4.37 秒）
```

| オプション | 内容 |
| ---- | ---- |
| --config | 設定ファイル（省略時は config.toml） |
| --base-url | エンジンのアドレス（設定より優先） |
| -s, --speaker | 声のID |
| --speed | 話す速さ |
| -o, --output | 出力する WAV（既定 out.wav） |

### 別のパソコンのエンジンを使う

エンジンは、Windows など、別のパソコンで動かしてもかまいません。`--base-url` に、そのパソコンのアドレスを指定します。

```bash
cargo run -- speakers --base-url http://192.168.1.51:10101
```

| 注意 | 内容 |
| ---- | ---- |
| 待ち受け | エンジン側が、他のパソコンからの接続を許可している必要がある |
| ファイアウォール | そのポートを許可する |
| 認証 | API に認証はないため、自宅などの信頼できるネットワークだけで使う |

### エラーのとき

| 症状 | 原因と対処 |
| ---- | ---- |
| エンジンに接続できません | エンジンの起動、base_url のポート、ファイアウォールを確認 |
| 声のIDが未指定です | speakers で調べ、speaker か -s で指定 |
| synthesis に失敗（404） | 声のIDが存在しない。speakers で確認 |
| テキストが空です | 読み上げる文を指定 |

---

## STTとつなぐ

### 往復して確かめる

第5章の `STT` に、この章で作った音声を入力すると、**音声から文字、文字から音声**の往復で、読み上げの結果を確かめられます。

```bash
# 1. テキストから音声を作る（第6章）
cargo run -- say "こんにちは。今日は、ラストで音声合成を試します。" -s 888753760 -o hello.wav

# 2. 音声から文字を起こす（第5章）。TTS の出力は 44.1kHz なので --convert が必要
cargo run --release -- transcribe hello.wav --convert --no-timestamps
```

```txt
こんにちは。今日はラストで音声合成を試します。
```

| 項目 | 内容 |
| ---- | ---- |
| 元の文 | こんにちは。今日は、ラストで音声合成を試します。 |
| 文字起こし | こんにちは。今日はラストで音声合成を試します。 |
| 違い | 読点（、）の有無のみ |

> 文字起こしが元の文と合えば、「読み」や「発音」が聞き取れる形になっている目安になります。ただし、**人の耳での確認の代わりにはなりません**。

> TTS の出力は 44.1kHz の WAV です。第5章の CLI は 16kHz が必要なので、`--convert`（`ffmpeg`）で変換します。

> ブラウザでは、`/talk.html` で同じ往復を試せます。マイクで話すと、文字にして、選んだ声で読み上げ直します。

### 演習

| 課題 | 内容 |
| ---- | ---- |
| 声を変える | speakers で別のスタイルを選び、聞き比べる |
| 速さを変える | --speed を 0.8、1.0、1.5 にして、聞き比べる |
| 複数の文 | 文のリストを順に合成し、番号付きのファイルで保存する |
| エンジンの切り替え | VOICEVOX を起動し、base_url のポートだけを変えて動かす |
| 往復の評価 | 複数の文を往復し、元の文との違いを数える |

---

## まとめ

| 項目 | 内容 |
| ---- | ---- |
| TTS | 文字から音声への変換 |
| エンジン | 音声の生成を担当（AivisSpeech、VOICEVOX） |
| Rust の役割 | 設定の読み込み、API の呼び出し、WAV の保存 |
| 2回の呼び出し | audio_query で読みを作り、synthesis で音声を作る |
| 話し方の変更 | audio_query の JSON を書き換えてから送る |
| 設定ファイル | 接続先と声を config.toml に分離 |
| client と tts の分離 | HTTP の細部と、手順を別のファイルにする |
| STT との往復 | 音声から文字、文字から音声で、結果を確かめる |
