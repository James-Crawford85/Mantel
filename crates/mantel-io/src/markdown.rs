//! Export to a folder of Markdown files (design §22, plan task 1.17).
//!
//! One file per entity, in a folder per kind, with the entity's fields as
//! frontmatter and its links as `[[wiki links]]`, so Obsidian and similar
//! tools read it as a vault. Secret and read-aloud blocks become Obsidian
//! callouts. This export is the GM's: nothing is filtered (the player-safe
//! version comes with Milestone 5).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use mantel_core::{Entity, FieldValue, Id, KindRegistry, Link, Visibility};

/// Everything the export reads.
pub struct Campaign<'a> {
    pub name: &'a str,
    pub kinds: &'a KindRegistry,
    pub entities: &'a [Entity],
    pub values: &'a [FieldValue],
    pub links: &'a [Link],
    /// The campaign's `assets/` folder, to copy the images the text uses.
    pub assets_dir: Option<&'a Path>,
}

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("couldn't write the export: {0}")]
    Io(#[from] std::io::Error),
}

/// What an export wrote.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Exported {
    pub dir: PathBuf,
    pub files: usize,
}

/// Write the campaign as Markdown into a new folder inside `parent`, named
/// after the campaign (with a number added if that name is taken).
pub fn export(c: &Campaign, parent: &Path) -> Result<Exported, ExportError> {
    let dir = free_dir(parent, &safe_file_name(c.name, "Campaign"));
    fs::create_dir_all(&dir)?;
    let files = render(c);
    for (rel, text) in &files {
        let path = dir.join(rel);
        if let Some(p) = path.parent() {
            fs::create_dir_all(p)?;
        }
        fs::write(path, text)?;
    }
    let mut copied = 0;
    if let Some(src) = c.assets_dir {
        for name in assets_used(c) {
            let from = src.join(&name);
            if from.exists() {
                fs::create_dir_all(dir.join("assets"))?;
                fs::copy(&from, dir.join("assets").join(&name))?;
                copied += 1;
            }
        }
    }
    Ok(Exported {
        dir,
        files: files.len() + copied,
    })
}

fn free_dir(parent: &Path, name: &str) -> PathBuf {
    let mut dir = parent.join(name);
    let mut n = 2;
    while dir.exists() {
        dir = parent.join(format!("{name} {n}"));
        n += 1;
    }
    dir
}

