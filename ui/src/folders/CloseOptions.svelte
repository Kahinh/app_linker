<script lang="ts">
  // Options de fermeture, dans le parcours de création comme dans le dossier (#26, #67) :
  // une phrase d'exemple concrète sous chaque choix, valeur par défaut adaptée au mode.
  import Switch from '../lib/components/Switch.svelte';
  import { t } from '../lib/i18n';
  import { type ClosePolicy, type CloseScope, type Mode, policiesFor } from '../lib/model';

  let {
    mode,
    policy,
    scope,
    mainName,
    delayMs,
    name,
    onchange,
  }: {
    mode: Mode;
    policy: ClosePolicy;
    scope: CloseScope;
    mainName?: string;
    delayMs?: number;
    /** Nom du groupe de boutons radio, unique dans la page. */
    name: string;
    onchange: (policy: ClosePolicy, scope: CloseScope) => void;
  } = $props();

  const example = (p: ClosePolicy) =>
    p === 'withMain' ? t.policyExample.withMain(mainName ?? t.mainApp) : t.policyExample[p];
</script>

<fieldset class="options">
  <legend class="type-body-strong">{t.onClose}</legend>
  {#each policiesFor(mode) as p (p)}
    <label class="choice">
      <input type="radio" {name} value={p} checked={policy === p} onchange={() => onchange(p, scope)} />
      <span class="text">
        <span>{t.policy[p]}</span>
        <span class="type-caption secondary">{example(p)}</span>
      </span>
    </label>
  {/each}
  {#if policy !== 'never'}
    <div class="divider" role="presentation"></div>
    <div class="scope">
      <span class="text">
        <span>{t.closeAll}</span>
        <span class="type-caption secondary">{t.closeAllHint}</span>
      </span>
      <Switch
        label={t.closeAll}
        hideLabel
        checked={scope === 'all'}
        onchange={(all) => onchange(policy, all ? 'all' : 'openedByAppLinker')}
      />
    </div>
    {#if delayMs !== undefined}
      <p class="type-caption secondary delay">{t.closeDelay(Math.round(delayMs / 1000))}</p>
    {/if}
  {/if}
</fieldset>

<style>
  .options {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    margin: 0;
    padding: var(--space-4);
    border: 1px solid var(--color-stroke-card);
    border-radius: var(--radius-card);
    background: var(--color-bg-layer);
  }
  legend {
    float: inline-start;
    padding: 0;
    margin-block-end: var(--space-1);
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
  }
  .divider {
    block-size: 1px;
    background: var(--color-stroke-divider);
  }
  .scope {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .delay {
    margin: 0;
  }
</style>
