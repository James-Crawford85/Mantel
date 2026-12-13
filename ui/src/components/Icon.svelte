<script lang="ts">
  import { icons } from "../lib/icons";

  let { name, size = 16 }: { name: string; size?: number } = $props();
  // Icon SVGs are files bundled with the app, never user content.
  const svg = $derived((icons[name] ?? icons["map-pin"] ?? "").replace(/width="\d+"/, `width="${size}"`).replace(/height="\d+"/, `height="${size}"`));
</script>

<span class="icon" aria-hidden="true">{@html svg}</span>

<style>
  .icon {
    display: inline-flex;
    line-height: 0;
    flex-shrink: 0;
  }
  .icon :global(svg) {
    stroke-width: 1.75;
  }
</style>
