use mantel_core::{new_id, Command, DateRange, Entity, EntityPatch, FieldValue, Link, Visibility};
use serde_json::json;

use super::*;

fn new_campaign() -> (tempfile::TempDir, Campaign) {
    let tmp = tempfile::tempdir().unwrap();
    let c = Campaign::create(&tmp.path().join("Test.mantel"), "Test").unwrap();
    (tmp, c)
}

fn create(c: &mut Campaign, name: &str, parent: Option<Id>) -> Id {
    let mut e = Entity::new("place", name);
    e.parent = parent;
    let id = e.id;
    c.execute(
        &format!("New place {name}"),
        "gm",
        Command::CreateEntity { entity: e },
    )
    .unwrap();
    id
}

fn rename(c: &mut Campaign, id: Id, name: &str) {
    let patch = EntityPatch {
        name: Some(name.into()),
        ..Default::default()
    };
    c.execute("Rename", "gm", Command::UpdateEntity { id, patch })
        .unwrap();
}

#[test]
fn milestone_0_done_when() {
    // Create a campaign, add a place, rename it, undo the rename, close, reopen.
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("Ashen Reach.mantel");
    let id = {
        let mut c = Campaign::create(&dir, "Ashen Reach").unwrap();
        let id = create(&mut c, "Greywatch", None);
        rename(&mut c, id, "Greywatch Keep");
        assert_eq!(c.entity(id).unwrap().unwrap().name, "Greywatch Keep");
        let undone = c.undo().unwrap().unwrap();
        assert!(undone.changes.entities.contains(&id));
        assert_eq!(c.entity(id).unwrap().unwrap().name, "Greywatch");
        id
    };
    let mut c = Campaign::open(&dir).unwrap();
    assert_eq!(c.info().unwrap().name, "Ashen Reach");
    assert_eq!(c.entity(id).unwrap().unwrap().name, "Greywatch");
    // History survived: redo the rename, then undo back to nothing.
    assert_eq!(c.redo_label().unwrap().as_deref(), Some("Rename"));
    c.redo().unwrap();
    assert_eq!(c.entity(id).unwrap().unwrap().name, "Greywatch Keep");
    c.undo().unwrap();
    c.undo().unwrap();
    assert!(c.entity(id).unwrap().is_none());
    assert!(c.undo().unwrap().is_none());
}

#[test]
fn a_second_window_cannot_open_the_campaign() {
    let (_tmp, c) = new_campaign();
    assert!(matches!(Campaign::open(c.dir()), Err(StoreError::Locked)));
    let dir = c.dir().to_path_buf();
    drop(c);
    Campaign::open(&dir).unwrap();
}

#[test]
fn creating_into_a_used_folder_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("notes.txt"), "hi").unwrap();
    assert!(matches!(
        Campaign::create(tmp.path(), "X"),
        Err(StoreError::NotEmpty(_))
    ));
    assert!(matches!(
        Campaign::open(tmp.path()),
        Err(StoreError::NotACampaign(_))
    ));
}

#[test]
fn a_new_change_discards_redo() {
    let (_tmp, mut c) = new_campaign();
    let id = create(&mut c, "A", None);
    rename(&mut c, id, "B");
    c.undo().unwrap();
    rename(&mut c, id, "C");
    assert!(c.redo().unwrap().is_none());
    assert_eq!(c.entity(id).unwrap().unwrap().name, "C");
}

#[test]
fn invalid_commands_change_nothing() {
    let (_tmp, mut c) = new_campaign();
    let id = create(&mut c, "A", None);
    let bad = Command::Batch {
        commands: vec![
            Command::UpdateEntity {
                id,
                patch: EntityPatch {
                    name: Some("Renamed".into()),
                    ..Default::default()
                },
            },
            Command::CreateEntity {
                entity: Entity::new("no-such-kind", "X"),
            },
        ],
    };
    let err = c.execute("Bad", "gm", bad).unwrap_err();
    assert!(matches!(
        err,
        StoreError::Command(CommandError::UnknownKind(_))
    ));
    assert_eq!(c.entity(id).unwrap().unwrap().name, "A");
    assert_eq!(c.undo_label().unwrap().as_deref(), Some("New place A"));
}

