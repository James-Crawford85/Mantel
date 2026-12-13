// The interface's state: the open campaign, its entities, the selection,
// open views, settings and messages. Svelte runes make it reactive.

import { SvelteMap } from "svelte/reactivity";
import {
  api,
  inTauri,
  newEntity,
  onChanged,
  onTiles,
  type Asset,
  type MapDef,
  type MapItem,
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
export type ViewId = "atlas" | "history" | "codex" | "library" | `kind:${string}`;

/** Kinds with their own button in the activity bar (design §4); the rest are in the Codex. */
export const MAIN_KINDS = ["place", "character", "faction", "faith"];

export interface Toast {
  id: number;
  text: string;
  kind: "info" | "error";
  action?: { label: string; run: () => void };
}

export interface Pane {
  views: ViewId[];
  active: ViewId;
}

/** The view a pop-out window shows, from its address (`#popout=<view>`). */
function popoutView(): ViewId | null {
  const m = /#popout=([^&]+)/.exec(location.hash);
  return m ? (decodeURIComponent(m[1]!) as ViewId) : null;
}

class App {
  campaign = $state<CampaignState | null>(null);
  kinds = $state<KindDef[]>([]);
  linkTypes = $state<LinkTypeDef[]>([]);
  entities = new SvelteMap<Id, Entity>();
  /** Every map and every pin, kept whole in memory (design §8). */
  maps = new SvelteMap<Id, MapDef>();
  mapItems = new SvelteMap<Id, MapItem>();
  atlasRevision = $state(0);
  /** Tile pyramids being made, by asset name. */
  tileJobs = new SvelteMap<string, { done: number; total: number }>();
  /** The campaign's images, newest first (loaded when first needed). */
  assets = $state<Asset[] | null>(null);
  /** Finished tile pyramids learnt while the app runs (asset → bump). */
  tilesReady = $state(0);
  /** A request for the Atlas to show something: a map, or where an entity is pinned. */
  atlasFocus = $state<{ map?: Id; entity?: Id; placing?: boolean; seq: number } | null>(null);
  selection = $state<Id | null>(null);
  /** Bumped on every change so open views can refetch what they show. */
  revision = $state(0);
  /** Changed entity ids of the latest change, for views that refetch selectively. */
  lastChanged = $state<Set<Id>>(new Set());

  /**
   * The main area: one pane, or two side by side, each with its own tabs
   * (plan task 1.15). A pop-out window has one pane showing one view.
   */
  panes = $state<Pane[]>([{ views: ["atlas", "kind:place"], active: "kind:place" }]);
  /** The pane that keyboard commands and "show view" act on. */
  focusedPane = $state(0);
  /** Share of the width the first pane takes when split. */
  splitRatio = $state(0.5);
  /** In a pop-out window: the one view it shows. */
  popout: ViewId | null = popoutView();

  constructor() {
    if (this.popout) this.panes = [{ views: [this.popout], active: this.popout }];
  }

  get views(): ViewId[] {
    return this.panes[this.focusedPane]?.views ?? [];
  }
  get activeView(): ViewId {
    return this.panes[this.focusedPane]?.active ?? "atlas";
  }
  set activeView(v: ViewId) {
    const p = this.panes[this.focusedPane];
    if (p) p.active = v;
  }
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
    const icons = { atlas: "map", history: "history", codex: "book", library: "photo" } as const;
    return { icon: icons[v as keyof typeof icons], label: t(`view.${v as keyof typeof icons}`) };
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
    await this.listenForDrops();
    await onTiles(
      (p) => this.tileJobs.set(p.asset, { done: p.done, total: p.total }),
      (d) => {
        this.tileJobs.delete(d.asset);
        if (d.error) this.toast(t("atlas.tilesFailed", { error: d.error }), "error");
        this.tilesReady++;
      },
    );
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
    await this.loadAtlas();
    if (this.selection && !this.entities.has(this.selection)) this.selection = null;
    this.revision++;
  }

  /**
   * Image files dropped on the window go to whatever is under the pointer that
   * accepts them (marked `data-drop`, sent a `mantel-drop` event); else to
   * the Library.
   */
  private async listenForDrops() {
    const { getCurrentWebview } = await import("@tauri-apps/api/webview");
    await getCurrentWebview().onDragDropEvent((ev) => {
      const p = ev.payload;
      if (p.type !== "drop" || !this.campaign) return;
      const paths = p.paths.filter((x) => /\.(png|jpe?g|webp|gif|svg|avif)$/i.test(x));
      if (!paths.length) return;
      const x = p.position.x / devicePixelRatio;
      const y = p.position.y / devicePixelRatio;
      const target = document.elementFromPoint(x, y)?.closest("[data-drop]");
      const event = new CustomEvent("mantel-drop", { detail: { paths, x, y }, cancelable: true });
      if (target && !target.dispatchEvent(event)) return;
      void this.importImages(paths).then((a) => a.length && this.toast(t("library.imported", { count: a.length })));
    });
  }

  async loadAssets(): Promise<Asset[]> {
    this.assets = await api.assets();
    return this.assets;
  }

  /** Copy image files into the campaign; returns them, newest first. */
  async importImages(paths: string[]): Promise<Asset[]> {
    try {
      const added = await api.importAssets(paths);
      await this.loadAssets();
      return added;
    } catch (e) {
      this.error(e);
      return [];
    }
  }

  /** Ask for image files and import them. */
  async chooseImages(multiple = false): Promise<Asset[]> {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ multiple, title: t("library.choose"), filters: [{ name: t("atlas.images"), extensions: ["png", "jpg", "jpeg", "webp", "gif", "svg", "avif"] }] });
    const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
    return paths.length ? this.importImages(paths) : [];
  }

  async loadAtlas() {
    const { maps, items } = await api.atlas();
    this.maps.clear();
    for (const m of maps) this.maps.set(m.id, m);
    this.mapItems.clear();
    for (const i of items) this.mapItems.set(i.id, i);
    this.atlasRevision++;
  }

  /** Open the Atlas on a map, or on where an entity is pinned (or its place’s map). */
  showOnMap(target: { map?: Id; entity?: Id; placing?: boolean }) {
    this.showView("atlas");
    this.atlasFocus = { ...target, seq: (this.atlasFocus?.seq ?? 0) + 1 };
  }

  /**
   * Ask for an image and import it as a map of a place. It goes inside the map
   * of the nearest place around it that has one, and opens for placing.
   */
  async importMapFor(place: Id) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({ title: t("atlas.chooseImage"), filters: [{ name: t("atlas.images"), extensions: ["png", "jpg", "jpeg", "webp"] }] });
    if (typeof path !== "string") return;
    let parent: Id | null = null;
    for (const a of this.ancestry(place).slice(0, -1).reverse()) {
      const m = this.mapsOf(a.id)[0];
      if (m) {
        parent = m.id;
        break;
      }
    }
    try {
      const map = await api.importMap(place, path, this.entities.get(place)?.name ?? "Map", parent);
      await this.loadAtlas();
      this.showOnMap({ map: map.id, placing: !!parent });
    } catch (e) {
      this.error(e);
    }
  }

  /** Maps of a place, oldest first. */
  mapsOf(place: Id): MapDef[] {
    return [...this.maps.values()].filter((m) => m.place === place).sort((a, b) => a.created - b.created);
  }

  pinsOf(entity: Id): MapItem[] {
    return [...this.mapItems.values()].filter((i) => i.entity === entity);
  }

  async close() {
    await api.closeCampaign();
    this.campaign = null;
    this.entities.clear();
    this.maps.clear();
    this.mapItems.clear();
    this.assets = null;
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
    if (a.changes.maps.length || a.changes.maps_deleted.length) await this.loadAtlas();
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

  /** Show a view: where it's already open, else in the focused pane. */
  showView(v: ViewId) {
    const there = this.panes.findIndex((p) => p.active === v);
    const open = there >= 0 ? there : this.panes.findIndex((p) => p.views.includes(v));
    if (open >= 0 && (this.panes.length === 1 || open !== this.focusedPane)) this.focusedPane = open;
    const p = this.panes[this.focusedPane]!;
    if (!p.views.includes(v)) p.views.push(v);
    p.active = v;
  }

  closeView(v: ViewId, pane = this.focusedPane) {
    const p = this.panes[pane];
    if (!p) return;
    const i = p.views.indexOf(v);
    if (i < 0) return;
    if (p.views.length === 1) {
      // The last tab of the second pane closes the split; the main pane keeps one.
      if (this.panes.length > 1) this.closeSplit(pane);
      return;
    }
    p.views.splice(i, 1);
    if (p.active === v) p.active = p.views[Math.max(0, i - 1)] ?? "atlas";
  }

  /** Open a view in the other pane (making the split if there is none). */
  splitView(v: ViewId, from = this.focusedPane) {
    if (this.panes.length === 1) this.panes.push({ views: [], active: v });
    const to = from === 0 ? 1 : 0;
    const target = this.panes[to]!;
    if (!target.views.includes(v)) target.views.push(v);
    target.active = v;
    // Move it rather than copy it, unless it's the only tab where it was.
    const source = this.panes[from]!;
    if (source.views.length > 1) this.closeView(v, from);
    this.focusedPane = to;
  }

  closeSplit(pane = 1) {
    if (this.panes.length < 2) return;
    const [gone] = this.panes.splice(pane, 1);
    const left = this.panes[0]!;
    for (const v of gone!.views) if (!left.views.includes(v)) left.views.push(v);
    this.focusedPane = 0;
  }

  /** Open a view in a window of its own (closing its tab here). */
  async popOut(v: ViewId) {
    const { WebviewWindow } = await import("@tauri-apps/api/webviewWindow");
    const info = this.viewInfo(v);
    const w = new WebviewWindow(`popout-${Date.now()}`, {
      url: `index.html#popout=${encodeURIComponent(v)}`,
      title: `${info.label} · ${this.campaign?.info.name ?? "Mantel"}`,
      width: 1000,
      height: 720,
    });
    w.once("tauri://error", (e) => this.error(String(e.payload)));
    const pane = this.panes.findIndex((p) => p.views.includes(v));
    if (pane >= 0 && this.panes[pane]!.views.length > 1) this.closeView(v, pane);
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
