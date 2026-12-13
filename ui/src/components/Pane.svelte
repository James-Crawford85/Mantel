<script lang="ts">
  import { t } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import AtlasView from "./AtlasView.svelte";
  import CodexView from "./CodexView.svelte";
  import HistoryView from "./HistoryView.svelte";
  import Icon from "./Icon.svelte";
  import KindView from "./KindView.svelte";
  import LibraryView from "./LibraryView.svelte";

  /** One pane of the main area: its tabs and the view in front (plan task 1.15). */
  let { index }: { index: number } = $props();

  const pane = $derived(app.panes[index]);
  const focused = $derived(app.focusedPane === index);
  const canClose = $derived((pane?.views.length ?? 0) > 1 || (index > 0 && app.panes.length > 1));
</script>

{#if pane}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <section class="pane" class:focused={focused && app.panes.length > 1} onpointerdowncapture={() => (app.focusedPane = index)} onfocusin={() => (app.focusedPane = index)}>
    {#if !app.popout}
      <div class="tabs" role="tablist">
        {#each pane.views as v (v)}
          <div class="tab" class:active={pane.active === v}>
            <button class="ghost" role="tab" aria-selected={pane.active === v} onclick={() => (pane.active = v)}>
              <Icon name={app.viewInfo(v).icon} size={14} />{app.viewInfo(v).label}
            </button>
            {#if canClose}
              <button class="ghost icon-btn close" aria-label={t("pane.close", { name: app.viewInfo(v).label })} title={t("pane.close", { name: app.viewInfo(v).label })} onclick={() => app.closeView(v, index)}>
                <Icon name="x" size={12} />
              </button>
            {/if}
          </div>
        {/each}
        <span class="grow"></span>
        <button class="ghost icon-btn" title={t(index === 0 ? "pane.split" : "pane.moveBack")} aria-label={t(index === 0 ? "pane.split" : "pane.moveBack")} onclick={() => app.splitView(pane.active, index)}>
          <Icon name={index === 0 ? "layout-columns" : "arrow-left"} size={14} />
        </button>
        <button class="ghost icon-btn" title={t("pane.popOut")} aria-label={t("pane.popOut")} onclick={() => app.popOut(pane.active)}>
          <Icon name="external-link" size={14} />
        </button>
        {#if index > 0}
          <button class="ghost icon-btn" title={t("pane.closeSplit")} aria-label={t("pane.closeSplit")} onclick={() => app.closeSplit(index)}>
            <Icon name="x" size={14} />
          </button>
        {/if}
      </div>
    {/if}
    <div class="view" role="tabpanel">
      {#if pane.active === "atlas"}
        <AtlasView />
      {:else if pane.active === "history"}
        <HistoryView />
      {:else if pane.active === "codex"}
        <CodexView />
      {:else if pane.active === "library"}
        <LibraryView />
      {:else}
        {#key pane.active}
          <KindView kind={pane.active.slice(5)} />
        {/key}
      {/if}
    </div>
  </section>
{/if}

<style>
  .pane {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    flex: 1;
    border-top: 2px solid transparent;
  }
  .pane.focused {
    border-top-color: var(--accent);
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: 1px;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
    padding: 0 4px;
    flex-shrink: 0;
    overflow-x: auto;
  }
  .grow {
    flex: 1;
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
    white-space: nowrap;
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
</style>