#[test]
fn parents_are_checked() {
    let (_tmp, mut c) = new_campaign();
    let world = create(&mut c, "World", None);
    let vael = create(&mut c, "Vael", Some(world));
    let patch = EntityPatch {
        parent: Some(Some(vael)),
        ..Default::default()
    };
    let err = c
        .execute("Move", "gm", Command::UpdateEntity { id: world, patch })
        .unwrap_err();
    assert!(matches!(
        err,
        StoreError::Command(CommandError::ParentCycle)
    ));
    assert_eq!(
        c.ancestry(vael)
            .unwrap()
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>(),
        ["World", "Vael"]
    );
}

#[test]
fn delete_and_undo_restores_values_links_and_children() {
    let (_tmp, mut c) = new_campaign();
    let world = create(&mut c, "World", None);
    let vael = create(&mut c, "Vael", Some(world));
    let city = create(&mut c, "Greywatch", Some(vael));
    let other = create(&mut c, "Kessenvale", Some(world));
    let value = FieldValue {
        id: new_id(),
        entity: vael,
        field: "population".into(),
        value: json!(120000),
        valid: DateRange {
            from: Some(1000),
            to: None,
        },
        visibility: Visibility::GmOnly,
    };
    c.execute(
        "Population",
        "gm",
        Command::PutFieldValue {
            value: value.clone(),
        },
    )
    .unwrap();
    let link = Link {
        id: new_id(),
        from: vael,
        to: other,
        link_type: "trades_with".into(),
        strength: Some(0.5),
        valid: DateRange::ALWAYS,
        visibility: Visibility::Known,
        note: "Old treaty".into(),
    };
    c.execute("Ally", "gm", Command::PutLink { link: link.clone() })
        .unwrap();
    let before = c.bundle(vael).unwrap().unwrap();

    let applied = c
        .execute("Delete Vael", "gm", Command::DeleteEntity { id: vael })
        .unwrap();
    assert!(applied.changes.deleted.contains(&vael));
    assert!(applied.changes.entities.contains(&other));
    assert!(c.entity(vael).unwrap().is_none());
    // The city moved up to the world.
    assert_eq!(c.entity(city).unwrap().unwrap().parent, Some(world));
    assert!(c.bundle(other).unwrap().unwrap().links.is_empty());

    c.undo().unwrap();
    assert_eq!(c.bundle(vael).unwrap().unwrap(), before);
    assert_eq!(c.entity(city).unwrap().unwrap().parent, Some(vael));

    c.redo().unwrap();
    assert!(c.entity(vael).unwrap().is_none());
}

#[test]
fn field_values_are_checked_against_the_kind() {
    let (_tmp, mut c) = new_campaign();
    let id = create(&mut c, "A", None);
    let v = FieldValue {
        id: new_id(),
        entity: id,
        field: "place_type".into(),
        value: json!("swamp-castle"),
        valid: DateRange::ALWAYS,
        visibility: Visibility::GmOnly,
    };
    assert!(c
        .execute("Type", "gm", Command::PutFieldValue { value: v })
        .is_err());
}

#[test]
fn snapshots_and_restore() {
    let (_tmp, mut c) = new_campaign();
    let id = create(&mut c, "Before", None);
    let snap = c.snapshot(Some("Before session 12"), false).unwrap();
    rename(&mut c, id, "After");
    let c = c.restore_snapshot(&snap.name).unwrap();
    assert_eq!(c.entity(id).unwrap().unwrap().name, "Before");
    let snaps = c.snapshots().unwrap();
    assert!(snaps.iter().any(|s| s.label == "Before session 12"));
    assert!(snaps
        .iter()
        .any(|s| s.label.starts_with("Before restoring")));
}

