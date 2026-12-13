# Mantel: development plan

Version 0.1 (draft), 2026-12-13. Based on [design.md](design.md).

This plan turns the design into milestones. Each milestone ends with something you can use, and with a short list of checks that say it's done. Section numbers like "§8" refer to the design document.

---

## 1. Decisions this plan assumes

These answer the open questions in design §27 well enough to start. Any of them can be revisited; the ones marked **confirm** affect Milestone 0.

| # | Question | Assumed answer | Why |
|---|---|---|---|
| 1 | Frontend framework | **Svelte 5 + TypeScript + Vite** (confirm) | Small, fast, little boilerplate, good fit for a panel-heavy desktop UI. SolidJS would also work; Svelte has the larger ecosystem. |
| 2 | Sharing Hearthfire's protocol | **Split a `hearth-protocol` crate out of `hearth-core`** when the bridge starts (Milestone 6). Until then Mantel needs nothing from Hearthfire. | Keeps Hearthfire's rules engine out of Mantel; both apps break at compile time when the protocol changes. |
| 3 | How Mantel connects | As a normal GM connection to start; a separate "tool" connection type can come later if the online list gets confusing. | No Hearthfire change needed for a first version. |
| 4 | Deep zoom nesting | Test to 8 levels. | Covers world → continent → country → province → city → district → building → floor. |
| 5 | Undo of bridge pushes | Pushes are outside undo. Undoing the Mantel-side change marks the link as "out of date"; the GM pushes again or reverts in Hearthfire. | Undo must never silently change a live game. |
| 6 | Co-GMs | Not planned. Archive/zip sharing only. | One GM per campaign keeps storage simple. |
| 7 | Tablet viewer | Not planned. Pop-out windows cover the second-screen case. | |
| 8 | Hearthfire additions | Protocol crate split and system display hints before the bridge; the rest during or after it. | See Milestone 6. |
| — | Repository | Own git repo at `E:\Mantel`, MIT, GitHub, CI like Hearthfire's. | |
| — | Database access | `rusqlite` with bundled SQLite (includes FTS5), no ORM. | Predictable, fast, no build-time database. |
| — | Geometry | `geo` crate for maths (areas, contains, simplify); Mantel's own shared-edge structure for regions on top. | No existing crate does editable shared borders well. |
| — | Map renderer | PixiJS v8 (WebGL, WebGPU later) with Mantel's own tile and camera code. | Full control over nested fading; mature and fast. |
| — | Text editor | TipTap (ProseMirror) with a Markdown serialiser and custom nodes for links, secrets and callouts. | |

---

## 2. Built in from day one

Some things are cheap at the start and expensive to add later. These go into the schema and core in Milestone 0, even though their interface comes later:

- **Visibility** columns on entities, fields, links and map items, defaulting to *GM only* (UI in Milestone 5).
- **Date ranges** (`valid_from`, `valid_to`) on entities, links, field values and map items, stored as a calendar-independent day number (UI in Milestone 3).
- **Every change is a command** with an inverse, recorded in history. No code path writes to the database without one.
- **Kinds as data**: built-in kinds are defined in the same format as custom kinds will be (Milestone 8 only adds the editor).
- **Hearthfire link slots** on entities (empty until Milestone 6).
- **Translatable interface text**: all UI strings through a translation function from the first screen.
- **Player filter function exists** (trivially "hide everything GM-only") from Milestone 1, so every later feature is written against it.

---

## 3. Risks and spikes

Four parts are new or hard. Each gets a short, throwaway prototype (a **spike**) in Milestone 0, before the real code depends on it.

| Spike | Question it answers | Done when | If it fails |
|---|---|---|---|
| **S1. Deep-zoom renderer** | Can PixiJS in a Tauri web view pan and zoom a tiled 20k px map with nested child maps fading in, at 60 fps? | A prototype with 3 nested levels, 2,000 pins, and smooth fades on a mid-range laptop, on Windows (WebView2). | Try OpenLayers with a custom projection; or render tiles in Rust with `wgpu` in a native layer. |
| **S2. Shared borders** | Can regions share edges so moving one vertex moves both neighbours, with split and merge? | A Rust prototype with tests: draw 3 adjacent regions, move a shared vertex, split one, merge two, and areas stay correct. | Store independent polygons and snap on edit (simpler, borders can drift). |
| **S3. Rich text ↔ Markdown** | Does TipTap round-trip Markdown with entity links, secret blocks, callouts and read-aloud boxes without losing anything? | Round-trip tests over a fixture set pass; editing feels like a word processor. | Store ProseMirror JSON as the source and generate Markdown only for export. |
| **S4. As-of queries** | Can SQLite answer "all values and links as of date D" for 10,000 entities fast enough for a dragged slider? | Query for the visible map's regions and their ruling faction as of D in under 20 ms with 10k entities and 50k dated values. | Cache per-date snapshots in memory; or precompute change points and binary-search them. |

