<script lang="ts">
  // Journal d'activité (#61) : ce qu'App Linker a fait et pourquoi, du plus récent au plus ancien.
  import type { Activity } from '../lib/backend';
  import Icon from '../lib/Icon.svelte';
  import type { IconName } from '../lib/icons';
  import { t } from '../lib/i18n';
  import { store } from './store.svelte';

  const entries = $derived([...store.activity].reverse());
  const time = new Intl.DateTimeFormat(document.documentElement.lang || undefined, { timeStyle: 'medium' });

  const icon: Record<Activity['what'], IconName> = {
    folder_opened: 'arrowRight',
    folder_closed: 'checkmark',
    launched: 'add',
    closed: 'dismiss',
    launch_failed: 'errorCircle',
    not_detected: 'warning',
  };
  // Un lancement raté est une erreur ; une app lancée mais pas reconnue, un avertissement.
  const tone = (entry: Activity) =>
    entry.what === 'launch_failed' ? 'failed' : entry.what === 'not_detected' ? 'unsure' : undefined;
</script>

<section class="activity" aria-labelledby="activity-title">
  <header>
    <h1 id="activity-title" class="type-title">{t.activity.title}</h1>
    <p class="secondary">{t.activity.intro}</p>
  </header>
  {#if entries.length}
    <ol>
      {#each entries as entry (entry.at + entry.what + entry.name)}
        <li class={tone(entry)}>
          <span class="glyph"><Icon name={icon[entry.what]} size={16} /></span>
          <span class="text">
            <span>{t.activity[entry.what](entry.name)}</span>
            {#if entry.reason}<span class="secondary type-caption">{entry.reason}</span>{/if}
            {#if entry.what === 'not_detected'}<span class="secondary type-caption">{t.activity.notDetectedHint}</span>{/if}
          </span>
          <time class="secondary type-caption" datetime={new Date(entry.at).toISOString()}>{time.format(entry.at)}</time>
        </li>
      {/each}
    </ol>
  {:else}
    <p class="secondary">{t.activity.empty}</p>
  {/if}
</section>

<style>
  .activity {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    max-inline-size: 720px;
  }
  header {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  h1,
  p {
    margin: 0;
  }
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--color-stroke-card);
    border-radius: var(--radius-card);
    background: var(--color-bg-layer);
  }
  li {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-4);
  }
  li + li {
    border-block-start: 1px solid var(--color-stroke-divider);
  }
  .glyph {
    padding-block-start: 2px;
    color: var(--color-fg-secondary);
  }
  .failed .glyph {
    color: var(--color-status-critical);
  }
  .unsure .glyph {
    color: var(--color-status-warning);
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-inline-size: 0;
    overflow-wrap: anywhere;
  }
  time {
    flex: none;
    font-variant-numeric: tabular-nums;
  }
</style>
