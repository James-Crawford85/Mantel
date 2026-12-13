<script lang="ts">
  import { ask } from "@tauri-apps/plugin-dialog";
  import { api, type HistoryEntry, type SnapshotInfo } from "../lib/api";
  import { t, when } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  let entries = $state<HistoryEntry[]>([]);
  let snaps = $state<SnapshotInfo[]>([]);
  let label = $state("");

  async function load() {
    [entries, snaps] = await Promise.all([api.history(200), api.snapshots()]);
  }
  $effect(() => {
    void app.revision;
    void load();
  });

  async function snapshotNow(e: SubmitEvent) {
    e.preventDefault();
    try {
      await api.snapshot(label);
      label = "";
      app.toast(t("history.snapshotMade"));
      await load();
    } catch (err) {
      app.error(err);
    }
  }

  async function restore(s: SnapshotInfo) {
    const ok = await ask(t("history.restoreAsk", { label: s.label, date: when(s.created) }), { kind: "warning" });
    if (!ok) return;
    try {
      app.campaign = await api.restoreSnapshot(s.name);
      await app.reload();
      app.toast(t("history.restored", { label: s.label }));
    } catch (err) {
      app.error(err);
    }
  }
</script>

<div class="history">
  <section>
    <div class="bar">
      <h2>{t("history.title")}</h2>
      <button disabled={!app.campaign?.undo} onclick={() => app.undo()}><Icon name="arrow-back-up" size={14} />{t("cmd.undo")}</button>
      <button disabled={!app.campaign?.redo} onclick={() => app.redo()}><Icon name="arrow-forward-up" size={14} />{t("cmd.redo")}</button>
    </div>
    {#if entries.length === 0}
      <p class="muted">{t("history.empty")}</p>
    {:else}
      <ol>
        {#each entries as h (h.seq)}
          <li class:undone={h.undone}>
            <span>{h.label}</span>
            <span class="muted">{h.undone ? t("history.undone") + " · " : ""}{when(h.at)}</span>
          </li>
        {/each}
      </ol>
    {/if}
  </section>

  <section>
    <h2>{t("history.snapshots")}</h2>
    <form class="bar" onsubmit={snapshotNow}>
      <input bind:value={label} placeholder={t("history.snapshotLabel")} aria-label={t("history.snapshotLabel")} />
      <button type="submit"><Icon name="camera" size={14} />{t("history.snapshotNow")}</button>
    </form>
    <ol>
      {#each snaps as s (s.name)}
        <li>
          <span>{s.label}{#if s.auto}<span class="muted"> · {t("history.auto")}</span>{/if}</span>
          <span class="muted">{when(s.created)}</span>
          <button class="ghost" onclick={() => restore(s)}>{t("history.restore")}</button>
        </li>
      {/each}
    </ol>
  </section>
</div>

<style>
  .history {
    padding: 12px 16px;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 24px;
    align-items: start;
  }
  h2 {
    font-size: 1.05em;
    flex: 1;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 8px;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 6px;
    border-bottom: 1px solid var(--border);
  }
  li > span:first-child {
    flex: 1;
  }
  li.undone {
    opacity: 0.55;
    text-decoration: line-through;
  }
</style>
