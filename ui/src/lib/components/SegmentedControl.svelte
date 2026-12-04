<script lang="ts" generics="T extends string">
  import Icon from '../Icon.svelte';
  import type { IconName } from '../icons';

  type Option = { value: T; label: string; icon?: IconName; hint?: string };

  let {
    options,
    value = $bindable(),
    label,
    onchange,
  }: { options: Option[]; value: T; label: string; onchange?: (value: T) => void } = $props();

  const buttons: HTMLButtonElement[] = [];
  const selected = $derived(options.find((o) => o.value === value));

  function select(option: Option) {
    if (option.value === value) return;
    value = option.value;
    onchange?.(option.value);
  }

  /** Flèches : déplacent la sélection et le focus (motif radiogroup). */
  function onkeydown(event: KeyboardEvent, index: number) {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const next = (index + step + options.length) % options.length;
    const option = options[next];
    if (option) {
      select(option);
      buttons[next]?.focus();
    }
  }
</script>

<div class="segmented">
  <div class="track" role="radiogroup" aria-label={label}>
    {#each options as option, i (option.value)}
      <button
        bind:this={buttons[i]}
        role="radio"
        aria-checked={option.value === value}
        tabindex={option.value === value ? 0 : -1}
        onclick={() => select(option)}
        onkeydown={(e) => onkeydown(e, i)}
      >
        {#if option.icon}<Icon name={option.icon} size={16} />{/if}
        {option.label}
      </button>
    {/each}
  </div>
  {#if selected?.hint}
    <p class="hint secondary type-caption" aria-live="polite">{selected.hint}</p>
  {/if}
</div>

<style>
  .segmented {
    display: grid;
    gap: var(--space-2);
    justify-items: start;
  }
  .track {
    display: inline-flex;
    padding: 2px;
    gap: 2px;
    border-radius: var(--radius-control);
    border: 1px solid var(--color-stroke-control);
    background: var(--color-bg-subtle-hover);
  }
  button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-block-size: calc(var(--size-control-height) - 6px);
    padding: 0 var(--space-3);
    border: 0;
    border-radius: calc(var(--radius-control) - 1px);
    font: inherit;
    color: var(--color-fg-secondary);
    background: transparent;
    transition: background var(--motion-fast) var(--motion-decelerate);
  }
  button:hover {
    color: var(--color-fg-primary);
  }
  [aria-checked='true'] {
    color: var(--color-fg-primary);
    background: var(--color-bg-layer-alt);
    box-shadow: var(--shadow-card), inset 0 -2px 0 var(--color-accent-default);
    font-weight: var(--type-body-strong-weight);
  }
  @media (forced-colors: active) {
    [aria-checked='true'] {
      outline: 2px solid Highlight;
    }
  }
</style>
