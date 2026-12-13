//! Commands: the only way a campaign changes (design §24).
//!
//! The interface, scripts, imports and the Hearthfire bridge all send
//! commands. The store applies them in a transaction and records each with its
//! inverse, which is what undo and redo replay.

use serde::{Deserialize, Deserializer, Serialize};

use crate::kinds::KindRegistry;
use crate::map::{Map, MapItem};
use crate::model::{DateRange, Entity, EntityBundle, FieldValue, Id, Link, Visibility};

/// One change to a campaign.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    /// Add an entity (fails if the id exists).
    CreateEntity {
        entity: Entity,
    },
    /// Change some of an entity's own properties.
    UpdateEntity {
        id: Id,
        patch: EntityPatch,
    },
    /// Remove an entity with its field values and links.
    DeleteEntity {
        id: Id,
    },
    /// Put back an entity with its field values and links (the inverse of a delete).
    RestoreEntity {
        bundle: Box<EntityBundle>,
    },
    /// Insert or replace a field value (by its id).
    PutFieldValue {
        value: FieldValue,
    },
    DeleteFieldValue {
        id: Id,
    },
    /// Insert or replace a link (by its id).
    PutLink {
        link: Link,
    },
    DeleteLink {
        id: Id,
    },
    /// Insert or replace a map (by its id).
    PutMap {
        map: Map,
    },
    /// Remove a map with everything drawn on it. Maps anchored in it stay,
    /// unanchored.
    DeleteMap {
        id: Id,
    },
    /// Insert or replace a pin or other map item (by its id).
    PutMapItem {
        item: MapItem,
    },
    DeleteMapItem {
        id: Id,
    },
    /// Several commands applied together, undone together.
    Batch {
        commands: Vec<Command>,
    },
}

/// The properties of an entity to change. Missing fields are left alone; for
/// optional properties, `null` clears them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EntityPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aliases: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub image: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub status: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<Visibility>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid: Option<DateRange>,
    #[serde(
        default,
        deserialize_with = "double_option",
        skip_serializing_if = "Option::is_none"
    )]
    pub parent: Option<Option<Id>>,
}

/// Tells a missing field (`None`) from an explicit `null` (`Some(None)`).
fn double_option<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

impl EntityPatch {
    /// One patch with the effect of `self` followed by `later`.
    pub fn then(self, later: EntityPatch) -> EntityPatch {
        EntityPatch {
            name: later.name.or(self.name),
            aliases: later.aliases.or(self.aliases),
            summary: later.summary.or(self.summary),
            body: later.body.or(self.body),
            image: later.image.or(self.image),
            tags: later.tags.or(self.tags),
            status: later.status.or(self.status),
            visibility: later.visibility.or(self.visibility),
            valid: later.valid.or(self.valid),
            parent: later.parent.or(self.parent),
        }
    }
}

impl Command {
    /// One command with the effect of `self` followed by `later`. Two updates
    /// of the same entity become one update; anything else becomes a batch.
    pub fn then(self, later: Command) -> Command {
        match (self, later) {
            (
                Command::UpdateEntity { id: a, patch: pa },
                Command::UpdateEntity { id: b, patch: pb },
            ) if a == b => Command::UpdateEntity {
                id: a,
                patch: pa.then(pb),
            },
            (first, second) => {
                let mut commands = Vec::new();
                for c in [first, second] {
                    match c {
                        Command::Batch { commands: inner } => commands.extend(inner),
                        c => commands.push(c),
                    }
                }
                Command::Batch { commands }
            }
        }
    }
}

impl EntityPatch {
    /// Apply to an entity in memory.
    pub fn apply_to(&self, e: &mut Entity) {
        if let Some(v) = &self.name {
            e.name = v.clone();
        }
        if let Some(v) = &self.aliases {
            e.aliases = v.clone();
        }
        if let Some(v) = &self.summary {
            e.summary = v.clone();
        }
        if let Some(v) = &self.body {
            e.body = v.clone();
        }
        if let Some(v) = &self.image {
            e.image = v.clone();
        }
        if let Some(v) = &self.tags {
            e.tags = v.clone();
        }
        if let Some(v) = &self.status {
            e.status = v.clone();
        }
        if let Some(v) = &self.visibility {
            e.visibility = v.clone();
        }
        if let Some(v) = &self.valid {
            e.valid = *v;
        }
        if let Some(v) = &self.parent {
            e.parent = *v;
        }
    }

