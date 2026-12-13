<script lang="ts">
  import { t } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  const trail = $derived(app.ancestry(app.selection));
</script>

<header class="title">
  <nav class="crumbs" aria-label="Breadcrumb">
    <button class="ghost campaign" onclick={() => app.select(null)}>{app.campaign?.info.name}</button>
    {#each trail as e (e.id)}
      <Icon name="chevron-right" size={12} />
      <button class="ghost" aria-current={e.id === app.selection ? "page" : undefined} onclick={() => app.select(e.id)}>{e.name}</button>
    {/each}
  </nav>

  <button class="search" onclick={() => (app.paletteOpen = true)}>
    <Icon name="search" size={14} />
    <span>{t("title.search")}</span>
    <kbd>Ctrl K</kbd>
  </button>

  <div class="right">
    <button
      class="ghost icon-btn"
      title={app.campaign?.undo ? t("cmd.undoWhat", { label: app.campaign.undo }) : t("cmd.nothingToUndo")}
      aria-label={t("cmd.undo")}
      disabled={!app.campaign?.undo}
      onclick={() => app.undo()}><Icon name="arrow-back-up" /></button
    >
    <button
      class="ghost icon-btn"
      title={app.campaign?.redo ? t("cmd.redoWhat", { label: app.campaign.redo }) : t("cmd.nothingToRedo")}
      aria-label={t("cmd.redo")}
      disabled={!app.campaign?.redo}
      onclick={() => app.redo()}><Icon name="arrow-forward-up" /></button
    >
    <span class="link-status" title={t("title.notLinked")}><Icon name="flame" size={14} />{t("title.notLinked")}</span>
  </div>
</header>

<style>
  .title {
    display: grid;
    grid-template-columns: 1fr minmax(220px, 360px) 1fr;
    align-items: center;
    gap: 12px;
    padding: 0 8px;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
  }
  .crumbs {
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
    overflow: hidden;
    color: var(--text-muted);
  }
  .crumbs button {
    padding: 2px 6px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .crumbs button[aria-current] {
    color: var(--text);
  }
  .campaign {
    font-weight: 600;
    color: var(--text);
  }
  .search {
    justify-content: flex-start;
    color: var(--text-muted);
    background: var(--bg);
    border-color: var(--border);
    padding: 3px 8px;
  }
  .search span {
    flex: 1;
    text-align: left;
  }
  .right {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 2px;
  }
  .right button:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .link-status {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: 8px;
    color: var(--text-muted);
    font-size: 0.92em;
  }
</style>
