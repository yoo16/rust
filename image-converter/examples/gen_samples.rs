//! サンプル画像を samples/ に生成する: cargo run --release --example gen_samples
use std::fs::{self, File};
use std::io::BufWriter;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{Rgb, RgbImage, Rgba, RgbaImage};

const W: u32 = 3840;
const H: u32 = 2160;

/// 外部 crate なしの簡易乱数 (xorshift64)
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: u32, hi: u32) -> u32 {
        lo + (self.next() % (hi - lo) as u64) as u32
    }
}

fn save_jpeg(img: &RgbImage, name: &str, quality: u8) -> image::ImageResult<()> {
    let out = BufWriter::new(File::create(format!("samples/{name}"))?);
    JpegEncoder::new_with_quality(out, quality).encode_image(img)
}

fn gradient() -> RgbImage {
    RgbImage::from_fn(W, H, |x, y| {
        Rgb([
            (x * 255 / (W - 1)) as u8,
            (255 - x * 255 / (W - 1)) as u8,
            (y * 255 / (H - 1)) as u8,
        ])
    })
}

fn mandelbrot() -> RgbImage {
    const MAX: u32 = 80;
    RgbImage::from_fn(W, H, |px, py| {
        let cx = -2.2 + 3.2 * px as f64 / W as f64;
        let cy = -1.25 + 2.5 * py as f64 / H as f64;
        let (mut x, mut y, mut i) = (0.0, 0.0, 0);
        while x * x + y * y <= 4.0 && i < MAX {
            (x, y) = (x * x - y * y + cx, 2.0 * x * y + cy);
            i += 1;
        }
        if i == MAX {
            Rgb([0, 0, 0])
        } else {
            let t = i as f64 / MAX as f64;
            Rgb([
                (255.0 * (t * 3.0).min(1.0)) as u8,
                (255.0 * (t * 1.5).min(1.0) * t) as u8,
                (255.0 * (1.0 - t)) as u8,
            ])
        }
    })
}

fn shapes() -> RgbImage {
    let mut img = RgbImage::from_pixel(W, H, Rgb([245, 240, 230]));
    let mut rng = Rng(0x2545F4914F6CDD1D);
    for _ in 0..150 {
        let (cx, cy) = (rng.range(0, W) as i64, rng.range(0, H) as i64);
        let r = rng.range(40, 300) as i64;
        let color = Rgb([rng.range(0, 256) as u8, rng.range(0, 256) as u8, rng.range(0, 256) as u8]);
        let circle = rng.next() % 2 == 0;
        for y in (cy - r).max(0)..(cy + r).min(H as i64) {
            for x in (cx - r).max(0)..(cx + r).min(W as i64) {
                let (dx, dy) = (x - cx, y - cy);
                if !circle || dx * dx + dy * dy <= r * r {
                    img.put_pixel(x as u32, y as u32, color);
                }
            }
        }
    }
    img
}

fn noise() -> RgbImage {
    let mut rng = Rng(0x9E3779B97F4A7C15);
    let small = RgbImage::from_fn(W / 4, H / 4, |_, _| {
        Rgb([rng.range(0, 256) as u8, rng.range(0, 256) as u8, rng.range(0, 256) as u8])
    });
    let big = imageops::resize(&small, W, H, FilterType::CatmullRom);
    imageops::blur(&big, 6.0)
}

/// 半透明の円（JPEG 変換時のアルファ処理確認用）
fn transparent() -> RgbaImage {
    let mut img = RgbaImage::from_pixel(1920, 1080, Rgba([0, 0, 0, 0]));
    for i in 0..12i64 {
        let cx = 300 + i * 130;
        let cy = 400 + ((i as f64).sin() * 120.0) as i64;
        let color = [(255 - i * 20) as u8, (60 + i * 15) as u8, 150];
        for y in (cy - 200)..(cy + 200) {
            for x in (cx - 200)..(cx + 200) {
                if (x - cx).pow(2) + (y - cy).pow(2) <= 200 * 200
                    && (0..1920).contains(&x)
                    && (0..1080).contains(&y)
                {
                    let p = img.get_pixel_mut(x as u32, y as u32);
                    // 単純なアルファ合成
                    let a = 110.0 / 255.0;
                    let pa = p[3] as f64 / 255.0;
                    let out_a = a + pa * (1.0 - a);
                    for c in 0..3 {
                        p[c] = ((color[c] as f64 * a + p[c] as f64 * pa * (1.0 - a)) / out_a) as u8;
                    }
                    p[3] = (out_a * 255.0) as u8;
                }
            }
        }
    }
    img
}

fn portrait() -> RgbImage {
    RgbImage::from_fn(1080, 1920, |_, y| {
        let v = (y * 255 / 1919) as u8;
        Rgb([v, 90, 255 - v])
    })
}

fn main() -> image::ImageResult<()> {
    fs::create_dir_all("samples")?;
    save_jpeg(&gradient(), "gradient.jpg", 92)?;
    mandelbrot().save("samples/mandelbrot.png")?;
    save_jpeg(&shapes(), "shapes.jpg", 92)?;
    save_jpeg(&noise(), "noise.jpg", 92)?;
    transparent().save("samples/transparent.png")?;
    save_jpeg(&portrait(), "portrait.jpg", 90)?;
    println!("samples/ に 6 枚生成しました");
    Ok(())
}
