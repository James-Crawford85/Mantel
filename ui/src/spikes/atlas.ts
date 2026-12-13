// Spike S1 (plan §3): can PixiJS in the Tauri web view pan and zoom a tiled
// 20,000 px map with nested child maps fading in, plus 2,000 pins, at 60 fps?
//
// Throwaway code. Tiles are drawn on demand into canvases (standing in for
// decoded image tiles) so each tile is a unique texture upload, like real tiles.

import { Application, Container, Graphics, Sprite, Text, Texture } from "pixi.js";

const TILE = 256;

interface MapDef {
  name: string;
  /** Footprint in world units (the root map's pixels). */
  x: number;
  y: number;
  w: number;
  h: number;
  /** Source image size in pixels. */
  pxW: number;
  pxH: number;
  hue: number;
  layer: Container;
  bg: Graphics;
  tiles: Map<string, Sprite>;
  maxLevel: number;
}

const app = new Application();
await app.init({ resizeTo: window, background: "#111", antialias: false, preference: "webgl", autoDensity: true, resolution: window.devicePixelRatio });
document.body.appendChild(app.canvas);

const world = new Container();
app.stage.addChild(world);

function makeMap(name: string, x: number, y: number, w: number, h: number, pxW: number, pxH: number, hue: number): MapDef {
  const layer = new Container();
  const bg = new Graphics().rect(x, y, w, h).fill({ color: `hsl(${hue} 35% 30%)` });
  layer.addChild(bg);
  world.addChild(layer);
  const maxLevel = Math.ceil(Math.log2(Math.max(pxW, pxH) / TILE));
  return { name, x, y, w, h, pxW, pxH, hue, layer, bg, tiles: new Map(), maxLevel };
}

// World 20,480 px; a region 8× more detailed; a city 64× more detailed (8 nesting
// levels in the real thing; 3 here is enough to test fading and tile switching).
const maps: MapDef[] = [
  makeMap("World", 0, 0, 20480, 20480, 20480, 20480, 120),
  makeMap("Region", 8000, 6000, 2560, 1920, 20480, 15360, 40),
  makeMap("City", 8800, 6600, 320, 240, 20480, 15360, 200),
];

// ---- Tiles ------------------------------------------------------------------

const textureCache = new Map<string, Texture>();
const CACHE_MAX = 600;
let uploadsThisFrame = 0;
const UPLOADS_PER_FRAME = 12;

function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

function drawTile(m: MapDef, level: number, tx: number, ty: number): Texture {
  const c = document.createElement("canvas");
  c.width = c.height = TILE;
  const g = c.getContext("2d")!;
  const h = hash(`${m.name}/${level}/${tx}/${ty}`);
  g.fillStyle = `hsl(${m.hue + (h % 30) - 15} 40% ${28 + (h % 12)}%)`;
  g.fillRect(0, 0, TILE, TILE);
  for (let i = 0; i < 6; i++) {
    const r = hash(`${h}/${i}`);
    g.fillStyle = `hsl(${m.hue + (r % 60) - 30} 45% ${30 + (r % 25)}% / 0.6)`;
    g.beginPath();
    g.arc(r % TILE, (r >>> 8) % TILE, 10 + ((r >>> 16) % 50), 0, Math.PI * 2);
    g.fill();
  }
  g.strokeStyle = "rgb(0 0 0 / 0.25)";
  g.strokeRect(0.5, 0.5, TILE - 1, TILE - 1);
  g.fillStyle = "rgb(255 255 255 / 0.5)";
  g.font = "12px sans-serif";
  g.fillText(`${m.name} ${level}/${tx}/${ty}`, 6, 16);
  return Texture.from(c);
}

function texture(m: MapDef, level: number, tx: number, ty: number): Texture | null {
  const key = `${m.name}/${level}/${tx}/${ty}`;
  let t = textureCache.get(key);
  if (t) {
    // Move to the most-recently-used end (a Map keeps insertion order).
    textureCache.delete(key);
    textureCache.set(key, t);
    return t;
  }
  if (uploadsThisFrame >= UPLOADS_PER_FRAME) return null; // stands in for async loading
  uploadsThisFrame++;
  t = drawTile(m, level, tx, ty);
  textureCache.set(key, t);
  // Evict the least recently used textures that no visible tile still shows.
  if (textureCache.size > CACHE_MAX) {
    const inUse = new Set<string>();
    for (const map of maps) for (const k of map.tiles.keys()) inUse.add(`${map.name}/${k}`);
    for (const [old, tex] of textureCache) {
      if (textureCache.size <= CACHE_MAX) break;
      if (inUse.has(old) || old === key) continue;
      tex.destroy(true);
      textureCache.delete(old);
    }
  }
  return t;
}

