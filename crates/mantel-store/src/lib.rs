//! SQLite storage for Mantel campaigns (design §5): the campaign folder,
//! schema and migrations, applying commands with undo and redo, change
//! history, and snapshots.

mod apply;
pub mod assets;
mod maps;
mod rows;
pub mod schema;
mod search;
mod snapshot;

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use mantel_core::{Command, CommandError, Entity, EntityBundle, Id, KindRegistry};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

pub use apply::Changes;
pub use search::{SearchHit, MATCH_END, MATCH_START};
pub use snapshot::SnapshotInfo;

/// The database file inside a campaign folder.
pub const DB_FILE: &str = "campaign.db";
const LOCK_FILE: &str = "campaign.lock";
/// The folders inside a campaign folder (design §5).
const FOLDERS: &[&str] = &["assets", "maps", "backups", "cache"];
/// How many changes undo can go back, across restarts.
pub const UNDO_LIMIT: i64 = 1000;

/// How long after a step a change with the same merge key still joins it.
pub const MERGE_WINDOW_MS: i64 = 60_000;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Command(#[from] CommandError),
    #[error("the campaign is open in another Mantel window")]
    Locked,
    #[error("“{0}” isn't a Mantel campaign folder")]
    NotACampaign(PathBuf),
    #[error("“{0}” already exists and isn't empty")]
    NotEmpty(PathBuf),
    #[error("this campaign was saved by a newer Mantel (campaign format {found}, this Mantel reads up to {supported}). Update Mantel to open it.")]
    TooNew { found: i64, supported: i64 },
    #[error("no snapshot called “{0}”")]
    NoSnapshot(String),
    #[error("the campaign data is damaged: {0}")]
    Corrupt(String),
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Mantel can't use “.{0}” files; use PNG, JPEG, WebP, GIF, AVIF or SVG")]
    Unsupported(String),
}

pub type Result<T> = std::result::Result<T, StoreError>;

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// About an open campaign.
#[derive(Debug, Clone, Serialize)]
pub struct CampaignInfo {
    pub id: String,
    pub name: String,
    pub dir: PathBuf,
    pub schema_version: i64,
    pub created: i64,
}

/// A field of another entity that points at an entity (a backlink through a
/// field, such as a place whose Ruler is this character).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reference {
    pub entity: Id,
    pub field: String,
    pub valid: mantel_core::DateRange,
}

/// One recorded change.
#[derive(Debug, Clone, Serialize)]
pub struct HistoryEntry {
    pub seq: i64,
    pub at: i64,
    pub label: String,
    pub source: String,
    pub undone: bool,
}

/// The result of executing, undoing or redoing.
#[derive(Debug, Clone, Serialize)]
pub struct Applied {
    pub label: String,
    pub changes: Changes,
}

/// An open campaign. Holds the database connection and the folder lock;
/// dropping it closes the campaign.
pub struct Campaign {
    dir: PathBuf,
    conn: Connection,
    kinds: KindRegistry,
    _lock: File,
}

fn lock(dir: &Path) -> Result<File> {
    let f = File::create(dir.join(LOCK_FILE))?;
    match f.try_lock() {
        Ok(()) => Ok(f),
        Err(fs::TryLockError::WouldBlock) => Err(StoreError::Locked),
        Err(fs::TryLockError::Error(e)) => Err(e.into()),
    }
}

fn connect(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;",
    )?;
    Ok(conn)
}

impl Campaign {
    /// Make a new campaign in `dir`, which must not exist or be empty.
    pub fn create(dir: &Path, name: &str) -> Result<Campaign> {
        if dir.exists() && fs::read_dir(dir)?.next().is_some() {
            return Err(StoreError::NotEmpty(dir.to_path_buf()));
        }
        fs::create_dir_all(dir)?;
        for f in FOLDERS {
            fs::create_dir_all(dir.join(f))?;
        }
        let lock = lock(dir)?;
        let mut conn = connect(&dir.join(DB_FILE))?;
        schema::migrate(&mut conn, 0)?;
        let now = now_ms();
        conn.execute(
            "INSERT INTO meta (key, value) VALUES ('campaign_id', ?1), ('name', ?2), ('created', ?3)",
            params![mantel_core::new_id().to_string(), name.trim(), now.to_string()],
        )?;
        Ok(Campaign {
            dir: dir.to_path_buf(),
            conn,
            kinds: KindRegistry::built_in(),
            _lock: lock,
        })
    }

