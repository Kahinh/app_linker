<script lang="ts">
  // Paramètres (#28) : enregistrés aussitôt, comme le reste de l'interface.
  import { about, checkUpdate, exportDiagnostic, installUpdate, openLogs, type UpdateStatus } from '../lib/backend';
  import Button from '../lib/components/Button.svelte';
  import SegmentedControl from '../lib/components/SegmentedControl.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import { t } from '../lib/i18n';
  import type { Settings } from '../lib/model';
  import { store } from '../folders/store.svelte';

  const DELAYS = [0, 5000, 10000, 30000, 60000];

  let version = $state('');
  $effect(() => {
    void about().then((a) => (version = a.version));
  });

  const settings = $derived(store.config?.settings);
  const delays = $derived(
    [...new Set([...DELAYS, settings?.closeDelayMs ?? 5000])]
      .sort((a, b) => a - b)
      .map((ms) => ({ value: String(ms), label: ms === 0 ? t.settings.noDelay : ms % 60000 ? `${ms / 1000} s` : `${ms / 60000} min` })),
  );

  async function update(change: Partial<Settings>): Promise<boolean> {
    if (!store.config) return false;
    return store.commit({ ...store.config, settings: { ...store.config.settings, ...change } });
  }

  let maskPaths = $state(true);
  let exporting = $state(false);
  let exported = $state('');

  async function exportNow() {
    exporting = true;
    try {
      const path = await exportDiagnostic(maskPaths, t.settings.diagnosticTitle, t.settings.diagnosticFilter);
      if (path) exported = t.settings.diagnosticSaved(path);
    } catch (e) {
      exported = t.settings.diagnosticFailed(String(e));
    } finally {
      exporting = false;
    }
  }

  // Recherche à la demande : rien n'est cherché tant que l'utilisateur ne le demande pas.
  let updateStatus = $state<UpdateStatus | null>(null);
  let updateBusy = $state(false);
  let updateMessage = $state('');

  async function checkNow() {
    updateBusy = true;
    updateMessage = t.settings.checking;
    updateStatus = await checkUpdate();
    updateMessage = {
      upToDate: t.settings.upToDate,
      notInstalled: t.settings.notInstalled,
      failed: t.settings.updateFailed,
      available: updateStatus.state === 'available' ? t.settings.updateAvailable(updateStatus.version) : '',
    }[updateStatus.state];
    updateBusy = false;
  }

  async function installNow() {
    updateBusy = true;
    updateMessage = t.settings.installing;
    try {
      await installUpdate();
    } catch (e) {
      updateMessage = e === 'busy' ? t.settings.updateBusy : e === 'upToDate' ? t.settings.upToDate : t.settings.installFailed;
      updateBusy = false;
    }
  }

  // Les textes sont choisis au chargement de la page : on la recharge dans la nouvelle langue.
  async function setLanguage(language: string) {
    if (await update({ language })) location.reload();
  }
</script>

{#if settings}
  <div class="settings">
    <h1 class="type-title">{t.settings.title}</h1>

    <section aria-labelledby="settings-general">
      <h2 id="settings-general" class="type-subtitle">{t.settings.general}</h2>
      <div class="row">
        <Switch label={t.firstRun.startup} checked={settings.startWithWindows} onchange={(on) => update({ startWithWindows: on })} />
        <p class="secondary type-caption">{t.firstRun.startupHint}</p>
      </div>
      <div class="row">
        <Switch label={t.settings.notify} checked={settings.notifyErrors ?? true} onchange={(on) => update({ notifyErrors: on })} />
        <p class="secondary type-caption">{t.settings.notifyHint}</p>
      </div>
      <div class="row">
        <span class="label" aria-hidden="true">{t.settings.language}</span>
        <SegmentedControl
          label={t.settings.language}
          value={settings.language}
          options={[
            { value: 'system', label: t.settings.languageSystem },
            { value: 'fr', label: 'Français' },
            { value: 'en', label: 'English' },
          ]}
          onchange={setLanguage}
        />
      </div>
    </section>

    <section aria-labelledby="settings-closing">
      <h2 id="settings-closing" class="type-subtitle">{t.settings.closing}</h2>
      <div class="row">
        <span class="label" aria-hidden="true">{t.settings.delay}</span>
        <SegmentedControl
          label={t.settings.delay}
          value={String(settings.closeDelayMs)}
          options={delays}
          onchange={(ms) => update({ closeDelayMs: Number(ms) })}
        />
        <p class="secondary type-caption">{t.settings.delayHint}</p>
      </div>
      <div class="row">
        <Switch
          label={t.settings.reconcile}
          checked={settings.launchOnStartupReconcile ?? false}
          onchange={(on) => update({ launchOnStartupReconcile: on || undefined })}
        />
        <p class="secondary type-caption">{t.settings.reconcileHint}</p>
      </div>
    </section>

    <section aria-labelledby="settings-about">
      <h2 id="settings-about" class="type-subtitle">{t.settings.about}</h2>
      <div class="row">
        <p>{t.settings.version(version)}</p>
      </div>
      <div class="row">
        <Switch
          label={t.settings.updates}
          checked={settings.checkForUpdates ?? true}
          onchange={(on) => update({ checkForUpdates: on })}
        />
        <p class="secondary type-caption">{t.settings.updatesHint}</p>
        <div class="actions">
          <Button icon="search" disabled={updateBusy} onclick={() => void checkNow()}>{t.settings.checkUpdate}</Button>
          {#if updateStatus?.state === 'available'}
            <Button variant="accent" icon="arrowDownload" disabled={updateBusy} onclick={() => void installNow()}>
              {t.settings.installUpdate}
            </Button>
          {/if}
        </div>
        <p class="secondary type-caption" role="status">{updateMessage}</p>
      </div>
      <div class="row">
        <div><Button icon="folderOpen" onclick={() => void openLogs()}>{t.settings.logs}</Button></div>
        <p class="secondary type-caption">{t.settings.logsHint}</p>
      </div>
      <div class="row">
        <div><Button icon="arrowDownload" disabled={exporting} onclick={() => void exportNow()}>{t.settings.diagnostic}</Button></div>
        <p class="secondary type-caption">{t.settings.diagnosticHint}</p>
        <Switch label={t.settings.maskPaths} checked={maskPaths} onchange={(on) => (maskPaths = on)} />
        <p class="secondary type-caption" role="status">{exported}</p>
      </div>
    </section>
  </div>
{/if}

<style>
  .settings {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    max-inline-size: 640px;
  }
  h1,
  h2,
  p {
    margin: 0;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  h2 {
    margin-block-end: var(--space-1);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  .row {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-4);
    border: 1px solid var(--color-stroke-card);
    border-radius: var(--radius-card);
    background: var(--color-bg-layer-alt);
  }
</style>
