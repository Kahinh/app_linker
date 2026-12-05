<script lang="ts">
  import NavItem from '../lib/components/NavItem.svelte';
  import Button from '../lib/components/Button.svelte';
  import { t } from '../lib/i18n';
  import type { Folder } from '../lib/model';
  import AppStack from './AppStack.svelte';
  import ProfileSwitcher from './ProfileSwitcher.svelte';
  import { store } from './store.svelte';

  let { oncreate }: { oncreate: () => void } = $props();

  const appsOf = (items: string[]) => items.flatMap((id) => store.config?.apps.find((a) => a.id === id) ?? []);

  function summary(folder: Folder): string {
    if (!folder.enabled) return t.off;
    const running = store.stateOf(folder.id)?.running.length ?? 0;
    const kind = folder.mode === 'main' ? t.modeMain : t.modeGroup;
    const manual = folder.autoLaunch === false ? ` · ${t.manual}` : '';
    return `${kind}${manual} · ${running ? t.runningCount(running) : t.apps(folder.items.length)}`;
  }
</script>

<nav class="list" aria-label={t.folders}>
  <div class="heading">
    <h2 class="type-subtitle">{t.folders}</h2>
    <Button icon="add" label={t.newFolder} onclick={oncreate} />
  </div>
  <ProfileSwitcher />
  <ul>
    {#each store.config?.folders ?? [] as folder (folder.id)}
      {@const phase = store.stateOf(folder.id)?.phase ?? 'idle'}
      <li data-folder-id={folder.id} class:drop-target={store.dropTarget === folder.id && store.selected !== folder.id}>
        {#if store.dropTarget === folder.id && store.selected !== folder.id}
          <span class="visually-hidden" role="status">{t.app.dropOn(folder.name)}</span>
        {/if}
        <NavItem
          label={folder.name}
          detail={summary(folder)}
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
</nav>

<style>
  .list {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    inline-size: var(--size-nav-width);
    flex-shrink: 0;
    padding: var(--space-4) var(--space-2) var(--space-3);
    box-sizing: border-box;
    overflow-y: auto;
    background: var(--color-bg-panel);
    border-inline-end: 1px solid var(--color-stroke-card);
  }
  .heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 var(--space-2) var(--space-2);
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
</style>