    /// Open an existing campaign folder. Takes an automatic snapshot first if
    /// anything changed since the last one, and migrates older campaigns
    /// (after a snapshot).
    pub fn open(dir: &Path) -> Result<Campaign> {
        let db = dir.join(DB_FILE);
        if !db.is_file() {
            return Err(StoreError::NotACampaign(dir.to_path_buf()));
        }
        for f in FOLDERS {
            fs::create_dir_all(dir.join(f))?;
        }
        let lock = lock(dir)?;
        let conn = connect(&db)?;
        let version = schema::version(&conn)?;
        if version == 0 {
            return Err(StoreError::NotACampaign(dir.to_path_buf()));
        }
        if version > schema::CURRENT {
            return Err(StoreError::TooNew {
                found: version,
                supported: schema::CURRENT,
            });
        }
        let mut c = Campaign {
            dir: dir.to_path_buf(),
            conn,
            kinds: KindRegistry::built_in(),
            _lock: lock,
        };
        if version < schema::CURRENT {
            c.snapshot(
                Some(&format!("Before update to format {}", schema::CURRENT)),
                true,
            )?;
            schema::migrate(&mut c.conn, version)?;
        } else {
            c.auto_snapshot_if_changed()?;
        }
        Ok(c)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn kinds(&self) -> &KindRegistry {
        &self.kinds
    }

    fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn info(&self) -> Result<CampaignInfo> {
        Ok(CampaignInfo {
            id: self.meta("campaign_id")?.unwrap_or_default(),
            name: self.meta("name")?.unwrap_or_default(),
            dir: self.dir.clone(),
            schema_version: schema::version(&self.conn)?,
            created: self
                .meta("created")?
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
        })
    }

    // ---- Changing the campaign -------------------------------------------------

    /// Apply a command as one undoable step labelled `label` (shown in the
    /// Undo menu and history). `source` says who made it: `gm`, `import`, `bridge`…
    pub fn execute(&mut self, label: &str, source: &str, cmd: Command) -> Result<Applied> {
        self.execute_merging(label, source, cmd, None)
    }

    /// Like [`execute`](Self::execute), but a change with the same `merge_key`
    /// as the step before it (made within [`MERGE_WINDOW_MS`], with nothing
    /// undone since) joins that step instead of making a new one. The editor
    /// saves text while you type this way, so Undo takes back a whole edit.
    pub fn execute_merging(
        &mut self,
        label: &str,
        source: &str,
        cmd: Command,
        merge_key: Option<&str>,
    ) -> Result<Applied> {
        let now = now_ms();
        let tx = self.conn.transaction()?;
        let mut ctx = apply::Ctx {
            conn: &tx,
            kinds: &self.kinds,
            now,
            changes: Changes::default(),
        };
        let inverse = apply::apply(&mut ctx, &cmd)?;
        let changes = ctx.changes;
        let previous: Option<(i64, String, String)> = match merge_key {
            None => None,
            Some(key) => tx
                .query_row(
                    "SELECT seq, forward, inverse FROM history
                     WHERE seq = (SELECT MAX(seq) FROM history)
                       AND undone = 0 AND merge_key = ?1 AND at >= ?2",
                    params![key, now - MERGE_WINDOW_MS],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?,
        };
        if let Some((seq, fwd, inv)) = previous {
            let parse = |s: &str| -> Result<Command> {
                serde_json::from_str(s).map_err(|e| StoreError::Corrupt(e.to_string()))
            };
            let forward = parse(&fwd)?.then(cmd);
            let inverse = inverse.then(parse(&inv)?);
            tx.execute(
                "UPDATE history SET at = ?1, label = ?2, forward = ?3, inverse = ?4 WHERE seq = ?5",
                params![
                    now,
                    label,
                    rows::to_json(&forward),
                    rows::to_json(&inverse),
                    seq
                ],
            )?;
        } else {
            // A new change discards anything that could have been redone.
            tx.execute("DELETE FROM history WHERE undone = 1", [])?;
            tx.execute(
                "INSERT INTO history (at, label, source, forward, inverse, merge_key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    now,
                    label,
                    source,
                    rows::to_json(&cmd),
                    rows::to_json(&inverse),
                    merge_key
                ],
            )?;
            tx.execute(
                "DELETE FROM history WHERE seq <= (SELECT MAX(seq) FROM history) - ?1",
                [UNDO_LIMIT],
            )?;
        }
        tx.commit()?;
        Ok(Applied {
            label: label.to_string(),
            changes,
        })
    }

    fn replay(&mut self, seq: i64, json: &str, undone: bool) -> Result<Changes> {
        let cmd: Command =
            serde_json::from_str(json).map_err(|e| StoreError::Corrupt(e.to_string()))?;
        let tx = self.conn.transaction()?;
        let mut ctx = apply::Ctx {
            conn: &tx,
            kinds: &self.kinds,
            now: now_ms(),
            changes: Changes::default(),
        };
        apply::apply(&mut ctx, &cmd)?;
        let changes = ctx.changes;
        tx.execute(
            "UPDATE history SET undone = ?1 WHERE seq = ?2",
            params![undone, seq],
        )?;
        tx.commit()?;
        Ok(changes)
    }

    /// The label of the step Undo would take back, if any.
    pub fn undo_label(&self) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT label FROM history WHERE undone = 0 ORDER BY seq DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// The label of the step Redo would put back, if any.
    pub fn redo_label(&self) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT label FROM history WHERE undone = 1 ORDER BY seq ASC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn undo(&mut self) -> Result<Option<Applied>> {
        let row: Option<(i64, String, String)> = self
            .conn
            .query_row(
                "SELECT seq, label, inverse FROM history WHERE undone = 0 ORDER BY seq DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((seq, label, inverse)) = row else {
            return Ok(None);
        };
        let changes = self.replay(seq, &inverse, true)?;
        Ok(Some(Applied { label, changes }))
    }

    pub fn redo(&mut self) -> Result<Option<Applied>> {
        let row: Option<(i64, String, String)> = self
            .conn
            .query_row(
                "SELECT seq, label, forward FROM history WHERE undone = 1 ORDER BY seq ASC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((seq, label, forward)) = row else {
            return Ok(None);
        };
        let changes = self.replay(seq, &forward, false)?;
        Ok(Some(Applied { label, changes }))
    }

    /// The most recent changes, newest first.
    pub fn history(&self, limit: i64) -> Result<Vec<HistoryEntry>> {
        let mut st = self.conn.prepare(
            "SELECT seq, at, label, source, undone FROM history ORDER BY seq DESC LIMIT ?1",
        )?;
        let rows = st.query_map([limit], |r| {
            Ok(HistoryEntry {
                seq: r.get(0)?,
                at: r.get(1)?,
                label: r.get(2)?,
                source: r.get(3)?,
                undone: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // ---- Reading ---------------------------------------------------------------

    pub fn entity(&self, id: Id) -> Result<Option<Entity>> {
        rows::get_entity(&self.conn, id)
    }

    /// An entity with its field values and links.
    pub fn bundle(&self, id: Id) -> Result<Option<EntityBundle>> {
        let Some(entity) = rows::get_entity(&self.conn, id)? else {
            return Ok(None);
        };
        Ok(Some(EntityBundle {
            values: rows::values_of(&self.conn, id)?,
            links: rows::links_of(&self.conn, id)?,
            entity,
        }))
    }

    /// Entities of a kind (or all), sorted by name.
    pub fn entities(&self, kind: Option<&str>) -> Result<Vec<Entity>> {
        let sql = format!(
            "SELECT {} FROM entities WHERE (?1 IS NULL OR kind = ?1) ORDER BY name COLLATE NOCASE",
            rows::ENTITY_COLS
        );
        let mut st = self.conn.prepare_cached(&sql)?;
        let rows = st.query_map([kind], rows::entity_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The entities directly inside `parent` (or at the top level for `None`), sorted by name.
    pub fn children(&self, parent: Option<Id>) -> Result<Vec<Entity>> {
        let sql = format!(
            "SELECT {} FROM entities WHERE parent IS ?1 ORDER BY name COLLATE NOCASE",
            rows::ENTITY_COLS
        );
        let mut st = self.conn.prepare_cached(&sql)?;
        let rows = st.query_map([parent.map(|p| p.to_string())], rows::entity_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every field value of every entity of `kind`, for list views.
    pub fn values_of_kind(&self, kind: &str) -> Result<Vec<mantel_core::FieldValue>> {
        rows::values_of_kind(&self.conn, kind)
    }

    /// Every map in the campaign.
    pub fn maps(&self) -> Result<Vec<mantel_core::Map>> {
        maps::all_maps(&self.conn)
    }

    pub fn map(&self, id: Id) -> Result<Option<mantel_core::Map>> {
        maps::get_map(&self.conn, id)
    }

    /// The pins and other things drawn on a map.
    pub fn map_items(&self, map: Id) -> Result<Vec<mantel_core::MapItem>> {
        maps::items_of_map(&self.conn, map)
    }

    /// Everything drawn on every map.
    pub fn all_map_items(&self) -> Result<Vec<mantel_core::MapItem>> {
        maps::all_items(&self.conn)
    }

    /// The pins that stand for an entity, on any map.
    pub fn pins_of(&self, entity: Id) -> Result<Vec<mantel_core::MapItem>> {
        maps::items_of_entity(&self.conn, entity)
    }

    /// Every field value in the campaign.
    pub fn all_values(&self) -> Result<Vec<mantel_core::FieldValue>> {
        rows::all_values(&self.conn)
    }

    /// Every link in the campaign.
    pub fn all_links(&self) -> Result<Vec<mantel_core::Link>> {
        rows::all_links(&self.conn)
    }

    /// Field values of other entities that point at `id` (entity link fields).
    pub fn references(&self, id: Id) -> Result<Vec<Reference>> {
        let ids = id.to_string();
        let mut st = self.conn.prepare_cached(
            "SELECT fv.entity, e.kind, fv.field, fv.valid_from, fv.valid_to
             FROM field_values fv JOIN entities e ON e.id = fv.entity
             WHERE fv.value = json_quote(?1)
                OR (json_type(fv.value) = 'array'
                    AND EXISTS (SELECT 1 FROM json_each(fv.value) WHERE json_each.value = ?1))
             ORDER BY e.name COLLATE NOCASE, fv.field",
        )?;
        let rows = st.query_map([&ids], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, Option<i64>>(4)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (entity, kind, field, from, to) = row?;
            // Only entity link fields count; a text field that happens to hold an id doesn't.
            let is_link = self
                .kinds
                .get(&kind)
                .and_then(|k| k.field(&field))
                .is_some_and(|f| {
                    matches!(
                        f.field_type,
                        mantel_core::FieldType::EntityLink { .. }
                            | mantel_core::FieldType::EntityLinks { .. }
                    )
                });
            if is_link {
                let entity = entity
                    .parse()
                    .map_err(|_| StoreError::Corrupt(format!("bad id {entity}")))?;
                out.push(Reference {
                    entity,
                    field,
                    valid: mantel_core::DateRange { from, to },
                });
            }
        }
        Ok(out)
    }

    /// The chain of parents from the top down to (and including) `id`.
    pub fn ancestry(&self, id: Id) -> Result<Vec<Entity>> {
        let mut chain = Vec::new();
        let mut cur = rows::get_entity(&self.conn, id)?;
        while let Some(e) = cur {
            cur = match e.parent {
                Some(p) if chain.len() < 64 => rows::get_entity(&self.conn, p)?,
                _ => None,
            };
            chain.push(e);
        }
        chain.reverse();
        Ok(chain)
    }

    /// Direct access for tests, spikes and benchmarks in this workspace.
    #[doc(hidden)]
    pub fn connection(&self) -> &Connection {
        &self.conn
    }
}

#[cfg(test)]
mod tests;
