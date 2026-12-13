<script lang="ts">
  import { api, type Entity, type FieldDef, type FieldValue, type KindDef } from "../lib/api";
  import { t } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  /** Entities of one kind as a table: chosen columns, sorted by any column (plan task 1.14). */
  let { kind, rows }: { kind: KindDef; rows: Entity[] } = $props();

  // ---- Columns -------------------------------------------------------------------

  interface Column {
    id: string;
    label: string;
    field?: FieldDef;
  }
  const base: Column[] = [
    { id: "summary", label: t("inspector.summary") },
    { id: "status", label: t("inspector.status") },
    { id: "parent", label: t("inspector.inside") },
  ];
  const all = $derived<Column[]>([
    ...base.filter((c) => (c.id !== "status" || kind.statuses.length) && (c.id !== "parent" || kind.parents.length)),
    ...kind.fields.map((f) => ({ id: `f:${f.id}`, label: f.name, field: f })),
  ]);
  const storeKey = $derived(`mantel.cols.${kind.id}`);
  function defaults(): string[] {
    const fields = kind.fields.filter((f) => f.type !== "long_text").slice(0, 3);
    return ["summary", ...(kind.statuses.length ? ["status"] : []), ...fields.map((f) => `f:${f.id}`)];
  }
  let chosen = $state<string[]>([]);
  $effect(() => {
    const saved = localStorage.getItem(storeKey);
    chosen = saved ? (JSON.parse(saved) as string[]) : defaults();
  });
  const columns = $derived(all.filter((c) => chosen.includes(c.id)));

  function toggleColumn(id: string, on: boolean) {
    chosen = on ? all.map((c) => c.id).filter((c) => c === id || chosen.includes(c)) : chosen.filter((c) => c !== id);
    localStorage.setItem(storeKey, JSON.stringify(chosen));
  }

  // ---- Values ----------------------------------------------------------------------

  let values = $state<Map<string, Map<string, unknown>>>(new Map());
  $effect(() => {
    void app.revision;
    const k = kind.id;
    api.valuesOfKind(k).then(
      (vs) => {
        if (k !== kind.id) return;
        values = latest(vs);
      },
      (e) => app.error(e),
    );
  });

  /** Per entity and field: the value that always holds, else the most recent dated one. */
  function latest(vs: FieldValue[]): Map<string, Map<string, unknown>> {
    const out = new Map<string, Map<string, { v: unknown; rank: number }>>();
    for (const fv of vs) {
      const always = fv.valid.from == null && fv.valid.to == null;
      const rank = always ? Infinity : (fv.valid.from ?? -Infinity);
      const m = out.get(fv.entity) ?? new Map();
      const cur = m.get(fv.field);
      if (!cur || rank >= cur.rank) m.set(fv.field, { v: fv.value, rank });
      out.set(fv.entity, m);
    }
    return new Map([...out].map(([e, m]) => [e, new Map([...m].map(([f, x]) => [f, x.v]))]));
  }

  function raw(e: Entity, c: Column): unknown {
    if (c.id === "summary") return e.summary;
    if (c.id === "status") return e.status;
    if (c.id === "parent") return e.parent;
    return values.get(e.id)?.get(c.field!.id);
  }

  function display(e: Entity, c: Column): string {
    const v = raw(e, c);
    if (v == null || v === "") return "";
    const name = (id: unknown) => app.entities.get(String(id))?.name ?? t("inspector.missing");
    if (c.id === "parent") return name(v);
    const ty = c.field?.type;
    if (ty && typeof ty === "object" && "entity_link" in ty) return name(v);
    if (ty && typeof ty === "object" && "entity_links" in ty) return (v as unknown[]).map(name).join(", ");
    if (Array.isArray(v)) return v.join(", ");
    if (v === true) return "✓";
    if (typeof v === "number") return v.toLocaleString();
    return String(v);
  }

  // ---- Sorting ---------------------------------------------------------------------

  let sortBy = $state("name");
  let ascending = $state(true);
  function sortOn(id: string) {
    if (sortBy === id) ascending = !ascending;
    else {
      sortBy = id;
      ascending = true;
    }
  }
  const sorted = $derived.by(() => {
    const col = columns.find((c) => c.id === sortBy);
    const key = (e: Entity): string | number => {
      if (!col) return e.name;
      const v = raw(e, col);
      return typeof v === "number" ? v : display(e, col);
    };
    const dir = ascending ? 1 : -1;
    return [...rows].sort((a, b) => {
      const ka = key(a);
      const kb = key(b);
      // Empty values go last either way.
      if (ka === "" && kb !== "") return 1;
      if (kb === "" && ka !== "") return -1;
      const c = typeof ka === "number" && typeof kb === "number" ? ka - kb : String(ka).localeCompare(String(kb), undefined, { numeric: true, sensitivity: "base" });
      return dir * (c || a.name.localeCompare(b.name));
    });
  });
