<script lang="ts">
  // « Détecter le bon processus » (#117) : ouvre l'app, observe 30 s au plus ce qui apparaît
  // (launcher, `Update.exe`…) et propose le programme qui reste ouvert, à surveiller à la place.
  import Button from '../lib/components/Button.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import { type Candidate, discoverProcess } from '../lib/backend';
  import { t } from '../lib/i18n';
  import { type App, replaceApp } from '../lib/model';
  import { store } from './store.svelte';

  /** App à détecter ; `null` ferme le dialogue. */
  let { app = $bindable(null) }: { app: App | null } = $props();

  type Step = { kind: 'ready' } | { kind: 'observing' } | { kind: 'found'; candidates: Candidate[] } | { kind: 'failed'; reason: string };
  let step: Step = $state({ kind: 'ready' });
  let chosen = $state('');

  $effect(() => {
    if (app) step = { kind: 'ready' };
  });

  async function observe() {
    if (!app) return;
    step = { kind: 'observing' };
    try {
      const candidates = await discoverProcess($state.snapshot(app.launch));
      chosen = candidates[0]?.name ?? '';
      step = { kind: 'found', candidates };
    } catch (e) {
      step = { kind: 'failed', reason: String(e) };
    }
  }

  async function use() {
    if (!app || !chosen || !store.config) return;
    const { name } = app;
    if (await store.commit(replaceApp(store.config, { ...app, detect: [chosen] }))) {
      store.notice = { severity: 'success', message: t.discover.saved(name, chosen) };
      app = null;
    }
  }
</script>

<Dialog bind:open={() => app !== null, (open) => !open && (app = null)} title={app ? t.discover.title(app.name) : ''}>
  {#if step.kind === 'ready'}
    <p>{t.discover.intro}</p>
  {:else if step.kind === 'observing'}
    <p class="observing" role="status"><progress aria-label={t.discover.observing}></progress>{t.discover.observing}</p>
  {:else if step.kind === 'failed'}
    <p role="alert">{t.discover.failed(step.reason)}</p>
  {:else if step.candidates.length}
    <fieldset>
      <legend class="type-body-strong">{t.discover.choose}</legend>
      {#each step.candidates as candidate (candidate.path)}
        <label class="choice">
          <input type="radio" name="candidate" value={candidate.name} bind:group={chosen} />
          <span class="text">
            <span>{candidate.name}</span>
            <span class="type-caption secondary path">{candidate.path}</span>
          </span>
        </label>
      {/each}
    </fieldset>
  {:else}
    <p role="status">{t.discover.nothing}</p>
  {/if}

  {#snippet footer()}
    {#if step.kind === 'found' && step.candidates.length}
      <Button onclick={observe}>{t.discover.again}</Button>
      <Button variant="accent" disabled={!chosen} onclick={use}>{t.discover.use}</Button>
    {:else}
      <Button variant="accent" disabled={step.kind === 'observing'} onclick={observe}>
        {step.kind === 'ready' ? t.discover.start : t.discover.again}
      </Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  p {
    margin: 0;
  }
  .observing {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  progress {
    inline-size: 100%;
    accent-color: var(--color-accent-default);
  }
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    padding: 0 0 var(--space-2);
  }
  .choice {
    display: flex;
    gap: var(--space-3);
    align-items: flex-start;
  }
  input[type='radio'] {
    margin: 3px 0 0;
    accent-color: var(--color-accent-default);
    inline-size: 16px;
    block-size: 16px;
    flex-shrink: 0;
  }
  .text {
    display: flex;
    flex-direction: column;
    min-inline-size: 0;
  }
  .path {
    overflow-wrap: anywhere;
  }
</style>