#[test]
fn opening_takes_an_automatic_snapshot_only_when_changed() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("C.mantel");
    {
        let mut c = Campaign::create(&dir, "C").unwrap();
        create(&mut c, "A", None);
    }
    let count = |c: &Campaign| c.snapshots().unwrap().iter().filter(|s| s.auto).count();
    let c = Campaign::open(&dir).unwrap();
    assert_eq!(count(&c), 1);
    drop(c);
    let c = Campaign::open(&dir).unwrap();
    assert_eq!(count(&c), 1, "nothing changed, so no new snapshot");
}

#[test]
fn a_newer_campaign_is_refused() {
    let (_tmp, c) = new_campaign();
    c.connection()
        .execute(
            "UPDATE meta SET value = '999' WHERE key = 'schema_version'",
            [],
        )
        .unwrap();
    let dir = c.dir().to_path_buf();
    drop(c);
    assert!(matches!(
        Campaign::open(&dir),
        Err(StoreError::TooNew { found: 999, .. })
    ));
}

#[test]
fn history_is_capped() {
    let (_tmp, mut c) = new_campaign();
    let id = create(&mut c, "A", None);
    for i in 0..(UNDO_LIMIT + 5) {
        rename(&mut c, id, &format!("N{i}"));
    }
    assert_eq!(c.history(10_000).unwrap().len() as i64, UNDO_LIMIT);
}

fn create_kind(c: &mut Campaign, kind: &str, name: &str) -> Id {
    let e = Entity::new(kind, name);
    let id = e.id;
    c.execute("New", "gm", Command::CreateEntity { entity: e })
        .unwrap();
    id
}

fn link(from: Id, to: Id, link_type: &str) -> Command {
    Command::PutLink {
        link: Link {
            id: new_id(),
            from,
            to,
            link_type: link_type.into(),
            strength: None,
            valid: DateRange::ALWAYS,
            visibility: Visibility::Known,
            note: String::new(),
        },
    }
}

#[test]
fn links_are_checked_against_their_type() {
    let (_tmp, mut c) = new_campaign();
    let mira = create_kind(&mut c, "character", "Mira");
    let lodge = create_kind(&mut c, "faction", "Cartographers' Guild");
    let town = create(&mut c, "Sandpoint", None);

    c.execute("Join", "gm", link(mira, lodge, "member_of"))
        .unwrap();
    // Symmetric types work either way round.
    c.execute("Ally", "gm", link(lodge, mira, "ally_of"))
        .unwrap();

    let refuse = |c: &mut Campaign, cmd: Command| {
        let err = c.execute("Bad", "gm", cmd).unwrap_err().to_string();
        assert!(c.history(1).unwrap()[0].label == "Ally", "nothing recorded");
        err
    };
    assert!(refuse(&mut c, link(lodge, mira, "member_of"))
        .contains("can't link a faction to a character"));
    assert!(refuse(&mut c, link(town, lodge, "ally_of")).contains("can't link a place"));
    assert!(refuse(&mut c, link(mira, mira, "friend_of")).contains("itself"));
    assert!(refuse(&mut c, link(mira, lodge, "nemesis_of")).contains("no link type"));
}

#[test]
fn notes_can_sit_inside_anything() {
    let (_tmp, mut c) = new_campaign();
    let lodge = create_kind(&mut c, "faction", "Cartographers' Guild");
    let mut note = Entity::new("note", "Ask about the lodge's debts");
    note.parent = Some(lodge);
    c.execute("Note", "gm", Command::CreateEntity { entity: note })
        .unwrap();
    let mut ch = Entity::new("character", "Mira");
    ch.parent = Some(lodge);
    let err = c
        .execute("Bad", "gm", Command::CreateEntity { entity: ch })
        .unwrap_err();
    assert!(err.to_string().contains("can't be placed inside"));
}