</script>

<div class="table-wrap">
  <table>
    <thead>
      <tr>
        {#each [{ id: "name", label: t("inspector.name") }, ...columns] as c (c.id)}
          <th aria-sort={sortBy === c.id ? (ascending ? "ascending" : "descending") : "none"}>
            <button class="ghost" onclick={() => sortOn(c.id)}>
              {c.label}
              {#if sortBy === c.id}<Icon name={ascending ? "sort-ascending" : "sort-descending"} size={12} />{/if}
            </button>
          </th>
        {/each}
        <th class="cols">
          <details>
            <summary class="ghost icon-btn" title={t("table.columns")} aria-label={t("table.columns")}><Icon name="columns" size={14} /></summary>
            <div class="menu">
              {#each all as c (c.id)}
                <label><input type="checkbox" checked={chosen.includes(c.id)} onchange={(ev) => toggleColumn(c.id, ev.currentTarget.checked)} />{c.label}</label>
              {/each}
            </div>
          </details>
        </th>
      </tr>
    </thead>
    <tbody>
      {#each sorted as e (e.id)}
        <tr class:selected={app.selection === e.id} onclick={() => app.select(e.id)}>
          <td class="name">
            <button class="ghost" data-entity={e.id} onclick={() => app.select(e.id)}><span style:color={kind.color}><Icon name={kind.icon} size={13} /></span>{e.name}</button>
          </td>
          {#each columns as c (c.id)}
            <td class:num={typeof raw(e, c) === "number"}>{display(e, c)}</td>
          {/each}
          <td></td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .table-wrap {
    overflow: auto;
  }
  table {
    border-collapse: collapse;
    width: 100%;
    font-size: 0.95em;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--surface);
    text-align: left;
    font-weight: 600;
    border-bottom: 1px solid var(--border-strong);
    white-space: nowrap;
    padding: 0;
    z-index: 1;
  }
  th button {
    padding: 5px 8px;
    color: var(--text-muted);
    gap: 4px;
  }
  td {
    padding: 4px 8px;
    border-bottom: 1px solid var(--border);
    max-width: 320px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  td.num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  td.name {
    padding: 0;
  }
  td.name button {
    padding: 4px 8px;
    font-weight: 500;
    gap: 6px;
  }
  tr.selected td {
    background: var(--accent-soft);
  }
  tbody tr {
    cursor: default;
  }
  tbody tr:hover td {
    background: color-mix(in srgb, var(--accent-soft) 50%, transparent);
  }
  .cols {
    width: 1%;
    text-align: right;
  }
  details {
    position: relative;
  }
  summary {
    list-style: none;
    padding: 5px 8px;
    cursor: pointer;
    display: inline-flex;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  .menu {
    position: absolute;
    right: 0;
    top: 100%;
    z-index: 5;
    background: var(--surface-raised);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    padding: 6px 10px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 180px;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.3);
    font-weight: normal;
  }
  .menu label {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    color: var(--text);
    font-size: 1em;
  }
  .menu input {
    width: auto;
  }
</style>
