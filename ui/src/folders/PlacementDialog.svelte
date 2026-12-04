<script lang="ts">
  // Éditeur du placement d'une fenêtre (#69) : carte des écrans tels que Windows les dispose,
  // zone (dans l'esprit des dispositions d'ancrage de Windows 11) et état.
  import Button from '../lib/components/Button.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import SegmentedControl from '../lib/components/SegmentedControl.svelte';
  import { type Display, displays as listDisplays } from '../lib/backend';
  import { t } from '../lib/i18n';
  import {
    type Folder,
    type Placement,
    type PlacementTarget,
    type WindowState,
    type Zone,
    ZONES,
    placementOf,
    replaceFolder,
    withPlacement,
    zoneFractions,
  } from '../lib/model';
  import { store } from './store.svelte';

  /** Fenêtre à placer ; `null` ferme le dialogue. */
  let {
    target = $bindable(null),
    folder,
    title,
  }: { target: PlacementTarget | null; folder: Folder; title: string } = $props();

  let screens: Display[] = $state([]);
  let display: string | undefined = $state();
  let zone: Zone = $state('full');
  let windowState: WindowState = $state('normal');

  $effect(() => {
    if (!target) return;
    const current = placementOf(folder, target);
    display = current?.display;
    zone = current?.zone ?? 'full';
    windowState = current?.state ?? 'normal';
    void listDisplays().then((found) => (screens = found));
  });

  const chosen = $derived(screens.find((s) => s.id === display) ?? screens.find((s) => s.primary));
  const missing = $derived(!!display && screens.length > 0 && !screens.some((s) => s.id === display));

  /** Carte des écrans : boîte englobante ramenée à la largeur du dialogue. */
  const map = $derived.by(() => {
    if (!screens.length) return { scale: 0, x: 0, y: 0, height: 0 };
    const left = Math.min(...screens.map((s) => s.bounds.x));
    const top = Math.min(...screens.map((s) => s.bounds.y));
    const right = Math.max(...screens.map((s) => s.bounds.x + s.bounds.w));
    const bottom = Math.max(...screens.map((s) => s.bounds.y + s.bounds.h));
    const scale = Math.min(380 / (right - left), 180 / (bottom - top));
    return { scale, x: left, y: top, height: (bottom - top) * scale };
  });

  const pct = (part: number) => `${part / 10}%`;

  function save() {
    if (!target || !store.config) return;
    const placement: Placement = { target, zone };
    if (display && !chosen?.primary) placement.display = display;
    if (windowState !== 'normal') placement.state = windowState;
    void store.commit(replaceFolder(store.config, withPlacement(folder, target, placement)));
    target = null;
  }

  function remove() {
    if (!target || !store.config) return;
    void store.commit(replaceFolder(store.config, withPlacement(folder, target, undefined)));
    target = null;
  }
</script>

<Dialog bind:open={() => target !== null, (open) => !open && (target = null)} {title}>
  <p class="type-caption secondary">{t.windows.hint}</p>

  <h3 class="label">{t.windows.display}</h3>
  <div class="map" style:block-size="{map.height}px" role="radiogroup" aria-label={t.windows.display}>
    {#each screens as screen (screen.id)}
      {@const selected = chosen?.id === screen.id}
      <button
        type="button"
        class="screen"
        class:selected
        role="radio"
        aria-checked={selected}
        title={screen.name}
        style:inset-inline-start="{(screen.bounds.x - map.x) * map.scale}px"
        style:inset-block-start="{(screen.bounds.y - map.y) * map.scale}px"
        style:inline-size="{screen.bounds.w * map.scale}px"
        style:block-size="{screen.bounds.h * map.scale}px"
        onclick={() => (display = screen.id)}
      >
        {#if selected && windowState !== 'minimized'}
          {@const [x, y, w, h] = windowState === 'maximized' ? [0, 0, 1000, 1000] : zoneFractions(zone)}
          <span class="area" style:left={pct(x)} style:top={pct(y)} style:width={pct(w)} style:height={pct(h)}></span>
        {/if}
        <span class="caption type-caption">{screen.primary ? t.windows.primary : screens.indexOf(screen) + 1}</span>
      </button>
    {/each}
  </div>
  {#if missing}<p class="type-caption warning">{t.windows.missingDisplay}</p>{/if}

  <h3 class="label">{t.windows.zone} · <span class="secondary">{typeof zone === 'object' ? t.windows.zones.custom : t.windows.zones[zone]}</span></h3>
  <div class="zones" role="radiogroup" aria-label={t.windows.zone}>
    {#each ZONES as preset (preset)}
      {@const [x, y, w, h] = zoneFractions(preset)}
      <button
        type="button"
        class="zone"
        role="radio"
        aria-checked={zone === preset}
        aria-label={t.windows.zones[preset]}
        title={t.windows.zones[preset]}
        disabled={windowState === 'maximized'}
        onclick={() => (zone = preset)}
      >
        <span class="area" style:left={pct(x)} style:top={pct(y)} style:width={pct(w)} style:height={pct(h)}></span>
      </button>
    {/each}
  </div>

  <h3 class="label">{t.windows.state}</h3>
  <SegmentedControl
    label={t.windows.state}
    bind:value={windowState}
    options={(['normal', 'maximized', 'minimized'] as const).map((s) => ({ value: s, label: t.windows.states[s] }))}
  />
  <p class="type-caption secondary">{t.windows.notGuaranteed}</p>

  {#snippet footer()}
    {#if target && placementOf(folder, target)}
      <Button variant="subtle" onclick={remove}>{t.windows.remove}</Button>
    {/if}
    <Button variant="accent" onclick={save}>{t.windows.save}</Button>
  {/snippet}
</Dialog>

<style>
  .label {
    margin: var(--space-2) 0 0;
    font: inherit;
    font-weight: var(--type-body-strong-weight);
  }
  .map {
    position: relative;
    max-inline-size: 100%;
  }
  .screen {
    position: absolute;
    padding: 0;
    overflow: hidden;
    border: 1px solid var(--color-stroke-control-strong);
    border-radius: var(--radius-control);
    background: var(--color-bg-control);
    color: var(--color-fg-secondary);
  }
  .screen.selected {
    border: 2px solid var(--color-accent-default);
    color: var(--color-fg-primary);
  }
  .caption {
    position: absolute;
    inset-block-end: var(--space-1);
    inset-inline-start: var(--space-2);
  }
  .area {
    position: absolute;
    box-sizing: border-box;
    border: 1px solid var(--color-accent-default);
    border-radius: 2px;
    background: color-mix(in srgb, var(--color-accent-default) 35%, transparent);
  }
  .zones {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: var(--space-2);
  }
  .zone {
    position: relative;
    aspect-ratio: 16 / 10;
    padding: 0;
    border: 1px solid var(--color-stroke-control-strong);
    border-radius: var(--radius-control);
    background: var(--color-bg-control);
  }
  .zone[aria-checked='true'] {
    border: 2px solid var(--color-accent-default);
  }
  .zone:disabled {
    opacity: 0.4;
  }
  .warning {
    margin: 0;
    color: var(--color-status-caution, var(--color-fg-primary));
  }
  p {
    margin: 0;
  }
  @media (forced-colors: active) {
    .area {
      background: Highlight;
    }
  }
</style>
