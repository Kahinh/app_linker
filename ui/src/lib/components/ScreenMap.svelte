<script lang="ts" generics="S extends { id: string; bounds: { x: number; y: number; w: number; h: number } }">
  // Écrans disposés comme dans Windows, ramenés à la place disponible ; le contenu de chaque
  // écran (bouton, fenêtres) est fourni par l'appelant.
  import type { Snippet } from 'svelte';
  import { fitScreens } from '../model';

  let {
    screens,
    maxWidth,
    maxHeight,
    label,
    role,
    screen,
  }: {
    screens: S[];
    maxWidth: number;
    maxHeight: number;
    label: string;
    role?: 'radiogroup' | 'group';
    screen: Snippet<[S, number]>;
  } = $props();

  const map = $derived(fitScreens(screens, maxWidth, maxHeight));
</script>

<div class="map" style:inline-size="{map.width}px" style:block-size="{map.height}px" {role} aria-label={label}>
  {#each screens as item, i (item.id)}
    <div
      class="screen"
      style:inset-inline-start="{(item.bounds.x - map.x) * map.scale}px"
      style:inset-block-start="{(item.bounds.y - map.y) * map.scale}px"
      style:inline-size="{item.bounds.w * map.scale}px"
      style:block-size="{item.bounds.h * map.scale}px"
    >
      {@render screen(item, i)}
    </div>
  {/each}
</div>

<style>
  .map {
    position: relative;
    max-inline-size: 100%;
    margin-inline: auto;
  }
  .screen {
    position: absolute;
    padding: 1px;
  }
</style>
