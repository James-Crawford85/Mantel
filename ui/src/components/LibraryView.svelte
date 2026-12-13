<script lang="ts">
  import { onMount } from "svelte";
  import { thumbUrl, type Asset } from "../lib/api";
  import { t } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  /** Every image in the campaign (plan task 1.6), and what uses each one. */

  let chosen = $state<string | null>(null);
  let root: HTMLDivElement;
  let filter = $state("");

  onMount(() => {
    void app.loadAssets();
    const drop = async (e: Event) => {
      e.preventDefault();
      const added = await app.importImages((e as CustomEvent<{ paths: string[] }>).detail.paths);
      if (added.length) {
        app.toast(t("library.imported", { count: added.length }));
        chosen = added[0]!.name;
      }
    };
    root.addEventListener("mantel-drop", drop);
    return () => root.removeEventListener("mantel-drop", drop);
  });

  const shown = $derived((app.assets ?? []).filter((a) => a.original.toLowerCase().includes(filter.toLowerCase())));
  const asset = $derived(app.assets?.find((a) => a.name === chosen) ?? null);

  /** Entities and maps that use an image (as their picture, in text, or as a map). */
  function usedBy(a: Asset) {
    void app.revision;
    const ents = [...app.entities.values()].filter((e) => e.image === a.name || e.body.includes(`asset:${a.name})`));
    const maps = [...app.maps.values()].filter((m) => m.image === a.name);
    return { ents, maps };
  }

  function size(n: number) {
    return n > 1 << 20 ? `${(n / (1 << 20)).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`;
  }

  async function importMore() {
    const added = await app.chooseImages(true);
    if (added.length) {
      app.toast(t("library.imported", { count: added.length }));
      chosen = added[0]!.name;
    }
  }
</script>

<div class="library" data-drop bind:this={root}>
  <div class="top">
    <input type="search" placeholder={t("library.filter")} aria-label={t("library.filter")} bind:value={filter} />
    <span class="muted">{app.assets?.length ?? 0}</span>
    <span class="grow"></span>
    <button class="primary" onclick={importMore}><Icon name="upload" size={14} />{t("library.import")}</button>
  </div>

  {#if app.assets && app.assets.length === 0}
    <div class="empty muted">
      <Icon name="photo" size={36} />
      <p>{t("library.empty")}</p>
    </div>
  {:else}
    <div class="body">
      <div class="grid" role="listbox" aria-label={t("view.library")}>
        {#each shown as a (a.name)}
          <button class="ghost cell" class:chosen={a.name === chosen} role="option" aria-selected={a.name === chosen} onclick={() => (chosen = a.name)}>
            <img src={thumbUrl(a.name)} alt="" loading="lazy" />
            <span class="name">{a.original}</span>
          </button>
        {/each}
      </div>
      {#if asset}
        {@const use = usedBy(asset)}
        <aside class="detail" aria-label={asset.original}>
          <img src={thumbUrl(asset.name)} alt="" />
          <strong>{asset.original}</strong>
          <span class="muted">{size(asset.size)} · {new Date(asset.created).toLocaleDateString()}</span>
          <h3>{t("library.used")}</h3>
          {#if use.ents.length + use.maps.length === 0}<p class="muted">{t("library.unused")}</p>{/if}
          {#each use.maps as m (m.id)}
            <button class="ghost row" onclick={() => app.showOnMap({ map: m.id })}><Icon name="map" size={14} />{m.name}</button>
          {/each}
          {#each use.ents as e (e.id)}
            <button class="ghost row" data-entity={e.id} onclick={() => app.select(e.id)}><Icon name={app.kind(e.kind)?.icon ?? "note"} size={14} />{e.name}</button>
          {/each}
        </aside>
      {/if}
    </div>
  {/if}
</div>

<style>
  .library {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .top {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border);
  }
  .grow {
    flex: 1;
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .grid {
    flex: 1;
    overflow: auto;
    padding: 10px;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    grid-auto-rows: 170px;
    gap: 10px;
    align-content: start;
  }
  .cell {
    display: flex;
    flex-direction: column;
    padding: 4px;
    gap: 4px;
    border: 2px solid transparent;
    border-radius: 8px;
    overflow: hidden;
  }
  .cell.chosen {
    border-color: var(--accent, #3b82c4);
  }
  .cell img {
    flex: 1;
    min-height: 0;
    width: 100%;
    object-fit: cover;
    border-radius: 5px;
    background: var(--bg-sunken, #151413);
  }
  .name {
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .detail {
    width: 240px;
    border-left: 1px solid var(--border);
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow: auto;
  }
  .detail img {
    width: 100%;
    border-radius: 6px;
  }
  .detail h3 {
    font-size: 0.92em;
    color: var(--text-muted);
    margin: 8px 0 0;
  }
  .row {
    justify-content: flex-start;
    gap: 6px;
  }
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 8px;
    padding: 24px;
  }
  .empty p {
    max-width: 420px;
  }
</style>
