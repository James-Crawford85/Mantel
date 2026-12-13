//! Spike S4 (plan §3): can SQLite answer "values as of day D" fast enough for a
//! dragged timeline slider? Builds a 10,000-entity campaign with 50,000 dated
//! values, then times the queries the map modes will make.
//!
//! Run with: cargo run --release -p mantel-store --example spike_as_of

use std::time::Instant;

use mantel_core::{new_id, Command, DateRange, Entity, FieldValue, Visibility};
use mantel_store::Campaign;
use serde_json::json;

fn main() {
    let tmp = tempfile::tempdir().unwrap();
    let mut c = Campaign::create(&tmp.path().join("Bench.mantel"), "Bench").unwrap();

    // 10,000 places: 2,000 "regions" and 8,000 others.
    let t = Instant::now();
    let entities: Vec<Entity> = (0..10_000)
        .map(|i| Entity::new("place", format!("Place {i}")))
        .collect();
    let ids: Vec<_> = entities.iter().map(|e| e.id).collect();
    let rulers: Vec<_> = ids[2_000..2_050].to_vec(); // 50 places stand in for factions
    c.execute(
        "Bulk create",
        "bench",
        Command::Batch {
            commands: entities
                .into_iter()
                .map(|entity| Command::CreateEntity { entity })
                .collect(),
        },
    )
    .unwrap();
    println!("create 10,000 entities in one batch: {:?}", t.elapsed());

    // Each region changes ruler 25 times over 5,000 days: 50,000 dated values.
    let t = Instant::now();
    let mut values = Vec::with_capacity(50_000);
    for (r, &region) in ids[..2_000].iter().enumerate() {
        for k in 0..25i64 {
            values.push(Command::PutFieldValue {
                value: FieldValue {
                    id: new_id(),
                    entity: region,
                    field: "ruler".into(),
                    value: json!(rulers[(r + k as usize) % rulers.len()].to_string()),
                    valid: DateRange {
                        from: Some(k * 200),
                        to: if k == 24 { None } else { Some((k + 1) * 200) },
                    },
                    visibility: Visibility::GmOnly,
                },
            });
        }
    }
    c.execute("Bulk values", "bench", Command::Batch { commands: values })
        .unwrap();
    println!("create 50,000 dated values in one batch: {:?}", t.elapsed());

    {
        let conn = c.connection();
        conn.execute_batch("ANALYZE;").unwrap();

        // A: every region's ruler as of a day (the political map mode, whole world).
        let mut st = conn
            .prepare(
                "SELECT entity, value FROM field_values
             WHERE field = 'ruler'
               AND (valid_from IS NULL OR valid_from <= ?1)
               AND (valid_to IS NULL OR valid_to > ?1)",
            )
            .unwrap();
        let mut worst = std::time::Duration::ZERO;
        let mut total = std::time::Duration::ZERO;
        let days = [0i64, 1_234, 2_500, 3_999, 4_800, 6_000];
        for &d in &days {
            let t = Instant::now();
            let n = st.query_map([d], |_| Ok(())).unwrap().count();
            let el = t.elapsed();
            assert_eq!(n, 2_000, "every region has exactly one ruler on day {d}");
            worst = worst.max(el);
            total += el;
        }
        println!(
            "A. all 2,000 regions' rulers as of a day: worst {worst:?}, mean {:?}",
            total / days.len() as u32
        );

        // F: load the field's whole timeline into memory once, then answer each
        // slider position in memory (the fallback in plan §3).
        let t = Instant::now();
        let timeline: Vec<(String, Option<i64>, Option<i64>, String)> = conn
            .prepare("SELECT entity, valid_from, valid_to, value FROM field_values WHERE field = 'ruler'")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        println!(
            "F1. load 50,000 ruler values into memory: {:?}",
            t.elapsed()
        );
        let t = Instant::now();
        let mut n = 0;
        for d in 0..1_000i64 {
            n = timeline
                .iter()
                .filter(|(_, f, to, _)| f.is_none_or(|f| f <= d) && to.is_none_or(|to| to > d))
                .count();
        }
        assert_eq!(n, 2_000);
        println!(
            "F2. as-of from memory, 1,000 slider positions: {:?} each",
            t.elapsed() / 1_000
        );

        // B: 500 visible regions (a zoomed-in view), through a temp table of ids.
        conn.execute_batch("CREATE TEMP TABLE visible (id TEXT PRIMARY KEY);")
            .unwrap();
        {
            let mut ins = conn
                .prepare("INSERT INTO visible (id) VALUES (?1)")
                .unwrap();
            for id in &ids[..500] {
                ins.execute([id.to_string()]).unwrap();
            }
        }
        let mut st = conn
        .prepare(
            "SELECT v.entity, v.value FROM visible JOIN field_values v ON v.entity = visible.id AND v.field = 'ruler'
             WHERE (v.valid_from IS NULL OR v.valid_from <= ?1) AND (v.valid_to IS NULL OR v.valid_to > ?1)",
        )
        .unwrap();
        let mut worst = std::time::Duration::ZERO;
        for &d in &days {
            let t = Instant::now();
            let n = st.query_map([d], |_| Ok(())).unwrap().count();
            assert_eq!(n, 500);
            worst = worst.max(t.elapsed());
        }
        println!("B. 500 visible regions' rulers as of a day: worst {worst:?}");

        // C: one entity's whole bundle (the inspector).
        let t = Instant::now();
        for id in &ids[..100] {
            c.bundle(*id).unwrap();
        }
        println!(
            "C. inspector bundle (entity + 25 values): {:?} each",
            t.elapsed() / 100
        );

        // D: list all entities sorted by name (a list view).
        let t = Instant::now();
        let n = c.entities(Some("place")).unwrap().len();
        println!("D. list {n} entities sorted by name: {:?}", t.elapsed());
    }
    // E: reopen (with automatic snapshot).
    let dir = c.dir().to_path_buf();
    drop(c);
    let t = Instant::now();
    let _c = Campaign::open(&dir).unwrap();
    println!(
        "E. open the campaign (includes an automatic snapshot): {:?}",
        t.elapsed()
    );
}
