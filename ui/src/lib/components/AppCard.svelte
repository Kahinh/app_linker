<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    name,
    detail,
    icon,
    running = false,
    launchedByUs = false,
    badge,
    statusText,
    actions,
  }: {
    name: string;
    /** Chemin ou cible, en second plan. */
    detail: string;
    /** URL de l'icône extraite de l'exécutable ; à défaut, l'initiale. */
    icon?: string;
    running?: boolean;
    launchedByUs?: boolean;
    /** Ex. « Principale ». */
    badge?: string;
    /** Textes d'état, déjà localisés (« En cours », « ouverte par App Linker »). */
    statusText?: { running: string; launchedByUs: string };
    actions?: Snippet;
  } = $props();
</script>

<article class="card" aria-label={name}>
  <div class="icon" aria-hidden="true">
    {#if icon}<img src={icon} alt="" width="32" height="32" />{:else}{name.slice(0, 1)}{/if}
  </div>
  <div class="text">
    <div class="title">
      <span class="type-body-strong name">{name}</span>
      {#if badge}<span class="badge type-caption">{badge}</span>{/if}
      {#if running}
        <span class="dot" title={statusText?.running}></span>
        <span class="visually-hidden">{statusText?.running}</span>
      {/if}
    </div>
    <p class="secondary type-caption detail" title={detail}>
      {detail}{#if running && launchedByUs && statusText}{` · ${statusText.launchedByUs}`}{/if}
    </p>
  </div>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</article>

<style>
  .card {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-card);
    border: 1px solid var(--color-stroke-card);
    background: var(--color-bg-layer);
    box-shadow: var(--shadow-card);
  }
  .icon {
    display: grid;
    place-items: center;
    inline-size: var(--size-app-icon);
    block-size: var(--size-app-icon);
    border-radius: var(--radius-control);
    background: var(--color-bg-subtle-hover);
    font-weight: var(--type-body-strong-weight);
    color: var(--color-fg-secondary);
  }
  img {
    display: block;
    image-rendering: auto;
  }
  .text {
    min-inline-size: 0;
  }
  .title {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .name,
  .detail {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .badge {
    padding: 0 var(--space-2);
    border-radius: var(--radius-control);
    color: var(--color-accent-fg);
    background: var(--color-accent-default);
  }
  .dot {
    inline-size: 8px;
    block-size: 8px;
    border-radius: 50%;
    background: var(--color-status-running);
  }
  .actions {
    display: flex;
    gap: var(--space-1);
  }
  @media (forced-colors: active) {
    .card {
      border-color: CanvasText;
    }
    .dot {
      background: Highlight;
    }
  }
</style>
