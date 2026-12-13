<script lang="ts">
  import { api, type Command, type EntityBundle, type Link, type LinkTypeDef, type Reference } from "../lib/api";
  import { t } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import EntityChip from "./EntityChip.svelte";
  import EntityPicker, { type Pick } from "./EntityPicker.svelte";
  import Icon from "./Icon.svelte";

  /** Links to and from an entity, read from its side, plus what refers to it (design §6). */
  let { bundle }: { bundle: EntityBundle } = $props();

  const self = $derived(bundle.entity);
  const fits = (list: string[], kind: string) => list.includes("*") || list.includes(kind);

  interface Row {
    link: Link;
    type: LinkTypeDef | undefined;
    other: string;
    phrase: string;
  }

  const rows = $derived.by<Row[]>(() =>
    bundle.links
      .filter((l) => app.linkType(l.type)?.system !== true)
      .map((link) => {
        const type = app.linkType(link.type);
        const out = link.from === self.id;
        return { link, type, other: out ? link.to : link.from, phrase: (out ? type?.name : type?.inverse) ?? link.type };
      }),
  );
  const groups = $derived.by(() => {
    const m = new Map<string, Row[]>();
    for (const r of rows) m.set(r.phrase, [...(m.get(r.phrase) ?? []), r]);
    return [...m.entries()].sort(([a], [b]) => a.localeCompare(b));
  });
  const mentionedIn = $derived(bundle.links.filter((l) => l.type === "mentions" && l.to === self.id).map((l) => l.from));

  // ---- Adding ------------------------------------------------------------------

  interface Option {
    key: string;
    type: LinkTypeDef;
    /** "out": this entity is `from`; "in": it is `to`. */
    dir: "out" | "in";
    label: string;
    otherKinds: string[];
  }
  const options = $derived.by<Option[]>(() => {
    const out: Option[] = [];
    for (const lt of app.linkTypes) {
      if (lt.system) continue;
      if (fits(lt.from, self.kind)) out.push({ key: `${lt.id}:out`, type: lt, dir: "out", label: lt.name, otherKinds: lt.to });
      else if (lt.symmetric && fits(lt.to, self.kind))
        out.push({ key: `${lt.id}:out`, type: lt, dir: "out", label: lt.name, otherKinds: lt.from });
      if (!lt.symmetric && fits(lt.to, self.kind))
        out.push({ key: `${lt.id}:in`, type: lt, dir: "in", label: lt.inverse, otherKinds: lt.from });
    }
    return out.sort((a, b) => (a.type.id === "related_to" ? 1 : b.type.id === "related_to" ? -1 : a.label.localeCompare(b.label)));
  });

  let adding = $state(false);
  let chosen = $state("");
  const option = $derived(options.find((o) => o.key === chosen));

  function startAdding() {
    adding = true;
    chosen ||= options[0]?.key ?? "";
  }

  async function add(p: Pick) {
    const o = option;
    if (!o) return;
    const other = "id" in p ? p.id : p.create.id;
    const link: Link = {
      id: crypto.randomUUID(),
      from: o.dir === "out" ? self.id : other,
      to: o.dir === "out" ? other : self.id,
      type: o.type.id,
      strength: null,
      valid: {},
      visibility: { level: "gm_only" },
      note: "",
    };
    const otherName = "id" in p ? (app.entities.get(p.id)?.name ?? "") : p.create.name;
    const label = t("label.link", { a: self.name, rel: o.label, b: otherName });
    const put: Command = { cmd: "put_link", link };
    const ok = await app.run(label, "create" in p ? { cmd: "batch", commands: [{ cmd: "create_entity", entity: p.create }, put] } : put);
    if (ok) adding = false;
  }

  async function update(r: Row, patch: Partial<Link>) {
    await app.run(t("label.editLink", { rel: r.phrase, name: app.entities.get(r.other)?.name ?? "" }), {
      cmd: "put_link",
      link: { ...r.link, ...patch },
    });
  }

  function remove(r: Row) {
    void app.run(t("label.unlink", { a: self.name, rel: r.phrase, b: app.entities.get(r.other)?.name ?? "" }), { cmd: "delete_link", id: r.link.id });
  }

  function commitStrength(r: Row, text: string) {
    const v = text.trim() === "" ? null : Number(text);
    if (v !== null && !Number.isFinite(v)) return;
    if (v !== r.link.strength) void update(r, { strength: v });
  }

  // ---- Fields that point here ----------------------------------------------------

  let refs = $state<Reference[]>([]);
  $effect(() => {
    const id = self.id;
    void app.revision;
    api.references(id).then(
      (r) => {
        if (id === self.id) refs = r;
      },
      (e) => app.error(e),
    );
  });
  function fieldName(r: Reference): string {
    const e = app.entities.get(r.entity);
    return (e && app.kind(e.kind)?.fields.find((f) => f.id === r.field)?.name) ?? r.field;
  }
