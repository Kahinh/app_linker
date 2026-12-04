<script lang="ts">
  // Premier lancement (#59) : créer un premier dossier à partir des apps ouvertes, en deux gestes.
  import { shellIcon } from '../lib/backend';
  import AppIcon from '../lib/components/AppIcon.svelte';
  import Button from '../lib/components/Button.svelte';
  import SegmentedControl from '../lib/components/SegmentedControl.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import { listOf, t } from '../lib/i18n';
  import { type Config, type Mode, closePolicy, closeScope, folderFromDraft, sameTarget, withPickedApp } from '../lib/model';
  import AppPicker from '../picker/AppPicker.svelte';
  import type { PickerApp } from '../picker/search';
  import { runningApps } from '../picker/source';
  import { store } from './store.svelte';

  let { oncreate }: { oncreate: () => void } = $props();

  /** Apps proposées : ouvertes en ce moment, plus celles choisies parmi les apps installées. */
  let offered: PickerApp[] = $state([]);
  let chosen: PickerApp[] = $state([]);
  let mode: Mode = $state('main');
  let picking = $state(false);

  $effect(() => {
    void runningApps().then(
      (apps) => (offered = [...apps].sort((a, b) => a.name.localeCompare(b.name))),
      () => {},
    );
  });

  const isChosen = (app: PickerApp) => chosen.some((c) => sameTarget(c.launch, app.launch));
  const example = $derived(
    mode === 'main' && chosen[0]
      ? t.firstRun.exampleMain(chosen[0].name, listOf(chosen.slice(1).map((a) => a.name)))
      : t.firstRun.exampleGroup,
  );

  function toggle(app: PickerApp, on: boolean) {
    chosen = on ? [...chosen, app] : chosen.filter((c) => !sameTarget(c.launch, app.launch));
  }

  function pick(app: PickerApp) {
    if (!offered.some((o) => sameTarget(o.launch, app.launch))) offered = [...offered, app];
    if (!isChosen(app)) chosen = [...chosen, app];
  }

  async function create() {
    if (!store.config || chosen.length < 2) return;
    let config: Config = store.config;
    const items: string[] = [];
    for (const app of chosen) {
      const result = withPickedApp(config, app);
      config = result.config;
      items.push(result.id);
    }
    const draft = {
      name: chosen[0]?.name ?? '',
      mode,
      items,
      mainApp: mode === 'main' ? items[0] : undefined,
      closePolicy: closePolicy({ mode }),
      closeScope: closeScope({ mode }),
    };
    const folder = folderFromDraft(draft, config.folders.map((f) => f.id));
    if (await store.commit({ ...config, folders: [...config.folders, folder] })) store.selected = folder.id;
  }

  function setStartup(on: boolean) {
    if (store.config) void store.commit({ ...store.config, settings: { ...store.config.settings, startWithWindows: on } });
  }
</script>

<div class="first-run">
  <header>
    <h1 class="type-title">{t.noFolders}</h1>
    <p class="secondary">{t.firstRun.intro}</p>
  </header>

  <section class="card" aria-labelledby="first-run-running">
    <h2 id="first-run-running" class="section type-caption">{t.firstRun.running}</h2>
    {#if offered.length}
      <ul>
        {#each offered as app (app.icon + JSON.stringify(app.launch))}
          <li>
            <label>
              <input type="checkbox" checked={isChosen(app)} onchange={(e) => toggle(app, e.currentTarget.checked)} />
              <AppIcon name={app.name} size={24} load={() => shellIcon(app.icon)} />
              <span class="name">{app.name}</span>
              {#if mode === 'main' && chosen[0] && sameTarget(chosen[0].launch, app.launch) && chosen.length > 1}
                <span class="badge type-caption">{t.isMain}</span>
              {/if}
            </label>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="secondary type-caption">{t.firstRun.noneRunning}</p>
    {/if}
    <div>
      <Button variant="subtle" icon="search" data-shortcut="find" onclick={() => (picking = true)}>{t.firstRun.allApps}</Button>
    </div>

    {#if chosen.length >= 2}
      <SegmentedControl
        label={t.howLinked}
        bind:value={mode}
        options={[
          { value: 'main', label: t.modeMain, icon: 'arrowRight' },
          { value: 'group', label: t.modeGroup, icon: 'arrowRepeat' },
        ]}
      />
      <p class="example">{example}</p>
    {/if}

    <div class="actions">
      <Button variant="accent" disabled={chosen.length < 2} onclick={create}>{t.create}</Button>
      <Button variant="subtle" onclick={oncreate}>{t.newFolder}…</Button>
    </div>
  </section>

  {#if store.config}
    <div class="startup">
      <Switch label={t.firstRun.startup} checked={store.config.settings.startWithWindows} onchange={setStartup} />
      <p class="secondary type-caption">{t.firstRun.startupHint}</p>
    </div>
  {/if}
</div>

<AppPicker bind:open={picking} taken={chosen.map((a) => a.launch)} onpick={pick} />

<style>
  .first-run {
    margin: auto;
    inline-size: min(520px, 100%);
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }
  header {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  h1,
  p {
    margin: 0;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    border: 1px solid var(--color-stroke-card);
    border-radius: var(--radius-card);
    background: var(--color-bg-layer-alt);
    box-shadow: var(--shadow-card);
  }
  .section {
    margin: 0;
    color: var(--color-fg-secondary);
    font-weight: var(--type-body-strong-weight);
    text-transform: uppercase;
    letter-spacing: 0.02em;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    max-block-size: 280px;
    overflow-y: auto;
  }
  label {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-block-size: 40px;
    padding-inline: var(--space-2);
    border-radius: var(--radius-control);
  }
  label:hover {
    background: var(--color-bg-subtle-hover);
  }
  input[type='checkbox'] {
    inline-size: 16px;
    block-size: 16px;
    margin: 0;
    accent-color: var(--color-accent-default);
  }
  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .badge {
    padding: 0 var(--space-2);
    border-radius: var(--radius-control);
    color: var(--color-accent-fg);
    background: var(--color-accent-default);
  }
  .example {
    color: var(--color-fg-secondary);
  }
  .actions {
    display: flex;
    gap: var(--space-2);
    justify-content: flex-start;
  }
  .startup {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
</style>
