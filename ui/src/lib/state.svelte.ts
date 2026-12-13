// The interface's state: the open campaign, its entities, the selection,
// open views, settings and messages. Svelte runes make it reactive.

import { SvelteMap } from "svelte/reactivity";
import {
  api,
  inTauri,
  newEntity,
  onChanged,
  onReloaded,
  type Applied,
  type CampaignState,
  type Command,
  type Entity,
  type Id,
  type KindDef,
  type LinkTypeDef,
  type Settings,
} from "./api";
import { t } from "./i18n";

/** A main view: a tool, or the list of one kind of entity (`kind:place`). */
export type ViewId = "atlas" | "history" | "codex" | `kind:${string}`;

/** Kinds with their own button in the activity bar (design §4); the rest are in the Codex. */
export const MAIN_KINDS = ["place", "character", "faction", "faith"];

export interface Toast {
  id: number;
  text: string;
  kind: "info" | "error";
  action?: { label: string; run: () => void };
}

class App {
  campaign = $state<CampaignState | null>(null);
  kinds = $state<KindDef[]>([]);
  linkTypes = $state<LinkTypeDef[]>([]);
  entities = new SvelteMap<Id, Entity>();
  selection = $state<Id | null>(null);
  /** Bumped on every change so open views can refetch what they show. */
  revision = $state(0);
  /** Changed entity ids of the latest change, for views that refetch selectively. */
  lastChanged = $state<Set<Id>>(new Set());

  views = $state<ViewId[]>(["atlas", "kind:place"]);
  activeView = $state<ViewId>("kind:place");
  /** The kind the Codex view shows. */
  codexKind = $state("people");
  inspectorOpen = $state(true);
  timelineOpen = $state(true);
  inspectorWidth = $state(Number(localStorage.getItem("mantel.inspectorWidth")) || 340);
  paletteOpen = $state(false);
  /** Ask the inspector to focus and select the name field (after "New place"). */
  focusName = $state(0);

  settings = $state<Settings>({ theme: "dark", ui_scale: 1, last_parent: null, recent: [] });
  toasts = $state<Toast[]>([]);
  private toastSeq = 0;

  kind(id: string): KindDef | undefined {
    return this.kinds.find((k) => k.id === id);
  }

  linkType(id: string): LinkTypeDef | undefined {
    return this.linkTypes.find((l) => l.id === id);
  }

  /** Icon and label for a view's tab and button. */
  viewInfo(v: ViewId): { icon: string; label: string } {
    if (v.startsWith("kind:")) {
      const k = this.kind(v.slice(5));
      return { icon: k?.icon ?? "note", label: k?.plural ?? v.slice(5) };
    }
    const icons = { atlas: "map", history: "history", codex: "book" } as const;
    return { icon: icons[v as keyof typeof icons], label: t(`view.${v as "atlas" | "history" | "codex"}`) };
  }

  /** The view that lists entities of `kind`. */
  viewFor(kind: string): ViewId {
    return MAIN_KINDS.includes(kind) ? `kind:${kind}` : "codex";
  }

  // ---- Messages --------------------------------------------------------------

  toast(text: string, kind: Toast["kind"] = "info", action?: Toast["action"]) {
    const id = ++this.toastSeq;
    this.toasts.push({ id, text, kind, action });
    setTimeout(() => this.dismiss(id), kind === "error" ? 8000 : 5000);
  }

  dismiss(id: number) {
    this.toasts = this.toasts.filter((x) => x.id !== id);
  }

  error(e: unknown) {
    this.toast(typeof e === "string" ? e : e instanceof Error ? e.message : String(e), "error");
  }

  // ---- Settings --------------------------------------------------------------

  async loadSettings() {
    if (!inTauri) return;
    this.settings = await api.settingsGet();
    this.applySettings();
  }

  applySettings() {
    document.documentElement.dataset.theme = this.settings.theme;
    document.documentElement.style.setProperty("--ui-scale", String(this.settings.ui_scale));
  }

  async updateSettings(patch: Partial<Settings>) {
    this.settings = { ...this.settings, ...patch };
    this.settings.ui_scale = Math.min(1.5, Math.max(0.8, Math.round(this.settings.ui_scale * 10) / 10));
    this.applySettings();
    try {
      await api.settingsSet(this.settings);
    } catch (e) {
      this.error(e);
    }
  }

  // ---- Opening ---------------------------------------------------------------

  async init() {
    await this.loadSettings();
    if (!inTauri) return;
    await onChanged((ev) => {
      if (this.campaign) {
        this.campaign.undo = ev.undo;
        this.campaign.redo = ev.redo;
      }
      void this.refresh(ev);
    });
    await onReloaded(() => void this.reload());
    const st = await api.campaignState();
    if (st) await this.opened(st);
  }

  async opened(st: CampaignState) {
    this.campaign = st;
    this.selection = null;
    await this.reload();
  }

