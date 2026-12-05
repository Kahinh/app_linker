<script lang="ts">
  // Options de fermeture, dans le parcours de création comme dans le dossier (#26, #67) :
  // une phrase d'exemple concrète sous chaque choix, valeur par défaut adaptée au mode.
  import OptionSwitch from '../lib/components/OptionSwitch.svelte';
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
    p !== 'withMain'
      ? t.policyExample[p]
      : mainName
        ? t.policyExample.withMain(mainName)
        : t.policyExample.withMainNone;
</script>

<fieldset class="panel">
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
    <div class="panel-divider" role="presentation"></div>
    <OptionSwitch
      label={t.closeAll}
      hint={t.closeAllHint}
      checked={scope === 'all'}
      onchange={(all) => onchange(policy, all ? 'all' : 'openedByAppLinker')}
    />
    {#if delayMs !== undefined}
      <p class="type-caption secondary delay">{t.closeDelay(Math.round(delayMs / 1000))}</p>
    {/if}
  {/if}
</fieldset>

<style>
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
  .delay {
    margin: 0;
  }
</style>
