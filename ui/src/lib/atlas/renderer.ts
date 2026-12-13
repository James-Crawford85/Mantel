// The Atlas renderer (plan tasks 1.9–1.11, 1.16; design §8).
//
// The world is one canvas in the root map's pixel coordinates. Each map below
// the root is placed in its parent by a homography (its anchor), so a map's
// pixels reach the world through the chain of its ancestors. Everything is
// positioned in screen space each frame, computed in double precision, so
// deep zoom (a street inside a continent) stays exact.
//
// Lessons from spike S1 kept here: a texture is never destroyed while a
// visible tile draws it; tiles load asynchronously, a few at a time.

import { Application, Container, Graphics, PerspectiveMesh, Sprite, Text, Texture } from "pixi.js";
import { tileUrl, type Id, type MapDef, type MapItem, type Point, type TileInfo } from "../api";
import { apply, compose, fromQuads, IDENTITY, inQuad, invert, rectCorners, type H } from "../geometry";

const TILE = 256;
/** A child map fades in as it grows from FADE_FROM to FADE_TO screen pixels across. */
const FADE_FROM = 260;
const FADE_TO = 700;
const MAX_LOADS = 12;
const CACHE_MAX = 700;

export interface PinLook {
  label: string;
  color: string;
  icon: string;
}

export interface Camera {
  x: number;
  y: number;
  /** Screen pixels per world unit. */
  scale: number;
}

export type Hit = { type: "pin"; item: MapItem } | { type: "map"; map: MapDef } | null;

export interface AtlasEvents {
  click(hit: Hit, world: Point, e: PointerEvent): void;
  dblclick(hit: Hit, world: Point): void;
  hover(hit: Hit, screen: Point): void;
  camera(cam: Camera): void;
  pinMoved(item: MapItem, at: Point): void;
  anchorChanged(map: MapDef, anchor: [Point, Point, Point, Point]): void;
}

interface MapNode {
  def: MapDef;
  /** Map pixels → world. */
  h: H;
  inv: H;
  /** Corners in world units. */
  quad: Point[];
  depth: number;
  layer: Container;
  bg: Graphics;
  tiles: Map<string, PerspectiveMesh>;
  alpha: number;
  /** Screen pixels per map pixel, roughly. */
  zoom: number;
}

interface PinNode {
  item: MapItem;
  sprite: Sprite;
  label: Text;
  look: PinLook;
  screen: Point;
  visible: boolean;
}

/** A camera with a bad number in it would blank the map until it is refitted. */
function finiteCamera(c: Camera): boolean {
  return Number.isFinite(c.x) && Number.isFinite(c.y) && Number.isFinite(c.scale) && c.scale > 0;
}

export class AtlasRenderer {
  app = new Application();
  cam: Camera = { x: 0, y: 0, scale: 1 };
  private stage = new Container();
  private mapLayer = new Container();
  private pinLayer = new Container();
  private overlay = new Graphics();
  private maps = new Map<Id, MapNode>();
  private pins = new Map<Id, PinNode>();
  private root: Id | null = null;
  private tileInfo = new Map<string, TileInfo>();
  private textures = new Map<string, Texture>();
  private loading = new Set<string>();
  private failed = new Set<string>();
  private iconTextures = new Map<string, Texture>();
  /** Which floor of each stack is shown, by stack key. */
  floors = new Map<string, Id>();
  private dirty = true;
  /** Pixi only follows window resizes; panes change size on their own too. */
  private sizeWatch: ResizeObserver | null = null;
  private flight: { from: Camera; to: Camera; start: number; ms: number } | null = null;
  private drag: { x: number; y: number; moved: boolean; pin?: PinNode; handle?: number } | null = null;
  /** The map whose anchor is being edited, with its working anchor. */
  private editing: { id: Id; anchor: [Point, Point, Point, Point] } | null = null;
  /** Points of the ruler or of a scale line, in world units. */
  measure: Point[] = [];
  private measureHover: Point | null = null;
  selectedPin: Id | null = null;
  private destroyed = false;

  constructor(
    private host: HTMLElement,
    private events: AtlasEvents,
    private look: (item: MapItem) => PinLook,
    private iconSvg: (name: string) => string,
  ) {}

