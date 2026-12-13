//! The objects a campaign is made of: entities, their field values, and links.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Ids are random UUIDs, written as strings.
pub type Id = uuid::Uuid;

/// A new random id.
pub fn new_id() -> Id {
    uuid::Uuid::new_v4()
}

/// An in-world date as a whole number of days from the campaign's epoch (day 0).
/// Calendars (`mantel-calendar`) turn days into named dates and back.
pub type Day = i64;

/// When something exists or holds. `from` is included, `to` is not; `None` means open-ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DateRange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Day>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Day>,
}

impl DateRange {
    /// Always true: no start and no end.
    pub const ALWAYS: DateRange = DateRange {
        from: None,
        to: None,
    };

    pub fn contains(&self, day: Day) -> bool {
        self.from.is_none_or(|f| day >= f) && self.to.is_none_or(|t| day < t)
    }

    pub fn is_always(&self) -> bool {
        self.from.is_none() && self.to.is_none()
    }

    /// `from` must come before `to` when both are set.
    pub fn is_valid(&self) -> bool {
        match (self.from, self.to) {
            (Some(f), Some(t)) => f < t,
            _ => true,
        }
    }
}

/// Who may see something (design §7). Ordered from least to most visible
/// for the whole party; `KnownTo` sits between `NameOnly` and `Known`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "level", rename_all = "snake_case")]
pub enum Visibility {
    /// Never shown to players. The default for everything new.
    #[default]
    GmOnly,
    /// Players know it exists: name and image only.
    NameOnly,
    /// Shown to these player characters (entity ids of PCs).
    KnownTo { characters: Vec<Id> },
    /// Shown to the whole party.
    Known,
}

/// Anything the GM writes about: a place, character, faction, quest...
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub id: Id,
    /// A kind id from the kind registry, e.g. `place`.
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub summary: String,
    /// Rich text as Markdown with Mantel's extensions (design §7).
    #[serde(default)]
    pub body: String,
    /// Asset name (content hash) of the main image.
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// One of the kind's statuses, if it has any.
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub visibility: Visibility,
    #[serde(default)]
    pub valid: DateRange,
    /// The entity this one sits inside: a city's country, a sub-faction's faction.
    #[serde(default)]
    pub parent: Option<Id>,
    /// Links to Hearthfire records (filled in by the bridge, Milestone 6).
    #[serde(default)]
    pub hearthfire: Option<Value>,
    /// Real-world times, Unix milliseconds. Set by the store.
    #[serde(default)]
    pub created: i64,
    #[serde(default)]
    pub updated: i64,
}

impl Entity {
    /// A new entity of a kind with a name, everything else default.
    pub fn new(kind: impl Into<String>, name: impl Into<String>) -> Self {
        Entity {
            id: new_id(),
            kind: kind.into(),
            name: name.into(),
            aliases: vec![],
            summary: String::new(),
            body: String::new(),
            image: None,
            tags: vec![],
            status: None,
            visibility: Visibility::default(),
            valid: DateRange::default(),
            parent: None,
            hearthfire: None,
            created: 0,
            updated: 0,
        }
    }
}

/// The value of one of an entity's fields, for a date range. A field can have
/// several values over time (a city's population by year).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldValue {
    pub id: Id,
    pub entity: Id,
    /// A field id from the entity's kind.
    pub field: String,
    pub value: Value,
    #[serde(default)]
    pub valid: DateRange,
    #[serde(default)]
    pub visibility: Visibility,
}

/// A typed connection between two entities (design §6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub id: Id,
    pub from: Id,
    pub to: Id,
    /// A link type id, e.g. `member_of`.
    #[serde(rename = "type")]
    pub link_type: String,
    /// Optional number: influence %, loyalty, trade volume.
    #[serde(default)]
    pub strength: Option<f64>,
    #[serde(default)]
    pub valid: DateRange,
    #[serde(default)]
    pub visibility: Visibility,
    #[serde(default)]
    pub note: String,
}

/// An entity with everything attached to it: what deleting it removes, and
/// what restoring it puts back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityBundle {
    pub entity: Entity,
    #[serde(default)]
    pub values: Vec<FieldValue>,
    /// Links from or to the entity.
    #[serde(default)]
    pub links: Vec<Link>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_range_contains() {
        let r = DateRange {
            from: Some(10),
            to: Some(20),
        };
        assert!(!r.contains(9));
        assert!(r.contains(10));
        assert!(r.contains(19));
        assert!(!r.contains(20));
        assert!(DateRange::ALWAYS.contains(i64::MIN));
        assert!(DateRange {
            from: None,
            to: Some(0)
        }
        .contains(-5));
    }

    #[test]
    fn visibility_serialises_with_a_level_tag() {
        let v = Visibility::KnownTo { characters: vec![] };
        assert_eq!(
            serde_json::to_string(&v).unwrap(),
            r#"{"level":"known_to","characters":[]}"#
        );
        let d: Visibility = serde_json::from_str(r#"{"level":"gm_only"}"#).unwrap();
        assert_eq!(d, Visibility::GmOnly);
    }
}
