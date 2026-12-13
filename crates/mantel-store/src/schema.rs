//! The database schema and its migrations (design §5).
//!
//! Each migration moves the schema up one version. They run in order, in one
//! transaction each, after a snapshot of the campaign is taken.

use rusqlite::{Connection, OptionalExtension};

/// Migrations by version: `MIGRATIONS[0]` creates version 1.
pub const MIGRATIONS: &[&str] = &[
    // 1: entities, field values, links, assets, history.
    r#"
    CREATE TABLE meta (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );

    CREATE TABLE entities (
        id          TEXT PRIMARY KEY,
        kind        TEXT NOT NULL,
        name        TEXT NOT NULL,
        aliases     TEXT NOT NULL DEFAULT '[]',
        summary     TEXT NOT NULL DEFAULT '',
        body        TEXT NOT NULL DEFAULT '',
        image       TEXT,
        tags        TEXT NOT NULL DEFAULT '[]',
        status      TEXT,
        visibility  TEXT NOT NULL,
        valid_from  INTEGER,
        valid_to    INTEGER,
        parent      TEXT REFERENCES entities(id),
        hearthfire  TEXT,
        created     INTEGER NOT NULL,
        updated     INTEGER NOT NULL
    );
    CREATE INDEX entities_kind ON entities(kind, name);
    CREATE INDEX entities_parent ON entities(parent);

    CREATE TABLE field_values (
        id          TEXT PRIMARY KEY,
        entity      TEXT NOT NULL REFERENCES entities(id),
        field       TEXT NOT NULL,
        value       TEXT NOT NULL,
        valid_from  INTEGER,
        valid_to    INTEGER,
        visibility  TEXT NOT NULL
    );
    CREATE INDEX field_values_entity ON field_values(entity, field);
    CREATE INDEX field_values_field ON field_values(field, valid_from);

    CREATE TABLE links (
        id          TEXT PRIMARY KEY,
        from_id     TEXT NOT NULL REFERENCES entities(id),
        to_id       TEXT NOT NULL REFERENCES entities(id),
        type        TEXT NOT NULL,
        strength    REAL,
        valid_from  INTEGER,
        valid_to    INTEGER,
        visibility  TEXT NOT NULL,
        note        TEXT NOT NULL DEFAULT ''
    );
    CREATE INDEX links_from ON links(from_id, type);
    CREATE INDEX links_to ON links(to_id, type);

    CREATE TABLE assets (
        name     TEXT PRIMARY KEY,
        original TEXT NOT NULL,
        mime     TEXT NOT NULL,
        size     INTEGER NOT NULL,
        created  INTEGER NOT NULL
    );

    CREATE TABLE history (
        seq      INTEGER PRIMARY KEY AUTOINCREMENT,
        at       INTEGER NOT NULL,
        label    TEXT NOT NULL,
        source   TEXT NOT NULL,
        forward  TEXT NOT NULL,
        inverse  TEXT NOT NULL,
        undone   INTEGER NOT NULL DEFAULT 0
    );
    "#,
    // 2: full-text search over names, aliases, summaries and text, kept in
    // step with `entities` by triggers (so undo and restore need nothing extra).
    r#"
    CREATE VIRTUAL TABLE search USING fts5(
        name, aliases, summary, body,
        content = 'entities', content_rowid = 'rowid',
        tokenize = 'unicode61 remove_diacritics 2',
        prefix = '1 2 3'
    );
    CREATE TRIGGER entities_search_insert AFTER INSERT ON entities BEGIN
        INSERT INTO search (rowid, name, aliases, summary, body)
        VALUES (new.rowid, new.name, new.aliases, new.summary, new.body);
    END;
    CREATE TRIGGER entities_search_delete AFTER DELETE ON entities BEGIN
        INSERT INTO search (search, rowid, name, aliases, summary, body)
        VALUES ('delete', old.rowid, old.name, old.aliases, old.summary, old.body);
    END;
    CREATE TRIGGER entities_search_update AFTER UPDATE ON entities BEGIN
        INSERT INTO search (search, rowid, name, aliases, summary, body)
        VALUES ('delete', old.rowid, old.name, old.aliases, old.summary, old.body);
        INSERT INTO search (rowid, name, aliases, summary, body)
        VALUES (new.rowid, new.name, new.aliases, new.summary, new.body);
    END;
    INSERT INTO search (search) VALUES ('rebuild');
    "#,
    // 3: consecutive edits of the same text merge into one undo step.
    r#"
    ALTER TABLE history ADD COLUMN merge_key TEXT;
    "#,
    // 4: maps and the things drawn on them (design §8). The whole object is
    // kept as JSON; the columns are there to look things up.
    r#"
    CREATE TABLE maps (
        id      TEXT PRIMARY KEY,
        place   TEXT NOT NULL,
        parent  TEXT,
        data    TEXT NOT NULL
    );
    CREATE INDEX maps_place ON maps(place);
    CREATE INDEX maps_parent ON maps(parent);
    CREATE TABLE map_items (
        id      TEXT PRIMARY KEY,
        map     TEXT NOT NULL,
        entity  TEXT,
        data    TEXT NOT NULL
    );
    CREATE INDEX map_items_map ON map_items(map);
    CREATE INDEX map_items_entity ON map_items(entity);
    "#,
];

/// The schema version this build of Mantel writes.
pub const CURRENT: i64 = MIGRATIONS.len() as i64;

/// The version of an open database (0 for a new, empty one).
pub fn version(conn: &Connection) -> rusqlite::Result<i64> {
    let has_meta: bool = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta'",
            [],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);
    if !has_meta {
        return Ok(0);
    }
    let v: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    Ok(v.and_then(|s| s.parse().ok()).unwrap_or(0))
}

/// Run every migration above `from`.
pub fn migrate(conn: &mut Connection, from: i64) -> rusqlite::Result<()> {
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(from as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO meta (key, value) VALUES ('schema_version', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [(i + 1).to_string()],
        )?;
        tx.commit()?;
    }
    Ok(())
}
