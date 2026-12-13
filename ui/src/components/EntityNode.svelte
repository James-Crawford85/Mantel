<script lang="ts">
  import type { Entity } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
  import Self from "./EntityNode.svelte";

  /** One entity in a tree, with its children of the same kind below it. */
  let { entity, depth }: { entity: Entity; depth: number } = $props();
  let open = $state(true);

  const kind = $derived(app.kind(entity.kind));
  const kids = $derived.by(() => {
    void app.revision;
    return app.children(entity.id, entity.kind);
  });
  /** The parent, when it's of another kind (a note on a character). */
  const holder = $derived.by(() => {
    const p = entity.parent ? app.entities.get(entity.parent) : undefined;
    return depth === 0 && p && p.kind !== entity.kind ? p : undefined;
  });
</script>

<li role="treeitem" aria-selected={app.selection === entity.id} aria-expanded={kids.length ? open : undefined}>
  <div class="row" class:selected={app.selection === entity.id} style:padding-left="{depth * 16 + 4}px">
    {#if kids.length}
      <button class="ghost icon-btn twisty" aria-label={open ? "Collapse" : "Expand"} onclick={() => (open = !open)}>
        <Icon name={open ? "chevron-down" : "chevron-right"} size={12} />
      </button>
    {:else}
      <span class="twisty-space"></span>
    {/if}
    <button
      class="ghost name"
      data-entity={entity.id}
      onclick={() => app.select(entity.id)}
      ondblclick={() => {
        app.select(entity.id);
        app.inspectorOpen = true;
        app.focusName++;
      }}
    >
      <span class="icon" style:color={kind?.color}><Icon name={kind?.icon ?? "note"} size={14} /></span>
      <span class="label">{entity.name}</span>
      {#if holder}<span class="muted summary">· {holder.name}</span>{/if}
      {#if entity.summary}<span class="muted summary">{entity.summary}</span>{/if}
      {#if entity.status}<span class="muted status">{entity.status}</span>{/if}
    </button>
  </div>
  {#if open && kids.length}
    <ul role="group">
      {#each kids as k (k.id)}
        <Self entity={k} depth={depth + 1} />
      {/each}
    </ul>
  {/if}
</li>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .row {
    display: flex;
    align-items: center;
    border-radius: var(--radius);
  }
  .row.selected {
    background: var(--accent-soft);
  }
  .twisty,
  .twisty-space {
    width: 22px;
    flex-shrink: 0;
  }
  .name {
    flex: 1;
    min-width: 0;
    justify-content: flex-start;
    padding: 3px 6px;
  }
  .icon {
    display: inline-flex;
  }
  .label {
    font-weight: 500;
    white-space: nowrap;
  }
  .summary {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .status {
    margin-left: auto;
    font-size: 0.85em;
    white-space: nowrap;
  }
</style>
