use wasm_bindgen::prelude::*;

// JSから呼び出す関数
#[wasm_bindgen]
pub fn hello(name: &str) -> String {
    format!("Hello, {}!", name)
}

#[wasm_bindgen]
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

// ---- コントラスト比チェッカー ----

// "#RRGGBB" または "#RGB" を (r, g, b) に変換
fn parse_hex(color: &str) -> Result<(u8, u8, u8), String> {
    // Hex コードから "#" を取り除く
    let hex = color.trim().trim_start_matches('#');
    // 6桁の形式に統一
    let full = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => hex.to_string(),
        _ => return Err(format!("色コードの形式が正しくありません: {}", color)),
    };
    // 16進数文字列を数値に変換
    let value = u32::from_str_radix(&full, 16)
        .map_err(|_| format!("色コードの形式が正しくありません: {}", color))?;
    // RGB 成分を抽出
    Ok(((value >> 16) as u8, ((value >> 8) & 0xFF) as u8, (value & 0xFF) as u8))
}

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

// 相対輝度（0.0 = 黒、1.0 = 白）
fn luminance((r, g, b): (u8, u8, u8)) -> f64 {
    // 各 RGB 成分を 0.0 〜 1.0 にして線形化
    let linear = |c: u8| srgb_to_linear(c as f64 / 255.0);
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

// コントラスト比（1.0 〜 21.0）
#[wasm_bindgen]
pub fn contrast_ratio(fg: &str, bg: &str) -> Result<f64, String> {
    // 前景色と背景色の輝度を計算
    let l1 = luminance(parse_hex(fg)?);
    let l2 = luminance(parse_hex(bg)?);
    // 明るい方と暗い方を決定
    let (light, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    // コントラスト比を計算
    Ok((light + 0.05) / (dark + 0.05))
}

// WCAG の判定
#[wasm_bindgen]
pub fn wcag_level(ratio: f64) -> String {
    // コントラスト比に基づいて WCAG レベルを判定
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

// ---- 配色ジェネレーター ----

// RGB(0-255) を HSL（h: 0-360, s/l: 0-1）に変換
fn rgb_to_hsl((r, g, b): (u8, u8, u8)) -> (f64, f64, f64) {
    // RGB を 0.0 〜 1.0 の範囲に正規化
    let (r, g, b) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    // 最大値と最小値を求める
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    // 明度を計算
    let l = (max + min) / 2.0;
    // 彩度を計算
    let d = max - min;
    // 彩度が 0 の場合は無彩色なので色相は 0 に固定
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    // 色相を計算
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    // 色相を 0-360 の範囲に変換
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

// HSL を "#rrggbb" に変換
fn hsl_to_hex(h: f64, s: f64, l: f64) -> String {
    // HSL の値を正規化
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    // 色相、彩度、明度から RGB を計算 (Chroma)
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    // RGB の値を決定
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    // RGB を 0-255 の範囲に変換
    let to_u8 = |v: f64| ((v + m) * 255.0).round() as u8;
    // 各 RGB 成分を 0-255 に変換
    format!("#{:02x}{:02x}{:02x}", to_u8(r), to_u8(g), to_u8(b))
}

// 基準色から配色を作る
#[wasm_bindgen]
pub fn palette(base: &str, scheme: &str) -> Result<Vec<String>, String> {
    // 基準色を HSL に変換
    let (h, s, l) = rgb_to_hsl(parse_hex(base)?);
    // 配色パターンに応じて色を生成
    let colors = match scheme {
        "complementary" => vec![
            (h, s, l),
            (h, s, l + 0.25),
            (h + 180.0, s, l),
            (h + 180.0, s, l + 0.25),
        ],
        "analogous" => vec![
            (h - 60.0, s, l),
            (h - 30.0, s, l),
            (h, s, l),
            (h + 30.0, s, l),
            (h + 60.0, s, l),
        ],
        "triadic" => vec![(h, s, l), (h + 120.0, s, l), (h + 240.0, s, l)],
        "shades" => [0.9, 0.7, 0.5, 0.3, 0.1]
            .iter()
            .map(|&light| {
                // 明度を変化させて色を生成
                (h, s, light)
            })
            .collect(),
        _ => return Err(format!("配色の種類が正しくありません: {}", scheme)),
    };
    // HSL から HEX に変換して結果を返す
    Ok(colors
        .into_iter()
        .map(|(h, s, l)| hsl_to_hex(h, s, l))
        .collect())
}

// ---- グラデーション ----

// 2色の間を steps 個の色で補間する（mode: "srgb" または "linear"）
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
            format!(
                "#{:02x}{:02x}{:02x}",
                mix(a.0, b.0, t),
                mix(a.1, b.1, t),
                mix(a.2, b.2, t)
            )
        })
        .collect())
}

