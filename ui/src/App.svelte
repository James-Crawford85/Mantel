<script lang="ts">
  import { api, inTauri } from "./lib/api";
  import { app } from "./lib/state.svelte";
  import StartScreen from "./components/StartScreen.svelte";
  import HoverCard from "./components/HoverCard.svelte";
  import Toasts from "./components/Toasts.svelte";
  import Workspace from "./components/Workspace.svelte";

  let version = $state("");
  let ready = $state(false);

  void (async () => {
    try {
      if (inTauri) version = (await api.appInfo()).version;
      await app.init();
    } catch (e) {
      app.error(e);
    } finally {
      ready = true;
    }
  })();

  /** Is the user typing in a text field? Then the field keeps its own undo. */
  function typing(e: KeyboardEvent): boolean {
    const el = e.target as HTMLElement | null;
    return !!el && (el.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(el.tagName));
  }

  function keydown(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    if (!mod) return;
    const k = e.key.toLowerCase();
    if (k === "k" && app.campaign) {
      app.paletteOpen = !app.paletteOpen;
      e.preventDefault();
    } else if (k === "z" && !typing(e) && app.campaign) {
      void (e.shiftKey ? app.redo() : app.undo());
      e.preventDefault();
    } else if (k === "y" && !typing(e) && app.campaign) {
      void app.redo();
      e.preventDefault();
    } else if (k === "=" || k === "+") {
      void app.updateSettings({ ui_scale: app.settings.ui_scale + 0.1 });
      e.preventDefault();
    } else if (k === "-") {
      void app.updateSettings({ ui_scale: app.settings.ui_scale - 0.1 });
      e.preventDefault();
    } else if (k === "0") {
      void app.updateSettings({ ui_scale: 1 });
      e.preventDefault();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

{#if ready}
  {#if app.campaign}
    <Workspace />
  {:else}
    <StartScreen {version} />
  {/if}
{/if}
<Toasts />
<HoverCard />