    /// The patch that puts back what applying `self` to `before` changes.
    pub fn inverse(&self, before: &Entity) -> EntityPatch {
        EntityPatch {
            name: self.name.as_ref().map(|_| before.name.clone()),
            aliases: self.aliases.as_ref().map(|_| before.aliases.clone()),
            summary: self.summary.as_ref().map(|_| before.summary.clone()),
            body: self.body.as_ref().map(|_| before.body.clone()),
            image: self.image.as_ref().map(|_| before.image.clone()),
            tags: self.tags.as_ref().map(|_| before.tags.clone()),
            status: self.status.as_ref().map(|_| before.status.clone()),
            visibility: self.visibility.as_ref().map(|_| before.visibility.clone()),
            valid: self.valid.map(|_| before.valid),
            parent: self.parent.map(|_| before.parent),
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == EntityPatch::default()
    }
}

/// Why a command was refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CommandError {
    #[error("there is no kind called “{0}”")]
    UnknownKind(String),
    #[error("a name can't be empty")]
    EmptyName,
    #[error("the {kind} kind has no field “{field}”")]
    UnknownField { kind: String, field: String },
    #[error("that value doesn't fit the field “{0}”")]
    BadValue(String),
    #[error("the field “{0}” can't change over time, so its value can't have dates")]
    NotDated(String),
    #[error("a date range must start before it ends")]
    BadRange,
    #[error("the status “{0}” isn't one of this kind's statuses")]
    BadStatus(String),
    #[error("a {child} can't be placed inside a {parent}")]
    BadParent { child: String, parent: String },
    #[error("that would put something inside itself")]
    ParentCycle,
    #[error("nothing found with id {0}")]
    NotFound(Id),
    #[error("something with id {0} already exists")]
    Exists(Id),
    #[error("there is no link type called “{0}”")]
    UnknownLinkType(String),
    #[error("“{link}” can't link a {from} to a {to}")]
    BadLinkEnds {
        link: String,
        from: String,
        to: String,
    },
    #[error("something can't be linked to itself")]
    SelfLink,
    #[error("a map must belong to a place, not a {0}")]
    MapOwner(String),
    #[error("a map needs a size of at least one pixel")]
    MapSize,
    #[error("a map's corners must make a shape that doesn't fold over itself")]
    BadAnchor,
    #[error("that would put a map inside itself")]
    MapCycle,
    #[error("map positions must be numbers")]
    BadPoint,
}

/// Checks that need only the command and the kinds (the store checks the rest).
pub fn validate_entity(e: &Entity, kinds: &KindRegistry) -> Result<(), CommandError> {
    let kind = kinds
        .get(&e.kind)
        .ok_or_else(|| CommandError::UnknownKind(e.kind.clone()))?;
    if e.name.trim().is_empty() {
        return Err(CommandError::EmptyName);
    }
    if !e.valid.is_valid() {
        return Err(CommandError::BadRange);
    }
    if let Some(s) = &e.status {
        if !kind.statuses.contains(s) {
            return Err(CommandError::BadStatus(s.clone()));
        }
    }
    Ok(())
}

/// Check a field value against its entity's kind.
pub fn validate_value(
    v: &FieldValue,
    kind_id: &str,
    kinds: &KindRegistry,
) -> Result<(), CommandError> {
    let kind = kinds
        .get(kind_id)
        .ok_or_else(|| CommandError::UnknownKind(kind_id.to_string()))?;
    let field = kind
        .field(&v.field)
        .ok_or_else(|| CommandError::UnknownField {
            kind: kind.name.clone(),
            field: v.field.clone(),
        })?;
    if !field.field_type.accepts(&v.value) {
        return Err(CommandError::BadValue(field.name.clone()));
    }
    if !v.valid.is_valid() {
        return Err(CommandError::BadRange);
    }
    if !field.dated && !v.valid.is_always() {
        return Err(CommandError::NotDated(field.name.clone()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_tells_missing_from_null() {
        let p: EntityPatch = serde_json::from_str(r#"{"name":"Greywatch","image":null}"#).unwrap();
        assert_eq!(p.name.as_deref(), Some("Greywatch"));
        assert_eq!(p.image, Some(None));
        assert_eq!(p.status, None);
    }

    #[test]
    fn patch_inverse_restores() {
        let mut e = Entity::new("place", "Greywatch");
        e.summary = "A border fort".into();
        let before = e.clone();
        let p = EntityPatch {
            name: Some("Greywatch Keep".into()),
            parent: Some(Some(crate::model::new_id())),
            ..Default::default()
        };
        let inv = p.inverse(&e);
        p.apply_to(&mut e);
        assert_eq!(e.name, "Greywatch Keep");
        inv.apply_to(&mut e);
        assert_eq!(e, before);
    }

    #[test]
    fn commands_round_trip_as_json() {
        let c = Command::Batch {
            commands: vec![
                Command::CreateEntity {
                    entity: Entity::new("place", "Vael"),
                },
                Command::DeleteLink {
                    id: crate::model::new_id(),
                },
            ],
        };
        let s = serde_json::to_string(&c).unwrap();
        assert!(s.contains(r#""cmd":"batch""#));
        assert_eq!(serde_json::from_str::<Command>(&s).unwrap(), c);
    }

    #[test]
    fn values_are_checked_against_the_kind() {
        let kinds = KindRegistry::built_in();
        let mut v = FieldValue {
            id: crate::model::new_id(),
            entity: crate::model::new_id(),
            field: "population".into(),
            value: serde_json::json!(5000),
            valid: DateRange {
                from: Some(100),
                to: None,
            },
            visibility: Visibility::GmOnly,
        };
        assert!(validate_value(&v, "place", &kinds).is_ok());
        v.field = "features".into();
        v.value = serde_json::json!("caves");
        assert_eq!(
            validate_value(&v, "place", &kinds),
            Err(CommandError::NotDated("Notable features".into()))
        );
        v.field = "nope".into();
        assert!(matches!(
            validate_value(&v, "place", &kinds),
            Err(CommandError::UnknownField { .. })
        ));
    }
}