function updateMap(m: MapDef, scale: number, view: { x0: number; y0: number; x1: number; y1: number }, alpha: number) {
  m.layer.alpha = alpha;
  m.layer.visible = alpha > 0.01;
  const keep = new Set<string>();
  if (m.layer.visible) {
    // Screen pixels per source pixel decides the pyramid level.
    const spp = (scale * m.w) / m.pxW;
    const level = Math.min(m.maxLevel, Math.max(0, m.maxLevel + Math.ceil(Math.log2(spp))));
    const tilePx = TILE * 2 ** (m.maxLevel - level); // source px per tile at this level
    const unitsPerPx = m.w / m.pxW;
    const tileW = tilePx * unitsPerPx;
    const nx = Math.ceil(m.pxW / tilePx);
    const ny = Math.ceil(m.pxH / tilePx);
    const tx0 = Math.max(0, Math.floor((view.x0 - m.x) / tileW));
    const ty0 = Math.max(0, Math.floor((view.y0 - m.y) / tileW));
    const tx1 = Math.min(nx - 1, Math.floor((view.x1 - m.x) / tileW));
    const ty1 = Math.min(ny - 1, Math.floor((view.y1 - m.y) / tileW));
    for (let ty = ty0; ty <= ty1; ty++) {
      for (let tx = tx0; tx <= tx1; tx++) {
        const key = `${level}/${tx}/${ty}`;
        let s = m.tiles.get(key);
        if (!s) {
          const t = texture(m, level, tx, ty);
          if (!t) continue;
          s = new Sprite(t);
          s.position.set(m.x + tx * tileW, m.y + ty * tileW);
          s.width = s.height = tileW;
          m.layer.addChild(s);
          m.tiles.set(key, s);
        }
        keep.add(key);
      }
    }
  }
  for (const [key, s] of m.tiles) {
    if (!keep.has(key)) {
      s.destroy();
      m.tiles.delete(key);
    }
  }
}

// ---- Pins and labels ----------------------------------------------------------

const pinLayer = new Container();
world.addChild(pinLayer);
const pinTex = (() => {
  const c = document.createElement("canvas");
  c.width = c.height = 16;
  const g = c.getContext("2d")!;
  g.fillStyle = "#e8743b";
  g.strokeStyle = "#fff";
  g.lineWidth = 2;
  g.beginPath();
  g.arc(8, 8, 6, 0, Math.PI * 2);
  g.fill();
  g.stroke();
  return Texture.from(c);
})();
const pins: Sprite[] = [];
for (let i = 0; i < 2000; i++) {
  const r = hash(`pin${i}`);
  // Half the pins cluster in the region so zooming in keeps many on screen.
  const inRegion = i % 2 === 0;
  const s = new Sprite(pinTex);
  s.anchor.set(0.5);
  s.position.set(
    inRegion ? 8000 + (r % 2560) : r % 20480,
    inRegion ? 6000 + ((r >>> 12) % 1920) : (r >>> 12) % 20480,
  );
  pinLayer.addChild(s);
  pins.push(s);
}
const labels: { t: Text; min: number }[] = [];
for (let i = 0; i < 150; i++) {
  const p = pins[i * 13]!;
  const t = new Text({ text: `Place ${i}`, style: { fontSize: 12, fill: "#fff", stroke: { color: "#000", width: 3 } } });
  t.position.copyFrom(p.position);
  t.anchor.set(-0.15, 0.5);
  pinLayer.addChild(t);
  labels.push({ t, min: i < 30 ? 0.03 : i < 90 ? 0.3 : 3 });
}

// ---- Camera -------------------------------------------------------------------

const cam = { x: 10240, y: 10240, scale: 0.04 };

function apply() {
  const W = app.screen.width;
  const H = app.screen.height;
  world.scale.set(cam.scale);
  world.position.set(W / 2 - cam.x * cam.scale, H / 2 - cam.y * cam.scale);
  const view = { x0: cam.x - W / 2 / cam.scale, y0: cam.y - H / 2 / cam.scale, x1: cam.x + W / 2 / cam.scale, y1: cam.y + H / 2 / cam.scale };
  uploadsThisFrame = 0;
  maps.forEach((m, i) => {
    // A child fades in as it grows from 300 to 800 screen pixels wide.
    const alpha = i === 0 ? 1 : Math.min(1, Math.max(0, (m.w * cam.scale - 300) / 500));
    const onScreen = m.x < view.x1 && m.x + m.w > view.x0 && m.y < view.y1 && m.y + m.h > view.y0;
    updateMap(m, cam.scale, view, onScreen ? alpha : 0);
  });
  const inv = 1 / cam.scale;
  for (const p of pins) p.scale.set(inv);
  for (const l of labels) {
    l.t.visible = cam.scale >= l.min;
    l.t.scale.set(inv);
  }
}

