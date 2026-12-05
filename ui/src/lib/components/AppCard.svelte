<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from '../Icon.svelte';
  import type { IconName } from '../icons';
  import AppIcon from './AppIcon.svelte';

  let {
    name,
    detail,
    loadIcon,
    icon,
    warning,
    running = false,
    launchedByUs = false,
    badge,
    badgeTone = 'accent',
    statusText,
    actions,
  }: {
    name: string;
    /** Chemin, cible ou adresse, en police à chasse fixe. */
    detail: string;
    /** Fournit l'icône de l'app (URL `data:`) ; à défaut, `icon` ou l'initiale. */
    loadIcon?: () => Promise<string | null>;
    /** Pictogramme de repli (ex. globe d'un lien sans navigateur connu). */
    icon?: IconName;
    /** Problème à signaler à la place du détail (ex. fichier introuvable). */
    warning?: string;
    running?: boolean;
    launchedByUs?: boolean;
    /** Ex. « Principale » (accent) ou « Lien web » (neutre). */
    badge?: string;
    badgeTone?: 'accent' | 'neutral';
    /** Textes d'état, déjà localisés (« En cours », « ouverte par App Linker »). */
    statusText?: { running: string; launchedByUs: string };
    actions?: Snippet;
  } = $props();
</script>

<!-- Ligne d'une liste (#168) : la liste qui l'entoure porte le cadre et les séparateurs. -->
<article class="card" aria-label={name}>
  <AppIcon {name} load={loadIcon} fallback={icon} size={28} />
  <div class="text">
    <div class="title">
      <span class="type-body-strong name">{name}</span>
      {#if badge}<span class="badge type-caption {badgeTone}">{badge}</span>{/if}
      {#if running}
        <span class="state type-caption"><span class="dot" aria-hidden="true"></span>{statusText?.running}</span>
      {/if}
    </div>
    <p class="secondary mono detail" title={detail}>
      {detail}{#if running && launchedByUs && statusText}{` · ${statusText.launchedByUs}`}{/if}
    </p>
  </div>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
  {#if warning}
    <p class="type-caption warning"><Icon name="warning" size={16} />{warning}</p>
  {/if}
</article>

<style>
  .card {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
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
  /* Sous la ligne, sur toute la largeur du texte et des actions : lisible même long. */
  .warning {
    grid-column: 2 / -1;
    display: flex;
    align-items: flex-start;
    gap: var(--space-1);
    margin: calc(-1 * var(--space-2)) 0 0;
    color: var(--color-status-warning);
  }
  .badge {
    flex: none;
    padding: 0 var(--space-2);
    border-radius: 999px;
    font-weight: var(--type-body-strong-weight);
  }
  .accent {
    color: var(--color-accent-fg);
    background: var(--color-accent-default);
  }
  .neutral {
    color: var(--color-fg-secondary);
    background: var(--color-bg-subtle-hover);
  }
  .state {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-1);
    padding: 0 var(--space-2);
    border-radius: 999px;
    font-weight: var(--type-body-strong-weight);
    color: var(--color-status-running);
    background: var(--color-status-running-bg);
  }
  .dot {
    inline-size: 6px;
    block-size: 6px;
    border-radius: 50%;
    background: currentColor;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }
  @media (forced-colors: active) {
    .badge,
    .state {
      border: 1px solid CanvasText;
    }
  }
</style>
