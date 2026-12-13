//! Make a synthetic map image for trying the Atlas: smooth colour noise with a
//! grid, so tiling seams and placement are easy to see.
//! `cargo run -p mantel-atlas --example test_map --release -- out.jpg 8000 6000 7`

use image::{Rgb, RgbImage};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).expect("output path");
    let w: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4000);
    let h: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(3000);
    let seed: f32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let img = RgbImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
        let n = (fx * 9.0 * seed).sin() * (fy * 7.0 + seed).cos()
            + 0.5 * (fx * 23.0 + fy * 17.0 * seed).sin()
            + 0.25 * ((fx - fy) * 61.0).sin();
        let land = n > 0.1;
        let grid = x % (w / 16).max(1) < 3 || y % (h / 12).max(1) < 3;
        if grid {
            Rgb([40, 30, 25])
        } else if land {
            let g = (120.0 + n * 60.0) as u8;
            Rgb([(90.0 + seed * 20.0) as u8 % 255, g, 70])
        } else {
            Rgb([40, 80, (150.0 + n * 40.0).clamp(0.0, 255.0) as u8])
        }
    });
    img.save(out).expect("save");
    println!("{w}×{h} → {out}");
}
