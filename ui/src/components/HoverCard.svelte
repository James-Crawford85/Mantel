<script lang="ts">
  import { onMount } from "svelte";
  import { assetUrl, type Id } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  /**
   * A preview of an entity when the pointer rests on anything marked
   * `data-entity="<id>"` (links in text, chips, list rows) (plan task 1.4).
   */

  let shown = $state<{ id: Id; x: number; y: number; below: boolean } | null>(null);
  let timer = 0;
  let over: Element | null = null;

  onMount(() => {
    const enter = (e: MouseEvent) => {
      const el = (e.target as Element | null)?.closest?.("[data-entity]") ?? null;
      if (el === over) return;
      over = el;
      clearTimeout(timer);
      if (!el) {
        timer = window.setTimeout(() => (shown = null), 120);
        return;
      }
      const id = el.getAttribute("data-entity");
      if (!id || !app.entities.has(id)) return;
      timer = window.setTimeout(() => {
        const r = el.getBoundingClientRect();
        const below = r.bottom + 160 < window.innerHeight;
        shown = { id, x: Math.min(r.left, window.innerWidth - 300), y: below ? r.bottom + 6 : r.top - 6, below };
      }, 450);
    };
    const hide = () => {
      clearTimeout(timer);
      over = null;
      shown = null;
    };
    document.addEventListener("mouseover", enter);
    document.addEventListener("pointerdown", hide, true);
    document.addEventListener("keydown", hide, true);
    window.addEventListener("blur", hide);
    return () => {
      document.removeEventListener("mouseover", enter);
      document.removeEventListener("pointerdown", hide, true);
      document.removeEventListener("keydown", hide, true);
      window.removeEventListener("blur", hide);
    };
  });

  const e = $derived(shown ? app.entities.get(shown.id) : undefined);
  const k = $derived(e ? app.kind(e.kind) : undefined);
  const path = $derived(e ? app.ancestry(e.id).slice(0, -1).map((a) => a.name) : []);
</script>

{#if shown && e}
  <div
    class="card"
    role="tooltip"
    style:left="{shown.x}px"
    style:top={shown.below ? `${shown.y}px` : undefined}
    style:bottom={shown.below ? undefined : `${window.innerHeight - shown.y}px`}
  >
    {#if e.image}<img src={assetUrl(e.image)} alt="" />{/if}
    <div class="kind" style:color={k?.color}><Icon name={k?.icon ?? "note"} size={13} />{k?.name}{#if e.status}<span class="status">· {e.status}</span>{/if}</div>
    <strong>{e.name}</strong>
    {#if path.length}<div class="path">{path.join(" › ")}</div>{/if}
    {#if e.summary}<p>{e.summary}</p>{/if}
  </div>
{/if}

<style>
  .card {
    position: fixed;
    z-index: 100;
    pointer-events: none;
    width: max-content;
    max-width: 290px;
    padding: 8px 10px;
    background: var(--bg-raised, #222);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.4);
    font-size: 13px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  img {
    width: 100%;
    max-height: 140px;
    object-fit: cover;
    border-radius: 5px;
    margin-bottom: 4px;
  }
  .kind {
    display: flex;
    gap: 5px;
    align-items: center;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .status {
    color: var(--text-muted);
    text-transform: none;
    font-weight: 400;
  }
  .path {
    color: var(--text-muted);
    font-size: 12px;
  }
  p {
    margin: 4px 0 0;
  }
</style>
