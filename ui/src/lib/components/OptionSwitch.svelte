<script lang="ts">
  // Option d'un panneau : libellé et explication à gauche, interrupteur à droite.
  import Switch from './Switch.svelte';

  let {
    label,
    hint,
    checked,
    disabled = false,
    onchange,
  }: { label: string; hint?: string; checked: boolean; disabled?: boolean; onchange: (on: boolean) => void } =
    $props();
</script>

<div class="row">
  <span class="text">
    <span>{label}</span>
    {#if hint}<span class="type-caption secondary">{hint}</span>{/if}
  </span>
  <Switch {label} hideLabel {checked} {disabled} {onchange} />
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .text {
    display: flex;
    flex-direction: column;
  }
</style>