#[test]
fn references_find_fields_that_point_here() {
    let (_tmp, mut c) = new_campaign();
    let oskar = create_kind(&mut c, "character", "Oskar");
    let keep = create(&mut c, "Greywatch", None);
    let people = create_kind(&mut c, "people", "Hillfolk");
    let put = |entity: Id, field: &str, value: serde_json::Value| Command::PutFieldValue {
        value: FieldValue {
            id: new_id(),
            entity,
            field: field.into(),
            value,
            valid: DateRange::ALWAYS,
            visibility: Visibility::GmOnly,
        },
    };
    c.execute("Ruler", "gm", put(keep, "ruler", json!(oskar.to_string())))
        .unwrap();
    c.execute(
        "Homelands",
        "gm",
        put(people, "homelands", json!([keep.to_string()])),
    )
    .unwrap();
    // A text field holding the id by chance is not a reference.
    c.execute(
        "Gov",
        "gm",
        put(keep, "government", json!(oskar.to_string())),
    )
    .unwrap();

    let refs = c.references(oskar).unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!((refs[0].entity, refs[0].field.as_str()), (keep, "ruler"));
    let refs = c.references(keep).unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!(
        (refs[0].entity, refs[0].field.as_str()),
        (people, "homelands")
    );
}

#[test]
fn search_follows_every_change() {
    let (_tmp, mut c) = new_campaign();
    let keep = create(&mut c, "Greywatch", None);
    let names = |c: &Campaign, q: &str| -> Vec<String> {
        c.search(q, None, 10)
            .unwrap()
            .into_iter()
            .map(|h| h.name)
            .collect()
    };
    assert_eq!(names(&c, "grey"), ["Greywatch"]);
    rename(&mut c, keep, "Saltmarsh Keep");
    assert!(names(&c, "grey").is_empty());
    assert_eq!(names(&c, "salt kee"), ["Saltmarsh Keep"]);
    c.undo().unwrap();
    assert_eq!(names(&c, "grey"), ["Greywatch"]);
    c.execute("Delete", "gm", Command::DeleteEntity { id: keep })
        .unwrap();
    assert!(names(&c, "grey").is_empty());
    c.undo().unwrap();
    assert_eq!(names(&c, "grey"), ["Greywatch"]);
}

#[test]
fn search_ranks_names_first_and_marks_text_matches() {
    let (_tmp, mut c) = new_campaign();
    let mut a = Entity::new("character", "Oskar");
    a.body = "Oskar fears the thorn witch who cursed his family.".into();
    let mut b = Entity::new("character", "Thorn Witch");
    b.aliases = vec!["the Bramble Hag".into()];
    let mut n = Entity::new("note", "Rumours");
    n.summary = "Someone saw a witch near the mill.".into();
    for e in [a, b, n] {
        c.execute("New", "gm", Command::CreateEntity { entity: e })
            .unwrap();
    }
    let hits = c.search("witch", None, 10).unwrap();
    let names: Vec<_> = hits.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(names[0], "Thorn Witch");
    assert_eq!(names.len(), 3);
    let oskar = hits.iter().find(|h| h.name == "Oskar").unwrap();
    assert!(oskar
        .snippet
        .contains(&format!("{MATCH_START}witch{MATCH_END}")));
    // Aliases are searched; kinds filter.
    assert_eq!(
        c.search("bramble", None, 10).unwrap()[0].name,
        "Thorn Witch"
    );
    assert_eq!(c.search("witch", Some("note"), 10).unwrap().len(), 1);
}