/// The files of the export: relative path → contents. Pure, for testing.
pub fn render(c: &Campaign) -> BTreeMap<PathBuf, String> {
    let names = file_names(c);
    let by_id: HashMap<Id, &Entity> = c.entities.iter().map(|e| (e.id, e)).collect();
    let link_to = |id: &Id| -> String {
        match (names.get(id), by_id.get(id)) {
            (Some(file), Some(e)) if *file == e.name => format!("[[{file}]]"),
            (Some(file), Some(e)) => format!("[[{file}|{}]]", e.name),
            _ => "(missing)".to_string(),
        }
    };

    let mut values: HashMap<Id, Vec<&FieldValue>> = HashMap::new();
    for v in c.values {
        values.entry(v.entity).or_default().push(v);
    }
    let mut links: HashMap<Id, Vec<&Link>> = HashMap::new();
    for l in c.links {
        links.entry(l.from).or_default().push(l);
        links.entry(l.to).or_default().push(l);
    }

    let mut out = BTreeMap::new();
    for e in c.entities {
        let kind = c.kinds.get(&e.kind);
        let folder = kind.map_or_else(|| e.kind.clone(), |k| k.plural.clone());
        let mut md = String::from("---\n");
        let _ = writeln!(md, "id: {}", e.id);
        let _ = writeln!(md, "kind: {}", yaml_str(kind.map_or(&e.kind, |k| &k.name)));
        if !e.aliases.is_empty() {
            let _ = writeln!(
                md,
                "aliases: {}",
                yaml_list(e.aliases.iter().map(|a| yaml_str(a)))
            );
        }
        if !e.tags.is_empty() {
            let _ = writeln!(
                md,
                "tags: {}",
                yaml_list(e.tags.iter().map(|a| yaml_str(a)))
            );
        }
        if !e.summary.is_empty() {
            let _ = writeln!(md, "summary: {}", yaml_str(&e.summary));
        }
        if let Some(s) = &e.status {
            let _ = writeln!(md, "status: {}", yaml_str(s));
        }
        if let Some(img) = &e.image {
            let _ = writeln!(md, "image: {}", yaml_str(&format!("[[{img}]]")));
        }
        let _ = writeln!(md, "visibility: {}", visibility(&e.visibility, &link_to));
        if let Some(p) = e.parent {
            let _ = writeln!(md, "inside: {}", yaml_str(&link_to(&p)));
        }
        if let Some(from) = e.valid.from {
            let _ = writeln!(md, "from_day: {from}");
        }
        if let Some(to) = e.valid.to {
            let _ = writeln!(md, "until_day: {to}");
        }
        // Fields, in the kind's order, then any the kind doesn't define.
        let mut vals = values.remove(&e.id).unwrap_or_default();
        vals.sort_by_key(|v| (v.field.clone(), v.valid.from));
        let order: Vec<&str> = kind
            .map(|k| k.fields.iter().map(|f| f.id.as_str()).collect())
            .unwrap_or_default();
        let mut fields: Vec<&str> = vals
            .iter()
            .map(|v| v.field.as_str())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        fields.sort_by_key(|f| {
            (
                order.iter().position(|o| o == f).unwrap_or(usize::MAX),
                f.to_string(),
            )
        });
        for field in fields {
            let fdef = kind.and_then(|k| k.field(field));
            let key = fdef.map_or(field, |f| f.name.as_str());
            let is_link = fdef.is_some_and(|f| {
                matches!(
                    f.field_type,
                    mantel_core::FieldType::EntityLink { .. }
                        | mantel_core::FieldType::EntityLinks { .. }
                )
            });
            let is_image = fdef.is_some_and(|f| f.field_type == mantel_core::FieldType::Image);
            let show = |v: &serde_json::Value| match v.as_str() {
                Some(s) if is_image => yaml_str(&format!("[[{s}]]")),
                _ => field_value(v, is_link, &link_to),
            };
            let these: Vec<&&FieldValue> = vals.iter().filter(|v| v.field == field).collect();
            if let [only] = these.as_slice() {
                if only.valid.is_always() {
                    let _ = writeln!(md, "{}: {}", yaml_key(key), show(&only.value));
                    continue;
                }
            }
            let _ = writeln!(md, "{}:", yaml_key(key));
            for v in these {
                let mut item = format!("  - value: {}", show(&v.value));
                if let Some(f) = v.valid.from {
                    let _ = write!(item, "\n    from_day: {f}");
                }
                if let Some(t) = v.valid.to {
                    let _ = write!(item, "\n    until_day: {t}");
                }
                let _ = writeln!(md, "{item}");
            }
        }
        md.push_str("---\n\n");

        let body = callouts(&embeds(&wiki_links(&e.body, &link_to)));
        if !body.trim().is_empty() {
            md.push_str(body.trim_end());
            md.push('\n');
        }

        // Links, read from this entity's side, grouped by relation.
        let mut rel: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for l in links.remove(&e.id).unwrap_or_default() {
            if l.link_type == "mentions" {
                continue; // already in the text
            }
            let lt = c.kinds.link_type(&l.link_type);
            let (phrase, other) = if l.from == e.id {
                (lt.map_or(l.link_type.clone(), |t| t.name.clone()), l.to)
            } else {
                (
                    lt.map_or(l.link_type.clone(), |t| t.inverse.clone()),
                    l.from,
                )
            };
            let mut item = link_to(&other);
            if let (Some(s), Some(label)) = (l.strength, lt.and_then(|t| t.strength.as_ref())) {
                let _ = write!(item, " ({label} {s})");
            }
            if !l.note.is_empty() {
                let _ = write!(item, " — {}", l.note);
            }
            rel.entry(phrase).or_default().push(item);
        }
        if !rel.is_empty() {
            if !md.ends_with("\n\n") {
                md.push('\n');
            }
            md.push_str("## Links\n\n");
            for (phrase, items) in rel {
                for item in items {
                    let _ = writeln!(md, "- {phrase} {item}");
                }
            }
        }

        let file = names
            .get(&e.id)
            .cloned()
            .unwrap_or_else(|| e.id.to_string());
        out.insert(
            Path::new(&safe_file_name(&folder, "Other")).join(format!("{file}.md")),
            md,
        );
    }
    out
}

