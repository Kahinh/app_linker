<script lang="ts">
  import { tick } from 'svelte';
  import AppIcon from '../lib/components/AppIcon.svelte';
  import Button from '../lib/components/Button.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import InfoBar from '../lib/components/InfoBar.svelte';
  import SegmentedControl from '../lib/components/SegmentedControl.svelte';
  import Icon from '../lib/Icon.svelte';
  import { t } from '../lib/i18n';
  import { type LaunchTarget, sameTarget } from '../lib/model';
  import { type PickerApp, isLauncher, isRunning, letterOf, search } from './search';
  import { shellIcon } from '../lib/backend';
  import { installedApps, pickFile, runningApps } from './source';

  let {
    open = $bindable(false),
    title = t.chooseApp,
    taken = [],
    mine = [],
    onpick,
  }: {
    open?: boolean;
    title?: string;
    /** Cibles déjà dans le dossier : marquées, non sélectionnables. */
    taken?: LaunchTarget[];
    /** Apps déjà configurées hors de ce dossier (onglet « Mes apps »). */
    mine?: PickerApp[];
    onpick: (app: PickerApp) => void;
  } = $props();

  type Tab = 'installed' | 'running' | 'mine';
  const uid = $props.id();

  let tab: Tab = $state('installed');
  let query = $state('');
  let installed: PickerApp[] | null = $state(null);
  let running: PickerApp[] = $state([]);
  let failed = $state(false);
  let active = $state(0);
  let input: HTMLInputElement | undefined = $state();
  let list: HTMLElement | undefined = $state();

  const mineSorted = $derived([...mine].sort((a, b) => a.name.localeCompare(b.name)));
  const source = $derived(tab === 'installed' ? (installed ?? []) : tab === 'running' ? running : mineSorted);
  const matches = $derived(search(source, query));
  const letters = $derived(!query.trim());
  const current = $derived(matches[active]?.app);
  const loading = $derived(tab === 'installed' && installed === null && !failed);
  const isTaken = (app: PickerApp) => taken.some((target) => sameTarget(target, app.launch));
  const optionId = (i: number) => `${uid}-option-${i}`;

  $effect(() => {
    if (!open) return;
    tab = 'installed';
    query = '';
    active = 0;
    failed = false;
    void installedApps().then(
      (apps) => (installed = apps),
      () => (failed = true),
    );
    void runningApps().then(
      (apps) => (running = [...apps].sort((a, b) => a.name.localeCompare(b.name))),
      () => (running = []),
    );
    void tick().then(() => input?.focus());
  });

  // Nouvelle recherche ou nouvel onglet : on repart de la première app.
  $effect(() => {
    void query;
    void tab;
    active = 0;
  });

  async function move(to: number) {
    if (!matches.length) return;
    active = Math.max(0, Math.min(matches.length - 1, to));
    await tick();
    document.getElementById(optionId(active))?.scrollIntoView({ block: 'nearest' });
  }

  function choose(app: PickerApp | undefined) {
    if (!app || isTaken(app)) return;
    onpick(app); // avant la fermeture : le parent sait encore pourquoi il a ouvert le sélecteur
    open = false;
  }

  async function browse() {
    const app = await pickFile(t.picker.browseTitle, t.picker.fileFilter);
    if (app) choose(app);
  }

  /** Flèches, pages, Entrée ; depuis la liste, une lettre saute à la première app de cette lettre. */
  function onkeydown(event: KeyboardEvent, fromList: boolean) {
    const steps: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, PageDown: 8, PageUp: -8 };
    const step = steps[event.key];
    if (step !== undefined) {
      event.preventDefault();
      void move(active + step);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      choose(current);
    } else if (fromList && (event.key === 'Home' || event.key === 'End')) {
      event.preventDefault();
      void move(event.key === 'Home' ? 0 : matches.length - 1);
    } else if (fromList && event.key.length === 1 && /[\p{L}\p{N}]/u.test(event.key)) {
      const letter = letterOf(event.key);
      const at = matches.findIndex((m) => letterOf(m.app.name) === letter);
      if (at >= 0) void move(at);
    }
  }

  function sourceOf(app: PickerApp): string {
    const kind = app.store ? t.picker.store : isLauncher(app) ? t.picker.launcher : t.picker.desktop;
    return app.publisher ? `${app.publisher} · ${kind}` : kind;
  }

  function targetText(app: PickerApp): string {
    return 'exe' in app.launch ? app.launch.exe : 'aumid' in app.launch ? app.launch.aumid : app.launch.uri;
  }
</script>

