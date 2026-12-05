<script lang="ts">
  // Liens web du dossier (#47), à la suite des apps dans la même liste (#168) :
  // ouverts après les apps à chaque activation, jamais fermés.
  import AppCard from '../lib/components/AppCard.svelte';
  import Button from '../lib/components/Button.svelte';
  import Select from '../lib/components/Select.svelte';
  import { type Browser, installedBrowsers, shellIcon } from '../lib/backend';
  import { t } from '../lib/i18n';
  import { type Folder, type Link, linkLabel, linksOf, replaceLink } from '../lib/model';
  import { store } from './store.svelte';

  let { folder }: { folder: Folder } = $props();

  const links = $derived(store.config ? linksOf(store.config, folder) : []);
  let browsers: Browser[] = $state([]);
  // Navigateurs lus une fois, et seulement quand le dossier a des liens.
  const hasLinks = $derived(links.length > 0);
  $effect(() => {
    if (hasLinks && !browsers.length) void installedBrowsers().then((found) => (browsers = found));
  });
  const browserOf = (link: Link) => browsers.find((b) => b.id.toLowerCase() === link.browser?.toLowerCase());
  const choices = $derived([
    { value: '', label: t.links.defaultBrowser },
    ...browsers.map((b) => ({ value: b.id, label: b.name })),
  ]);

  function setBrowser(link: Link, id: string) {
    if (!store.config) return;
    const next: Link = { ...link, browser: id || undefined };
    if (!id) delete next.browser;
    void store.commit(replaceLink(store.config, next));
  }

  /** Icône du navigateur choisi : locale, sans requête vers le site. */
  function iconFor(link: Link): (() => Promise<string | null>) | undefined {
    const exe = browserOf(link)?.exe;
    return exe ? () => shellIcon(exe) : undefined;
  }
</script>

{#each links as link (link.id)}
  <li>
    <AppCard
      name={linkLabel(link)}
      detail={link.url}
      loadIcon={iconFor(link)}
      icon="globe"
      badge={t.links.role}
      badgeTone="neutral"
    >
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