#[test]
fn upgrading_an_older_campaign_builds_the_search_index() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("Old.mantel");
    {
        let mut c = Campaign::create(&dir, "Old").unwrap();
        create(&mut c, "Greywatch", None);
        // Turn it back into a version 1 campaign.
        c.connection()
            .execute_batch(
                "DROP TRIGGER entities_search_insert; DROP TRIGGER entities_search_delete;
                 DROP TRIGGER entities_search_update; DROP TABLE search;
                 ALTER TABLE history DROP COLUMN merge_key;
                 DROP TABLE map_items; DROP TABLE maps;
                 UPDATE meta SET value = '1' WHERE key = 'schema_version';",
            )
            .unwrap();
    }
    let c = Campaign::open(&dir).unwrap();
    assert_eq!(c.info().unwrap().schema_version, schema::CURRENT);
    assert_eq!(c.search("grey", None, 10).unwrap().len(), 1);
    let snaps = c.snapshots().unwrap();
    assert!(
        snaps
            .iter()
            .any(|s| s.label == format!("Before update to format {}", schema::CURRENT)),
        "{snaps:?}"
    );
}

fn edit_body(c: &mut Campaign, id: Id, body: &str, key: Option<&str>) {
    let patch = EntityPatch {
        body: Some(body.into()),
        ..Default::default()
    };
    c.execute_merging("Edit text", "gm", Command::UpdateEntity { id, patch }, key)
        .unwrap();
}

#[test]
fn edits_with_the_same_key_merge_into_one_step() {
    let (_tmp, mut c) = new_campaign();
    let keep = create(&mut c, "Greywatch", None);
    let key = format!("body:{keep}");
    for text in ["A", "A fort", "A fort on the cliffs"] {
        edit_body(&mut c, keep, text, Some(&key));
    }
    assert_eq!(c.history(10).unwrap().len(), 2, "create + one merged edit");
    c.undo().unwrap();
    assert_eq!(c.entity(keep).unwrap().unwrap().body, "");
    c.redo().unwrap();
    assert_eq!(
        c.entity(keep).unwrap().unwrap().body,
        "A fort on the cliffs"
    );

    // Something else in between starts a new step.
    rename(&mut c, keep, "Greywatch Keep");
    edit_body(&mut c, keep, "A keep", Some(&key));
    assert_eq!(c.history(10).unwrap().len(), 4);

    // After an undo, the next edit doesn't join the undone step.
    c.undo().unwrap();
    edit_body(&mut c, keep, "A keep by the sea", Some(&key));
    let h = c.history(10).unwrap();
    assert_eq!(h.len(), 4);
    assert!(h.iter().all(|e| !e.undone));
    c.undo().unwrap();
    assert_eq!(
        c.entity(keep).unwrap().unwrap().body,
        "A fort on the cliffs"
    );
}

#[test]
fn merged_batches_undo_completely() {
    let (_tmp, mut c) = new_campaign();
    let a = create(&mut c, "Greywatch", None);
    let b = create(&mut c, "Saltmarsh", None);
    let key = "body-and-mentions";
    // Text plus a mention link, then more text plus a second link, merged.
    let mention = |to: Id| Link {
        id: new_id(),
        from: a,
        to,
        link_type: "mentions".into(),
        strength: None,
        valid: DateRange::ALWAYS,
        visibility: Visibility::GmOnly,
        note: String::new(),
    };
    let body = |t: &str| Command::UpdateEntity {
        id: a,
        patch: EntityPatch {
            body: Some(t.into()),
            ..Default::default()
        },
    };
    c.execute_merging(
        "Edit",
        "gm",
        Command::Batch {
            commands: vec![body("x"), Command::PutLink { link: mention(b) }],
        },
        Some(key),
    )
    .unwrap();
    let c2 = create(&mut c, "Thornmarch", None);
    c.execute_merging(
        "Edit",
        "gm",
        Command::Batch {
            commands: vec![body("y"), Command::PutLink { link: mention(c2) }],
        },
        Some(key),
    )
    .unwrap();
    c.execute_merging("Edit", "gm", body("z"), Some(key))
        .unwrap();
    assert_eq!(c.bundle(a).unwrap().unwrap().links.len(), 2);
    c.undo().unwrap(); // the second and third edits (one step)
    let bundle = c.bundle(a).unwrap().unwrap();
    assert_eq!((bundle.entity.body.as_str(), bundle.links.len()), ("x", 1));
}

