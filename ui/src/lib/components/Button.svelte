<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon from '../Icon.svelte';
  import type { IconName } from '../icons';

  type Props = HTMLButtonAttributes & {
    variant?: 'accent' | 'standard' | 'subtle';
    icon?: IconName;
    /** Bouton icône seul : `label` devient son nom accessible et son info-bulle. */
    label?: string;
    children?: Snippet;
  };

  let { variant = 'standard', icon, label, children, type = 'button', ...rest }: Props = $props();
</script>

<button
  class="button {variant}"
  class:icon-only={!children}
  {type}
  aria-label={children ? undefined : label}
  title={children ? undefined : label}
  {...rest}
>
  {#if icon}<Icon name={icon} size={16} />{/if}
  {@render children?.()}
</button>

<style>
  .button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    min-block-size: var(--size-control-height);
    padding: 0 var(--space-3);
    border-radius: var(--radius-control);
    border: 1px solid var(--color-stroke-control);
    font: inherit;
    color: var(--color-fg-primary);
    background: var(--color-bg-control);
    transition: background var(--motion-fast) var(--motion-decelerate);
  }
  .button:hover {
    background: var(--color-bg-control-hover);
  }
  .button:active {
    background: var(--color-bg-control-press);
    color: var(--color-fg-secondary);
  }
  .accent {
    color: var(--color-accent-fg);
    background: var(--color-accent-default);
    border-color: transparent;
  }
  .accent:hover {
    background: color-mix(in srgb, var(--color-accent-default) 90%, var(--color-bg-base));
  }
  .accent:active {
    color: color-mix(in srgb, var(--color-accent-fg) 80%, transparent);
    background: color-mix(in srgb, var(--color-accent-default) 80%, var(--color-bg-base));
  }
  .subtle {
    background: transparent;
    border-color: transparent;
  }
  .subtle:hover {
    background: var(--color-bg-subtle-hover);
  }
  .subtle:active {
    background: var(--color-bg-subtle-press);
  }
  .icon-only {
    inline-size: var(--size-control-height);
    padding: 0;
  }
  .button:disabled {
    color: var(--color-fg-disabled);
    background: var(--color-bg-control);
    border-color: var(--color-stroke-control);
  }
  .subtle:disabled {
    background: transparent;
    border-color: transparent;
  }
  @media (forced-colors: active) {
    .button {
      border-color: ButtonText;
    }
  }
</style>
