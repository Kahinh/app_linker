<script lang="ts" module>
  import { t as text } from '../lib/i18n';
  import type { Mode } from '../lib/model';

  /** Ce qui ouvre le dossier, selon l'ouverture automatique (aussi à la création). */
  export function autoHint(auto: boolean, mode: Mode, mainName?: string): string {
    if (!auto) return text.trigger.manualOnly;
    if (mode === 'group') return text.trigger.autoGroup;
    return mainName ? text.trigger.autoMain(mainName) : text.trigger.autoMainNone;
  }
</script>

<script lang="ts">
  // Déclenchement : lancement auto (#169), cascade, conditions d'activation et raccourci (#66).
  // Tout est facultatif : un dossier sans réglage se comporte comme avant.
  import Button from '../lib/components/Button.svelte';
  import OptionSwitch from '../lib/components/OptionSwitch.svelte';
  import { t } from '../lib/i18n';
  import { type Conditions, type Folder, cleanConditions, fromClock, hotkeyOf, toClock } from '../lib/model';

  let { folder, mainName, onchange }: { folder: Folder; mainName?: string; onchange: (folder: Folder) => void } =
    $props();

  const auto = $derived(folder.autoLaunch !== false);
  const hint = $derived(autoHint(auto, folder.mode, mainName));

  const conditions = $derived(folder.conditions ?? {});

  function set(patch: Partial<Folder>) {
    const next: Folder = { ...folder, ...patch };
    for (const key of ['cascade', 'conditions', 'hotkey'] as const) if (!next[key]) delete next[key];
    if (next.autoLaunch !== false) delete next.autoLaunch;
    onchange(next);
  }

  function setConditions(patch: Partial<Conditions>) {
    set({ conditions: cleanConditions({ ...conditions, ...patch }) });
  }

  function setHour(which: 'from' | 'to', text: string) {
    const minutes = fromClock(text);
    const hours = conditions.hours;
    if (minutes === undefined || !hours) return;
    const next = { ...hours, [which]: minutes };
    if (next.from !== next.to) setConditions({ hours: next });
  }

  function toggleDay(day: number) {
    const days = conditions.days?.length ? conditions.days : [1, 2, 3, 4, 5, 6, 7];
    const next = days.includes(day) ? days.filter((d) => d !== day) : [...days, day];
    if (next.length) setConditions({ days: next });
  }
  const dayOn = (day: number) => !conditions.days?.length || conditions.days.includes(day);

  let capturing = $state(false);

  function capture(e: KeyboardEvent) {
    if (e.key === 'Tab') return;
    e.preventDefault();
    if (e.key === 'Escape') {
      capturing = false;
      return;
    }
    const key = hotkeyOf(e);
    if (key) {
      capturing = false;
      set({ hotkey: key });
    }
  }
  const shown = (key: string) => key.replace('Shift', t.trigger.shift);
</script>

