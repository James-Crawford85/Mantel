<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, inTauri, type RecentCampaign } from "../lib/api";
  import { t, when } from "../lib/i18n";
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  let { version }: { version: string } = $props();

  let recent = $state<RecentCampaign[]>([]);
  let creating = $state(false);
  let name = $state("");
  let parent = $state("");
  let formError = $state("");
  let busy = $state(false);

  async function loadRecent() {
    if (inTauri) recent = await api.recentCampaigns();
  }
  void loadRecent();

  async function startNew() {
    creating = true;
    formError = "";
    parent = app.settings.last_parent ?? "";
  }

  async function chooseParent() {
    const dir = await open({ directory: true, title: t("start.pickParent"), defaultPath: parent || undefined });
    if (typeof dir === "string") parent = dir;
  }

  async function create(e: SubmitEvent) {
    e.preventDefault();
    formError = !name.trim() ? t("start.needName") : !parent ? t("start.needFolder") : "";
    if (formError) return;
    busy = true;
    try {
      await app.opened(await api.createCampaign(parent, name));
    } catch (err) {
      formError = String(err);
    } finally {
      busy = false;
    }
  }

  async function openDir(dir: string) {
    busy = true;
    try {
      await app.opened(await api.openCampaign(dir));
    } catch (err) {
      app.error(err);
      await loadRecent();
    } finally {
      busy = false;
    }
  }

  async function chooseCampaign() {
    const dir = await open({ directory: true, title: t("start.pickCampaign") });
    if (typeof dir === "string") await openDir(dir);
  }

  async function forget(dir: string) {
    await api.forgetRecent(dir);
    await loadRecent();
  }
</script>

<div class="start">
  <header>
    <h1>{t("app.name")}</h1>
    <p class="muted">{version ? t("app.version", { version }) : t("app.browser")}</p>
  </header>

  <div class="columns">
    <section class="recent" aria-labelledby="recent-h">
      <h2 id="recent-h">{t("start.recent")}</h2>
      {#if recent.length === 0}
        <p class="muted">{t("start.noRecent")}</p>
      {:else}
        <ul>
          {#each recent as r (r.dir)}
            <li>
              <button class="ghost row" disabled={!r.exists || busy} onclick={() => openDir(r.dir)}>
                <Icon name="world" size={18} />
                <span class="info">
                  <span class="name">{r.name}</span>
                  <span class="muted small">{r.exists ? r.dir : t("start.missing")} · {when(r.opened)}</span>
                </span>
              </button>
              <button class="ghost icon-btn" aria-label={t("start.forget")} title={t("start.forget")} onclick={() => forget(r.dir)}>
                <Icon name="x" size={14} />
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="actions">
      {#if creating}
        <form onsubmit={create}>
          <div>
            <label for="cname">{t("start.name")}</label>
            <!-- svelte-ignore a11y_autofocus -->
            <input id="cname" bind:value={name} placeholder={t("start.namePlaceholder")} autofocus />
          </div>
          <div>
            <label for="cparent">{t("start.where")}</label>
            <div class="pick">
              <input id="cparent" value={parent} readonly placeholder="…" />
              <button type="button" onclick={chooseParent}>{t("start.chooseFolder")}</button>
            </div>
          </div>
          {#if formError}<p class="error" role="alert">{formError}</p>{/if}
          <div class="buttons">
            <button type="button" class="ghost" onclick={() => (creating = false)}>{t("start.cancel")}</button>
            <button type="submit" class="primary" disabled={busy}>{t("start.create")}</button>
          </div>
        </form>
      {:else}
        <button class="primary big" onclick={startNew} disabled={!inTauri}><Icon name="folder-plus" size={18} />{t("start.new")}</button>
        <button class="big" onclick={chooseCampaign} disabled={!inTauri || busy}><Icon name="folder-open" size={18} />{t("start.open")}</button>
      {/if}
    </section>
  </div>
</div>

<style>
  .start {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 12vh 24px 24px;
    gap: 32px;
    overflow: auto;
  }
  header {
    text-align: center;
  }
  h1 {
    font-family: var(--font-serif);
    font-weight: 500;
    font-size: 3em;
    color: var(--accent-text);
  }
  header p {
    margin: 0;
  }
  h2 {
    font-size: 1em;
    color: var(--text-muted);
    margin-bottom: 8px;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 420px) 300px;
    gap: 40px;
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  li {
    display: flex;
    align-items: center;
  }
  .row {
    flex: 1;
    min-width: 0;
    justify-content: flex-start;
    padding: 8px;
    text-align: left;
  }
  .row:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .info {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name {
    font-weight: 600;
  }
  .small {
    font-size: 0.88em;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .actions {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .big {
    padding: 10px 14px;
    justify-content: flex-start;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .pick {
    display: flex;
    gap: 6px;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }
  .error {
    color: var(--danger);
    margin: 0;
  }
</style>
