<script lang="ts">
  import { t } from "../lib/i18n";
  import { app, MAIN_KINDS, type ViewId } from "../lib/state.svelte";
  import CommandPalette from "./CommandPalette.svelte";
  import Icon from "./Icon.svelte";
  import Inspector from "./Inspector.svelte";
  import Pane from "./Pane.svelte";
  import TimelineStrip from "./TimelineStrip.svelte";
  import TitleBar from "./TitleBar.svelte";

  const activities: ViewId[] = ["atlas", ...MAIN_KINDS.map((k) => `kind:${k}` as ViewId), "codex", "library"];

  function startResize(e: PointerEvent) {
    const handle = e.currentTarget as HTMLElement;
    handle.setPointerCapture(e.pointerId);
    const startX = e.clientX;
    const startW = app.inspectorWidth;
    const move = (ev: PointerEvent) => app.setInspectorWidth(startW - (ev.clientX - startX));
    const up = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
  }

  let mainEl: HTMLElement;
  function startSplit(e: PointerEvent) {
    const handle = e.currentTarget as HTMLElement;
    handle.setPointerCapture(e.pointerId);
    const box = mainEl.getBoundingClientRect();
    const move = (ev: PointerEvent) => (app.splitRatio = Math.min(0.8, Math.max(0.2, (ev.clientX - box.left) / box.width)));
    const up = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
  }

  function resizeKey(e: KeyboardEvent) {
    if (e.key === "ArrowLeft") app.setInspectorWidth(app.inspectorWidth + 20);
    if (e.key === "ArrowRight") app.setInspectorWidth(app.inspectorWidth - 20);
  }
</script>

<div class="workspace" class:popout={!!app.popout} style:--split={app.splitRatio} style:--inspector-w="{app.inspectorOpen ? app.inspectorWidth : 0}px">
  <TitleBar />

  {#if !app.popout}
  <nav class="activity" aria-label="Views">
    {#each activities as v (v)}
      <button
        class="ghost"
        class:active={app.activeView === v}
        title={app.viewInfo(v).label}
        aria-label={app.viewInfo(v).label}
        aria-current={app.activeView === v}
        onclick={() => app.showView(v)}
      >
        <Icon name={app.viewInfo(v).icon} size={20} />
      </button>
    {/each}
    <span class="grow"></span>
    <button
      class="ghost"
      class:active={app.activeView === "history"}
      title={app.viewInfo("history").label}
      aria-label={app.viewInfo("history").label}
      onclick={() => app.showView("history")}
    >
      <Icon name="history" size={20} />
    </button>
    <button
      class="ghost"
      class:active={app.inspectorOpen}
      title={t("cmd.toggleInspector")}
      aria-label={t("cmd.toggleInspector")}
      onclick={() => (app.inspectorOpen = !app.inspectorOpen)}
    >
      <Icon name="layout-sidebar-right" size={20} />
    </button>
  </nav>
  {/if}

  <main class="main" bind:this={mainEl}>
    <Pane index={0} />
    {#if app.panes.length > 1}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div
        class="pane-split"
        role="separator"
        aria-orientation="vertical"
        aria-label={t("pane.resize")}
        aria-valuenow={Math.round(app.splitRatio * 100)}
        tabindex="0"
        onpointerdown={startSplit}
        onkeydown={(e) => {
          if (e.key === "ArrowLeft") app.splitRatio = Math.max(0.2, app.splitRatio - 0.05);
          if (e.key === "ArrowRight") app.splitRatio = Math.min(0.8, app.splitRatio + 0.05);
        }}
      ></div>
      <Pane index={1} />
    {/if}
  </main>

  {#if app.inspectorOpen}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="splitter"
      role="separator"
      aria-orientation="vertical"
      aria-valuenow={app.inspectorWidth}
      tabindex="0"
      onpointerdown={startResize}
      onkeydown={resizeKey}
    ></div>
    <aside class="inspector" aria-label="Inspector"><Inspector /></aside>
  {/if}

  {#if app.timelineOpen}
    <div class="timeline"><TimelineStrip /></div>
  {/if}
</div>

{#if app.paletteOpen}
  <CommandPalette />
{/if}

<style>
  .workspace {
    height: 100%;
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) auto var(--inspector-w);
    grid-template-rows: 36px minmax(0, 1fr) auto;
    grid-template-areas:
      "title title title title"
      "activity main split inspector"
      "activity timeline timeline inspector";
  }
  .workspace > :global(header) {
    grid-area: title;
  }
  .activity {
    grid-area: activity;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 6px 0;
    background: var(--surface);
    border-right: 1px solid var(--border);
  }
  .activity button {
    padding: 7px;
    color: var(--text-muted);
    border-radius: var(--radius);
  }
  .activity button.active {
    color: var(--accent-text);
    background: var(--accent-soft);
  }
  .grow {
    flex: 1;
  }
  .main {
    grid-area: main;
    display: flex;
    min-width: 0;
    min-height: 0;
  }
  .main > :global(.pane:first-child) {
    flex: var(--split) 1 0;
  }
  .main > :global(.pane:last-child:not(:first-child)) {
    flex: calc(1 - var(--split)) 1 0;
  }
  /* A grow under 1 would hand a lone pane only part of the room. */
  .main > :global(.pane:only-child) {
    flex: 1 1 0;
  }
  .pane-split {
    width: 5px;
    cursor: col-resize;
    background: var(--border);
    background-clip: content-box;
    padding: 0 2px;
    flex-shrink: 0;
  }
  .pane-split:hover,
  .pane-split:focus-visible {
    background: var(--accent);
    background-clip: content-box;
    outline: none;
  }
  .workspace.popout {
    grid-template-columns: 0 minmax(0, 1fr) auto var(--inspector-w);
  }
  .splitter {
    grid-area: split;
    width: 5px;
    cursor: col-resize;
    background: var(--border);
    background-clip: content-box;
    padding: 0 2px;
  }
  .splitter:hover,
  .splitter:focus-visible {
    background: var(--accent);
    background-clip: content-box;
    outline: none;
  }
  .inspector {
    grid-area: inspector;
    background: var(--surface);
    overflow: auto;
    min-width: 0;
  }
  .timeline {
    grid-area: timeline;
  }
</style>