A fifth risk is a build environment one: Hearthfire's README notes that Windows **Smart App Control** blocks Cargo build scripts. Milestone 0 confirms the build works on this machine (or in WSL) before anything else.

---

## 4. Milestones

Sizes are relative: **S** (an evening or two), **M** (a few sessions), **L** (a week or more of sessions). No calendar dates; they depend on available time.

### Milestone 0: Foundations

**Goal:** an empty but real application: open or create a campaign, create a Place, rename it, undo, quit, reopen, and it's still there.

| Task | Size | Notes |
|---|---|---|
| 0.1 Repo setup: git, MIT license, README, `.gitignore`, Cargo workspace, crate stubs (design §24) | S | |
| 0.2 Confirm the Windows build (Smart App Control) | S | Fall back to WSL if blocked |
| 0.3 Tauri 2 app with Svelte + TypeScript + Vite frontend | S | One window, dev and build commands |
| 0.4 CI: fmt, clippy, tests (Rust), type-check, lint and tests (frontend), on Windows and Linux | S | Copy Hearthfire's CI layout |
| 0.5 Spikes S1–S4 | L | In a `spikes/` folder; results written up in `docs/spikes.md`; code deleted or promoted |
| 0.6 Campaign folder: create, open, lock file, recent campaigns list, start screen | M | |
| 0.7 SQLite store: schema v1 (entities, field values with dates, links, visibility, assets, history), migrations framework, WAL | M | Design §5–6 |
| 0.8 Command system: command type, apply, inverse, undo/redo stacks, persistent history, change events to the UI | M | Design §24 |
| 0.9 Kind registry: built-in kinds as data; Place kind only for now | S | |
| 0.10 UI shell: title bar, activity bar, main area with tabs, inspector panel, timeline strip placeholder, resizable panels | M | Design §4 |
| 0.11 Command palette (commands only; search comes in M1) | S | |
| 0.12 Themes (dark, light) via CSS variables; interface scale; translation setup | S | |
| 0.13 Snapshots on open, manual snapshot, restore | S | |

**Done when**
- Create a campaign, add a Place, rename it, undo the rename, close, reopen: the Place is there with its history.
- Killing the app mid-edit loses nothing.
- CI is green on Windows and Linux.
- Each spike has a written result and a decision.

---

### Milestone 1: World and Atlas

**Goal:** you can start entering your real campaign: places, people, factions and faiths with text and links, on a zoomable world map with nested maps.

| Task | Size | Notes |
|---|---|---|
| 1.1 All core kinds defined: Place, Character, Faction, Faith, People, Language, Commodity, Artifact, Creature, Event, Note | M | Fields from design §6 |
| 1.2 Inspector: header, typed field editors (text, number, choice, date placeholder, entity link, list of links, image, checkbox), inline editing | L | |
| 1.3 Rich text editor (from S3): toolbar, Markdown shortcuts, callouts, read-aloud boxes, images | L | |
| 1.4 Entity links in text (`@` and `[[`), create-while-linking, hover previews | M | |
| 1.5 Typed links between entities with inverse names; links panel; backlinks | M | |
| 1.6 Assets: import images (drag and drop), content-addressed storage, Library view | M | |
| 1.7 Map import and tiling on a background thread, with progress | M | From S1 |
| 1.8 Map scale (draw a known distance) and units | S | |
| 1.9 Atlas view: pan, zoom, tiles, camera; pins with icons, labels, zoom ranges; select pin → inspector | L | From S1 |
| 1.10 Nested maps: anchor a child map (move, rotate, scale, 4-corner warp), deep-zoom fade, breadcrumb, double-click to jump in | L | |
| 1.11 Floors/levels for a place, level switcher | M | |
| 1.12 Place hierarchy (parent place) with a tree view | S | |
| 1.13 Search: FTS5 index, command palette finds entities by name and alias, global search with filters | M | |
| 1.14 List view per kind: sortable, filterable, chosen columns | M | |
| 1.15 Tabs, split views, pop-out windows | M | |
| 1.16 Ruler on maps | S | |
| 1.17 Markdown folder export (everything, no filter yet) | S | Early escape hatch for your data |

