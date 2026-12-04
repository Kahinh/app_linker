<script lang="ts">
  // Pile d'icônes des premières apps d'un dossier (jamais une icône de dossier : glossaire).
  let { names }: { names: string[] } = $props();
</script>

<span class="stack" aria-hidden="true">
  {#each names.slice(0, 2) as name, i (i)}
    <span class="app">{name.slice(0, 1)}</span>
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
    color: var(--color-fg-secondary);
    font-size: var(--type-caption-size);
    font-weight: var(--type-body-strong-weight);
  }
  .app + .app {
    margin-inline-start: -8px;
  }
</style>
