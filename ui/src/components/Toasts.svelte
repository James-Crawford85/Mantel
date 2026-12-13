<script lang="ts">
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each app.toasts as toast (toast.id)}
    <div class="toast" class:error={toast.kind === "error"} role={toast.kind === "error" ? "alert" : "status"}>
      <span class="text">{toast.text}</span>
      {#if toast.action}
        <button class="link" onclick={() => { toast.action?.run(); app.dismiss(toast.id); }}>{toast.action.label}</button>
      {/if}
      <button class="ghost icon-btn" aria-label="Dismiss" onclick={() => app.dismiss(toast.id)}><Icon name="x" size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    bottom: 40px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    gap: 6px;
    z-index: 50;
    pointer-events: none;
  }
  .toast {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 6px 6px 12px;
    background: var(--surface-raised);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: 0 6px 20px rgb(0 0 0 / 0.3);
    min-width: 260px;
  }
  .toast.error {
    border-color: var(--danger);
  }
  .text {
    flex: 1;
  }
</style>