#[test]
fn values_of_kind_lists_only_that_kind() {
    let (_tmp, mut c) = new_campaign();
    let keep = create(&mut c, "Greywatch", None);
    let oskar = create_kind(&mut c, "character", "Oskar");
    for (entity, field, value) in [
        (keep, "population", json!(800)),
        (oskar, "role", json!("Castellan")),
    ] {
        c.execute(
            "Set",
            "gm",
            Command::PutFieldValue {
                value: FieldValue {
                    id: new_id(),
                    entity,
                    field: field.into(),
                    value,
                    valid: DateRange::ALWAYS,
                    visibility: Visibility::GmOnly,
                },
            },
        )
        .unwrap();
    }
    let places = c.values_of_kind("place").unwrap();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].field, "population");
}

fn put_map(c: &mut Campaign, map: &mantel_core::Map) -> Result<Applied> {
    c.execute("Map", "gm", Command::PutMap { map: map.clone() })
}

fn pin(map: Id, entity: Option<Id>, at: [f64; 2]) -> mantel_core::MapItem {
    mantel_core::MapItem {
        id: new_id(),
        map,
        shape: mantel_core::Shape::Pin { at },
        entity,
        label: String::new(),
        icon: String::new(),
        color: String::new(),
        min_zoom: None,
        max_zoom: None,
        layer: String::new(),
        valid: DateRange::ALWAYS,
        visibility: Visibility::GmOnly,
    }
}

#[test]
fn maps_nest_and_carry_pins() {
    let (_tmp, mut c) = new_campaign();
    let world = create(&mut c, "World", None);
    let city = create(&mut c, "Greywatch", Some(world));
    let oskar = create_kind(&mut c, "character", "Oskar");

    let mut wm = mantel_core::Map::new(world, "World", 4000, 2000);
    put_map(&mut c, &wm).unwrap();
    let mut cm = mantel_core::Map::new(city, "Greywatch", 1000, 1000);
    cm.parent = Some(wm.id);
    cm.anchor = Some([
        [100.0, 100.0],
        [200.0, 100.0],
        [200.0, 200.0],
        [100.0, 200.0],
    ]);
    let applied = put_map(&mut c, &cm).unwrap();
    assert!(applied.changes.maps.contains(&cm.id));

    // Refused: a map of a character, a folded anchor, a loop, zero size.
    let owner = mantel_core::Map::new(oskar, "Portrait", 10, 10);
    assert!(put_map(&mut c, &owner)
        .unwrap_err()
        .to_string()
        .contains("place"));
    let mut bad = cm.clone();
    bad.anchor = Some([[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]]);
    assert!(put_map(&mut c, &bad)
        .unwrap_err()
        .to_string()
        .contains("fold"));
    wm.parent = Some(cm.id);
    assert!(put_map(&mut c, &wm)
        .unwrap_err()
        .to_string()
        .contains("itself"));
    wm.parent = None;
    let mut empty = mantel_core::Map::new(world, "Empty", 0, 5);
    empty.parent = None;
    assert!(put_map(&mut c, &empty).is_err());

    // Pins.
    let p1 = pin(cm.id, Some(oskar), [500.0, 500.0]);
    c.execute("Pin", "gm", Command::PutMapItem { item: p1.clone() })
        .unwrap();
    let p2 = pin(wm.id, Some(city), [150.0, 150.0]);
    c.execute("Pin", "gm", Command::PutMapItem { item: p2.clone() })
        .unwrap();
    let mut nan = pin(wm.id, None, [f64::NAN, 1.0]);
    nan.label = "Nowhere".into();
    assert!(c
        .execute("Pin", "gm", Command::PutMapItem { item: nan })
        .is_err());
    assert_eq!(c.map_items(cm.id).unwrap(), vec![p1.clone()]);
    assert_eq!(c.pins_of(city).unwrap(), vec![p2.clone()]);

    // Deleting the world map frees the city map and removes its pins; undo puts it all back.
    let before = c.maps().unwrap();
    c.execute("Delete map", "gm", Command::DeleteMap { id: wm.id })
        .unwrap();
    let freed = c.map(cm.id).unwrap().unwrap();
    assert_eq!((freed.parent, freed.anchor), (None, None));
    assert!(c.map_items(wm.id).unwrap().is_empty());
    c.undo().unwrap();
    assert_eq!(c.maps().unwrap(), before);
    assert_eq!(c.map_items(wm.id).unwrap(), vec![p2.clone()]);

    // Deleting the city place takes its map, the map's pins and its own pin; undo restores.
    let applied = c
        .execute("Delete", "gm", Command::DeleteEntity { id: city })
        .unwrap();
    assert!(applied.changes.maps_deleted.contains(&cm.id));
    assert!(c.map(cm.id).unwrap().is_none());
    assert!(c.pins_of(city).unwrap().is_empty());
    assert!(c.pins_of(oskar).unwrap().is_empty());
    c.undo().unwrap();
    assert_eq!(c.maps().unwrap(), before);
    assert_eq!(c.pins_of(oskar).unwrap(), vec![p1]);
    assert_eq!(c.pins_of(city).unwrap(), vec![p2]);
    c.redo().unwrap();
    assert!(c.map(cm.id).unwrap().is_none());
}

