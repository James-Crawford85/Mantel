<script lang="ts">
  import { t } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import EntityNode from "./EntityNode.svelte";
  import Icon from "./Icon.svelte";
  import KindTable from "./KindTable.svelte";

  /** Every entity of one kind: a tree when the kind nests in itself (places in places), else a list. */
  let { kind: kindId }: { kind: string } = $props();
  let filter = $state("");
  /** Tree (nesting) or table (columns), remembered per kind. */
  let mode = $state<"tree" | "table">("tree");
  $effect(() => {
    mode = localStorage.getItem(`mantel.mode.${kindId}`) === "table" ? "table" : "tree";
  });
  function setMode(m: "tree" | "table") {
    mode = m;
    localStorage.setItem(`mantel.mode.${kindId}`, m);
  }

  const kind = $derived(app.kind(kindId));
  const all = $derived.by(() => {
    void app.revision;
    return [...app.entities.values()]
      .filter((e) => e.kind === kindId)
      .sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" }));
  });
  /** Top of the tree: entities not inside another of the same kind. */
  const roots = $derived(all.filter((e) => !e.parent || app.entities.get(e.parent)?.kind !== kindId));
  const matches = $derived.by(() => {
    const words = filter.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return null;
    return all.filter((e) => {
      const text = [e.name, ...e.aliases, e.summary].join(" ").toLowerCase();
      return words.every((w) => text.includes(w));
    });
  });
</script>

{#if kind}
  <div class="kind-view">
    <div class="toolbar">
      <button onclick={() => app.create(kindId)}><Icon name="plus" size={14} />{t("entity.new", { kind: kind.name.toLowerCase() })}</button>
      {#if all.length}
        <input class="filter" type="search" bind:value={filter} placeholder={t("entity.filter", { plural: kind.plural.toLowerCase() })} aria-label={t("entity.filter", { plural: kind.plural.toLowerCase() })} />
        <span class="muted count">{matches ? `${matches.length} / ${all.length}` : all.length}</span>
        <span class="grow"></span>
        <div class="modes" role="group" aria-label={t("table.mode")}>
          <button class="ghost icon-btn" class:on={mode === "tree"} aria-pressed={mode === "tree"} title={t("table.tree")} aria-label={t("table.tree")} onclick={() => setMode("tree")}><Icon name="list-details" size={15} /></button>
          <button class="ghost icon-btn" class:on={mode === "table"} aria-pressed={mode === "table"} title={t("table.table")} aria-label={t("table.table")} onclick={() => setMode("table")}><Icon name="table" size={15} /></button>
        </div>
      {/if}
    </div>
    {#if all.length === 0}
      <div class="empty">
        <span style:color={kind.color}><Icon name={kind.icon} size={36} /></span>
        {#if kindId === "place"}
          <h2>{t("places.emptyTitle")}</h2>
          <p>{t("places.emptyBody")}</p>
        {:else}
          <h2>{t("entity.emptyTitle", { plural: kind.plural.toLowerCase() })}</h2>
        {/if}
        <button class="primary" onclick={() => app.create(kindId)}><Icon name="plus" size={14} />{t("entity.new", { kind: kind.name.toLowerCase() })}</button>
      </div>
    {:else if mode === "table"}
      <KindTable {kind} rows={matches ?? all} />
    {:else if matches}
      <ul class="tree" role="tree" aria-label={kind.plural}>
        {#each matches as e (e.id)}
          <EntityNode entity={e} depth={0} />
        {:else}
          <li class="muted none">{t("cmd.noResults")}</li>
        {/each}
      </ul>
    {:else}
      <ul class="tree" role="tree" aria-label={kind.plural}>
        {#each roots as e (e.id)}
          <EntityNode entity={e} depth={0} />
        {/each}
      </ul>
    {/if}
  </div>
{/if}

<style>
  .kind-view {
    padding: 8px;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }
  .filter {
    max-width: 260px;
  }
  .grow {
    flex: 1;
  }
  .modes .on {
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .count {
    font-size: 0.9em;
  }
  .tree {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .none {
    padding: 8px;
  }
</style>
