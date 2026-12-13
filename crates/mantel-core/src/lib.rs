//! Mantel's data model: entities, links, commands, undo and the player filter.
//!
//! Every change to a campaign is a command applied by the store (design §24).
//! The interface, scripts and the Hearthfire bridge all go through it.

pub mod command;
pub mod filter;
pub mod kinds;
pub mod map;
pub mod model;

pub use command::{Command, CommandError, EntityPatch};
pub use kinds::{FieldDef, FieldType, KindDef, KindRegistry, LinkTypeDef};
pub use map::{Homography, Map, MapItem, Point, Shape};
pub use model::{new_id, DateRange, Day, Entity, EntityBundle, FieldValue, Id, Link, Visibility};

/// Mantel's version, as set in the workspace `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert!(!super::VERSION.is_empty());
    }
}