  async init() {
    await this.app.init({
      resizeTo: this.host,
      backgroundAlpha: 0,
      antialias: true,
      preference: "webgl",
      autoDensity: true,
      resolution: window.devicePixelRatio,
    });
    if (this.destroyed) {
      this.app.destroy(true);
      return;
    }
    this.host.appendChild(this.app.canvas);
    this.stage.addChild(this.mapLayer, this.pinLayer, this.overlay);
    this.app.stage.addChild(this.stage);
    this.app.ticker.add(() => this.frame());
    this.app.renderer.on("resize", () => (this.dirty = true));
    this.sizeWatch = new ResizeObserver(() => this.app.renderer && this.app.resize());
    this.sizeWatch.observe(this.host);
    this.bindInput();
  }

  destroy() {
    this.destroyed = true;
    this.sizeWatch?.disconnect();
    if (!this.app.renderer) return;
    for (const t of this.textures.values()) t.destroy(true);
    for (const t of this.iconTextures.values()) t.destroy(true);
    this.app.destroy(true, { children: true });
  }

  // ---- Data ------------------------------------------------------------------

  /** The map the world is drawn in; its pixels are world units. */
  get rootId() {
    return this.root;
  }

  setData(maps: MapDef[], items: MapItem[], rootId: Id | null) {
    const byId = new Map(maps.map((m) => [m.id, m]));
    this.root = rootId && byId.has(rootId) ? rootId : null;
    const keep = new Set<Id>();
    // Walk down from the root, placing each map through its parent.
    const place = (m: MapDef, h: H, depth: number) => {
      keep.add(m.id);
      const inv = invert(h) ?? IDENTITY;
      let n = this.maps.get(m.id);
      if (!n) {
        const layer = new Container();
        const bg = new Graphics();
        layer.addChild(bg);
        n = { def: m, h, inv, quad: [], depth, layer, bg, tiles: new Map(), alpha: 0, zoom: 0 };
        this.maps.set(m.id, n);
        this.mapLayer.addChild(layer);
      }
      if (n.def.image !== m.image) this.clearTiles(n);
      n.def = m;
      n.h = h;
      n.inv = inv;
      n.depth = depth;
      n.quad = rectCorners(m.width, m.height).map((c) => apply(h, c));
      for (const c of maps) {
        if (c.parent !== m.id || !c.anchor || keep.has(c.id)) continue;
        const ch = fromQuads(rectCorners(c.width, c.height), c.anchor);
        if (ch) place(c, compose(h, ch), depth + 1);
      }
    };
    const r = this.root ? byId.get(this.root) : undefined;
    if (r) place(r, IDENTITY, 0);
    for (const [id, n] of this.maps) {
      if (!keep.has(id)) {
        this.clearTiles(n);
        n.layer.destroy({ children: true });
        this.maps.delete(id);
      }
    }
    // Deeper maps draw above shallower ones.
    const order = [...this.maps.values()].sort((a, b) => a.depth - b.depth || a.def.floor_order - b.def.floor_order);
    order.forEach((n, i) => this.mapLayer.setChildIndex(n.layer, i));

    const keepPins = new Set<Id>();
    for (const it of items) {
      if (!this.maps.has(it.map)) continue;
      keepPins.add(it.id);
      const lk = this.look(it);
      let p = this.pins.get(it.id);
      if (!p) {
        const sprite = new Sprite(this.icon(lk));
        sprite.anchor.set(0.5, 1);
        const label = new Text({
          text: lk.label,
          style: { fontFamily: "system-ui, sans-serif", fontSize: 12, fill: "#fff", stroke: { color: "#000", width: 3, join: "round" } },
        });
        label.anchor.set(0.5, 0);
        this.pinLayer.addChild(sprite, label);
        p = { item: it, sprite, label, look: lk, screen: [0, 0], visible: false };
        this.pins.set(it.id, p);
      }
      p.item = it;
      if (p.look.icon !== lk.icon || p.look.color !== lk.color) p.sprite.texture = this.icon(lk);
      if (p.look.label !== lk.label) p.label.text = lk.label;
      p.look = lk;
    }
    for (const [id, p] of this.pins) {
      if (!keepPins.has(id)) {
        p.sprite.destroy();
        p.label.destroy();
        this.pins.delete(id);
      }
    }
    if (this.editing && !this.maps.has(this.editing.id)) this.editing = null;
    this.dirty = true;
  }

