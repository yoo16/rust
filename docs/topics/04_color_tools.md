## 色のツールを作る

この章では、`wasm` プロジェクトに、Web デザインで役立つ**3つの色のツール**を作ります。計算は `Rust`、画面は `JavaScript` が担当します。

| 区分 | 内容 |
| ---- | ---- |
| 全体像 | 3つのツールと、共通する部品 |
| コントラスト比チェッカー | 文字色と背景色の読みやすさを数値で判定 |
| 配色ジェネレーター | 基準色から、調和した色の組み合わせを作成 |
| グラデーション | 2色の間を補間して、なめらかな色の並びを作成 |
| 画面と動作確認 | 3つのデモを1つのページにまとめて確認 |

---

## 全体像

### 作るもの

| ツール | 入力 | 出力 | 公開する関数 |
| ---- | ---- | ---- | ---- |
| コントラスト比チェッカー | 文字色、背景色 | 比率と判定（AAA、AA、AA Large、Fail） | contrast_ratio、wcag_level |
| 配色ジェネレーター | 基準色、配色の種類 | 色コードの配列 | palette |
| グラデーション | 開始色、終了色、色数、計算方法 | 色コードの配列 | gradient |

3つとも、**計算は Rust、画面の更新は JavaScript** という役割分担です。

### 共通する部品

3つのツールは、色コード（#RRGGBB）を数値に変換する関数 `parse_hex` を共用します。章の順に読むと、**作った関数を次のツールで再利用する流れ**を体験できます。

<img src="/storage/teaching_material/color_tools_overview.svg" width="600">

| 共通の部品 | 使うツール |
| ---- | ---- |
| parse_hex（色コードを数値に変換） | 3つすべて |
| srgb_to_linear（光の強さに変換） | コントラスト比、グラデーション |
| contrast_ratio（コントラスト比） | 配色の画面（文字色の選択） |

> 公開する関数には `#[wasm_bindgen]` を付けます。`parse_hex` のような**内部関数には付けず、JavaScript には公開しません**。

### ファイル構成

```txt
wasm/
├── Cargo.toml
├── package.json
├── src/
│   └── lib.rs        # 3つのツールの計算
└── public/
    ├── index.html    # 3つのデモの画面
    └── js/app.js     # Rust の関数を呼び出す
```

## コントラスト比チェッカー

### コントラスト比とは

文字色と背景色の**明るさの差を表す数値**で、`1:1`（差なし）から `21:1`（黒と白）までの値をとります。

`WCAG`（Web アクセシビリティの国際ガイドライン）では、比率に応じて基準が決まっています。

| 判定 | 比率 | 目安 |
| ---- | ---- | ---- |
| AAA | 7.0 以上 | 最も高い基準 |
| AA | 4.5 以上 | 通常の文字の推奨基準 |
| AA Large | 3.0 以上 | 大きな文字のみ可 |
| Fail | 3.0 未満 | 基準を満たさない |

> 大きな文字とは、おおむね 24px 以上、または太字 19px 以上です。

### 計算の流れ

<img src="/storage/teaching_material/contrast_flow.svg" width="600">

1. 色コードを `R`、`G`、`B` の数値に変換する
2. 各色から相対輝度（明るさ）を求める
3. 明るい方と暗い方の比を計算する
4. 比率から判定を決める

### 色コードの変換（共通）

`#RRGGBB` と短縮形の `#RGB` を、数値の組に変換します。

```rust
fn parse_hex(color: &str) -> Result<(u8, u8, u8), String> {
    let hex = color.trim().trim_start_matches('#');
    let full = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => hex.to_string(),
        _ => return Err(format!("色コードの形式が正しくありません: {}", color)),
    };
    let value = u32::from_str_radix(&full, 16)
        .map_err(|_| format!("色コードの形式が正しくありません: {}", color))?;
    Ok(((value >> 16) as u8, (value >> 8) as u8, value as u8))
}
```

