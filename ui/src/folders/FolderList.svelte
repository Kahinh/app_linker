<script lang="ts">
  import NavItem from '../lib/components/NavItem.svelte';
  import Button from '../lib/components/Button.svelte';
  import { t } from '../lib/i18n';
  import AppStack from './AppStack.svelte';
  import { store } from './store.svelte';

  let { oncreate }: { oncreate: () => void } = $props();

  const names = (items: string[]) =>
    items.map((id) => store.config?.apps.find((a) => a.id === id)?.name ?? id);

  function summary(id: string, mode: 'group' | 'main', items: string[], enabled: boolean): string {
    if (!enabled) return t.off;
    const running = store.stateOf(id)?.running.length ?? 0;
    const kind = mode === 'main' ? t.modeMain : t.modeGroup;
    return `${kind} · ${running ? t.runningCount(running) : t.apps(items.length)}`;
  }
</script>

<nav class="list" aria-label={t.folders}>
  <h2 class="type-caption secondary heading">{t.folders}</h2>
  <ul>
    {#each store.config?.folders ?? [] as folder (folder.id)}
      {@const phase = store.stateOf(folder.id)?.phase ?? 'idle'}
      <li>
        <NavItem
          label={folder.name}
          detail={summary(folder.id, folder.mode, folder.items, folder.enabled)}
          selected={store.selected === folder.id}
          status={!folder.enabled ? 'off' : phase !== 'idle' ? 'open' : undefined}
          statusLabel={phase !== 'idle' ? t.open : undefined}
          onclick={() => (store.selected = folder.id)}
        >
          {#snippet leading()}<AppStack names={names(folder.items)} />{/snippet}
        </NavItem>
      </li>
    {/each}
  </ul>
  <div class="footer">
    <Button variant="subtle" icon="add" onclick={oncreate}>{t.newFolder}</Button>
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
  .footer {
    margin-block-start: auto;
    padding-block-start: var(--space-3);
  }
</style>
