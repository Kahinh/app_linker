<script lang="ts">
  import Button from './Button.svelte';
  import Icon from '../Icon.svelte';
  import type { IconName } from '../icons';

  let {
    message,
    severity = 'info',
    action,
    dismissLabel,
    ondismiss,
  }: {
    message: string;
    severity?: 'info' | 'success' | 'warning' | 'critical';
    /** Ex. « Annuler » après une suppression. */
    action?: { label: string; run: () => void };
    /** Sans `ondismiss`, la barre reste tant que la situation dure. */
    dismissLabel?: string;
    ondismiss?: () => void;
  } = $props();

  const icon: Record<string, IconName> = {
    info: 'info',
    success: 'checkmark',
    warning: 'warning',
    critical: 'errorCircle',
  };
</script>

<div class="infobar {severity}" role={severity === 'critical' ? 'alert' : 'status'}>
  <span class="glyph"><Icon name={icon[severity] ?? 'info'} size={16} /></span>
  <p class="message">{message}</p>
  {#if action}<Button onclick={action.run}>{action.label}</Button>{/if}
  {#if ondismiss}<Button variant="subtle" icon="dismiss" label={dismissLabel} onclick={ondismiss} />{/if}
</div>

<style>
  .infobar {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4);
    border-radius: var(--radius-card);
    border: 1px solid var(--color-stroke-card);
    background: var(--color-bg-layer-alt);
    box-shadow: var(--shadow-flyout);
    animation: enter var(--motion-slow) var(--motion-decelerate);
  }
  .message {
    flex: 1;
  }
  .glyph {
    display: inline-flex;
    color: var(--color-accent-default);
  }
  .success .glyph {
    color: var(--color-status-success);
  }
  .warning .glyph {
    color: var(--color-status-warning);
  }
  .critical .glyph {
    color: var(--color-status-critical);
  }
  @keyframes enter {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
</style>