**Done when**
- The starting region of your campaign is in Mantel: a world map, a region map nested in it, a city map nested in that, with places, NPCs and factions linked together.
- Panning and zooming through all three levels is smooth.
- Any entity is found from the palette within a few keystrokes.
- Export to Markdown produces readable files.

**Status (2026-12-13):** all tasks built. The done-when run used a made-up region: a 12000×8000 px world with a region map and a city map nested in it, a keep with three floors, and places, an NPC and a faction linked together. Zooming with the mouse wheel from the whole world down to the keep kept every frame under 7 ms. Each entity was the top palette hit after three or four letters, and the export read cleanly. Entering your own campaign's region is the part left for you.

**Checkpoint:** from here Mantel is useful for your campaign prep, so dogfooding starts. Problems found while prepping feed into the next milestones.

---

### Milestone 2: Regions and map modes

**Goal:** borders, routes and the strategy-game map modes.

| Task | Size | Notes |
|---|---|---|
| 2.1 Shared-border region store (from S2) in `mantel-atlas`, with tests | L | |
| 2.2 Region drawing tools: polygon, freehand, snap to borders, split, merge, holes, multi-part | L | |
| 2.3 Region ↔ place linking; selecting a region selects its place | S | |
| 2.4 Routes (roads, rivers, trade routes) with type and linked entities | M | |
| 2.5 Labels along paths | M | |
| 2.6 Layers panel: create, show, hide, lock, GM-only | M | |
| 2.7 Hit-testing: smallest item under cursor, Alt-click to cycle | S | |
| 2.8 Map-mode engine: colour regions by a rule, legend, symbols | M | |
| 2.9 Built-in modes: Political, Influence, Religious, Cultural, Economic | M | Design §9 |
| 2.10 Influence links with strength (faction/faith/people → region); blended and hatched fills | M | |
| 2.11 Exports/imports on places; export icons in the Economic mode | S | |
| 2.12 Custom map modes from any field, saved, switched with number keys | M | |
| 2.13 Pattern fills and colour-blind-safe palettes | S | |
| 2.14 Overlay grid (square or hex) | S | |

**Done when**
- Countries drawn once show correctly in all five built-in modes.
- Moving a shared border vertex moves both neighbours, and undo puts it back.
- A custom mode built from a custom field works.

---

### Milestone 3: Time

**Goal:** calendars, history, and the whole app viewed "as of" a date.

| Task | Size | Notes |
|---|---|---|
| 3.1 `mantel-calendar`: custom calendars (months, weeks, leap rules, intercalary days, moons, eras), conversion to and from day numbers, formatting; extensive tests | L | |
| 3.2 Calendar editor UI | M | |
| 3.3 Campaign date; advancing time as a logged action | S | |
| 3.4 Date ranges editable on entities, links and field values; "change as of a date" in the inspector | M | |
| 3.5 As-of engine (from S4) wired to inspector, lists, graphs and map modes | L | |
| 3.6 Timeline strip: slider, play button, current-date marker | M | |
| 3.7 Timeline view: zoomable, swimlanes, eras, drag to re-date | L | |
| 3.8 Dated map items: pins, regions' rulers, maps with date ranges | M | |
| 3.9 War kind; fronts with keyframes and interpolation; occupation; battles as events | L | Design §14 |
| 3.10 Conflict map mode | S | |
| 3.11 Character location over time (moving pins) | M | |
| 3.12 Future events, and "what falls in this jump" when advancing the date | S | |

**Done when**
- Dragging the slider across a war shows borders changing hands and the front moving, smoothly.
- A custom calendar with leap years and an intercalary festival round-trips every date in a 10,000-year range (property tests).

---

### Milestone 4: Campaign

**Goal:** the campaign-running side: quests, story, choices, sessions.

