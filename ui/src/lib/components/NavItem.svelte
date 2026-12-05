<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    label,
    detail,
    selected = false,
    status,
    statusLabel,
    onclick,
    leading,
  }: {
    label: string;
    /** Seconde ligne : mode, apps en cours ou « Désactivé ». */
    detail?: string;
    selected?: boolean;
    /** Pastille : dossier ouvert, désactivé ou en erreur. */
    status?: 'open' | 'off' | 'error';
    statusLabel?: string;
    onclick?: () => void;
    /** Pile d'icônes des apps du dossier. */
    leading?: Snippet;
  } = $props();
</script>

<button class="item" class:off={status === 'off'} aria-current={selected ? 'page' : undefined} {onclick}>
  <span class="indicator" aria-hidden="true"></span>
  {#if leading}<span class="leading">{@render leading()}</span>{/if}
  <span class="text">
    <span class="label">{label}</span>
    {#if detail}<span class="detail type-caption">{detail}</span>{/if}
  </span>
  {#if status && status !== 'off'}
    <span class="status {status}" title={statusLabel}></span>
  {/if}
  {#if statusLabel}<span class="visually-hidden">{statusLabel}</span>{/if}
</button>

<style>
  .item {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    inline-size: 100%;
    min-block-size: 36px;
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-control);
    font: inherit;
    text-align: start;
    color: var(--color-fg-primary);
    background: transparent;
    transition: background var(--motion-fast) var(--motion-decelerate);
  }
  .item:hover {
    background: var(--color-bg-subtle-hover);
  }
  .item:active {
    background: var(--color-bg-subtle-press);
  }
  [aria-current='page'] {
    background: var(--color-bg-selected);
  }
  .indicator {
    position: absolute;
    inset-inline-start: 0;
    inline-size: 3px;
    block-size: 0;
    border-radius: 2px;
    background: var(--color-accent-default);
    transition: block-size var(--motion-normal) var(--motion-decelerate);
  }
  [aria-current='page'] .indicator {
    block-size: 16px;
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-inline-size: 0;
    padding-block: var(--space-1);
  }
  .label,
  .detail {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .detail {
    color: var(--color-fg-secondary);
  }
  [aria-current='page'] .label {
    font-weight: var(--type-body-strong-weight);
  }
  /* Dossier désactivé : en retrait mais lisible (le gris « désactivé » n'atteint pas 4,5:1). */
  .off .label,
  .off .leading {
    color: var(--color-fg-secondary);
  }
  .status {
    inline-size: 8px;
    block-size: 8px;
    border-radius: 50%;
  }
  .open {
    background: var(--color-status-running);
  }
  .error {
    background: var(--color-status-critical);
  }
  @media (forced-colors: active) {
    [aria-current='page'] {
      outline: 1px solid Highlight;
    }
  }
</style>
