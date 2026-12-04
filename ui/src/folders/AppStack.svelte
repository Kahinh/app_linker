<script lang="ts">
  // Pile d'icônes des premières apps d'un dossier (jamais une icône de dossier : glossaire).
  import { iconLoader } from '../lib/backend';
  import AppIcon from '../lib/components/AppIcon.svelte';
  import type { App } from '../lib/model';

  let { apps }: { apps: App[] } = $props();
</script>

<span class="stack" aria-hidden="true">
  {#each apps.slice(0, 2) as app (app.id)}
    <span class="app"><AppIcon name={app.name} load={iconLoader(app)} size={18} /></span>
  {/each}
</span>

<style>
  .stack {
    display: flex;
  }
  .app {
    display: grid;
    place-items: center;
    inline-size: 22px;
    block-size: 22px;
    border-radius: 5px;
    border: 2px solid var(--color-bg-base);
    background: var(--color-bg-control-press);
    font-size: var(--type-caption-size);
  }
  .app + .app {
    margin-inline-start: -8px;
  }
</style>