| Task | Size | Notes |
|---|---|---|
| 4.1 Quest kind with objectives, prerequisites, deadlines; quest board (drag between statuses) | L | Design §16 |
| 4.2 Arc kind; arc board | M | |
| 4.3 Decisions: options, choice, consequences (now or scheduled) | M | |
| 4.4 Consequence queue | S | |
| 4.5 Clues and conclusions; coverage check ("three clue rule") | M | |
| 4.6 Threads and foreshadowing marks | S | |
| 4.7 Story graph view (decisions, quests, events over time) | L | |
| 4.8 Player characters: hooks, hook tracker, spotlight tracker | M | Design §15 |
| 4.9 NPC table card (voice, mannerisms, wants); attitude toward each PC with history | M | |
| 4.10 Session kind: plan template, prep checklist | M | Design §17 |
| 4.11 Prep dashboard (open quests, deadlines, consequences due, threads, unused hooks, clocks) | M | |
| 4.12 Session mode layout: quick-note box with timestamps and `@` mentions, one-key actions | L | |
| 4.13 Session log built from notes and actions; attendance; recap text | M | |
| 4.14 Campaign map mode (party path, quest locations) | S | |
| 4.15 Relationship web and family trees | M | |

**Done when**
- A full session can be prepped, run in session mode, and logged afterwards, with decisions and their consequences recorded.
- The prep dashboard for the next session shows what the last one left open.

---

### Milestone 5: Secrets and players

**Goal:** visibility everywhere, and everything players may see.

| Task | Size | Notes |
|---|---|---|
| 5.1 Visibility controls on entities, fields, links and map items | M | Schema exists since M0 |
| 5.2 Secret and "known to" passages in the editor, shaded | M | |
| 5.3 Reveals: record when and to whom; reveal history in the inspector | M | |
| 5.4 The player filter, complete, with thorough tests (nothing GM-only ever passes) | L | The safety-critical piece |
| 5.5 Player preview mode for the whole window | M | |
| 5.6 Known areas on maps; player map export | M | |
| 5.7 Player gazetteer export (static HTML, then PDF) | L | |
| 5.8 Markdown export with the player filter | S | |
| 5.9 Player timeline export | S | |

**Done when**
- For a test campaign full of secrets, every player-facing output (preview, exports) has been checked by automated tests to contain no GM-only text, field, link or map item.

---

### Milestone 6: Hearthfire bridge

**Goal:** Mantel and Hearthfire exchange data.

**Hearthfire-side work** (in the Hearth repo, done first):

| Task | Size | Notes |
|---|---|---|
| H1 Split `hearth-protocol` out of `hearth-core` (messages, ops, ids, access levels); `hearth-core` re-exports it | M | Must not change Hearthfire's behaviour; run its full test suite and the `derive_snapshot` check |
| H2 System display hints: manifest section naming summary fields (level, type, challenge) and filterable fields; add them to PF1e, d20-lite and 5e | M | |
| H3 Show request a GM connection can send (journal page, image) | S | |
| H4 Linked-actor change notification (or confirm that `applied` ops already cover it) | S | |
| H5 Encounter difficulty hook in system scripts (optional per system) | M | Can come after the bridge |
| H6 Map notes on scenes linking to journal entries | M | Can come after the bridge |

**Mantel-side work:**

| Task | Size | Notes |
|---|---|---|
| 6.1 VTT adapter trait in `mantel-bridge` | S | |
| 6.2 Hearthfire adapter: connect, version check, GM key in the OS credential store, world-id check | M | |
| 6.3 Read: system info and display hints, collections, party, existing actors/scenes/journals; cache in the campaign folder | M | |
| 6.4 Catalogue browser: search, filter, stat block preview | M | |
| 6.5 Linked records: link, push (Mantel-owned parts), pull (Hearthfire-owned parts), unlink, "edited in Hearthfire" diff | L | |
| 6.6 Push NPCs and monsters as actors | M | |
| 6.7 Encounter kind: creatures, battle map, placement, push as a scene with hidden tokens, update on re-push, in-play warning | L | Design §18 |
| 6.8 Push journals through the player filter; quest log and recaps kept up to date | M | |
| 6.9 Show to players from session mode | S | Needs H3 |
| 6.10 Offline queue of pushes | M | |
| 6.11 Integration tests against a real `hearth-server` started in-process | M | |