</script>

<section class="links">
  <h3>
    <span>{t("links.title")}</span>
    {#if !adding && options.length}
      <button class="ghost icon-btn" title={t("links.add")} aria-label={t("links.add")} onclick={startAdding}><Icon name="link-plus" size={15} /></button>
    {/if}
  </h3>

  {#if adding}
    <div class="add">
      <select bind:value={chosen} aria-label={t("links.relation")}>
        {#each options as o (o.key)}
          <option value={o.key}>{o.label}</option>
        {/each}
      </select>
      {#if option}
        {#key option.key}
          <EntityPicker kinds={option.otherKinds} exclude={[self.id]} autofocus onpick={add} />
        {/key}
      {/if}
      <button class="ghost icon-btn" aria-label={t("start.cancel")} onclick={() => (adding = false)}><Icon name="x" size={14} /></button>
    </div>
  {/if}

  {#each groups as [phrase, list] (phrase)}
    <div class="group">
      <div class="phrase muted">{phrase}</div>
      {#each list as r (r.link.id)}
        <div class="row">
          <EntityChip id={r.other} />
          {#if r.type?.strength}
            <input
              class="strength"
              inputmode="decimal"
              title={r.type.strength}
              aria-label={r.type.strength}
              placeholder={r.type.strength}
              value={r.link.strength ?? ""}
              onblur={(e) => commitStrength(r, e.currentTarget.value)}
              onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
            />
          {/if}
          <input
            class="note"
            placeholder={t("links.note")}
            aria-label={t("links.note")}
            value={r.link.note}
            onblur={(e) => e.currentTarget.value !== r.link.note && update(r, { note: e.currentTarget.value })}
            onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          />
          <button class="ghost icon-btn" title={t("links.remove")} aria-label={t("links.remove")} onclick={() => remove(r)}><Icon name="unlink" size={14} /></button>
        </div>
      {/each}
    </div>
  {:else}
    {#if !adding}<p class="muted none">{t("links.none")}</p>{/if}
  {/each}

  {#if refs.length || mentionedIn.length}
    <h3>{t("links.backlinks")}</h3>
    <div class="back">
      {#each refs as r (r.entity + r.field)}
        <div class="row"><EntityChip id={r.entity} /><span class="muted">{fieldName(r)}</span></div>
      {/each}
      {#each mentionedIn as id (id)}
        <div class="row"><EntityChip {id} /><span class="muted">{t("links.mentions")}</span></div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .links {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  h3 {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 0.92em;
    color: var(--text-muted);
    margin: 6px 0 0;
    border-bottom: 1px solid var(--border);
    padding-bottom: 3px;
  }
  .add {
    display: grid;
    grid-template-columns: minmax(0, 0.9fr) minmax(0, 1.4fr) auto;
    gap: 4px;
    align-items: start;
  }
  .phrase {
    font-size: 0.85em;
    margin-bottom: 2px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-bottom: 3px;
  }
  .row :global(.chip) {
    flex-shrink: 1;
    min-width: 0;
  }
  .strength {
    width: 4.5em;
    flex-shrink: 0;
  }
  .note {
    flex: 1;
    min-width: 3em;
    background: transparent;
    border-color: transparent;
  }
  .note:hover,
  .note:focus {
    border-color: var(--border);
  }
  .none {
    margin: 0;
    font-size: 0.9em;
  }
</style>
