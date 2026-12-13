<script lang="ts">
  import { onDestroy, onMount, untrack } from "svelte";
  import { api, newEntity, newMap, newPin, type Command, type Id, type MapDef, type MapItem, type Point } from "../lib/api";
  import { AtlasRenderer, type Camera, type Hit } from "../lib/atlas/renderer";
  import { dist } from "../lib/geometry";
  import { t } from "../lib/i18n";
  import { icons } from "../lib/icons";
  import { app } from "../lib/state.svelte";
  import EntityPicker, { type Pick } from "./EntityPicker.svelte";
  import Icon from "./Icon.svelte";

  /**
   * The Atlas (design §8): the world as one zoomable canvas, with maps nested
   * inside maps, pins, floors, a ruler and map scale.
   */

  let host: HTMLDivElement;
  let atlasEl: HTMLDivElement;
  let r: AtlasRenderer | null = null;
  let ready = $state(false);

  type Tool = "pan" | "pin" | "ruler" | "scale";
  const TOOLS: ["pan" | "pin" | "ruler", string, string][] = [
    ["pan", "hand-stop", "V"],
    ["pin", "map-pin-plus", "P"],
    ["ruler", "ruler-2", "R"],
  ];
  let tool = $state<Tool>("pan");
  let rootId = $state<Id | null>(null);
  /** Maps drawn now, deepest first (for the breadcrumb and floors). */
  let shown = $state<{ def: MapDef; alpha: number; depth: number }[]>([]);
  let editing = $state<Id | null>(null);
  let hover = $state<{ item: MapItem; x: number; y: number } | null>(null);
  /** A popover at a screen point: picking a pin's entity, the map's place, a scale, a name. */
  let pop = $state<
    | { type: "pin"; x: number; y: number; map: Id; at: Point }
    | { type: "import"; path: string; parent: Id | null; floorOf?: MapDef }
    | { type: "blank"; parent: Id | null }
    | { type: "scale"; x: number; y: number; map: Id; px: number }
    | { type: "rename"; map: MapDef }
    | { type: "floor"; map: MapDef }
    | null
  >(null);
  let popValue = $state("");
  let popUnit = $state("miles");
  let menuOpen = $state(false);
  let measureText = $state("");
  /** The pin selected on the map, for the pin bar. */
  let pinId = $state<Id | null>(null);
  const pinItem = $derived(pinId ? app.mapItems.get(pinId) : undefined);

  const campaignKey = $derived(app.campaign?.info.id ?? "");
  const roots = $derived([...app.maps.values()].filter((m) => !m.parent).sort((a, b) => a.created - b.created));
  /** The map in the middle of the view: what map actions act on. */
  const current = $derived(shown.find((s) => s.alpha >= 0.5)?.def ?? (rootId ? app.maps.get(rootId) : undefined));
  const crumbs = $derived.by(() => {
    const out: MapDef[] = [];
    let m = current;
    while (m && out.length < 32) {
      out.unshift(m);
      m = m.parent ? app.maps.get(m.parent) : undefined;
    }
    return out;
  });
  /** The floor stack of the current map or the nearest one shown. */
  const stack = $derived.by(() => {
    const m = shown.map((s) => s.def).find((d) => d.floor !== null && shown.find((s) => s.def.id === d.id)!.alpha >= 0.4);
    if (!m) return null;
    const key = AtlasRenderer.stackKey(m)!;
    const maps = [...app.maps.values()].filter((x) => AtlasRenderer.stackKey(x) === key).sort((a, b) => b.floor_order - a.floor_order);
    return { key, maps, active: m.id };
  });

  function rootOf(id: Id): Id {
    let m = app.maps.get(id);
    for (let i = 0; m?.parent && i < 64; i++) m = app.maps.get(m.parent);
    return m?.id ?? id;
  }

  function look(item: MapItem) {
    const e = item.entity ? app.entities.get(item.entity) : undefined;
    const k = e ? app.kind(e.kind) : undefined;
    return {
      label: item.label || e?.name || "",
      color: item.color || k?.color || "#3b82c4",
      icon: item.icon || k?.icon || "map-pin",
    };
  }

  onMount(() => {
    r = new AtlasRenderer(
      host,
      {
        click: onClick,
        dblclick: onDblClick,
        hover: (hit, s) => {
          hover = hit?.type === "pin" && tool === "pan" && !editing ? { item: hit.item, x: s[0], y: s[1] } : null;
          host.style.cursor = editing ? "move" : tool !== "pan" ? "crosshair" : hit?.type === "pin" ? "pointer" : "grab";
        },
        camera: onCamera,
        pinMoved: (item, at) =>
          void app.run(t("atlas.movePin"), { cmd: "put_map_item", item: { ...item, shape: { type: "pin", at } } }),
        anchorChanged: (map, anchor) => void app.run(t("atlas.placeMap", { name: map.name }), { cmd: "put_map", map: { ...map, anchor } }),
      },
      look,
      (name) => icons[name] ?? icons["map-pin"] ?? "",
    );
    void r.init().then(() => {
      ready = true;
      if (import.meta.env.DEV) (window as unknown as { atlas: unknown }).atlas = r;
    });
  });

  // An image dropped on the Atlas becomes a map inside the map under it.
  $effect(() => {
    const drop = (e: Event) => {
      e.preventDefault();
      const { paths, x, y } = (e as CustomEvent<{ paths: string[]; x: number; y: number }>).detail;
      const path = paths.find((p) => /\.(png|jpe?g|webp)$/i.test(p));
      if (!path || !r) return;
      const box = host.getBoundingClientRect();
      const under = r.mapAt(r.toWorld([x - box.left, y - box.top]), 0.3);
      pop = { type: "import", path, parent: under?.id ?? null };
    };
    atlasEl.addEventListener("mantel-drop", drop);
    return () => atlasEl.removeEventListener("mantel-drop", drop);
  });

  onDestroy(() => {
    saveCamera();
    r?.destroy();
    r = null;
  });

  // Choose a root map: the last one used in this campaign, else the first.
  $effect(() => {
    void app.atlasRevision;
    const ids = roots.map((m) => m.id);
    untrack(() => {
      if (rootId && app.maps.has(rootId)) return;
      const saved = localStorage.getItem(`mantel.atlas.root.${campaignKey}`);
      rootId = saved && ids.includes(saved) ? saved : (ids[0] ?? null);
    });
  });

  // Give the renderer the maps and pins whenever they change.
  let placedRoot: Id | null = null;
  $effect(() => {
    void app.atlasRevision;
    const root = rootId;
    if (!ready || !r) return;
    untrack(() => {
      r!.setData([...app.maps.values()], [...app.mapItems.values()], root);
      for (const m of app.maps.values()) if (m.image) void loadTiles(m.image);
      if (root !== placedRoot) {
        if (placedRoot) saveCamera(placedRoot);
        placedRoot = root;
        if (root) localStorage.setItem(`mantel.atlas.root.${campaignKey}`, root);
        const saved = root && localStorage.getItem(`mantel.atlas.cam.${root}`);
        const cam = saved ? (JSON.parse(saved) as Camera) : root ? r!.fitCamera(root) : null;
        if (cam) r!.setCamera(cam);
      }
    });
  });

  // Names and kinds change: refresh pin labels.
  $effect(() => {
    void app.revision;
    if (ready) untrack(() => r?.refreshLooks());
  });

  // Tiles finished while open.
  $effect(() => {
    void app.tilesReady;
    if (!ready) return;
    untrack(() => {
      for (const m of app.maps.values()) if (m.image) void loadTiles(m.image, true);
    });
  });

  // Requests from elsewhere to show a map or an entity.
  $effect(() => {
    const f = app.atlasFocus;
    if (!f || !ready) return;
    untrack(() => focus(f));
  });

  const known = new Set<string>();
  async function loadTiles(asset: string, again = false) {
    if (known.has(asset) && !again) return;
    known.add(asset);
    const info = await api.ensureTiles(asset);
    if (info) r?.setTileInfo(asset, info);
    else if (!again) known.delete(asset);
  }

  function saveCamera(root = placedRoot) {
    if (r && root) localStorage.setItem(`mantel.atlas.cam.${root}`, JSON.stringify(r.cam));
  }

  let camTimer = 0;
  function onCamera() {
    if (!r) return;
    const next = r.shown().map((s) => ({ def: s.def, alpha: s.alpha, depth: s.depth }));
    if (JSON.stringify(next.map((s) => [s.def.id, s.alpha >= 0.5, s.alpha >= 0.4])) !== JSON.stringify(shown.map((s) => [s.def.id, s.alpha >= 0.5, s.alpha >= 0.4])))
      shown = next;
    hover = null;
    clearTimeout(camTimer);
    camTimer = window.setTimeout(() => saveCamera(), 400);
    updateMeasure();
  }

  // ---- Showing things ---------------------------------------------------------------

  function focus(f: { map?: Id; entity?: Id; placing?: boolean }) {
    if (!r) return;
    let mapId = f.map;
    let pinAt: Point | null = null;
    if (f.entity) {
      const pin = app.pinsOf(f.entity)[0];
      if (pin) {
        mapId = pin.map;
        pinAt = pin.shape.at;
        r.selectedPin = pin.id;
      } else {
        mapId = app.mapsOf(f.entity)[0]?.id;
      }
      if (!mapId) {
        app.toast(t("atlas.notOnMap", { name: app.entities.get(f.entity)?.name ?? "" }));
        return;
      }
    }
    if (!mapId || !app.maps.has(mapId)) return;
    const root = rootOf(mapId);
    const go = () => (f.placing ? startPlacing(mapId!) : flyToMap(mapId!, pinAt));
    if (root !== rootId) {
      rootId = root;
      // setData runs in the effect; fly after it has placed the maps.
      setTimeout(go, 0);
    } else go();
  }

  function flyToMap(id: Id, at: Point | null = null) {
    if (!r) return;
    const fit = r.fitCamera(id);
    if (!fit) return;
    if (at) {
      const w = r.mapToWorld(id, at);
      if (w) {
        r.flyTo({ x: w[0], y: w[1], scale: fit.scale * 1.5 });
        return;
      }
    }
    r.flyTo(fit);
  }

  // ---- Clicks -------------------------------------------------------------------------

  function onClick(hit: Hit, world: Point, e: PointerEvent) {
    if (!r) return;
    pop = null;
    menuOpen = false;
    if (editing) return;
    if (tool === "pin") {
      const m = r.mapAt(world, 0.3);
      if (!m) {
        app.toast(t("atlas.pinOutside"));
        return;
      }
      const at = r.worldToMap(m.id, world)!;
      pop = { type: "pin", x: e.offsetX, y: e.offsetY, map: m.id, at };
      return;
    }
    if (tool === "ruler") {
      r.measure.push(world);
      r.touch();
      updateMeasure();
      return;
    }
    if (tool === "scale") {
      r.measure.push(world);
      r.touch();
      if (r.measure.length === 2) {
        const m = r.mapAt(r.measure[0]!, 0.3);
        const a = m && r.worldToMap(m.id, r.measure[0]!);
        const b = m && r.worldToMap(m.id, r.measure[1]!);
        if (!m || !a || !b) {
          r.measure = [];
          return;
        }
        popUnit = m.unit;
        popValue = "";
        pop = { type: "scale", x: e.offsetX, y: e.offsetY, map: m.id, px: dist(a, b) };
      }
      return;
    }
    if (hit?.type === "pin") {
      r.selectedPin = hit.item.id;
      pinId = hit.item.id;
      if (hit.item.entity) app.select(hit.item.entity);
    } else {
      r.selectedPin = null;
      pinId = null;
    }
    r.touch();
  }

  function onDblClick(hit: Hit) {
    if (!r || tool !== "pan" || editing) return;
    if (hit?.type === "pin" && hit.item.entity) {
      // Jump into the pinned place's own map, if it has one here.
      const inner = app.mapsOf(hit.item.entity).find((m) => r!.map(m.id));
      if (inner) flyToMap(inner.id);
    } else if (hit?.type === "map") {
      flyToMap(hit.map.id);
    }
  }

  function setTool(next: Tool) {
    tool = next;
    if (r) {
      r.tool = next;
      r.measure = [];
      r.touch();
    }
    measureText = "";
    pop = null;
  }

  // ---- Measuring -------------------------------------------------------------------------

  function updateMeasure() {
    if (!r || tool !== "ruler" || r.measure.length < 2) {
      if (tool === "ruler") measureText = r && r.measure.length ? "" : t("atlas.rulerHint");
      return;
    }
    const m = r.mapAt(r.measure[0]!, 0.3);
    if (!m) return;
    const pts = r.measure.map((p) => r!.worldToMap(m.id, p)!);
    let px = 0;
    for (let i = 1; i < pts.length; i++) px += dist(pts[i - 1]!, pts[i]!);
    measureText = m.scale
      ? t("atlas.distance", { value: fmt(px * m.scale), unit: m.unit, map: m.name })
      : t("atlas.noScale", { map: m.name });
  }

  function fmt(v: number) {
    return v >= 100 ? Math.round(v).toLocaleString() : v.toLocaleString(undefined, { maximumFractionDigits: 1 });
  }

  // ---- Changing maps and pins ---------------------------------------------------------------

  async function pickPin(p: Pick) {
    if (pop?.type !== "pin") return;
    const { map, at } = pop;
    pop = null;
    const cmds: Command[] = [];
    let entity: Id;
    if ("create" in p) {
      // A new place pinned on a map sits inside the map’s place.
      const place = app.maps.get(map)?.place ?? null;
      const kind = app.kind(p.create.kind);
      const fits = kind?.parents.includes("place") || kind?.parents.includes("*");
      cmds.push({ cmd: "create_entity", entity: { ...p.create, parent: p.create.parent ?? (fits ? place : null) } });
      entity = p.create.id;
    } else entity = p.id;
    const item = newPin(map, at, entity);
    cmds.push({ cmd: "put_map_item", item });
    const name = "create" in p ? p.create.name : (app.entities.get(p.id)?.name ?? "");
    if (await app.run(t("atlas.addPin", { name }), cmds.length === 1 ? cmds[0]! : { cmd: "batch", commands: cmds })) {
      app.select(entity);
      if (r) r.selectedPin = item.id;
    }
  }

  async function chooseImage(parent: Id | null, floorOf?: MapDef) {
    menuOpen = false;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({
      title: t("atlas.chooseImage"),
      filters: [{ name: t("atlas.images"), extensions: ["png", "jpg", "jpeg", "webp"] }],
    });
    if (typeof path !== "string") return;
    pop = { type: "import", path, parent, floorOf };
  }

  /** The place a new map shows has been chosen: import it. */
  async function placeChosen(p: Pick) {
    const cur = pop;
    if (cur?.type !== "import" && cur?.type !== "blank") return;
    pop = null;
    let place: Id;
    if ("create" in p) {
      if (!(await app.run(t("label.create", { name: p.create.name }), { cmd: "create_entity", entity: p.create }))) return;
      place = p.create.id;
    } else place = p.id;
    const name = app.entities.get(place)?.name ?? ("create" in p ? p.create.name : "Map");
    try {
      let map: MapDef;
      if (cur.type === "import") {
        const floorOf = cur.floorOf;
        map = await api.importMap(place, cur.path, name, floorOf ? floorOf.parent : cur.parent, floorOf?.anchor ?? null);
        if (floorOf) await makeFloor(floorOf, map);
      } else {
        map = newMap(place, name, 2000, 1400);
        map.background = "#d9cfb8";
        if (cur.parent) {
          const parent = app.maps.get(cur.parent)!;
          const s = Math.min(parent.width / 3 / 2000, parent.height / 3 / 1400);
          const [w, h] = [2000 * s, 1400 * s];
          const [x, y] = [(parent.width - w) / 2, (parent.height - h) / 2];
          map.parent = cur.parent;
          map.anchor = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        }
        if (!(await app.run(t("atlas.newMap", { name }), { cmd: "put_map", map }))) return;
      }
      await app.loadAtlas();
      if (!map.parent) {
        rootId = map.id;
      } else if (!(cur.type === "import" && cur.floorOf)) {
        // A new child map: let the GM place it straight away.
        setTimeout(() => startPlacing(map.id), 50);
      }
    } catch (e) {
      app.error(e);
    }
  }

  /** Put a newly imported map in the same stack as `base`, one floor up. */
  async function makeFloor(base: MapDef, added: MapDef) {
    const key = AtlasRenderer.stackKey(base);
    const stackMaps = key ? [...app.maps.values()].filter((m) => AtlasRenderer.stackKey(m) === key) : [];
    const top = Math.max(base.floor_order, ...stackMaps.map((m) => m.floor_order));
    const cmds: Command[] = [];
    if (base.floor === null) cmds.push({ cmd: "put_map", map: { ...base, floor: t("atlas.groundFloor"), floor_order: 0 } });
    const fresh = (await api.atlas()).maps.find((m) => m.id === added.id) ?? added;
    cmds.push({
      cmd: "put_map",
      map: { ...fresh, place: base.place, floor: t("atlas.floorN", { n: top + 1 }), floor_order: top + 1, scale: base.scale, unit: base.unit },
    });
    await app.run(t("atlas.addFloor"), { cmd: "batch", commands: cmds });
    if (key) r?.setFloor(key, added.id);
  }

  function startPlacing(id: Id) {
    menuOpen = false;
    const m = app.maps.get(id);
    if (!m?.parent || !r) return;
    setTool("pan");
    editing = id;
    r.editAnchor(id);
    if (m.parent) flyToMap(m.parent);
  }

  function stopPlacing() {
    editing = null;
    r?.editAnchor(null);
  }

  async function setScale() {
    if (pop?.type !== "scale") return;
    const v = Number(String(popValue).replace(",", "."));
    const m = app.maps.get(pop.map);
    if (!m || !(v > 0) || pop.px <= 0) return;
    const scale = v / pop.px;
    pop = null;
    if (await app.run(t("atlas.setScale", { name: m.name }), { cmd: "put_map", map: { ...m, scale, unit: popUnit.trim() || m.unit } })) {
      app.toast(t("atlas.scaleSet", { name: m.name, value: fmt(m.width * scale), unit: popUnit }));
    }
    setTool("ruler");
  }

  async function rename() {
    if (pop?.type !== "rename" && pop?.type !== "floor") return;
    const m = pop.map;
    const v = popValue.trim();
    const type = pop.type;
    pop = null;
    if (!v) return;
    await app.run(t("atlas.renameMap"), { cmd: "put_map", map: type === "rename" ? { ...m, name: v } : { ...m, floor: v } });
  }

  async function deleteMap(m: MapDef) {
    menuOpen = false;
    if (await app.run(t("atlas.deleteMap", { name: m.name }), { cmd: "delete_map", id: m.id })) {
      app.toast(t("atlas.mapDeleted", { name: m.name }), "info", { label: t("cmd.undo"), run: () => void app.undo() });
      if (m.id === rootId) rootId = null;
    }
  }

  /** Show the selected pin only from the current zoom in (or clear its limits). */
  async function limitPin(from: boolean) {
    const it = pinItem;
    const zoom = it && r?.map(it.map)?.zoom;
    if (!it || zoom === undefined) return;
    const next = from ? { ...it, min_zoom: zoom * 0.9 } : { ...it, min_zoom: null, max_zoom: null };
    await app.run(t(from ? "atlas.pinZoomSet" : "atlas.pinZoomClear"), { cmd: "put_map_item", item: next });
  }

  async function deleteSelectedPin() {
    const id = r?.selectedPin;
    const item = id ? app.mapItems.get(id) : undefined;
    if (!item) return;
    r!.selectedPin = null;
    pinId = null;
    await app.run(t("atlas.removePin"), { cmd: "delete_map_item", id: item.id });
  }

  function keydown(e: KeyboardEvent) {
    if (!r || (e.target as HTMLElement).closest("input, textarea, [contenteditable], .pop")) return;
    const pan = 120;
    const keys: Record<string, () => void> = {
      Escape: () => {
        if (pop) pop = null;
        else if (editing) stopPlacing();
        else if (r!.measure.length) {
          r!.measure = [];
          r!.touch();
          updateMeasure();
        } else setTool("pan");
      },
      v: () => setTool("pan"),
      p: () => setTool("pin"),
      r: () => setTool("ruler"),
      "+": () => r!.zoomBy(1.6),
      "=": () => r!.zoomBy(1.6),
      "-": () => r!.zoomBy(1 / 1.6),
      f: () => current && flyToMap(current.id),
      Home: () => rootId && flyToMap(rootId),
      ArrowLeft: () => r!.panBy(-pan, 0),
      ArrowRight: () => r!.panBy(pan, 0),
      ArrowUp: () => r!.panBy(0, -pan),
      ArrowDown: () => r!.panBy(0, pan),
      Delete: () => void deleteSelectedPin(),
      Backspace: () => void deleteSelectedPin(),
    };
    const f = keys[e.key];
    if (f && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      f();
    }
  }

  /** Focus a popover’s field once the click that opened it has finished. */
  function focusSoon(node: HTMLInputElement) {
    setTimeout(() => {
      node.focus();
      node.select();
    }, 0);
  }

  const jobs = $derived([...app.tileJobs.entries()]);
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="atlas" data-drop bind:this={atlasEl} role="application" aria-label={t("view.atlas")} tabindex="0" onkeydown={keydown}>
  <div class="canvas" bind:this={host}></div>

  {#if ready && roots.length === 0}
    <div class="empty">
      <Icon name="map" size={36} />
      <h2>{t("atlas.emptyTitle")}</h2>
      <p>{t("atlas.emptyBody")}</p>
      <div class="row">
        <button class="primary" onclick={() => chooseImage(null)}><Icon name="photo" />{t("atlas.importWorld")}</button>
        <button onclick={() => (pop = { type: "blank", parent: null })}><Icon name="square" />{t("atlas.blankMap")}</button>
      </div>
    </div>
  {/if}

  {#if roots.length}
    <div class="bar top-left">
      {#if roots.length > 1}
        <select aria-label={t("atlas.world")} value={rootId} onchange={(e) => (rootId = (e.currentTarget as HTMLSelectElement).value)}>
          {#each roots as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
        </select>
      {/if}
      <nav class="crumbs" aria-label={t("atlas.whereAmI")}>
        {#each crumbs as m, i (m.id)}
          {#if i > 0}<Icon name="chevron-right" size={12} />{/if}
          <button class="ghost crumb" class:here={i === crumbs.length - 1} onclick={() => flyToMap(m.id)}>{m.name}</button>
        {/each}
      </nav>
      {#if current}
        <div class="menu-wrap">
          <button class="ghost icon-btn" aria-label={t("atlas.mapMenu")} title={t("atlas.mapMenu")} aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
            <Icon name="dots" />
          </button>
          {#if menuOpen}
            {@const m = current}
            <div class="menu pop" role="menu">
              <button role="menuitem" class="ghost" onclick={() => chooseImage(m.id)}><Icon name="photo" />{t("atlas.importInside", { name: m.name })}</button>
              <button role="menuitem" class="ghost" onclick={() => ((menuOpen = false), (pop = { type: "blank", parent: m.id }))}><Icon name="square" />{t("atlas.blankInside", { name: m.name })}</button>
              <button role="menuitem" class="ghost" onclick={() => chooseImage(m.parent, m)}><Icon name="stack" />{t("atlas.addFloorMenu")}</button>
              <hr />
              {#if m.parent}
                <button role="menuitem" class="ghost" onclick={() => startPlacing(m.id)}><Icon name="arrows-move" />{t("atlas.moveResize")}</button>
              {/if}
              <button role="menuitem" class="ghost" onclick={() => ((menuOpen = false), setTool("scale"))}><Icon name="ruler-measure" />{t("atlas.setScaleMenu")}</button>
              <button role="menuitem" class="ghost" onclick={() => ((menuOpen = false), (popValue = m.name), (pop = { type: "rename", map: m }))}><Icon name="pencil" />{t("atlas.renameMenu")}</button>
              {#if m.floor !== null}
                <button role="menuitem" class="ghost" onclick={() => ((menuOpen = false), (popValue = m.floor ?? ""), (pop = { type: "floor", map: m }))}><Icon name="stack" />{t("atlas.floorName")}</button>
              {/if}
              <button role="menuitem" class="ghost" onclick={() => ((menuOpen = false), app.select(m.place))}><Icon name="map-pin" />{t("atlas.openPlace")}</button>
              <hr />
              <button role="menuitem" class="ghost" onclick={() => ((menuOpen = false), chooseImage(null))}><Icon name="world" />{t("atlas.newWorld")}</button>
              <button role="menuitem" class="ghost danger" onclick={() => deleteMap(m)}><Icon name="trash" />{t("atlas.deleteMapMenu")}</button>
            </div>
          {/if}
        </div>
      {/if}
    </div>

    <div class="bar tools" role="toolbar" aria-label={t("atlas.tools")}>
      {#each TOOLS as [id, icon, key] (id)}
        <button class="ghost icon-btn" class:active={tool === id} aria-pressed={tool === id} title="{t(`atlas.tool.${id}`)} ({key})" aria-label={t(`atlas.tool.${id}`)} onclick={() => setTool(id)}>
          <Icon name={icon} />
        </button>
      {/each}
      <span class="sep"></span>
      <button class="ghost icon-btn" title={t("atlas.zoomIn")} aria-label={t("atlas.zoomIn")} onclick={() => r?.zoomBy(1.6)}><Icon name="zoom-in" /></button>
      <button class="ghost icon-btn" title={t("atlas.zoomOut")} aria-label={t("atlas.zoomOut")} onclick={() => r?.zoomBy(1 / 1.6)}><Icon name="zoom-out" /></button>
      <button class="ghost icon-btn" title="{t('atlas.fit')} (F)" aria-label={t("atlas.fit")} onclick={() => current && flyToMap(current.id)}><Icon name="maximize" /></button>
    </div>
  {/if}

  {#if stack && stack.maps.length > 1}
    <div class="bar floors" role="radiogroup" aria-label={t("atlas.floors")}>
      {#each stack.maps as m (m.id)}
        <button class="ghost" role="radio" aria-checked={m.id === stack.active} class:active={m.id === stack.active} onclick={() => r?.setFloor(stack.key, m.id)}>
          {m.floor}
        </button>
      {/each}
    </div>
  {/if}

  {#if editing}
    {@const m = app.maps.get(editing)}
    <div class="bar hint">
      <Icon name="arrows-move" />
      <span>{t("atlas.placingHint", { name: m?.name ?? "" })}</span>
      <button class="primary" onclick={stopPlacing}>{t("atlas.done")}</button>
    </div>
  {:else if tool === "pin"}
    <div class="bar hint"><Icon name="map-pin-plus" /><span>{t("atlas.pinHint")}</span></div>
  {:else if tool === "scale"}
    <div class="bar hint"><Icon name="ruler-measure" /><span>{t("atlas.scaleHint")}</span></div>
  {:else if tool === "ruler"}
    <div class="bar hint" aria-live="polite"><Icon name="ruler-2" /><span>{measureText || t("atlas.rulerHint")}</span></div>
  {/if}

  {#if pinItem && tool === "pan" && !editing}
    {@const pe = pinItem.entity ? app.entities.get(pinItem.entity) : undefined}
    <div class="bar pinbar" role="toolbar" aria-label={t("atlas.pinBar")}>
      <Icon name={pe ? (app.kind(pe.kind)?.icon ?? "map-pin") : "map-pin"} size={14} />
      <strong>{pe?.name ?? pinItem.label}</strong>
      <span class="sep-v"></span>
      {#if pinItem.min_zoom === null && pinItem.max_zoom === null}
        <button class="ghost" title={t("atlas.pinZoomHint")} onclick={() => limitPin(true)}><Icon name="zoom-in" size={14} />{t("atlas.pinZoomSet")}</button>
      {:else}
        <button class="ghost" onclick={() => limitPin(false)}><Icon name="zoom-out" size={14} />{t("atlas.pinZoomClear")}</button>
      {/if}
      <button class="ghost danger" onclick={deleteSelectedPin}><Icon name="trash" size={14} />{t("atlas.removePin")}</button>
      <button class="ghost icon-btn" aria-label={t("atlas.cancel")} onclick={() => ((pinId = null), r && ((r.selectedPin = null), r.touch()))}><Icon name="x" size={14} /></button>
    </div>
  {/if}

  {#if jobs.length}
    <div class="bar jobs" aria-live="polite">
      {#each jobs as [asset, j] (asset)}
        <div class="job">
          <span>{t("atlas.tiling")}</span>
          <progress max={j.total} value={j.done}></progress>
          <span>{Math.round((j.done / Math.max(1, j.total)) * 100)}%</span>
        </div>
      {/each}
    </div>
  {/if}

  {#if hover}
    {@const e = hover.item.entity ? app.entities.get(hover.item.entity) : undefined}
    {#if e}
      <div class="hovercard" style:left="{hover.x + 14}px" style:top="{hover.y + 10}px" role="tooltip">
        <div class="hc-head"><Icon name={app.kind(e.kind)?.icon ?? "map-pin"} size={14} /><strong>{e.name}</strong></div>
        <div class="hc-kind">{app.kind(e.kind)?.name}</div>
        {#if e.summary}<p>{e.summary}</p>{/if}
      </div>
    {/if}
  {/if}

  {#if pop?.type === "pin"}
    <div class="pop float" style:left="{pop.x}px" style:top="{pop.y + 8}px">
      <EntityPicker kinds={["place", "*"]} autofocus placeholder={t("atlas.pinWhat")} onpick={pickPin} />
    </div>
  {:else if pop?.type === "import" || pop?.type === "blank"}
    <div class="pop center" role="dialog" aria-label={t("atlas.whichPlace")}>
      <label for="map-place">{t("atlas.whichPlace")}</label>
      <EntityPicker id="map-place" kinds={["place"]} autofocus placeholder={t("atlas.placeName")} onpick={placeChosen} />
      <p class="note">{pop.type === "import" ? pop.path.split(/[\\/]/).pop() : t("atlas.blankMap")}</p>
      <button class="ghost" onclick={() => (pop = null)}>{t("atlas.cancel")}</button>
    </div>
  {:else if pop?.type === "scale"}
    <form class="pop float" style:left="{pop.x}px" style:top="{pop.y + 8}px" onsubmit={(e) => (e.preventDefault(), void setScale())}>
      <label for="scale-len">{t("atlas.lineIs")}</label>
      <div class="row">
        <input id="scale-len" type="number" min="0" step="any" bind:value={popValue} use:focusSoon required />
        <input aria-label={t("atlas.unit")} list="units" bind:value={popUnit} size="7" />
        <datalist id="units"><option value="miles"></option><option value="km"></option><option value="leagues"></option><option value="feet"></option><option value="m"></option></datalist>
      </div>
      <div class="row end">
        <button type="button" class="ghost" onclick={() => ((pop = null), setTool("pan"))}>{t("atlas.cancel")}</button>
        <button class="primary">{t("atlas.setScaleButton")}</button>
      </div>
    </form>
  {:else if pop?.type === "rename" || pop?.type === "floor"}
    <form class="pop center" onsubmit={(e) => (e.preventDefault(), void rename())}>
      <label for="map-name">{pop.type === "rename" ? t("atlas.mapName") : t("atlas.floorName")}</label>
      <input id="map-name" bind:value={popValue} use:focusSoon />
      <div class="row end">
        <button type="button" class="ghost" onclick={() => (pop = null)}>{t("atlas.cancel")}</button>
        <button class="primary">{t("atlas.save")}</button>
      </div>
    </form>
  {/if}
</div>

<style>
  .atlas {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--bg-sunken, #151413);
    outline: none;
  }
  .canvas {
    position: absolute;
    inset: 0;
    cursor: grab;
  }
  .canvas :global(canvas) {
    display: block;
  }
  .empty {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--text-muted);
    text-align: center;
    padding: 24px;
  }
  .empty p {
    max-width: 440px;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .row.end {
    justify-content: flex-end;
  }
  .bar {
    position: absolute;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px;
    background: var(--bg-raised, #222);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 2px 8px rgb(0 0 0 / 0.3);
    font-size: 13px;
  }
  .top-left {
    top: 10px;
    left: 10px;
    max-width: calc(100% - 80px);
  }
  .tools {
    top: 10px;
    right: 10px;
    flex-direction: column;
  }
  .tools .sep {
    height: 1px;
    width: 70%;
    background: var(--border);
    margin: 2px 0;
  }
  .floors {
    right: 10px;
    bottom: 12px;
    flex-direction: column;
    align-items: stretch;
  }
  .hint {
    bottom: 12px;
    left: 50%;
    transform: translateX(-50%);
    padding: 6px 10px;
    gap: 8px;
  }
  .pinbar {
    bottom: 12px;
    left: 50%;
    transform: translateX(-50%);
    padding: 4px 6px 4px 10px;
    gap: 6px;
    white-space: nowrap;
  }
  .sep-v {
    width: 1px;
    align-self: stretch;
    background: var(--border);
  }
  .jobs {
    bottom: 12px;
    left: 10px;
    flex-direction: column;
    align-items: stretch;
    padding: 6px 10px;
  }
  .job {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .crumbs {
    display: flex;
    align-items: center;
    gap: 2px;
    overflow: hidden;
  }
  .crumb {
    white-space: nowrap;
    padding: 2px 6px;
  }
  .crumb.here {
    font-weight: 600;
  }
  .active {
    background: var(--accent-soft, rgb(59 130 196 / 0.25));
    color: var(--text);
  }
  .menu-wrap {
    position: relative;
  }
  .menu {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    min-width: 240px;
    display: flex;
    flex-direction: column;
    padding: 4px;
    background: var(--bg-raised, #222);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 6px 20px rgb(0 0 0 / 0.4);
    z-index: 20;
  }
  .menu button {
    justify-content: flex-start;
    gap: 8px;
    text-align: left;
  }
  .menu hr {
    border: 0;
    border-top: 1px solid var(--border);
    margin: 4px 0;
    width: 100%;
  }
  .danger {
    color: var(--danger, #e5484d);
  }
  .pop {
    position: absolute;
    z-index: 30;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    background: var(--bg-raised, #222);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 6px 20px rgb(0 0 0 / 0.45);
    min-width: 260px;
  }
  .pop.center {
    top: 30%;
    left: 50%;
    transform: translateX(-50%);
  }
  .note {
    margin: 0;
    color: var(--text-muted);
    font-size: 12px;
  }
  .hovercard {
    position: absolute;
    z-index: 25;
    pointer-events: none;
    max-width: 280px;
    padding: 8px 10px;
    background: var(--bg-raised, #222);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 4px 14px rgb(0 0 0 / 0.4);
    font-size: 13px;
  }
  .hc-head {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .hc-kind {
    color: var(--text-muted);
    font-size: 12px;
  }
  .hovercard p {
    margin: 6px 0 0;
  }
</style>
