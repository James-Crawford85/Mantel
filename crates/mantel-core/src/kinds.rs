//! Kinds of entity and their fields, defined as data (design §6).
//!
//! Built-in kinds are JSON files in `kinds/`, compiled in. Custom kinds
//! (Milestone 8) use the same format, so nothing here is special-cased.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// What kind of value a field holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    Text,
    LongText,
    Number,
    Checkbox,
    Date,
    Image,
    Choice {
        options: Vec<String>,
    },
    MultiChoice {
        options: Vec<String>,
    },
    /// A link to one entity of one of these kinds (any kind if empty).
    EntityLink {
        kinds: Vec<String>,
    },
    EntityLinks {
        kinds: Vec<String>,
    },
}

impl FieldType {
    /// Does `value` fit this type? `null` always fits (an empty field).
    pub fn accepts(&self, value: &serde_json::Value) -> bool {
        use serde_json::Value as V;
        match (self, value) {
            (_, V::Null) => true,
            (FieldType::Text | FieldType::LongText | FieldType::Image, V::String(_)) => true,
            (FieldType::Number | FieldType::Date, V::Number(_)) => true,
            (FieldType::Checkbox, V::Bool(_)) => true,
            (FieldType::Choice { options }, V::String(s)) => options.contains(s),
            (FieldType::MultiChoice { options }, V::Array(a)) => a
                .iter()
                .all(|v| v.as_str().is_some_and(|s| options.iter().any(|o| o == s))),
            (FieldType::EntityLink { .. }, V::String(s)) => uuid::Uuid::parse_str(s).is_ok(),
            (FieldType::EntityLinks { .. }, V::Array(a)) => a
                .iter()
                .all(|v| v.as_str().is_some_and(|s| uuid::Uuid::parse_str(s).is_ok())),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldDef {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub field_type: FieldType,
    /// Can the value change over time (have several dated values)?
    #[serde(default)]
    pub dated: bool,
    #[serde(default)]
    pub help: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KindDef {
    pub id: String,
    pub name: String,
    pub plural: String,
    /// Icon name (Tabler icon set, as used by the interface).
    pub icon: String,
    pub color: String,
    /// Kinds an entity of this kind may sit inside.
    #[serde(default)]
    pub parents: Vec<String>,
    #[serde(default)]
    pub statuses: Vec<String>,
    #[serde(default)]
    pub fields: Vec<FieldDef>,
}

impl KindDef {
    pub fn field(&self, id: &str) -> Option<&FieldDef> {
        self.fields.iter().find(|f| f.id == id)
    }

    /// May an entity of this kind sit inside one of `parent_kind`? `*` in
    /// `parents` allows any kind.
    pub fn allows_parent(&self, parent_kind: &str) -> bool {
        self.parents.iter().any(|p| p == "*" || p == parent_kind)
    }
}

/// A type of link between entities, with the name read from each end
/// (design §6): *member of* from a character, *has member* from a faction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinkTypeDef {
    pub id: String,
    /// Read from the `from` end: "Mira *member of* the Cartographers' Guild".
    pub name: String,
    /// Read from the `to` end: "the Cartographers' Guild *has member* Mira".
    pub inverse: String,
    /// Kinds allowed at each end; `*` allows any.
    pub from: Vec<String>,
    pub to: Vec<String>,
    /// The same both ways (*ally of*): either end may be `from`.
    #[serde(default)]
    pub symmetric: bool,
    /// What the optional number means for this type, if it has one.
    #[serde(default)]
    pub strength: Option<String>,
    /// Kept up to date by Mantel (text mentions), not made by hand.
    #[serde(default)]
    pub system: bool,
}

impl LinkTypeDef {
    /// Can this type link an entity of `from_kind` to one of `to_kind`?
    pub fn allows(&self, from_kind: &str, to_kind: &str) -> bool {
        let fits = |list: &[String], k: &str| list.iter().any(|x| x == "*" || x == k);
        fits(&self.from, from_kind) && fits(&self.to, to_kind)
            || self.symmetric && fits(&self.from, to_kind) && fits(&self.to, from_kind)
    }
}

const BUILT_IN: &[&str] = &[
    include_str!("../kinds/place.json"),
    include_str!("../kinds/character.json"),
    include_str!("../kinds/faction.json"),
    include_str!("../kinds/faith.json"),
    include_str!("../kinds/people.json"),
    include_str!("../kinds/language.json"),
    include_str!("../kinds/commodity.json"),
    include_str!("../kinds/artifact.json"),
    include_str!("../kinds/creature.json"),
    include_str!("../kinds/event.json"),
    include_str!("../kinds/note.json"),
];
const BUILT_IN_LINKS: &str = include_str!("../kinds/links.json");

/// All kinds and link types a campaign knows, by id.
#[derive(Debug, Clone, Default, Serialize)]
pub struct KindRegistry {
    kinds: BTreeMap<String, KindDef>,
    links: BTreeMap<String, LinkTypeDef>,
}

impl KindRegistry {
    /// The kinds and link types that ship with Mantel.
    pub fn built_in() -> Self {
        let mut reg = KindRegistry::default();
        for src in BUILT_IN {
            let kind: KindDef = serde_json::from_str(src).expect("built-in kind is valid JSON");
            reg.kinds.insert(kind.id.clone(), kind);
        }
        let links: Vec<LinkTypeDef> =
            serde_json::from_str(BUILT_IN_LINKS).expect("built-in link types are valid JSON");
        for l in links {
            reg.links.insert(l.id.clone(), l);
        }
        reg
    }

    pub fn get(&self, id: &str) -> Option<&KindDef> {
        self.kinds.get(id)
    }

    pub fn all(&self) -> impl Iterator<Item = &KindDef> {
        self.kinds.values()
    }

    pub fn link_type(&self, id: &str) -> Option<&LinkTypeDef> {
        self.links.get(id)
    }

    pub fn link_types(&self) -> impl Iterator<Item = &LinkTypeDef> {
        self.links.values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn built_in_kinds_load() {
        let reg = KindRegistry::built_in();
        let place = reg.get("place").expect("place kind");
        assert!(place.field("population").unwrap().dated);
        assert!(place.parents.contains(&"place".to_string()));
    }

    #[test]
    fn built_in_data_only_names_kinds_that_exist() {
        let reg = KindRegistry::built_in();
        let known = |k: &str| k == "*" || reg.get(k).is_some();
        assert_eq!(reg.all().count(), 11);
        for kind in reg.all() {
            for p in &kind.parents {
                assert!(known(p), "{}: unknown parent kind {p}", kind.id);
            }
            let mut ids = std::collections::HashSet::new();
            for f in &kind.fields {
                assert!(ids.insert(&f.id), "{}: field {} twice", kind.id, f.id);
                if let FieldType::EntityLink { kinds } | FieldType::EntityLinks { kinds } =
                    &f.field_type
                {
                    for k in kinds {
                        assert!(known(k), "{}.{}: unknown kind {k}", kind.id, f.id);
                    }
                }
            }
        }
        for l in reg.link_types() {
            for k in l.from.iter().chain(&l.to) {
                assert!(known(k), "link {}: unknown kind {k}", l.id);
            }
            if l.symmetric {
                assert_eq!(
                    l.name, l.inverse,
                    "symmetric link {} reads the same both ways",
                    l.id
                );
            }
        }
    }

    #[test]
    fn link_types_check_their_ends() {
        let reg = KindRegistry::built_in();
        let member = reg.link_type("member_of").unwrap();
        assert!(member.allows("character", "faction"));
        assert!(!member.allows("faction", "character"));
        let ally = reg.link_type("ally_of").unwrap();
        assert!(ally.allows("faction", "character") && ally.allows("character", "faction"));
        assert!(reg.link_type("related_to").unwrap().allows("note", "place"));
        assert!(reg.get("note").unwrap().allows_parent("faction"));
        assert!(!reg.get("character").unwrap().allows_parent("place"));
    }

    #[test]
    fn field_types_check_values() {
        let choice = FieldType::Choice {
            options: vec!["city".into()],
        };
        assert!(choice.accepts(&json!("city")));
        assert!(!choice.accepts(&json!("swamp")));
        assert!(choice.accepts(&json!(null)));
        assert!(FieldType::Number.accepts(&json!(12000)));
        assert!(!FieldType::Number.accepts(&json!("12000")));
        let link = FieldType::EntityLink { kinds: vec![] };
        assert!(link.accepts(&json!(uuid::Uuid::new_v4().to_string())));
        assert!(!link.accepts(&json!("not an id")));
    }
}
