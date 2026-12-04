<script lang="ts">
  // Fenêtres du dossier (#69, #160) : où chaque app s'ouvre, laquelle passe au premier plan,
  // et la capture de la disposition actuelle.
  import Button from '../lib/components/Button.svelte';
  import Select from '../lib/components/Select.svelte';
  import { type Display, captureLayout, displays as listDisplays } from '../lib/backend';
  import { t } from '../lib/i18n';
  import {
    type App,
    type Folder,
    type PlacementTarget,
    imagesOf,
    placementOf,
    withCaptured,
    withForeground,
  } from '../lib/model';
  import PlacementDialog from './PlacementDialog.svelte';

  let {
    folder,
    apps,
    onchange,
  }: { folder: Folder; apps: App[]; onchange: (folder: Folder) => void } = $props();

  let screens: Display[] = $state([]);
  let editing: PlacementTarget | null = $state(null);
  let editingTitle = $state('');
  let status = $state('');
  let capturing = $state(false);

  $effect(() => {
    void listDisplays().then((found) => (screens = found));
  });

  const windows = $derived([
    ...apps.map((app) => ({ key: app.id, target: { app: app.id } as PlacementTarget, name: app.name })),
    ...(folder.links?.length ? [{ key: 'links', target: 'links' as PlacementTarget, name: t.windows.linksWindow }] : []),
  ]);

  function summary(target: PlacementTarget): string {
    const placement = placementOf(folder, target);
    if (!placement) return t.windows.unplaced;
    const index = screens.findIndex((s) => s.id === placement.display);
    const screen = index < 0 || screens[index]?.primary ? t.windows.primary : `${t.windows.display} ${index + 1}`;
    const state = placement.state ?? 'normal';
    const zone =
      state !== 'normal'
        ? t.windows.states[state]
        : typeof placement.zone === 'object'
          ? t.windows.zones.custom
          : t.windows.zones[placement.zone];
    return t.windows.summary(screen, zone);
  }

  const labelOf = (target: PlacementTarget, name: string) =>
    target === 'links' ? t.windows.placeLinks : t.windows.place(name);

  function edit(target: PlacementTarget, title: string) {
    editingTitle = title;
    editing = target;
  }

  async function capture() {
    capturing = true;
    try {
      const layouts = await captureLayout(apps.map(imagesOf));
      const found = layouts.filter(Boolean).length;
      status = found ? t.windows.captured(found) : t.windows.nothingCaptured;
      if (found) onchange(withCaptured(folder, apps.map((app, i) => ({ app: app.id, layout: layouts[i] ?? null }))));
    } finally {
      capturing = false;
    }
  }
</script>

<fieldset class="panel">
  <legend class="type-body-strong">{t.windows.title}</legend>
  <p class="type-caption secondary">{t.windows.hint}</p>
  <ul class="windows">
    {#each windows as w (w.key)}
      <li>
        <span class="text">
          <span class="name">{w.name}</span>
          <span class="type-caption secondary">{summary(w.target)}</span>
        </span>
        <Button
          variant="subtle"
          icon="desktop"
          label={labelOf(w.target, w.name)}
          onclick={() => edit(w.target, labelOf(w.target, w.name))}
        />
      </li>
    {/each}
  </ul>
  {#if folder.links?.length && folder.linksWindow === 'existing'}
    <p class="type-caption secondary">{t.windows.linksNeedWindow}</p>
  {/if}
  <div>
    <Button icon="camera" disabled={capturing || !apps.length} onclick={capture}>{t.windows.capture}</Button>
  </div>
  <p class="type-caption secondary" role="status">{status}</p>

  <div class="panel-divider" role="presentation"></div>
  <span>{t.windows.foreground}</span>
  <div>
    <Select
      label={t.windows.foreground}
      value={folder.foreground ?? ''}
      options={[
        { value: '', label: t.windows.foregroundNone },
        ...apps.map((app) => ({ value: app.id, label: app.name })),
      ]}
      onchange={(id) => onchange(withForeground(folder, id || undefined))}
    />
  </div>
  <p class="type-caption secondary">{t.windows.foregroundHint}</p>
</fieldset>

<PlacementDialog bind:target={editing} {folder} title={editingTitle} />

<style>
  .windows {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .text {
    display: flex;
    flex-direction: column;
    min-inline-size: 0;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  p {
    margin: 0;
  }
  p:empty {
    display: none;
  }
</style>
