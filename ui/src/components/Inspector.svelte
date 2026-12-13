<script lang="ts">
  import { api, type Command, type Entity, type EntityBundle, type EntityPatch, type FieldDef, type FieldValue, type Visibility } from "../lib/api";
  import { t } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import EntityChip from "./EntityChip.svelte";
  import EntityPicker, { type Pick } from "./EntityPicker.svelte";
  import FieldEditor from "./FieldEditor.svelte";
  import Icon from "./Icon.svelte";
  import ImagePicker from "./ImagePicker.svelte";
  import LinksPanel from "./LinksPanel.svelte";
  import RichText from "./RichText.svelte";

  let bundle = $state<EntityBundle | null>(null);
  let nameInput = $state<HTMLInputElement | null>(null);

  // Drafts for text that commits on blur or Enter (one undo step per edit, not per key).
  let name = $state("");
  let summary = $state("");

  async function load(id: string | null) {
    bundle = id ? await api.getBundle(id) : null;
    if (bundle) {
      name = bundle.entity.name;
      summary = bundle.entity.summary;
    }
  }

  // Reload when the selection changes, or when the selected entity changed.
  let loadedFor: string | null = null;
  $effect(() => {
    const id = app.selection;
    const changed = app.lastChanged;
    void app.revision;
    if (id !== loadedFor || (id && changed.has(id))) {
      loadedFor = id;
      void load(id);
    }
  });

  // Focus and select the name after "New place" (focusName is bumped), once per request.
  let focusedFor = app.focusName;
  $effect(() => {
    const want = app.focusName;
    if (want !== focusedFor && bundle && nameInput && bundle.entity.id === app.selection) {
      focusedFor = want;
      nameInput.focus();
      nameInput.select();
    }
  });

  const kind = $derived(bundle ? app.kind(bundle.entity.kind) : undefined);
  /** The entity and everything inside it: none of these can become its parent. */
  const notParents = $derived.by(() => {
    void app.revision;
    if (!bundle) return [];
    const self = bundle.entity.id;
    const out = [self];
    for (const e of app.entities.values()) {
      for (let cur = e.parent ? app.entities.get(e.parent) : undefined, n = 0; cur && n < 64; cur = cur.parent ? app.entities.get(cur.parent) : undefined, n++) {
        if (cur.id === self) {
          out.push(e.id);
          break;
        }
      }
    }
    return out;
  });

  function setParent(p: Pick | null) {
    if (!bundle) return;
    const label = t("label.edit", { field: t("inspector.inside"), name: bundle.entity.name });
    const move = (parent: string | null): Command => ({ cmd: "update_entity", id: bundle!.entity.id, patch: { parent } });
    if (!p) void app.run(label, move(null));
    else if ("id" in p) void app.run(label, move(p.id));
    else void app.run(label, { cmd: "batch", commands: [{ cmd: "create_entity", entity: p.create }, move(p.create.id)] });
  }

  async function patch(label: string, p: EntityPatch) {
    if (!bundle) return;
    await app.run(label, { cmd: "update_entity", id: bundle.entity.id, patch: p });
  }

  function commitName() {
    if (!bundle) return;
    const v = name.trim();
    if (!v) {
      name = bundle.entity.name;
      return;
    }
    if (v !== bundle.entity.name) void patch(t("label.rename", { name: bundle.entity.name }), { name: v });
  }

  function commitSummary() {
    if (!bundle || summary === bundle.entity.summary) return;
    void patch(t("label.edit", { field: t("inspector.summary"), name: bundle.entity.name }), { summary });
  }

  function enterCommits(e: KeyboardEvent) {
    if (e.key === "Enter") (e.currentTarget as HTMLInputElement).blur();
    if (e.key === "Escape" && bundle) {
      name = bundle.entity.name;
      summary = bundle.entity.summary;
      (e.currentTarget as HTMLInputElement).blur();
    }
  }

  /** The field's value that holds at all times (dated values come with the timeline). */
  function plainValue(f: FieldDef): FieldValue | undefined {
    return bundle?.values.find((v) => v.field === f.id && v.valid.from == null && v.valid.to == null);
  }

  function datedCount(f: FieldDef): number {
    return bundle?.values.filter((v) => v.field === f.id && (v.valid.from != null || v.valid.to != null)).length ?? 0;
  }

  async function setField(f: FieldDef, value: unknown, create?: Entity) {
    if (!bundle) return;
    const existing = plainValue(f);
    const label = t("label.edit", { field: f.name, name: bundle.entity.name });
    const empty = value === null || value === "" || (Array.isArray(value) && value.length === 0);
    if (empty) {
      if (existing) await app.run(label, { cmd: "delete_field_value", id: existing.id });
      return;
    }
    const put: Command = {
      cmd: "put_field_value",
      value: {
        id: existing?.id ?? crypto.randomUUID(),
        entity: bundle.entity.id,
        field: f.id,
        value,
        valid: {},
        visibility: existing?.visibility ?? { level: "gm_only" },
      },
    };
    // Linking to something new creates it in the same undo step.
    await app.run(label, create ? { cmd: "batch", commands: [{ cmd: "create_entity", entity: create }, put] } : put);
  }

  const visLevels: Visibility["level"][] = ["gm_only", "name_only", "known"];
</script>