| 要素 | 内容 |
| ---- | ---- |
| Result | 成功（Ok）か失敗（Err）を表す型 |
| match | 文字数に応じた分岐 |
| from_str_radix | 16進数の文字列を数値へ変換 |
| ? | 失敗なら、その場で Err を返す |
| >> と as u8 | ビットをずらして R、G、B を取り出す |

> `parse_hex` には `#[wasm_bindgen]` を付けていません。**JavaScript に公開しない内部関数**だからです。

### 相対輝度の計算

人の目は緑を明るく、青を暗く感じます。そのため、色ごとに重みを付けて計算します。

```rust
fn luminance((r, g, b): (u8, u8, u8)) -> f64 {
    let linear = |c: u8| {
        let c = c as f64 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}
```

| 要素 | 内容 |
| ---- | ---- |
| linear | 0〜255 を 0.0〜1.0 の明るさに補正するクロージャ |
| powf(2.4) | 累乗の計算 |
| 0.7152 | 緑の重み（最も大きい） |

### Wasmに公開する関数

```rust
#[wasm_bindgen]
pub fn contrast_ratio(fg: &str, bg: &str) -> Result<f64, String> {
    let l1 = luminance(parse_hex(fg)?);
    let l2 = luminance(parse_hex(bg)?);
    let (light, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    Ok((light + 0.05) / (dark + 0.05))
}

#[wasm_bindgen]
pub fn wcag_level(ratio: f64) -> String {
    if ratio >= 7.0 {
        "AAA"
    } else if ratio >= 4.5 {
        "AA"
    } else if ratio >= 3.0 {
        "AA Large"
    } else {
        "Fail"
    }
    .to_string()
}
```

**戻り値が `Result` の関数は、`JavaScript` では「成功なら値を返し、失敗なら例外を投げる関数」になります。**

| Rust | JavaScript |
| ---- | ---- |
| Ok(値) | 値が返る |
| Err(文字列) | 例外として throw される |

### テスト

```rust
#[test]
fn test_contrast_black_white() {
    let ratio = contrast_ratio("#000000", "#ffffff").unwrap();
    assert!((ratio - 21.0).abs() < 0.01);
}

#[test]
fn test_invalid_color() {
    assert!(contrast_ratio("red", "#fff").is_err());
}
```

> 小数の計算は誤差が出るため、`assert_eq!` ではなく、差が十分小さいかで確認します。


## 配色ジェネレーター

`parse_hex` を再利用し、色を扱いやすい `HSL` に変換して計算します。

### HSLとは

`HSL` は、色を**色相・彩度・明度**の3つで表す方法です。`RGB` より、色の関係を計算しやすい特徴があります。

| 要素 | 範囲 | 内容 |
| ---- | ---- | ---- |
| 色相（H） | 0〜360 | 色の種類（赤 0、緑 120、青 240） |
| 彩度（S） | 0〜1 | 鮮やかさ |
| 明度（L） | 0〜1 | 明るさ |

色相は円になっているため、角度を足すだけで別の色になります。

### 配色の種類

| 種類 | 作り方 | 印象 |
| ---- | ---- | ---- |
| 類似色 | 色相を ±30°、±60° ずらす | なじみやすい |
| 補色 | 色相を 180° 回す | 強く目立つ |
| トライアド | 色相を 120° ずつ回す | バランスがよい |
| 明度の段階 | 明るさだけを変える | 統一感がある |

### 処理の流れ

<img src="/storage/teaching_material/palette_flow.svg" width="600">

1. 基準色を RGB の数値にする（`parse_hex`）
2. RGB を HSL に変換する
3. 配色の種類に応じて、色相や明度を変える
4. HSL を色コードに戻す

### RGBからHSLへの変換

```rust
fn rgb_to_hsl((r, g, b): (u8, u8, u8)) -> (f64, f64, f64) {
    let (r, g, b) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);  // 灰色は色相なし
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}
```

