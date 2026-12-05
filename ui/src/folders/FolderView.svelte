<script lang="ts">
  import AppCard from '../lib/components/AppCard.svelte';
  import Button from '../lib/components/Button.svelte';
  import SegmentedControl from '../lib/components/SegmentedControl.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import { lastFailure } from '../lib/activity';
  import { tick } from 'svelte';
  import { iconLoader, missingFiles } from '../lib/backend';
  import Icon from '../lib/Icon.svelte';
  import { t } from '../lib/i18n';
  import {
    type App,
    type Config,
    type Folder,
    type Mode,
    canRemove,
    closePolicy,
    closeScope,
    linkedOf,
    moveFolder,
    moveLinked,
    replaceFolder,
    targetOf,
    withClose,
    withMode,
  } from '../lib/model';
  import AppPicker from '../picker/AppPicker.svelte';
  import { type PickerApp, fromConfig } from '../picker/search';
  import AppDialog from './AppDialog.svelte';
  import CloseOptions from './CloseOptions.svelte';
  import CopyFolderDialog from './CopyFolderDialog.svelte';
  import DiscoverDialog from './DiscoverDialog.svelte';
  import LinkOptions from './LinkOptions.svelte';
  import LinkRows from './LinkRows.svelte';
  import TriggerOptions from './TriggerOptions.svelte';
  import WindowsOptions from './WindowsOptions.svelte';
  import { store } from './store.svelte';

  let { folder }: { folder: Folder } = $props();

  const config = $derived(store.config);
  const live = $derived(store.stateOf(folder.id));
  const isOpen = $derived((live?.phase ?? 'idle') !== 'idle');
  const appOf = (id: string) => config?.apps.find((a) => a.id === id);
  const nameOf = (id: string) => appOf(id)?.name ?? id;
  const mainName = $derived(folder.mainApp ? nameOf(folder.mainApp) : undefined);
  const linked = $derived(linkedOf(folder));
  const index = $derived(config?.folders.findIndex((f) => f.id === folder.id) ?? -1);
  const status = { running: t.running, launchedByUs: '' };
  const runningCount = $derived(live?.running.length ?? 0);
  const pill = $derived(
    !folder.enabled
      ? { tone: 'off', label: t.off }
      : isOpen
        ? { tone: 'open', label: runningCount ? `${t.open} · ${t.runningCount(runningCount)}` : t.open }
        : { tone: 'idle', label: t.closed },
  );
  let addingLink = $state(false);
  let appsSection: HTMLElement | undefined = $state();
  // Le formulaire refermé, le focus revient au bouton qui l'a ouvert.
  let wasAdding = false;
  $effect(() => {
    if (wasAdding && !addingLink) appsSection?.querySelector<HTMLElement>('[data-add-link]')?.focus();
    wasAdding = addingLink;
  });

  let draftName = $state('');
  $effect(() => {
    draftName = folder.name;
  });

  function save(next: Folder) {
    if (config) void store.commit(replaceFolder(config, next));
  }

  /** Rôle de l'app attendue du sélecteur ; `null` quand il est fermé. */
  let picking: 'main' | 'linked' | null = $state(null);

  let editing: App | null = $state(null);
  let copying = $state(false);
  let discovering: App | null = $state(null);
  const hasProfiles = $derived((config?.profiles?.length ?? 0) > 1);
  let missing: string[] = $state([]);

  const mine = $derived(config?.apps.filter((a) => !folder.items.includes(a.id)).map(fromConfig) ?? []);

  function pick(picked: PickerApp) {
    if (picking) void store.addApps(folder.id, [picked], picking);
  }

  // Apps désinstallées ou déplacées : vérifié à l'affichage du dossier et à chaque modification.
  // Clé texte : une modification qui ne touche aucun chemin ne relance pas la vérification.
  const exePaths = $derived(
    folder.items
      .flatMap((id) => {
        const launch = appOf(id)?.launch;
        return launch && 'exe' in launch ? [launch.exe] : [];
      })
      .join('\n'),
  );
  $effect(() => {
    const paths = exePaths ? exePaths.split('\n') : [];
    let current = true;
    void missingFiles(paths).then(
      (found) => current && (missing = found),
      () => {},
    );
    return () => {
      current = false;
    };
  });
  const isMissing = (app: App | undefined) => !!app && 'exe' in app.launch && missing.includes(app.launch.exe);

  /** Problème à montrer sur la carte : fichier introuvable, sinon dernier échec de lancement. */
  function problemOf(app: App | undefined): string | undefined {
    if (!app) return undefined;
    if (isMissing(app)) return t.app.missing;
    const failure = lastFailure(store.activity, app.id);
    if (!failure) return undefined;
    const title = failure.what === 'launch_failed' ? t.activity.card.launch_failed : t.activity.card.not_detected;
    return failure.reason ? t.activity.because(title, failure.reason) : `${title}. ${t.activity.notDetectedHint}`;
  }
  const canRetry = $derived(folder.enabled && !!store.resident && !store.resident.paused);

  // Réordonner les apps liées : poignée à la souris (événements pointeur : le glisser-déposer
  // HTML est réservé aux fichiers par WebView2) ou au clavier (flèches haut et bas).
  type Drag = { id: string; from: number; startY: number; dy: number; mids: number[]; slot: number; to: number };
  let drag = $state<Drag | null>(null);
  let announce = $state('');
  let list: HTMLElement | undefined = $state();

  async function place(id: string, to: number) {
    const next = moveLinked(folder, id, to);
    if (next !== folder) save(next);
    const order = linkedOf(next);
    announce = t.moved(nameOf(id), order.indexOf(id) + 1, order.length);
    await tick();
    list?.querySelector<HTMLElement>(`[data-app-id="${CSS.escape(id)}"] .grip`)?.focus();
  }

  function gripKey(event: KeyboardEvent, id: string, index: number) {
    if (event.key === 'Escape' && drag) {
      event.preventDefault(); // annule le glisser, ne ferme pas la fenêtre
      endDrag(true);
      return;
    }
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (step === undefined || drag) return;
    event.preventDefault();
    void place(id, index + step);
  }

  function startDrag(event: PointerEvent, id: string, index: number) {
    if (event.button !== 0 || !list) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    const rects = [...list.children].map((li) => li.getBoundingClientRect());
    const mids = rects.map((r) => r.top + r.height / 2);
    const gap = (rects[1]?.top ?? 0) - (rects[0]?.bottom ?? 0);
    const slot = (rects[index]?.height ?? 0) + Math.max(0, gap);
    drag = { id, from: index, startY: event.clientY, dy: 0, mids, slot, to: index };
  }

  function moveDrag(event: PointerEvent) {
    if (!drag) return;
    // Bornée à la liste : la carte ne recouvre ni les titres ni les boutons voisins.
    const first = (drag.mids[0] ?? 0) - (drag.mids[drag.from] ?? 0);
    const last = (drag.mids.at(-1) ?? 0) - (drag.mids[drag.from] ?? 0);
    const dy = Math.max(first, Math.min(last, event.clientY - drag.startY));
    const centre = (drag.mids[drag.from] ?? 0) + dy;
    // Nouvelle place : le nombre d'autres cartes dont le milieu est au-dessus du milieu déplacé.
    // (au-dessous, l'égalité compte : la borne amène pile sur le milieu de la dernière carte).
    const from = drag.from;
    const to = drag.mids.filter((mid, i) => (i < from ? mid < centre : i > from && mid <= centre)).length;
    drag = { ...drag, dy, to };
  }

  function endDrag(cancelled = false) {
    if (!drag) return;
    const { id, from, to } = drag;
    drag = null;
    if (!cancelled && to !== from) void place(id, to);
  }

  /**
   * Décalage visuel pendant le glisser : la carte suit le pointeur, celles qu'elle dépasse lui
   * cèdent la place. L'ordre du DOM ne change qu'au lâcher (déplacer le nœud perdrait le pointeur).
   */
  function offset(index: number): number {
    if (!drag) return 0;
    const { from, to, dy, slot } = drag;
    if (index === from) return dy;
    if (from < to && index > from && index <= to) return -slot;
    if (to < from && index >= to && index < from) return slot;
    return 0;
  }

  function rename() {
    const name = draftName.trim();
    if (!name) draftName = folder.name;
    else if (name !== folder.name) save({ ...folder, name });
  }
