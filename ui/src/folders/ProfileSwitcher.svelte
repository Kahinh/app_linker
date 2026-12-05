<script lang="ts">
  // Profil actif (#159), en tête de la liste des dossiers : le changer n'ouvre ni ne ferme rien.
  import Button from '../lib/components/Button.svelte';
  import Select from '../lib/components/Select.svelte';
  import { t } from '../lib/i18n';
  import { profilesOf } from '../lib/model';
  import ProfilesDialog from './ProfilesDialog.svelte';
  import { store } from './store.svelte';

  let managing = $state(false);

  const profiles = $derived(store.config ? profilesOf(store.config, t.profiles.defaultName) : []);
  const active = $derived(profiles.find((p) => p.active));
</script>

{#if store.config && !store.unreadable}
  <div class="profile">
    <Select
      label={t.profiles.label}
      value={active?.id ?? ''}
      options={profiles.map((p) => ({ value: p.id, label: p.name }))}
      onchange={(id) => void store.switchProfile(id)}
    />
    <Button variant="subtle" icon="more" label={t.profiles.manage} onclick={() => (managing = true)} />
  </div>
  <ProfilesDialog bind:open={managing} />
{/if}

<style>
  .profile {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    padding: 0 var(--space-2) var(--space-2);
  }
  .profile > :global(.select) {
    flex: 1;
    min-inline-size: 0;
  }
  .profile > :global(.select select) {
    inline-size: 100%;
    max-inline-size: none;
  }
</style>
