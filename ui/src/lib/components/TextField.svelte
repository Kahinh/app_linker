<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  type Props = Omit<HTMLInputAttributes, 'value'> & {
    value?: string;
    label: string;
    /** Message d'erreur : ce qui s'est passé et quoi faire. */
    error?: string;
    hint?: string;
  };

  let { value = $bindable(''), label, error, hint, id, ...rest }: Props = $props();
  const uid = $props.id();
  const inputId = $derived(id ?? `field-${uid}`);
</script>

<div class="field">
  <label for={inputId}>{label}</label>
  <input
    id={inputId}
    bind:value
    aria-invalid={error ? true : undefined}
    aria-describedby={error || hint ? `${inputId}-note` : undefined}
    {...rest}
  />
  {#if error}
    <p id="{inputId}-note" class="note error type-caption">{error}</p>
  {:else if hint}
    <p id="{inputId}-note" class="note secondary type-caption">{hint}</p>
  {/if}
</div>

<style>
  .field {
    display: grid;
    gap: var(--space-1);
  }
  label {
    color: var(--color-fg-primary);
  }
  input {
    min-block-size: var(--size-control-height);
    padding: 0 var(--space-3);
    font: inherit;
    color: var(--color-fg-primary);
    background: var(--color-bg-control);
    border: 1px solid var(--color-stroke-control);
    border-block-end-color: var(--color-stroke-control-strong);
    border-radius: var(--radius-control);
    outline: none;
  }
  input:hover {
    background: var(--color-bg-control-hover);
  }
  input:focus {
    background: var(--color-bg-control-input);
    border-block-end: 2px solid var(--color-accent-default);
  }
  input::placeholder {
    color: var(--color-fg-secondary);
  }
  input[aria-invalid='true'] {
    border-block-end-color: var(--color-status-critical);
  }
  .error {
    color: var(--color-status-critical);
  }
  @media (forced-colors: active) {
    input {
      border-color: ButtonText;
    }
  }
</style>
