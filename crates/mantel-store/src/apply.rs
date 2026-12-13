//! Applying commands to the database. Each apply returns the command that
//! undoes it, computed from the state just before the change.

use std::collections::BTreeSet;

use mantel_core::command::{validate_entity, validate_value};
use mantel_core::{Command, CommandError, Entity, EntityBundle, EntityPatch, Id, KindRegistry};
use rusqlite::Connection;
use serde::Serialize;

use crate::rows::{
    get_entity, get_link, get_value, links_of, put_entity, put_link, put_value, values_of,
};
use crate::StoreError;

/// What a command (or an undo or redo) changed, for the interface to refresh.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Changes {
    /// Entities created or changed, including ones whose values or links changed.
    pub entities: BTreeSet<Id>,
    /// Entities removed.
    pub deleted: BTreeSet<Id>,
}

impl Changes {
    fn touched(&mut self, id: Id) {
        self.deleted.remove(&id);
        self.entities.insert(id);
    }
    fn removed(&mut self, id: Id) {
        self.entities.remove(&id);
        self.deleted.insert(id);
    }
}

pub(crate) struct Ctx<'a> {
    pub conn: &'a Connection,
    pub kinds: &'a KindRegistry,
    pub now: i64,
    pub changes: Changes,
}

fn require_entity(conn: &Connection, id: Id) -> Result<Entity, StoreError> {
    get_entity(conn, id)?.ok_or(StoreError::Command(CommandError::NotFound(id)))
}

/// Check that `parent` may hold an entity of `child`'s kind and that it wouldn't make a loop.
fn check_parent(ctx: &Ctx, child: &Entity) -> Result<(), StoreError> {
    let Some(pid) = child.parent else {
        return Ok(());
    };
    let parent = require_entity(ctx.conn, pid)?;
    let kind = ctx
        .kinds
        .get(&child.kind)
        .ok_or_else(|| CommandError::UnknownKind(child.kind.clone()))?;
    if !kind.allows_parent(&parent.kind) {
        let pname = ctx
            .kinds
            .get(&parent.kind)
            .map_or(parent.kind.clone(), |k| k.name.to_lowercase());
        return Err(CommandError::BadParent {
            child: kind.name.to_lowercase(),
            parent: pname,
        }
        .into());
    }
    let mut cur = Some(parent);
    while let Some(e) = cur {
        if e.id == child.id {
            return Err(CommandError::ParentCycle.into());
        }
        cur = match e.parent {
            Some(p) => get_entity(ctx.conn, p)?,
            None => None,
        };
    }
    Ok(())
}

