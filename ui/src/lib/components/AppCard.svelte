<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from '../Icon.svelte';
  import AppIcon from './AppIcon.svelte';

  let {
    name,
    detail,
    loadIcon,
    warning,
    running = false,
    launchedByUs = false,
    badge,
    statusText,
    actions,
  }: {
    name: string;
    /** Chemin ou cible, en second plan. */
    detail: string;
    /** Fournit l'icône de l'app (URL `data:`) ; à défaut, l'initiale. */
    loadIcon?: () => Promise<string | null>;
    /** Problème à signaler à la place du détail (ex. fichier introuvable). */
    warning?: string;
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
  <AppIcon {name} load={loadIcon} />
  <div class="text">
    <div class="title">
      <span class="type-body-strong name">{name}</span>
      {#if badge}<span class="badge type-caption">{badge}</span>{/if}
      {#if running}
        <span class="dot" title={statusText?.running}></span>
        <span class="visually-hidden">{statusText?.running}</span>
      {/if}
    </div>
    {#if warning}
      <p class="type-caption detail warning" title={detail}><Icon name="warning" size={16} />{warning}</p>
    {:else}
      <p class="secondary type-caption detail" title={detail}>
        {detail}{#if running && launchedByUs && statusText}{` · ${statusText.launchedByUs}`}{/if}
      </p>
    {/if}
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
  .warning {
    display: flex;
    align-items: flex-start;
    gap: var(--space-1);
    color: var(--color-status-warning);
    white-space: normal;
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
