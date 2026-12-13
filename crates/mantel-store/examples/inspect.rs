//! Print a campaign's entities and recent history.
//!
//! `cargo run -p mantel-store --example inspect -- "<path to Name.mantel>"`

use std::path::PathBuf;

use mantel_store::Campaign;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("usage: inspect <campaign folder>")?,
    );
    let c = Campaign::open(&dir)?;
    let info = c.info()?;
    println!("{} (schema {})", info.name, info.schema_version);
    for e in c.entities(None)? {
        println!(
            "  {} {:<24} parent={:?}",
            e.kind,
            e.name,
            e.parent.map(|p| p.to_string()[..8].to_string())
        );
    }
    println!("history (newest first):");
    for h in c.history(20)? {
        println!(
            "  #{:<3} {}{}",
            h.seq,
            h.label,
            if h.undone { " (undone)" } else { "" }
        );
    }
    Ok(())
}
