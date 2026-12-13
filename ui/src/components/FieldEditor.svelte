<script lang="ts">
  import type { Entity, FieldDef } from "../lib/api";
  import { t } from "../lib/i18n";
  import EntityChip from "./EntityChip.svelte";
  import EntityPicker, { type Pick } from "./EntityPicker.svelte";
  import ImagePicker from "./ImagePicker.svelte";

  /**
   * Edits one field value. `onchange` gets the new value (null to clear) and,
   * when the user linked to an entity that doesn't exist yet, that entity to
   * create in the same step.
   */
  let {
    id,
    field,
    value,
    onchange,
  }: { id: string; field: FieldDef; value: unknown; onchange: (v: unknown, create?: Entity) => void } = $props();

  const type = $derived(field.type);
  const simple = $derived(typeof type === "string" ? type : null);
  let draft = $state("");
  $effect(() => {
    draft = value == null ? "" : String(value);
  });

  function commitText() {
    const v = draft.trim();
    if (v !== (value == null ? "" : String(value))) onchange(v || null);
  }

  function commitNumber() {
    if (draft.trim() === "") {
      if (value != null) onchange(null);
      return;
    }
    const n = Number(draft.replace(/[,\s]/g, ""));
    if (Number.isFinite(n) && n !== value) onchange(n);
    else draft = value == null ? "" : String(value);
  }

  function enter(e: KeyboardEvent) {
    if (e.key === "Enter" && !(e.currentTarget instanceof HTMLTextAreaElement)) (e.currentTarget as HTMLElement).blur();
  }

  const one = $derived(typeof type === "object" && "entity_link" in type ? type.entity_link.kinds : null);
  const many = $derived(typeof type === "object" && "entity_links" in type ? type.entity_links.kinds : null);
  const list = $derived(Array.isArray(value) ? (value as string[]) : []);

  function pickOne(p: Pick) {
    if ("id" in p) onchange(p.id);
    else onchange(p.create.id, p.create);
  }

  function pickMany(p: Pick) {
    const nid = "id" in p ? p.id : p.create.id;
    if (list.includes(nid)) return;
    onchange([...list, nid], "create" in p ? p.create : undefined);
  }

  function toggle(option: string, on: boolean) {
    const cur = Array.isArray(value) ? (value as string[]) : [];
    const next = on ? [...cur, option] : cur.filter((o) => o !== option);
    onchange(next.length ? next : null);
  }
</script>

{#if simple === "image"}
  <ImagePicker {id} value={typeof value === "string" ? value : null} onchange={(v) => onchange(v)} />
{:else if simple === "text"}
  <input {id} bind:value={draft} onblur={commitText} onkeydown={enter} />
{:else if simple === "long_text"}
  <textarea {id} rows="3" bind:value={draft} onblur={commitText}></textarea>
{:else if simple === "number"}
  <input {id} inputmode="decimal" bind:value={draft} onblur={commitNumber} onkeydown={enter} />
{:else if simple === "date"}
  <input {id} inputmode="numeric" bind:value={draft} onblur={commitNumber} onkeydown={enter} placeholder={t("field.datePlaceholder")} />
{:else if simple === "checkbox"}
  <input {id} type="checkbox" class="check" checked={value === true} onchange={(e) => onchange(e.currentTarget.checked || null)} />
{:else if typeof type === "object" && "choice" in type}
  <select {id} value={value ?? ""} onchange={(e) => onchange(e.currentTarget.value || null)}>
    <option value="">{t("inspector.none")}</option>
    {#each type.choice.options as o (o)}
      <option value={o}>{o}</option>
    {/each}
  </select>
{:else if typeof type === "object" && "multi_choice" in type}
  <div class="options" {id}>
    {#each type.multi_choice.options as o (o)}
      <label class="option"><input type="checkbox" checked={list.includes(o)} onchange={(e) => toggle(o, e.currentTarget.checked)} />{o}</label>
    {/each}
  </div>
{:else if one}
  {#if typeof value === "string"}
    <div class="chips"><EntityChip id={value} onremove={() => onchange(null)} /></div>
  {:else}
    <EntityPicker {id} kinds={one} onpick={pickOne} />
  {/if}
{:else if many}
  {#if list.length}
    <div class="chips">
      {#each list as v (v)}
        <EntityChip id={v} onremove={() => onchange(list.length > 1 ? list.filter((x) => x !== v) : null)} />
      {/each}
    </div>
  {/if}
  <EntityPicker {id} kinds={many} exclude={list} placeholder={t("picker.add")} onpick={pickMany} />
{:else}
  <input {id} value={value == null ? "" : JSON.stringify(value)} disabled />
{/if}

<style>
  .check {
    width: auto;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-bottom: 4px;
  }
  .options {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
  }
  .option {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin: 0;
    font-size: 1em;
    color: var(--text);
  }
  .option input {
    width: auto;
  }
</style>
