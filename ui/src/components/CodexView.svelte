<script lang="ts">
  import { app, MAIN_KINDS } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
  import KindView from "./KindView.svelte";

  /** The kinds without their own activity button: peoples, languages, commodities, notes… */
  const kinds = $derived(app.kinds.filter((k) => !MAIN_KINDS.includes(k.id)));
  const counts = $derived.by(() => {
    void app.revision;
    const n = new Map<string, number>();
    for (const e of app.entities.values()) n.set(e.kind, (n.get(e.kind) ?? 0) + 1);
    return n;
  });
</script>

<div class="codex">
  <nav aria-label="Kinds">
    {#each kinds as k (k.id)}
      <button class="ghost" class:active={app.codexKind === k.id} aria-current={app.codexKind === k.id} onclick={() => (app.codexKind = k.id)}>
        <span style:color={k.color}><Icon name={k.icon} size={14} /></span>
        <span class="label">{k.plural}</span>
        <span class="muted">{counts.get(k.id) ?? 0}</span>
      </button>
    {/each}
  </nav>
  <section>
    {#key app.codexKind}
      <KindView kind={app.codexKind} />
    {/key}
  </section>
</div>

<style>
  .codex {
    display: grid;
    grid-template-columns: 180px minmax(0, 1fr);
    height: 100%;
  }
  nav {
    border-right: 1px solid var(--border);
    padding: 8px 4px;
    display: flex;
    flex-direction: column;
    gap: 1px;
    overflow: auto;
  }
  nav button {
    justify-content: flex-start;
    padding: 5px 8px;
  }
  nav button.active {
    background: var(--accent-soft);
  }
  .label {
    flex: 1;
    text-align: left;
  }
  section {
    overflow: auto;
    min-width: 0;
  }
</style>
