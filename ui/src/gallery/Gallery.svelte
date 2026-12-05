<script lang="ts">
  // Galerie du design system : chaque composant, dans ses états, en clair et en sombre.
  import AppCard from '../lib/components/AppCard.svelte';
  import Button from '../lib/components/Button.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import InfoBar from '../lib/components/InfoBar.svelte';
  import NavItem from '../lib/components/NavItem.svelte';
  import SegmentedControl from '../lib/components/SegmentedControl.svelte';
  import Switch from '../lib/components/Switch.svelte';
  import TextField from '../lib/components/TextField.svelte';

  let mode: 'group' | 'main' = $state('main');
  let enabled = $state(true);
  let name = $state('Dofus');
  let dialogOpen = $state(false);
  let notice = $state(true);
  const status = { running: 'En cours', launchedByUs: 'ouverte par App Linker' };
</script>

<main class="gallery">
  <h1 class="type-title">Design system</h1>

  <section>
    <h2 class="type-subtitle">Boutons</h2>
    <div class="row">
      <Button variant="accent" icon="add">Nouveau dossier</Button>
      <Button>Parcourir…</Button>
      <Button variant="subtle" icon="settings">Paramètres</Button>
      <Button variant="subtle" icon="more" label="Plus d'actions" />
      <Button variant="accent" disabled>Désactivé</Button>
      <Button disabled>Désactivé</Button>
    </div>
  </section>

  <section>
    <h2 class="type-subtitle">Mode et activation</h2>
    <SegmentedControl
      label="Mode du dossier"
      bind:value={mode}
      options={[
        { value: 'main', label: 'App principale', icon: 'arrowRight', hint: 'Ouvrir Dofus lance Map Traveller et Discord.' },
        { value: 'group', label: 'Groupe', icon: 'arrowRepeat', hint: "Ouvrir n'importe quelle app lance les autres." },
      ]}
    />
    <div class="row">
      <Switch label="Activé" bind:checked={enabled} />
      <Switch label="Désactivé" checked={false} disabled />
    </div>
  </section>

  <section class="narrow">
    <h2 class="type-subtitle">Champs</h2>
    <TextField label="Nom du dossier" bind:value={name} />
    <TextField label="Arguments" value="--processStart" hint="Transmis tels quels à l'application." />
    <TextField
      label="Emplacement"
      value="C:\Tools\MapTraveller.exe"
      error="Fichier introuvable. Mettez à jour son emplacement."
    />
  </section>

  <section class="narrow">
    <h2 class="type-subtitle">Apps et liens</h2>
    <div class="list">
      <AppCard name="Dofus" detail="C:\Users\me\AppData\Local\Ankama\Dofus\Dofus.exe" badge="Principale" running statusText={status} />
      <AppCard name="Map Traveller" detail="C:\Tools\MapTraveller\MapTraveller.exe" running launchedByUs statusText={status}>
        {#snippet actions()}<Button variant="subtle" icon="more" label="Plus d'actions" />{/snippet}
      </AppCard>
      <AppCard name="Discord" detail="Update.exe --processStart Discord.exe" statusText={status} />
      <AppCard name="Ancien jeu" detail="C:\Games\Old\game.exe" warning="Fichier introuvable : l’app a peut-être été désinstallée ou déplacée." />
      <AppCard name="Encyclopédie" detail="https://www.dofus.com/fr/mmorpg/encyclopedie" icon="globe" badge="Lien web" badgeTone="neutral" />
    </div>
  </section>

  <section class="nav">
    <h2 class="type-subtitle">Navigation</h2>
    <NavItem label="Dofus" selected status="open" statusLabel="Ouvert" />
    <NavItem label="Stream" />
    <NavItem label="Travail" status="off" statusLabel="Désactivé" />
    <NavItem label="Jeux Steam" status="error" statusLabel="Une app n'a pas pu être ouverte" />
  </section>

  <section class="narrow">
    <h2 class="type-subtitle">Retours</h2>
    {#if notice}
      <InfoBar
        message="Dossier « Stream » supprimé."
        action={{ label: 'Annuler', run: () => (notice = false) }}
        dismissLabel="Fermer"
        ondismiss={() => (notice = false)}
      />
    {/if}
    <InfoBar severity="critical" message="Impossible de lancer Map Traveller : fichier introuvable." dismissLabel="Fermer" ondismiss={() => {}} />
    <div class="row"><Button onclick={() => (dialogOpen = true)}>Ouvrir une boîte de dialogue</Button></div>
  </section>

  <Dialog bind:open={dialogOpen} title="Supprimer le dossier ?">
    <p class="secondary">Les apps ne sont pas supprimées.</p>
    {#snippet footer()}
      <Button variant="accent" onclick={() => (dialogOpen = false)}>Supprimer</Button>
      <Button onclick={() => (dialogOpen = false)}>Annuler</Button>
    {/snippet}
  </Dialog>
</main>

<style>
  .gallery {
    display: grid;
    gap: var(--space-8);
    padding: var(--space-8);
    max-inline-size: 880px;
  }
  section {
    display: grid;
    gap: var(--space-3);
  }
  .narrow {
    max-inline-size: 560px;
  }
  .nav {
    max-inline-size: var(--size-nav-width);
    gap: var(--space-1);
  }
  .list {
    border: 1px solid var(--color-stroke-card);
    border-radius: var(--radius-card);
    background: var(--color-bg-layer);
  }
  .list > :global(* + *) {
    border-block-start: 1px solid var(--color-stroke-divider);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
</style>
