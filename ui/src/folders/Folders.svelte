<script lang="ts">
  // Écran Dossiers : liste à gauche, dossier sélectionné à droite (#26).
  import type { DragDropEvent } from '@tauri-apps/api/webview';
  import InfoBar from '../lib/components/InfoBar.svelte';
  import { t } from '../lib/i18n';
  import { canRemove, checkUrl } from '../lib/model';
  import { inTauri } from '../lib/platform';
  import { type Shortcut, isTyping, shortcutOf } from '../lib/shortcuts';
  import type { PickerApp } from '../picker/search';
  import { describePath } from '../picker/source';
  import Settings from '../settings/Settings.svelte';
  import ActivityView from './ActivityView.svelte';
  import FirstRun from './FirstRun.svelte';
  import FolderList from './FolderList.svelte';
  import FolderView from './FolderView.svelte';
  import NewFolderDialog from './NewFolderDialog.svelte';
  import { store } from './store.svelte';

  let creating = $state(false);

  // L'état du résident (dossiers ouverts, apps en cours) est relu au retour du focus, et toutes
  // les 5 s tant que la fenêtre a le focus : rien quand elle est en arrière-plan. La
  // configuration aussi, au retour du focus, si le menu de l'icône l'a modifiée.
  $effect(() => {
    const refresh = () => void store.refresh();
    let timer: ReturnType<typeof setInterval> | undefined;
    const start = () => {
      void store.reloadIfChanged();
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

  // Raccourcis : sans effet sous une boîte de dialogue, qui gère ses propres touches.
  function onkeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || document.querySelector('dialog[open]')) return;
    const shortcut = shortcutOf(event, isTyping(event.target));
    if (shortcut && run(shortcut, event.target)) event.preventDefault();
  }

  function run(shortcut: Shortcut, target: EventTarget | null): boolean {
    const marked = (name: string) => document.querySelector<HTMLElement>(`[data-shortcut="${name}"]`);
    switch (shortcut) {
      case 'newFolder':
        creating = true;
        return true;
      case 'settings':
        store.page = 'settings';
        return true;
      case 'find':
        marked('find')?.click();
        return !!marked('find');
      case 'rename': {
        const title = marked('rename') as HTMLInputElement | null;
        title?.focus();
        title?.select();
        return !!title;
      }
      case 'remove':
        return remove(target);
      case 'close':
        void closeWindow();
        return true;
    }
  }

  /** Suppr : retire l'app dont la carte a le focus, sinon supprime le dossier choisi dans la liste. */
  function remove(target: EventTarget | null): boolean {
    if (!(target instanceof Element)) return false;
    const appId = target.closest<HTMLElement>('[data-app-id]')?.dataset.appId;
    const folderId = target.closest<HTMLElement>('[data-folder-id]')?.dataset.folderId;
    if (appId && store.folder && canRemove(store.folder, appId)) void store.removeApp(store.folder, appId);
    else if (folderId) void store.remove(folderId);
    return !!(appId || folderId);
  }

  async function closeWindow() {
    if (!inTauri) return;
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().close();
  }

  // Glisser-déposer depuis l'Explorateur : sur un dossier de la liste, ou sur le dossier affiché.
  const isAppFile = (path: string) => /\.(exe|lnk|url)$/i.test(path);
  let dragged: string[] = [];

  function folderAt({ x, y }: { x: number; y: number }): string | null {
    const hit = document.elementFromPoint(x / devicePixelRatio, y / devicePixelRatio);
    const listed = hit?.closest<HTMLElement>('[data-folder-id]')?.dataset.folderId;
    return listed ?? (store.page === 'folder' && store.folder ? store.folder.id : null);
  }

  async function ondrag(event: DragDropEvent) {
    if (event.type === 'leave') {
      store.dropTarget = null;
      return;
    }
    if (event.type === 'enter') dragged = event.paths;
    const target = dragged.some(isAppFile) ? folderAt(event.position) : null;
    store.dropTarget = event.type === 'drop' ? null : target;
    if (event.type !== 'drop' || !target) return;
    const described = await Promise.allSettled(event.paths.filter(isAppFile).map(describePath));
    const found = described.flatMap((r) => (r.status === 'fulfilled' ? [r.value] : []));
    if (found.length < event.paths.length) store.notice = { severity: 'warning', message: t.app.dropRefused };
    // Raccourci Internet vers une page : un lien du dossier, pas une app (#47).
    const isPage = (app: PickerApp) => 'uri' in app.launch && checkUrl(app.launch.uri).web;
    for (const page of found.filter(isPage)) {
      if ('uri' in page.launch) await store.addLink(target, { url: page.launch.uri, name: page.name });
    }
    const apps = found.filter((app) => !isPage(app));
    if (!apps.length || (await store.addApps(target, apps))) store.selected = target;
  }

  $effect(() => {
    if (!inTauri) return;
    let stop: (() => void) | undefined;
    let alive = true;
    void import('@tauri-apps/api/webview').then(({ getCurrentWebview }) =>
      getCurrentWebview()
        .onDragDropEvent(({ payload }) => void ondrag(payload))
        .then((unlisten) => (alive ? (stop = unlisten) : unlisten())),
    );
    return () => {
      alive = false;
      stop?.();
    };
  });

  const banner = $derived(
    store.notice ??
      (store.config && store.unreachable
        ? { severity: 'warning' as const, message: t.residentUnreachable }
        : store.config && store.resident === null
        ? { severity: 'info' as const, message: t.residentAbsent }
        : store.resident?.paused
          ? { severity: 'warning' as const, message: t.paused }
          : null),
  );
</script>

<svelte:window {onkeydown} />

<div class="shell">
  <FolderList oncreate={() => (creating = true)} />
  <main class="content">
    {#if banner}
      <!-- Survol ou focus : « Annuler » reste proposé tant qu'on s'en approche. -->
      <div
        class="banner"
        role="presentation"
        onpointerenter={() => store.holdNotice()}
        onpointerleave={() => store.resumeNotice()}
        onfocusin={() => store.holdNotice()}
        onfocusout={() => store.resumeNotice()}
      >
        <InfoBar
          severity={banner.severity}
          message={banner.message}
          action={store.notice?.undo ? { label: t.undo, run: store.notice.undo } : undefined}
          dismissLabel={t.dismiss}
          ondismiss={() => (store.notice = null)}
        />
      </div>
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