// ---- Rust ネイティブテスト ----
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hello() {
        assert_eq!(hello("Rust"), "Hello, Rust!");
    }

    #[test]
    fn test_add() {
        assert_eq!(add(2, 3), 5);
    }

    #[test]
    fn test_contrast_black_white() {
        let ratio = contrast_ratio("#000000", "#ffffff").unwrap();
        assert!((ratio - 21.0).abs() < 0.01);
    }

    #[test]
    fn test_contrast_same_color() {
        let ratio = contrast_ratio("#336699", "#336699").unwrap();
        assert!((ratio - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_short_hex() {
        assert_eq!(parse_hex("#fff").unwrap(), (255, 255, 255));
    }

    #[test]
    fn test_invalid_color() {
        assert!(contrast_ratio("red", "#fff").is_err());
    }

    #[test]
    fn test_hsl_round_trip() {
        let (h, s, l) = rgb_to_hsl((255, 0, 0));
        assert_eq!((h, s, l), (0.0, 1.0, 0.5));
        assert_eq!(hsl_to_hex(h, s, l), "#ff0000");
        assert_eq!(hsl_to_hex(120.0, 1.0, 0.5), "#00ff00");
    }

    #[test]
    fn test_palette_complementary() {
        let colors = palette("#ff0000", "complementary").unwrap();
        assert_eq!(colors[0], "#ff0000");
        assert_eq!(colors[2], "#00ffff");
    }

    #[test]
    fn test_palette_triadic() {
        let colors = palette("#ff0000", "triadic").unwrap();
        assert_eq!(colors, vec!["#ff0000", "#00ff00", "#0000ff"]);
    }

    #[test]
    fn test_palette_invalid() {
        assert!(palette("#ff0000", "unknown").is_err());
        assert!(palette("xyz", "triadic").is_err());
    }

    #[test]
    fn test_gradient_ends() {
        let g = gradient("#000000", "#ffffff", 3, "srgb").unwrap();
        assert_eq!(g, vec!["#000000", "#808080", "#ffffff"]);
    }

    #[test]
    fn test_gradient_linear_is_lighter() {
        let s = gradient("#000000", "#ffffff", 3, "srgb").unwrap();
        let l = gradient("#000000", "#ffffff", 3, "linear").unwrap();
        assert_eq!(l[0], "#000000");
        assert_eq!(l[2], "#ffffff");
        assert!(parse_hex(&l[1]).unwrap().0 > parse_hex(&s[1]).unwrap().0);
    }

    #[test]
    fn test_gradient_invalid() {
        assert!(gradient("#000", "#fff", 1, "srgb").is_err());
        assert!(gradient("#000", "#fff", 5, "lab").is_err());
        assert!(gradient("red", "#fff", 5, "srgb").is_err());
    }

    #[test]
    fn test_wcag_level() {
        assert_eq!(wcag_level(21.0), "AAA");
        assert_eq!(wcag_level(4.5), "AA");
        assert_eq!(wcag_level(3.0), "AA Large");
        assert_eq!(wcag_level(1.0), "Fail");
    }
}