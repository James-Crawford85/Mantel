//! Reading and writing model objects as table rows.

use mantel_core::{DateRange, Entity, FieldValue, Id, Link, Visibility};
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::StoreError;

pub(crate) const ENTITY_COLS: &str =
    "id, kind, name, aliases, summary, body, image, tags, status, visibility, \
     valid_from, valid_to, parent, hearthfire, created, updated";

fn json<T: serde::de::DeserializeOwned>(s: &str) -> rusqlite::Result<T> {
    serde_json::from_str(s).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn id(s: &str) -> rusqlite::Result<Id> {
    uuid::Uuid::parse_str(s).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn opt_id(s: Option<String>) -> rusqlite::Result<Option<Id>> {
    s.as_deref().map(id).transpose()
}

pub(crate) fn to_json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).expect("model types always serialise")
}

pub(crate) fn entity_from_row(r: &Row) -> rusqlite::Result<Entity> {
    Ok(Entity {
        id: id(&r.get::<_, String>(0)?)?,
        kind: r.get(1)?,
        name: r.get(2)?,
        aliases: json(&r.get::<_, String>(3)?)?,
        summary: r.get(4)?,
        body: r.get(5)?,
        image: r.get(6)?,
        tags: json(&r.get::<_, String>(7)?)?,
        status: r.get(8)?,
        visibility: json::<Visibility>(&r.get::<_, String>(9)?)?,
        valid: DateRange {
            from: r.get(10)?,
            to: r.get(11)?,
        },
        parent: opt_id(r.get(12)?)?,
        hearthfire: r
            .get::<_, Option<String>>(13)?
            .as_deref()
            .map(json)
            .transpose()?,
        created: r.get(14)?,
        updated: r.get(15)?,
    })
}

pub(crate) fn get_entity(conn: &Connection, eid: Id) -> Result<Option<Entity>, StoreError> {
    Ok(conn
        .query_row(
            &format!("SELECT {ENTITY_COLS} FROM entities WHERE id = ?1"),
            [eid.to_string()],
            entity_from_row,
        )
        .optional()?)
}

/// Insert, or replace every column of, an entity row.
pub(crate) fn put_entity(conn: &Connection, e: &Entity) -> Result<(), StoreError> {
    conn.execute(
        &format!(
            "INSERT INTO entities ({ENTITY_COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
             ON CONFLICT(id) DO UPDATE SET kind = excluded.kind, name = excluded.name, aliases = excluded.aliases,
               summary = excluded.summary, body = excluded.body, image = excluded.image, tags = excluded.tags,
               status = excluded.status, visibility = excluded.visibility, valid_from = excluded.valid_from,
               valid_to = excluded.valid_to, parent = excluded.parent, hearthfire = excluded.hearthfire,
               created = excluded.created, updated = excluded.updated"
        ),
        params![
            e.id.to_string(),
            e.kind,
            e.name,
            to_json(&e.aliases),
            e.summary,
            e.body,
            e.image,
            to_json(&e.tags),
            e.status,
            to_json(&e.visibility),
            e.valid.from,
            e.valid.to,
            e.parent.map(|p| p.to_string()),
            e.hearthfire.as_ref().map(to_json),
            e.created,
            e.updated,
        ],
    )?;
    Ok(())
}

const VALUE_COLS: &str = "id, entity, field, value, valid_from, valid_to, visibility";

fn value_from_row(r: &Row) -> rusqlite::Result<FieldValue> {
    Ok(FieldValue {
        id: id(&r.get::<_, String>(0)?)?,
        entity: id(&r.get::<_, String>(1)?)?,
        field: r.get(2)?,
        value: json(&r.get::<_, String>(3)?)?,
        valid: DateRange {
            from: r.get(4)?,
            to: r.get(5)?,
        },
        visibility: json(&r.get::<_, String>(6)?)?,
    })
}

pub(crate) fn get_value(conn: &Connection, vid: Id) -> Result<Option<FieldValue>, StoreError> {
    Ok(conn
        .query_row(
            &format!("SELECT {VALUE_COLS} FROM field_values WHERE id = ?1"),
            [vid.to_string()],
            value_from_row,
        )
        .optional()?)
}

