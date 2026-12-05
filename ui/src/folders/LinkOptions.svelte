<script lang="ts">
  // Ajout d'un lien web et options communes aux liens du dossier (#47).
  import { tick } from 'svelte';
  import Button from '../lib/components/Button.svelte';
  import OptionSwitch from '../lib/components/OptionSwitch.svelte';
  import TextField from '../lib/components/TextField.svelte';
  import { testLinks } from '../lib/backend';
  import { t } from '../lib/i18n';
  import { type Folder, type Link, checkUrl, linksOf, replaceFolder } from '../lib/model';
  import { store } from './store.svelte';

  /** `adding` : formulaire d'ajout ouvert (bouton « Ajouter un lien » de la liste). */
  let { folder, adding = $bindable(false) }: { folder: Folder; adding?: boolean } = $props();

  const links = $derived(store.config ? linksOf(store.config, folder) : []);

  let url = $state('');
  let name = $state('');
  let tried = $state(false);
  /** Adresse hors web déjà signalée : le second clic confirme. */
  let confirmed = $state('');
  const check = $derived(checkUrl(url));
  const error = $derived(tried && check.problem ? t.links[check.problem] : undefined);
  const warnNotWeb = $derived(!check.problem && !check.web);
  let form: HTMLFormElement | undefined = $state();

  $effect(() => {
    if (adding) void tick().then(() => form?.querySelector('input')?.focus());
  });

  function reset() {
    url = name = confirmed = '';
    tried = false;
    adding = false;
  }

  function cancelOnEscape(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    reset();
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    tried = true;
    if (check.problem) return;
    if (warnNotWeb && confirmed !== check.url) {
      confirmed = check.url;
      return;
    }
    const link: Omit<Link, 'id'> = { url: check.url };
    if (name.trim()) link.name = name.trim();
    if (await store.addLink(folder.id, link)) reset();
  }

  const dedicated = $derived((folder.linksWindow ?? 'dedicated') === 'dedicated');
  function setDedicated(on: boolean) {
    if (!store.config) return;
    const next: Folder = { ...folder, linksWindow: on ? undefined : 'existing' };
    if (on) delete next.linksWindow;
    void store.commit(replaceFolder(store.config, next));
  }

  async function test() {
    try {
      const missing = await testLinks(links.map(({ url, browser }) => ({ url, browser })), dedicated);
      store.notice = missing.length
        ? { severity: 'warning', message: t.links.missingBrowser(missing.join(', ')) }
        : { severity: 'success', message: t.links.tested };
    } catch (e) {
      store.notice = { severity: 'critical', message: `${t.links.testFailed} ${String(e)}` };
    }
  }
</script>

{#if adding}
  <!-- Échap referme le formulaire sans fermer la fenêtre. -->
  <form id="add-link-{folder.id}" class="add" bind:this={form} onsubmit={add} novalidate>
    {#if !links.length}<p class="intro secondary type-caption">{t.links.hint}</p>{/if}
    <TextField
      label={t.links.url}
      onkeydown={cancelOnEscape}
      bind:value={url}
      {error}
      hint={warnNotWeb && confirmed === check.url ? t.links.notWeb : t.links.urlHint}
      inputmode="url"
      spellcheck="false"
      autocomplete="off"
      placeholder="https://"
    />
    <TextField label={t.links.name} onkeydown={cancelOnEscape} bind:value={name} hint={t.links.nameHint} autocomplete="off" />
    <div class="buttons">
      <Button type="submit" variant="accent" icon="add">{warnNotWeb && confirmed === check.url ? t.links.addAnyway : t.links.add}</Button>
      <Button variant="subtle" onclick={reset}>{t.cancel}</Button>
    </div>
  </form>
{/if}
{#if links.length}
  <div class="options">
    <p class="secondary type-caption">{t.links.hint}</p>
    <OptionSwitch label={t.links.newWindow} hint={t.links.newWindowHint} checked={dedicated} onchange={setDedicated} />
    <div>
      <Button icon="open" onclick={test}>{t.links.test}</Button>
    </div>
  </div>
{/if}

<style>
  .add {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
    align-items: start;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--color-stroke-card);
    border-radius: var(--radius-card);
    background: var(--color-bg-layer);
  }
  .add :global(input) {
    min-inline-size: 0;
  }
  .buttons,
  .intro {
    grid-column: 1 / -1;
    display: flex;
    gap: var(--space-2);
  }
  .options {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  @media (max-width: 640px) {
    .add {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
