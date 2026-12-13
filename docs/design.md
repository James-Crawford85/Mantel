# Mantel: design document

Version 0.1 (draft), 2026-12-13

Mantel is a local desktop application for building a campaign world and running a campaign in it. It is for the game master. It holds the world (places, peoples, factions, faiths, history), the maps that tie them together, and the campaign that plays out in it (quests, story, choices, sessions, encounters).

Mantel works on its own. It can also connect to [HearthfireVTT](https://github.com/James-Crawford85/hearthfire-vtt) and exchange data with it: it reads monsters and player characters from Hearthfire, and it sends NPCs, monsters, encounters and handouts back.

The name comes from the shelf above the hearth, where the maps, trophies and keepsakes are kept.

---

## Contents

1. [Goals and principles](#1-goals-and-principles)
2. [Mantel and Hearthfire](#2-mantel-and-hearthfire)
3. [How a GM uses it](#3-how-a-gm-uses-it)
4. [The application window](#4-the-application-window)
5. [Campaign files and storage](#5-campaign-files-and-storage)
6. [Data model](#6-data-model)
7. [Text, links and secrets](#7-text-links-and-secrets)
8. [The Atlas (maps)](#8-the-atlas-maps)
9. [Map modes](#9-map-modes)
10. [Time, calendars and history](#10-time-calendars-and-history)
11. [Factions and politics](#11-factions-and-politics)
12. [Economy and trade](#12-economy-and-trade)
13. [Faiths](#13-faiths)
14. [Wars and conflict](#14-wars-and-conflict)
15. [Characters](#15-characters)
16. [Story: arcs, quests, clues and choices](#16-story-arcs-quests-clues-and-choices)
17. [Sessions](#17-sessions)
18. [Encounters](#18-encounters)
19. [The Hearthfire bridge](#19-the-hearthfire-bridge)
20. [Search, navigation and views](#20-search-navigation-and-views)
21. [Generators and tables](#21-generators-and-tables)
22. [Import, export and sharing with players](#22-import-export-and-sharing-with-players)
23. [Customisation and extension](#23-customisation-and-extension)
24. [Architecture](#24-architecture)
25. [Quality requirements](#25-quality-requirements)
26. [Release outline](#26-release-outline)
27. [Open questions](#27-open-questions)
28. [Glossary](#28-glossary)

---

## 1. Goals and principles

### Goals

- **Local first.** The campaign lives on the GM's machine, in a folder they own. Mantel needs no account, no server and no internet connection. The only network traffic is the optional link to a Hearthfire server the GM chooses.
- **A tool, not a wiki.** Mantel should feel like a map editor or a strategy game's interface, not like browsing web pages. The map is the home screen. You select things; you don't navigate to pages.
- **The world and the campaign in one place.** Lore, maps, history, quests, choices and session notes all link to each other, so selecting a city shows its people, its history and the quests that touch it.
- **Rules-agnostic.** Mantel ships with no game system data: no rules, no monsters, no spells, no setting content, no calendars from published settings. Anything system-specific comes from the GM or from Hearthfire.
- **Works alone, better together.** Every feature works without Hearthfire. The bridge adds live exchange; it is never required.

### Principles

- **One owner per piece of data.** Mantel owns story and world data. Hearthfire owns rules data and anything that changes in play. Linked records point at each other; neither tool edits the other's part. (See [section 19](#19-the-hearthfire-bridge).)
- **Draw once, see it many ways.** Borders, routes and fronts are data with properties, not paint. Political, religious and economic views are different colourings of the same shapes.
- **Time is a dimension of everything.** Anything can have a date range. The whole application can be viewed "as of" a date.
- **Secrets can't leak by accident.** Visibility is part of the data model, and anything leaving Mantel for players goes through one filter.
- **Detail where you need it.** A world can be a single map with a few pins or ten levels deep. Nothing requires filling in.
- **Nothing is lost.** Autosave, undo for everything, history of changes, automatic backups.

### Non-goals

- Running the game at the table (tokens, dice, combat, sheets). That's Hearthfire's job.
- Knowing any game's rules. Mantel never calculates a stat, a modifier or an encounter budget itself.
- Drawing maps from scratch with terrain brushes. Mantel imports map images and draws data on top (borders, routes, pins). Map painting is left to dedicated tools (and to Hearthfire's sketch tool for battle maps).
- Hosting or multi-user editing. One GM edits a campaign at a time.

---

## 2. Mantel and Hearthfire

| | Mantel | Hearthfire |
|---|---|---|
| Purpose | Build the world, plan and track the campaign | Run the game at the table |
| Users | The GM | The GM and players |
| Owns | Places, lore, factions, history, maps of the world, quests, story, choices, session notes, encounter plans | Rules systems, actor stats, items, tokens, scenes in play, combat, chat, dice, journals as players see them |
| Runs | Desktop app, local only | Desktop app hosting a server; players join from a browser or the app |
| Knows rules | No | Yes (system packages) |

### What flows between them

**Hearthfire → Mantel (read)**
- The world's game system: its actor and item types, and the fields it marks for display (name, image, level or challenge rating, creature type).
- Collections (bestiaries, item packs) from the system and modules.
- The party: player characters and their levels.
- Existing actors, scenes and journal entries, so Mantel can link to them.
- Results that only the system can work out, such as an encounter's difficulty, when the system offers them.

**Mantel → Hearthfire (push)**
- NPCs and monsters as actors (created from a collection entry, then linked).
- Encounters as scenes: the map, hidden tokens in place, notes.
- Places, factions and other lore as journal entries, with GM secrets removed.
- Handouts, and "show this to the players" requests.
- Maps as scene backgrounds or images.

### Who owns what, for a linked NPC

| Part of the NPC | Owner | Lives in |
|---|---|---|
| Name, portrait | Mantel (pushed to Hearthfire) | Both, Mantel wins |
| Backstory, personality, goals, secrets, relationships | Mantel | Mantel |
| Where they are, when | Mantel | Mantel |
| Stat block, HP, conditions, inventory | Hearthfire | Hearthfire |
| What the players have been told | Mantel (pushed as a journal entry) | Both, Mantel wins |

Mantel keeps a read-only copy of the Hearthfire side for display and offline use, and refreshes it when connected.

---

## 3. How a GM uses it

### Building the world (long before play)
1. Create a campaign. Import a world map. Set its scale.
2. Pin countries and cities; draw borders. Fill in only what matters.
3. Add factions, faiths, peoples and their influence on regions.
4. Lay down history on the timeline: founding dates, wars, the events that set up the campaign.
5. Add nested maps for the regions the campaign starts in.

### Preparing a session
1. Open the session plan. Review open quests, unresolved threads and unused character hooks.
2. Plan the likely scenes, NPCs and encounters. Pull monsters from Hearthfire's bestiary; place them on an encounter map.
3. Push the encounters and NPCs to Hearthfire. Prepare handouts.

### At the table
1. Keep Mantel open beside Hearthfire (or on a second screen) in **session mode**: a quick-note box, the session's planned scenes, the relevant NPCs.
2. When players ask about a place or person, find it in a keystroke. See what they already know.
3. Reveal things as they come up; Mantel records when each secret was revealed and can push it to Hearthfire.
4. Log decisions as they happen.

### After the session
1. Turn quick notes into the session log. Update quest statuses.
2. Record the consequences of the players' choices, and schedule what they cause.
3. Advance the campaign date. Let the factions move.
4. Write a recap for the players (pushed to Hearthfire as a journal entry).

---

## 4. The application window

### Layout

```
┌───────────────────────────────────────────────────────────────────────┐
│ Campaign ▸ World ▸ Vael ▸ Thornmarch          [Ctrl K]   ● Hearthfire  │  title bar: breadcrumb, palette, link status
├──┬──────────────────────────────────────────────────┬─────────────────┤
│  │  [Political][Economic][Religious][Conflict][…]   │  Inspector      │
│A │                                                  │  (selection)    │
│c │                   Main view                      │                 │
│t │         (Atlas, Timeline, Board, Graph…)         │  fields         │
│i │                                                  │  text           │
│v │                                                  │  links          │
│i │                                                  │  backlinks      │
│t │                                                  │  history        │
│y ├──────────────────────────────────────────────────┤                 │
│  │  Timeline strip  ◀───────●───────────▶  4712 AR  │                 │
└──┴──────────────────────────────────────────────────┴─────────────────┘
```

- **Activity bar** (left): Atlas, Characters, Factions, Faiths, Quests, Story, Sessions, Encounters, Timeline, Library. Each switches the main view.
- **Main view**: the active tool. The Atlas is the default.
- **Inspector** (right): shows and edits whatever is selected. Every kind of object uses the same inspector shell: header (name, image, kind, visibility), fields, text, links, backlinks, history.
- **Timeline strip** (bottom): the current "as of" date and a slider. Collapsible.
- **Title bar**: breadcrumb of the current place, the command palette, and Hearthfire link status.

### Interaction rules

- **Select, don't navigate.** A click selects and fills the inspector. Double-click (or Enter) opens a focused editor in a tab. There is no page history to manage; there is a recent-selections list.
- **Tabs and splits.** The main view can hold tabs (a map, a quest board, an article being written) and split side by side.
- **Pop-out windows.** Any tab can move to its own window, for a second monitor at the table.
- **Command palette** (Ctrl K): jump to anything by name, run any command ("New quest here", "Push to Hearthfire", "Set date…").
- **Context menus** everywhere: right-click on the map, a list row, a link.
- **Drag and drop** between everything: drag a character onto a map to place them, a monster from the Hearthfire catalogue onto an encounter, an image from the desktop onto a place.
- **Undo and redo** for every change, across the whole campaign (Ctrl Z / Ctrl Shift Z).
- **Inline editing**: fields in the inspector are edited in place; there is no separate edit mode.
- **Hover previews** on every link and pin.
- **Keyboard first**: every command has a shortcut or palette entry; shortcuts can be rebound.

### Look

- Dark and light themes, plus a "parchment" theme. Themes are CSS variables, as in Hearthfire.
- Dense, desktop-style controls (like a creative tool), not large web-page spacing.
- Interface scale setting for high-DPI screens and readability.

### Player preview

A toggle (title bar) switches the whole window to **player view**: everything is shown as a chosen player (or the whole party) would see it, with secrets hidden. It uses the same filter as anything sent to Hearthfire, so what you see is exactly what they get.

---

## 5. Campaign files and storage

### A campaign is a folder

```
My Campaign.mantel/
  campaign.db            SQLite database: all entities, links, history
  assets/                images, handouts, audio (content-addressed names)
  maps/
    <map-id>/
      source.png         the original image as imported
      tiles/             generated tile pyramid (can be rebuilt)
  backups/               automatic snapshots (can be turned off or moved)
  cache/
    hearthfire/          last-seen Hearthfire data (can be deleted)
```

- One folder per campaign, so backing up, moving or syncing a campaign means copying a folder.
- `tiles/` and `cache/` are derived and can be deleted; Mantel rebuilds them.
- A campaign folder can live anywhere. Mantel keeps a list of recent campaigns.
- Two Mantel windows can't open the same campaign at once (lock file).

### Why SQLite

The data is a graph of typed objects with links, dates, geometry and history. SQLite gives transactions (a crash never leaves a half-written campaign), fast queries for "everything linked to X as of date Y", full-text search (FTS5), and a single portable file. Text stays Markdown inside the database, and the whole campaign can be exported as a folder of Markdown files at any time ([section 22](#22-import-export-and-sharing-with-players)).

### Safety

- **Autosave**: every change is written immediately (SQLite in WAL mode).
- **Undo history** survives restarting the app (kept for the last N changes).
- **Change history** per object: who changed what and when (the GM, or an import, or the Hearthfire bridge), with the ability to see and restore old versions of an object's text.
- **Snapshots**: automatic on open and every N minutes of editing; the last N kept. Manual "snapshot now" with a name ("before session 12").
- **Restore** a snapshot into a new campaign folder, or the whole campaign, always backing up the current state first.
- **Schema migrations** run on open, after a backup, when a newer Mantel opens an older campaign. An older Mantel refuses to open a newer campaign and says which version is needed.

---

## 6. Data model

### Entities

Everything a GM writes about is an **entity**. All entities share a common base:

| Field | Notes |
|---|---|
| `id` | UUID |
| `kind` | one of the built-in kinds below, or a custom kind |
| `name`, `aliases` | aliases help search and auto-linking ("the Red Duke") |
| `summary` | one line, shown in hovers and lists |
| `body` | rich text (Markdown with extensions, [section 7](#7-text-links-and-secrets)) |
| `image`, `gallery` | portrait, banner, extra images |
| `tags` | free tags, coloured |
| `fields` | the kind's typed fields, plus any custom fields |
| `visibility` | who can see it ([section 7](#7-text-links-and-secrets)) |
| `valid_from`, `valid_to` | optional in-world dates: when this exists or is true |
| `status` | kind-specific (alive/dead, active/disbanded, open/completed…) |
| `hearthfire` | links to Hearthfire records, if any |
| `created`, `updated` | real-world timestamps |

### Built-in kinds

| Kind | What it is | Key fields |
|---|---|---|
| **Place** | Anything with a location: world, continent, region, country, province, city, town, village, district, building, room, dungeon, landmark, wilderness area, plane | place type, parent place, map, population, government, ruler, notable features, danger level |
| **Character** | NPCs and player characters | role, ancestry/people, faction memberships, home, current location over time, goals, fears, secrets, voice and mannerisms, relationships, backstory hooks, PC flag and player |
| **Faction** | Nations, guilds, cults, noble houses, companies, gangs | type, leader, headquarters, goals, resources, parent/child factions, members, influence, clocks |
| **Faith** | Religions, deities, philosophies, cults | domains/portfolio (free text), symbols, holy sites, clergy, tenets, influence |
| **People** | Cultures, ancestries, ethnic groups | homelands, languages, customs, naming notes |
| **Language** | | speakers, script, sample words |
| **Commodity** | Trade goods and resources | category, sources, rarity, value notes |
| **Artifact** | Notable objects in the lore (not rules items) | owner over time, location, history, linked Hearthfire item |
| **Creature** | Lore entry for a kind of creature in this world (not a stat block) | habitat, behaviour, linked Hearthfire bestiary entries |
| **Event** | Something that happened or will happen | date or date range, places, participants, consequences, era |
| **War** | A conflict | sides, causes, fronts, battles (events), outcome |
| **Arc** | A strand of the overall story | quests, events, status, themes |
| **Quest** | A job, mystery or goal for the party | see [section 16](#16-story-arcs-quests-clues-and-choices) |
| **Clue** | A piece of information that leads somewhere | see [section 16](#16-story-arcs-quests-clues-and-choices) |
| **Decision** | A choice the players faced | see [section 16](#16-story-arcs-quests-clues-and-choices) |
| **Session** | One game session | see [section 17](#17-sessions) |
| **Encounter** | A planned scene: combat, social or exploration | see [section 18](#18-encounters) |
| **Handout** | Text or image meant for players | content, revealed to, revealed when |
| **Note** | Free note, attachable to anything | |
| **Table** | Rollable table | see [section 21](#21-generators-and-tables) |

Geometry and maps (Map, Region, Route, Front, Pin) are described in [section 8](#8-the-atlas-maps); calendars in [section 10](#10-time-calendars-and-history).

### Links (relations)

Entities connect through **typed links**:

| Field | Notes |
|---|---|
| `from`, `to` | entity ids |
| `type` | e.g. *member of*, *rules*, *located in*, *ally of*, *enemy of*, *parent of*, *worships*, *trades with*, *gave quest*, *knows about* |
| `strength` | optional number (influence %, loyalty, trade volume) |
| `valid_from`, `valid_to` | when the link holds |
| `visibility` | secret links (the duke is secretly a cult member) |
| `note` | short text |

- Link types are defined per pair of kinds and come with an inverse name (*member of* / *has member*), so both ends display correctly.
- GMs can add their own link types.
- Text mentions ([section 7](#7-text-links-and-secrets)) are also links, of type *mentions*, kept up to date as text changes.

### Custom kinds and fields

- Add fields to any built-in kind (text, number, choice, multi-choice, date, entity link, list of entity links, image, checkbox, rich text).
- Create new kinds (e.g. *Ship*, *Spell school*, *Noble title*) with their own fields, icon and colour.
- Templates: save a filled-in entity as a template ("Tavern", "Dwarven hold").
- Custom kinds and fields can be exported and shared as a **campaign template** file, which the GM makes; Mantel ships only generic examples.

---

## 7. Text, links and secrets

### The editor

- Rich text editor that stores Markdown with a few extensions. Feels like a word processor (toolbar, shortcuts), with Markdown shortcuts for those who like them.
- Headings, bold, italic, lists, checklists, quotes, tables, images, horizontal rules.
- **Callouts**: boxed text in styles such as *read-aloud*, *GM note*, *rumour*.
- **Read-aloud boxes** for boxed text to read at the table.
- **Embeds**: show another entity's card, a small map view centred on a place, a timeline slice, or a table inside the text.
- **Spell-check** from the operating system.
- **Focus mode**: a distraction-free full-window editor.

### Links in text

- Type `@` or `[[` to link to any entity, with search as you type. Links show the entity's current name even if it's renamed.
- **Create while linking**: link to a name that doesn't exist yet and Mantel creates a stub entity of the chosen kind.
- **Backlinks**: every entity lists what links to it and mentions it.
- **Unlinked mentions**: Mantel finds plain-text mentions of an entity's name or aliases and offers to link them.
- **Roll links**: `[[/r 2d6]]`-style buttons are kept as text and work when the text is shown in Hearthfire; Mantel itself only displays them. (Mantel has a generic dice roller for tables, [section 21](#21-generators-and-tables).)

### Visibility and secrets

Visibility applies at three levels: **entity**, **field**, and **block of text**.

| Level | Meaning |
|---|---|
| **GM only** | Never shown to players. The default for new entities. |
| **Known** | Shown to the whole party |
| **Known to** | Shown to specific player characters |
| **Name only** | Players know it exists (name and image), nothing more |

- In text, select a passage and mark it **secret** (GM only) or **known to…**. Secret passages are shaded in the editor.
- **Reveals**: marking something known records *when* (session and in-world date) and *to whom*. The inspector shows a reveal history, so you can always answer "do they know this yet?".
- **The player filter**: one function produces the player-safe version of any entity for a given audience. Player preview, Hearthfire journal pushes, and every export use it. Nothing for players is built any other way.
- **Visibility levels map onto Hearthfire's access levels**: *GM only* → `none`, *Name only* → `limited`, *Known* / *Known to* → `observer` for the party or the named players.

---

## 8. The Atlas (maps)

### Maps

A **map** is an image placed in the world, with data drawn on top.

- **Import**: PNG, JPEG, WebP, and very large images (tested up to 30,000 × 30,000 px). Mantel builds a tile pyramid in the background so large maps pan and zoom smoothly.
- **Scale**: set by drawing a line of known length (e.g. "this road is 40 miles"). Units per map (miles, kilometres, feet, leagues, or custom).
- **Map of a place**: every map belongs to a place (the world map to the world, a city map to the city).
- **Multiple maps per place**: e.g. a city by day and the same city in ruins after the war, each with a date range, or a "political" and a "terrain" version.
- **Non-image maps**: a map can also be a blank canvas (a colour or a simple grid) for places that only need pins and borders.

### Nested maps and deep zoom

- A child map is **anchored** inside its parent: its corners are pinned to points on the parent map (move, rotate, scale, and an optional four-corner warp to match a hand-drawn map).
- The Atlas shows the world as **one continuous canvas**. As you zoom past a child map's threshold, the child fades in over its footprint. Zooming out fades it back.
- Detail is optional everywhere: where no child map exists, zooming simply stops adding detail.
- Any depth: world → continent → country → city → district → building → floor.
- **Floors and levels** for buildings and dungeons: a stack of maps on the same footprint, with a level switcher.
- **Jump in / jump out**: double-click a place to zoom to its map; the breadcrumb jumps back out.
- Each map can also be opened **on its own** in a tab, without the parent around it.

### Things drawn on maps

| Item | What it is | Notes |
|---|---|---|
| **Pin** | A point linked to an entity (city, NPC, event, quest, encounter) | Icon, colour, label; minimum and maximum zoom; layer; optional date range |
| **Label** | Free text on the map (a sea, a mountain range) | Curved text along a path; zoom range |
| **Region** | A polygon linked to a place (country, province, forest, dungeon level) | Shared borders: neighbouring regions share edges, so moving a border moves both sides. Holes and multiple parts allowed |
| **Route** | A line: road, river, trade route, travel path, migration | Type, direction, linked entities, travel speed modifiers |
| **Front** | A line with a date: a battle line or the edge of a spreading threat | Keyframes over time ([section 14](#14-wars-and-conflict)) |
| **Area of effect** | A soft area: influence, danger, a plague, a curse | Centre and radius or a painted mask, strength, colour |
| **Note** | A sticky note visible only to the GM | |

- **Drawing tools**: polygon, freehand, snap to existing borders, split region, merge regions, trace along a route.
- **Layers**: user-defined layers (e.g. *Politics*, *Trade*, *GM notes*, *Ancient ruins*), each can be shown, hidden, locked or limited to GM.
- **Hit-testing**: clicking anywhere selects the smallest region, route or pin under the cursor; Alt-click cycles through what's underneath.

### Measuring and travel

- **Ruler**: distance along a path, in the map's units.
- **Travel planner**: pick a route and a travel mode (foot, horse, ship, custom) and get travel time; routes and terrain regions can modify speed. Speeds are GM-set numbers, not rules.
- **Overlay grid**: optional square or hex overlay at a set size, for hex-crawls.

### Player knowledge of maps

- **Known areas**: mark which parts of a map the party has explored or knows of (painted mask, per region, or per pin).
- **Player map export**: an image of the map showing only known places, pins and labels, in a clean style, to push to Hearthfire or share.

---

## 9. Map modes

A **map mode** colours regions and shows symbols based on data, as grand-strategy games do. The same borders give every view.

### Built-in modes

| Mode | Regions coloured by | Extras |
|---|---|---|
| **Terrain** | nothing (the map image as drawn) | |
| **Political** | the faction that rules the region (as of the timeline date) | Capitals, vassal relationships shown as striped borders |
| **Influence** | one chosen faction's influence strength | Heat map |
| **Religious** | dominant faith; mixed regions shown with blended or hatched fill | Holy sites |
| **Cultural** | dominant people | Languages spoken |
| **Economic** | wealth level | Export icons per region; trade routes drawn by volume |
| **Conflict** | wars and contested regions | Fronts, battles as markers, occupied areas hatched |
| **Danger** | danger level | Monster lairs and encounter pins |
| **Campaign** | where the party has been and is now | Travel path from session logs, quest locations, open threads |
| **Knowledge** | what the party knows | Unknown areas dimmed |

### Custom modes

- Build a mode from **any field** of regions or of entities linked to regions (e.g. *population*, a custom *corruption* field, *member of the Iron Pact*).
- Choose a colour scale (categories, a gradient, or thresholds), a legend, and which pins and routes to show.
- Save modes and switch with number keys.

### Combined with time

Every mode respects the timeline date: drag the slider and borders change hands, faiths spread, fronts move, cities appear after they're founded. A **play** button animates through a date range.

---

## 10. Time, calendars and history

### Calendars

- Fully custom calendars: months (any count and length), weekdays, leap rules, intercalary days, seasons, moons with phases, eras and year numbering, festivals and holidays.
- Several calendars in one campaign (different cultures count differently), with conversion between them.
- Mantel ships only a plain Gregorian-style calendar and a blank template. Setting calendars are made by the GM (or imported from a template file they have).
- Date display formats per calendar ("3rd of Rova, 4712 AR").

### The campaign date

- The campaign has a **current date**: today in the game world.
- Advancing it (by a day, a week, or to a date) is a deliberate action, logged in the session. On advance, Mantel shows what scheduled events and faction clocks fall within the jump.
- Characters' ages, how long ago events happened, and "time since last visited" are worked out from it.

### Everything has time

- Any entity, link, map item and field value can have a date range. A ruler's reign is a *rules* link with dates; a city's population can have values over time.
- **As-of view**: the timeline slider sets the date the whole application shows: inspector values, map modes, relationship graphs, lists.
- Changing a value **as of** a date (e.g. "from 4713 the Free Cities rule the Drowned Coast") adds a dated value instead of overwriting the old one.

### The Timeline view

- Horizontal timeline with zoom from millennia to hours.
- Swimlanes by any grouping: by faction, place, character, arc or war.
- Eras shown as bands; events as points or bars.
- Filter by tag, kind, visibility.
- Drag events to re-date them; drag the edges of a bar to change its range.
- **Future events**: plan what will happen if the players don't intervene ("the dam breaks on the 14th"); these appear on the session prep screen as dates approach.
- **Player timeline**: export only the history the party knows.

---

## 11. Factions and politics

- **Hierarchy**: factions inside factions (a kingdom → its noble houses → their households).
- **Relationships** between factions with type and strength over time: alliance, vassal, war, rivalry, trade partner, secret pact.
- **Diplomacy matrix**: a grid of every faction against every other, coloured by relationship, as of the timeline date.
- **Territory**: regions ruled, contested or claimed (claims shown as dashed borders in the political mode).
- **Influence**: percentage presence in regions and in other factions (a guild's hold on a city council).
- **Members**: characters with role and rank, over time.
- **Goals and plans**: what the faction wants, with steps.
- **Clocks**: progress trackers (segments filled over time, e.g. "Cult summons the beast: 3 of 8"). Advanced manually or when the campaign date advances. Clocks reaching full can trigger a reminder or create an event.
- **Faction turn**: an optional prompt when advancing the campaign date, listing each active faction's goals and clocks so the GM can decide what they did.
- **Organisation chart**: a generated diagram of a faction's members and sub-factions.

---

## 12. Economy and trade

Descriptive, not a simulation:

- **Commodities** with sources and rarity.
- Places and regions list **exports, imports and wealth level** (as of a date).
- **Trade routes** link places, carry commodities, have a volume and a danger level, and can be cut off (by a war, a blockade) over a date range.
- **Shortages**: when a route is cut, the economic mode marks places whose imports depended on it.
- **Price notes**: free-text or custom-field price lists per place (rules-agnostic; no currency is built in, the GM names their own).
- **Currencies**: defined by the GM, with exchange notes.

---

## 13. Faiths

- Faith entities with deities, tenets, symbols, clergy ranks, holy days (on the calendar).
- **Influence** per region as percentages, over time; the religious mode blends them.
- **Holy sites**: places linked with a *holy site of* link.
- **Heresies and schisms**: faiths as children of faiths, with the date they split.
- Characters' faiths and how devout they are.

---

## 14. Wars and conflict

- **War** entities with sides (factions), causes, aims, start and end dates, outcome.
- **Fronts**: lines on the map with keyframes at dates. The line between keyframes is interpolated, so dragging the timeline shows the front moving.
- **Occupation**: regions held by a side other than their ruler, over dates (hatched in the conflict mode).
- **Battles** as events at places, with sides, commanders, outcome and casualties (notes).
- **Armies** as an optional custom kind (Mantel ships an example template): position over time drawn as a path on the map.
- **Sieges** as events with a duration.

---

## 15. Characters

### NPCs

- Core: name, portrait, role, people, faith, factions, home.
- **Table notes**: voice, mannerisms, a catchphrase, what they want right now: a compact card for use mid-session.
- **Location over time**: where they are as of the timeline date; shown on the map as a pin that moves.
- **Relationships**: to other characters (family, friends, rivals, lovers, employers), with feelings and strength, over time, with visibility.
- **Attitude toward the party**: per player character, with history (changes logged by session).
- **Secrets**: GM-only fields and passages, with reveal tracking.
- **Status**: alive, dead, missing, unknown, with dates.
- **Stat block link**: linked Hearthfire actor (or a collection entry it was created from). The stat block shows read-only in the inspector when available.

### Player characters

- Linked to the player's Hearthfire actor; name, portrait and level come from there.
- **Backstory** with **hooks**: each hook is a short item (a lost sister, a debt, a rival) that can be linked to quests, NPCs, places and events.
- **Hook tracker**: lists every PC's hooks and whether each is unused, set up or resolved, so no player's backstory is forgotten.
- **Spotlight tracker**: which PCs' hooks and goals got attention in recent sessions.
- **Goals and bonds**, written with the player.
- **Character journal** visible to that player (pushed to Hearthfire with *known to* that player).

### Views

- **Relationship web**: a graph of characters and factions, filterable, as of a date, with secret links hidden in player view.
- **Family trees**: generated from parent/child/spouse links, with dates.
- **Cast list**: all NPCs met in the campaign, with when they were first met and last seen.

---

## 16. Story: arcs, quests, clues and choices

### Arcs

- The big strands of the story ("The cult's return", "The succession crisis").
- Contain quests, events, clues and decisions; have themes and a status.
- **Arc board**: arcs as columns, their quests as cards.

### Quests

| Field | Notes |
|---|---|
| Status | idea, available, active, on hold, completed, failed, abandoned |
| Giver | character or faction |
| Locations | places involved |
| Objectives | checklist; each objective can be hidden until discovered |
| Rewards | free text and links (an artifact, a favour, a title) |
| Prerequisites | other quests, decisions, dates |
| Deadline | in-world date; shown on the timeline |
| Linked | encounters, NPCs, clues, hooks |
| Visibility | the party sees the quest as it's known to them |

- **Quest board view**: cards in columns by status, drag to change status.
- **Quest log for players**: the player-filtered version, pushed to Hearthfire as a journal entry and kept up to date.
- **Map**: active quest locations shown in the campaign mode.

### Clues

For mysteries and investigations:

- A clue points to a **conclusion** (an entity or a free-text fact) and is found at a place, from a character, or in an encounter.
- **Coverage check**: for each conclusion, how many clues lead to it, and how many have been found. Warns when an important conclusion has fewer than three routes in (the "three clue rule").
- Found clues are logged with the session.

### Decisions and consequences

- A **decision** records a choice the party faced: the situation, the options (including ones the GM expected but nobody picked), what was chosen, by whom, in which session and on what date.
- **Consequences**: links from a decision to what it causes: new events (now or scheduled), quest changes, attitude changes, faction clock changes.
- **Consequence queue**: scheduled consequences waiting to happen, shown in session prep as their dates approach.
- **Story graph**: decisions, quests and events as a flowchart over time. Shows the path the story actually took, with roads not taken greyed out.
- **"What if" notes**: plans for options not yet faced, linked to future decisions.

### Threads and foreshadowing

- **Threads**: loose ends (a dropped hint, an unanswered question, an NPC who promised to return). Each has a status and the session it was opened in.
- **Foreshadowing**: mark a passage in a session log as foreshadowing something; when that something happens, it's linked back.
- The session prep screen lists open threads, oldest first.

---

## 17. Sessions

### Planning

- **Session plan** template: goals for the session, likely scenes (strong start, scenes, possible ending), NPCs likely to appear, encounters, secrets and clues that could come up, handouts to have ready.
- **Prep checklist** generated from the plan: encounters pushed to Hearthfire? Handouts ready? Maps uploaded?
- **Prep dashboard**: open quests, approaching deadlines, consequences due, open threads, unused hooks, faction clocks near full, NPCs not seen in a while.

### Session mode (at the table)

- A compact layout for play: the session plan on the left, the inspector on the right, a **quick-note box** at the bottom always focused with a shortcut.
- Quick notes are timestamped (real time and in-world time) and can mention entities with `@`.
- One-key actions: mark a clue found, reveal a secret, log a decision, change a quest status, advance in-world time.
- **Show to players**: push a handout, map, image or journal entry to Hearthfire's screens.
- **Name generator** and tables one shortcut away, for the NPC the players just invented.

### After the session

- **Session log**: the quick notes, tidied into a log. Every action taken in session mode (reveals, decisions, quest changes) is listed automatically.
- **Recap**: a player-facing summary, written by the GM, pushed to Hearthfire as a journal entry.
- **Attendance**: which players were there.
- **Rewards given**: free text and links (rules-agnostic).
- **Real date and in-world date range** of the session.

---

## 18. Encounters

An encounter is a plan for a scene: combat, social, exploration, trap, chase or anything else.

| Field | Notes |
|---|---|
| Type | combat, social, exploration, trap, puzzle, chase, custom |
| Place | where it happens (and so which maps are relevant) |
| Battle map | an image (uploaded or a map from the Atlas), or a Hearthfire scene to use |
| Creatures | entries from Hearthfire collections or existing actors, with counts and roles |
| Placement | creature positions on the battle map, hidden or visible at start |
| NPCs | characters involved, with their attitude |
| Setup and tactics | text; read-aloud box for the opening |
| Triggers | what starts it, what changes it partway |
| Treasure | free text and links |
| Difficulty | asked of the Hearthfire system, if it can say; otherwise a GM note |
| Outcome | after play: what happened, linked to the session |

### Planning with Hearthfire's catalogue

- Browse and search the Hearthfire world's collections (bestiaries) from inside Mantel: name, image, level or challenge rating and type, as the system declares them, plus a read-only preview of the stat block.
- Filter by the fields the system marks as filterable (level, type, environment, …).
- Drag creatures onto the encounter; place them on the battle map.
- See the party (from Hearthfire) next to the creature list.
- **Encounter tables**: random encounter tables per region or route ([section 21](#21-generators-and-tables)), whose results can be encounters or collection entries.

### Pushing an encounter to Hearthfire

1. Mantel uploads the battle map (if needed) and creates a scene.
2. It creates actors for the creatures from the collection entries (or uses existing ones), and places hidden tokens at the planned positions.
3. It links the scene and actors back to the encounter.
4. Pushing again updates the scene instead of making a new one; Mantel warns before changing a scene that's currently in play.

---

## 19. The Hearthfire bridge

### Connecting

- Add a connection: Hearthfire address (default `http://127.0.0.1:30080`) and the GM key, or let Mantel find a Hearthfire app hosting on the same machine.
- The GM key is stored in the operating system's credential store, never in the campaign folder.
- A campaign is linked to one Hearthfire world. Mantel records the world's id and warns if it connects to a different world.
- **Version check**: Mantel reads Hearthfire's `/api/info` and refuses to talk to a Hearthfire whose protocol version it doesn't support, saying which side needs updating.

### How it talks

- Mantel joins as the GM over Hearthfire's existing WebSocket protocol and sends ordinary operations (`actor_create`, `scene_create`, `token_create`, `journal_create`, `journal_update`, …). The server checks and applies them as it would from the GM's browser. No special back door.
- It reads collections over HTTP (`/api/collections/{pkg}/{pack}`) and uploads files with `/api/upload`.
- It never touches Hearthfire's `world.json` while the world is hosted.
- Hearthfire is the authority for its own data: Mantel's copies of Hearthfire records are read-only caches.

### Linked records

- Each Mantel entity can link to Hearthfire records: actor, scene, journal entry, item.
- **Push** sends Mantel-owned parts (name, image, player-safe text) and updates them on later pushes.
- **Pull** refreshes the cached Hearthfire-owned parts (stats, level, HP).
- Records are never merged field by field across owners, so there are no sync conflicts. If a Hearthfire journal entry that Mantel manages was edited in Hearthfire, Mantel shows the difference and asks before overwriting.
- **Unlink** keeps both sides and forgets the link.

### Offline

- The last-seen catalogue, party and linked records are cached in the campaign folder. Encounter planning works offline from the cache, marked as possibly stale.
- Pushes made while disconnected are queued and listed; the GM sends them when connected (never automatically after a long gap without asking).

### What Hearthfire needs (later, small additions)

These would make the bridge better but are not needed for a first version:

- **Map notes**: pins on Hearthfire scenes that link to journal entries.
- **Show request** that the bridge can send to pop a journal page or image onto players' screens (as the journal's own Show button does).
- **System display hints**: a system manifest section naming the fields that summarise an actor (level, type, challenge) and which are filterable.
- **Encounter difficulty hook**: a system script that rates a list of creatures against the party and returns a label and explanation.
- **Notify on change**: an event when a linked actor changes, so Mantel can refresh without polling.

### Beyond Hearthfire

The bridge sits behind a small **VTT adapter** interface (read catalogue, read party, push actor, push scene, push journal, show). Hearthfire is the first adapter. File-based exports (e.g. a scene package) could be adapters too, for groups that use other tools.

---

## 20. Search, navigation and views

- **Command palette** (Ctrl K): search everything by name and alias, and run commands.
- **Global search** (Ctrl Shift F): full text across names, text and fields, with filters (kind, tag, visibility, date, place).
- **Saved searches** that act as smart lists ("NPCs in Thornmarch who know about the cult").
- **Lists**: every kind has a sortable, filterable table view with chosen columns; edit cells in place.
- **Graph view**: any entity and its links, a chosen number of steps out, filterable by link type.
- **"What's here"**: for a place, everything inside it and linked to it, grouped by kind, as of a date.
- **Bookmarks** and **recent** lists.
- **Library**: images, handouts and audio files in the campaign, with where each is used.

---

## 21. Generators and tables

Mantel ships with generic tools and no game content:

- **Rollable tables**: weighted results; results can be text, an entity, a collection entry, or a roll on another table (nested tables). Paste a list to fill one.
- **Dice roller** for tables and quick rolls (standard notation). Not tied to any rules.
- **Name generator**: GM-supplied name lists per people, or Markov-style generation trained on names the GM provides. Mantel ships a few generic syllable sets.
- **Quick NPC**: rolls a name, a look, a mannerism and a want from tables, and creates a stub NPC in one step.
- **Random encounters** per region or route, using tables whose results can be encounters or Hearthfire collection entries.
- **Weather** by region and season, from GM tables.
- Tables can be shared as files between campaigns.

---

## 22. Import, export and sharing with players

### Export

- **Markdown folder**: every entity as a Markdown file with frontmatter, images alongside; links as `[[wiki links]]`. Readable by Obsidian and similar tools. A choice of everything or the player-safe version.
- **Campaign archive**: the whole campaign folder as one zip file, for backup or sharing with a co-GM.
- **Player gazetteer**: a static HTML site or PDF of everything the party knows, with maps, ready to share.
- **Map images**: a map (any zoom area) as an image, with a chosen mode and player filter.
- **Templates**: custom kinds, fields, link types, calendars and tables, without the world content, as a template file.

### Import

- Markdown folders (Obsidian vaults and similar), mapping folders and frontmatter to kinds and fields.
- Map images, including from other map-making tools' image exports.
- CSV for lists (NPCs, places, tables).
- Campaign archives and template files.
- Possible later: World Anvil and other services' export formats, if their formats allow it.

### Sharing with players

Players see Mantel's content through Hearthfire (journal entries, handouts, the quest log, recaps, player maps) or through exported gazetteers. Mantel has no player login of its own.

---

## 23. Customisation and extension

- Custom kinds, fields, link types, map modes, calendars, tables and templates ([section 6](#6-data-model) and onwards).
- Themes as CSS.
- Rebindable keyboard shortcuts.
- **Scripting (later)**: sandboxed Rhai scripts, as in Hearthfire, for custom generators, computed fields and bulk changes. Scripts can read and change the campaign through the same commands the interface uses, and can be undone.
- **Plugins (later)**: packages of scripts, templates, tables and themes, installed per campaign.

---

## 24. Architecture

### Stack

- **Rust** for the core: data model, storage, geometry, tiling, the bridge.
- **Tauri 2** for the desktop shell, as in Hearthfire, using the system web view.
- **Frontend**: TypeScript with a component framework (Svelte or SolidJS; see [open questions](#27-open-questions)), built with Vite. Unlike Hearthfire's client, Mantel has no third-party module ecosystem to keep simple, and it needs a large interactive UI.
- **Map rendering**: WebGL through PixiJS, with tiles from the Rust side.
- **Text editor**: ProseMirror-based (TipTap), storing Markdown with extensions.
- **Storage**: SQLite (through `rusqlite`), WAL mode, FTS5 for search.

### Repository layout

```
mantel/
  crates/
    mantel-core      data model, commands, undo, visibility filter, as-of queries
    mantel-store     SQLite schema, migrations, snapshots, history
    mantel-atlas     geometry (regions with shared borders, routes, fronts), tiling, hit-testing
    mantel-calendar  calendars and date arithmetic
    mantel-bridge    VTT adapter trait and the Hearthfire adapter
    mantel-io        Markdown, CSV and archive import/export; gazetteer export
    mantel-app       Tauri app: commands exposed to the frontend, windows, settings
  ui/                frontend (TypeScript)
  docs/
```

### Core design

- **Commands**: every change is a command (`CreateEntity`, `SetField`, `AddLink`, `MoveVertex`, …) applied by `mantel-core`. Commands are what undo/redo, change history, scripting and the bridge all use. The frontend never writes data directly. This mirrors Hearthfire's ops.
- **Events to the frontend**: after each command, the core emits what changed, and the UI updates its views.
- **As-of queries**: the store answers "value of X as of date D" for fields, links and geometry, with indexes on date ranges.
- **The visibility filter** lives in `mantel-core` and is the only way player-facing data is produced.
- **Tiling** runs on a background thread; the map shows a low-resolution version until tiles are ready.
- **Geometry** uses a shared-edge (topological) structure for regions, so borders stay consistent when edited.

### Sharing code with Hearthfire

- `mantel-bridge` depends on Hearthfire's protocol types. Options: depend on `hearth-core` by git tag, or split a small `hearth-protocol` crate out of `hearth-core` that both use. The second keeps Mantel from pulling in Hearthfire's rules engine. (See [open questions](#27-open-questions).)
- The bridge is versioned against Hearthfire's protocol and checks the version on connect.

### No system data, anywhere

- The repository and installers contain no game system content.
- Anything system-specific in a campaign came from the GM or from Hearthfire, and stays in that campaign's folder.
- Example templates shipped with Mantel are generic (a "Tavern" place template, an "Army" kind), written for Mantel.

---

## 25. Quality requirements

### Performance

| Target | Goal |
|---|---|
| Open a campaign of 10,000 entities | under 1 second |
| Command palette results | under 50 ms per keystroke |
| Map pan and zoom | 60 fps on a mid-range laptop, with 2,000 pins and 500 regions visible |
| Timeline slider drag | map mode updates at 30 fps or better |
| Import a 20,000 × 20,000 px map | usable at low resolution immediately; full tiles within 30 s |
| Full-text search over 10,000 entities | under 200 ms |

### Reliability

- No data loss on crash or power loss (transactions, WAL).
- Every change undoable; snapshots on open.
- Migrations always preceded by a backup.

### Privacy

- No telemetry. No network access except the Hearthfire connection the GM sets up and the update check (which can be turned off).

### Platforms

- Windows, macOS and Linux, from the same code, like Hearthfire.
- Installers and in-app updates built by CI, as in Hearthfire.

### Accessibility

- Full keyboard use; visible focus.
- Map modes offer patterns as well as colours, and colour-blind-safe palettes.
- Interface scaling; respects system font size and reduced motion.
- Screen-reader labels on controls (the map itself has a list view as an alternative).

### Localisation

- All interface text in translation files from the start, English first.

### License

- MIT, like Hearthfire.

---

## 26. Release outline

A rough order. Each step leaves something usable. The detailed development plan is in [plan.md](plan.md).

| Step | Contents |
|---|---|
| **0. Foundations** | Repo, Tauri shell, campaign folder, SQLite store, command system with undo, inspector shell, command palette |
| **1. World and Atlas** | Entity kinds with fields and text, links and backlinks, map import and tiling, nested maps with deep zoom, pins and labels, search |
| **2. Regions and map modes** | Region drawing with shared borders, routes, layers, political/religious/cultural/economic modes, custom modes |
| **3. Time** | Calendars, campaign date, date ranges everywhere, as-of view, timeline strip and Timeline view, fronts and wars |
| **4. Campaign** | Quests, arcs, clues, decisions and consequences, threads, sessions with session mode and prep dashboard, hook tracker |
| **5. Secrets and players** | Visibility levels and secret blocks, reveal tracking, player preview, player map, gazetteer and Markdown export |
| **6. Hearthfire bridge** | Connection, catalogue and party reading, encounters, pushing NPCs, monsters, scenes and journals, cache and offline queue |
| **7. Tools** | Tables, generators, quick NPC, travel planner, relationship web, family trees, faction clocks and faction turn |
| **8. Extensibility** | Custom kinds, templates, scripting, plugins |

The bridge comes after secrets on purpose: nothing should be pushed to players until the visibility filter exists. A thin early version of the bridge (read-only catalogue browsing) could come sooner if encounter planning is needed for the current campaign.

---

## 27. Open questions

1. **Frontend framework**: Svelte or SolidJS (both small and fast), or something else the developer prefers?
2. **Protocol sharing**: depend on `hearth-core` by git tag, or split out a `hearth-protocol` crate?
3. **Hearthfire's connection model**: should Mantel join as a regular GM connection (appears in the online list), or should Hearthfire offer a separate "tool" connection type with its own key?
4. **Deep zoom limits**: how many nesting levels should be tested for smooth fading (e.g. 8)?
5. **Undo across bridge pushes**: undoing a push can't always undo it in Hearthfire. Should undo of a push ask to delete or revert the Hearthfire record, or should pushes be outside undo?
6. **Co-GMs**: is sharing a campaign between two GMs (taking turns, through the archive or a synced folder) enough, or is real-time co-editing wanted later?
7. **Mobile or tablet viewer**: is a read-only companion for the table wanted later, or is a pop-out window on a second screen enough?
8. **Hearthfire additions** in [section 19](#19-the-hearthfire-bridge): which are worth doing before the bridge, and which after?

---

## 28. Glossary

| Term | Meaning |
|---|---|
| **Entity** | Any object the GM writes about: a place, character, faction, quest, … |
| **Kind** | The type of an entity (built-in or custom) |
| **Link** | A typed, optionally dated connection between two entities |
| **As-of date** | The in-world date the application is currently showing |
| **Campaign date** | The in-world "today" for the party |
| **Map mode** | A way of colouring regions and showing symbols, based on data |
| **Region** | A polygon on a map, linked to a place |
| **Front** | A line on a map that moves over time |
| **Visibility** | Who may see an entity, field or passage |
| **Reveal** | The recorded moment something became known to players |
| **Player filter** | The single function that produces the player-safe version of anything |
| **Bridge** | Mantel's connection to a VTT (Hearthfire first) |
| **Collection** | A Hearthfire content pack, such as a bestiary |
| **Clock** | A progress tracker with segments, for faction plans and looming threats |
| **Hook** | A backstory element that can be tied into the story |