  setTileInfo(asset: string, info: TileInfo) {
    this.tileInfo.set(asset, info);
    this.dirty = true;
  }

  /** Refresh pin labels and colours (names changed). */
  refreshLooks() {
    for (const p of this.pins.values()) {
      const lk = this.look(p.item);
      if (p.look.icon !== lk.icon || p.look.color !== lk.color) p.sprite.texture = this.icon(lk);
      if (p.look.label !== lk.label) p.label.text = lk.label;
      p.look = lk;
    }
    this.dirty = true;
  }

  private clearTiles(n: MapNode) {
    for (const s of n.tiles.values()) s.destroy();
    n.tiles.clear();
  }

  map(id: Id): MapNode | undefined {
    return this.maps.get(id);
  }

  /** Maps drawn, deepest first, with how visible each is. */
  shown(): { def: MapDef; alpha: number; depth: number; zoom: number }[] {
    return [...this.maps.values()]
      .filter((n) => n.alpha > 0)
      .sort((a, b) => b.depth - a.depth)
      .map((n) => ({ def: n.def, alpha: n.alpha, depth: n.depth, zoom: n.zoom }));
  }

  /** The key of the floor stack a map belongs to, if any. */
  static stackKey(m: MapDef): string | null {
    return m.floor === null ? null : `${m.place}/${m.parent ?? ""}`;
  }

  private floorShown(m: MapDef): boolean {
    const key = AtlasRenderer.stackKey(m);
    if (!key) return true;
    const chosen = this.floors.get(key);
    if (chosen && this.maps.has(chosen)) return chosen === m.id;
    // Default: the lowest floor at or above 0 (the ground floor), else the highest.
    const stack = [...this.maps.values()].filter((n) => AtlasRenderer.stackKey(n.def) === key).map((n) => n.def);
    const ground = stack.filter((s) => s.floor_order >= 0).sort((a, b) => a.floor_order - b.floor_order)[0];
    return (ground ?? stack.sort((a, b) => b.floor_order - a.floor_order)[0])?.id === m.id;
  }

  setFloor(key: string, id: Id) {
    this.floors.set(key, id);
    this.dirty = true;
  }

  // ---- Camera ----------------------------------------------------------------

  get width() {
    return this.app.screen?.width ?? 0;
  }
  get height() {
    return this.app.screen?.height ?? 0;
  }

  toScreen([x, y]: Point): Point {
    return [(x - this.cam.x) * this.cam.scale + this.width / 2, (y - this.cam.y) * this.cam.scale + this.height / 2];
  }

  toWorld([sx, sy]: Point): Point {
    return [(sx - this.width / 2) / this.cam.scale + this.cam.x, (sy - this.height / 2) / this.cam.scale + this.cam.y];
  }

  /** A world point in a map's pixels. */
  worldToMap(id: Id, p: Point): Point | null {
    const n = this.maps.get(id);
    return n ? apply(n.inv, p) : null;
  }

  mapToWorld(id: Id, p: Point): Point | null {
    const n = this.maps.get(id);
    return n ? apply(n.h, p) : null;
  }

  /** The camera that fits a map on screen with a margin. */
  fitCamera(id: Id): Camera | null {
    const n = this.maps.get(id);
    if (!n) return null;
    const xs = n.quad.map((p) => p[0]);
    const ys = n.quad.map((p) => p[1]);
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const scale = Math.min((this.width * 0.9) / (x1 - x0 || 1), (this.height * 0.9) / (y1 - y0 || 1));
    return { x: (x0 + x1) / 2, y: (y0 + y1) / 2, scale };
  }

  setCamera(c: Camera) {
    if (!finiteCamera(c)) return;
    this.flight = null;
    this.cam = { ...c };
    this.dirty = true;
  }