{#if !bundle || !kind}
  <div class="empty-inspector muted">{t("inspector.empty")}</div>
{:else}
  {@const e = bundle.entity}
  <div class="inspector">
    <div class="head">
      <span class="kind" style:color={kind.color}><Icon name={kind.icon} size={14} />{kind.name}</span>
      <span class="grow"></span>
      {#if app.pinsOf(e.id).length || app.mapsOf(e.id).length}
        <button class="ghost icon-btn" title={t("atlas.showOnMap")} aria-label={t("atlas.showOnMap")} onclick={() => app.showOnMap({ entity: e.id })}>
          <Icon name="map" size={15} />
        </button>
      {/if}
      <button class="ghost icon-btn danger" title={t("inspector.delete")} aria-label={t("inspector.delete")} onclick={() => app.deleteEntity(e.id)}>
        <Icon name="trash" size={15} />
      </button>
    </div>

    <input
      class="name"
      aria-label={t("inspector.name")}
      bind:this={nameInput}
      bind:value={name}
      onblur={commitName}
      onkeydown={enterCommits}
    />

    <ImagePicker
      value={e.image}
      label={t("image.main")}
      onchange={(v) => app.run(t("image.setLabel", { name: e.name }), { cmd: "update_entity", id: e.id, patch: { image: v } })}
    />

    <div class="field">
      <label for="i-summary">{t("inspector.summary")}</label>
      <input
        id="i-summary"
        bind:value={summary}
        placeholder={t("inspector.summaryPlaceholder")}
        onblur={commitSummary}
        onkeydown={enterCommits}
      />
    </div>

    <div class="grid2">
      {#if kind.parents.length}
        <div class="field">
          <label for="i-parent">{t("inspector.inside")}</label>
{#if e.parent}
            <div><EntityChip id={e.parent} onremove={() => setParent(null)} /></div>
          {:else}
            <EntityPicker id="i-parent" kinds={kind.parents} exclude={notParents} placeholder={t("inspector.top")} onpick={setParent} />
          {/if}
        </div>
      {/if}
      {#if kind.statuses.length}
        <div class="field">
          <label for="i-status">{t("inspector.status")}</label>
          <select
            id="i-status"
            value={e.status ?? ""}
            onchange={(ev) => patch(t("label.edit", { field: t("inspector.status"), name: e.name }), { status: ev.currentTarget.value || null })}
          >
            <option value="">{t("inspector.none")}</option>
            {#each kind.statuses as s (s)}
              <option value={s}>{s}</option>
            {/each}
          </select>
        </div>
      {/if}
      <div class="field">
        <label for="i-vis">{t("inspector.visibility")}</label>
        <select
          id="i-vis"
          value={e.visibility.level}
          onchange={(ev) =>
            patch(t("label.edit", { field: t("inspector.visibility"), name: e.name }), {
              visibility: { level: ev.currentTarget.value } as Visibility,
            })}
        >
          {#each visLevels as l (l)}
            <option value={l}>{t(`vis.${l}`)}</option>
          {/each}
          {#if e.visibility.level === "known_to"}<option value="known_to">{t("vis.known_to")}</option>{/if}
        </select>
      </div>
    </div>

    {#if kind.fields.length}
      <h3>{t("inspector.fields")}</h3>
      {#each kind.fields as f (f.id)}
        <div class="field">
          <label for="f-{f.id}">{f.name}</label>
          <FieldEditor id="f-{f.id}" field={f} value={plainValue(f)?.value ?? null} onchange={(v, c) => setField(f, v, c)} />
          {#if datedCount(f)}<p class="note muted">{t("inspector.datedNote", { count: datedCount(f) })}</p>{/if}
        </div>
      {/each}
    {/if}

    <h3>{t("inspector.body")}</h3>
    {#key e.id}
      <RichText entityId={e.id} body={e.body} links={bundle.links} />
    {/key}

    <LinksPanel {bundle} />

    {#if e.kind === "place"}
      <h3>{t("atlas.maps")}</h3>
      {#each app.mapsOf(e.id) as m (m.id)}
        <button class="ghost map-row" onclick={() => app.showOnMap({ map: m.id })}>
          <Icon name="map" size={14} />{m.name}{#if m.floor}<span class="muted"> · {m.floor}</span>{/if}
        </button>
      {/each}
      <button class="ghost map-row" onclick={() => app.importMapFor(e.id)}><Icon name="photo-plus" size={14} />{t("atlas.importFor")}</button>
    {/if}
  </div>
{/if}

<style>
  .empty-inspector {
    padding: 24px 16px;
    text-align: center;
  }
  .inspector {
    padding: 10px 12px 24px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .grow {
    flex: 1;
  }
  .map-row {
    justify-content: flex-start;
    gap: 6px;
  }
  .kind {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 0.9em;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .name {
    font-size: 1.45em;
    font-weight: 600;
    font-family: var(--font-serif);
    background: transparent;
    border-color: transparent;
    padding: 2px 4px;
    margin: 0 -4px;
  }
  .name:hover {
    border-color: var(--border);
  }
  h3 {
    font-size: 0.92em;
    color: var(--text-muted);
    margin-top: 6px;
    border-bottom: 1px solid var(--border);
    padding-bottom: 3px;
  }
  .grid2 {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(130px, 1fr));
    gap: 8px;
  }
  .note {
    margin: 3px 0 0;
    font-size: 0.88em;
  }
</style>
