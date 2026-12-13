// Typed wrappers around the desktop app's commands (crates/mantel-app/src/main.rs).
// The types mirror the Rust ones in mantel-core and mantel-store.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Id = string;
export type Day = number;

export interface DateRange {
  from?: Day;
  to?: Day;
}

export type Visibility =
  | { level: "gm_only" }
  | { level: "name_only" }
  | { level: "known_to"; characters: Id[] }
  | { level: "known" };

export interface Entity {
  id: Id;
  kind: string;
  name: string;
  aliases: string[];
  summary: string;
  body: string;
  image: string | null;
  tags: string[];
  status: string | null;
  visibility: Visibility;
  valid: DateRange;
  parent: Id | null;
  hearthfire: unknown;
  created: number;
  updated: number;
}

export interface FieldValue {
  id: Id;
  entity: Id;
  field: string;
  value: unknown;
  valid: DateRange;
  visibility: Visibility;
}

export interface Link {
  id: Id;
  from: Id;
  to: Id;
  type: string;
  strength: number | null;
  valid: DateRange;
  visibility: Visibility;
  note: string;
}

export interface EntityBundle {
  entity: Entity;
  values: FieldValue[];
  links: Link[];
}

export type FieldType =
  | "text"
  | "long_text"
  | "number"
  | "checkbox"
  | "date"
  | "image"
  | { choice: { options: string[] } }
  | { multi_choice: { options: string[] } }
  | { entity_link: { kinds: string[] } }
  | { entity_links: { kinds: string[] } };

export interface FieldDef {
  id: string;
  name: string;
  type: FieldType;
  dated: boolean;
  help: string;
}

export interface KindDef {
  id: string;
  name: string;
  plural: string;
  icon: string;
  color: string;
  parents: string[];
  statuses: string[];
  fields: FieldDef[];
}

export interface LinkTypeDef {
  id: string;
  /** Read from the `from` end. */
  name: string;
  /** Read from the `to` end. */
  inverse: string;
  from: string[];
  to: string[];
  symmetric: boolean;
  strength: string | null;
  system: boolean;
}

/** Another entity's field that points at this one. */
export interface Reference {
  entity: Id;
  field: string;
  valid: DateRange;
}

export interface SearchHit {
  id: Id;
  kind: string;
  name: string;
  summary: string;
  /** Text around the match; matches are wrapped in \u0002 … \u0003. */
  snippet: string;
}

export interface EntityPatch {
  name?: string;
  aliases?: string[];
  summary?: string;
  body?: string;
  image?: string | null;
  tags?: string[];
  status?: string | null;
  visibility?: Visibility;
  valid?: DateRange;
  parent?: Id | null;
}

/** A point in a map’s pixel coordinates. */
export type Point = [number, number];

/** A map of a place (mantel-core map.rs). */
export interface MapDef {
  id: Id;
  place: Id;
  name: string;
  image: string | null;
  width: number;
  height: number;
  background: string | null;
  parent: Id | null;
  /** Where this map’s top-left, top-right, bottom-right and bottom-left corners sit on its parent. */
  anchor: [Point, Point, Point, Point] | null;
  floor: string | null;
  floor_order: number;
  /** Distance units per pixel. */
  scale: number | null;
  unit: string;
  valid: DateRange;
  visibility: Visibility;
  created: number;
}

export type Shape = { type: "pin"; at: Point };

export interface MapItem {
  id: Id;
  map: Id;
  shape: Shape;
  entity: Id | null;
  label: string;
  icon: string;
  color: string;
  min_zoom: number | null;
  max_zoom: number | null;
  layer: string;
  valid: DateRange;
  visibility: Visibility;
}

export interface Asset {
  name: string;
  original: string;
  mime: string;
  size: number;
  created: number;
}

export interface TileInfo {
  width: number;
  height: number;
  tile: number;
  max_level: number;
  format: "png" | "jpg";
}

export type Command =
  | { cmd: "create_entity"; entity: Entity }
  | { cmd: "update_entity"; id: Id; patch: EntityPatch }
  | { cmd: "delete_entity"; id: Id }
  | { cmd: "put_field_value"; value: FieldValue }
  | { cmd: "delete_field_value"; id: Id }
  | { cmd: "put_link"; link: Link }
  | { cmd: "delete_link"; id: Id }
  | { cmd: "put_map"; map: MapDef }
  | { cmd: "delete_map"; id: Id }
  | { cmd: "put_map_item"; item: MapItem }
  | { cmd: "delete_map_item"; id: Id }
  | { cmd: "batch"; commands: Command[] };

export interface Changes {
  entities: Id[];
  deleted: Id[];
  maps: Id[];
  maps_deleted: Id[];
}

export interface Applied {
  label: string;
  changes: Changes;
}

export interface CampaignInfo {
  id: string;
  name: string;
  dir: string;
  schema_version: number;
  created: number;
}

export interface CampaignState {
  info: CampaignInfo;
  undo: string | null;
  redo: string | null;
}

export interface ChangedEvent extends Applied {
  undo: string | null;
  redo: string | null;
}

export interface HistoryEntry {
  seq: number;
  at: number;
  label: string;
  source: string;
  undone: boolean;
}

export interface SnapshotInfo {
  name: string;
  label: string;
  auto: boolean;
  created: number;
  schema_version: number;
  history_seq: number;
}

export interface Settings {
  theme: "dark" | "light" | "parchment";
  ui_scale: number;
  last_parent: string | null;
  recent: unknown[];
}

export interface RecentCampaign {
  dir: string;
  name: string;
  opened: number;
  exists: boolean;
}

/** True inside the desktop app, false in a plain browser (Vite dev without Tauri). */
export const inTauri = "__TAURI_INTERNALS__" in window;

