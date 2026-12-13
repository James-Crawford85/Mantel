<script lang="ts">
  import { t } from "../lib/i18n";
  import { api, type SearchHit } from "../lib/api";
  import { app, MAIN_KINDS, type ViewId } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
  import { onMount } from "svelte";

  let input: HTMLInputElement;
  // `autofocus` misses when the palette opens while another element (the map) has focus.
  onMount(() => {
    input.focus();
    requestAnimationFrame(() => document.activeElement !== input && input?.focus());
  });

  interface Item {
    id: string;
    label: string;
    icon: string;
    hint?: string;
    /** Text around a match in the entity's description, matches marked. */
    snippet?: string;
    color?: string;
    run: () => void;
  }

  let query = $state("");
  let index = $state(0);
  let list = $state<HTMLElement | null>(null);

  const views: ViewId[] = ["atlas", ...MAIN_KINDS.map((k) => `kind:${k}` as ViewId), "codex", "library", "history"];

  // Entity search runs in the database (full-text, names ranked first).
  let hits = $state<SearchHit[]>([]);
  let searchSeq = 0;
  $effect(() => {
    const q = query.trim();
    const seq = ++searchSeq;
    if (!q) {
      hits = [];
      return;
    }
    const timer = setTimeout(async () => {
      try {
        const found = await api.search(q, undefined, 30);
        if (seq === searchSeq) hits = found;
      } catch (e) {
        app.error(e);
      }
    }, 60);
    return () => clearTimeout(timer);
  });

  const commands = $derived<Item[]>([
    ...app.kinds.map((k) => ({ id: `new-${k.id}`, label: t("cmd.new", { kind: k.name.toLowerCase() }), icon: k.icon, color: k.color, run: () => app.create(k.id) })),
    {
      id: "undo",
      label: app.campaign?.undo ? t("cmd.undoWhat", { label: app.campaign.undo }) : t("cmd.undo"),
      icon: "arrow-back-up",
      hint: "Ctrl Z",
      run: () => app.undo(),
    },
    {
      id: "redo",
      label: app.campaign?.redo ? t("cmd.redoWhat", { label: app.campaign.redo }) : t("cmd.redo"),
      icon: "arrow-forward-up",
      hint: "Ctrl Shift Z",
      run: () => app.redo(),
    },
    { id: "snapshot", label: t("cmd.snapshot"), icon: "camera", run: () => app.showView("history") },
    ...(app.selection && (app.pinsOf(app.selection).length || app.mapsOf(app.selection).length)
      ? [{ id: "show-on-map", label: t("atlas.showOnMap"), icon: "map", run: () => app.showOnMap({ entity: app.selection! }) }]
      : []),
    ...(app.selection && app.entities.get(app.selection)?.kind === "place"
      ? [{ id: "import-map", label: t("atlas.importFor"), icon: "photo-plus", run: () => void app.importMapFor(app.selection!) }]
      : []),
    { id: "split-view", label: t("cmd.splitView"), icon: "layout-columns", run: () => app.splitView(app.activeView) },
    { id: "pop-out", label: t("cmd.popOut"), icon: "external-link", run: () => void app.popOut(app.activeView) },
    { id: "export-md", label: t("cmd.exportMarkdown"), icon: "file-export", run: () => app.exportMarkdown() },
    ...views.map((v) => ({ id: `view-${v}`, label: t("cmd.view", { name: app.viewInfo(v).label }), icon: app.viewInfo(v).icon, run: () => app.showView(v) })),
    { id: "inspector", label: t("cmd.toggleInspector"), icon: "layout-sidebar-right", run: () => (app.inspectorOpen = !app.inspectorOpen) },
    { id: "timeline", label: t("cmd.toggleTimeline"), icon: "timeline", run: () => (app.timelineOpen = !app.timelineOpen) },
    ...(["dark", "light", "parchment"] as const).map((th) => ({
      id: `theme-${th}`,
      label: t("cmd.theme", { name: t(`theme.${th}`) }),
      icon: "flame",
      run: () => app.updateSettings({ theme: th }),
    })),
    { id: "scale-up", label: t("cmd.scaleUp"), icon: "plus", hint: "Ctrl =", run: () => app.updateSettings({ ui_scale: app.settings.ui_scale + 0.1 }) },
    { id: "scale-down", label: t("cmd.scaleDown"), icon: "plus", hint: "Ctrl −", run: () => app.updateSettings({ ui_scale: app.settings.ui_scale - 0.1 }) },
    { id: "scale-reset", label: t("cmd.scaleReset"), icon: "plus", hint: "Ctrl 0", run: () => app.updateSettings({ ui_scale: 1 }) },
    { id: "close", label: t("cmd.close"), icon: "x", run: () => app.close() },
  ]);

  /** Every word of the query must start a word of the label (or appear in it). */
  function matches(label: string, q: string): boolean {
    const l = label.toLowerCase();
    return q
      .toLowerCase()
      .split(/\s+/)
      .filter(Boolean)
      .every((w) => l.includes(w));
  }

  const results = $derived.by<Item[]>(() => {
    const q = query.trim();
    const cmds = q ? commands.filter((c) => matches(c.label, q)) : commands;
    const ents: Item[] = q
      ? hits.map((h) => ({
          id: `goto-${h.id}`,
          label: h.name,
          icon: app.kind(h.kind)?.icon ?? "note",
          color: app.kind(h.kind)?.color,
          hint: app.kind(h.kind)?.name,
          snippet: h.snippet || h.summary || undefined,
          run: () => {
            app.select(h.id);
            app.inspectorOpen = true;
          },
        }))
      : [];
    return [...ents, ...cmds];
  });

  $effect(() => {
    void query;
    index = 0;
  });

  /** Split a snippet into plain and matched parts (matches arrive wrapped in \u0002 … \u0003). */
  function marked(snippet: string): { text: string; hit: boolean }[] {
    return snippet.split("\u0002").flatMap((chunk, i) => {
      if (i === 0) return [{ text: chunk, hit: false }];
      const [hit = "", rest = ""] = chunk.split("\u0003");
      return [
        { text: hit, hit: true },
        { text: rest, hit: false },
      ];
    });
  }

  function choose(item: Item | undefined) {
    if (!item) return;
    app.paletteOpen = false;
    item.run();
  }

  function key(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      index = Math.min(results.length - 1, index + 1);
      e.preventDefault();
    } else if (e.key === "ArrowUp") {
      index = Math.max(0, index - 1);
      e.preventDefault();
    } else if (e.key === "Enter") {
      choose(results[index]);
      e.preventDefault();
    } else if (e.key === "Escape") {
      app.paletteOpen = false;
      e.preventDefault();
    }
    queueMicrotask(() => list?.querySelector(`[data-i="${index}"]`)?.scrollIntoView({ block: "nearest" }));
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={() => (app.paletteOpen = false)}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="palette" role="dialog" aria-label={t("title.search")} tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <div class="search">
      <Icon name="search" />
      <input
        bind:this={input}
        bind:value={query}
        placeholder={t("title.search")}
        aria-label={t("title.search")}
        aria-controls="palette-list"
        aria-activedescendant="palette-{index}"
        onkeydown={key}
      />
    </div>
    <ul id="palette-list" role="listbox" bind:this={list}>
      {#each results as item, i (item.id)}
        <li id="palette-{i}" role="option" aria-selected={i === index} data-i={i} class:active={i === index}>
          <button class="ghost" tabindex="-1" onmouseenter={() => (index = i)} onclick={() => choose(item)}>
            <span class="icon" style:color={item.color}><Icon name={item.icon} size={14} /></span>
            <span class="text">
              <span class="label">{item.label}</span>
              {#if item.snippet}<span class="muted snippet">{#each marked(item.snippet) as part, j (j)}{#if part.hit}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}</span>{/if}
            </span>
            {#if item.hint}<span class="muted hint">{item.hint}</span>{/if}
          </button>
        </li>
      {:else}
        <li class="muted none">{t("cmd.noResults")}</li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.25);
    display: flex;
    justify-content: center;
    padding-top: 12vh;
    z-index: 40;
  }
  .palette {
    width: min(560px, 90vw);
    max-height: 60vh;
    display: flex;
    flex-direction: column;
    background: var(--surface-raised);
    border: 1px solid var(--border-strong);
    border-radius: 8px;
    box-shadow: 0 16px 48px rgb(0 0 0 / 0.4);
    overflow: hidden;
    align-self: flex-start;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
    color: var(--text-muted);
  }
  .search input {
    border: none;
    background: transparent;
    font-size: 1.1em;
    box-shadow: none;
    color: var(--text);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 4px;
    overflow: auto;
  }
  li button {
    width: 100%;
    justify-content: flex-start;
    padding: 6px 8px;
  }
  li.active button {
    background: var(--accent-soft);
  }
  .icon {
    display: inline-flex;
    align-self: flex-start;
    padding-top: 2px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    text-align: left;
  }
  .label,
  .snippet {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .snippet {
    font-size: 0.9em;
  }
  mark {
    background: var(--accent-soft);
    color: var(--text);
    border-radius: 2px;
  }
  .hint {
    font-size: 0.9em;
  }
  .none {
    padding: 10px;
  }
</style>