pub(crate) fn values_of(conn: &Connection, eid: Id) -> Result<Vec<FieldValue>, StoreError> {
    let mut st = conn.prepare_cached(&format!(
        "SELECT {VALUE_COLS} FROM field_values WHERE entity = ?1 ORDER BY field, valid_from"
    ))?;
    let rows = st.query_map([eid.to_string()], value_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every field value of every entity of one kind (for list views).
pub(crate) fn values_of_kind(conn: &Connection, kind: &str) -> Result<Vec<FieldValue>, StoreError> {
    let mut st = conn.prepare_cached(&format!(
        "SELECT {} FROM field_values fv JOIN entities e ON e.id = fv.entity
         WHERE e.kind = ?1 ORDER BY fv.entity, fv.field, fv.valid_from",
        VALUE_COLS
            .split(", ")
            .map(|c| format!("fv.{c}"))
            .collect::<Vec<_>>()
            .join(", ")
    ))?;
    let rows = st.query_map([kind], value_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn put_value(conn: &Connection, v: &FieldValue) -> Result<(), StoreError> {
    conn.execute(
        &format!(
            "INSERT OR REPLACE INTO field_values ({VALUE_COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
        ),
        params![
            v.id.to_string(),
            v.entity.to_string(),
            v.field,
            to_json(&v.value),
            v.valid.from,
            v.valid.to,
            to_json(&v.visibility),
        ],
    )?;
    Ok(())
}

const LINK_COLS: &str =
    "id, from_id, to_id, type, strength, valid_from, valid_to, visibility, note";

fn link_from_row(r: &Row) -> rusqlite::Result<Link> {
    Ok(Link {
        id: id(&r.get::<_, String>(0)?)?,
        from: id(&r.get::<_, String>(1)?)?,
        to: id(&r.get::<_, String>(2)?)?,
        link_type: r.get(3)?,
        strength: r.get(4)?,
        valid: DateRange {
            from: r.get(5)?,
            to: r.get(6)?,
        },
        visibility: json(&r.get::<_, String>(7)?)?,
        note: r.get(8)?,
    })
}

pub(crate) fn get_link(conn: &Connection, lid: Id) -> Result<Option<Link>, StoreError> {
    Ok(conn
        .query_row(
            &format!("SELECT {LINK_COLS} FROM links WHERE id = ?1"),
            [lid.to_string()],
            link_from_row,
        )
        .optional()?)
}

pub(crate) fn links_of(conn: &Connection, eid: Id) -> Result<Vec<Link>, StoreError> {
    let mut st = conn.prepare_cached(&format!(
        "SELECT {LINK_COLS} FROM links WHERE from_id = ?1 OR to_id = ?1 ORDER BY type"
    ))?;
    let rows = st.query_map([eid.to_string()], link_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn put_link(conn: &Connection, l: &Link) -> Result<(), StoreError> {
    conn.execute(
        &format!("INSERT OR REPLACE INTO links ({LINK_COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"),
        params![
            l.id.to_string(),
            l.from.to_string(),
            l.to.to_string(),
            l.link_type,
            l.strength,
            l.valid.from,
            l.valid.to,
            to_json(&l.visibility),
            l.note,
        ],
    )?;
    Ok(())
}

/// Every field value and every link in the campaign (for exports).
pub(crate) fn all_values(conn: &Connection) -> Result<Vec<FieldValue>, StoreError> {
    let mut st = conn.prepare(&format!(
        "SELECT {VALUE_COLS} FROM field_values ORDER BY entity, field, valid_from"
    ))?;
    let rows = st.query_map([], value_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn all_links(conn: &Connection) -> Result<Vec<Link>, StoreError> {
    let mut st = conn.prepare(&format!(
        "SELECT {LINK_COLS} FROM links ORDER BY from_id, type"
    ))?;
    let rows = st.query_map([], link_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
