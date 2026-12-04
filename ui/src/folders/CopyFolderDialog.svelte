<script lang="ts">
  // Copier un dossier vers un autre profil (#159), avec ses apps, ses liens et ses réglages.
  import Button from '../lib/components/Button.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import Select from '../lib/components/Select.svelte';
  import { t } from '../lib/i18n';
  import type { Folder } from '../lib/model';
  import { store } from './store.svelte';

  let { open = $bindable(false), folder }: { open?: boolean; folder: Folder } = $props();

  const others = $derived(store.config?.profiles?.filter((p) => p.id !== store.config?.activeProfile) ?? []);
  let target = $state('');
  $effect(() => {
    if (open && !others.some((p) => p.id === target)) target = others[0]?.id ?? '';
  });

  async function copy() {
    if (target && (await store.copyFolder(folder, target))) open = false;
  }
</script>

<Dialog bind:open title={t.profiles.copy}>
  <p class="type-caption secondary">{t.profiles.copyHint}</p>
  <div>
    <Select
      label={t.profiles.copyTo}
      value={target}
      options={others.map((p) => ({ value: p.id, label: p.name }))}
      onchange={(id) => (target = id)}
    />
  </div>

  {#snippet footer()}
    <Button variant="accent" disabled={!target} onclick={copy}>{t.profiles.copyAction}</Button>
  {/snippet}
</Dialog>

<style>
  p {
    margin: 0;
  }
</style>
