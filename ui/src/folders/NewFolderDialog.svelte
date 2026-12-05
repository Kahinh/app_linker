<script lang="ts">
  import Button from '../lib/components/Button.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import AppIcon from '../lib/components/AppIcon.svelte';
  import InfoBar from '../lib/components/InfoBar.svelte';
  import { iconLoader } from '../lib/backend';
  import SegmentedControl from '../lib/components/SegmentedControl.svelte';
  import TextField from '../lib/components/TextField.svelte';
  import { t } from '../lib/i18n';
  import {
    type App,
    type ClosePolicy,
    type CloseScope,
    type FolderDraft,
    type Mode,
    closePolicy,
    closeScope,
    draftProblems,
    folderFromDraft,
    withPickedApp,
  } from '../lib/model';
  import AppPicker from '../picker/AppPicker.svelte';
  import type { PickerApp } from '../picker/search';
  import OptionSwitch from '../lib/components/OptionSwitch.svelte';
  import CloseOptions from './CloseOptions.svelte';
  import { autoHint } from './TriggerOptions.svelte';
  import { store } from './store.svelte';

  let { open = $bindable(false) }: { open?: boolean } = $props();

  let name = $state('');
  let mode: Mode = $state('main');
  let items: string[] = $state([]);
  let mainApp: string | undefined = $state();
  let policy: ClosePolicy | undefined = $state();
  let scope: CloseScope | undefined = $state();
  let autoLaunch = $state(true);
  let tried = $state(false);
  /** Apps choisies dans le sélecteur, ajoutées à la configuration avec le dossier. */
  let added: App[] = $state([]);
  let picking = $state(false);
  /** Échec de l'enregistrement, montré dans le dialogue (la page derrière est masquée). */
  let failure: string | undefined = $state();

  // Valeurs par défaut du mode tant que l'utilisateur n'a rien choisi.
  const draft: FolderDraft = $derived({
    name,
    mode,
    items,
    mainApp: mode === 'main' ? (mainApp ?? items[0]) : undefined,
    closePolicy: policy ?? closePolicy({ mode }),
    closeScope: scope ?? closeScope({ mode, closePolicy: policy }),
    autoLaunch,
  });
  const problems = $derived(draftProblems(draft));
  const apps = $derived([...(store.config?.apps ?? []), ...added]);
  const mainName = $derived(apps.find((a) => a.id === draft.mainApp)?.name);

  $effect(() => {
    if (open) {
      name = '';
      mode = 'main';
      items = [];
      added = [];
      mainApp = policy = scope = failure = undefined;
      tried = false;
      autoLaunch = true;
    }
  });

  function setMode(next: Mode) {
    mode = next;
    policy = scope = undefined;
  }

  function toggle(id: string, checked: boolean) {
    items = checked ? [...items, id] : items.filter((i) => i !== id);
    if (!checked && mainApp === id) mainApp = undefined;
  }

  function pick(picked: PickerApp) {
    if (!store.config) return;
    const { config, id } = withPickedApp({ ...store.config, apps }, picked);
    added = config.apps.slice(store.config.apps.length);
    if (!items.includes(id)) items = [...items, id];
  }

  async function create() {
    tried = true;
    if (problems.length || !store.config) return;
    const folder = folderFromDraft(draft, store.config.folders.map((f) => f.id));
    if (await store.commit({ ...store.config, apps, folders: [...store.config.folders, folder] })) {
      store.selected = folder.id;
      open = false;
    } else {
      failure = store.notice?.message;
      store.notice = null;
    }
  }
</script>

