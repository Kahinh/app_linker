<script lang="ts">
  import Folders from './folders/Folders.svelte';
  import Gallery from './gallery/Gallery.svelte';

  // Galerie du design system : `?gallery` (développement et captures).
  const gallery = new URLSearchParams(location.search).has('gallery');
</script>

{#if gallery}
  <Gallery />
{:else}
  <Folders />
{/if}
