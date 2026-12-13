# Mantel

**A local desktop tool for building a campaign world and running a campaign in it.**

Mantel is for the game master. It holds the world (places, peoples, factions, faiths, history), the maps that tie them together, and the campaign that plays out in it (quests, story, choices, sessions, encounters). Everything stays on your machine, in a campaign folder you own.

Mantel works on its own, and can also connect to [HearthfireVTT](https://github.com/James-Crawford85/hearthfire-vtt) to read monsters and player characters and to send NPCs, encounters and handouts to the table.

Mantel ships with no game system content. It's rules-agnostic.

> Status: Milestone 0 (foundations). Nothing usable yet.

- [Design](docs/design.md): what Mantel is and does
- [Development plan](docs/plan.md): milestones and tasks

## Development

Requires [Rust](https://rustup.rs) 1.89+, [Node.js](https://nodejs.org) 22+, and the Tauri CLI (`cargo install tauri-cli --version "^2"`). On Linux, first install the [Tauri system libraries](https://v2.tauri.app/start/prerequisites/).

```bash
cd ui && npm install && cd ..
cd crates/mantel-app && cargo tauri dev
```

`cargo tauri dev` starts the Vite dev server and the app, and reloads on changes.

Checks (as CI runs them):

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd ui && npm run check && npm run build
```

## Layout

```
crates/
  mantel-core      data model, commands, undo, player filter
  mantel-store     SQLite storage, migrations, snapshots, history
  mantel-atlas     map geometry, shared borders, tiling, hit-testing
  mantel-calendar  custom calendars and dates
  mantel-bridge    VTT adapters (HearthfireVTT first)
  mantel-io        import and export
  mantel-app       Tauri desktop app
ui/                frontend: Svelte 5 + TypeScript + Vite
docs/              design and plan
```

## License

MIT. See [LICENSE](LICENSE).
