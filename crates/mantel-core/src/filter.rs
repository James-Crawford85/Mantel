//! The player filter (design §7): the single way player-facing data is made.
//!
//! Player preview, exports and everything pushed to Hearthfire go through
//! these functions. Nothing for players is built any other way.

use crate::model::{Entity, EntityBundle, Id, Visibility};

/// Who is looking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    /// The whole party: only what everyone knows.
    Party,
    /// One player character (its entity id): what the party knows plus what this character knows.
    Character(Id),
}

/// How much of something an audience may see.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sight {
    Hidden,
    NameOnly,
    Full,
}

pub fn sight(v: &Visibility, audience: Audience) -> Sight {
    match v {
        Visibility::GmOnly => Sight::Hidden,
        Visibility::NameOnly => Sight::NameOnly,
        Visibility::Known => Sight::Full,
        Visibility::KnownTo { characters } => match audience {
            Audience::Character(c) if characters.contains(&c) => Sight::Full,
            _ => Sight::Hidden,
        },
    }
}

/// The player-safe version of an entity with its values and links, or `None`
/// if the audience may not see it at all. Links are kept only when the link
/// and the entity at its other end are both visible; the caller passes the
/// visibility of other ends through `other_end`.
pub fn player_bundle(
    b: &EntityBundle,
    audience: Audience,
    other_end: impl Fn(Id) -> Sight,
) -> Option<EntityBundle> {
    let s = sight(&b.entity.visibility, audience);
    if s == Sight::Hidden {
        return None;
    }
    let entity = player_entity(&b.entity, s, audience);
    if s == Sight::NameOnly {
        return Some(EntityBundle {
            entity,
            values: vec![],
            links: vec![],
        });
    }
    let values = b
        .values
        .iter()
        .filter(|v| sight(&v.visibility, audience) == Sight::Full)
        .cloned()
        .collect();
    let links = b
        .links
        .iter()
        .filter(|l| {
            let other = if l.from == b.entity.id { l.to } else { l.from };
            sight(&l.visibility, audience) == Sight::Full && other_end(other) > Sight::Hidden
        })
        .cloned()
        .collect();
    Some(EntityBundle {
        entity,
        values,
        links,
    })
}

fn player_entity(e: &Entity, s: Sight, audience: Audience) -> Entity {
    let mut out = Entity::new(e.kind.clone(), e.name.clone());
    out.id = e.id;
    out.image = e.image.clone();
    out.visibility = e.visibility.clone();
    if s == Sight::Full {
        out.aliases = e.aliases.clone();
        out.summary = e.summary.clone();
        out.body = strip_secrets(&e.body, audience);
        out.tags = e.tags.clone();
        out.status = e.status.clone();
        out.valid = e.valid;
        out.parent = e.parent;
    }
    out
}

