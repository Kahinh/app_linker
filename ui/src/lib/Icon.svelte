<script lang="ts">
  import { icons, type IconName } from './icons';

  let { name, size = 20 }: { name: IconName; size?: number } = $props();
</script>

<!-- Décorative : le nom accessible est porté par le contrôle qui l'entoure. -->
<span class="icon" style:--size="{size}px" aria-hidden="true">{@html icons[name]}</span>

<style>
  .icon {
    display: inline-flex;
    inline-size: var(--size);
    block-size: var(--size);
    flex: none;
  }
  .icon :global(svg) {
    inline-size: 100%;
    block-size: 100%;
    fill: currentColor;
  }
</style>
