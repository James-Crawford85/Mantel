//! Cutting a map image into a tile pyramid (plan task 1.7).
//!
//! Level 0 is the whole image shrunk to fit one tile; each level doubles the
//! size; the last level is the image at full size. Tile `(x, y)` of a level
//! is the 256-pixel square at `(x·256, y·256)` of the image at that level's
//! size. Images with transparency get PNG tiles, others JPEG.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use image::{imageops::FilterType, DynamicImage, GenericImageView, ImageReader};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

pub const TILE: u32 = 256;

/// What a tile folder holds, written last as `info.json` (so a folder without
/// it is an unfinished pyramid).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TileInfo {
    pub width: u32,
    pub height: u32,
    pub tile: u32,
    /// The highest level: the image at full size.
    pub max_level: u32,
    /// "png" or "jpg".
    pub format: String,
}

#[derive(Debug, thiserror::Error)]
pub enum TileError {
    #[error("couldn't read the image: {0}")]
    Image(#[from] image::ImageError),
    #[error("couldn't write the tiles: {0}")]
    Io(#[from] std::io::Error),
    #[error("the image is too large ({0} × {1} pixels); the most is 32,768 on a side")]
    TooLarge(u32, u32),
    #[error("stopped")]
    Cancelled,
}

/// The size of an image without decoding it.
pub fn image_size(path: &Path) -> Result<(u32, u32), TileError> {
    Ok(ImageReader::open(path)?
        .with_guessed_format()?
        .into_dimensions()?)
}

pub fn max_level(width: u32, height: u32) -> u32 {
    let mut level = 0;
    while (width.max(height) as u64) > (u64::from(TILE) << level) {
        level += 1;
    }
    level
}

/// Read `info.json` of a finished tile folder.
pub fn read_info(dir: &Path) -> Option<TileInfo> {
    serde_json::from_slice(&fs::read(dir.join("info.json")).ok()?).ok()
}

/// Cut `source` into tiles in `dir` (`<level>/<x>_<y>.<format>`).
/// `progress(done, total)` is called as tiles are written; returning `false`
/// stops the work.
pub fn build(
    source: &Path,
    dir: &Path,
    progress: impl Fn(usize, usize) -> bool + Sync,
) -> Result<TileInfo, TileError> {
    let (w, h) = image_size(source)?;
    if w > 32_768 || h > 32_768 {
        return Err(TileError::TooLarge(w, h));
    }
    let mut reader = ImageReader::open(source)?.with_guessed_format()?;
    reader.no_limits();
    let full = reader.decode()?;
    let alpha = full.color().has_alpha();
    let format = if alpha { "png" } else { "jpg" };
    let full = if alpha {
        DynamicImage::ImageRgba8(full.into_rgba8())
    } else {
        DynamicImage::ImageRgb8(full.into_rgb8())
    };
    let top = max_level(w, h);
    let total: usize = (0..=top)
        .map(|l| {
            let (lw, lh) = level_size(w, h, top, l);
            (lw.div_ceil(TILE) * lh.div_ceil(TILE)) as usize
        })
        .sum();
    let _ = fs::remove_file(dir.join("info.json"));
    let done = AtomicUsize::new(0);

    // From full size down, halving each time.
    let mut img = full;
    for level in (0..=top).rev() {
        let (lw, lh) = level_size(w, h, top, level);
        if img.dimensions() != (lw, lh) {
            img = img.resize_exact(lw, lh, FilterType::Triangle);
        }
        let ldir = dir.join(level.to_string());
        fs::create_dir_all(&ldir)?;
        let (nx, ny) = (lw.div_ceil(TILE), lh.div_ceil(TILE));
        let cells: Vec<(u32, u32)> = (0..ny).flat_map(|y| (0..nx).map(move |x| (x, y))).collect();
        cells
            .par_iter()
            .try_for_each(|&(x, y)| -> Result<(), TileError> {
                let (x0, y0) = (x * TILE, y * TILE);
                let tile = img
                    .view(x0, y0, TILE.min(lw - x0), TILE.min(lh - y0))
                    .to_image();
                let path = ldir.join(format!("{x}_{y}.{format}"));
                if alpha {
                    DynamicImage::ImageRgba8(tile).save(&path)?;
                } else {
                    let rgb = DynamicImage::ImageRgba8(tile).into_rgb8();
                    let mut out = std::io::BufWriter::new(fs::File::create(&path)?);
                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88)
                        .encode_image(&rgb)?;
                }
                let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                if !progress(n, total) {
                    return Err(TileError::Cancelled);
                }
                Ok(())
            })?;
    }
    let info = TileInfo {
        width: w,
        height: h,
        tile: TILE,
        max_level: top,
        format: format.into(),
    };
    fs::write(
        dir.join("info.json"),
        serde_json::to_vec_pretty(&info).expect("info serializes"),
    )?;
    Ok(info)
}

/// The image's size at a level (at least one pixel).
pub fn level_size(w: u32, h: u32, top: u32, level: u32) -> (u32, u32) {
    let shift = top - level;
    let d = 1u32 << shift;
    (w.div_ceil(d).max(1), h.div_ceil(d).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    #[test]
    fn levels_fit() {
        assert_eq!(max_level(256, 100), 0);
        assert_eq!(max_level(257, 100), 1);
        assert_eq!(max_level(1000, 3000), 4);
        assert_eq!(level_size(1000, 600, 2, 0), (250, 150));
        assert_eq!(level_size(1000, 600, 2, 2), (1000, 600));
    }

    #[test]
    fn builds_a_pyramid() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("map.png");
        let mut img = RgbImage::new(600, 300);
        for (x, _, p) in img.enumerate_pixels_mut() {
            *p = Rgb([(x % 256) as u8, 80, 40]);
        }
        img.save(&src).unwrap();
        let out = tmp.path().join("tiles");
        let calls = AtomicUsize::new(0);
        let info = build(&src, &out, |_, _| {
            calls.fetch_add(1, Ordering::Relaxed);
            true
        })
        .unwrap();
        assert_eq!(
            info,
            TileInfo {
                width: 600,
                height: 300,
                tile: 256,
                max_level: 2,
                format: "jpg".into()
            }
        );
        // Level 2: 3 × 2 tiles, level 1: 2 × 1, level 0: 1.
        assert_eq!(calls.load(Ordering::Relaxed), 9);
        let edge = image::open(out.join("2").join("2_1.jpg")).unwrap();
        assert_eq!(edge.dimensions(), (600 - 512, 300 - 256));
        assert_eq!(
            image::open(out.join("0").join("0_0.jpg"))
                .unwrap()
                .dimensions(),
            (150, 75)
        );
        assert_eq!(read_info(&out), Some(info));
    }

    #[test]
    fn transparent_images_get_png_tiles_and_can_be_stopped() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("map.png");
        RgbaImage::from_pixel(300, 300, Rgba([1, 2, 3, 0]))
            .save(&src)
            .unwrap();
        let out = tmp.path().join("tiles");
        let info = build(&src, &out, |_, _| true).unwrap();
        assert_eq!(info.format, "png");
        assert!(out.join("1").join("1_1.png").exists());
        let err = build(&src, &out, |_, _| false).unwrap_err();
        assert!(matches!(err, TileError::Cancelled));
        assert_eq!(
            read_info(&out),
            None,
            "an unfinished pyramid has no info.json"
        );
    }
}
