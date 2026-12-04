<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    open = $bindable(false),
    title,
    children,
    footer,
    wide = false,
  }: { open?: boolean; title: string; children: Snippet; footer?: Snippet; wide?: boolean } = $props();

  let dialog: HTMLDialogElement | undefined = $state();

  // <dialog> natif : piège du focus, Échap et retour du focus fournis par le navigateur.
  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  });
</script>

<dialog bind:this={dialog} class:wide aria-labelledby="dialog-title" onclose={() => (open = false)}>
  <div class="body">
    <h2 id="dialog-title" class="type-subtitle">{title}</h2>
    {@render children()}
  </div>
  {#if footer}<footer>{@render footer()}</footer>{/if}
</dialog>

<style>
  dialog {
    inline-size: min(448px, calc(100vw - var(--space-8)));
    padding: 0;
    border: 1px solid var(--color-stroke-card);
    border-radius: var(--radius-card);
    color: var(--color-fg-primary);
    background: var(--color-bg-layer-alt);
    box-shadow: var(--shadow-dialog);
  }
  .wide {
    inline-size: min(880px, calc(100vw - var(--space-8)));
  }
  dialog[open] {
    animation: enter var(--motion-normal) var(--motion-decelerate);
  }
  dialog::backdrop {
    background: var(--color-bg-smoke);
  }
  .body {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-6);
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    padding: var(--space-6);
    border-block-start: 1px solid var(--color-stroke-divider);
    background: var(--color-bg-base);
    border-end-start-radius: var(--radius-card);
    border-end-end-radius: var(--radius-card);
  }
  @keyframes enter {
    from {
      opacity: 0;
      transform: scale(1.05);
    }
  }
</style>
