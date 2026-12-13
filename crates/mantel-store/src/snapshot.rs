//! Snapshots: copies of the campaign database in `backups/` (design §5).
//!
//! Each snapshot is `snap-<ms>.db` with a `snap-<ms>.json` beside it holding
//! its label and whether it was automatic.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::MAIN_DB;
use serde::{Deserialize, Serialize};

use crate::{now_ms, Campaign, Result, StoreError, DB_FILE};

/// Automatic snapshots kept; older ones are deleted. Manual ones are never deleted automatically.
pub const AUTO_KEEP: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotInfo {
    /// File stem, e.g. `snap-1797175411791`. Used to restore it.
    pub name: String,
    pub label: String,
    pub auto: bool,
    pub created: i64,
    pub schema_version: i64,
    /// The last history entry included, so unchanged campaigns aren't snapshotted twice.
    pub history_seq: i64,
}

fn backups(dir: &Path) -> PathBuf {
    dir.join("backups")
}

impl Campaign {
    fn last_seq(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT COALESCE(MAX(seq), 0) FROM history", [], |r| {
                r.get(0)
            })?)
    }

    /// Save a snapshot now. `label` defaults to "Automatic" or "Manual".
    pub fn snapshot(&self, label: Option<&str>, auto: bool) -> Result<SnapshotInfo> {
        let dir = backups(&self.dir);
        fs::create_dir_all(&dir)?;
        let mut created = now_ms();
        // Two snapshots in the same millisecond get different names.
        while dir.join(format!("snap-{created}.db")).exists() {
            created += 1;
        }
        let name = format!("snap-{created}");
        self.conn.backup(
            MAIN_DB,
            dir.join(format!("{name}.db")),
            rusqlite::backup::NO_PROGRESS,
        )?;
        let info = SnapshotInfo {
            name: name.clone(),
            label: label
                .map(str::to_string)
                .unwrap_or_else(|| if auto { "Automatic" } else { "Manual" }.into()),
            auto,
            created,
            schema_version: crate::schema::version(&self.conn)?,
            history_seq: self.last_seq()?,
        };
        fs::write(
            dir.join(format!("{name}.json")),
            serde_json::to_vec_pretty(&info).expect("serialisable"),
        )?;
        if auto {
            self.prune_auto()?;
        }
        Ok(info)
    }

    pub(crate) fn auto_snapshot_if_changed(&self) -> Result<()> {
        let last_auto = self.snapshots()?.into_iter().find(|s| s.auto);
        if last_auto.is_none_or(|s| s.history_seq != self.last_seq().unwrap_or(-1))
            && self.last_seq()? > 0
        {
            self.snapshot(None, true)?;
        }
        Ok(())
    }

    /// All snapshots, newest first.
    pub fn snapshots(&self) -> Result<Vec<SnapshotInfo>> {
        let dir = backups(&self.dir);
        let mut out = Vec::new();
        if !dir.is_dir() {
            return Ok(out);
        }
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "json") {
                if let Ok(info) = serde_json::from_slice::<SnapshotInfo>(&fs::read(&path)?) {
                    if path.with_extension("db").is_file() {
                        out.push(info);
                    }
                }
            }
        }
        out.sort_by_key(|s| std::cmp::Reverse(s.created));
        Ok(out)
    }

    fn prune_auto(&self) -> Result<()> {
        let dir = backups(&self.dir);
        for old in self
            .snapshots()?
            .into_iter()
            .filter(|s| s.auto)
            .skip(AUTO_KEEP)
        {
            let _ = fs::remove_file(dir.join(format!("{}.db", old.name)));
            let _ = fs::remove_file(dir.join(format!("{}.json", old.name)));
        }
        Ok(())
    }

    /// Replace the campaign with a snapshot. The current state is snapshotted
    /// first ("Before restoring …"), so a restore can itself be undone by
    /// restoring that. Returns the reopened campaign.
    pub fn restore_snapshot(self, name: &str) -> Result<Campaign> {
        let snap = self
            .snapshots()?
            .into_iter()
            .find(|s| s.name == name)
            .ok_or_else(|| StoreError::NoSnapshot(name.to_string()))?;
        self.snapshot(Some(&format!("Before restoring “{}”", snap.label)), false)?;
        let dir = self.dir.clone();
        let src = backups(&dir).join(format!("{name}.db"));
        // Copy the snapshot into the open database through SQLite, so the
        // write-ahead log and lock stay consistent.
        let mut conn = self.conn;
        conn.restore(MAIN_DB, &src, rusqlite::backup::NO_PROGRESS)?;
        drop(conn);
        drop(self._lock);
        let reopened = Campaign::open(&dir)?;
        debug_assert!(reopened.dir.join(DB_FILE).is_file());
        Ok(reopened)
    }
}
