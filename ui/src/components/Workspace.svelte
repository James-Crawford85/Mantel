<script lang="ts">
  import { t } from "../lib/i18n";
  import { app, MAIN_KINDS, type ViewId } from "../lib/state.svelte";
  import AtlasView from "./AtlasView.svelte";
  import CodexView from "./CodexView.svelte";
  import CommandPalette from "./CommandPalette.svelte";
  import HistoryView from "./HistoryView.svelte";
  import Icon from "./Icon.svelte";
  import Inspector from "./Inspector.svelte";
  import KindView from "./KindView.svelte";
  import TimelineStrip from "./TimelineStrip.svelte";
  import TitleBar from "./TitleBar.svelte";

  const activities: ViewId[] = ["atlas", ...MAIN_KINDS.map((k) => `kind:${k}` as ViewId), "codex"];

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

  function resizeKey(e: KeyboardEvent) {
    if (e.key === "ArrowLeft") app.setInspectorWidth(app.inspectorWidth + 20);
    if (e.key === "ArrowRight") app.setInspectorWidth(app.inspectorWidth - 20);
  }
</script>

<div class="workspace" style:--inspector-w="{app.inspectorOpen ? app.inspectorWidth : 0}px">
  <TitleBar />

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

  <main class="main">
    <div class="tabs" role="tablist">
      {#each app.views as v (v)}
        <div class="tab" class:active={app.activeView === v}>
          <button class="ghost" role="tab" aria-selected={app.activeView === v} onclick={() => (app.activeView = v)}>
            <Icon name={app.viewInfo(v).icon} size={14} />{app.viewInfo(v).label}
          </button>
          {#if app.views.length > 1}
            <button class="ghost icon-btn close" aria-label="Close {app.viewInfo(v).label}" onclick={() => app.closeView(v)}>
              <Icon name="x" size={12} />
            </button>
          {/if}
        </div>
      {/each}
    </div>
    <div class="view" role="tabpanel">
      {#if app.activeView === "atlas"}
        <AtlasView />
      {:else if app.activeView === "history"}
        <HistoryView />
      {:else if app.activeView === "codex"}
        <CodexView />
      {:else}
        {#key app.activeView}
          <KindView kind={app.activeView.slice(5)} />
        {/key}
      {/if}
    </div>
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
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .tabs {
    display: flex;
    gap: 1px;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
    padding: 0 4px;
    flex-shrink: 0;
  }
  .tab {
    display: flex;
    align-items: center;
    border-bottom: 2px solid transparent;
  }
  .tab.active {
    border-bottom-color: var(--accent);
  }
  .tab button {
    border-radius: 0;
    color: var(--text-muted);
  }
  .tab.active button {
    color: var(--text);
  }
  .close {
    opacity: 0.6;
  }
  .view {
    flex: 1;
    min-height: 0;
    overflow: auto;
    position: relative;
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