| 要素 | 内容 |
| ---- | ---- |
| (r, g, b): (u8, u8, u8) | タプルを引数の位置で分解 |
| max、min | f64 の大小比較（メソッドで呼ぶ） |
| return | 関数の途中で値を返す |
| rem_euclid | 負の値も 0 以上に収める余り |

> `f64` は `max(a, b)` の関数ではなく、`a.max(b)` のメソッドで比較します。

### HSLから色コードへの変換

```rust
fn hsl_to_hex(h: f64, s: f64, l: f64) -> String {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to_u8 = |v: f64| ((v + m) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", to_u8(r), to_u8(g), to_u8(b))
}
```

| 要素 | 内容 |
| ---- | ---- |
| rem_euclid(360.0) | 色相を 0〜360 に収める（-30 は 330） |
| clamp(0.0, 1.0) | 範囲外の値を端に揃える |
| match | 色相を 60° ごとの区間で分岐 |
| {:02x} | 2桁の16進数（足りない桁は 0 埋め） |

### 公開する関数

```rust
#[wasm_bindgen]
pub fn palette(base: &str, scheme: &str) -> Result<Vec<String>, String> {
    let (h, s, l) = rgb_to_hsl(parse_hex(base)?);
    let colors = match scheme {
        "complementary" => vec![
            (h, s, l),
            (h, s, l + 0.25),
            (h + 180.0, s, l),
            (h + 180.0, s, l + 0.25),
        ],
        "analogous" => vec![
            (h - 60.0, s, l), (h - 30.0, s, l), (h, s, l),
            (h + 30.0, s, l), (h + 60.0, s, l),
        ],
        "triadic" => vec![(h, s, l), (h + 120.0, s, l), (h + 240.0, s, l)],
        "shades" => [0.9, 0.7, 0.5, 0.3, 0.1]
            .iter()
            .map(|&light| (h, s, light))
            .collect(),
        _ => return Err(format!("配色の種類が正しくありません: {}", scheme)),
    };
    Ok(colors.into_iter().map(|(h, s, l)| hsl_to_hex(h, s, l)).collect())
}
```

| 要素 | 内容 |
| ---- | ---- |
| Vec<String> | 文字列の配列（JavaScript では string の配列） |
| match scheme | 文字列で処理を切り替える |
| _ | 上のどれにも当てはまらない場合 |
| iter().map().collect() | 配列を変換して、新しい配列にする |

**`Vec<String>` を返す関数は、`JavaScript` から見ると文字列の配列を返す関数になります。**

> 補色の `l + 0.25` は、明るい色を足して色数を増やすためです。範囲外の値は `hsl_to_hex` の `clamp` が収めます。

### テスト

赤（#ff0000）は変換結果が分かりやすいため、テストに向いています。

```rust
#[test]
fn test_palette_complementary() {
    let colors = palette("#ff0000", "complementary").unwrap();
    assert_eq!(colors[0], "#ff0000");
    assert_eq!(colors[2], "#00ffff");  // 赤の補色はシアン
}

#[test]
fn test_palette_triadic() {
    let colors = palette("#ff0000", "triadic").unwrap();
    assert_eq!(colors, vec!["#ff0000", "#00ff00", "#0000ff"]);
}
```


## グラデーション

`parse_hex` と、コントラスト比で使った光の強さの変換を再利用します。

### 補間とは

2つの値の間を、**一定の割合で埋めていく計算**です。割合 `t` を 0.0 から 1.0 まで動かすと、開始から終了までの値が得られます。

```txt
値 = 開始 + (終了 - 開始) × t
```

| t | 位置 |
| ---- | ---- |
| 0.0 | 開始色そのもの |
| 0.5 | ちょうど真ん中 |
| 1.0 | 終了色そのもの |

