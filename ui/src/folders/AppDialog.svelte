<script lang="ts">
  import Button from '../lib/components/Button.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import TextField from '../lib/components/TextField.svelte';
  import { parseDetect } from '../lib/activity';
  import { t } from '../lib/i18n';
  import { type App, foldersUsing, joinArgs, replaceApp, splitArgs } from '../lib/model';
  import { store } from './store.svelte';

  /** App à modifier ; `null` ferme le dialogue. */
  let { app = $bindable(null) }: { app: App | null } = $props();

  let name = $state('');
  let file = $state('');
  let args = $state('');
  let workingDir = $state('');
  let address = $state('');
  let forceKill = $state(true);
  let detect = $state('');
  let tried = $state(false);

  const usedIn = $derived(app && store.config ? foldersUsing(store.config, app.id).map((f) => f.name) : []);
  const problems = $derived({
    name: !name.trim(),
    file: app !== null && 'exe' in app.launch && !file.trim(),
  });

  $effect(() => {
    if (!app) return;
    const launch = app.launch;
    name = app.name;
    file = 'exe' in launch ? launch.exe : '';
    args = 'exe' in launch ? joinArgs(launch.args ?? []) : '';
    workingDir = 'exe' in launch ? (launch.workingDir ?? '') : '';
    address = 'uri' in launch ? launch.uri : '';
    forceKill = app.forceKill ?? true;
    detect = (app.detect ?? []).join(', ');
    tried = false;
  });

  function edited(current: App): App {
    const next: App = { ...current, name: name.trim() };
    // Actif par défaut (#182) : seul le refus est enregistré.
    if (forceKill) delete next.forceKill;
    else next.forceKill = false;
    const images = parseDetect(detect);
    if (images.length) next.detect = images;
    else delete next.detect;
    if ('exe' in current.launch) {
      const launch: App['launch'] = { exe: file.trim() };
      const list = splitArgs(args);
      if (list.length) launch.args = list;
      if (workingDir.trim()) launch.workingDir = workingDir.trim();
      next.launch = launch;
    } else if ('uri' in current.launch) {
      next.launch = { uri: address.trim() };
    }
    return next;
  }

  async function save() {
    tried = true;
    if (!app || !store.config || problems.name || problems.file) return;
    if (await store.commit(replaceApp(store.config, edited(app)))) app = null;
  }
</script>

<Dialog bind:open={() => app !== null, (open) => !open && (app = null)} title={t.editApp}>
  {#if app}
    <form class="form" id="edit-app" onsubmit={(e) => { e.preventDefault(); void save(); }}>
      <TextField label={t.name} bind:value={name} error={tried && problems.name ? t.app.noName : undefined} />
      {#if 'exe' in app.launch}
        <TextField label={t.app.file} bind:value={file} spellcheck="false" error={tried && problems.file ? t.app.noFile : undefined} />
        <TextField label={t.app.args} bind:value={args} spellcheck="false" hint={t.app.argsHint} />
        <TextField label={t.app.workingDir} bind:value={workingDir} spellcheck="false" hint={t.app.workingDirHint} />
      {:else if 'uri' in app.launch}
        <TextField label={t.app.address} bind:value={address} spellcheck="false" />
      {:else}
        <p class="secondary type-caption">{t.app.store} · {app.launch.aumid}</p>
      {/if}
      {#if !('uri' in app.launch)}
        <TextField label={t.app.detect} bind:value={detect} spellcheck="false" hint={t.app.detectHint} />
        <div class="option">
          <Switch label={t.app.forceKill} bind:checked={forceKill} />
          <p class="secondary type-caption">{t.app.forceKillHint}</p>
        </div>
      {/if}
      {#if usedIn.length}<p class="secondary type-caption">{t.app.usedIn(usedIn.join(', '))}</p>{/if}
    </form>
  {/if}
  {#snippet footer()}
    <Button variant="accent" type="submit" form="edit-app">{t.app.save}</Button>
    <Button onclick={() => (app = null)}>{t.cancel}</Button>
  {/snippet}
</Dialog>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .option {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
</style>
