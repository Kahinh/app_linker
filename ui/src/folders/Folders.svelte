<script lang="ts">
  // Écran Dossiers : liste à gauche, dossier sélectionné à droite (#26).
  import InfoBar from '../lib/components/InfoBar.svelte';
  import { t } from '../lib/i18n';
  import Settings from '../settings/Settings.svelte';
  import ActivityView from './ActivityView.svelte';
  import FirstRun from './FirstRun.svelte';
  import FolderList from './FolderList.svelte';
  import FolderView from './FolderView.svelte';
  import NewFolderDialog from './NewFolderDialog.svelte';
  import { store } from './store.svelte';

  let creating = $state(false);

  // L'état du résident (dossiers ouverts, apps en cours) est relu au retour du focus, et toutes
  // les 5 s tant que la fenêtre a le focus : rien quand elle est en arrière-plan.
  $effect(() => {
    const refresh = () => void store.refresh();
    let timer: ReturnType<typeof setInterval> | undefined;
    const start = () => {
      refresh();
      timer ??= setInterval(refresh, 5000);
    };
    const stop = () => {
      clearInterval(timer);
      timer = undefined;
    };
    if (document.hasFocus()) start();
    addEventListener('focus', start);
    addEventListener('blur', stop);
    return () => {
      stop();
      removeEventListener('focus', start);
      removeEventListener('blur', stop);
    };
  });

  const banner = $derived(
    store.notice ??
      (store.config && store.resident === null
        ? { severity: 'info' as const, message: t.residentAbsent }
        : store.resident?.paused
          ? { severity: 'warning' as const, message: t.paused }
          : null),
  );
</script>

<div class="shell">
  <FolderList oncreate={() => (creating = true)} />
  <main class="content">
    {#if banner}
      <InfoBar
        severity={banner.severity}
        message={banner.message}
        action={store.notice?.undo ? { label: t.undo, run: store.notice.undo } : undefined}
        dismissLabel={t.dismiss}
        ondismiss={() => (store.notice = null)}
      />
    {/if}
    {#if store.page === 'settings'}
      <Settings />
    {:else if store.page === 'activity'}
      <ActivityView />
    {:else if store.folder}
      {#key store.folder.id}
        <FolderView folder={store.folder} />
      {/key}
    {:else if store.config && !store.unreadable}
      <FirstRun oncreate={() => (creating = true)} />
    {/if}
  </main>
</div>
<NewFolderDialog bind:open={creating} />

<style>
  .shell {
    display: flex;
    block-size: 100vh;
  }
  .content {
    flex: 1;
    min-inline-size: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: var(--space-6) var(--space-8);
    overflow-y: auto;
    border-start-start-radius: var(--radius-window);
    border-inline-start: 1px solid var(--color-stroke-card);
    border-block-start: 1px solid var(--color-stroke-card);
    background: var(--color-bg-layer);
  }
</style>
