<script lang="ts">
  import { t } from "../lib/i18n";
  import Icon from "./Icon.svelte";
</script>

<div class="strip">
  <Icon name="timeline" size={14} />
  <div class="track" aria-hidden="true"></div>
  <span class="muted">{t("timeline.placeholder")}</span>
</div>

<style>
  .strip {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 30px;
    padding: 0 12px;
    background: var(--surface);
    border-top: 1px solid var(--border);
    color: var(--text-muted);
  }
  .track {
    flex: 1;
    height: 2px;
    background: var(--border);
  }
</style>