色は `R`、`G`、`B` の3つの数値なので、**チャンネルごとに同じ計算**をします。

### 計算方法による違い

色コードの数値は、光の強さに比例していません。そのため、数値のまま補間する方法と、光の強さに直してから補間する方法で、**中間の色が変わります**。

| mode | 計算方法 | 特徴 |
| ---- | ---- | ---- |
| srgb | 色コードの数値をそのまま補間 | 中間が暗くにごりやすい |
| linear | 光の強さに直して補間し、戻す | 中間が明るく自然 |

青（#2563eb）から黄（#facc15）を、5色で作った結果です。

| 位置 | srgb | linear |
| ---- | ---- | ---- |
| 1色目 | #2563eb | #2563eb |
| 2色目 | #5a7db5 | #8a88cf |
| 3色目 | #909880 | #b9a3ad |
| 4色目 | #c5b24a | #ddb97f |
| 5色目 | #facc15 | #facc15 |

> 黒から白の真ん中は、`srgb` では #808080、`linear` では #bcbcbc になります。

### 処理の流れ

<img src="/storage/teaching_material/gradient_flow.svg" width="600">

1. 色コードを数値に変換する（`parse_hex`）
2. `linear` の場合は、光の強さに変換する
3. チャンネルごとに補間する
4. `linear` の場合は、元の表現に戻す
5. 色コードの文字列にする

### 光の強さへの変換

コントラスト比チェッカーで使った計算を、関数として取り出して共用します。

```rust
// sRGB（0.0-1.0）を光の強さ（0.0-1.0）に変換
fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

// 光の強さ（0.0-1.0）を sRGB（0.0-1.0）に戻す
fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}
```

| 関数 | 用途 |
| ---- | ---- |
| srgb_to_linear | 補間の前、コントラスト比の計算 |
| linear_to_srgb | 補間のあと、元の表現に戻す |

> 計算を関数に取り出すことを**リファクタリング**と呼びます。`luminance` も、この関数を使うように書き換えましたが、`cargo test` の結果は変わりません。

### 公開する関数

```rust
#[wasm_bindgen]
pub fn gradient(from: &str, to: &str, steps: u32, mode: &str) -> Result<Vec<String>, String> {
    if !(2..=100).contains(&steps) {
        return Err(format!("steps は 2 から 100 の範囲で指定してください: {}", steps));
    }
    let linear = match mode {
        "srgb" => false,
        "linear" => true,
        _ => return Err(format!("mode が正しくありません: {}", mode)),
    };
    let a = parse_hex(from)?;
    let b = parse_hex(to)?;

    // 1チャンネル分を補間（t: 0.0 〜 1.0）
    let mix = |x: u8, y: u8, t: f64| -> u8 {
        let (x, y) = (x as f64 / 255.0, y as f64 / 255.0);
        let v = if linear {
            let (x, y) = (srgb_to_linear(x), srgb_to_linear(y));
            linear_to_srgb(x + (y - x) * t)
        } else {
            x + (y - x) * t
        };
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    };

    Ok((0..steps)
        .map(|i| {
            let t = i as f64 / (steps - 1) as f64;
            format!("#{:02x}{:02x}{:02x}", mix(a.0, b.0, t), mix(a.1, b.1, t), mix(a.2, b.2, t))
        })
        .collect())
}
```

| 要素 | 内容 |
| ---- | ---- |
| u32 | 0 以上の整数（負の値は受け取れない） |
| (2..=100).contains(&steps) | 範囲内かどうかの判定 |
| クロージャ mix | 外の変数 linear を使える関数 |
| (0..steps).map().collect() | 0 から順に処理し、配列にまとめる |
| a.0、a.1、a.2 | タプルの要素（R、G、B） |

> `steps - 1` で割るのは、最後の色で `t` がちょうど 1.0 になるようにするためです。範囲の検証をしないと、`steps` が 1 のとき 0 で割ってしまいます。

