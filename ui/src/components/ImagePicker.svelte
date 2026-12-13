<script lang="ts">
  import { thumbUrl } from "../lib/api";
  import { t } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  /**
   * Choose an image from the campaign's Library, or import a new one
   * (plan task 1.6). Shows the current image, if any, with a way to remove it.
   */
  let {
    id,
    value,
    onchange,
    label,
  }: {
    id?: string;
    value: string | null;
    onchange: (name: string | null) => void;
    label?: string;
  } = $props();

  let open = $state(false);
  let wrap: HTMLDivElement;

  async function toggle() {
    open = !open;
    if (open && !app.assets) await app.loadAssets();
  }

  async function importNew() {
    const [a] = await app.chooseImages();
    if (a) choose(a.name);
  }

  function choose(name: string | null) {
    open = false;
    onchange(name);
  }

  $effect(() => {
    const drop = async (e: Event) => {
      e.preventDefault();
      const [a] = await app.importImages((e as CustomEvent<{ paths: string[] }>).detail.paths.slice(0, 1));
      if (a) choose(a.name);
    };
    wrap.addEventListener("mantel-drop", drop);
    return () => wrap.removeEventListener("mantel-drop", drop);
  });

  function outside(e: PointerEvent) {
    if (open && !wrap.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window onpointerdown={outside} />

<div class="image-picker" data-drop bind:this={wrap}>
  {#if value}
    <div class="current">
      <button class="ghost thumb" {id} aria-label={label ?? t("image.change")} title={t("image.change")} onclick={toggle}>
        <img src={thumbUrl(value)} alt="" />
      </button>
      <button class="ghost icon-btn" aria-label={t("image.remove")} title={t("image.remove")} onclick={() => choose(null)}><Icon name="x" size={14} /></button>
    </div>
  {:else}
    <button class="add" {id} onclick={toggle}><Icon name="photo-plus" size={15} />{label ?? t("image.add")}</button>
  {/if}

  {#if open}
    <div class="pop" role="dialog" aria-label={t("image.choose")}>
      <button class="primary" onclick={importNew}><Icon name="upload" size={14} />{t("image.import")}</button>
      {#if app.assets?.length}
        <div class="grid" role="listbox" aria-label={t("view.library")}>
          {#each app.assets as a (a.name)}
            <button class="ghost cell" class:chosen={a.name === value} role="option" aria-selected={a.name === value} title={a.original} onclick={() => choose(a.name)}>
              <img src={thumbUrl(a.name)} alt={a.original} loading="lazy" />
            </button>
          {/each}
        </div>
      {:else if app.assets}
        <p class="muted">{t("image.none")}</p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .image-picker {
    position: relative;
  }
  .current {
    display: flex;
    align-items: flex-start;
    gap: 4px;
  }
  .thumb {
    padding: 0;
    border-radius: 6px;
    overflow: hidden;
    max-width: 100%;
  }
  .thumb img {
    display: block;
    max-width: 100%;
    max-height: 180px;
    object-fit: cover;
  }
  .add {
    gap: 6px;
  }
  .pop {
    position: absolute;
    z-index: 40;
    top: calc(100% + 4px);
    left: 0;
    width: 300px;
    max-height: 340px;
    overflow: auto;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: var(--bg-raised, #222);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 6px 20px rgb(0 0 0 / 0.45);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
  }
  .cell {
    padding: 0;
    aspect-ratio: 1;
    border-radius: 5px;
    overflow: hidden;
    border: 2px solid transparent;
  }
  .cell.chosen {
    border-color: var(--accent, #3b82c4);
  }
  .cell img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
</style>