</script>

<section class="folder" aria-labelledby="folder-title">
  {#if store.dropTarget === folder.id}<p class="drop type-body-strong" role="status">{t.app.drop}</p>{/if}
  <header class="header">
    <div class="identity">
      <label class="visually-hidden" for="folder-title">{t.name}</label>
      <input
        id="folder-title"
        data-shortcut="rename"
        class="title type-subtitle"
        bind:value={draftName}
        onblur={rename}
        onkeydown={(e) => {
          if (e.key === 'Enter') (e.currentTarget as HTMLInputElement).blur();
          if (e.key === 'Escape') draftName = folder.name;
        }}
        spellcheck="false"
        autocomplete="off"
      />
      <span class="pill type-caption {pill.tone}">{pill.label}</span>
      <span class="actions">
        <Button variant="subtle" icon="chevronUp" label={t.moveUp} disabled={index <= 0}
          onclick={() => config && store.commit(moveFolder(config, folder.id, -1))} />
        <Button variant="subtle" icon="chevronDown" label={t.moveDown}
          disabled={index < 0 || index >= (config?.folders.length ?? 0) - 1}
          onclick={() => config && store.commit(moveFolder(config, folder.id, 1))} />
        {#if hasProfiles}
          <Button variant="subtle" icon="copy" label={t.profiles.copy} onclick={() => (copying = true)} />
        {/if}
        <Button variant="subtle" icon="delete" label={t.deleteFolder} onclick={() => store.remove(folder.id)} />
      </span>
    </div>
    <div class="toolbar">
      <SegmentedControl
        label={t.modeLabel}
        value={folder.mode}
        options={[
          { value: 'main', label: t.modeMain, icon: 'arrowRight' },
          { value: 'group', label: t.modeGroup, icon: 'arrowRepeat' },
        ]}
        onchange={(mode: Mode) => save(withMode(folder, mode))}
      />
      <Switch label={t.enabled} checked={folder.enabled} onchange={(enabled) => save({ ...folder, enabled })} />
      <Button
        variant="accent"
        disabled={!folder.enabled || !store.resident || store.resident.paused}
        onclick={() => store.act(folder.id, !isOpen)}
      >
        {isOpen ? t.closeFolder : t.openFolder}
      </Button>
    </div>
    <p class="secondary hint">
      {folder.mode === 'group' ? t.modeGroupHint : mainName ? t.modeMainHint(mainName) : t.modeMainHintNone}
    </p>
  </header>

  <div class="body">
    <section class="apps" bind:this={appsSection} aria-labelledby="apps-{folder.id}">
      <div class="list-head">
        <h3 id="apps-{folder.id}" class="eyebrow">{t.appsAndLinks}</h3>
        <Button icon="add" data-shortcut="find" onclick={() => (picking = 'linked')}>{t.chooseApp}</Button>
        <Button
          icon="link"
          data-add-link
          aria-expanded={addingLink}
          aria-controls="add-link-{folder.id}"
          onclick={() => (addingLink = true)}>{t.links.adding}</Button
        >
      </div>
      <div class="table">
      {#if folder.mode === 'main' && folder.mainApp}
        {@const main = appOf(folder.mainApp)}
        <ul class="cards" class:reorderable={linked.length > 1}>
          <li data-app-id={folder.mainApp}>
            <AppCard
              name={nameOf(folder.mainApp)}
              detail={main ? targetOf(main) : ''}
              loadIcon={iconLoader(main)}
              warning={problemOf(main)}
              running={live?.running.includes(folder.mainApp)}
              statusText={status}
              badge={t.isMain}
            >
              {#snippet actions()}
                <Button variant="subtle" onclick={() => (picking = 'main')}>{t.changeMain}</Button>
                {#if main}<Button variant="subtle" icon="edit" label={t.editApp} onclick={() => (editing = main)} />{/if}
              {/snippet}
            </AppCard>
          </li>
        </ul>
      {/if}
      <ul class="cards" class:reorderable={linked.length > 1} bind:this={list}>
        {#each linked as id, i (id)}
          {@const app = appOf(id)}
          <li data-app-id={id} class:dragging={drag?.id === id} class:shifting={!!drag && drag.id !== id}
            style:translate={drag ? `0 ${offset(i)}px` : undefined}>
            {#if linked.length > 1}
              <button
                class="grip"
                aria-label={t.moveApp(nameOf(id))}
                aria-describedby="move-hint"
                title={t.moveHint}
                onkeydown={(e) => gripKey(e, id, i)}
                onpointerdown={(e) => startDrag(e, id, i)}
                onpointermove={moveDrag}
                onpointerup={() => endDrag()}
                onpointercancel={() => endDrag(true)}
                onlostpointercapture={() => endDrag(true)}
              >
                <Icon name="reorder" size={16} />
              </button>
            {/if}
            <AppCard
              name={nameOf(id)}
              detail={app ? targetOf(app) : ''}
              loadIcon={iconLoader(app)}
              warning={problemOf(app)}
              running={live?.running.includes(id)}
              statusText={status}
            >
              {#snippet actions()}
                {#if app && lastFailure(store.activity, id)?.what === 'not_detected'}
                  <Button variant="subtle" onclick={() => (discovering = app)}>{t.discover.action}</Button>
                {:else if app && canRetry && lastFailure(store.activity, id)}
                  <Button variant="subtle" onclick={() => store.act(folder.id, true)}>{t.activity.retry}</Button>
                {/if}
                {#if folder.mode === 'main'}
                  <Button variant="subtle" icon="arrowUp" label={t.chooseMain} onclick={() => save({ ...folder, mainApp: id })} />
                {/if}
                {#if app}<Button variant="subtle" icon="edit" label={t.editApp} onclick={() => (editing = app)} />{/if}
                <Button
                  variant="subtle"
                  icon="dismiss"
                  label={t.removeFromFolder}
                  disabled={!canRemove(folder, id)}
                  onclick={() => store.removeApp(folder, id)}
                />
              {/snippet}
            </AppCard>
          </li>
        {/each}
      </ul>
      <ul class="cards" class:reorderable={linked.length > 1}>
        <LinkRows {folder} />
      </ul>
      </div>
      <p id="move-hint" class="visually-hidden">{t.moveHint}</p>
      <p class="visually-hidden" role="status">{announce}</p>
      <LinkOptions {folder} bind:adding={addingLink} />
    </section>

    <aside class="side">
      <CloseOptions
        name="close-{folder.id}"
        mode={folder.mode}
        policy={closePolicy(folder)}
        scope={closeScope(folder)}
        {mainName}
        delayMs={folder.closeDelayMs ?? config?.settings.closeDelayMs}
        onchange={(policy, scope) => save(withClose(folder, policy, scope))}
      />
      <TriggerOptions {folder} {mainName} onchange={save} />
      <WindowsOptions {folder} apps={folder.items.flatMap((id) => appOf(id) ?? [])} onchange={save} />
    </aside>
  </div>
</section>

<AppPicker
  bind:open={() => picking !== null, (open) => !open && (picking = null)}
  title={picking === 'main' ? t.changeMain : t.chooseApp}
  taken={folder.items.flatMap((id) => appOf(id)?.launch ?? [])}
  {mine}
  onpick={pick}
/>

<AppDialog bind:app={editing} />
<CopyFolderDialog bind:open={copying} {folder} />
<DiscoverDialog bind:app={discovering} />

<style>
  .folder {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-inline-size: 0;
  }
  .drop {
    position: absolute;
    inset: calc(-1 * var(--space-3));
    z-index: 1;
    display: grid;
    place-items: center;
    margin: 0;
    border: 2px dashed var(--color-accent-default);
    border-radius: var(--radius-card);
    background: color-mix(in srgb, var(--color-bg-base) 85%, transparent);
    pointer-events: none;
  }
  .header {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding-block-end: var(--space-4);
    border-block-end: 1px solid var(--color-stroke-divider);
  }
  .identity {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-inline-size: 0;
  }
  .actions {
    display: flex;
    gap: var(--space-1);
    margin-inline-start: auto;
  }
  .title {
    min-inline-size: 0;
    margin: 0;
    padding: 0 var(--space-1);
    margin-inline-start: calc(-1 * var(--space-1));
    border: 1px solid transparent;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--color-fg-primary);
    font-family: inherit;
    field-sizing: content;
    min-inline-size: 4ch;
    max-inline-size: 28ch;
  }
  .title:hover {
    background: var(--color-bg-subtle-hover);
  }
  .title:focus-visible {
    background: var(--color-bg-control-input);
    border-color: var(--color-stroke-control);
    border-block-end: 2px solid var(--color-accent-default);
    outline: none;
  }
  .pill {
    flex: none;
    padding: 2px var(--space-2);
    border-radius: 999px;
    font-weight: var(--type-body-strong-weight);
    color: var(--color-fg-secondary);
    background: var(--color-bg-subtle-hover);
  }
  .pill.open {
    color: var(--color-status-running);
    background: var(--color-status-running-bg);
  }
  .hint {
    margin: 0;
  }
  .toolbar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  .body {
    display: flex;
    gap: var(--space-4);
    align-items: flex-start;
    flex-wrap: wrap;
  }
  .apps {
    flex: 1 1 400px;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-inline-size: 0;
  }
  .list-head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .list-head > .eyebrow {
    flex: 1;
  }
  /* Une seule liste à l'écran : app principale, apps, puis liens web, séparés d'un filet. */
  .table {
    border: 1px solid var(--color-stroke-card);
    border-radius: var(--radius-card);
    background: var(--color-bg-layer);
    box-shadow: var(--shadow-card);
  }
  .cards {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  /* `:has` plutôt que `:empty` : les ancres de Svelte ne doivent pas décider des filets. */
  .table > .cards:not(:has(> :global(li))) {
    display: none;
  }
  .cards > :global(li) {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    border-block-start: 1px solid var(--color-stroke-divider);
  }
  .cards > :global(li:first-child) {
    border-block-start: 0;
  }
  .table > .cards:has(> :global(li)) ~ .cards > :global(li:first-child) {
    border-block-start: 1px solid var(--color-stroke-divider);
  }
  /* Lignes sans poignée alignées sur celles qui en ont une (marge, poignée, écart). */
  .reorderable > :global(li:not(:has(.grip))) {
    padding-inline-start: 28px;
  }
  .cards > :global(li) > :global(.card) {
    flex: 1;
    min-inline-size: 0;
  }
  .cards > li.shifting {
    transition: translate var(--motion-normal) var(--motion-decelerate);
  }
  .cards > li.dragging {
    position: relative;
    z-index: 1;
    border-radius: var(--radius-card);
    background: var(--color-bg-layer-alt); /* opaque : rien ne transparaît sous la ligne soulevée */
    box-shadow: var(--shadow-flyout);
  }
  .grip {
    display: grid;
    place-items: center;
    inline-size: 20px;
    block-size: 40px;
    margin-inline-start: var(--space-1);
    padding: 0;
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--color-fg-secondary);
    cursor: grab;
    touch-action: none;
  }
  .grip:hover {
    background: var(--color-bg-subtle-hover);
  }
  .dragging .grip {
    cursor: grabbing;
  }
  .side {
    flex: 1 1 300px;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
</style>