### テスト

```rust
#[test]
fn test_gradient_ends() {
    let g = gradient("#000000", "#ffffff", 3, "srgb").unwrap();
    assert_eq!(g, vec!["#000000", "#808080", "#ffffff"]);
}

#[test]
fn test_gradient_linear_is_lighter() {
    let s = gradient("#000000", "#ffffff", 3, "srgb").unwrap();
    let l = gradient("#000000", "#ffffff", 3, "linear").unwrap();
    assert!(parse_hex(&l[1]).unwrap().0 > parse_hex(&s[1]).unwrap().0);
}

#[test]
fn test_gradient_invalid() {
    assert!(gradient("#000", "#fff", 1, "srgb").is_err());
    assert!(gradient("#000", "#fff", 5, "lab").is_err());
}
```

| テスト | 確認内容 |
| ---- | ---- |
| ends | 両端の色と、真ん中の色 |
| linear_is_lighter | linear の方が中間が明るい |
| invalid | 範囲外の色数と、未対応の mode |


## 画面の実装

3つのデモは、1つのページ（`index.html`）に並べます。`app.js` では、使う関数をまとめて読み込みます。

```javascript
import init, { contrast_ratio, wcag_level, palette, gradient } from "../pkg/rust_samples.js";

await init();
```

どのツールも、**入力が変わるたびに Rust の関数を呼び、結果を画面に反映する**という同じ形です。

### コントラスト比チェッカー

`index.html` に、色を選ぶ `<input type="color">` を2つ追加します。

```html
<input type="color" id="fg-color" value="#333333">
<input type="color" id="bg-color" value="#ffffff">
<div id="contrast-preview">サンプルテキスト Sample</div>
<p id="contrast-result"></p>
```

`app.js` で、色が変わるたびに `Rust` の関数を呼び出します。

```javascript
function updateContrast() {
    preview.style.color = fgInput.value;
    preview.style.backgroundColor = bgInput.value;
    try {
        const ratio = contrast_ratio(fgInput.value, bgInput.value);
        contrastResult.innerText = `${ratio.toFixed(2)} : 1（${wcag_level(ratio)}）`;
    } catch (e) {
        contrastResult.innerText = e;
    }
}

fgInput.addEventListener('input', updateContrast);
bgInput.addEventListener('input', updateContrast);
```

`input` イベントは、色を動かしている間も発生します。そのため、**結果がリアルタイムに更新されます**。


### 配色ジェネレーター

配列を受け取り、色の数だけ `button` を作ります。文字が読めるように、**文字色はコントラスト比チェッカーの `contrast_ratio` で白と黒のうち読みやすい方**を選びます。

```javascript
function updatePalette() {
    paletteResult.innerHTML = '';
    const colors = palette(baseInput.value, schemeSelect.value);
    colors.forEach((color) => {
        const swatch = document.createElement('button');
        swatch.style.backgroundColor = color;
        swatch.style.color = contrast_ratio('#ffffff', color) >= contrast_ratio('#000000', color)
            ? '#ffffff' : '#000000';
        swatch.textContent = color;
        swatch.addEventListener('click', () => navigator.clipboard.writeText(color));
        paletteResult.appendChild(swatch);
    });
}
```

> `createElement` と `appendChild` は、`JavaScript` の DOM 操作の基本です。Rust は配列を返すだけで、画面の更新は `JavaScript` が担当します。


### グラデーション

同じ2色を、2つの方法で計算して並べます。`CSS` の文字列は `JavaScript` で組み立てます。

```javascript
function updateGradient() {
    try {
        const steps = parseInt(gradSteps.value) || 0;
        const srgb = gradient(gradFrom.value, gradTo.value, steps, 'srgb');
        const linear = gradient(gradFrom.value, gradTo.value, steps, 'linear');
        const toCss = (colors) => `linear-gradient(90deg, ${colors.join(', ')})`;

        gradSrgb.style.background = toCss(srgb);
        gradLinear.style.background = toCss(linear);
        gradCss.innerText = `background: ${toCss(linear)};`;
    } catch (e) {
        gradMessage.innerText = e;
    }
}
```

