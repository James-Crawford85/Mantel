//! Maps in the app: importing images, cutting tiles in the background, and
//! serving assets and tiles to the window over `mtl://`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use mantel_atlas::tiles::{self, TileInfo};
use mantel_core::{Command, Id, Map, MapItem, Point};
use mantel_store::assets::{is_asset_name, Asset};
use serde::Serialize;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, UriSchemeContext, UriSchemeResponder};

use crate::{changed, msg, with, Open, Res};

/// Tile pyramids being built, by asset name.
#[derive(Default)]
pub struct TileJobs(Mutex<HashSet<String>>);

#[derive(Clone, Serialize)]
struct TileProgress {
    asset: String,
    done: usize,
    total: usize,
}

#[derive(Clone, Serialize)]
struct TileDone {
    asset: String,
    info: Option<TileInfo>,
    error: Option<String>,
}

/// Everything the Atlas draws.
#[derive(Serialize)]
pub struct AtlasData {
    maps: Vec<Map>,
    items: Vec<MapItem>,
}

#[tauri::command]
pub fn atlas(state: State<Open>) -> Res<AtlasData> {
    with(&state, |c| {
        Ok(AtlasData {
            maps: c.maps().map_err(msg)?,
            items: c.all_map_items().map_err(msg)?,
        })
    })
}

#[tauri::command]
pub fn assets(state: State<Open>) -> Res<Vec<Asset>> {
    with(&state, |c| c.assets().map_err(msg))
}

#[tauri::command]
pub fn import_assets(state: State<Open>, paths: Vec<PathBuf>) -> Res<Vec<Asset>> {
    with(&state, |c| {
        paths
            .iter()
            .map(|p| c.import_asset(p).map_err(msg))
            .collect()
    })
}

/// The tile pyramid of an image, if it's finished.
#[tauri::command]
pub fn tile_info(state: State<Open>, asset: String) -> Res<Option<TileInfo>> {
    if !is_asset_name(&asset) {
        return Err("not an asset".into());
    }
    with(&state, |c| Ok(tiles::read_info(&c.tiles_dir(&asset))))
}

/// Start cutting an image's tiles unless they're done or under way.
/// Progress arrives as `tiles-progress` events and the end as `tiles-done`.
#[tauri::command]
pub fn ensure_tiles(
    app: AppHandle,
    state: State<Open>,
    jobs: State<TileJobs>,
    asset: String,
) -> Res<Option<TileInfo>> {
    if !is_asset_name(&asset) {
        return Err("not an asset".into());
    }
    let (source, dir) = with(&state, |c| Ok((c.asset_path(&asset), c.tiles_dir(&asset))))?;
    if let Some(info) = tiles::read_info(&dir) {
        return Ok(Some(info));
    }
    start_tiles(app, &jobs, asset, source, dir);
    Ok(None)
}

fn start_tiles(app: AppHandle, jobs: &TileJobs, asset: String, source: PathBuf, dir: PathBuf) {
    if !jobs.0.lock().expect("jobs lock").insert(asset.clone()) {
        return;
    }
    std::thread::spawn(move || {
        let last = Mutex::new(Instant::now() - Duration::from_secs(1));
        let campaign_dir = dir.parent().and_then(Path::parent).map(Path::to_path_buf);
        let result = tiles::build(&source, &dir, |done, total| {
            let mut l = last.lock().expect("progress lock");
            if done == total || l.elapsed() > Duration::from_millis(100) {
                *l = Instant::now();
                let _ = app.emit(
                    "tiles-progress",
                    TileProgress {
                        asset: asset.clone(),
                        done,
                        total,
                    },
                );
            }
            // Stop if the campaign was closed or another one opened.
            let open = app.state::<Open>();
            let still = open.0.lock().ok().and_then(|g| {
                g.as_ref()
                    .map(|c| Some(c.dir().to_path_buf()) == campaign_dir)
            });
            still.unwrap_or(false)
        });
        app.state::<TileJobs>()
            .0
            .lock()
            .expect("jobs lock")
            .remove(&asset);
        let done = match result {
            Ok(info) => TileDone {
                asset,
                info: Some(info),
                error: None,
            },
            Err(e) => {
                tracing::warn!("tiling {asset} failed: {e}");
                TileDone {
                    asset,
                    info: None,
                    error: Some(e.to_string()),
                }
            }
        };
        let _ = app.emit("tiles-done", done);
    });
}