<Dialog bind:open wide {title}>
  <div class="picker">
    <div class="top">
      <label class="search">
        <Icon name="search" size={16} />
        <span class="visually-hidden">{t.picker.search}</span>
        <input
          bind:this={input}
          bind:value={query}
          type="search"
          placeholder={t.picker.search}
          role="combobox"
          aria-expanded="true"
          aria-controls="{uid}-list"
          aria-activedescendant={current ? optionId(active) : undefined}
          autocomplete="off"
          spellcheck="false"
          onkeydown={(e) => onkeydown(e, false)}
        />
      </label>
      <SegmentedControl
        label={t.chooseApp}
        bind:value={tab}
        options={[
          { value: 'installed', label: t.picker.installed },
          { value: 'running', label: t.picker.running },
          ...(mine.length ? [{ value: 'mine' as const, label: t.picker.mine }] : []),
        ]}
      />
    </div>

    {#if failed && tab === 'installed'}
      <InfoBar severity="warning" message={t.picker.failed} />
    {/if}

    <ul
      bind:this={list}
      id="{uid}-list"
      class="list"
      role="listbox"
      tabindex="0"
      aria-label={{ installed: t.picker.installed, running: t.picker.running, mine: t.picker.mine }[tab]}
      aria-activedescendant={current ? optionId(active) : undefined}
      aria-busy={loading}
      onkeydown={(e) => onkeydown(e, true)}
    >
      {#each matches as match, i (match.app.icon + targetText(match.app))}
        {@const app = match.app}
        {@const letter = letterOf(app.name)}
        {@const taken = isTaken(app)}
        {#if letters && tab !== 'running' && (i === 0 || letterOf(matches[i - 1]?.app.name ?? '') !== letter)}
          <li class="letter type-caption" role="presentation">{letter}</li>
        {/if}
        <!-- Clavier géré par la liste et le champ (aria-activedescendant), pas par chaque option. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id={optionId(i)}
          class="option"
          class:active={i === active}
          role="option"
          aria-selected={i === active}
          aria-disabled={taken}
          onclick={() => (active = i)}
          ondblclick={() => choose(app)}
        >
          <AppIcon name={app.name} load={app.icon ? () => shellIcon(app.icon) : undefined} />
          <span class="text">
            <span class="name">
              {#if match.hit}{app.name.slice(0, match.hit[0])}<span class="hit">{app.name.slice(...match.hit)}</span>{app.name.slice(match.hit[1])}{:else}{app.name}{/if}
            </span>
            <span class="secondary type-caption">{sourceOf(app)}</span>
          </span>
          {#if taken}
            <span class="tag type-caption">{t.picker.inFolder}</span>
          {:else if tab === 'installed' && isRunning(app, running)}
            <span class="tag running type-caption">{t.picker.isRunning}</span>
          {/if}
        </li>
      {/each}
    </ul>
    <p class="status secondary type-caption" role="status">
      {#if loading}
        {t.picker.loading}
      {:else if !matches.length && query.trim()}
        {t.picker.none(query.trim())}
      {:else if !matches.length && tab === 'running'}
        {t.picker.noneRunning}
      {:else if query.trim()}
        {t.picker.results(matches.length)}
      {/if}
    </p>

    <div class="detail">
      {#if current}
        <p class="path type-caption" title={targetText(current)}>{targetText(current)}</p>
        {#if isLauncher(current)}
          <p class="note type-caption"><Icon name="info" size={16} />{t.picker.launcherNote}</p>
        {/if}
      {/if}
    </div>
  </div>
  {#snippet footer()}
    <div class="browse">
      <Button variant="subtle" icon="folderOpen" onclick={browse}>{t.picker.browse}</Button>
    </div>
    <Button variant="accent" disabled={!current || isTaken(current)} onclick={() => choose(current)}>
      {t.picker.choose}
    </Button>
    <Button onclick={() => (open = false)}>{t.cancel}</Button>
  {/snippet}
</Dialog>

<style>
  .picker {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .top {
    display: flex;
    gap: var(--space-3);
    align-items: center;
    flex-wrap: wrap;
  }
  .search {
    flex: 1 1 240px;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding-inline: var(--space-3);
    min-block-size: 32px;
    border: 1px solid var(--color-stroke-control);
    border-block-end-color: var(--color-stroke-control-strong);
    border-radius: var(--radius-control);
    background: var(--color-bg-control-input);
    color: var(--color-fg-secondary);
  }
  .search:focus-within {
    border-block-end: 2px solid var(--color-accent-default);
  }
  .search input {
    flex: 1;
    min-inline-size: 0;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--color-fg-primary);
    font: inherit;
  }
  .list {
    block-size: min(360px, 50vh);
    overflow-y: auto;
    margin: 0;
    padding: var(--space-1);
    list-style: none;
    border: 1px solid var(--color-stroke-card);
    border-radius: var(--radius-card);
    background: var(--color-bg-layer);
  }
  .letter {
    position: sticky;
    inset-block-start: calc(-1 * var(--space-1));
    padding: var(--space-2) var(--space-3) var(--space-1);
    color: var(--color-fg-secondary);
    font-weight: var(--type-body-strong-weight);
    background: var(--color-bg-layer);
  }
  .option {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-1) var(--space-3);
    min-block-size: 44px;
    border-radius: var(--radius-control);
    cursor: default;
  }
  .option:hover {
    background: var(--color-bg-subtle-hover);
  }
  .option.active {
    background: var(--color-bg-subtle-press);
    box-shadow: inset 3px 0 0 var(--color-accent-default);
  }
  .option[aria-disabled='true'] {
    color: var(--color-fg-disabled);
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-inline-size: 0;
  }
  .text > span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hit {
    color: inherit;
    background: transparent;
    font-weight: var(--type-body-strong-weight);
    text-decoration: underline;
    text-decoration-color: var(--color-accent-default);
    text-underline-offset: 3px;
  }
  .tag {
    flex: none;
    padding: 0 var(--space-2);
    border-radius: var(--radius-control);
    border: 1px solid var(--color-stroke-card);
    color: var(--color-fg-secondary);
  }
  .tag.running {
    border-color: transparent;
    color: var(--color-status-success);
  }
  .status,
  .detail p {
    margin: 0;
  }
  /* Hauteurs réservées : le dialogue ne saute pas pendant la frappe. */
  .status {
    min-block-size: 1lh;
  }
  .detail {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-block-size: calc(2lh + var(--space-1));
  }
  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--color-fg-secondary);
  }
  .note {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }
  .browse {
    margin-inline-end: auto;
  }
  @media (forced-colors: active) {
    .option.active {
      outline: 2px solid Highlight;
      outline-offset: -2px;
    }
    .hit {
      text-decoration-color: CanvasText;
    }
  }
</style>
