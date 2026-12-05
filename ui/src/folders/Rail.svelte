<script lang="ts">
  // Rail d'icônes (#168) : les trois pages de la fenêtre, et l'état du résident en bas.
  import Icon from '../lib/Icon.svelte';
  import type { IconName } from '../lib/icons';
  import { t } from '../lib/i18n';
  import { store } from './store.svelte';

  type Page = typeof store.page;
  const pages: { page: Page; label: string; icon: IconName }[] = [
    { page: 'folder', label: t.folders, icon: 'apps' },
    { page: 'activity', label: t.activity.title, icon: 'history' },
    { page: 'settings', label: t.settings.title, icon: 'settings' },
  ];

  const tone = $derived(store.residentStatus);
</script>

<nav class="rail" aria-label={t.navigation}>
  {#each pages as { page, label, icon } (page)}
    <button
      class="item"
      aria-label={label}
      title={label}
      aria-current={store.page === page ? 'page' : undefined}
      onclick={() => (store.page = page)}
    >
      <Icon name={icon} />
    </button>
  {/each}
  {#if tone}
    <span class="resident {tone}" role="img" aria-label={t.resident[tone]} title={t.resident[tone]}></span>
  {/if}
</nav>

<style>
  .rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
    flex: none;
    inline-size: var(--size-rail-width);
    padding-block: var(--space-3);
    background: var(--color-bg-rail);
    border-inline-end: 1px solid var(--color-stroke-card);
  }
  .item {
    display: grid;
    place-items: center;
    inline-size: 40px;
    block-size: 40px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-card);
    color: var(--color-fg-secondary);
    background: transparent;
    transition: background var(--motion-fast) var(--motion-decelerate);
  }
  .item:hover {
    color: var(--color-fg-primary);
    background: var(--color-bg-subtle-hover);
  }
  [aria-current='page'] {
    color: var(--color-accent-default);
    background: var(--color-bg-selected);
  }
  .resident {
    inline-size: 8px;
    block-size: 8px;
    margin-block-start: auto;
    border-radius: 50%;
  }
  .on {
    background: var(--color-status-running);
  }
  /* Trois formes, pas seulement trois couleurs : plein, anneau, tiret. */
  .paused {
    border: 2px solid var(--color-status-warning);
  }
  .off {
    block-size: 2px;
    border-radius: 1px;
    background: var(--color-fg-secondary);
  }
  @media (forced-colors: active) {
    [aria-current='page'] {
      outline: 1px solid Highlight;
    }
    .on,
    .off {
      background: CanvasText;
    }
    .paused {
      border-color: CanvasText;
    }
  }
</style>