/// A unique file name per entity (unique without case, as Obsidian links
/// resolve by name): the entity's name, then "Name (Kind)", then numbered.
fn file_names(c: &Campaign) -> HashMap<Id, String> {
    let mut sorted: Vec<&Entity> = c.entities.iter().collect();
    // Stable: the oldest entity keeps the plain name.
    sorted.sort_by_key(|e| (e.created, e.id));
    let mut taken = HashSet::new();
    let mut out = HashMap::new();
    for e in sorted {
        let base = safe_file_name(&e.name, "Untitled");
        let kind = c
            .kinds
            .get(&e.kind)
            .map_or(e.kind.as_str(), |k| k.name.as_str());
        let mut name = base.clone();
        if taken.contains(&name.to_lowercase()) {
            name = format!("{base} ({kind})");
        }
        let mut n = 2;
        while taken.contains(&name.to_lowercase()) {
            name = format!("{base} ({kind}) {n}");
            n += 1;
        }
        taken.insert(name.to_lowercase());
        out.insert(e.id, name);
    }
    out
}

/// A name usable as a file name on every system and as an Obsidian link target.
pub fn safe_file_name(name: &str, fallback: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '#' | '^' | '[' | ']' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    s = s.trim().trim_end_matches(['.', ' ']).to_string();
    if s.chars().count() > 120 {
        s = s
            .chars()
            .take(120)
            .collect::<String>()
            .trim_end()
            .to_string();
    }
    if s.is_empty() {
        s = fallback.to_string();
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        s.push('_');
    }
    s
}

