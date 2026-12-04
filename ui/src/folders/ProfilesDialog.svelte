<script lang="ts">
  // Gestion des profils (#159) : créer (et activer), renommer, supprimer un profil rangé.
  import Button from '../lib/components/Button.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import TextField from '../lib/components/TextField.svelte';
  import { t } from '../lib/i18n';
  import { profilesOf, removeProfile, renameProfile } from '../lib/model';
  import { store } from './store.svelte';

  let { open = $bindable(false) }: { open?: boolean } = $props();

  let draft = $state('');
  const profiles = $derived(store.config ? profilesOf(store.config, t.profiles.defaultName) : []);

  function rename(id: string, input: HTMLInputElement) {
    const name = input.value.trim();
    const current = profiles.find((p) => p.id === id);
    if (!current || !store.config) return;
    if (!name || name === current.name) {
      input.value = current.name;
      return;
    }
    // Profil implicite : il prend un nom en devenant le premier profil nommé, sans en créer d'autre.
    if (!id) return;
    void store.commit(renameProfile(store.config, id, name));
  }

  function remove(id: string, name: string) {
    if (!store.config) return;
    void store.commit(removeProfile(store.config, id)).then((ok) => {
      if (ok) store.notice = { severity: 'info', message: t.profiles.removed(name) };
    });
  }

  async function create(event: SubmitEvent) {
    event.preventDefault();
    const name = draft.trim();
    if (name && (await store.createProfile(name))) {
      draft = '';
      open = false;
    }
  }
</script>

<Dialog bind:open title={t.profiles.manage}>
  <p class="type-caption secondary">{t.profiles.hint}</p>
  <ul class="profiles">
    {#each profiles as profile (profile.id)}
      <li>
        <input
          class="name"
          aria-label={t.profiles.name}
          value={profile.name}
          readonly={!profile.id}
          spellcheck="false"
          autocomplete="off"
          onblur={(e) => rename(profile.id, e.currentTarget)}
          onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
        />
        {#if profile.active}
          <span class="type-caption secondary">{t.profiles.active}</span>
        {:else}
          <Button variant="subtle" icon="delete" label={t.profiles.remove(profile.name)} onclick={() => remove(profile.id, profile.name)} />
        {/if}
      </li>
    {/each}
  </ul>
  <form class="new" onsubmit={create}>
    <TextField label={t.profiles.newName} bind:value={draft} spellcheck="false" autocomplete="off" />
    <Button type="submit" variant="accent" disabled={!draft.trim()}>{t.profiles.create}</Button>
  </form>

  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t.profiles.close}</Button>
  {/snippet}
</Dialog>

<style>
  p {
    margin: 0;
  }
  .profiles {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li,
  .new {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .new {
    align-items: flex-end;
  }
  .new > :global(.field) {
    flex: 1;
  }
  li > span {
    padding-inline: var(--space-3);
  }
  .name {
    flex: 1;
    min-inline-size: 0;
    min-block-size: var(--size-control-height);
    padding: 0 var(--space-3);
    font: inherit;
    color: var(--color-fg-primary);
    background: var(--color-bg-control-input);
    border: 1px solid var(--color-stroke-control);
    border-block-end-color: var(--color-stroke-control-strong);
    border-radius: var(--radius-control);
  }
  .name:focus-visible {
    outline: none;
    border-block-end: 2px solid var(--color-accent-default);
  }
  .name[readonly] {
    background: transparent;
    border-color: transparent;
  }
</style>