let dragging: { x: number; y: number } | null = null;
app.canvas.addEventListener("pointerdown", (e) => (dragging = { x: e.clientX, y: e.clientY }));
window.addEventListener("pointerup", () => (dragging = null));
window.addEventListener("pointermove", (e) => {
  if (!dragging) return;
  cam.x -= (e.clientX - dragging.x) / cam.scale;
  cam.y -= (e.clientY - dragging.y) / cam.scale;
  dragging = { x: e.clientX, y: e.clientY };
});
app.canvas.addEventListener(
  "wheel",
  (e) => {
    e.preventDefault();
    const W = app.screen.width;
    const H = app.screen.height;
    const wx = cam.x + (e.clientX - W / 2) / cam.scale;
    const wy = cam.y + (e.clientY - H / 2) / cam.scale;
    cam.scale = Math.min(200, Math.max(0.02, cam.scale * Math.pow(1.0015, -e.deltaY)));
    cam.x = wx - (e.clientX - W / 2) / cam.scale;
    cam.y = wy - (e.clientY - H / 2) / cam.scale;
  },
  { passive: false },
);

// ---- Benchmark ----------------------------------------------------------------

// Fly from the whole world into the city and back, panning on the way.
const path = [
  { t: 0, x: 10240, y: 10240, s: 0.04 },
  { t: 4, x: 9280, y: 6960, s: 0.4 },
  { t: 8, x: 8960, y: 6720, s: 4 },
  { t: 12, x: 8920, y: 6700, s: 40 },
  { t: 14, x: 9000, y: 6760, s: 40 },
  { t: 18, x: 9400, y: 7000, s: 0.5 },
  { t: 22, x: 10240, y: 10240, s: 0.04 },
];

let bench: { start: number; frames: number[] } | null = null;
const hud = document.getElementById("hud")!;
let last = "";

function step(now: number) {
  if (!bench) return;
  const t = (now - bench.start) / 1000;
  const end = path[path.length - 1]!.t;
  if (t >= end) {
    const f = bench.frames.slice(5).sort((a, b) => a - b);
    const mean = f.reduce((a, b) => a + b, 0) / f.length;
    const p99 = f[Math.floor(f.length * 0.99)]!;
    const worst = f[f.length - 1]!;
    last = `benchmark: ${f.length} frames, mean ${(1000 / mean).toFixed(1)} fps (${mean.toFixed(2)} ms), p99 ${p99.toFixed(1)} ms, worst ${worst.toFixed(1)} ms`;
    console.log(last);
    (window as unknown as { spikeResult: string }).spikeResult = last;
    bench = null;
    return;
  }
  let i = 0;
  while (path[i + 1]!.t < t) i++;
  const a = path[i]!;
  const b = path[i + 1]!;
  const k = (t - a.t) / (b.t - a.t);
  const e = k * k * (3 - 2 * k);
  cam.x = a.x + (b.x - a.x) * e;
  cam.y = a.y + (b.y - a.y) * e;
  cam.scale = Math.exp(Math.log(a.s) + (Math.log(b.s) - Math.log(a.s)) * e);
}

document.getElementById("run")!.addEventListener("click", () => {
  bench = { start: performance.now(), frames: [] };
});
if (location.hash === "#bench") setTimeout(() => (bench = { start: performance.now(), frames: [] }), 1000);

window.addEventListener("error", (e) => (hud.textContent = "ERROR " + e.message));
app.ticker.add((ticker) => {
  try {
    frame(ticker);
  } catch (e) {
    hud.textContent = "ERROR " + (e instanceof Error ? e.stack : String(e));
    app.ticker.stop();
  }
});

function frame(ticker: { deltaMS: number; FPS: number }) {
  step(performance.now());
  if (bench) bench.frames.push(ticker.deltaMS);
  apply();
  const tiles = maps.reduce((n, m) => n + m.tiles.size, 0);
  hud.textContent = `${app.renderer.name} · ${ticker.FPS.toFixed(0)} fps · zoom ${cam.scale.toFixed(3)} · tiles ${tiles} · textures ${textureCache.size}\n${maps
    .map((m) => `${m.name}: alpha ${m.layer.alpha.toFixed(2)}`)
    .join(" · ")}\n${last || "Drag to pan, wheel to zoom, or run the benchmark."}`;
}