/// `[[<id>|Label]]` → `[[File name|Label]]` (or `[[File name]]` when they match).
fn wiki_links(body: &str, link_to: &dyn Fn(&Id) -> String) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(start) = rest.find("[[") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let parsed = after.find("]]").and_then(|end| {
            let inner = &after[..end];
            let (id, label) = inner.split_once('|')?;
            let id: Id = id.parse().ok()?;
            Some((id, label, end))
        });
        match parsed {
            Some((id, label, end)) => {
                let target = link_to(&id);
                // Keep the label written in the text.
                let file = target.trim_start_matches("[[").trim_end_matches("]]");
                let file = file.split('|').next().unwrap_or(file);
                if target.starts_with("[[") {
                    if file == label {
                        let _ = write!(out, "[[{file}]]");
                    } else {
                        let _ = write!(out, "[[{file}|{label}]]");
                    }
                } else {
                    out.push_str(label);
                }
                rest = &after[end + 2..];
            }
            None => {
                out.push_str("[[");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Images in text, `![alt](asset:<name>)`, as Obsidian embeds of the copied file.
fn embeds(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(i) = rest.find("](asset:") {
        let Some(open) = rest[..i].rfind("![") else {
            out.push_str(&rest[..i + 8]);
            rest = &rest[i + 8..];
            continue;
        };
        let after = &rest[i + 8..];
        match after.find(')') {
            Some(end) if !after[..end].contains(char::is_whitespace) => {
                out.push_str(&rest[..open]);
                let _ = write!(out, "![[{}]]", &after[..end]);
                rest = &after[end + 1..];
            }
            _ => {
                out.push_str(&rest[..i + 8]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Asset names the export refers to: main images, image fields, images in text.
pub fn assets_used(c: &Campaign) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let by_id: HashMap<Id, &Entity> = c.entities.iter().map(|e| (e.id, e)).collect();
    for e in c.entities {
        out.extend(e.image.clone());
        let mut rest = e.body.as_str();
        while let Some(i) = rest.find("](asset:") {
            let after = &rest[i + 8..];
            if let Some(end) = after.find(')') {
                out.insert(after[..end].to_string());
            }
            rest = after;
        }
    }
    for v in c.values {
        let image = by_id
            .get(&v.entity)
            .and_then(|e| c.kinds.get(&e.kind))
            .and_then(|k| k.field(&v.field))
            .is_some_and(|f| f.field_type == mantel_core::FieldType::Image);
        if let (true, Some(s)) = (image, v.value.as_str()) {
            out.insert(s.to_string());
        }
    }
    // Only names shaped like assets, so nothing outside the folder is copied.
    out.retain(|n| {
        n.split_once('.').is_some_and(|(h, x)| {
            h.len() == 32
                && h.bytes().all(|b| b.is_ascii_hexdigit())
                && x.bytes().all(|b| b.is_ascii_alphanumeric())
        })
    });
    out
}

/// Mantel's fenced blocks → Obsidian callouts (`> [!danger] GM only`), nested
/// as quotes. Lines inside code blocks are copied as they are.
fn callouts(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut depth = 0usize;
    let mut stack: Vec<usize> = Vec::new(); // colons of each open block
    let mut code: Option<(char, usize)> = None;
    for line in body.lines() {
        let t = line.trim();
        let prefix = "> ".repeat(depth);
        if let Some((ch, n)) = code {
            if t.chars().take_while(|&c| c == ch).count() >= n
                && t.trim_start_matches(ch).trim().is_empty()
            {
                code = None;
            }
            let _ = writeln!(out, "{prefix}{line}");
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
                if stack.last().is_some_and(|&c| c <= colons) {
                    stack.pop();
                    depth -= 1;
                    continue;
                }
            } else {
                let mut words = rest.split_whitespace();
                let header = match words.next() {
                    Some("secret") => "[!danger] GM only".to_string(),
                    Some("known-to") => "[!warning] Known to some characters".to_string(),
                    Some("callout") => match words.next() {
                        Some("read-aloud") => "[!quote] Read aloud".to_string(),
                        Some("rumour") => "[!question] Rumour".to_string(),
                        Some(v) => format!("[!note] {}", v.replace('-', " ")),
                        None => "[!note]".to_string(),
                    },
                    Some(other) => format!("[!note] {other}"),
                    None => "[!note]".to_string(),
                };
                let _ = writeln!(out, "{prefix}> {header}");
                stack.push(colons);
                depth += 1;
                continue;
            }
        }
        if t.is_empty() {
            let _ = writeln!(out, "{}", prefix.trim_end());
        } else {
            let _ = writeln!(out, "{prefix}{line}");
        }
    }
    out
}

fn visibility(v: &Visibility, link_to: &dyn Fn(&Id) -> String) -> String {
    match v {
        Visibility::GmOnly => "gm only".into(),
        Visibility::NameOnly => "name only".into(),
        Visibility::Known => "known to the party".into(),
        Visibility::KnownTo { characters } => format!(
            "known to {}",
            yaml_list(characters.iter().map(|c| yaml_str(&link_to(c))))
        ),
    }
}

fn field_value(v: &serde_json::Value, is_link: bool, link_to: &dyn Fn(&Id) -> String) -> String {
    use serde_json::Value as V;
    let link = |s: &str| {
        s.parse::<Id>()
            .map_or_else(|_| yaml_str(s), |id| yaml_str(&link_to(&id)))
    };
    match v {
        V::String(s) if is_link => link(s),
        V::Array(a) if is_link => yaml_list(
            a.iter()
                .map(|x| x.as_str().map_or_else(|| x.to_string(), link)),
        ),
        V::String(s) => yaml_str(s),
        V::Array(a) => yaml_list(
            a.iter()
                .map(|x| x.as_str().map_or_else(|| x.to_string(), yaml_str)),
        ),
        other => other.to_string(),
    }
}

/// A YAML double-quoted string (JSON's string syntax is valid YAML).
fn yaml_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

fn yaml_key(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == ' ' || c == '-')
        && !s.starts_with(' ')
        && !s.is_empty()
    {
        s.to_string()
    } else {
        yaml_str(s)
    }
}

fn yaml_list(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mantel_core::{new_id, DateRange};
    use serde_json::json;

    fn ent(kind: &str, name: &str, created: i64) -> Entity {
        let mut e = Entity::new(kind, name);
        e.created = created;
        e
    }

    #[test]
    fn exports_a_readable_vault() {
        let kinds = KindRegistry::built_in();
        let mut keep = ent("place", "Greywatch", 1);
        let oskar = ent("character", "Oskar Varn", 2);
        let council = ent("faction", "Greywatch", 3); // same name, other kind
        keep.summary = "A border fort".into();
        keep.status = Some("exists".into());
        keep.image = Some(format!("{}.png", "a".repeat(32)));
        keep.body = format!(
            "Held by [[{}|Oskar]].\n\n![The gate](asset:{}.jpg)\n\n::::callout read-aloud\nThe gate groans.\n\n:::secret\nTrapped.\n:::\n::::\n",
            oskar.id,
            "b".repeat(32)
        );
        let values = vec![
            FieldValue {
                id: new_id(),
                entity: keep.id,
                field: "ruler".into(),
                value: json!(oskar.id.to_string()),
                valid: DateRange::ALWAYS,
                visibility: Visibility::GmOnly,
            },
            FieldValue {
                id: new_id(),
                entity: keep.id,
                field: "population".into(),
                value: json!(800),
                valid: DateRange {
                    from: Some(10),
                    to: None,
                },
                visibility: Visibility::GmOnly,
            },
        ];
        let links = vec![Link {
            id: new_id(),
            from: oskar.id,
            to: council.id,
            link_type: "member_of".into(),
            strength: Some(80.0),
            valid: DateRange::ALWAYS,
            visibility: Visibility::GmOnly,
            note: "reluctantly".into(),
        }];
        let entities = vec![keep.clone(), oskar.clone(), council.clone()];
        let files = render(&Campaign {
            name: "Test",
            kinds: &kinds,
            entities: &entities,
            values: &values,
            links: &links,
            assets_dir: None,
        });
        let names: Vec<String> = files
            .keys()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect();
        assert_eq!(
            names,
            [
                "Characters/Oskar Varn.md",
                "Factions/Greywatch (Faction).md",
                "Places/Greywatch.md"
            ]
        );
        let place = &files[Path::new("Places").join("Greywatch.md").as_path()];
        assert!(
            place.starts_with(&format!("---\nid: {}\nkind: \"Place\"\n", keep.id)),
            "{place}"
        );
        assert!(place.contains("summary: \"A border fort\"\n"));
        assert!(place.contains("Ruler: \"[[Oskar Varn]]\"\n"), "{place}");
        assert!(
            place.contains("Population:\n  - value: 800\n    from_day: 10\n"),
            "{place}"
        );
        assert!(place.contains("Held by [[Oskar Varn|Oskar]]."), "{place}");
        assert!(
            place.contains(&format!("![[{}.jpg]]", "b".repeat(32))),
            "{place}"
        );
        assert!(
            place.contains(&format!("image: \"[[{}.png]]\"\n", "a".repeat(32))),
            "{place}"
        );
        assert!(
            place.contains("> [!quote] Read aloud\n> The gate groans.\n>\n> > [!danger] GM only\n> > Trapped.\n"),
            "{place}"
        );
        let oskar_md = &files[Path::new("Characters").join("Oskar Varn.md").as_path()];
        assert!(
            oskar_md.contains(
                "- member of [[Greywatch (Faction)|Greywatch]] (Loyalty 80) — reluctantly\n"
            ),
            "{oskar_md}"
        );
        let council_md = &files[Path::new("Factions")
            .join("Greywatch (Faction).md")
            .as_path()];
        assert!(
            council_md.contains("- has member [[Oskar Varn]]"),
            "{council_md}"
        );
    }

    #[test]
    fn file_names_are_safe_everywhere() {
        assert_eq!(
            safe_file_name("What? <The> \"Duke\"", "x"),
            "What- -The- -Duke-"
        );
        assert_eq!(safe_file_name("con", "x"), "con_");
        assert_eq!(safe_file_name("COM1.txt", "x"), "COM1.txt_");
        assert_eq!(safe_file_name("  ...  ", "Untitled"), "Untitled");
        assert_eq!(safe_file_name("The Inn [Old]", "x"), "The Inn -Old-");
    }

    #[test]
    fn export_writes_into_a_new_folder() {
        let kinds = KindRegistry::built_in();
        let entities = vec![ent("note", "Session 0", 1)];
        let tmp = std::env::temp_dir().join(format!("mantel-export-{}", new_id()));
        fs::create_dir_all(&tmp).unwrap();
        let c = Campaign {
            name: "Rise",
            kinds: &kinds,
            entities: &entities,
            values: &[],
            links: &[],
            assets_dir: None,
        };
        let a = export(&c, &tmp).unwrap();
        let b = export(&c, &tmp).unwrap();
        assert_eq!(a.dir, tmp.join("Rise"));
        assert_eq!(b.dir, tmp.join("Rise 2"));
        assert!(a.dir.join("Notes").join("Session 0.md").exists());
        fs::remove_dir_all(&tmp).unwrap();
    }
}