/// Remove secret blocks from Markdown text. Blocks are fenced lines:
///
/// ```text
/// :::secret
/// Only the GM sees this.
/// :::
/// :::known-to <character id> <character id>
/// Only these characters (and the GM) see this.
/// :::
/// ```
///
/// Fences are three or more colons; the editor writes outer blocks with more
/// colons than the blocks inside them, and a closing fence closes the
/// innermost open block whose fence is no longer than it. Other fenced blocks
/// (such as `:::callout read-aloud`) are kept, with their contents filtered.
/// Lines inside code blocks (``` or ~~~) are never read as fences.
///
/// Blocks can nest. An unclosed block hides everything to the end, so a typo
/// never leaks a secret.
pub fn strip_secrets(body: &str, audience: Audience) -> String {
    struct Open {
        colons: usize,
        /// Does this audience see the contents?
        shown: bool,
        /// Are the fence lines themselves kept (a non-secret block)?
        keep_fences: bool,
    }
    let mut out = String::with_capacity(body.len());
    let mut stack: Vec<Open> = Vec::new();
    // The code fence we're inside, if any: its character and length.
    let mut code: Option<(char, usize)> = None;
    let visible = |stack: &[Open]| stack.iter().all(|o| o.shown);
    for line in body.split_inclusive('\n') {
        let t = line.trim();
        if let Some((ch, len)) = code {
            if t.chars().take_while(|&c| c == ch).count() >= len
                && t.trim_start_matches(ch).trim().is_empty()
            {
                code = None;
            }
            if visible(&stack) {
                out.push_str(line);
            }
            continue;
        }
        for ch in ['`', '~'] {
            let n = t.chars().take_while(|&c| c == ch).count();
            if n >= 3 {
                code = Some((ch, n));
            }
        }
        let colons = t.chars().take_while(|&c| c == ':').count();
        if code.is_none() && colons >= 3 {
            let rest = t[colons..].trim();
            if rest.is_empty() {
                // A fence closes the innermost block if it's at least as long
                // as that block's opening fence (as Markdown parsers do);
                // otherwise it's an ordinary line inside the block.
                if let Some(closing) = stack.pop_if(|o| o.colons <= colons) {
                    if closing.keep_fences && visible(&stack) {
                        out.push_str(line);
                    }
                    continue;
                }
            } else {
                let word = rest.split_whitespace().next().unwrap_or("");
                let (shown, keep_fences) = match word {
                    "secret" => (false, false),
                    "known-to" => {
                        let shown = match audience {
                            Audience::Character(c) => rest
                                .split_whitespace()
                                .skip(1)
                                .any(|s| uuid::Uuid::parse_str(s).is_ok_and(|id| id == c)),
                            Audience::Party => false,
                        };
                        (shown, false)
                    }
                    _ => (true, true),
                };
                let keep = keep_fences && visible(&stack);
                stack.push(Open {
                    colons,
                    shown,
                    keep_fences,
                });
                if keep {
                    out.push_str(line);
                }
                continue;
            }
        }
        if visible(&stack) {
            out.push_str(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{new_id, DateRange, FieldValue, Link};

    #[test]
    fn secrets_are_removed() {
        let pc = new_id();
        let body = format!(
            "Public.\n:::secret\nThe duke is a cultist.\n:::\nMore public.\n:::known-to {pc}\nYou saw the duke at the shrine.\n:::secret\nHe saw you too.\n:::\n:::\nEnd.\n"
        );
        assert_eq!(
            strip_secrets(&body, Audience::Party),
            "Public.\nMore public.\nEnd.\n"
        );
        assert_eq!(
            strip_secrets(&body, Audience::Character(pc)),
            "Public.\nMore public.\nYou saw the duke at the shrine.\nEnd.\n"
        );
    }

    #[test]
    fn other_blocks_inside_a_secret_cannot_end_it() {
        let body = "Public.\n::::secret\nHidden.\n:::callout read-aloud\nHidden read-aloud.\n:::\nStill hidden.\n::::\nPublic again.\n";
        assert_eq!(
            strip_secrets(body, Audience::Party),
            "Public.\nPublic again.\n"
        );
    }

    #[test]
    fn callouts_are_kept_and_filtered_inside() {
        let body = "::::callout read-aloud\nYou enter the hall.\n:::secret\nThe floor is trapped.\n:::\nTorches burn.\n::::\n";
        assert_eq!(
            strip_secrets(body, Audience::Party),
            "::::callout read-aloud\nYou enter the hall.\nTorches burn.\n::::\n"
        );
    }

    #[test]
    fn fences_in_code_blocks_are_text() {
        let body = ":::secret\n```\n:::\nnot a close\n```\nHidden.\n:::\nShown.\n```\n:::secret\n```\nShown too.\n";
        assert_eq!(
            strip_secrets(body, Audience::Party),
            "Shown.\n```\n:::secret\n```\nShown too.\n"
        );
    }

    #[test]
    fn a_short_fence_cannot_close_a_longer_block() {
        // Inside a 4-colon secret, a 3-colon line is just text; nothing leaks.
        let body = "::::secret\nHidden.\n:::\nStill hidden.\n::::\nShown.\n";
        assert_eq!(strip_secrets(body, Audience::Party), "Shown.\n");
    }

    #[test]
    fn an_unclosed_secret_hides_the_rest() {
        assert_eq!(strip_secrets("A\n:::secret\nB\nC", Audience::Party), "A\n");
    }

    #[test]
    fn gm_only_is_hidden_and_name_only_is_bare() {
        let mut e = Entity::new("place", "Greywatch");
        e.summary = "Secret base".into();
        let b = EntityBundle {
            entity: e.clone(),
            values: vec![],
            links: vec![],
        };
        assert!(player_bundle(&b, Audience::Party, |_| Sight::Full).is_none());
        let mut b2 = b.clone();
        b2.entity.visibility = Visibility::NameOnly;
        let p = player_bundle(&b2, Audience::Party, |_| Sight::Full).unwrap();
        assert_eq!(p.entity.name, "Greywatch");
        assert_eq!(p.entity.summary, "");
    }

    #[test]
    fn hidden_values_and_links_are_dropped() {
        let mut e = Entity::new("place", "Greywatch");
        e.visibility = Visibility::Known;
        let hidden_end = new_id();
        let shown_end = new_id();
        let value = |vis| FieldValue {
            id: new_id(),
            entity: e.id,
            field: "population".into(),
            value: serde_json::json!(1),
            valid: DateRange::ALWAYS,
            visibility: vis,
        };
        let link = |to, vis| Link {
            id: new_id(),
            from: e.id,
            to,
            link_type: "ally_of".into(),
            strength: None,
            valid: DateRange::ALWAYS,
            visibility: vis,
            note: String::new(),
        };
        let b = EntityBundle {
            entity: e.clone(),
            values: vec![value(Visibility::GmOnly), value(Visibility::Known)],
            links: vec![
                link(shown_end, Visibility::Known),
                link(hidden_end, Visibility::Known),
                link(shown_end, Visibility::GmOnly),
            ],
        };
        let p = player_bundle(&b, Audience::Party, |id| {
            if id == hidden_end {
                Sight::Hidden
            } else {
                Sight::Full
            }
        })
        .unwrap();
        assert_eq!(p.values.len(), 1);
        assert_eq!(p.links.len(), 1);
        assert_eq!(p.links[0].to, shown_end);
    }
}
