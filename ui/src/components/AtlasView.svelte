<script lang="ts">
  import { t } from "../lib/i18n";
  import Icon from "./Icon.svelte";
</script>

<div class="empty">
  <Icon name="map" size={36} />
  <h2>{t("atlas.emptyTitle")}</h2>
  <p>{t("atlas.emptyBody")}</p>
</div>
