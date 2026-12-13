//! Rows of the `maps` and `map_items` tables.

use mantel_core::{Id, Map, MapItem};
use rusqlite::{params, Connection, OptionalExtension};

use crate::StoreError;

fn decode<T: serde::de::DeserializeOwned>(s: &str) -> Result<T, StoreError> {
    serde_json::from_str(s).map_err(|e| StoreError::Corrupt(e.to_string()))
}

fn encode<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).expect("map data serializes")
}

fn list<T: serde::de::DeserializeOwned>(
    conn: &Connection,
    sql: &str,
    arg: Option<String>,
) -> Result<Vec<T>, StoreError> {
    let mut st = conn.prepare_cached(sql)?;
    let rows: Vec<String> = match arg {
        Some(a) => st
            .query_map([a], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?,
        None => st
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?,
    };
    rows.iter().map(|s| decode(s)).collect()
}

pub(crate) fn get_map(conn: &Connection, id: Id) -> Result<Option<Map>, StoreError> {
    let s: Option<String> = conn
        .query_row(
            "SELECT data FROM maps WHERE id = ?1",
            [id.to_string()],
            |r| r.get(0),
        )
        .optional()?;
    s.map(|s| decode(&s)).transpose()
}

pub(crate) fn put_map(conn: &Connection, m: &Map) -> Result<(), StoreError> {
    conn.execute(
        "INSERT OR REPLACE INTO maps (id, place, parent, data) VALUES (?1, ?2, ?3, ?4)",
        params![
            m.id.to_string(),
            m.place.to_string(),
            m.parent.map(|p| p.to_string()),
            encode(m)
        ],
    )?;
    Ok(())
}

pub(crate) fn all_maps(conn: &Connection) -> Result<Vec<Map>, StoreError> {
    list(
        conn,
        "SELECT data FROM maps ORDER BY json_extract(data, '$.created'), id",
        None,
    )
}

pub(crate) fn maps_of_place(conn: &Connection, place: Id) -> Result<Vec<Map>, StoreError> {
    list(
        conn,
        "SELECT data FROM maps WHERE place = ?1 ORDER BY json_extract(data, '$.created'), id",
        Some(place.to_string()),
    )
}

pub(crate) fn child_maps(conn: &Connection, parent: Id) -> Result<Vec<Map>, StoreError> {
    list(
        conn,
        "SELECT data FROM maps WHERE parent = ?1 ORDER BY json_extract(data, '$.created'), id",
        Some(parent.to_string()),
    )
}

pub(crate) fn get_item(conn: &Connection, id: Id) -> Result<Option<MapItem>, StoreError> {
    let s: Option<String> = conn
        .query_row(
            "SELECT data FROM map_items WHERE id = ?1",
            [id.to_string()],
            |r| r.get(0),
        )
        .optional()?;
    s.map(|s| decode(&s)).transpose()
}

pub(crate) fn put_item(conn: &Connection, i: &MapItem) -> Result<(), StoreError> {
    conn.execute(
        "INSERT OR REPLACE INTO map_items (id, map, entity, data) VALUES (?1, ?2, ?3, ?4)",
        params![
            i.id.to_string(),
            i.map.to_string(),
            i.entity.map(|e| e.to_string()),
            encode(i)
        ],
    )?;
    Ok(())
}

pub(crate) fn items_of_map(conn: &Connection, map: Id) -> Result<Vec<MapItem>, StoreError> {
    list(
        conn,
        "SELECT data FROM map_items WHERE map = ?1 ORDER BY rowid",
        Some(map.to_string()),
    )
}

pub(crate) fn items_of_entity(conn: &Connection, entity: Id) -> Result<Vec<MapItem>, StoreError> {
    list(
        conn,
        "SELECT data FROM map_items WHERE entity = ?1 ORDER BY rowid",
        Some(entity.to_string()),
    )
}

pub(crate) fn all_items(conn: &Connection) -> Result<Vec<MapItem>, StoreError> {
    list(conn, "SELECT data FROM map_items ORDER BY rowid", None)
}
