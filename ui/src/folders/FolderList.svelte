<script lang="ts">
  import NavItem from '../lib/components/NavItem.svelte';
  import Button from '../lib/components/Button.svelte';
  import Icon from '../lib/Icon.svelte';
  import { t } from '../lib/i18n';
  import AppStack from './AppStack.svelte';
  import ProfileSwitcher from './ProfileSwitcher.svelte';
  import { store } from './store.svelte';

  let { oncreate }: { oncreate: () => void } = $props();

  const appsOf = (items: string[]) => items.flatMap((id) => store.config?.apps.find((a) => a.id === id) ?? []);

  function summary(id: string, mode: 'group' | 'main', items: string[], enabled: boolean): string {
    if (!enabled) return t.off;
    const running = store.stateOf(id)?.running.length ?? 0;
    const kind = mode === 'main' ? t.modeMain : t.modeGroup;
    return `${kind} · ${running ? t.runningCount(running) : t.apps(items.length)}`;
  }
</script>

<nav class="list" aria-label={t.folders}>
  <ProfileSwitcher />
  <h2 class="type-caption secondary heading">{t.folders}</h2>
  <ul>
    {#each store.config?.folders ?? [] as folder (folder.id)}
      {@const phase = store.stateOf(folder.id)?.phase ?? 'idle'}
      <li data-folder-id={folder.id} class:drop-target={store.dropTarget === folder.id && store.selected !== folder.id}>
        {#if store.dropTarget === folder.id && store.selected !== folder.id}
          <span class="visually-hidden" role="status">{t.app.dropOn(folder.name)}</span>
        {/if}
        <NavItem
          label={folder.name}
          detail={summary(folder.id, folder.mode, folder.items, folder.enabled)}
          selected={store.page === 'folder' && store.selected === folder.id}
          status={!folder.enabled ? 'off' : phase !== 'idle' ? 'open' : undefined}
          statusLabel={phase !== 'idle' ? t.open : undefined}
          onclick={() => (store.selected = folder.id)}
        >
          {#snippet leading()}<AppStack apps={appsOf(folder.items)} />{/snippet}
        </NavItem>
      </li>
    {/each}
  </ul>
  <div class="footer">
    <Button variant="subtle" icon="add" onclick={oncreate}>{t.newFolder}</Button>
    <NavItem label={t.activity.title} selected={store.page === 'activity'} onclick={() => (store.page = 'activity')}>
      {#snippet leading()}<Icon name="history" />{/snippet}
    </NavItem>
    <NavItem label={t.settings.title} selected={store.page === 'settings'} onclick={() => (store.page = 'settings')}>
      {#snippet leading()}<Icon name="settings" />{/snippet}
    </NavItem>
  </div>
</nav>

<style>
  .list {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    inline-size: var(--size-nav-width);
    flex-shrink: 0;
    padding: var(--space-1) var(--space-3) var(--space-3);
    box-sizing: border-box;
    overflow-y: auto;
  }
  .heading {
    margin: 0;
    padding: var(--space-1) var(--space-3);
    font-weight: inherit;
  }
  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .drop-target {
    border-radius: var(--radius-control);
    outline: 2px dashed var(--color-accent-default);
    outline-offset: -2px;
  }
  .footer {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: var(--space-1);
    margin-block-start: auto;
    padding-block-start: var(--space-3);
  }
  .footer > :global(.button) {
    align-self: flex-start;
  }
</style>
