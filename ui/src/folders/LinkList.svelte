<script lang="ts">
  // Liens web du dossier (#47) : ouverts après les apps à chaque activation, jamais fermés.
  import AppCard from '../lib/components/AppCard.svelte';
  import Button from '../lib/components/Button.svelte';
  import Select from '../lib/components/Select.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import TextField from '../lib/components/TextField.svelte';
  import { type Browser, installedBrowsers, shellIcon, testLinks } from '../lib/backend';
  import { t } from '../lib/i18n';
  import { type Folder, type Link, checkUrl, linkLabel, linksOf, replaceLink } from '../lib/model';
  import { store } from './store.svelte';

  let { folder }: { folder: Folder } = $props();

  const links = $derived(store.config ? linksOf(store.config, folder) : []);
  let browsers: Browser[] = $state([]);
  $effect(() => {
    void installedBrowsers().then((found) => (browsers = found));
  });
  const browserOf = (link: Link) => browsers.find((b) => b.id.toLowerCase() === link.browser?.toLowerCase());
  const choices = $derived([
    { value: '', label: t.links.defaultBrowser },
    ...browsers.map((b) => ({ value: b.id, label: b.name })),
  ]);

  /** « Firefox · 2 onglets » : un seul navigateur pour tous les liens. */
  const summary = $derived.by(() => {
    const ids = new Set(links.map((l) => l.browser?.toLowerCase() ?? ''));
    if (links.length < 2 || ids.size !== 1) return '';
    const first = links[0];
    return t.links.summary(first && browserOf(first) ? (browserOf(first)?.name ?? '') : t.links.defaultBrowser, links.length);
  });

  let url = $state('');
  let name = $state('');
  let tried = $state(false);
  /** Adresse hors web déjà signalée : le second clic confirme. */
  let confirmed = $state('');
  const check = $derived(checkUrl(url));
  const error = $derived(tried && check.problem ? t.links[check.problem] : undefined);
  const warnNotWeb = $derived(!check.problem && !check.web);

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
    if (await store.addLink(folder.id, link)) {
      url = name = confirmed = '';
      tried = false;
    }
  }

  function setBrowser(link: Link, id: string) {
    if (!store.config) return;
    const next: Link = { ...link, browser: id || undefined };
    if (!id) delete next.browser;
    void store.commit(replaceLink(store.config, next));
  }

  const dedicated = $derived((folder.linksWindow ?? 'dedicated') === 'dedicated');
  function setDedicated(on: boolean) {
    if (!store.config) return;
    const next: Folder = { ...folder, linksWindow: on ? undefined : 'existing' };
    if (on) delete next.linksWindow;
    void store.commit({ ...store.config, folders: store.config.folders.map((f) => (f.id === folder.id ? next : f)) });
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

  function iconFor(link: Link): (() => Promise<string | null>) | undefined {
    const exe = browserOf(link)?.exe;
    return exe ? () => shellIcon(exe) : undefined;
  }
</script>

<section class="links" aria-labelledby="links-{folder.id}">
  <div class="heading">
    <h3 id="links-{folder.id}" class="section type-caption">{t.links.title} · {links.length}</h3>
    <span class="badge type-caption">{t.links.openOnly}</span>
    {#if summary}<span class="secondary type-caption">{summary}</span>{/if}
  </div>
  <p class="secondary type-caption hint">{t.links.hint}</p>
  {#if links.length}
    <ul class="cards">
      {#each links as link (link.id)}
        <li>
          <AppCard name={linkLabel(link)} detail={link.url} loadIcon={iconFor(link)}>
            {#snippet actions()}
              <Select
                label={t.links.browser(linkLabel(link))}
                value={browserOf(link)?.id ?? link.browser ?? ''}
                options={link.browser && !browserOf(link) && browsers.length
                  ? [...choices, { value: link.browser, label: link.browser }]
                  : choices}
                onchange={(id) => setBrowser(link, id)}
              />
              <Button variant="subtle" icon="dismiss" label={t.links.remove} onclick={() => store.removeLink(folder, link)} />
            {/snippet}
          </AppCard>
        </li>
      {/each}
    </ul>
  {/if}
  <form class="add" onsubmit={add} novalidate>
    <TextField
      label={t.links.url}
      bind:value={url}
      {error}
      hint={warnNotWeb && confirmed === check.url ? t.links.notWeb : t.links.urlHint}
      inputmode="url"
      spellcheck="false"
      autocomplete="off"
      placeholder="https://"
    />
    <TextField label={t.links.name} bind:value={name} hint={t.links.nameHint} autocomplete="off" />
    <div>
      <Button type="submit" icon="add">{warnNotWeb && confirmed === check.url ? t.links.addAnyway : t.links.add}</Button>
    </div>
  </form>
  {#if links.length}
    <div class="options">
      <span class="text">
        <span>{t.links.newWindow}</span>
        <span class="type-caption secondary">{t.links.newWindowHint}</span>
      </span>
      <Switch label={t.links.newWindow} hideLabel checked={dedicated} onchange={setDedicated} />
    </div>
    <div>
      <Button icon="open" onclick={test}>{t.links.test}</Button>
    </div>
  {/if}
</section>

<style>
  .links {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .heading {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    flex-wrap: wrap;
    margin-block-start: var(--space-4);
  }
  .section {
    margin: 0;
    color: var(--color-fg-secondary);
    font-weight: var(--type-body-strong-weight);
    text-transform: uppercase;
    letter-spacing: 0.02em;
  }
  .badge {
    padding: 0 var(--space-2);
    border-radius: var(--radius-control);
    background: var(--color-bg-subtle-hover);
    color: var(--color-fg-secondary);
  }
  .hint {
    margin: 0;
  }
  .cards {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .add {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
    align-items: start;
    gap: var(--space-2);
  }
  .add :global(input) {
    min-inline-size: 0;
  }
  .add > div {
    grid-column: 1 / -1;
  }
  @media (max-width: 640px) {
    .add {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .options {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .text {
    display: flex;
    flex-direction: column;
  }
</style>
