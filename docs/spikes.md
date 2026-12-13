# Spike results (Milestone 0)

The four spikes from [plan.md §3](plan.md#3-risks-and-spikes): what each tested, what was measured, and the decision.

Measured on the development machine (Windows 11, release builds for Rust).

---

## S4. As-of queries

**Question:** can SQLite answer "all values as of day D" fast enough for a dragged timeline slider?

**Code:** [crates/mantel-store/examples/spike_as_of.rs](../crates/mantel-store/examples/spike_as_of.rs). Run with `cargo run --release -p mantel-store --example spike_as_of`.

**Setup:** 10,000 places; 2,000 of them "regions" whose ruler changes 25 times over 5,000 days (50,000 dated values), all created through the command system.

| Measurement | Result | Target |
|---|---|---|
| Create 10,000 entities in one command batch | 0.3 s | — |
| Create 50,000 dated values in one batch | 1.6 s | — |
| A. Every region's ruler as of a day (SQL) | mean 9.5 ms, worst 27 ms | 20 ms |
| B. 500 visible regions' rulers as of a day (SQL, temp table of ids) | worst 27 ms | 20 ms |
| F1. Load one field's whole timeline (50,000 values) into memory | 15 ms | — |
| F2. As-of from memory, per slider position | 0.03 ms | 20 ms |
| C. One entity with 25 values (the inspector) | 0.05 ms | — |
| D. List 10,000 entities sorted by name | 11 ms | — |
| E. Open the campaign, with an automatic snapshot | 0.1 s | 1 s |

**Decision:**
- Ordinary reads (inspector, lists, a single as-of lookup) go straight to SQLite.
- The timeline slider and map modes use an **in-memory timeline cache** per field: loaded once when a map mode needs it (about 15 ms), kept up to date from command change events, and queried in memory while the slider moves. This meets the target with a wide margin.
- The SQL as-of query stays as the fallback and for one-off lookups.

---

## S2. Shared borders

**Question:** can regions share edges so moving one corner moves both neighbours, with split and merge?

**Code:** promoted directly into [crates/mantel-atlas/src/topology.rs](../crates/mantel-atlas/src/topology.rs) with tests.

**Model:** regions are rings of *shared vertex ids*. Neighbours use the same ids along their common border, so a border can't drift apart, and moving a corner moves it for every region that uses it. Regions have parts, each with an outer ring and holes.

**Tested:**
- Moving a corner shared by three regions changes all three areas and the total stays exact (no gaps or overlaps).
- Inserting a corner on a shared border adds it to both neighbours' rings.
- Splitting a region along a path through a new corner; merging two regions along their shared border; merging back to the original.
- Holes (a lake in a country) with an island region sharing the shore.
- Hit-testing picks the smallest region under a point; snapping finds the nearest corner within a tolerance.
- Merging regions that don't touch is refused.

**Decision:** use the shared-vertex ring model. No geometry crate is needed yet (areas and point-in-polygon are a few lines each).

**Known limits, for Milestone 2:**
- Merge needs the shared border to be one continuous stretch; two regions touching along two separate stretches (enclosing a third) need a more general merge.
- Split works on a region's first part only.
- Drawing a new region next to an existing one must snap to its corners (and insert corners on its edges) to share the border. The snapping primitives exist; the drawing tool comes in Milestone 2.
- Large maps will need a spatial index for hit-testing (an R-tree) once there are hundreds of regions.

---

## S1. Deep-zoom renderer

**Question:** can a WebGL renderer in the app's WebView pan and zoom smoothly from a whole world down to a city street, with nested maps, thousands of pins and labels?

**Code:** removed once the real Atlas replaced it (Milestone 1, 2026-12-13); see `ui/src/lib/atlas/renderer.ts`, which keeps its lessons. The spike is in git history before that if the benchmark is wanted again.

**Setup:**
- Three nested maps: a world 20,480 units across; a region inside it with 8× more detail; a city inside the region with 64× more detail than the world. Each map is a pyramid of 256 px tiles (generated in a canvas, standing in for decoded image tiles).
- A child map fades in as it grows from 300 to 800 screen pixels wide.
- 2,000 pins and 150 text labels, each label with a zoom range.
- At most 12 new tiles a frame (standing in for asynchronous loading); a cache of 600 textures.
- The benchmark flies a fixed 22-second path: whole world → region → city street (200× zoom) → back out.

**Result** (Tauri dev window, 1400×900, WebView2, 165 Hz monitor):

| | |
|---|---|
| Frames | 3,624 in 22 s |
| Mean | 165 fps (6.06 ms), the monitor's refresh rate |
| 99th percentile | 6.2 ms |
| Worst frame | 6.4 ms |

The renderer kept up with the display the whole way, including the cross-fades where all three maps draw at once. Since the frame rate is capped by the display, the real headroom is larger than these numbers show.

**Bug found and fixed in the spike:** the texture cache evicted textures that visible tiles were still drawing, which crashed the renderer. The cache now never evicts a texture in use, and refreshes a texture's place whenever it's drawn. The real map code (Milestone 2) must keep the same rule.

**Decision:** PixiJS 8 with WebGL for the atlas. Image tiles are cut by the Rust side (task 2.2) and loaded asynchronously, a few per frame.

**For Milestone 2:**
- Pins overlap badly where many places are close together (visible in the spike's region view); pins need clustering or decluttering by zoom.
- Labels need collision handling so they don't overprint.
- Test on a 60 Hz laptop with integrated graphics before release; this machine's numbers are an upper bound.

## S3. Rich text and Markdown

**Question:** can the rich-text editor save as plain Markdown, including Mantel's own syntax (entity links, secrets, callouts), and read it back without losing or changing anything?

**Code:** [ui/src/lib/markdown.ts](../ui/src/lib/markdown.ts) with tests in [ui/src/lib/markdown.test.ts](../ui/src/lib/markdown.test.ts) (run `npm test` in `ui/`). TipTap 3 (ProseMirror) for the editor, prosemirror-markdown and markdown-it 15 for conversion.

**Syntax** (also read by the player filter in `mantel-core`):

```text
[[<entity id>|Name]]              link to an entity
:::secret … :::                   GM-only passage
:::known-to <pc id> … :::         passage for those characters only
:::callout read-aloud … :::       boxed passage (read-aloud, gm-note, rumour)
```

Outer fenced blocks are written with more colons than the blocks inside them (`::::callout` around `:::secret`), so nesting is never ambiguous.

**Tested** (11 tests, all passing): headings, bold, italic, strikethrough, inline code, links, ordered and nested lists, quotes, rules, code blocks, entity links, secret and known-to blocks, callouts, three levels of nesting, and fences inside code blocks. For each: Markdown → document → Markdown → document gives the same document, and writing it a second time gives identical text. Malformed entity links stay as plain text.

**Bug found and fixed in the player filter:** the Rust filter closed a secret at the first `:::` line, so a callout *inside* a secret ended the secret early and leaked the rest to players. It now matches fences by length as Markdown does, keeps callouts (filtering inside them) and ignores fences inside code blocks. Four new tests cover these cases, including leak attempts.

**Decision:** TipTap 3 with this Markdown syntax. Bodies are stored as Markdown in the database, so they stay readable outside Mantel and diff cleanly.

**For Milestone 1:**
- Tables and images are switched off for now; add them with round-trip tests.
- Inline secrets (a secret phrase within a sentence) are not supported; see questions log #3.
- An entity link shows the name saved in the text; the editor should show the entity's current name and offer to update the saved text.