> `JavaScript` の数値は、`u32` の引数に渡せます。ただし、`-1` のような負の値や、`NaN` は変換されて別の値になるため、**Rust 側でも範囲を検証**します。


## 動作確認

```bash
cargo test
npm run build
npm start
```

`http://localhost:8080` を開いて確認します。

### コントラスト比チェッカー

| 文字色 | 背景色 | 期待する結果 |
| ---- | ---- | ---- |
| #000000 | #ffffff | 21.00 : 1（AAA） |
| #333333 | #ffffff | 約 12.6 : 1（AAA） |
| #767676 | #ffffff | 約 4.54 : 1（AA） |
| #cccccc | #ffffff | 約 1.6 : 1（Fail） |

### 配色ジェネレーター

| 基準色 | 種類 | 期待する結果 |
| ---- | ---- | ---- |
| #ff0000 | 補色 | 1つ目が赤、3つ目がシアン |
| #ff0000 | トライアド | 赤、緑、青の3色 |
| 任意 | 明度の段階 | 明るい色から暗い色へ 5色 |
| 任意 | 類似色 | 色相が近い 5色 |

### グラデーション

| 操作 | 期待する結果 |
| ---- | ---- |
| 青から黄、色数 9 | 2本の帯が表示され、上の帯は中央が暗く、下の帯は明るい |
| 色数を 1 にする | 「steps は 2 から 100 の範囲で指定してください: 1」 |
| 黒から白 | 2本の帯の真ん中の明るさが違う |

## 演習と改善ポイント

次の課題で、さらに理解を深められます。

| ツール | 課題 | 学べること |
| ---- | ---- | ---- |
| コントラスト比  色コードを手入力できるようにする | 文字列の入力検証 |
| コントラスト比  AA を満たす最も近い文字色を提案する | ループと計算の応用 |
| コントラスト比  色覚シミュレーションを追加する | 配列と行列の計算 |
| 配色  分裂補色（150° と 210°）を追加する | match の分岐を増やす |
| 配色  彩度を変えるスライダーを追加する | 引数の追加と数値の受け渡し |
| 配色  全色の組み合わせのコントラスト比を表示する | 二重ループと再利用 |
| 配色  CSS 変数の形式で書き出す | 文字列の組み立て |
| グラデーション  3色以上のグラデーションに対応する | 配列を引数に受け取る、区間の計算 |
| グラデーション  角度を指定できるようにする | 引数の追加と CSS の組み立て |
| グラデーション  色相を回すグラデーション（HSL 補間）を追加する | 配色ジェネレーターの変換の再利用 |
| グラデーション  グラデーションの各色のコントラスト比を表示する | コントラスト比チェッカーの関数の再利用 |

## まとめ

| 項目 | 内容 |
| ---- | ---- |
| 役割分担 | 計算は Rust、画面の更新は JavaScript |
| コントラスト比 | 文字色と背景色の明るさの比（7.0 以上は AAA、4.5 以上は AA） |
| Result | Rust の成功と失敗を表す型（JS では例外） |
| 内部関数 | #[wasm_bindgen] を付けず、JavaScript に公開しない |
| HSL | 色相、彩度、明度で色を表す方法 |
| 配色 | 色相の回転で作る（類似色、補色、トライアド） |
| Vec<String> | JavaScript の文字列の配列に変換 |
| 補間 | 開始と終了の間を、割合 t で埋める計算 |
| srgb と linear | 数値のまま補間するか、光の強さで補間するか |
| 関数の再利用 | parse_hex と srgb_to_linear を共用 |
| 入力の検証 | Rust 側でも範囲を確認し、Err を返す |
