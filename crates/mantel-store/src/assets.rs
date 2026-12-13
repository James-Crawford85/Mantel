//! Images and other files kept in the campaign's `assets/` folder, named by
//! their content so the same file is stored once (design §5).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use rusqlite::params;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{now_ms, Campaign, Result, StoreError};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Asset {
    /// The file name in `assets/`: content hash and extension.
    pub name: String,
    /// The name of the file it was imported from.
    pub original: String,
    pub mime: String,
    pub size: i64,
    pub created: i64,
}

/// File types Mantel accepts, by extension.
pub fn mime_of(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        _ => return None,
    })
}

/// Is `name` the shape of an asset name (so it's safe to join to a path)?
pub fn is_asset_name(name: &str) -> bool {
    let Some((hash, ext)) = name.split_once('.') else {
        return false;
    };
    hash.len() == 32
        && hash
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        && mime_of(ext).is_some()
}

impl Campaign {
    /// Copy a file into the campaign (once per content) and record it.
    pub fn import_asset(&self, path: &Path) -> Result<Asset> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        let ext = if ext == "jpeg" {
            "jpg".to_string()
        } else {
            ext
        };
        let mime = mime_of(&ext).ok_or_else(|| StoreError::Unsupported(ext.clone()))?;
        let mut file = fs::File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0; 1 << 16];
        let mut size = 0i64;
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            size += n as i64;
            hasher.update(&buf[..n]);
        }
        let hash: String = hasher.finalize()[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let name = format!("{hash}.{ext}");
        let dest = self.asset_path(&name);
        if !dest.exists() {
            // Copy beside it first so a crash never leaves half a file under the real name.
            let tmp = dest.with_extension("part");
            fs::copy(path, &tmp)?;
            fs::rename(&tmp, &dest)?;
        }
        let original = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.conn.execute(
            "INSERT OR IGNORE INTO assets (name, original, mime, size, created)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![name, original, mime, size, now_ms()],
        )?;
        Ok(self.asset(&name)?.expect("just recorded"))
    }

    pub fn asset(&self, name: &str) -> Result<Option<Asset>> {
        use rusqlite::OptionalExtension;
        Ok(self
            .conn
            .query_row(
                "SELECT name, original, mime, size, created FROM assets WHERE name = ?1",
                [name],
                row,
            )
            .optional()?)
    }

    /// Every asset, newest first.
    pub fn assets(&self) -> Result<Vec<Asset>> {
        let mut st = self.conn.prepare(
            "SELECT name, original, mime, size, created FROM assets ORDER BY created DESC, name",
        )?;
        let rows = st.query_map([], row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Where an asset's file is.
    pub fn asset_path(&self, name: &str) -> PathBuf {
        self.dir().join("assets").join(name)
    }

    /// Where a tiled image's tile pyramid is (derived; can be deleted).
    pub fn tiles_dir(&self, asset: &str) -> PathBuf {
        self.dir()
            .join("maps")
            .join(asset.split('.').next().unwrap_or(asset))
    }
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Asset> {
    Ok(Asset {
        name: r.get(0)?,
        original: r.get(1)?,
        mime: r.get(2)?,
        size: r.get(3)?,
        created: r.get(4)?,
    })
}