#[test]
fn deleting_a_pinned_character_keeps_the_map() {
    let (_tmp, mut c) = new_campaign();
    let world = create(&mut c, "World", None);
    let oskar = create_kind(&mut c, "character", "Oskar");
    let wm = mantel_core::Map::new(world, "World", 100, 100);
    put_map(&mut c, &wm).unwrap();
    c.execute(
        "Pin",
        "gm",
        Command::PutMapItem {
            item: pin(wm.id, Some(oskar), [1.0, 1.0]),
        },
    )
    .unwrap();
    c.execute(
        "Pin",
        "gm",
        Command::PutMapItem {
            item: pin(wm.id, None, [2.0, 2.0]),
        },
    )
    .unwrap();
    c.execute("Delete", "gm", Command::DeleteEntity { id: oskar })
        .unwrap();
    assert_eq!(c.map_items(wm.id).unwrap().len(), 1);
    assert!(c.map(wm.id).unwrap().is_some());
}

#[test]
fn assets_are_stored_once_by_content() {
    let (tmp, c) = new_campaign();
    let a = tmp.path().join("Map One.PNG");
    let b = tmp.path().join("copy.png");
    std::fs::write(&a, b"not really a png").unwrap();
    std::fs::write(&b, b"not really a png").unwrap();
    let x = c.import_asset(&a).unwrap();
    let y = c.import_asset(&b).unwrap();
    assert_eq!(x.name, y.name);
    assert!(
        x.name.ends_with(".png") && assets::is_asset_name(&x.name),
        "{}",
        x.name
    );
    assert_eq!(
        (x.original.as_str(), x.mime.as_str(), x.size),
        ("Map One.PNG", "image/png", 16)
    );
    assert_eq!(
        std::fs::read(c.asset_path(&x.name)).unwrap(),
        b"not really a png"
    );
    assert_eq!(c.assets().unwrap(), vec![x]);
    let txt = tmp.path().join("notes.txt");
    std::fs::write(&txt, b"x").unwrap();
    assert!(c
        .import_asset(&txt)
        .unwrap_err()
        .to_string()
        .contains(".txt"));
    assert!(!assets::is_asset_name("../campaign.db"));
    assert!(!assets::is_asset_name(
        "0123456789abcdef0123456789abcdef.exe"
    ));
}