export const api = {
  appInfo: () => invoke<{ version: string }>("app_info"),
  settingsGet: () => invoke<Settings>("settings_get"),
  settingsSet: (settings: Settings) => invoke<void>("settings_set", { settings }),
  recentCampaigns: () => invoke<RecentCampaign[]>("recent_campaigns"),
  forgetRecent: (dir: string) => invoke<void>("forget_recent", { dir }),
  createCampaign: (parent: string, name: string) => invoke<CampaignState>("create_campaign", { parent, name }),
  openCampaign: (dir: string) => invoke<CampaignState>("open_campaign", { dir }),
  closeCampaign: () => invoke<void>("close_campaign"),
  campaignState: () => invoke<CampaignState | null>("campaign_state"),
  kinds: () => invoke<KindDef[]>("kinds"),
  linkTypes: () => invoke<LinkTypeDef[]>("link_types"),
  references: (id: Id) => invoke<Reference[]>("references", { id }),
  exportMarkdown: (parent: string) => invoke<{ dir: string; files: number }>("export_markdown", { parent }),
  valuesOfKind: (kind: string) => invoke<FieldValue[]>("values_of_kind", { kind }),
  search: (text: string, kind?: string, limit?: number) =>
    invoke<SearchHit[]>("search", { text, kind: kind ?? null, limit: limit ?? null }),
  listEntities: (kind?: string) => invoke<Entity[]>("list_entities", { kind: kind ?? null }),
  getBundle: (id: Id) => invoke<EntityBundle | null>("get_bundle", { id }),
  history: (limit: number) => invoke<HistoryEntry[]>("history", { limit }),
  /** Run a command as one undo step; with `merge`, it joins the previous step if that had the same key (text typed in bursts). */
  execute: (label: string, command: Command, merge?: string) => invoke<Applied>("execute", { label, command, merge: merge ?? null }),
  undo: () => invoke<Applied | null>("undo"),
  redo: () => invoke<Applied | null>("redo"),
  snapshot: (label?: string) => invoke<SnapshotInfo>("snapshot", { label: label ?? null }),
  snapshots: () => invoke<SnapshotInfo[]>("snapshots"),
  restoreSnapshot: (name: string) => invoke<CampaignState>("restore_snapshot", { name }),
  atlas: () => invoke<{ maps: MapDef[]; items: MapItem[] }>("atlas"),
  assets: () => invoke<Asset[]>("assets"),
  importAssets: (paths: string[]) => invoke<Asset[]>("import_assets", { paths }),
  tileInfo: (asset: string) => invoke<TileInfo | null>("tile_info", { asset }),
  /** Start cutting an image’s tiles; null while they’re being made (watch onTiles). */
  ensureTiles: (asset: string) => invoke<TileInfo | null>("ensure_tiles", { asset }),
  importMap: (place: Id, path: string, name: string, parent?: Id | null, anchor?: MapDef["anchor"]) =>
    invoke<MapDef>("import_map", { place, path, name, parent: parent ?? null, anchor: anchor ?? null }),
};

/** Where the window loads campaign files from (the app’s mtl:// protocol). */
const MTL = navigator.userAgent.includes("Windows") ? "http://mtl.localhost" : "mtl://localhost";
export const assetUrl = (name: string) => `${MTL}/asset/${name}`;
/** A small version of an image (made by the app on first use). */
export const thumbUrl = (name: string) => `${MTL}/thumb/${name}`;
export const tileUrl = (asset: string, info: TileInfo, level: number, x: number, y: number) =>
  `${MTL}/tile/${asset.split(".")[0]}/${level}/${x}_${y}.${info.format}`;

export function onTiles(
  progress: (p: { asset: string; done: number; total: number }) => void,
  done: (d: { asset: string; info: TileInfo | null; error: string | null }) => void,
): Promise<UnlistenFn[]> {
  return Promise.all([
    listen<{ asset: string; done: number; total: number }>("tiles-progress", (e) => progress(e.payload)),
    listen<{ asset: string; info: TileInfo | null; error: string | null }>("tiles-done", (e) => done(e.payload)),
  ]);
}

/** A new map, as the Rust `Map::new` makes it. */
export function newMap(place: Id, name: string, width: number, height: number): MapDef {
  return {
    id: crypto.randomUUID(),
    place,
    name,
    image: null,
    width,
    height,
    background: null,
    parent: null,
    anchor: null,
    floor: null,
    floor_order: 0,
    scale: null,
    unit: "miles",
    valid: {},
    visibility: { level: "gm_only" },
    created: 0,
  };
}

export function newPin(map: Id, at: Point, entity: Id | null): MapItem {
  return {
    id: crypto.randomUUID(),
    map,
    shape: { type: "pin", at },
    entity,
    label: "",
    icon: "",
    color: "",
    min_zoom: null,
    max_zoom: null,
    layer: "",
    valid: {},
    visibility: { level: "gm_only" },
  };
}

export function onChanged(f: (e: ChangedEvent) => void): Promise<UnlistenFn> {
  return listen<ChangedEvent>("campaign-changed", (ev) => f(ev.payload));
}

export function onReloaded(f: () => void): Promise<UnlistenFn> {
  return listen("campaign-reloaded", () => f());
}

/** A new entity, as the Rust `Entity::new` makes it. */
export function newEntity(kind: string, name: string, parent: Id | null = null): Entity {
  return {
    id: crypto.randomUUID(),
    kind,
    name,
    aliases: [],
    summary: "",
    body: "",
    image: null,
    tags: [],
    status: null,
    visibility: { level: "gm_only" },
    valid: {},
    parent,
    hearthfire: null,
    created: 0,
    updated: 0,
  };
}