**Done when**
- In a test world, you can plan an encounter from the PF1e bestiary, push it, and see it set up in Hearthfire with hidden tokens.
- An NPC's story edits in Mantel and HP changes in Hearthfire never overwrite each other.
- Disconnecting mid-session and reconnecting loses nothing.

**Early option:** if encounter planning is needed for the current campaign before M6, tasks H1, 6.1–6.4 (read-only catalogue browsing) can move up to right after Milestone 1.

---

### Milestone 7: Tools

| Task | Size | Notes |
|---|---|---|
| 7.1 Rollable tables (weights, nested tables, entity results), dice roller | M | Design §21 |
| 7.2 Name generator from GM lists and Markov-style training | M | |
| 7.3 Quick NPC | S | |
| 7.4 Random encounter tables per region and route | S | |
| 7.5 Weather tables by region and season | S | |
| 7.6 Travel planner (routes, travel modes, speeds) | M | |
| 7.7 Faction clocks, diplomacy matrix, faction turn | M | Design §11 |
| 7.8 Trade-route cut-offs and shortages | S | |
| 7.9 Saved searches as smart lists; graph view; "what's here" | M | |
| 7.10 Import: Markdown folders (Obsidian), CSV | M | |
| 7.11 Campaign archive import/export | S | |

---

### Milestone 8: Extensibility

| Task | Size | Notes |
|---|---|---|
| 8.1 Custom fields and custom kinds editor | M | Kinds are already data since M0 |
| 8.2 Entity templates; campaign template files (kinds, fields, link types, calendars, tables) | M | |
| 8.3 Custom link types | S | |
| 8.4 Rhai scripting through the command system, undoable | L | |
| 8.5 Plugin packages per campaign | M | |
| 8.6 Rebindable shortcuts | S | |

---

### Milestone 9: Release

Runs alongside from Milestone 1, finished here.

| Task | Size | Notes |
|---|---|---|
| 9.1 Release workflow: installers for Windows, macOS, Linux; updater signing (as Hearthfire) | M | Can start after M1 for early builds |
| 9.2 Performance pass against design §25 targets, with a generated 10k-entity benchmark campaign | M | |
| 9.3 Accessibility pass: keyboard, focus, screen-reader labels, map list alternative | M | |
| 9.4 User guide (`docs/`) and in-app first-run tour | M | |
| 9.5 Schema-migration tests from every released version | S | |

---

## 5. Order and dependencies

```
M0 Foundations
 └─ M1 World and Atlas  ──────────────┐  (dogfooding starts)
     ├─ M2 Regions and map modes      │
     │   └─ M3 Time ──────────────────┤
     ├─ M4 Campaign ──────────────────┤  (M4 can run beside M2/M3)
     └─ M5 Secrets and players ───────┤
                                      └─ M6 Hearthfire bridge (needs M5 for pushes)
                                          └─ M7 Tools, M8 Extensibility (any order)
 M9 Release: alongside, from M1
```

- **M4 doesn't need M2 or M3** except for dated consequences (which wait for M3's calendar); it can be built in parallel.
- **M6 needs M5** for anything pushed to players. Read-only catalogue browsing does not, so it can come early (see the early option above).

---

## 6. How work is done

- **Branches and PRs** per task or small group of tasks; CI must pass.
- **Tests**: unit tests in each crate; property tests for the calendar, geometry and player filter; round-trip tests for text and exports; integration tests for the bridge against a real Hearthfire server; a few end-to-end UI tests per milestone (Playwright through the Tauri web view or the Vite dev server).
- **Fixture campaign**: a generated "test world" with every kind, nested maps, wars, secrets and sessions, used by tests and benchmarks. No game-system content in it.
- **Docs move with the code**: the design document is updated when a decision changes; each milestone adds a short user-facing guide page.
- **No system data**: CI fails if anything under `packs/`, `systems/` or similar appears, and a check runs for known game-content file names.
- **Your campaign data stays local**: never committed to the Mantel repo; keep it in its own folder (and its own private backup, as with Hearthfire's `local/`).

---

## 7. First steps

The first working sessions, in order:

1. Create the repository, workspace, Tauri + Svelte app, and CI (tasks 0.1–0.4), and confirm the Windows build.
2. Spike S1 (deep-zoom renderer), the riskiest and most visible piece.
3. Spikes S2–S4.
4. Store, commands and UI shell (0.6–0.13), using what the spikes taught.