  async reload() {
    const [st, kinds, linkTypes, all] = await Promise.all([
      api.campaignState(),
      api.kinds(),
      api.linkTypes(),
      api.listEntities(),
    ]);
    this.campaign = st;
    this.kinds = kinds;
    this.linkTypes = linkTypes;
    this.entities.clear();
    for (const e of all) this.entities.set(e.id, e);
    if (this.selection && !this.entities.has(this.selection)) this.selection = null;
    this.revision++;
  }

  async close() {
    await api.closeCampaign();
    this.campaign = null;
    this.entities.clear();
    this.selection = null;
  }

  // ---- Changing --------------------------------------------------------------

  private async refresh(a: Applied) {
    for (const id of a.changes.deleted) this.entities.delete(id);
    await Promise.all(
      a.changes.entities.map(async (id) => {
        const b = await api.getBundle(id);
        if (b) this.entities.set(id, b.entity);
        else this.entities.delete(id);
      }),
    );
    if (this.selection && !this.entities.has(this.selection)) this.selection = null;
    this.lastChanged = new Set([...a.changes.entities, ...a.changes.deleted]);
    this.revision++;
  }

  /** Run a command as one undoable step (or part of the previous one, with the same `merge` key). Returns false (and shows why) if refused. */
  async run(label: string, command: Command, merge?: string): Promise<boolean> {
    try {
      await api.execute(label, command, merge);
      return true;
    } catch (e) {
      this.error(e);
      return false;
    }
  }

  async undo() {
    try {
      const a = await api.undo();
      this.toast(a ? t("toast.undone", { label: a.label }) : t("cmd.nothingToUndo"));
    } catch (e) {
      this.error(e);
    }
  }

  async redo() {
    try {
      const a = await api.redo();
      this.toast(a ? t("toast.redone", { label: a.label }) : t("cmd.nothingToRedo"));
    } catch (e) {
      this.error(e);
    }
  }

  // ---- Common actions --------------------------------------------------------

  /**
   * A new entity of `kind`, selected and ready to name. It goes inside the
   * selection when it can (a place inside the selected place, a note on
   * anything), otherwise beside it or at the top.
   */
  async create(kind: string, parent?: Id | null) {
    const def = this.kind(kind);
    if (!def) return;
    if (parent === undefined) {
      const sel = this.selection ? this.entities.get(this.selection) : undefined;
      const fits = (e: Entity | undefined) => !!e && (def.parents.includes("*") || def.parents.includes(e.kind));
      const up = sel?.parent ? this.entities.get(sel.parent) : undefined;
      parent = fits(sel) ? sel!.id : fits(up) ? up!.id : null;
    }
    const e = newEntity(kind, t("entity.newName", { kind: def.name.toLowerCase() }), parent);
    if (await this.run(t("label.create", { name: e.name }), { cmd: "create_entity", entity: e })) {
      this.select(e.id);
      if (this.viewFor(kind) === "codex") this.codexKind = kind;
      if (this.activeView !== "atlas") this.showView(this.viewFor(kind));
      this.inspectorOpen = true;
      this.focusName++;
    }
  }

  /** Ask for a folder and export the campaign into it as Markdown files. */
  async exportMarkdown() {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const parent = await open({ directory: true, title: t("export.pick") });
    if (typeof parent !== "string") return;
    try {
      const r = await api.exportMarkdown(parent);
      this.toast(t("export.done", { count: r.files, dir: r.dir }));
    } catch (e) {
      this.error(e);
    }
  }

  async deleteEntity(id: Id) {
    const e = this.entities.get(id);
    if (!e) return;
    if (await this.run(t("label.delete", { name: e.name }), { cmd: "delete_entity", id })) {
      this.toast(t("toast.deleted", { name: e.name }), "info", { label: t("cmd.undo"), run: () => void this.undo() });
    }
  }

  select(id: Id | null) {
    this.selection = id;
  }

  showView(v: ViewId) {
    if (!this.views.includes(v)) this.views.push(v);
    this.activeView = v;
  }

  closeView(v: ViewId) {
    const i = this.views.indexOf(v);
    if (i < 0 || this.views.length === 1) return;
    this.views.splice(i, 1);
    if (this.activeView === v) this.activeView = this.views[Math.max(0, i - 1)] ?? "atlas";
  }

  setInspectorWidth(px: number) {
    this.inspectorWidth = Math.round(Math.min(640, Math.max(260, px)));
    localStorage.setItem("mantel.inspectorWidth", String(this.inspectorWidth));
  }

  /** Parents from the top down to `id` (inclusive), from the loaded entities. */
  ancestry(id: Id | null): Entity[] {
    const out: Entity[] = [];
    let cur = id ? this.entities.get(id) : undefined;
    while (cur && out.length < 64) {
      out.unshift(cur);
      cur = cur.parent ? this.entities.get(cur.parent) : undefined;
    }
    return out;
  }

  children(parent: Id | null, kind?: string): Entity[] {
    return [...this.entities.values()]
      .filter((e) => e.parent === parent && (!kind || e.kind === kind))
      .sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" }));
  }
}

export const app = new App();