<Dialog bind:open wide title={t.newFolder}>
  {#if failure}
    <InfoBar severity="critical" message={failure} dismissLabel={t.dismiss} ondismiss={() => (failure = undefined)} />
  {/if}
  <form class="form" id="new-folder" onsubmit={(e) => { e.preventDefault(); void create(); }}>
    <TextField label={t.name} bind:value={name} error={tried && problems.includes('name') ? t.problem.name : undefined} />
    <div class="field">
      <span aria-hidden="true">{t.howLinked}</span>
      <SegmentedControl
        label={t.howLinked}
        value={mode}
        options={[
          { value: 'main', label: t.modeMain, icon: 'arrowRight', hint: t.modeMainHintNone },
          { value: 'group', label: t.modeGroup, icon: 'arrowRepeat', hint: t.modeGroupHint },
        ]}
        onchange={setMode}
      />
    </div>
    <div class="columns">
      <fieldset class="apps">
        <legend>{t.chooseApps}</legend>
        {#if apps.length === 0}
          <p class="secondary type-caption">{t.noAppsYet}</p>
        {/if}
        <ul>
          {#each apps as app (app.id)}
            {@const checked = items.includes(app.id)}
            <li class="app">
              <label class="check">
                <input type="checkbox" {checked} onchange={(e) => toggle(app.id, e.currentTarget.checked)} />
                <AppIcon name={app.name} size={28} load={iconLoader(app)} />
                <span class="app-name">{app.name}</span>
              </label>
              {#if mode === 'main' && checked}
                {#if draft.mainApp === app.id}
                  <span class="badge type-caption">{t.isMain}</span>
                {:else}
                  <Button variant="subtle" onclick={() => (mainApp = app.id)}>{t.chooseMain}</Button>
                {/if}
              {/if}
            </li>
          {/each}
        </ul>
        <div class="add">
          <Button icon="add" onclick={() => (picking = true)}>{t.chooseApp}</Button>
        </div>
        {#if tried && problems.includes('items')}<p class="error type-caption" role="alert">{t.problem.items}</p>{/if}
        {#if tried && !problems.includes('items') && problems.includes('mainApp')}
          <p class="error type-caption" role="alert">{t.problem.mainApp}</p>
        {/if}
      </fieldset>
      <div class="close">
        <CloseOptions
          name="close-new"
          {mode}
          policy={draft.closePolicy}
          scope={draft.closeScope}
          {mainName}
          onchange={(p, s) => {
            policy = p;
            scope = s;
          }}
        />
        <div class="panel">
          <OptionSwitch
            label={t.trigger.auto}
            hint={autoHint(autoLaunch, mode, mainName)}
            checked={autoLaunch}
            onchange={(on) => (autoLaunch = on)}
          />
        </div>
        <p class="secondary type-caption">{t.editableLater}</p>
      </div>
    </div>
  </form>
  {#snippet footer()}
    <Button variant="accent" type="submit" form="new-folder">{t.create}</Button>
    <Button onclick={() => (open = false)}>{t.cancel}</Button>
  {/snippet}
</Dialog>

<AppPicker
  bind:open={picking}
  taken={apps.filter((a) => items.includes(a.id)).map((a) => a.launch)}
  onpick={pick}
/>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .columns {
    display: flex;
    gap: var(--space-4);
    align-items: flex-start;
    flex-wrap: wrap;
  }
  .apps {
    flex: 1 1 280px;
    margin: 0;
    padding: 0;
    border: 0;
    min-inline-size: 0;
  }
  legend {
    padding: 0;
    margin-block-end: var(--space-2);
  }
  .add {
    margin-block-start: var(--space-2);
  }
  ul:empty {
    display: none;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--color-stroke-card);
    border-radius: var(--radius-card);
    background: var(--color-bg-layer);
  }
  .app {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-3);
    min-block-size: 44px;
  }
  .app + .app {
    border-block-start: 1px solid var(--color-stroke-divider);
  }
  .check {
    flex: 1;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-inline-size: 0;
  }
  input[type='checkbox'] {
    inline-size: 16px;
    block-size: 16px;
    margin: 0;
    accent-color: var(--color-accent-default);
  }
  .app-name {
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
  .close {
    flex: 1 1 300px;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .close p,
  .error {
    margin: 0;
  }
  .error {
    margin-block-start: var(--space-2);
    color: var(--color-status-critical);
  }
</style>