<fieldset class="panel">
  <legend class="type-body-strong">{t.trigger.title}</legend>
  <OptionSwitch
    label={t.trigger.auto}
    {hint}
    checked={auto}
    onchange={(on) => set({ autoLaunch: on ? undefined : false })}
  />
  <div class="panel-divider" role="presentation"></div>
  <OptionSwitch
    label={t.trigger.cascade}
    hint={t.trigger.cascadeHint}
    checked={!!folder.cascade}
    onchange={(on) => set({ cascade: on })}
  />
  <!-- Les conditions ne filtrent que l'ouverture automatique : sans elle, rien à régler. -->
  {#if auto}
  <div class="panel-divider" role="presentation"></div>
  <OptionSwitch
    label={t.trigger.hours}
    checked={!!conditions.hours}
    onchange={(on) => setConditions({ hours: on ? { from: 18 * 60, to: 23 * 60 } : undefined })}
  />
  {#if conditions.hours}
    <div class="hours">
      <label>{t.trigger.from} <input type="time" value={toClock(conditions.hours.from)} onchange={(e) => setHour('from', e.currentTarget.value)} /></label>
      <label>{t.trigger.to} <input type="time" value={toClock(conditions.hours.to)} onchange={(e) => setHour('to', e.currentTarget.value)} /></label>
    </div>
  {/if}
  <div class="days" class:restricted={!!conditions.days?.length} role="group" aria-label={t.trigger.days}>
    {#each t.trigger.dayShort as short, i (i)}
      <button
        type="button"
        class="day"
        aria-pressed={dayOn(i + 1)}
        aria-label={t.trigger.dayNames[i]}
        title={t.trigger.dayNames[i]}
        onclick={() => toggleDay(i + 1)}>{short}</button
      >
    {/each}
  </div>
  <OptionSwitch
    label={t.trigger.onAcPower}
    hint={t.trigger.onAcPowerHint}
    checked={!!conditions.onAcPower}
    onchange={(on) => setConditions({ onAcPower: on })}
  />
  <OptionSwitch
    label={t.trigger.externalDisplay}
    checked={!!conditions.externalDisplay}
    onchange={(on) => setConditions({ externalDisplay: on })}
  />
  {#if folder.conditions}<p class="type-caption secondary note">{t.trigger.manualHint}</p>{/if}
  {/if}
  <div class="panel-divider" role="presentation"></div>
  <div class="hotkey">
    <span id="hotkey-{folder.id}">{t.trigger.hotkey}</span>
    <div class="keys">
      <button
        type="button"
        class="capture"
        class:capturing
        aria-labelledby="hotkey-{folder.id}"
        aria-describedby="hotkey-hint-{folder.id}"
        onclick={() => (capturing = true)}
        onkeydown={(e) => capturing && capture(e)}
        onblur={() => (capturing = false)}
      >
        {capturing ? t.trigger.hotkeyPress : folder.hotkey ? shown(folder.hotkey) : t.trigger.hotkeyNone}
      </button>
      {#if folder.hotkey}
        <Button variant="subtle" icon="dismiss" label={t.trigger.hotkeyClear} onclick={() => set({ hotkey: undefined })} />
      {/if}
    </div>
    <p id="hotkey-hint-{folder.id}" class="type-caption secondary note">{t.trigger.hotkeyHint}</p>
  </div>
</fieldset>

<style>
  .hours {
    display: flex;
    gap: var(--space-3);
    flex-wrap: wrap;
  }
  .hours label {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  input[type='time'],
  .capture {
    min-block-size: var(--size-control-height);
    padding: 0 var(--space-2);
    font: inherit;
    color: var(--color-fg-primary);
    background: var(--color-bg-control);
    border: 1px solid var(--color-stroke-control);
    border-block-end-color: var(--color-stroke-control-strong);
    border-radius: var(--radius-control);
  }
  .days {
    display: flex;
    gap: var(--space-1);
  }
  .day {
    inline-size: 32px;
    block-size: 32px;
    padding: 0;
    font: inherit;
    border: 1px solid var(--color-stroke-control);
    border-radius: 50%;
    background: var(--color-bg-control);
    color: var(--color-fg-secondary);
  }
  /* Sans restriction, tous les jours sont pris : rien à faire ressortir. */
  .day[aria-pressed='true'] {
    color: var(--color-fg-primary);
  }
  .restricted .day[aria-pressed='true'] {
    background: var(--color-bg-selected);
    border-color: var(--color-accent-default);
    color: var(--color-accent-default);
    font-weight: var(--type-body-strong-weight);
  }
  .note {
    margin: 0;
  }
  .hotkey {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .keys {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }
  .capture {
    min-inline-size: 16ch;
    text-align: start;
  }
  .capture.capturing {
    border-block-end: 2px solid var(--color-accent-default);
    color: var(--color-fg-secondary);
  }
  @media (forced-colors: active) {
    .day[aria-pressed='true'] {
      background: Highlight;
      color: HighlightText;
    }
  }
</style>
