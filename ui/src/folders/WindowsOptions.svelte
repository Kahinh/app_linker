<script lang="ts">
  // Fenêtres du dossier (#69, #160) : où chaque app s'ouvre, laquelle passe au premier plan,
  // et la capture de la disposition actuelle.
  import AppIcon from '../lib/components/AppIcon.svelte';
  import Button from '../lib/components/Button.svelte';
  import ScreenMap from '../lib/components/ScreenMap.svelte';
  import Select from '../lib/components/Select.svelte';
  import { type Display, captureLayout, iconLoader, displays as listDisplays } from '../lib/backend';
  import { t } from '../lib/i18n';
  import {
    type App,
    type Folder,
    type PlacementTarget,
    imagesOf,
    placementOf,
    windowArea,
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

  // Les écrans ne servent qu'à décrire des placements : sans placement, aucune requête.
  const placed = $derived(!!folder.placements?.length);
  $effect(() => {
    if (placed) void listDisplays().then((found) => (screens = found));
  });

  const windows = $derived([
    ...apps.map((app) => ({ key: app.id, target: { app: app.id } as PlacementTarget, name: app.name, app })),
    ...(folder.links?.length
      ? [{ key: 'links', target: 'links' as PlacementTarget, name: t.windows.linksWindow, app: undefined }]
      : []),
  ]);

  /** Fenêtres placées, écran par écran (écran débranché : le principal, comme à l'ouverture). */
  function placedOn(screen: Display) {
    return windows.flatMap((w) => {
      const placement = placementOf(folder, w.target);
      if (!placement) return [];
      const shown = screens.find((s) => s.id === placement.display) ?? screens.find((s) => s.primary);
      const area = shown?.id === screen.id ? windowArea(placement.zone, placement.state) : null;
      return area ? [{ ...w, area }] : [];
    });
  }
  const pct = (part: number) => `${part / 10}%`;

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
  {#if screens.length && folder.placements?.length}
    <div class="well">
      <ScreenMap {screens} maxWidth={248} maxHeight={120} label={t.windows.title} role="group">
        {#snippet screen(item)}
          <div class="screen" title={item.name}>
            {#each placedOn(item) as w (w.key)}
              {@const [x, y, width, height] = w.area}
              <button
                type="button"
                class="window"
                style:left={pct(x)}
                style:top={pct(y)}
                style:width={pct(width)}
                style:height={pct(height)}
                tabindex="-1"
                aria-label={t.windows.mapWindow(labelOf(w.target, w.name), summary(w.target))}
                title={w.name}
                onclick={() => edit(w.target, labelOf(w.target, w.name))}
              >
                <AppIcon name={w.name} load={iconLoader(w.app)} fallback={w.app ? undefined : 'globe'} size={16} />
              </button>
            {/each}
          </div>
        {/snippet}
      </ScreenMap>
    </div>
  {/if}
  <ul class="windows">
    {#each windows as w (w.key)}
      <li>
        <AppIcon name={w.name} load={iconLoader(w.app)} fallback={w.app ? undefined : 'globe'} size={20} />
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
    gap: var(--space-2);
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-inline-size: 0;
  }
  /* Aperçu : chaque fenêtre placée à sa place, cliquable pour la modifier. */
  .well {
    padding: var(--space-2);
    border-radius: var(--radius-control);
    background: var(--color-bg-well);
  }
  .screen {
    position: relative;
    inline-size: 100%;
    block-size: 100%;
    border: 1px solid var(--color-stroke-control-strong);
    border-radius: 3px;
    background: var(--color-bg-control);
  }
  .window {
    position: absolute;
    display: grid;
    place-items: center;
    padding: 0;
    border: 1px solid var(--color-accent-default);
    border-radius: 2px;
    background: color-mix(in srgb, var(--color-accent-default) 22%, var(--color-bg-control));
    overflow: hidden;
  }
  .window:hover {
    background: color-mix(in srgb, var(--color-accent-default) 35%, var(--color-bg-control));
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
