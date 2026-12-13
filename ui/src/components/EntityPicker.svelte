<script lang="ts" module>
  import type { Entity, Id } from "../lib/api";

  /** What the user picked: an existing entity, or a new one to create along with the change. */
  export type Pick = { id: Id } | { create: Entity };
</script>

<script lang="ts">
  import { newEntity } from "../lib/api";
  import { t } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  let {
    id,
    kinds,
    exclude = [],
    placeholder,
    onpick,
    autofocus = false,
  }: {
    id?: string;
    /** Kinds that may be picked; empty or `*` for any. The first is used for new entities. */
    kinds: string[];
    exclude?: Id[];
    placeholder?: string;
    onpick: (p: Pick) => void;
    autofocus?: boolean;
  } = $props();

  let query = $state("");
  let open = $state(false);
  let index = $state(0);
  let input = $state<HTMLInputElement | null>(null);
  const listId = `picker-${Math.random().toString(36).slice(2, 8)}`;

  const any = $derived(kinds.length === 0 || kinds.includes("*"));
  /** Kinds offered for "New …": the named ones (`["place", "*"]` picks anything, creates places). */
  const creatable = $derived(kinds.filter((k) => k !== "*" && app.kind(k)));

  const options = $derived.by(() => {
    void app.revision;
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    const out: Entity[] = [];
    for (const e of app.entities.values()) {
      if (!any && !kinds.includes(e.kind)) continue;
      if (exclude.includes(e.id)) continue;
      const text = [e.name, ...e.aliases].join(" ").toLowerCase();
      if (words.every((w) => text.includes(w))) out.push(e);
    }
    const q = query.trim().toLowerCase();
    // Names that start with the query first, then alphabetical.
    out.sort((a, b) => {
      const sa = a.name.toLowerCase().startsWith(q) ? 0 : 1;
      const sb = b.name.toLowerCase().startsWith(q) ? 0 : 1;
      return sa - sb || a.name.localeCompare(b.name, undefined, { sensitivity: "base" });
    });
    return out.slice(0, 40);
  });

  /** Offer to create "query" when no entity has exactly that name. */
  const offers = $derived.by(() => {
    const name = query.trim();
    if (!name || options.some((e) => e.name.toLowerCase() === name.toLowerCase())) return [];
    return creatable.map((k) => ({ kind: k, name }));
  });
  const total = $derived(options.length + offers.length);

  $effect(() => {
    void query;
    index = 0;
  });

  $effect(() => {
    if (autofocus) input?.focus();
  });

  function choose(i: number) {
    if (i < options.length) {
      onpick({ id: options[i]!.id });
    } else {
      const o = offers[i - options.length];
      if (!o) return;
      onpick({ create: newEntity(o.kind, o.name) });
    }
    query = "";
    open = false;
  }

  function key(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      open = true;
      index = Math.min(total - 1, index + 1);
      e.preventDefault();
    } else if (e.key === "ArrowUp") {
      index = Math.max(0, index - 1);
      e.preventDefault();
    } else if (e.key === "Enter") {
      if (open && total) choose(index);
      e.preventDefault();
    } else if (e.key === "Escape") {
      if (open) {
        open = false;
        e.stopPropagation();
      }
    } else {
      open = true;
    }
  }
</script>

<div class="picker">
  <input
    {id}
    bind:this={input}
    bind:value={query}
    placeholder={placeholder ?? t("picker.placeholder")}
    role="combobox"
    aria-expanded={open}
    aria-controls={listId}
    aria-autocomplete="list"
    aria-activedescendant={open ? `${listId}-${index}` : undefined}
    onfocus={() => (open = true)}
    onblur={() => setTimeout(() => (open = false), 150)}
    onkeydown={key}
  />
  {#if open && (total || query.trim())}
    <ul id={listId} role="listbox">
      {#each options as e, i (e.id)}
        {@const k = app.kind(e.kind)}
        <li id="{listId}-{i}" role="option" aria-selected={i === index} class:active={i === index}>
          <button class="ghost" tabindex="-1" onmousedown={(ev) => ev.preventDefault()} onclick={() => choose(i)} onmouseenter={() => (index = i)}>
            <span style:color={k?.color}><Icon name={k?.icon ?? "note"} size={13} /></span>
            <span class="label">{e.name}</span>
            {#if any || kinds.length > 1}<span class="muted">{k?.name}</span>{/if}
          </button>
        </li>
      {/each}
      {#each offers as o, j (o.kind)}
        {@const i = options.length + j}
        <li id="{listId}-{i}" role="option" aria-selected={i === index} class:active={i === index}>
          <button class="ghost" tabindex="-1" onmousedown={(ev) => ev.preventDefault()} onclick={() => choose(i)} onmouseenter={() => (index = i)}>
            <Icon name="plus" size={13} />
            <span class="label">{t("picker.create", { name: o.name, kind: app.kind(o.kind)?.name.toLowerCase() ?? o.kind })}</span>
          </button>
        </li>
      {/each}
      {#if !total}<li class="muted none">{t("cmd.noResults")}</li>{/if}
    </ul>
  {/if}
</div>

<style>
  .picker {
    position: relative;
  }
  ul {
    position: absolute;
    z-index: 20;
    left: 0;
    right: 0;
    top: calc(100% + 2px);
    max-height: 240px;
    overflow: auto;
    list-style: none;
    margin: 0;
    padding: 3px;
    background: var(--surface-raised);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.3);
  }
  li button {
    width: 100%;
    justify-content: flex-start;
    padding: 4px 6px;
  }
  li.active button {
    background: var(--accent-soft);
  }
  .label {
    flex: 1;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .none {
    padding: 6px;
  }
</style>