pub(crate) fn apply(ctx: &mut Ctx, cmd: &Command) -> Result<Command, StoreError> {
    match cmd {
        Command::CreateEntity { entity } => {
            validate_entity(entity, ctx.kinds)?;
            if get_entity(ctx.conn, entity.id)?.is_some() {
                return Err(CommandError::Exists(entity.id).into());
            }
            check_parent(ctx, entity)?;
            let mut e = entity.clone();
            e.created = ctx.now;
            e.updated = ctx.now;
            put_entity(ctx.conn, &e)?;
            ctx.changes.touched(e.id);
            Ok(Command::DeleteEntity { id: e.id })
        }
        Command::UpdateEntity { id, patch } => {
            let before = require_entity(ctx.conn, *id)?;
            let mut after = before.clone();
            patch.apply_to(&mut after);
            validate_entity(&after, ctx.kinds)?;
            if patch.parent.is_some() {
                check_parent(ctx, &after)?;
            }
            after.updated = ctx.now;
            put_entity(ctx.conn, &after)?;
            ctx.changes.touched(*id);
            Ok(Command::UpdateEntity {
                id: *id,
                patch: patch.inverse(&before),
            })
        }
        Command::DeleteEntity { id } => {
            let entity = require_entity(ctx.conn, *id)?;
            // Children move up to this entity's parent, so nothing is orphaned.
            let mut undo = Vec::new();
            let children: Vec<String> = {
                let mut st = ctx
                    .conn
                    .prepare_cached("SELECT id FROM entities WHERE parent = ?1")?;
                let rows = st.query_map([id.to_string()], |r| r.get(0))?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            for child in children {
                let child = uuid::Uuid::parse_str(&child)
                    .map_err(|e| StoreError::Corrupt(e.to_string()))?;
                let patch = EntityPatch {
                    parent: Some(entity.parent),
                    ..Default::default()
                };
                undo.push(apply(ctx, &Command::UpdateEntity { id: child, patch })?);
            }
            let bundle = EntityBundle {
                values: values_of(ctx.conn, *id)?,
                links: links_of(ctx.conn, *id)?,
                entity,
            };
            ctx.conn.execute(
                "DELETE FROM field_values WHERE entity = ?1",
                [id.to_string()],
            )?;
            ctx.conn.execute(
                "DELETE FROM links WHERE from_id = ?1 OR to_id = ?1",
                [id.to_string()],
            )?;
            ctx.conn
                .execute("DELETE FROM entities WHERE id = ?1", [id.to_string()])?;
            for l in &bundle.links {
                ctx.changes
                    .touched(if l.from == *id { l.to } else { l.from });
            }
            ctx.changes.removed(*id);
            undo.push(Command::RestoreEntity {
                bundle: Box::new(bundle),
            });
            undo.reverse();
            Ok(if undo.len() == 1 {
                undo.pop().expect("one command")
            } else {
                Command::Batch { commands: undo }
            })
        }
        Command::RestoreEntity { bundle } => {
            let e = &bundle.entity;
            if get_entity(ctx.conn, e.id)?.is_some() {
                return Err(CommandError::Exists(e.id).into());
            }
            put_entity(ctx.conn, e)?;
            for v in &bundle.values {
                put_value(ctx.conn, v)?;
            }
            for l in &bundle.links {
                put_link(ctx.conn, l)?;
                ctx.changes
                    .touched(if l.from == e.id { l.to } else { l.from });
            }
            ctx.changes.touched(e.id);
            Ok(Command::DeleteEntity { id: e.id })
        }
        Command::PutFieldValue { value } => {
            let owner = require_entity(ctx.conn, value.entity)?;
            validate_value(value, &owner.kind, ctx.kinds)?;
            let before = get_value(ctx.conn, value.id)?;
            put_value(ctx.conn, value)?;
            ctx.changes.touched(value.entity);
            if let Some(b) = &before {
                ctx.changes.touched(b.entity);
            }
            Ok(match before {
                Some(b) => Command::PutFieldValue { value: b },
                None => Command::DeleteFieldValue { id: value.id },
            })
        }
        Command::DeleteFieldValue { id } => {
            let before = get_value(ctx.conn, *id)?.ok_or(CommandError::NotFound(*id))?;
            ctx.conn
                .execute("DELETE FROM field_values WHERE id = ?1", [id.to_string()])?;
            ctx.changes.touched(before.entity);
            Ok(Command::PutFieldValue { value: before })
        }
        Command::PutLink { link } => {
            let from = require_entity(ctx.conn, link.from)?;
            let to = require_entity(ctx.conn, link.to)?;
            if link.from == link.to {
                return Err(CommandError::SelfLink.into());
            }
            let lt = ctx
                .kinds
                .link_type(&link.link_type)
                .ok_or_else(|| CommandError::UnknownLinkType(link.link_type.clone()))?;
            if !lt.allows(&from.kind, &to.kind) {
                let name = |k: &str| {
                    ctx.kinds
                        .get(k)
                        .map_or(k.to_string(), |d| d.name.to_lowercase())
                };
                return Err(CommandError::BadLinkEnds {
                    link: lt.name.clone(),
                    from: name(&from.kind),
                    to: name(&to.kind),
                }
                .into());
            }
            if !link.valid.is_valid() {
                return Err(CommandError::BadRange.into());
            }
            let before = get_link(ctx.conn, link.id)?;
            put_link(ctx.conn, link)?;
            ctx.changes.touched(link.from);
            ctx.changes.touched(link.to);
            if let Some(b) = &before {
                ctx.changes.touched(b.from);
                ctx.changes.touched(b.to);
            }
            Ok(match before {
                Some(b) => Command::PutLink { link: b },
                None => Command::DeleteLink { id: link.id },
            })
        }
        Command::DeleteLink { id } => {
            let before = get_link(ctx.conn, *id)?.ok_or(CommandError::NotFound(*id))?;
            ctx.conn
                .execute("DELETE FROM links WHERE id = ?1", [id.to_string()])?;
            ctx.changes.touched(before.from);
            ctx.changes.touched(before.to);
            Ok(Command::PutLink { link: before })
        }
        Command::Batch { commands } => {
            let mut undo = Vec::with_capacity(commands.len());
            for c in commands {
                undo.push(apply(ctx, c)?);
            }
            undo.reverse();
            Ok(Command::Batch { commands: undo })
        }
    }
}
