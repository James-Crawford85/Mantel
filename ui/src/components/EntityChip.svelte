<script lang="ts">
  import type { Id } from "../lib/api";
  import { t } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  /** An entity's name as a button that selects it; shows "missing" for a deleted one. */
  let { id, onremove }: { id: Id; onremove?: () => void } = $props();
  const e = $derived(app.entities.get(id));
  const k = $derived(e ? app.kind(e.kind) : undefined);
</script>

<span class="chip" class:missing={!e}>
  <button class="ghost" data-entity={e ? id : undefined} onclick={() => e && app.select(id)} disabled={!e}>
    <span style:color={k?.color}><Icon name={k?.icon ?? "unlink"} size={12} /></span>
    {e?.name ?? t("inspector.missing")}
  </button>
  {#if onremove}
    <button class="ghost x" aria-label={t("chip.remove", { name: e?.name ?? t("inspector.missing") })} onclick={onremove}>
      <Icon name="x" size={11} />
    </button>
  {/if}
</span>

<style>
  .chip {
    display: inline-flex;
    align-items: center;
    max-width: 100%;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--surface-raised);
    font-size: 0.92em;
  }
  .chip button {
    padding: 1px 8px;
    border-radius: 999px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chip .x {
    padding: 1px 5px 1px 0;
    color: var(--text-muted);
  }
  .missing {
    border-style: dashed;
    color: var(--text-muted);
  }
</style>
