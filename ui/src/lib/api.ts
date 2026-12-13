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

export type Command =
  | { cmd: "create_entity"; entity: Entity }
  | { cmd: "update_entity"; id: Id; patch: EntityPatch }
  | { cmd: "delete_entity"; id: Id }
  | { cmd: "put_field_value"; value: FieldValue }
  | { cmd: "delete_field_value"; id: Id }
  | { cmd: "put_link"; link: Link }
  | { cmd: "delete_link"; id: Id }
  | { cmd: "batch"; commands: Command[] };

export interface Changes {
  entities: Id[];
  deleted: Id[];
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
};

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
