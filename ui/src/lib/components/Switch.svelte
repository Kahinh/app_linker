<script lang="ts">
  let {
    checked = $bindable(false),
    label,
    disabled = false,
    hideLabel = false,
    onchange,
  }: {
    checked?: boolean;
    label: string;
    disabled?: boolean;
    /** Libellé déjà visible à côté : gardé pour les lecteurs d'écran seulement. */
    hideLabel?: boolean;
    onchange?: (checked: boolean) => void;
  } = $props();

  function toggle() {
    checked = !checked;
    onchange?.(checked);
  }
</script>

<button class="switch" role="switch" aria-checked={checked} {disabled} onclick={toggle}>
  <span class="track" aria-hidden="true"><span class="thumb"></span></span>
  <span class={hideLabel ? 'visually-hidden' : 'label'}>{label}</span>
</button>

<style>
  .switch {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    min-block-size: var(--size-hit-target-min);
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    color: var(--color-fg-primary);
  }
  .track {
    position: relative;
    inline-size: 40px;
    block-size: 20px;
    border-radius: 10px;
    border: 1px solid var(--color-stroke-control-strong);
    background: var(--color-bg-control);
    transition: background var(--motion-fast) var(--motion-decelerate);
  }
  .thumb {
    position: absolute;
    inset-block-start: 3px;
    inset-inline-start: 3px;
    inline-size: 12px;
    block-size: 12px;
    border-radius: 50%;
    background: var(--color-fg-secondary);
    transition:
      transform var(--motion-normal) var(--motion-decelerate),
      inline-size var(--motion-fast) var(--motion-decelerate);
  }
  .switch:hover .thumb {
    transform: scale(1.15);
  }
  [aria-checked='true'] .track {
    background: var(--color-accent-default);
    border-color: transparent;
  }
  [aria-checked='true'] .thumb {
    background: var(--color-accent-fg);
    transform: translateX(20px);
  }
  [aria-checked='true']:hover .thumb {
    transform: translateX(20px) scale(1.15);
  }
  .switch:disabled {
    color: var(--color-fg-disabled);
  }
  .switch:disabled .track {
    border-color: var(--color-fg-disabled);
  }
  .switch:disabled .thumb {
    background: var(--color-fg-disabled);
  }
  @media (forced-colors: active) {
    [aria-checked='true'] .track {
      background: Highlight;
    }
    [aria-checked='true'] .thumb {
      background: HighlightText;
    }
  }
</style>