  flyTo(to: Camera, ms = 450) {
    if (!finiteCamera(to)) return;
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) ms = 0;
    this.flight = { from: { ...this.cam }, to, start: performance.now(), ms };
    this.dirty = true;
  }

  private clampScale(s: number) {
    return Math.min(4096, Math.max(1e-4, s));
  }

  // ---- Hit testing -------------------------------------------------------------

  /** What's under a screen point: a pin, else the deepest visible map. */
  hitTest(s: Point): Hit {
    let best: PinNode | null = null;
    let bestD = 14;
    for (const p of this.pins.values()) {
      if (!p.visible) continue;
      // The pin's head sits above its point.
      const d = Math.hypot(p.screen[0] - s[0], p.screen[1] - 14 - s[1]);
      if (d < bestD) {
        bestD = d;
        best = p;
      }
    }
    if (best) return { type: "pin", item: best.item };
    const m = this.mapAt(this.toWorld(s));
    return m ? { type: "map", map: m } : null;
  }

  /** The deepest map at least half faded in under a world point. */
  mapAt(w: Point, minAlpha = 0.5): MapDef | null {
    let best: MapNode | null = null;
    for (const n of this.maps.values()) {
      if (n.alpha < minAlpha && n.depth > 0) continue;
      if (!this.floorShown(n.def)) continue;
      if (!inQuad(n.quad, w)) continue;
      if (!best || n.depth > best.depth) best = n;
    }
    return best?.def ?? null;
  }

  // ---- Editing a child map's placement ------------------------------------------

  editAnchor(id: Id | null) {
    const n = id ? this.maps.get(id) : undefined;
    this.editing = n && n.def.anchor && n.def.parent ? { id: n.def.id, anchor: n.def.anchor.map((p) => [...p]) as [Point, Point, Point, Point] } : null;
    this.dirty = true;
  }

  get editingId() {
    return this.editing?.id ?? null;
  }

  /** Screen positions of the editing handles: 4 corners, then the rotate handle. */
  private handles(): Point[] {
    const n = this.editing && this.maps.get(this.editing.id);
    if (!n) return [];
    const corners = n.quad.map((p) => this.toScreen(p));
    const top: Point = [(corners[0]![0] + corners[1]![0]) / 2, (corners[0]![1] + corners[1]![1]) / 2];
    const c = this.centre(corners);
    const len = Math.hypot(top[0] - c[0], top[1] - c[1]) || 1;
    const rot: Point = [top[0] + ((top[0] - c[0]) / len) * 28, top[1] + ((top[1] - c[1]) / len) * 28];
    return [...corners, rot];
  }

  private centre(q: Point[]): Point {
    return [q.reduce((s, p) => s + p[0], 0) / q.length, q.reduce((s, p) => s + p[1], 0) / q.length];
  }

  /** Move the edited map's anchor by a change applied in world units. */
  private reshape(f: (worldCorners: Point[]) => Point[]) {
    if (!this.editing) return;
    const n = this.maps.get(this.editing.id);
    const parent = n?.def.parent ? this.maps.get(n.def.parent) : undefined;
    if (!n || !parent) return;
    const world = f(n.quad);
    const anchor = world.map((p) => apply(parent.inv, p)) as [Point, Point, Point, Point];
    const h = fromQuads(rectCorners(n.def.width, n.def.height), anchor);
    if (!h) return;
    this.editing.anchor = anchor;
    // Preview: re-place this map and everything inside it.
    const local = compose(parent.h, h);
    const replace = (node: MapNode, hh: H) => {
      node.h = hh;
      node.inv = invert(hh) ?? IDENTITY;
      node.quad = rectCorners(node.def.width, node.def.height).map((c) => apply(hh, c));
      for (const c of this.maps.values()) {
        if (c.def.parent === node.def.id && c.def.anchor) {
          const ch = fromQuads(rectCorners(c.def.width, c.def.height), c.def.anchor);
          if (ch) replace(c, compose(hh, ch));
        }
      }
    };
    replace(n, local);
    this.dirty = true;
  }

  // ---- Input -------------------------------------------------------------------

  /** "pan" or a tool that takes clicks (pins, ruler, scale line). */
  tool: "pan" | "pin" | "ruler" | "scale" = "pan";

  private bindInput() {
    const el = this.app.canvas;
    const pos = (e: MouseEvent): Point => {
      const r = el.getBoundingClientRect();
      return [e.clientX - r.left, e.clientY - r.top];
    };
    el.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 && e.button !== 1) return;
      el.setPointerCapture(e.pointerId);
      const s = pos(e);
      this.drag = { x: s[0], y: s[1], moved: false };
      if (e.button === 0 && this.editing) {
        const hs = this.handles();
        const i = hs.findIndex((h) => Math.hypot(h[0] - s[0], h[1] - s[1]) < 10);
        const n = this.maps.get(this.editing.id);
        if (i >= 0) this.drag.handle = i;
        else if (n && inQuad(n.quad.map((p) => this.toScreen(p)), s)) this.drag.handle = 5; // move
      } else if (e.button === 0 && this.tool === "pan") {
        const hit = this.hitTest(s);
        if (hit?.type === "pin") this.drag.pin = this.pins.get(hit.item.id);
      }
    });
    el.addEventListener("pointermove", (e) => {
      const s = pos(e);
      if (!this.drag) {
        if (this.tool === "ruler" || this.tool === "scale") {
          this.measureHover = this.toWorld(s);
          this.dirty = true;
        }
        this.events.hover(this.hitTest(s), s);
        return;
      }
      const dx = s[0] - this.drag.x;
      const dy = s[1] - this.drag.y;
      if (!this.drag.moved && Math.hypot(dx, dy) < 4) return;
      this.drag.moved = true;
      this.drag.x = s[0];
      this.drag.y = s[1];
      if (this.drag.handle !== undefined) {
        const k = 1 / this.cam.scale;
        const h = this.drag.handle;
        this.reshape((q) => {
          if (h === 5) return q.map((p) => [p[0] + dx * k, p[1] + dy * k] as Point);
          const c = this.centre(q);
          if (h === 4) {
            // Rotate about the centre.
            const hs = this.handles()[4]!;
            const prev = this.toWorld([hs[0], hs[1]]);
            const next = this.toWorld([hs[0] + dx, hs[1] + dy]);
            const a = Math.atan2(next[1] - c[1], next[0] - c[0]) - Math.atan2(prev[1] - c[1], prev[0] - c[0]);
            const [cos, sin] = [Math.cos(a), Math.sin(a)];
            return q.map(([x, y]) => [c[0] + (x - c[0]) * cos - (y - c[1]) * sin, c[1] + (x - c[0]) * sin + (y - c[1]) * cos] as Point);
          }
          if (e.altKey) {
            // Free corner: warp.
            return q.map((p, i) => (i === h ? ([p[0] + dx * k, p[1] + dy * k] as Point) : p));
          }
          // Scale about the opposite corner, keeping the shape.
          const o = q[(h + 2) % 4]!;
          const cur = q[h]!;
          const target: Point = [cur[0] + dx * k, cur[1] + dy * k];
          const before = Math.hypot(cur[0] - o[0], cur[1] - o[1]);
          const after = ((target[0] - o[0]) * (cur[0] - o[0]) + (target[1] - o[1]) * (cur[1] - o[1])) / (before || 1);
          const f = Math.max(0.01, after / (before || 1));
          return q.map(([x, y]) => [o[0] + (x - o[0]) * f, o[1] + (y - o[1]) * f] as Point);
        });
      } else if (this.drag.pin) {
        const p = this.drag.pin;
        p.screen = [p.screen[0] + dx, p.screen[1] + dy];
        this.dirty = true;
      } else {
        this.flight = null;
        this.cam.x -= dx / this.cam.scale;
        this.cam.y -= dy / this.cam.scale;
        this.dirty = true;
      }
    });
    el.addEventListener("pointerup", (e) => {
      const d = this.drag;
      this.drag = null;
      if (!d) return;
      const s = pos(e);
      if (d.handle !== undefined && d.moved && this.editing) {
        const n = this.maps.get(this.editing.id);
        if (n) this.events.anchorChanged(n.def, this.editing.anchor);
        return;
      }
      if (d.pin && d.moved) {
        const n = this.maps.get(d.pin.item.map);
        if (n) this.events.pinMoved(d.pin.item, apply(n.inv, this.toWorld(d.pin.screen)));
        this.dirty = true;
        return;
      }
      if (!d.moved && e.button === 0) this.events.click(this.hitTest(s), this.toWorld(s), e);
    });
    el.addEventListener("dblclick", (e) => {
      const s = pos(e);
      this.events.dblclick(this.hitTest(s), this.toWorld(s));
    });
    el.addEventListener("pointerleave", () => this.events.hover(null, [0, 0]));
    el.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        this.flight = null;
        const s = pos(e);
        const w = this.toWorld(s);
        const delta = e.deltaMode === 1 ? e.deltaY * 33 : e.deltaY;
        this.cam.scale = this.clampScale(this.cam.scale * Math.pow(1.0018, -delta));
        this.cam.x = w[0] - (s[0] - this.width / 2) / this.cam.scale;
        this.cam.y = w[1] - (s[1] - this.height / 2) / this.cam.scale;
        this.dirty = true;
      },
      { passive: false },
    );
  }

  /** Zoom by a factor about the centre of the view (keyboard and buttons). */
  zoomBy(f: number) {
    this.flyTo({ ...this.cam, scale: this.clampScale(this.cam.scale * f) }, 180);
  }

  panBy(dx: number, dy: number) {
    this.flyTo({ ...this.cam, x: this.cam.x + dx / this.cam.scale, y: this.cam.y + dy / this.cam.scale }, 120);
  }

  // ---- Drawing -------------------------------------------------------------------

  private frame() {
    if (this.flight) {
      const f = this.flight;
      const k = f.ms <= 0 ? 1 : Math.min(1, (performance.now() - f.start) / f.ms);
      const e = k * k * (3 - 2 * k);
      this.cam.x = f.from.x + (f.to.x - f.from.x) * e;
      this.cam.y = f.from.y + (f.to.y - f.from.y) * e;
      this.cam.scale = Math.exp(Math.log(f.from.scale) + (Math.log(f.to.scale) - Math.log(f.from.scale)) * e);
      if (k >= 1) this.flight = null;
      this.dirty = true;
    }
    if (!this.dirty && this.loading.size === 0) return;
    this.dirty = false;
    let loadsLeft = MAX_LOADS - this.loading.size;
    const W = this.width;
    const H = this.height;
    const viewWorld = [this.toWorld([0, 0]), this.toWorld([W, 0]), this.toWorld([W, H]), this.toWorld([0, H])];
    const inUse = new Set<string>();

    for (const n of this.maps.values()) {
      const scr = n.quad.map((p) => this.toScreen(p));
      const across = Math.sqrt(Math.abs(area(scr)));
      n.zoom = across / Math.sqrt(n.def.width * n.def.height);
      const onScreen = overlaps(scr, W, H);
      // Thresholds shrink with a small view, so a map fitted on screen is always fully shown.
      const fadeTo = Math.min(FADE_TO, 0.75 * Math.min(W, H));
      const fadeFrom = Math.min(FADE_FROM, fadeTo * 0.4);
      const fade = n.depth === 0 ? 1 : Math.min(1, Math.max(0, (across - fadeFrom) / (fadeTo - fadeFrom)));
      // A map being placed stays visible so it can be lined up with its parent.
      const placing = this.editing?.id === n.def.id ? 0.7 : 0;
      n.alpha = onScreen && this.floorShown(n.def) ? Math.max(fade, placing) : 0;
      n.layer.visible = n.alpha > 0.003;
      n.layer.alpha = n.alpha;
      if (!n.layer.visible) {
        this.clearTiles(n);
        continue;
      }
      // Background: the map's colour, or a neutral tone while tiles load.
      n.bg.clear().poly(scr.flat()).fill({ color: n.def.background ?? (n.def.image ? "#2a2824" : "#d9cfb8") });
      if (!n.def.image) continue;
      const info = this.tileInfo.get(n.def.image);
      if (!info) continue;
      const keep = new Set<string>();
      // Screen pixels per image pixel picks the level; draw a coarse level under it.
      const level = Math.min(info.max_level, Math.max(0, info.max_level + Math.ceil(Math.log2(Math.max(n.zoom, 1e-9)))));
      const coarse = Math.max(0, level - 3);
      // The view in image pixels (bounding box of the inverse-mapped corners).
      const local = viewWorld.map((p) => apply(n.inv, p));
      const bx0 = Math.min(...local.map((p) => p[0])), bx1 = Math.max(...local.map((p) => p[0]));
      const by0 = Math.min(...local.map((p) => p[1])), by1 = Math.max(...local.map((p) => p[1]));
      for (const lv of coarse === level ? [level] : [coarse, level]) {
        const px = TILE * 2 ** (info.max_level - lv); // image pixels per tile at this level
        const nx = Math.ceil(info.width / px);
        const ny = Math.ceil(info.height / px);
        const tx0 = Math.max(0, Math.floor(bx0 / px)), tx1 = Math.min(nx - 1, Math.floor(bx1 / px));
        const ty0 = Math.max(0, Math.floor(by0 / px)), ty1 = Math.min(ny - 1, Math.floor(by1 / px));
        if ((tx1 - tx0 + 1) * (ty1 - ty0 + 1) > 400) continue; // a perspective view gone wrong
        for (let ty = ty0; ty <= ty1; ty++) {
          for (let tx = tx0; tx <= tx1; tx++) {
            const key = `${lv}/${tx}/${ty}`;
            const tkey = `${n.def.image}/${key}`;
            const tex = this.textures.get(tkey);
            if (!tex) {
              if (loadsLeft > 0 && !this.loading.has(tkey) && !this.failed.has(tkey)) {
                loadsLeft--;
                this.load(tkey, tileUrl(n.def.image, info, lv, tx, ty));
              }
              continue;
            }
            inUse.add(tkey);
            keep.add(key);
            let mesh = n.tiles.get(key);
            if (!mesh) {
              mesh = new PerspectiveMesh({ texture: tex, verticesX: 4, verticesY: 4 });
              n.layer.addChild(mesh);
              n.tiles.set(key, mesh);
            }
            // Coarse tiles sit under fine ones.
            mesh.zIndex = lv;
            const x0 = tx * px, y0 = ty * px;
            const x1 = Math.min(info.width, x0 + px), y1 = Math.min(info.height, y0 + px);
            const c = [apply(n.h, [x0, y0]), apply(n.h, [x1, y0]), apply(n.h, [x1, y1]), apply(n.h, [x0, y1])].map((p) => this.toScreen(p));
            mesh.setCorners(c[0]![0], c[0]![1], c[1]![0], c[1]![1], c[2]![0], c[2]![1], c[3]![0], c[3]![1]);
          }
        }
      }
      n.layer.sortableChildren = true;
      for (const [key, s] of n.tiles) {
        if (!keep.has(key)) {
          s.destroy();
          n.tiles.delete(key);
        }
      }
    }
    this.evict(inUse);
    this.drawPins();
    this.drawOverlay();
    this.events.camera(this.cam);
  }

  private load(key: string, url: string) {
    this.loading.add(key);
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.src = url;
    img
      .decode()
      .then(() => {
        if (this.destroyed) return;
        this.textures.set(key, Texture.from(img));
      })
      .catch(() => this.failed.add(key))
      .finally(() => {
        this.loading.delete(key);
        this.dirty = true;
      });
  }

  /** Forget the least recently made textures no drawn tile uses. */
  private evict(inUse: Set<string>) {
    if (this.textures.size <= CACHE_MAX) return;
    for (const [key, tex] of this.textures) {
      if (this.textures.size <= CACHE_MAX) break;
      if (inUse.has(key)) continue;
      tex.destroy(true);
      this.textures.delete(key);
    }
  }

  private drawPins() {
    // Maps fully shown cover the pins of the maps they sit in.
    const covers = [...this.maps.values()].filter((m) => m.depth > 0 && m.alpha >= 0.9);
    for (const p of this.pins.values()) {
      const n = this.maps.get(p.item.map);
      const it = p.item;
      let show = !!n && n.alpha > 0.05;
      if (show && n) {
        if (it.min_zoom !== null && n.zoom < it.min_zoom) show = false;
        if (it.max_zoom !== null && n.zoom > it.max_zoom) show = false;
      }
      const dragging = this.drag?.pin === p && this.drag.moved;
      if (show && n && !dragging) {
        const w = apply(n.h, it.shape.at);
        p.screen = this.toScreen(w);
        if (covers.some((c) => c.depth > n.depth && inQuad(c.quad, w))) show = false;
      }
      const [sx, sy] = p.screen;
      if (show && (sx < -40 || sy < -40 || sx > this.width + 40 || sy > this.height + 60)) show = false;
      p.visible = show;
      p.sprite.visible = show;
      p.label.visible = show && (n?.alpha ?? 0) > 0.5;
      if (!show || !n) continue;
      const a = Math.min(1, n.alpha * 1.5);
      p.sprite.position.set(sx, sy);
      p.sprite.alpha = a;
      p.sprite.scale.set(this.selectedPin === it.id ? 1.25 : 1);
      p.label.position.set(sx, sy + 2);
      p.label.alpha = a;
    }
  }

  private drawOverlay() {
    const g = this.overlay.clear();
    // The map being placed: its outline and handles.
    if (this.editing) {
      const hs = this.handles();
      if (hs.length) {
        const q = hs.slice(0, 4);
        g.poly(q.flat()).stroke({ color: "#f5b942", width: 2 });
        const topMid: Point = [(q[0]![0] + q[1]![0]) / 2, (q[0]![1] + q[1]![1]) / 2];
        g.moveTo(topMid[0], topMid[1]).lineTo(hs[4]![0], hs[4]![1]).stroke({ color: "#f5b942", width: 1.5 });
        for (const h of q) g.rect(h[0] - 5, h[1] - 5, 10, 10).fill("#f5b942").stroke({ color: "#000", width: 1 });
        g.circle(hs[4]![0], hs[4]![1], 6).fill("#f5b942").stroke({ color: "#000", width: 1 });
      }
    }
    // The ruler or scale line.
    const pts = [...this.measure];
    if (pts.length && this.measureHover && (this.tool === "ruler" || (this.tool === "scale" && pts.length < 2))) pts.push(this.measureHover);
    if (pts.length) {
      const s = pts.map((p) => this.toScreen(p));
      g.moveTo(s[0]![0], s[0]![1]);
      for (const p of s.slice(1)) g.lineTo(p[0], p[1]);
      g.stroke({ color: "#000", width: 4, alpha: 0.5 }).moveTo(s[0]![0], s[0]![1]);
      for (const p of s.slice(1)) g.lineTo(p[0], p[1]);
      g.stroke({ color: this.tool === "scale" ? "#4ade80" : "#f5b942", width: 2 });
      for (const p of s) g.circle(p[0], p[1], 3.5).fill("#fff").stroke({ color: "#000", width: 1 });
    }
  }

  /** Redraw after outside changes (tool, measure points). */
  touch() {
    this.dirty = true;
  }

  // ---- Pin icons -------------------------------------------------------------------

  private icon(lk: PinLook): Texture {
    const key = `${lk.icon}|${lk.color}`;
    let t = this.iconTextures.get(key);
    if (t) return t;
    const r = window.devicePixelRatio || 1;
    const c = document.createElement("canvas");
    c.width = Math.round(28 * r);
    c.height = Math.round(36 * r);
    const g = c.getContext("2d")!;
    g.scale(r, r);
    // A teardrop marker with the kind's colour.
    g.beginPath();
    g.moveTo(14, 35);
    g.bezierCurveTo(10, 28, 2, 22, 2, 14);
    g.arc(14, 14, 12, Math.PI, 0);
    g.bezierCurveTo(26, 22, 18, 28, 14, 35);
    g.closePath();
    g.fillStyle = lk.color || "#3b82c4";
    g.fill();
    g.lineWidth = 1.5;
    g.strokeStyle = "rgba(0,0,0,0.6)";
    g.stroke();
    t = Texture.from({ resource: c, resolution: r });
    this.iconTextures.set(key, t);
    // Draw the icon on top once its SVG has loaded.
    const svg = this.iconSvg(lk.icon)
      .replace(/stroke="currentColor"/g, 'stroke="#fff"')
      .replace(/width="\d+"/, 'width="16"')
      .replace(/height="\d+"/, 'height="16"');
    const img = new Image();
    img.onload = () => {
      g.drawImage(img, 6, 6, 16, 16);
      t!.source.update();
      this.dirty = true;
    };
    img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
    return t;
  }
}

function area(q: Point[]): number {
  let a = 0;
  for (let i = 0; i < q.length; i++) {
    const p = q[i]!, n = q[(i + 1) % q.length]!;
    a += p[0] * n[1] - n[0] * p[1];
  }
  return a / 2;
}

/** Does a screen quad touch the W×H screen (by bounding box)? */
function overlaps(q: Point[], W: number, H: number): boolean {
  const xs = q.map((p) => p[0]), ys = q.map((p) => p[1]);
  return Math.max(...xs) > 0 && Math.min(...xs) < W && Math.max(...ys) > 0 && Math.min(...ys) < H;
}