/// Import an image as a new map of a place, placed inside `parent` at
/// `anchor` (or in the middle of it when no anchor is given), and start
/// cutting its tiles.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn import_map(
    app: AppHandle,
    state: State<Open>,
    jobs: State<TileJobs>,
    place: Id,
    path: PathBuf,
    name: String,
    parent: Option<Id>,
    anchor: Option<[Point; 4]>,
) -> Res<Map> {
    let (map, source, dir) = with(&state, |c| {
        let asset = c.import_asset(&path).map_err(msg)?;
        let source = c.asset_path(&asset.name);
        let (w, h) = tiles::image_size(&source).map_err(msg)?;
        let mut map = Map::new(place, name, w, h);
        map.image = Some(asset.name.clone());
        if let Some(pid) = parent {
            let p = c
                .map(pid)
                .map_err(msg)?
                .ok_or("That map no longer exists.")?;
            map.parent = Some(pid);
            map.anchor = Some(anchor.unwrap_or_else(|| centred(&p, w, h)));
        }
        let applied = c
            .execute("Import map", "gm", Command::PutMap { map: map.clone() })
            .map_err(msg)?;
        changed(&app, c, &applied)?;
        Ok((map, source, c.tiles_dir(&asset.name)))
    })?;
    if tiles::read_info(&dir).is_none() {
        start_tiles(
            app,
            &jobs,
            map.image.clone().expect("has image"),
            source,
            dir,
        );
    }
    Ok(map)
}

/// A child map's first placement: centred in the parent, a third of its size.
fn centred(parent: &Map, w: u32, h: u32) -> [Point; 4] {
    let (pw, ph) = (f64::from(parent.width), f64::from(parent.height));
    let s = (pw / 3.0 / f64::from(w)).min(ph / 3.0 / f64::from(h));
    let (cw, ch) = (f64::from(w) * s, f64::from(h) * s);
    let (x0, y0) = ((pw - cw) / 2.0, (ph - ch) / 2.0);
    [[x0, y0], [x0 + cw, y0], [x0 + cw, y0 + ch], [x0, y0 + ch]]
}

/// Serve `mtl://localhost/asset/<name>` and
/// `mtl://localhost/tile/<hash>/<level>/<x>_<y>.<ext>` from the open campaign.
pub fn protocol<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = ctx.app_handle().clone();
    let path = request.uri().path().to_string();
    std::thread::spawn(move || {
        let file = {
            let open = app.state::<Open>();
            let guard = open.0.lock();
            guard
                .ok()
                .and_then(|g| g.as_ref().and_then(|c| resolve(c.dir(), &path)))
        };
        // Thumbnails are made the first time they are asked for.
        if let Some((p, "image/jpeg")) = &file {
            if p.parent().is_some_and(|d| d.ends_with("thumbs")) && !p.exists() {
                make_thumb(p);
            }
        }
        let response = match file.and_then(|(p, mime)| std::fs::read(p).ok().map(|b| (b, mime))) {
            Some((bytes, mime)) => Response::builder()
                .header(header::CONTENT_TYPE, mime)
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .header(header::CACHE_CONTROL, "max-age=31536000, immutable")
                .body(bytes),
            None => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .body(Vec::new()),
        };
        responder.respond(response.expect("valid response"));
    });
}

/// Write the thumbnail `<campaign>/cache/thumbs/<hash>.jpg` of the asset with that hash.
fn make_thumb(thumb: &Path) {
    let Some(stem) = thumb.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    let Some(campaign) = thumb.parent().and_then(Path::parent).and_then(Path::parent) else {
        return;
    };
    let assets = campaign.join("assets");
    // A tiled map already has a small whole-image tile: much quicker to read.
    let overview = ["jpg", "png"]
        .iter()
        .map(|e| {
            campaign
                .join("maps")
                .join(stem)
                .join("0")
                .join(format!("0_0.{e}"))
        })
        .find(|p| p.exists());
    let Some(source) = overview.or_else(|| {
        ["png", "jpg", "webp"]
            .iter()
            .map(|e| assets.join(format!("{stem}.{e}")))
            .find(|p| p.exists())
    }) else {
        return;
    };
    let made = image::ImageReader::open(&source)
        .and_then(|r| r.with_guessed_format())
        .map_err(image::ImageError::from)
        .and_then(|mut r| {
            r.no_limits();
            r.decode()
        })
        .and_then(|img| {
            let _ = std::fs::create_dir_all(thumb.parent().expect("has parent"));
            let small = img.thumbnail(360, 360).into_rgb8();
            // Each request writes its own file, so two at once can't clash.
            let tmp = thumb.with_extension(
                format!("{:?}.part", std::thread::current().id()).replace(['(', ')'], ""),
            );
            small.save_with_format(&tmp, image::ImageFormat::Jpeg)?;
            std::fs::rename(&tmp, thumb).map_err(image::ImageError::from)
        });
    if let Err(e) = made {
        tracing::warn!("couldn't make a thumbnail of {}: {e}", source.display());
    }
}

/// The file behind a `mtl://` path, only ever inside the campaign's
/// `assets/` or `maps/` folders.
fn resolve(dir: &Path, path: &str) -> Option<(PathBuf, &'static str)> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match parts.as_slice() {
        ["thumb", name] if is_asset_name(name) => {
            let ext = name.rsplit('.').next()?;
            if matches!(ext, "svg" | "gif" | "avif") {
                // Served as they are: small, animated, or not decodable here.
                return Some((
                    dir.join("assets").join(name),
                    mantel_store::assets::mime_of(ext)?,
                ));
            }
            let stem = name.split('.').next()?;
            Some((
                dir.join("cache").join("thumbs").join(format!("{stem}.jpg")),
                "image/jpeg",
            ))
        }
        ["asset", name] if is_asset_name(name) => {
            let ext = name.rsplit('.').next()?;
            Some((
                dir.join("assets").join(name),
                mantel_store::assets::mime_of(ext)?,
            ))
        }
        ["tile", hash, level, file] => {
            let hex = hash.len() == 32 && hash.bytes().all(|b| b.is_ascii_hexdigit());
            let (xy, ext) = file.split_once('.')?;
            let (x, y) = xy.split_once('_')?;
            let numbers = [*level, x, y]
                .iter()
                .all(|s| !s.is_empty() && s.len() < 6 && s.bytes().all(|b| b.is_ascii_digit()));
            let mime = match ext {
                "jpg" => "image/jpeg",
                "png" => "image/png",
                _ => return None,
            };
            (hex && numbers).then(|| (dir.join("maps").join(hash).join(level).join(file), mime))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_campaign_files_are_served() {
        let d = Path::new("C:/c");
        let a = "0123456789abcdef0123456789abcdef";
        assert_eq!(
            resolve(d, &format!("/asset/{a}.png")),
            Some((d.join("assets").join(format!("{a}.png")), "image/png"))
        );
        assert_eq!(
            resolve(d, &format!("/tile/{a}/3/12_7.jpg")),
            Some((
                d.join("maps").join(a).join("3").join("12_7.jpg"),
                "image/jpeg"
            ))
        );
        assert_eq!(
            resolve(d, &format!("/thumb/{a}.webp")),
            Some((
                d.join("cache").join("thumbs").join(format!("{a}.jpg")),
                "image/jpeg"
            ))
        );
        for bad in [
            "/thumb/../x.png",
            "/asset/../campaign.db",
            "/asset/campaign.db",
            &format!("/tile/{a}/../4_4.jpg"),
            &format!("/tile/{a}/3/1_1.exe"),
            &format!("/tile/{a}/3/..%2F_1.jpg"),
            "/tile/xyz/3/1_1.jpg",
            "/other",
        ] {
            assert_eq!(resolve(d, bad), None, "{bad}");
        }
    }

    #[test]
    fn a_new_child_map_sits_in_the_middle() {
        let p = Map::new(mantel_core::new_id(), "World", 3000, 1500);
        let a = centred(&p, 1000, 1000);
        assert_eq!(a[0], [1250.0, 500.0]);
        assert_eq!(a[2], [1750.0, 1000.0]);
    }
}
